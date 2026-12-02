#!/usr/bin/env node
// limonite build|run|size|test [cargo options] [-- program or test arguments]
//   cargo, with the JS backend for the target crate and its dependencies. `test` builds the crate's test binaries
//   (unit and integration tests; not doctests) and runs each under node with a libtest-like runner.
// Output: target/js/<name>.js and rt.js
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import crypto from "node:crypto";
import zlib from "node:zlib";
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
// LIMONITE_BACKEND: another build of the backend (to test a change while a long run uses the usual one)
// (the backend is a dynamic library: .dylib on macOS, .so on Linux)
// (an installed bundle, release/bundle.sh, has them in lib/ and sysroot/; a checkout, in compiler/target and build/)
const LIB = { darwin: "librustc_codegen_js.dylib", win32: "rustc_codegen_js.dll" }[process.platform] ?? "librustc_codegen_js.so";
const BUNDLED = fs.existsSync(`${ROOT}/bundle.json`);
const BACKEND = process.env.LIMONITE_BACKEND ?? (BUNDLED ? `${ROOT}/lib/${LIB}` : `${ROOT}/compiler/target/debug/${LIB}`);
// LIMONITE_SYSROOT: another std built for it (build-sysroot.sh), for a backend change that needs one
const SYSROOT = process.env.LIMONITE_SYSROOT ?? (BUNDLED ? `${ROOT}/sysroot` : `${ROOT}/build/sysroot`);
const FLAGS = [
  `-Zcodegen-backend=${BACKEND}`, `--sysroot=${SYSROOT}`,
  "-Zalways-encode-mir", "-Zub-checks=no", "-Zinline-mir-threshold=100", "-Zinline-mir-hint-threshold=300", "-Copt-level=3", "-Cpanic=abort", "-Coverflow-checks=no", "-Cdebug-assertions=no",
];
// cargo cannot see that the backend or the runtime changed; a flag that does lets it rebuild
// (nor that a switch the backend reads changed: JS_KEEP_RC_COUNTS, compiler/src/rcfree.rs)
// LIMONITE_SOURCE_MAP=1: a source map beside each module (the Rust lines its code came from: writeModule)
if (process.env.LIMONITE_SOURCE_MAP) {
  process.env.JS_SOURCE_MAP = "1";
  // (and no MIR inlining: each Rust function stays its own, so stepping goes from line to line of it)
  FLAGS.splice(FLAGS.indexOf("-Zinline-mir-threshold=100"), 2, "-Zinline-mir=no");
  // (`cfg(limonite_debug)`: code that helps the debugger, as lazuli's signals do for DevTools' formatters)
  FLAGS.push("--cfg=limonite_debug");
}
const stamp = crypto.createHash("sha256").update(fs.readFileSync(BACKEND)).update(fs.readFileSync(`${ROOT}/runtime/rt.js`)).update(process.env.JS_KEEP_RC_COUNTS ? "keep-rc-counts" : "").update(process.env.JS_SOURCE_MAP ? "source-map" : "").digest("hex").slice(0, 16);
FLAGS.push(`--cfg=limonite_backend="${stamp}"`);
// Source paths in the output (panic locations, `file!()`) never the machine's own: a shipped bundle must not carry the
// developer's home directory or folder layout. Cargo's trim-paths does it as a native release build with it would
// (TRIM_PATHS below): the workspace's files relative to it, a registry crate's as `<name>-<version>/src/..`, any other
// path dependency's the same way, wherever it is on the disk.
// `#[cfg(limonite)]` for code that wants to know it is being compiled to JS, and getrandom's custom backend
FLAGS.push("--cfg=limonite", '--cfg=getrandom_backend="custom"');
// The caller's own flags for rustc, as cargo takes them for a build for another target: CARGO_ENCODED_RUSTFLAGS
// (separated by \x1f), else RUSTFLAGS (by spaces). Limonite passes its flags in CARGO_ENCODED_RUSTFLAGS, which cargo
// prefers to both, so without this they would be silently dropped.
const callerFlags = process.env.CARGO_ENCODED_RUSTFLAGS !== undefined ? process.env.CARGO_ENCODED_RUSTFLAGS.split("\x1f") : (process.env.RUSTFLAGS ?? "").split(/\s+/);
FLAGS.push(...callerFlags.filter(Boolean));
// LIMONITE_RUSTFLAGS: flags for the JS build only (where RUSTFLAGS would reach native builds too), separated by \x1f as
// CARGO_ENCODED_RUSTFLAGS is (lazuli-cli: the platform, `--cfg=lazuli_platform="web"`; `-Zlocation-detail=none`)
if (process.env.LIMONITE_RUSTFLAGS) FLAGS.push(...process.env.LIMONITE_RUSTFLAGS.split("\x1f").filter(Boolean));
const [cmd, ...rest] = process.argv.slice(2);
const dash = rest.indexOf("--");
let opts = dash < 0 ? rest : rest.slice(0, dash);
const args = dash < 0 ? [] : rest.slice(dash + 1);
// `--trust-boundary`: exported functions do not check the types of their plain arguments (crates/wasm-bindgen/src/rt.rs),
// for JS callers that are type-checked against the generated .d.ts
// `limonite size --why <name>`: why each matching function is in the output; `--heavy [n]`: what retains the most
let why = null, heavy = 0;
{ const w = opts.indexOf("--why"); if (w >= 0) { why = opts[w + 1]; opts.splice(w, 2); } }
{ const h = opts.indexOf("--heavy"); if (h >= 0) { const n = Number(opts[h + 1]); heavy = Number.isFinite(n) && n > 0 ? n : 15; opts.splice(h, Number.isFinite(n) && n > 0 ? 2 : 1); } }
if (opts.includes("--trust-boundary")) { opts = opts.filter((o) => o !== "--trust-boundary"); FLAGS.push("--cfg=limonite_trust_boundary"); }
if (!["build", "run", "size", "test"].includes(cmd)) { console.error("usage: limonite build|run|size|test [cargo options] [-- args]\n       limonite size --why <text> | --heavy [n]   (SIZE.md)"); process.exit(2); }
if (cmd === "test") FLAGS.push("-Zpanic-abort-tests");
const report = path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "js-size");
if (cmd === "size") FLAGS.push("--cfg=limonite_size");
// `[package.metadata.limonite] avoid = [..]` / `deny = [..]`: runtime areas the package means to stay out of (see AREAS)
const policy = (() => {
  if (cmd !== "build" && cmd !== "size") return null;
  const r = spawnSync("cargo", ["+nightly-2026-11-24", "metadata", "--no-deps", "--format-version", "1"], { encoding: "utf8", maxBuffer: 1 << 26 });
  if (r.status !== 0) return null;
  const meta = JSON.parse(r.stdout), here = path.resolve("Cargo.toml");
  const pkg = meta.packages.find((p) => path.resolve(p.manifest_path) === here) ?? meta.packages[0];
  const m = pkg?.metadata?.limonite;
  return m && (m.avoid?.length || m.deny?.length) ? { avoid: m.avoid ?? [], deny: m.deny ?? [] } : null;
})();
// (`object`: the paths a compiled program carries, its panic locations and `file!()`; not diagnostics, which keep the
// real paths)
const TRIM_PATHS = { CARGO_PROFILE_RELEASE_TRIM_PATHS: "object" };
const env = { ...process.env, ...TRIM_PATHS, ...(cmd === "size" || policy ? { JS_REPORT: report } : {}), RUSTC_ICE: "0", CARGO_ENCODED_RUSTFLAGS: FLAGS.join("\x1f"), CARGO_TARGET_DIR: path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "js-build") };
// drop-in replacements for crates that refuse wasm32-unknown-unknown (crates/getrandom02, crates/wait-timeout). Cargo
// keeps a locked version over a patch of another version, so each copy takes the locked version of its series (the
// code is the newest release of that series, which the older ones are compatible with); the project's files stay as
// they are.
const PATCHES = [];
const DROP_INS = [{ name: "getrandom", dir: "crates/getrandom02", series: "0.2", own: "0.2.17" }, { name: "wait-timeout", dir: "crates/wait-timeout", series: "0.2", own: "0.2.1" }, { name: "rusty-fork", dir: "crates/rusty-fork", series: "0.3", own: "0.3.1" }, { name: "wasm-bindgen-test", dir: "crates/wasm-bindgen-test", series: "0.3", own: "0.3.56" }, { name: "wasm-bindgen", dir: "crates/wasm-bindgen", series: "0.2", own: "0.2.106" }, { name: "js-sys", dir: "crates/js-sys", series: "0.3", own: "0.3.83" }, { name: "os_pipe", dir: "crates/os_pipe", series: "1.2", own: "1.2.2" }, { name: "wasm-bindgen-futures", dir: "crates/wasm-bindgen-futures", series: "0.4", own: "0.4.50" }];
{
  // the project's lockfile: its workspace's, wherever the root is
  const manifest = spawnSync("cargo", ["+nightly-2026-11-24", "locate-project", "--workspace", "--message-format", "plain"], { encoding: "utf8" }).stdout?.trim();
  let lockFile = [manifest && path.join(path.dirname(manifest), "Cargo.lock"), ...["Cargo.lock", "../Cargo.lock", "../../Cargo.lock"].map((f) => path.resolve(f))].find((f) => f && fs.existsSync(f));
  // With none yet, one resolved here, unpatched, as the project's first native build would (the project's files stay
  // as they are). Labelling the drop-ins with their own versions instead loses them: a fresh resolution takes the
  // newest web-sys, which pins its js-sys and wasm-bindgen exactly, so cargo leaves the patches unused and builds the
  // real wasm-bindgen, whose exports the backend never sees.
  if (!lockFile && manifest) {
    const fresh = path.join(env.CARGO_TARGET_DIR, "limonite-lock", "fresh", "Cargo.lock");
    if (!fs.existsSync(fresh) || fs.statSync(fresh).mtimeMs < fs.statSync(manifest).mtimeMs) {
      fs.mkdirSync(path.dirname(fresh), { recursive: true });
      const g = spawnSync("cargo", ["+nightly-2026-11-24", "generate-lockfile", "--config", `resolver.lockfile-path=${JSON.stringify(fresh)}`], { encoding: "utf8", stdio: ["inherit", "inherit", "pipe"] });
      if (g.status !== 0) { process.stderr.write(g.stderr); process.exit(g.status ?? 1); }
    }
    lockFile = fresh;
  }
  const lock = lockFile ? fs.readFileSync(lockFile, "utf8") : "";
  for (const d of DROP_INS) {
    const esc = (x) => x.replace(/[.-]/g, (c) => "\\" + c);
    const locked = [...lock.matchAll(new RegExp(`name = "${esc(d.name)}"\\nversion = "(${esc(d.series)}\\.\\d+)"`, "g"))].map((m) => m[1]);
    // (only for a crate in the project's graph, as its lockfile says: cargo warns of every patch it doesn't use. With
    // no lockfile yet, every one: the first build may need it)
    if (lock && !locked.length && !new RegExp(`name = "${esc(d.name)}"\n`).test(lock)) continue;
    const ver = locked.sort((a, b) => +a.split(".").pop() - +b.split(".").pop()).pop() ?? d.own;
    const dir = path.join(env.CARGO_TARGET_DIR, "limonite-patches", `${d.name}-${ver}`);
    const src = path.join(ROOT, d.dir);
    // copied again when the drop-in differs: another Limonite (a release, then a checkout, in one project: an older
    // one's copy is not newer than the other's), or a change to it. The copy says where it came from and how new that was
    const want = fs.readFileSync(path.join(src, "Cargo.toml"), "utf8").replace(new RegExp(`^version = "${esc(d.own)}"`, "m"), `version = "${ver}"`);
    const toml = path.join(dir, "Cargo.toml"), stampFile = path.join(dir, ".limonite-source");
    const newest = (p) => Math.max(...fs.readdirSync(p, { recursive: true }).map((f) => fs.statSync(path.join(p, String(f))).mtimeMs));
    const stamp = `${src}\n${newest(src)}\n`;
    if (!(fs.existsSync(toml) && fs.readFileSync(toml, "utf8") === want && fs.existsSync(stampFile) && fs.readFileSync(stampFile, "utf8") === stamp)) {
      fs.rmSync(dir, { recursive: true, force: true });
      fs.cpSync(src, dir, { recursive: true });
      fs.writeFileSync(toml, want);
      fs.writeFileSync(stampFile, stamp);
    }
    PATCHES.push("--config", `patch.crates-io.${d.name}.path=${JSON.stringify(dir)}`);
  }
  // patched builds resolve into a lockfile of their own, started from the project's (same versions), so the project's
  // Cargo.lock never gets the patch entries
  const ours = path.join(env.CARGO_TARGET_DIR, "limonite-lock", "Cargo.lock"), base = path.join(env.CARGO_TARGET_DIR, "limonite-lock", "project.lock");
  fs.mkdirSync(path.dirname(ours), { recursive: true });
  if (lock && !(fs.existsSync(base) && fs.readFileSync(base, "utf8") === lock)) { fs.writeFileSync(base, lock); fs.writeFileSync(ours, lock); }
  PATCHES.push("--config", `resolver.lockfile-path=${JSON.stringify(ours)}`);
}
const r = await cargoRun(["+nightly-2026-11-24", ...PATCHES, ...(cmd === "test" ? ["build", "--tests", "--keep-going"] : ["build"]), "--target", "wasm32-unknown-unknown", "--release", "--message-format=json-render-diagnostics", ...opts.filter((o) => !(cmd === "test" && o === "--no-fail-fast"))], { env, stdio: ["inherit", "pipe", "inherit"] }, "js");
// for tests, run the binaries that built even if another one did not (`--keep-going`: one test binary that does not
// compile, such as one that assumes 64-bit pointers, does not stop the others from being built; `--no-fail-fast` is
// accepted, as every binary runs anyway)
if (r.status !== 0 && cmd !== "test") process.exit(r.status ?? 1);
if (r.status !== 0) console.error("limonite: some test binaries did not build; running the ones that did");
const artifacts = r.stdout.split("\n").filter(Boolean).map((l) => JSON.parse(l)).filter((m) => m.reason === "compiler-artifact");
const exes = artifacts.filter((m) => m.executable && (cmd === "test") === !!m.profile?.test);
// a library for JS (crate-type cdylib, as for wasm-bindgen): the module of its exports, and their TypeScript
// declarations, which the backend writes next to the .wasm file cargo expects
const libs = cmd === "build" || cmd === "size" ? artifacts.filter((m) => m.target.kind.includes("cdylib") && !m.package_id.includes("registry+") && m.filenames.some((f) => f.endsWith(".wasm"))) : [];
if (exes.length === 0 && libs.length === 0) { console.error(cmd === "build" ? "limonite: no binary or cdylib target was built" : "limonite: no binary target was built"); process.exit(1); }
const out = path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "js");
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(path.join(ROOT, "runtime/rt.js"), path.join(out, "rt.js"));
// (source maps) the runtime maps to itself, on the debugger's ignore list: stepping goes over its helpers
if (process.env.LIMONITE_SOURCE_MAP) {
  const rt = fs.readFileSync(path.join(out, "rt.js"), "utf8"), n = rt.split("\n").length;
  fs.writeFileSync(path.join(out, "rt.js.map"), JSON.stringify({ version: 3, file: "rt.js", sources: ["rt.js"], sourcesContent: [rt], names: [], mappings: ["AAAA", ...Array(n - 1).fill("AACA")].join(";"), ignoreList: [0] }));
  // (and DevTools' formatters for Rust's values, runtime/rt-debug.js)
  fs.writeFileSync(path.join(out, "rt.js"), rt + fs.readFileSync(path.join(ROOT, "runtime/rt-debug.js"), "utf8") + "//# sourceMappingURL=rt.js.map\n");
} else fs.rmSync(path.join(out, "rt.js.map"), { force: true });
// the chunks written beside the modules (writeModule)
const chunkFiles = [];
for (const m of libs) {
  const w = m.filenames.find((f) => f.endsWith(".wasm")), name = path.basename(w, ".wasm");
  // the backend puts the TypeScript declarations in a comment at the end (compiler/src/lib.rs, link)
  const text = fs.readFileSync(w, "utf8"), at = text.lastIndexOf("\n/* limonite:d.ts\n");
  writeModule(at < 0 ? text : text.slice(0, at) + "\n", path.join(out, name + ".js"));
  const dts = at >= 0;
  if (dts) fs.writeFileSync(path.join(out, name + ".d.ts"), text.slice(at + "\n/* limonite:d.ts\n".length).replace(/\*\/\n$/, "")); else fs.rmSync(path.join(out, name + ".d.ts"), { force: true });
  console.error(`limonite: wrote ${path.relative(process.cwd(), path.join(out, name + ".js"))}${dts ? " and its .d.ts" : ""}`);
}
// one library: the folder is its package (`import { f } from "<name>"` once linked or copied into node_modules)
const pkg = { type: "module" };
if (libs.length === 1 && exes.length === 0) { const n = path.basename(libs[0].filenames.find((f) => f.endsWith(".wasm")), ".wasm"); Object.assign(pkg, { name: libs[0].target.name, exports: { ".": { types: `./${n}.d.ts`, default: `./${n}.js` }, "./rt.js": "./rt.js" }, types: `./${n}.d.ts` }); }
fs.writeFileSync(path.join(out, "package.json"), JSON.stringify(pkg, null, 2) + "\n");
// a module the backend split (compiler/src/module.rs, split_points): its chunks follow it, and its last line says
// where each is, in bytes. Each goes into a file of its own beside it; the name the backend gave the module itself
// (`__limonite_main__`, in the chunks' imports and file names) becomes the file's.
function writeModule(text, file) {
  const buf = Buffer.isBuffer(text) ? text : Buffer.from(text);
  const mark = Buffer.from("\n//limonite:chunks ");
  const at = buf.lastIndexOf(mark);
  const stem = path.basename(file, ".js"), fix = (t) => t.replaceAll("__limonite_main__", stem);
  let end = at < 0 ? buf.length : at;
  const parts = [];
  if (at >= 0) {
    const index = Object.entries(JSON.parse(buf.subarray(at + mark.length).toString("utf8").trim()));
    for (const [name, len] of index.slice().reverse()) { parts.unshift([name, buf.subarray(end - len, end).toString("utf8")]); end -= len; }
  }
  // (source maps) the locations the markers name, at the end of the module's own text
  let main = fix(buf.subarray(0, end).toString("utf8")), locs = null;
  const li = main.lastIndexOf("\n//limonite:locs ");
  if (li >= 0) { locs = JSON.parse(main.slice(li + "\n//limonite:locs ".length).trim()); main = main.slice(0, li) + "\n"; }
  const write = (f, t) => { if (locs) { const m = sourceMap(t, path.basename(f), locs); t = m.code + `//# sourceMappingURL=${path.basename(f)}.map\n`; fs.writeFileSync(f + ".map", m.map); } fs.writeFileSync(f, t); };
  write(file, main);
  for (const [name, t] of parts) { const f = path.join(path.dirname(file), fix(name)); write(f, fix(t)); chunkFiles.push(f); }
}

// every package of the build by `<name>-<version>`: its folder (for source maps of trimmed paths), asked of cargo once
let pkgDirs = null;
function packageDirs() {
  if (pkgDirs) return pkgDirs;
  pkgDirs = new Map();
  const r = spawnSync("cargo", ["+nightly-2026-11-24", ...PATCHES, "metadata", "--format-version", "1"], { encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status === 0) for (const p of JSON.parse(r.stdout).packages) pkgDirs.set(`${p.name}-${p.version}`, path.dirname(p.manifest_path));
  return pkgDirs;
}

// A module's markers (`/*@@n*/`: where the Rust line `locs[n]` starts, compiler/src/cg.rs `mark`) as a source map
// (version 3), and its text without them. A marker on a line of its own takes the line with it, and maps to the code
// after it. Sources are the files' remapped names; their text is in the map when the file is found (the program's,
// its crates' from paths), not for Rust's own library.
function sourceMap(text, file, locs) {
  const b64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const vlq = (n) => { let v = n < 0 ? (-n << 1) | 1 : n << 1, s = ""; do { let d = v & 31; v >>>= 5; if (v) d |= 32; s += b64[d]; } while (v); return s; };
  const sources = [], sourceIdx = new Map(), parsed = locs.map((l) => { const m = /^(.*):(\d+):(\d+)$/.exec(l); return m ? [m[1], +m[2] - 1, +m[3]] : null; });
  const lines = [[]];
  let out = "", at = 0;
  const re = /\/\*@@(\d+)\*\/;?/g;
  let m;
  while ((m = re.exec(text))) {
    let start = m.index, stop = m.index + m[0].length;
    const lineStart = text.lastIndexOf("\n", start - 1) + 1;
    // alone on its line: the line goes, and the mapping is the next line's code
    if (/^[ \t]*$/.test(text.slice(lineStart, start)) && text[stop] === "\n") { start = lineStart; stop += 1; }
    const chunk = text.slice(at, start);
    out += chunk;
    for (const c of chunk) if (c === "\n") lines.push([]);
    at = stop;
    const loc = parsed[+m[1]];
    if (!loc) continue;
    if (!sourceIdx.has(loc[0])) { sourceIdx.set(loc[0], sources.length); sources.push(loc[0]); }
    // the generated column: where the code starts on this output line (past its indentation when the marker was alone)
    const lastNl = out.lastIndexOf("\n");
    let col = out.length - lastNl - 1;
    if (start === text.lastIndexOf("\n", m.index - 1) + 1) { const ind = /^[ \t]*/.exec(text.slice(stop))[0].length; col = ind; }
    lines[lines.length - 1].push([col, sourceIdx.get(loc[0]), loc[1], loc[2]]);
  }
  out += text.slice(at);
  for (const c of text.slice(at)) if (c === "\n") lines.push([]);
  // every line of a function maps somewhere: a line without a marker is part of the Rust line before it (one Rust line
  // is often several lines of JS; an unmapped one shows the debugger the JS). A function, class or comment at the start
  // of a line ends what is carried.
  const outLines = out.split("\n");
  let carry = null;
  for (let i = 0; i < outLines.length && i < lines.length; i++) {
    if (/^(function|class|\/\/|export|import|const|let|async function)\b/.test(outLines[i])) carry = null;
    if (lines[i].length) { carry = lines[i].reduce((a, b) => (b[0] > a[0] ? b : a)); continue; }
    if (carry && outLines[i].trim()) lines[i].push([/^[ \t]*/.exec(outLines[i])[0].length, carry[1], carry[2], carry[3]]);
  }
  let prev = [0, 0, 0], mappings = [];
  for (const segs of lines) {
    let pc = 0;
    const seen = new Set();
    mappings.push(segs.sort((a, b) => a[0] - b[0]).filter((s) => !seen.has(s[0]) && seen.add(s[0])).map((s) => { const r = vlq(s[0] - pc) + vlq(s[1] - prev[0]) + vlq(s[2] - prev[1]) + vlq(s[3] - prev[2]); pc = s[0]; prev = [s[1], s[2], s[3]]; return r; }).join(","));
  }
  const content = (name) => {
    // (a dependency's path as trim-paths gives it, `/cargo/deps/<name>-<version>/..` or `/cargo/registry/<hash>/..`:
    // that package's folder, from cargo metadata)
    const dep = /^\/cargo\/(?:deps|registry\/[^/]+)\/([^/]+)\/(.*)$/.exec(name);
    const tries = dep ? [packageDirs().get(dep[1])].filter(Boolean).map((d) => path.join(d, dep[2]))
      : name.startsWith("~/") ? [path.join(os.homedir(), name.slice(2))] : path.isAbsolute(name) ? [name] : [path.resolve(process.cwd(), name), path.resolve(ROOT, name)];
    for (const f of tries) { try { return fs.readFileSync(f, "utf8"); } catch {} }
    return null;
  };
  // (the backend said where lines start, and none was found: its markers were lost on the way)
  if (sources.length === 0 && locs.length > 0 && /\bfunction\b/.test(out)) console.error(`warning: limonite: ${file}'s source map has no mappings (the backend's markers did not reach the output)`);
  // Rust's own library: listed for the debugger to step over and leave out of stack traces
  const ignoreList = sources.map((s, i) => (/^(library\/|\/rustc\/)/.test(s) ? i : -1)).filter((i) => i >= 0);
  return { code: out, map: JSON.stringify({ version: 3, file, sources, sourcesContent: sources.map(content), names: [], mappings: mappings.join(";"), ignoreList }) };
}
const files = exes.map((m) => { const f = path.join(out, m.target.name + (cmd === "test" ? `-${m.target.kind[0]}-test` : "") + ".js"); writeModule(fs.readFileSync(m.executable), f); return f; });
// `#[wasm]` functions (crates/limonite-wasm): the crates whose stubs are in the output, built a second time to wasm
if (!(await wasmPieces([...files, ...chunkFiles, ...libs.map((m) => path.join(out, path.basename(m.filenames.find((f) => f.endsWith(".wasm")), ".wasm") + ".js"))]))) process.exit(1);
if (cmd === "size") {
  const zlib = await import("node:zlib");
  for (const m of [...exes, ...libs]) {
    const rows = JSON.parse(fs.readFileSync(path.join(report, m.target.name.replaceAll("-", "_") + ".json"), "utf8"));
    const total = rows.reduce((a, r) => a + r.bytes, 0), all = zlib.brotliCompressSync(rows.map((r) => r.text).join("")).length;
    console.log(`${m.target.name}: ${(total / 1024).toFixed(1)} KB of JS before minifying, ${(all / 1024).toFixed(1)} KB brotli`);
    for (const r of rows.sort((a, c) => c.bytes - a.bytes)) console.log(`  ${r.crate.padEnd(24)} ${(r.bytes / 1024).toFixed(1).padStart(7)} KB  ${(100 * r.bytes / total).toFixed(0).padStart(3)}%`);
    const gf = path.join(report, m.target.name.replaceAll("-", "_") + ".graph.json");
    if ((why || heavy) && fs.existsSync(gf)) explain(JSON.parse(fs.readFileSync(gf, "utf8")), why, heavy);
  }
} else if (cmd === "test") {
  let bad = 0;
  // LIMONITE_TEST_JOBS=n: each binary's tests split between n processes at once (each runs every n-th test, rt.js
  // $testMain), their outputs printed one after another when all have finished; libtest's threads, as processes
  const shards = Math.max(1, Number.parseInt(process.env.LIMONITE_TEST_JOBS ?? "1", 10) || 1);
  // a test that never finishes must not stall everything: the binary gets a time limit
  const limit = Number(process.env.LIMONITE_TEST_TIMEOUT ?? 300) * 1000;
  const timedOut = (f) => console.log(`\nlimonite: ${path.basename(f)} did not finish in ${limit / 1000} s; the test named last above is the one still running (LIMONITE_TEST_TIMEOUT sets the limit)`);
  for (const f of files) {
    console.log(`\n     Running ${path.relative(process.cwd(), f)}`);
    if (shards === 1) {
      const t = spawnSync("node", [f, ...args], { stdio: "inherit", cwd: process.cwd(), timeout: limit });
      if (t.error?.code === "ETIMEDOUT") timedOut(f);
      if (t.status !== 0) bad++;
      continue;
    }
    const runs = await Promise.all(Array.from({ length: shards }, (_, k) => new Promise((done) => {
      const c = spawn("node", [f, ...args], { cwd: process.cwd(), env: { ...process.env, LIMONITE_TEST_SHARD: `${k}/${shards}` } });
      let out = "", late = false;
      c.stdout.on("data", (d) => (out += d)); c.stderr.on("data", (d) => (out += d));
      const timer = setTimeout(() => { late = true; c.kill("SIGKILL"); }, limit);
      c.on("close", (code) => { clearTimeout(timer); done({ out, code, late }); });
    })));
    for (const r of runs) { process.stdout.write(r.out); if (r.late) timedOut(f); if (r.code !== 0) bad++; }
  }
  // (not process.exit: to a pipe, the output just written would be cut short; the process ends once it is out)
  process.exitCode = bad ? 101 : 0;
} else if (cmd === "build") {
  console.error(files.map((f) => "wrote " + path.relative(process.cwd(), f)).join("\n"));
  if (policy) {
    let denied = 0;
    for (const m of [...exes, ...libs]) {
      const gf = path.join(report, m.target.name.replaceAll("-", "_") + ".graph.json");
      if (fs.existsSync(gf)) denied += checkPolicy(JSON.parse(fs.readFileSync(gf, "utf8")), policy);
    }
    if (denied) { console.error(`limonite: ${denied} denied runtime area(s) reached (package.metadata.limonite.deny)`); process.exit(1); }
  }
}
else process.exit(spawnSync("node", [files[0], ...args], { stdio: "inherit" }).status ?? 1);

// ---- `limonite size --why` / `--heavy`: the call graph the backend recorded (compiler/src/module.rs, JS_REPORT)
function explain(g, why, heavy) {
  const out = new Map();
  for (const [a, b] of g.edges) { if (!out.has(a)) out.set(a, []); out.get(a).push(b); }
  const kb = (b) => (b / 1024).toFixed(1) + " KB";
  const size = (n) => g.fns[n]?.bytes ?? 0;
  // everything reachable from the roots, skipping `without` (what goes if it were not needed)
  const reach = (without) => {
    const seen = new Set(), parent = new Map(), q = [];
    for (const r of g.roots) if (r !== without && !seen.has(r)) { seen.add(r); q.push(r); }
    for (let i = 0; i < q.length; i++) for (const c of out.get(q[i]) ?? []) if (c !== without && !seen.has(c)) { seen.add(c); parent.set(c, q[i]); q.push(c); }
    return { seen, parent };
  };
  const all = reach(null);
  const total = [...all.seen].reduce((a, n) => a + size(n), 0);
  const retained = (n) => { const r = reach(n); let b = 0; for (const x of all.seen) if (!r.seen.has(x)) b += size(x); return b; };
  const label = (n) => { const f = g.fns[n] ?? {}; return `${f.path ?? n}  (${f.crate ?? "?"}, ${f.loc ?? "?"})`; };
  if (why) {
    const hits = [...all.seen].filter((n) => n.includes(why) || (g.fns[n]?.path ?? "").includes(why) || g.fns[n]?.crate === why);
    if (!hits.length) { console.log(`\n--why ${why}: nothing reachable matches`); return; }
    // the matches that retain the most first; at most 8 chains
    const ranked = hits.map((n) => [n, retained(n)]).sort((a, b) => b[1] - a[1]);
    console.log(`\n--why ${why}: ${hits.length} reachable function(s) match; removing each would save:`);
    for (const [n, r] of ranked.slice(0, 8)) {
      const chain = []; for (let x = n; x !== undefined; x = all.parent.get(x)) chain.unshift(x);
      console.log(`\n  ${kb(r)}  ${label(n)}`);
      for (const [i, x] of chain.entries()) console.log(`    ${i === 0 ? "from" : "  ->"} ${label(x)}`);
    }
  }
  if (heavy) {
    console.log(`\n--heavy: what each function retains (bytes that would go if it were not needed), of ${kb(total)}:`);
    const ranked = [...all.seen].filter((n) => !g.roots.includes(n)).map((n) => [n, retained(n)]).sort((a, b) => b[1] - a[1]).slice(0, heavy);
    for (const [n, r] of ranked) {
      // the nearest caller outside the standard library: where your code (or a dependency) asks for it
      let x = all.parent.get(n); while (x && ["core", "std", "alloc"].includes(g.fns[x]?.crate)) x = all.parent.get(x);
      console.log(`  ${kb(r).padStart(9)}  ${label(n)}${x ? `\n             asked for by ${label(x)}` : ""}`);
    }
  }
}

// ---- runtime areas a package can say it avoids (`[package.metadata.limonite] avoid`/`deny`): what matches each in the
// output, and what to use instead
function areas() { return {
  "float-format": { match: ["core::fmt::float", "flt2dec"], help: "port::number_to_string uses JS's String(n) on the web" },
  "float-parse": { match: ["dec2flt"], help: "port::string_to_number uses JS's Number(s) on the web" },
  "debug-escape": { match: ["escape_debug", "<str as std::fmt::Debug>::fmt", "<char as std::fmt::Debug>::fmt"], help: "a derived Debug on a type holding a String escapes it; write Debug by hand with f.write_str" },
  "sort": { match: ["core::slice::sort"], help: "port::sort_by_key is a small stable sort on the web" },
  "hash-map": { match: ["std::hash::random", "std::collections::hash", "hashbrown"], help: "port::Map is a JS Map on the web" },
  "fmt": { match: ["core::fmt::Formatter::pad", "core::fmt::write"], help: "format!/to_string pull in Rust's formatter; build strings with push_str" },
}; }
function checkPolicy(g, policy) {
  const out = new Map();
  for (const [a, b] of g.edges) { if (!out.has(a)) out.set(a, []); out.get(a).push(b); }
  const seen = new Set(), parent = new Map(), q = [];
  for (const r of g.roots) if (!seen.has(r)) { seen.add(r); q.push(r); }
  for (let i = 0; i < q.length; i++) for (const c of out.get(q[i]) ?? []) if (!seen.has(c)) { seen.add(c); parent.set(c, q[i]); q.push(c); }
  // the dependency's own code, not the standard library's (a source file outside library/)
  const ours = (n) => { const f = g.fns[n]; return f && !["core", "std", "alloc", "(constants)"].includes(f.crate) && f.loc && !f.loc.startsWith("library/"); };
  let denied = 0;
  for (const area of [...new Set([...policy.avoid, ...policy.deny])]) {
    const a = areas()[area];
    if (!a) { console.error(`limonite: unknown runtime area "${area}" in package.metadata.limonite (known: ${Object.keys(areas()).join(", ")})`); continue; }
    const hits = [...seen].filter((n) => a.match.some((m) => (g.fns[n]?.path ?? n).includes(m)));
    if (!hits.length) continue;
    const deny = policy.deny.includes(area);
    if (deny) denied++;
    // the shortest chain to any hit, shown from the last frame in the package's own code
    let best = null;
    for (const h of hits) { const c = []; for (let x = h; x !== undefined; x = parent.get(x)) c.unshift(x); if (!best || c.length < best.length) best = c; }
    const k = best.findLastIndex(ours);
    const shown = k >= 0 ? best.slice(k) : best;
    const at = (n) => { const f = g.fns[n] ?? {}; return `${f.path ?? n}${f.loc ? ` (${f.loc})` : ""}`; };
    console.error(`${deny ? "error" : "warning"}: ${area} reached from ${at(shown[0])}`);
    for (const n of shown.slice(1)) console.error(`    -> ${at(n)}`);
    console.error(`  = help: ${a.help}`);
  }
  return denied;
}

// ---- `#[wasm]` functions (crates/limonite-wasm): each stub in the JS output names its crate's module,
// `wasmFunction(new URL("<crate>.wasm", import.meta.url), ..)`. Only crates named so get the second build: their
// library, with LLVM to wasm32-unknown-unknown as a cdylib, under `--cfg limonite_wasm` (and `--cfg limonite`, so that the
// dependency graph and its drop-ins are the JS build's). `<crate>.wasm` and the glue go next to the JS output.
// Returns false when a build failed.
// LIMONITE_PROGRESS=1 (lazuli-cli): while cargo builds, each unit it finishes as a line on stderr,
// `limonite:progress {"phase":"js"|"wasm","done":n,"total":n|null,"unit":"<crate>"}` (total: from cargo's unit graph, which
// needs nightly, as limonite does). Otherwise cargo runs as it always has (spawnSync).
async function cargoRun(args, o, phase) {
  if (!process.env.LIMONITE_PROGRESS) return spawnSync("cargo", args, { ...o, encoding: "utf8", maxBuffer: 1 << 28 });
  const at = args.findIndex((a) => a === "build" || a === "rustc");
  const g = spawnSync("cargo", [...args.slice(0, at + 1), "--unit-graph", "-Z", "unstable-options", ...args.slice(at + 1).filter((a) => !a.startsWith("--message-format") && a !== "--keep-going")], { env: o.env, encoding: "utf8", maxBuffer: 1 << 28 });
  let total = null;
  try { total = JSON.parse(g.stdout).units.length; } catch {}
  const tell = (done, unit) => process.stderr.write("limonite:progress " + JSON.stringify({ phase, done, total, unit }) + "\n");
  tell(0, null);
  return await new Promise((resolve) => {
    const c = spawn("cargo", args, { env: o.env, stdio: ["ignore", "pipe", "pipe"] });
    let out = "", err = "", rest = "", done = 0;
    // cargo's own messages, whole lines at a time (so they and the progress lines do not cut into each other), without
    // its notes that a patch of limonite's was not needed (each build carries the patches every crate could need)
    const forward = o.stdio?.[2] === "inherit";
    let erest = "", skip = 0;
    const errLine = (l) => {
      if (/^warning: patch `.*` was not used in the crate graph$/.test(l)) return;
      if (l.startsWith("help: Check that the patched package version")) { skip = 3; return; }
      if (skip > 0) { skip--; return; }
      process.stderr.write(l + "\n");
    };
    c.stdout.setEncoding("utf8");
    c.stdout.on("data", (d) => {
      out += d;
      const lines = (rest + d).split("\n");
      rest = lines.pop();
      for (const l of lines) {
        if (!l.includes('"reason":"compiler-artifact"') && !l.includes('"reason":"build-script-executed"')) continue;
        // (a package id is `<source>#<name>@<version>`, or `<source>/<name>#<version>`)
        try { const m = JSON.parse(l), [src, v = ""] = m.package_id.split("#"); tell(++done, v.includes("@") ? v.split("@")[0] : src.split("/").pop()); } catch {}
      }
    });
    c.stderr.setEncoding("utf8");
    c.stderr.on("data", (d) => {
      err += d;
      if (!forward) return;
      const lines = (erest + d).split("\n");
      erest = lines.pop();
      lines.forEach(errLine);
    });
    c.on("close", (status) => { if (forward && erest) errLine(erest); resolve({ status, stdout: out, stderr: forward ? "" : err }); });
  });
}

async function wasmPieces(outputs) {
  const names = new Set();
  for (const f of outputs) {
    if (!fs.existsSync(f)) continue;
    for (const m of fs.readFileSync(f, "utf8").matchAll(/wasmFunction(?:\$\d+)?\(new URL\("([A-Za-z0-9_]+)\.wasm", import\.meta\.url\), "limonite_wasm_/g)) names.add(m[1]);
  }
  if (names.size === 0) return true;
  fs.copyFileSync(path.join(ROOT, "crates/limonite-wasm/js/limonite-wasm.js"), path.join(out, "limonite-wasm.js"));
  // cargo options that pick the same packages and features as the JS build
  const pass = [];
  for (let i = 0; i < opts.length; i++) {
    const o = opts[i];
    if (["--offline", "--frozen", "--locked", "--no-default-features", "--all-features"].includes(o) || o.startsWith("--features=") || o.startsWith("--manifest-path=")) pass.push(o);
    else if (["--features", "-F", "--manifest-path"].includes(o)) pass.push(o, opts[++i]);
  }
  // (its messages only when it fails: otherwise they are cargo's notes about limonite's patches)
  const meta = spawnSync("cargo", ["+nightly-2026-11-24", ...PATCHES, "metadata", "--format-version", "1", ...pass.filter((o, i) => ["--offline", "--frozen", "--locked", "--manifest-path"].includes(o) || o.startsWith("--manifest-path=") || pass[i - 1] === "--manifest-path")], { env: process.env, encoding: "utf8", maxBuffer: 1 << 28 });
  if (meta.status !== 0) { process.stderr.write(meta.stderr ?? ""); console.error("limonite: cargo metadata failed, so the #[wasm] crates cannot be found"); return false; }
  const pkgs = JSON.parse(meta.stdout).packages;
  const flags = [
    "--cfg=limonite", "--cfg=limonite_wasm", '--cfg=getrandom_backend="custom"', ...callerFlags.filter(Boolean),
  ];
  const wenv = {
    ...process.env, ...TRIM_PATHS, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f"),
    CARGO_TARGET_DIR: path.resolve(process.env.CARGO_TARGET_DIR ?? "target", "wasm-build"),
    // cargo's release profile, without debug info. Neither LTO nor one codegen unit, though they save ~3%: when one
    // LLVM module holds both declarations of a `js:` import declared twice with different signatures (port has
    // some), LLVM turns the call into a trap; split, the link reports it as an undefined symbol (the error below)
    CARGO_PROFILE_RELEASE_LTO: "false", CARGO_PROFILE_RELEASE_DEBUG: "false",
    CARGO_PROFILE_RELEASE_STRIP: "true", CARGO_PROFILE_RELEASE_PANIC: "abort",
  };
  // what only JS has, reached from a #[wasm] function: `js:` imports (port's web side, wasm-bindgen's drop-in)
  const jsOnly = (imports) => {
    console.error(`error: the wasm build reaches what only JS has, so these #[wasm] functions cannot run as WebAssembly:`);
    for (const i of [...new Set(imports)].slice(0, 8)) console.error(`    ${i.length > 100 ? i.slice(0, 100) + "..." : i}`);
    console.error("  = help: a #[wasm] function's body, and what it calls, must be plain Rust: no JS imports, and no port types or\n          functions whose web side is JS (the wasm build is compiled with --cfg limonite, as the JS build is)");
  };
  for (const name of names) {
    const pkg = pkgs.find((p) => p.targets.some((t) => t.kind.some((k) => ["lib", "rlib", "cdylib", "dylib", "staticlib"].includes(k)) && t.name.replaceAll("-", "_") === name));
    if (!pkg) { console.error(`limonite: the output calls #[wasm] functions of crate ${name}, but no package has a library of that name`); return false; }
    console.error(`limonite: building ${pkg.name}'s #[wasm] functions to wasm32-unknown-unknown`);
    const r = await cargoRun(["+nightly-2026-11-24", ...PATCHES, "rustc", "-p", `${pkg.name}@${pkg.version}`, "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown", "--release", "--message-format=json-render-diagnostics", ...pass], { env: wenv }, "wasm");
    if (r.status !== 0) {
      const undef = [...r.stderr.matchAll(/undefined symbol: (js:[^\n]*)/g)].map((m) => m[1]);
      if (undef.length) jsOnly(undef); else process.stderr.write(r.stderr);
      console.error(`limonite: the wasm build of ${pkg.name} (its #[wasm] functions) failed`);
      return false;
    }
    const art = r.stdout.split("\n").filter(Boolean).map((l) => JSON.parse(l)).filter((m) => m.reason === "compiler-artifact" && m.package_id === pkg.id).pop();
    const wasm = art?.filenames.find((f) => f.endsWith(".wasm"));
    if (!wasm) { console.error(`limonite: the wasm build of ${pkg.name} wrote no .wasm file`); return false; }
    const bytes = fs.readFileSync(wasm), mod = new WebAssembly.Module(bytes);
    // a #[wasm] function that reaches code only the JS build can run (a `js:` import of port or wasm-bindgen's
    // drop-in) would fail when instantiated; refuse it here, naming the import
    const bad = WebAssembly.Module.imports(mod).filter((i) => !(i.module === "limonite" && i.name === "panicked"));
    if (bad.length) { jsOnly(bad.map((i) => `${i.module}.${i.name}`)); return false; }
    const extra = WebAssembly.Module.exports(mod).filter((e) => e.name !== "memory" && !e.name.startsWith("limonite_wasm_")).map((e) => e.name);
    if (extra.length) console.error(`warning: ${name}.wasm also exports ${extra.slice(0, 5).join(", ")}${extra.length > 5 ? ", ..." : ""} (#[no_mangle] items of its dependencies), which keeps their code in it`);
    const dest = path.join(out, name + ".wasm");
    fs.writeFileSync(dest, bytes);
    const kb = (n) => (n / 1024).toFixed(1) + " KB";
    console.error(`limonite: wrote ${path.relative(process.cwd(), dest)} (${kb(bytes.length)}, ${kb(zlib.brotliCompressSync(bytes).length)} brotli) for its #[wasm] functions`);
  }
  return true;
}
