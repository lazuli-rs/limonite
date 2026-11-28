// Runs crates' own test suites (unit and integration tests, not doctests) natively with LLVM and as JS with
// `limonite test`, and compares the outcome of every test by name.
// node survey/suites.mjs [crate ...]   (default: every crate in survey/Cargo.toml)
// The native run is on the host (64-bit), so a test that depends on the pointer width may differ for that reason;
// such differences are listed, not hidden.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const here = path.dirname(new URL(import.meta.url).pathname), root = path.resolve(here, "..");
const work = path.join(here, "target/suites");
fs.mkdirSync(work, { recursive: true });
const lock = fs.readFileSync(path.join(here, "Cargo.lock"), "utf8");
const version = (name) => [...lock.matchAll(/\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"/g)].filter((m) => m[1] === name).map((m) => m[2]).pop();
const deps = [...fs.readFileSync(path.join(here, "Cargo.toml"), "utf8").split("[dependencies]")[1].matchAll(/^([a-z0-9_-]+)\s*=/gm)].map((m) => m[1]);
const names = process.argv.slice(2).length ? process.argv.slice(2) : deps;
const registry = fs.readdirSync(path.join(os.homedir(), ".cargo/registry/src")).map((d) => path.join(os.homedir(), ".cargo/registry/src", d));
// outcome of every test, from libtest's output: name -> ok | FAILED | ignored
const outcomes = (text) => {
  const m = new Map();
  for (const [, n, o] of text.matchAll(/^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)/gm)) { let k = n, i = 2; while (m.has(k)) k = `${n}#${i++}`; m.set(k, o); }
  return m;
};
const unusedDevDeps = { futures: ["tokio"] };
// dev-dependencies a crate's tests use but its published manifest leaves out (workspace crates of its repository),
// at the crate's own version: futures' tests use futures-test
// (`name@version` when the crate is not released with the same version: nom's tests use nom-language)
const missingDevDeps = { futures: ["futures-test"], nom: ["nom-language@0.1"] };
// files a published package leaves out though its tests name them: an empty one in their place (regex's
// `tests/lib.rs` has `mod fuzz;`, whose files are not published)
const stubFiles = { regex: ["tests/fuzz/mod.rs"] };
// crates whose test dependencies depend on the crate itself (nom-language on nom): patched to this copy, so there is
// one nom and not two
const selfPatch = ["nom"];
// features a crate's own CI tests with (both runs get them): futures requires all its stable features for its tests
const testFeatures = { time: ["default", "alloc", "formatting", "large-dates", "local-offset", "macros", "parsing", "quickcheck", "serde-human-readable", "serde-well-known", "std", "rand", "serde", "wasm-bindgen"], futures: ["std", "alloc", "async-await", "compat", "io-compat", "executor", "thread-pool", "bilock", "write-all-vectored", "unstable"] };
// test files left out, with the dev-dependency only they use: futures' tests/compat.rs runs a tokio 0.1 runtime
const removedTests = { futures: ["tests/compat.rs"] };
const rows = [];
for (const name of names) {
  const v = version(name);
  const src = registry.map((r) => path.join(r, `${name}-${v}`)).find((d) => fs.existsSync(d));
  if (!src) { rows.push([name, "no source", ""]); continue; }
  const dir = path.join(work, `${name}-${v}`);
  if (!fs.existsSync(dir)) fs.cpSync(src, dir, { recursive: true });
  // its own workspace, not part of the survey's; and without criterion, a benchmark library that is not used by tests
  // and whose plotting pulls in wasm-bindgen. Both runs use this same copy; done on every run (older copies too).
  {
    const toml = path.join(dir, "Cargo.toml"), t = fs.readFileSync(toml, "utf8");
    let u = t.replace(/^\[dev-dependencies\.criterion\]\n(?:[^\[\n][^\n]*\n)*/m, "").replace(/^criterion\s*=.*\n/m, "").replace(/"(?:dep:)?criterion(?:\/[^"]*)?",?\s*/g, "");
    // dev-dependencies only a removed test file uses (`removedTests`), and that cannot build for the web
    for (const d of unusedDevDeps[name] ?? []) u = u.replace(new RegExp(`^\\[dev-dependencies\\.${d}\\]\\n(?:[^\\[\\n][^\\n]*\\n)*`, "m"), "");
    for (const e of missingDevDeps[name] ?? []) { const [d, dv] = e.split("@"); if (!u.includes(`[dev-dependencies.${d}]`)) u = u.replace(/^\[dev-dependencies\./m, `[dev-dependencies.${d}]\nversion = "${dv ?? "=" + v}"\n\n[dev-dependencies.`); }
    if (selfPatch.includes(name) && !u.includes("[patch.crates-io]")) u += `\n[patch.crates-io]\n${name} = { path = "." }\n`;
    if (!/^\[workspace\]/m.test(u)) u += "\n[workspace]\n";
    if (u !== t) fs.writeFileSync(toml, u);
  }
  const run = (cmd, args, env = {}) => spawnSync(cmd, args, { cwd: dir, encoding: "utf8", maxBuffer: 1 << 28, timeout: 2400000, env: { ...process.env, ...env, CARGO_TERM_COLOR: "never" } });
  for (const t of stubFiles[name] ?? []) { const f = path.join(dir, t); if (!fs.existsSync(f)) { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, "// not in the published package: see stubFiles in survey/suites.mjs\n"); } }
  // emptied rather than deleted: the published manifest may name the file as a test target
  for (const t of removedTests[name] ?? []) fs.writeFileSync(path.join(dir, t), "// left out of the survey: see removedTests in survey/suites.mjs\n");
  const feats = testFeatures[name] ? ["--features", testFeatures[name].join(",")] : [];
  const native = run("cargo", ["+nightly-2026-11-24", "test", "--tests", "--no-fail-fast", ...feats], { CARGO_TARGET_DIR: path.join(dir, "target/native") });
  const want = outcomes(native.stdout + native.stderr);
  // tests of the host CPU's own code paths (memchr's aarch64 NEON, x86 SSE) exist only in the native build
  const hostOnly = [...want.keys()].filter((k) => /(^|::)(aarch64|x86_64|x86|neon|sse2|avx2|specialized::aarch64)(::|$)/.test(k));
  for (const k of hostOnly) want.delete(k);
  if (want.size === 0) { rows.push([name, "no tests run natively", (native.stderr.match(/error[^\n]*/) ?? [""])[0].slice(0, 120)]); continue; }
  const js = run("node", [path.join(root, "bin/limonite.mjs"), "test", "--no-fail-fast", ...feats]);
  const got = outcomes(js.stdout + js.stderr);
  if (got.size === 0 && js.error?.code === "ETIMEDOUT") { rows.push([name, "JS build too slow", "no result within the time limit (40 min, including building every dependency)"]); continue; }
  if (got.size === 0) { rows.push([name, "JS build fails", ((js.stderr.match(/error(\[\w+\])?:[^\n]*\n[^\n]*\n[^\n]*/) ?? [js.stderr.slice(-300)])[0]).replace(/\s+/g, " ").slice(0, 160)]); continue; }
  const same = [...want].filter(([k, o]) => got.get(k) === o).length;
  // why each failing test failed, from its section of the output
  const why = new Map([...(js.stdout + js.stderr).matchAll(/^---- (\S+) stdout ----\n([\s\S]*?)(?=^---- |^failures:$)/gm)].map((m) => [m[1], m[2]]));
  const unsupported = new Map();
  const diff = [];
  for (const [k, o] of want) {
    if (!got.has(k) || got.get(k) === o) continue;
    const u = (why.get(k) ?? "").match(/not supported by the JS backend: ([^\n]*)/);
    if (u) unsupported.set(u[1], (unsupported.get(u[1]) ?? 0) + 1); else diff.push(`${k}: ${o} -> ${got.get(k)}`);
  }
  const missing = [...want.keys()].filter((k) => !got.has(k));
  const jsErrors = (js.stdout.match(/error in the JS output/g) ?? []).length;
  rows.push([name, `${same} of ${want.size} same`, [hostOnly.length ? `${hostOnly.length} host-CPU tests left out` : "", diff.length ? `${diff.length} differ: ${diff.slice(0, 4).join("; ")}` : "", ...[...unsupported].map(([u, n]) => `${n} unsupported: ${u}`), missing.length ? `${missing.length} not run: ${missing.slice(0, 3).join(", ")}` : "", jsErrors > [...unsupported.values()].reduce((a, n) => a + n, 0) ? `${jsErrors} JS errors in all` : ""].filter(Boolean).join(" | ")]);
  fs.writeFileSync(path.join(dir, "js-test.log"), js.stdout + js.stderr);
  console.log(rows.at(-1).join("  "));
}
console.log("\n" + rows.map((r) => r[0].padEnd(22) + r[1].padEnd(22) + r[2]).join("\n"));
const tot = rows.map((r) => r[1].match(/^(\d+) of (\d+)/)).filter(Boolean);
console.log(`\n${tot.reduce((a, m) => a + +m[1], 0)} of ${tot.reduce((a, m) => a + +m[2], 0)} tests have the same outcome as LLVM, over ${tot.length} crates`);
