// node harness/run.mjs [filter]  -- compares LLVM, the JS backend and the handwritten JS for every program.
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { ROOT, oracle, compileJs, runJs, compare } from "./lib.mjs";
const filter = process.argv[2] ?? "";
const list = [...fs.readdirSync(path.join(ROOT, "programs")).map(f => "programs/" + f), ...fs.readdirSync(path.join(ROOT, "programs/panics")).map(f => "programs/panics/" + f), ...(fs.existsSync(path.join(ROOT, "tests")) ? fs.readdirSync(path.join(ROOT, "tests")).map(f => "tests/" + f) : [])]
  .filter(f => f.endsWith(".rs") && f.includes(filter));
// pending/: programs a change in progress is to make pass (docs/REFERENCES.md), run only when asked
// (`node harness/run.mjs pending/`); pending/loud/: programs the JS must stop on, with the error their first line
// names (`// loud: <text>`), however natively they run
if (filter.includes("pending")) for (const d of ["pending", "pending/loud"]) if (fs.existsSync(path.join(ROOT, d))) list.push(...fs.readdirSync(path.join(ROOT, d)).filter((f) => f.endsWith(".rs")).map((f) => d + "/" + f).filter((f) => f.includes(filter)));
const anyJs = fs.existsSync(path.join(ROOT, "jstests")) && fs.readdirSync(path.join(ROOT, "jstests")).some((f) => f.endsWith(".rs") && ("jstests/" + f).includes(filter));
const anyCrate = fs.existsSync(path.join(ROOT, "jscrates")) && fs.readdirSync(path.join(ROOT, "jscrates")).some((d) => ("jscrates/" + d).includes(filter));
if (list.length === 0 && !anyJs && !anyCrate) { console.error("no tests matched, nothing was checked"); process.exit(2); }
let bad = 0;
for (const f of list) {
  const src = path.join(ROOT, f), name = path.basename(f, ".rs"), out = path.join(ROOT, "build/out", name + ".js");
  const want = oracle(src);
  const c = compileJs(src, out);
  const got = c.kind === "ok" ? runJs(out) : c;
  const loud = f.startsWith("pending/loud/") ? (fs.readFileSync(src, "utf8").match(/^\/\/ loud: (.+)$/m) ?? [])[1] : undefined;
  const p = loud === undefined ? compare(want, got)
    : want.kind !== "ran" || want.code !== 0 ? [`the test itself fails under LLVM: ${(want.err ?? "").slice(0, 300)}`]
    : got.kind !== "ran" ? [`did not compile: ${(got.err ?? "").slice(0, 600)}`]
    : got.code !== 0 && got.err.includes(loud) ? [] : [`expected the JS to stop with "${loud}"; exit ${got.code}: ${got.err.slice(0, 600)}`];
  // only programs in panics/ may fail on purpose; anywhere else it means the test stopped early
  if (want.kind === "ran" && want.code !== 0 && !f.includes("panics/")) p.push(`the test itself fails under LLVM (exit ${want.code}): ${want.err.slice(0, 300)}`);
  const hand = src.replace(/\.rs$/, ".js");
  if (fs.existsSync(hand)) p.push(...compare(want, runJs(hand)).map(x => "handwritten JS: " + x));
  console.log(`${p.length ? "FAIL" : "ok  "} ${f}`);
  for (const x of p) console.log("     " + x.replaceAll("\n", "\n     "));
  bad += p.length > 0;
}
// programs that use the js crate (Promises, the DOM): no LLVM equivalent, so each is checked against its .out file
const jsList = fs.existsSync(path.join(ROOT, "jstests")) ? fs.readdirSync(path.join(ROOT, "jstests")).filter((f) => f.endsWith(".rs") && ("jstests/" + f).includes(filter)) : [];
let jsBad = 0;
if (jsList.length) {
  // the js crates must be built by the current backend against the current sysroot
  const lib = path.join(ROOT, "build/crates/libjs.rlib"), age = (f) => (fs.existsSync(f) ? fs.statSync(f).mtimeMs : Infinity);
  const backend = process.env.LIMONITE_BACKEND ?? path.join(ROOT, "compiler/target/debug", { darwin: "librustc_codegen_js.dylib", win32: "rustc_codegen_js.dll" }[process.platform] ?? "librustc_codegen_js.so");
  const sysroot = process.env.LIMONITE_SYSROOT ?? path.join(ROOT, "build/sysroot");
  const inputs = [backend, path.join(sysroot, "lib/rustlib/wasm32-unknown-unknown/lib"), ...fs.readdirSync(path.join(ROOT, "crates")).map((f) => path.join(ROOT, "crates", f))];
  // (and when they were built against another backend or std: build-crates.sh's for.txt)
  const forFile = path.join(ROOT, "build/crates/for.txt"), builtFor = fs.existsSync(forFile) ? fs.readFileSync(forFile, "utf8").trim() : "";
  if (!fs.existsSync(lib) || inputs.some((f) => age(f) > age(lib)) || builtFor !== `${backend} ${sysroot}`) {
    const r = spawnSync(path.join(ROOT, "build-crates.sh"), { encoding: "utf8" });
    if (r.status !== 0) { console.log("FAIL build-crates.sh\n" + r.stderr.slice(0, 1500)); process.exit(1); }
  }
}
for (const f of jsList) {
  const src = path.join(ROOT, "jstests", f), name = path.basename(f, ".rs"), out = path.join(ROOT, "build/out/js", name + ".js");
  const want = fs.readFileSync(src.replace(/\.rs$/, ".out"), "utf8");
  const c = compileJs(src, out, ["--extern", "js=" + path.join(ROOT, "build/crates/libjs.rlib"), "-L", path.join(ROOT, "build/crates")]);
  const p = [];
  if (c.kind !== "ok") p.push("does not compile: " + c.err.slice(0, 1500));
  else {
    const got = runJs(out);
    if (got.code !== 0) p.push(`exit code ${got.code}: ${got.err.slice(0, 600)}`);
    const a = want.split("\n"), b = got.out.split("\n"), i = a.findIndex((x, k) => x !== b[k]);
    if (i >= 0 || a.length !== b.length) p.push(`stdout differs from line ${i + 1} of ${a.length}\n  want ${a[i] ?? "(end)"}\n  got  ${b[i] ?? "(end)"}`);
  }
  console.log(`${p.length ? "FAIL" : "ok  "} jstests/${f}`);
  for (const x of p) console.log("     " + x.replaceAll("\n", "\n     "));
  jsBad += p.length > 0;
}
// cargo projects that use the JS drop-ins (wasm-bindgen-futures and the like), built with `limonite build`: checked against
// expected.out, and expected.code when the program should exit with another code than 0
const crateRoot = path.join(ROOT, "jscrates");
const crateList = fs.existsSync(crateRoot) ? fs.readdirSync(crateRoot).filter((d) => fs.existsSync(path.join(crateRoot, d, "Cargo.toml")) && ("jscrates/" + d).includes(filter)) : [];
for (const d of crateList) {
  const dir = path.join(crateRoot, d), p = [];
  const name = fs.readFileSync(path.join(dir, "Cargo.toml"), "utf8").match(/^name = "([^"]+)"/m)[1];
  let b = spawnSync("node", [path.join(ROOT, "bin/limonite.mjs"), "build", "--offline"], { cwd: dir, encoding: "utf8", timeout: 900000 });
  // (offline, the dependencies this machine already has; a fresh one, CI's, downloads them once)
  if (b.status !== 0 && /no matching package|failed to download|offline/.test(b.stderr)) b = spawnSync("node", [path.join(ROOT, "bin/limonite.mjs"), "build"], { cwd: dir, encoding: "utf8", timeout: 900000 });
  const out = path.join(dir, "target/js", name + ".js");
  if (b.status !== 0 || !fs.existsSync(out)) p.push("does not compile: " + (b.stderr || "").split("\n").filter((l) => /^error/.test(l)).slice(0, 5).join("\n"));
  else {
    // a library (its exports): its test.mjs imports the module and uses it
    const script = fs.existsSync(path.join(dir, "test.mjs")) ? path.join(dir, "test.mjs") : out;
    const r = spawnSync("node", [script], { cwd: dir, encoding: "utf8", timeout: 30000 });
    const want = fs.readFileSync(path.join(dir, "expected.out"), "utf8"), code = fs.existsSync(path.join(dir, "expected.code")) ? +fs.readFileSync(path.join(dir, "expected.code"), "utf8") : 0;
    if (r.status !== code) p.push(`exit code ${r.status} != ${code}: ${(r.stderr || "").slice(0, 600)}`);
    const a = want.split("\n"), c = r.stdout.split("\n"), i = a.findIndex((x, k) => x !== c[k]);
    if (i >= 0 || a.length !== c.length) p.push(`stdout differs from line ${i + 1} of ${a.length}\n  want ${a[i] ?? "(end)"}\n  got  ${c[i] ?? "(end)"}`);
  }
  console.log(`${p.length ? "FAIL" : "ok  "} jscrates/${d}`);
  for (const x of p) console.log("     " + x.replaceAll("\n", "\n     "));
  jsBad += p.length > 0;
}
if (jsList.length + crateList.length) console.log(`${jsList.length + crateList.length - jsBad} of ${jsList.length + crateList.length} match their expected output`);
if (list.length) console.log(`${list.length - bad} of ${list.length} agree`);
process.exit(bad || jsBad ? 1 : 0);
