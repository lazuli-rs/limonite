import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const TC = "+nightly-2026-11-24";
// LIMONITE_BACKEND: another build of the backend (to test a change while a long run uses the usual one)
const BACKEND = process.env.LIMONITE_BACKEND ?? path.join(ROOT, "compiler/target/debug", { darwin: "librustc_codegen_js.dylib", win32: "rustc_codegen_js.dll" }[process.platform] ?? "librustc_codegen_js.so");
// LIMONITE_SYSROOT: the std built for it (build-sysroot.sh), as for limonite
const SYSROOT = process.env.LIMONITE_SYSROOT ?? path.join(ROOT, "build/sysroot");
const run = (cmd, args, opts = {}) => {
  const r = spawnSync(cmd, args, { encoding: "utf8", timeout: 60000, maxBuffer: 1 << 26, ...opts });
  return { code: r.status, out: r.stdout ?? "", err: r.stderr ?? "", timedOut: r.error?.code === "ETIMEDOUT" };
};

// a `// rustc-flags: <flags>` line in a program: more flags for rustc, for both builds (as -Zlocation-detail)
const flagsOf = (src) => (fs.readFileSync(src, "utf8").match(/^\/\/ rustc-flags: (.+)$/m)?.[1] ?? "").split(" ").filter(Boolean);

// LLVM, wasm32-wasip1: the oracle. 32-bit usize like our target.
export function oracle(src) {
  const wasm = path.join(ROOT, "build/oracle", path.relative(ROOT, src).replaceAll("/", "_").replace(/\.rs$/, ".wasm"));
  fs.mkdirSync(path.dirname(wasm), { recursive: true });
  if (!fs.existsSync(wasm) || fs.statSync(wasm).mtimeMs < fs.statSync(src).mtimeMs) {
    const c = run("rustc", [TC, "--target", "wasm32-wasip1", "--edition", "2024", "-O", "-Cstrip=symbols", "-Awarnings", ...flagsOf(src), src, "-o", wasm]);
    if (c.code !== 0) return { kind: "compile", err: c.err };
  }
  const script = `import{WASI}from"node:wasi";import fs from"node:fs";const w=new WASI({version:"preview1",args:["p"],returnOnExit:true});
const m=await WebAssembly.compile(fs.readFileSync(${JSON.stringify(wasm)}));const i=await WebAssembly.instantiate(m,w.getImportObject());
try{process.exitCode=w.start(i)}catch(e){if(e instanceof WebAssembly.RuntimeError)process.exitCode=101;else throw e}`;
  const r = run("node", ["--no-warnings", "--input-type=module", "-e", script], { timeout: 20000 });
  return { kind: "ran", ...r };
}

export function compileJs(src, out, extra = []) {
  fs.mkdirSync(path.dirname(out), { recursive: true });
  fs.rmSync(out, { force: true });
  const c = run("rustc", [TC, `-Zcodegen-backend=${BACKEND}`, "--sysroot", SYSROOT, "--target", "wasm32-unknown-unknown",
    "--edition", "2024", "-Copt-level=3", "-Cpanic=abort", "-Zub-checks=no", "-Zinline-mir-threshold=100", "-Zinline-mir-hint-threshold=300",
    "-Awarnings", ...flagsOf(src), path.relative(ROOT, src), "-o", out.replace(/\.js$/, ".wasm"), ...extra], { cwd: ROOT, env: { ...process.env, RUSTC_ICE: "0" }, timeout: 120000 });
  if (c.code !== 0 || !fs.existsSync(out)) return { kind: "compile", err: c.err || "no output file" };
  // the backend embeds rt.js when it is built; use the current file, so a runtime change cannot go untested
  fs.copyFileSync(path.join(ROOT, "runtime/rt.js"), path.join(path.dirname(out), "rt.js"));
  return { kind: "ok", log: c.err };
}

export const runJs = (file, timeout = 20000) => ({ kind: "ran", ...run("node", [file], { timeout }) });

// The panic line and message, without the thread id or backtrace note.
export function panicOf(err) {
  const m = /panicked at ([^\n]*?):(\d+):(\d+):\n([\s\S]*?)(?:\nnote: |\n\s+at |\n*$)/.exec(err);
  return m ? `${path.basename(m[1])}:${m[2]}:${m[3]} ${m[4].trim()}` : null;
}

// Returns a list of problems; empty means the two runs agree.
export function compare(want, got) {
  if (want.kind !== "ran") return ["oracle did not run: " + (want.err ?? "").slice(0, 300)];
  if (got.kind !== "ran") return ["did not compile: " + (got.err ?? "").slice(0, 1500)];
  const p = [];
  if (want.timedOut || got.timedOut) p.push("timeout");
  if (want.code === 0 && want.out === "") p.push("oracle printed nothing, so the test proves nothing");
  if (want.out !== got.out) { const a = want.out.split("\n"), b = got.out.split("\n"), i = a.findIndex((x, k) => x !== b[k]); p.push(`stdout differs from line ${i + 1} of ${a.length}\n  want ${a[i]}\n  got  ${b[i]}`); }
  if (want.code !== got.code) p.push(`exit code ${want.code} != ${got.code}: ${got.err.slice(0, 1200)}`);
  if (want.code === 101 || got.code === 101) { const a = panicOf(want.err), b = panicOf(got.err); if (a === null || a !== b) p.push(`panic differs: want ${a}, got ${b}`); }
  return p;
}
