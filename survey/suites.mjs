// Runs crates' own test suites (unit and integration tests, not doctests) natively with LLVM and as JS with
// `limonite test`, and compares the outcome of every test by name.
//
//   node survey/suites.mjs [crate ...] [--jobs N] [--report] [--strict]
//
// * Each crate's outcomes go to survey/target/results/<crate>.json, and the report to survey/target/REPORT.md, laid over
//   the committed survey/results and REPORT.md, which only the weekly workflow updates (SURVEY_COMMIT=1: its Linux
//   x86-64 is the one machine they come from). A result per crate:
//   how many tests ran natively and how many have the same outcome as JS, and every test that differs, with its
//   outcome in each and the first line of why it failed. Its logs stay in its work folder (native.log, js.log).
// * survey/expected.toml explains differences that are known (by design, or of the test setup); survey/REPORT.md
//   sorts every difference into explained (by category) and unexplained, and lists entries that no longer match a
//   difference (fixed, or the test renamed): remove those. The published figure is the raw one: same as native.
// * --from-logs: no runs; the results again from each crate's saved logs (native.log, js.log), then the report.
// * --report: no runs; the report again from the results (after editing expected.toml). --strict: exit 1 when a
//   difference is unexplained or an entry is stale (CI).
// * The native run is on the host (64-bit): a test that depends on the pointer width can differ for that reason
//   alone; expected.toml says so of each (category "pointer-width"). The host's OS and CPU decide which tests exist
//   natively too (Linux-only, x86-only): each result records its host, and an expected.toml entry for such tests says
//   on which (`hosts`). The weekly survey (survey.yml) runs on Linux x86-64; survey/linux.sh runs crates on Linux
//   locally, in a container, and the workflow takes crates by hand (`gh workflow run survey.yml -f crates="..."`).
// * Both runs are release builds (no debug assertions, no overflow checks), as limonite builds the JS: a test that
//   exists only with debug assertions, or checks an overflow panic, is absent or the same on both sides.
// * LIMONITE_SURVEY_WORK: the work folder (default survey/target/suites), several gigabytes of builds.
// * --jobs N: crates surveyed at once (default: half the CPU cores). Each has its own work folder, logs and result;
//   cargo's own parallelism is shared between them. Most of a crate's time is single-threaded (the backend compiles a
//   test binary on one thread, and its tests run one after another under Node), so this is what fills the cores.
//   Each test binary's tests are split between processes (limonite test's LIMONITE_TEST_JOBS), the crate's share of
//   the cores; the slowest crates (the last run's survey/target/timings.json) start first.
//   Beside others a crate's test binaries get `LIMONITE_TEST_TIMEOUT` of 300 s times N (unless it is set) and its run
//   twice the time; one that still times out with tests not run is surveyed again alone at the end, and its output
//   line says so, so that a loaded machine doesn't show up as a regression.
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const here = path.dirname(new URL(import.meta.url).pathname), root = path.resolve(here, "..");
const work = process.env.LIMONITE_SURVEY_WORK ?? path.join(here, "target/suites");
// results: the committed ones (survey/results and REPORT.md, the weekly workflow's, SURVEY_COMMIT=1) or, by default,
// a local run's (survey/target/results and REPORT.md), which the report lays over the committed ones crate by crate
const committedDir = path.join(here, "results"), commitMode = process.env.SURVEY_COMMIT === "1";
const resultsDir = commitMode ? committedDir : path.join(here, "target/results");
const reportFile = commitMode ? path.join(here, "REPORT.md") : path.join(here, "target/REPORT.md");
fs.mkdirSync(work, { recursive: true });
const lock = fs.readFileSync(path.join(here, "Cargo.lock"), "utf8");
const version = (name) => [...lock.matchAll(/\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"/g)].filter((m) => m[1] === name).map((m) => m[2]).pop();
const deps = [...fs.readFileSync(path.join(here, "Cargo.toml"), "utf8").split("[dependencies]")[1].matchAll(/^([a-z0-9_-]+)\s*=/gm)].map((m) => m[1]);
const argv = process.argv.slice(2);
// `--jobs N` (or `--jobs=N`): its number is not a crate name
const jobsAt = argv.indexOf("--jobs");
const jobsArg = jobsAt >= 0 ? argv[jobsAt + 1] : argv.find((a) => a.startsWith("--jobs="))?.slice(7);
const jobs = Math.max(1, Number.parseInt(jobsArg ?? "", 10) || Math.floor(os.availableParallelism() / 2));
const flags = argv.filter((a) => a.startsWith("--")), picked = argv.filter((a, i) => !a.startsWith("--") && !(jobsAt >= 0 && i === jobsAt + 1));
const reportOnly = flags.includes("--report"), strict = flags.includes("--strict"), fromLogs = flags.includes("--from-logs");
const names = picked.length ? picked : deps;
// cargo's downloaded sources (only runs need them: --report and --from-logs work without)
const registrySrc = path.join(process.env.CARGO_HOME ?? path.join(os.homedir(), ".cargo"), "registry/src");
const registry = fs.existsSync(registrySrc) ? fs.readdirSync(registrySrc).map((d) => path.join(registrySrc, d)) : [];
// outcome of every test, from libtest's output: name -> ok | FAILED | ignored
const outcomes = (text) => {
  const m = new Map();
  for (const [, n, o] of text.matchAll(/^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)/gm)) {
    // (not trybuild's own lines, `test tests/ui/x.rs ... ok`: files of one libtest test, `ui`, that its compile-fail
    // checks print in libtest's shape; plain on CI, coloured on a terminal. A libtest name has no `/`)
    if (n.includes("/")) continue;
    let k = n, i = 2; while (m.has(k)) k = `${n}#${i++}`; m.set(k, o);
  }
  return m;
};
const unusedDevDeps = { futures: ["tokio"] };
// dev-dependencies a crate's tests use but its published manifest leaves out (workspace crates of its repository),
// at the crate's own version: futures' tests use futures-test
// (`name@version` when the crate is not released with the same version: nom's tests use nom-language)
const missingDevDeps = { futures: ["futures-test"], nom: ["nom-language@0.1"], fixedbitset: ["wasm-bindgen-test@0.3"] };
// (fixedbitset's tests use wasm-bindgen-test on wasm targets, which its published manifest leaves out; Limonite's
// drop-in stands in for it)
// crates whose own `deny` lints reject this nightly (a deprecation, a new lint): both runs cap lints at warnings
const capLints = ["lazy_static"];
// flags for a crate's native build. nom's tests pull in rustix 0.37 (its published Cargo.lock; tempfile through
// proptest): on Linux, rustix's build script sees a nightly and puts `rustc_` attributes in its linux_raw backend,
// which the pinned nightly rejects; `rustix_use_libc` picks its libc backend, the one macOS builds anyway
const nativeFlags = { nom: ["--cfg=rustix_use_libc"] };
// crates whose published package has no tests: listed, not run
const noTests = { serde: "its published package has no tests (they live in its repository's workspace)", toml: "its published package has no tests (they live in its repository's workspace)" };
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

// the first line that says why a test failed, from its section of libtest's output: name -> one per failure in order
// (the same name in two test files: `name`, then `name#2`, as `outcomes` keys them)
const reasons = (text) => {
  const m = new Map();
  for (const [, name, body] of text.matchAll(/^---- (\S+) stdout ----\n([\s\S]*?)(?=^---- |^failures:$|^test result:)/gm)) {
    const lines = body.replace(/\x1b\[[0-9;]*m/g, "").split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("note:") && !l.startsWith("stack backtrace"));
    const msg = lines.find((l) => !/^thread '.*' panicked at /.test(l)) ?? lines[0] ?? "";
    m.set(name, [...(m.get(name) ?? []), msg.slice(0, 240)]);
  }
  return { get: (k) => { const [, base, n] = k.match(/^(.*?)(?:#(\d+))?$/); return m.get(base)?.[n ? n - 1 : 0] } };
};
// a result as committed: without the machine's own paths (cargo's registry, this checkout) in its messages, which would
// name the user's home folder and differ between machines
const resultText = (r) => JSON.stringify(r, null, 1).replace(/[^"\s]*\/registry\/src\/[^/"\s]+\//g, "<registry>/").replaceAll(root + "/", "<limonite>/") + "\n";
// how long each crate took, for scheduling the next run and finding where the time goes (survey/target/timings.json,
// not committed: a machine's own): wall time of the native side and of the JS side, and of the JS side's build (cargo's
// "Finished ... in"), the rest being its tests' run
const timingsFile = path.join(here, "target/timings.json");
const timings = fs.existsSync(timingsFile) ? JSON.parse(fs.readFileSync(timingsFile, "utf8")) : {};
function timing(name, t) { timings[name] = { ...t, date: new Date().toISOString() }; fs.mkdirSync(path.dirname(timingsFile), { recursive: true }); fs.writeFileSync(timingsFile, JSON.stringify(timings, null, 1) + "\n"); }
const buildTime = (text) => [...text.matchAll(/Finished `[^`]+` profile .*? in (?:(\d+)m )?([\d.]+)s/g)].reduce((a, m) => a + ((+m[1] || 0) * 60 + +m[2]) * 1000, 0);
// the machine the native side ran on (`linux-x64`, `darwin-arm64`): some tests exist only on some (an entry's `hosts`)
const HOST = `${os.platform()}-${os.arch()}`;
const hostOnlyTest = (k) => /(^|::)(aarch64|x86_64|x86|neon|sse2|avx2|specialized::aarch64)(::|$)/.test(k);
/** A crate's result from its two runs' output (`jsText` null: not run, as when no test ran natively) */
function compare(name, v, nativeText, jsText, timedOut) {
  const want = outcomes(nativeText);
  // tests of the host CPU's own code paths (memchr's aarch64 NEON, x86 SSE) exist only in the native build
  const hostOnly = [...want.keys()].filter(hostOnlyTest);
  for (const k of hostOnly) want.delete(k);
  const result = { crate: name, version: v, limonite: commit, date: new Date().toISOString().slice(0, 10), host: HOST, native: want.size, same: 0, hostOnly: hostOnly.length, differences: [] };
  if (want.size === 0) { result.problem = "no tests run natively: " + ((nativeText.match(/^error(\[\w+\])?: [^\n]*/m) ?? [""])[0].slice(0, 160)); return result }
  const got = outcomes(jsText ?? "");
  if (got.size === 0) result.problem = timedOut ? "JS build too slow: no result within 40 minutes, including building every dependency"
    : "JS build fails: " + (((jsText ?? "").match(/error(\[\w+\])?:[^\n]*\n[^\n]*\n[^\n]*/) ?? [(jsText ?? "").slice(-300)])[0]).replace(/\s+/g, " ").slice(0, 200);
  const whyJs = reasons(jsText ?? ""), whyNative = reasons(nativeText);
  for (const [k, o] of want) {
    if (got.get(k) === o) { result.same++; continue }
    const d = { test: k, native: o, js: got.get(k) ?? "not run" };
    const why = got.get(k) === "FAILED" ? whyJs.get(k) : o === "FAILED" ? whyNative.get(k) : undefined;
    if (why) d.why = why;
    result.differences.push(d);
  }
  // by name, not in the order the native runner's threads finished them
  result.differences.sort((a, b) => (a.test < b.test ? -1 : a.test > b.test ? 1 : 0));
  return result;
}
const want_js = (nativeText) => [...outcomes(nativeText).keys()].some((k) => !hostOnlyTest(k));
const commit = spawnSync("git", ["rev-parse", "--short", "HEAD"], { cwd: root, encoding: "utf8" }).stdout.trim();

if (fromLogs) {
  fs.mkdirSync(resultsDir, { recursive: true });
  for (const name of names) {
    const v = version(name), dir = path.join(work, `${name}-${v}`);
    if (!fs.existsSync(path.join(dir, "native.log"))) { console.log(`${name}: no saved logs in ${dir}`); continue }
    const js = path.join(dir, "js.log");
    const result = compare(name, v, fs.readFileSync(path.join(dir, "native.log"), "utf8"), fs.existsSync(js) ? fs.readFileSync(js, "utf8") : null, false);
    fs.writeFileSync(path.join(resultsDir, `${name}.json`), resultText(result));
    console.log(`${name}: ${result.problem ?? `${result.same} of ${result.native} same`} (from its logs)`);
  }
} else if (!reportOnly) {
  fs.mkdirSync(work, { recursive: true });
  fs.mkdirSync(resultsDir, { recursive: true });
  // a command's outcome as spawnSync gives it (status, stdout, stderr; `error.code` "ETIMEDOUT" past the time limit),
  // without blocking the other crates
  const runAsync = (cmd, args, opts) => new Promise((resolve) => {
    const c = spawn(cmd, args, { cwd: opts.cwd, env: opts.env });
    let stdout = "", stderr = "", timedOut = false;
    c.stdout.setEncoding("utf8"); c.stderr.setEncoding("utf8");
    c.stdout.on("data", (d) => (stdout += d)); c.stderr.on("data", (d) => (stderr += d));
    const timer = setTimeout(() => { timedOut = true; c.kill("SIGKILL"); }, opts.timeout);
    c.on("error", (e) => { clearTimeout(timer); resolve({ status: null, stdout, stderr, error: e }); });
    c.on("close", (status) => { clearTimeout(timer); resolve({ status, stdout, stderr, error: timedOut ? Object.assign(new Error("timed out"), { code: "ETIMEDOUT" }) : undefined }); });
  });
  // (cargo's own jobs shared between the crates running at once)
  const cargoJobs = String(Math.max(2, Math.floor(os.availableParallelism() / jobs)));
  // a crate's rewrites (survey/rewrites/<crate>-<version>/manifest.toml): each entry's upstream test function is
  // found in the work copy and hashed; a rewrite whose upstream test changed (or for another version) is stale,
  // reported and not run. The others go in the work copy as tests/limonite_rewrites.rs, a module per upstream test.
  const rewrites = new Map();
  function rewritesOf(name, v, dir) {
    const key = `${name}-${v}`;
    if (rewrites.has(key)) return rewrites.get(key);
    const out = { run: [], stale: [] };
    const base = path.join(here, "rewrites");
    const others = fs.existsSync(base) ? fs.readdirSync(base).filter((d) => d.startsWith(name + "-") && /^\d/.test(d.slice(name.length + 1)) && d !== key) : [];
    for (const d of others) out.stale.push(`all of ${d} (the survey has ${name} ${v})`);
    const rdir = path.join(base, key), manifest = path.join(rdir, "manifest.toml");
    fs.rmSync(path.join(dir, "tests/limonite_rewrites"), { recursive: true, force: true });
    fs.rmSync(path.join(dir, "tests/limonite_rewrites.rs"), { force: true });
    if (fs.existsSync(manifest)) {
      const mods = [];
      for (const e of parseTables(fs.readFileSync(manifest, "utf8"), "rewrite", manifest)) {
        const got = upstreamHash(path.join(dir, e.file), e.fn);
        if (got !== e.hash) { out.stale.push(`${e.test} (${got === null ? "not found" : "changed"} in ${e.file})`); continue }
        out.run.push(e.test);
        const m = path.basename(e.rewrite, ".rs");
        fs.mkdirSync(path.join(dir, "tests/limonite_rewrites"), { recursive: true });
        fs.copyFileSync(path.join(rdir, e.rewrite), path.join(dir, "tests/limonite_rewrites", e.rewrite));
        mods.push(m);
      }
      if (mods.length) fs.writeFileSync(path.join(dir, "tests/limonite_rewrites.rs"), "// The survey's rewrites of this crate's tests that need unwinding (survey/rewrites, docs/TEST-CORPUS.md)\n" + mods.map((m) => `#[path = "limonite_rewrites/${m}.rs"]\nmod ${m};\n`).join(""));
    }
    rewrites.set(key, out);
    return out;
  }
  // a crate whose JS run timed out while others ran beside it (a test binary past its limit, or the whole run), which
  // says more about the load than the crate: surveyed again alone once the others are done
  const retry = [];
  const surveyOne = async (name, alone = false) => {
    const v = version(name);
    const src = registry.map((r) => path.join(r, `${name}-${v}`)).find((d) => fs.existsSync(d));
    if (!src) { console.log(`${name}: no source in the cargo registry (cargo fetch in survey/)`); return; }
    const dir = path.join(work, `${name}-${v}`);
    if (!fs.existsSync(dir)) fs.cpSync(src, dir, { recursive: true });
    // its own workspace, not part of the survey's; and without criterion, a benchmark library that is not used by tests
    // and whose plotting pulls in wasm-bindgen. Both runs use this same copy; done on every run (older copies too).
    {
      const toml = path.join(dir, "Cargo.toml"), t = fs.readFileSync(toml, "utf8");
      let u = t.replace(/^\[dev-dependencies\.criterion\]\n(?:[^\[\n][^\n]*\n)*/m, "").replace(/^criterion\s*=.*\n/m, "").replace(/"(?:dep:)?criterion(?:\/[^"]*)?",?\s*/g, "");
      // dev-dependencies only a removed test file uses (`removedTests`), and that cannot build for the web
      for (const d of unusedDevDeps[name] ?? []) u = u.replace(new RegExp(`^\\[dev-dependencies\\.${d}\\]\\n(?:[^\\[\\n][^\\n]*\\n)*`, "m"), "");
      for (const e of missingDevDeps[name] ?? []) {
        const [d, dv] = e.split("@"), entry = `[dev-dependencies.${d}]\nversion = "${dv ?? "=" + v}"\n`;
        if (u.includes(`[dev-dependencies.${d}]`)) continue;
        u = /^\[dev-dependencies\./m.test(u) ? u.replace(/^\[dev-dependencies\./m, entry + "\n[dev-dependencies.") : u + "\n" + entry;
      }
      if (selfPatch.includes(name) && !u.includes("[patch.crates-io]")) u += `\n[patch.crates-io]\n${name} = { path = "." }\n`;
      // the corpus's rewrites of its tests that need unwinding (survey/rewrites, docs/TEST-CORPUS.md): one test target
      // (made again on every run: a rewrite may have gone stale since)
      const target = `\n[[test]]\nname = "limonite_rewrites"\npath = "tests/limonite_rewrites.rs"\n`;
      u = u.replace(target, "");
      if (rewritesOf(name, v, dir).run.length) u += target;
      if (!/^\[workspace\]/m.test(u)) u += "\n[workspace]\n";
      if (u !== t) fs.writeFileSync(toml, u);
    }
    // (beside others, cargo's jobs shared, and each test binary given more time: it runs on a share of the machine)
    const shared = jobs > 1 && !alone;
    const loadEnv = shared ? { CARGO_BUILD_JOBS: cargoJobs, ...(process.env.LIMONITE_TEST_TIMEOUT ? {} : { LIMONITE_TEST_TIMEOUT: String(300 * jobs) }) } : {};
    // (each test binary's tests split between processes, a crate's share of the cores: limonite test's
    // LIMONITE_TEST_JOBS; alone, all of them)
    const testJobs = { LIMONITE_TEST_JOBS: process.env.LIMONITE_TEST_JOBS ?? String(Math.max(1, Math.round(os.availableParallelism() / (shared ? jobs : 1)))) };
    const run = (cmd, args, env = {}) => runAsync(cmd, args, { cwd: dir, timeout: 2400000 * (shared ? 2 : 1), env: { ...process.env, ...loadEnv, ...env, CARGO_TERM_COLOR: "never" } });
    for (const t of stubFiles[name] ?? []) { const f = path.join(dir, t); if (!fs.existsSync(f)) { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, "// not in the published package: see stubFiles in survey/suites.mjs\n"); } }
    // emptied rather than deleted: the published manifest may name the file as a test target
    for (const t of removedTests[name] ?? []) fs.writeFileSync(path.join(dir, t), "// left out of the survey: see removedTests in survey/suites.mjs\n");
    const feats = testFeatures[name] ? ["--features", testFeatures[name].join(",")] : [];
    if (noTests[name]) {
      fs.writeFileSync(path.join(resultsDir, `${name}.json`), JSON.stringify({ crate: name, version: v, limonite: commit, date: new Date().toISOString().slice(0, 10), native: 0, same: 0, hostOnly: 0, differences: [], problem: "not run: " + noTests[name] }, null, 1) + "\n");
      console.log(`${name}: not run (${noTests[name]})`);
      return;
    }
    // (natively through cargo's own variable; for JS through limonite's, which adds to the backend's flags)
    const capped = capLints.includes(name);
    const nflags = [...(capped ? ["--cap-lints=warn"] : []), ...(nativeFlags[name] ?? [])];
    const lints = nflags.length ? { CARGO_ENCODED_RUSTFLAGS: nflags.join("\x1f") } : {}, jsLints = capped ? { LIMONITE_RUSTFLAGS: "--cap-lints=warn" } : {};
    const t0 = Date.now();
    const native = await run("cargo", ["+nightly-2026-11-24", "test", "--release", "--tests", "--no-fail-fast", ...feats], { CARGO_TARGET_DIR: path.join(dir, "target/native"), ...lints });
    const t1 = Date.now();
    const nativeText = native.stdout + native.stderr;
    fs.writeFileSync(path.join(dir, "native.log"), nativeText);
    const js = want_js(nativeText) ? await run("node", [path.join(root, "bin/limonite.mjs"), "test", "--no-fail-fast", ...feats], { ...jsLints, ...testJobs }) : null;
    if (js) fs.writeFileSync(path.join(dir, "js.log"), js.stdout + js.stderr);
    timing(name, { native: t1 - t0, js: Date.now() - t1, jsBuild: js ? buildTime(js.stdout + js.stderr) : 0, shared });
    const jsText = js ? js.stdout + js.stderr : null;
    const timedOut = js?.error?.code === "ETIMEDOUT" || js?.timedOut === true;
    const result = compare(name, v, nativeText, jsText, timedOut);
    const rw = rewritesOf(name, v, dir);
    if (rw.run.length || rw.stale.length) result.rewrites = { run: rw.run, stale: rw.stale };
    const notRun = result.differences.filter((d) => d.js === "not run").length;
    // timed out: the whole run, or a test binary (limonite test's message), with tests left not run
    if (shared && (timedOut || /did not finish in \d+ s/.test(jsText ?? "")) && (notRun > 0 || result.problem)) {
      console.log(`${name}: ${notRun} tests not run, timed out beside other crates; surveyed again alone at the end`);
      retry.push(name);
      return;
    }
    fs.writeFileSync(path.join(resultsDir, `${name}.json`), resultText(result));
    console.log(`${name}: ${result.problem ?? `${result.same} of ${result.native} same`}${alone && jobs > 1 ? " (surveyed alone, after timing out beside others)" : ""}`);
  };
  if (jobs > 1) console.log(`surveying ${names.length} crates, ${jobs} at once`);
  // the slowest crates first (the last run's timings; a crate not timed yet before those), so that the run's end
  // isn't one long crate alone
  const cost = (n) => (timings[n] ? timings[n].native + timings[n].js : 1e12);
  const queue = [...names].sort((a, b) => cost(b) - cost(a));
  await Promise.all(Array.from({ length: Math.min(jobs, queue.length) }, async () => { for (let n; (n = queue.shift()) !== undefined; ) await surveyOne(n); }));
  for (const n of retry) await surveyOne(n, true);
}

// --- the report: every difference sorted by survey/expected.toml ---
// expected.toml: [[difference]] entries with crate, tests (names, `*` for any text), category, reason, link (optional),
// hosts (optional: the machines where those tests exist natively, as `linux`, `x64`, `darwin-arm64`)
const expected = parseEntries(fs.existsSync(path.join(here, "expected.toml")) ? fs.readFileSync(path.join(here, "expected.toml"), "utf8") : "");
const glob = (p) => new RegExp("^" + p.split("*").map((x) => x.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*") + "$");
const readResults = (d) => (fs.existsSync(d) ? fs.readdirSync(d).filter((f) => f.endsWith(".json")) : []);
const results = [...new Set([...readResults(committedDir), ...(commitMode ? [] : readResults(resultsDir))])].sort().map((f) => JSON.parse(fs.readFileSync(fs.existsSync(path.join(resultsDir, f)) ? path.join(resultsDir, f) : path.join(committedDir, f), "utf8")));
const used = new Set(), byCategory = new Map(), unexplained = [];
let totalSame = 0, total = 0;
for (const r of results) {
  totalSame += r.same; total += r.native;
  for (const d of r.differences) {
    // (a name two test files share is `name#2` in the results: an entry names it once)
    const name = d.test.replace(/#\d+$/, "");
    const i = expected.findIndex((e) => e.crate === r.crate && e.tests.some((p) => glob(p).test(name)));
    if (i < 0) { unexplained.push({ crate: r.crate, ...d }); continue }
    used.add(i);
    byCategory.set(expected[i].category, (byCategory.get(expected[i].category) ?? 0) + 1);
  }
}
// (an entry for tests that exist natively only on some machines, `hosts`, is not stale where its crate ran on another)
const ranOn = (e) => results.filter((r) => r.crate === e.crate).some((r) => !e.hosts || e.hosts.some((h) => (r.host ?? "").includes(h)));
const stale = expected.filter((e, i) => !used.has(i) && ranOn(e));
const diffs = total - totalSame, explained = diffs - unexplained.length;
const pct = (a, b) => (b ? (a * 100 / b).toFixed(1) : "0.0") + "%";
let md = `# The crate survey\n\nGenerated by \`node survey/suites.mjs\` from survey/results and survey/expected.toml: do not edit.\n\n`;
md += `**${totalSame.toLocaleString("en-US")} of ${total.toLocaleString("en-US")} tests (${pct(totalSame, total)}) have the same outcome compiled to JS as natively**, over ${results.length} crates. `;
md += `Of the ${diffs} that differ, ${explained} are explained in [expected.toml](expected.toml) and ${unexplained.length} are not.\n\n`;
if (byCategory.size) md += "| Explained, by category | Tests |\n|---|---|\n" + [...byCategory].sort((a, b) => b[1] - a[1]).map(([c, n]) => `| ${c} | ${n} |`).join("\n") + "\n\n";
md += "## Crates\n\n| Crate | Version | Same as native | Differ | Unexplained | Limonite |\n|---|---|---|---|---|---|\n";
for (const r of results) {
  const u = unexplained.filter((d) => d.crate === r.crate).length;
  md += r.problem ? `| ${r.crate} | ${r.version} | ${r.problem} | | | ${r.limonite} |\n` : `| ${r.crate} | ${r.version} | ${r.same} of ${r.native} (${pct(r.same, r.native)}) | ${r.native - r.same} | ${u} | ${r.limonite} |\n`;
}
if (unexplained.length) {
  md += "\n## Unexplained differences\n\nEach is a Limonite bug, a difference to explain in expected.toml, or a problem of the test setup.\n\n| Crate | Test | Native | JS | Why |\n|---|---|---|---|---|\n";
  for (const d of unexplained) md += `| ${d.crate} | \`${d.test}\` | ${d.native} | ${d.js} | ${(d.why ?? "").replace(/\|/g, "\\|")} |\n`;
}
// the corpus of rewrites (docs/TEST-CORPUS.md): what ran, and what is stale (its upstream test changed)
const rw = results.filter((r) => r.rewrites);
if (rw.length) {
  md += "\n## Rewrites of tests that need unwinding\n\nsurvey/rewrites (docs/TEST-CORPUS.md): upstream tests rewritten to run under panic=abort, compared like the others (their tests are `limonite_rewrites`'s).\n\n| Crate | Rewritten | Stale |\n|---|---|---|\n";
  for (const r of rw) md += `| ${r.crate} | ${r.rewrites.run.join(", ") || "-"} | ${r.rewrites.stale.join(", ") || "-"} |\n`;
}
if (stale.length) md += "\n## Stale entries in expected.toml\n\nThey match no difference now (fixed, or the test renamed): remove them.\n\n" + stale.map((e) => `* ${e.crate}: ${e.tests.join(", ")} (${e.category})`).join("\n") + "\n";
fs.mkdirSync(path.dirname(reportFile), { recursive: true });
fs.writeFileSync(reportFile, md);
console.log(`\n${totalSame} of ${total} tests (${pct(totalSame, total)}) the same as native over ${results.length} crates; ${diffs} differ: ${explained} explained, ${unexplained.length} unexplained; ${stale.length} stale entries (${path.relative(root, reportFile)})`);
if (strict && (unexplained.length || stale.length)) process.exit(1);

/** The [[difference]] entries of expected.toml: a small TOML subset (strings, arrays of strings, comments) */
// The source of the first `fn <name>` in a file, from `fn` to its closing brace, hashed (sha256, 16 hex digits); null
// when there is none. A rewrite records it: when the upstream test changes, the rewrite is stale.
function upstreamHash(file, fn) {
  if (!fs.existsSync(file)) return null;
  const t = fs.readFileSync(file, "utf8"), m = new RegExp(`\\bfn\\s+${fn}\\s*[<(]`).exec(t);
  if (!m) return null;
  let i = t.indexOf("{", m.index), depth = 0;
  for (; i < t.length; i++) { if (t[i] === "{") depth++; else if (t[i] === "}" && --depth === 0) break }
  return crypto.createHash("sha256").update(t.slice(m.index, i + 1)).digest("hex").slice(0, 16);
}
// TOML tables `[[header]]` of `key = value` lines (values as JSON: strings, numbers, arrays)
function parseTables(text, header, file) {
  const out = [];
  let cur = null;
  for (const [i, raw] of text.split("\n").entries()) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    if (line === `[[${header}]]`) { cur = {}; out.push(cur); continue }
    const m = line.match(/^(\w+)\s*=\s*(.*)$/);
    if (!m || !cur) throw new Error(`${file}:${i + 1}: not understood: ${line}`);
    cur[m[1]] = JSON.parse(m[2].replace(/\s+#[^"]*$/, ""));
  }
  return out;
}
function parseEntries(text) {
  const out = [];
  let cur = null;
  for (const [i, raw] of text.split("\n").entries()) {
    const line = raw.replace(/^\s+|\s+$/g, "");
    if (!line || line.startsWith("#")) continue;
    if (line === "[[difference]]") { cur = {}; out.push(cur); continue }
    const m = line.match(/^(\w+)\s*=\s*(.*)$/);
    if (!m || !cur) throw new Error(`expected.toml:${i + 1}: not understood: ${line}`);
    // (the value as it is; else without a trailing comment: a `#` inside a string, as in "#[cfg(..)]", is text)
    try { cur[m[1]] = JSON.parse(m[2]) } catch { cur[m[1]] = JSON.parse(m[2].replace(/\s+#[^"]*$/, "")) }
  }
  for (const [i, e] of out.entries()) {
    for (const k of ["crate", "category", "reason"]) if (typeof e[k] !== "string") throw new Error(`expected.toml, entry ${i + 1}: \`${k}\` (text) is missing`);
    if (typeof e.tests === "string") e.tests = [e.tests];
    if (!Array.isArray(e.tests) || !e.tests.length) throw new Error(`expected.toml, entry ${i + 1}: \`tests\` (names) is missing`);
  }
  return out;
}
