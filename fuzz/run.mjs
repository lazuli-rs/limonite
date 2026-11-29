// node fuzz/run.mjs [--from N] [--count N] [--jobs N]: differential fuzzing (docs/FUZZ.md). Each seed's program
// (fuzz/gen.mjs) is run natively (the harness's oracle: wasm32-wasip1, 4-byte usize as in JS) and compiled to JS; a
// difference is kept in the work folder (LIMONITE_FUZZ_WORK, default <tmp>/limonite-fuzz/found/<seed>/) with both
// outputs, and built again without the optimizer (JS_NOOPT) to say which side the bug is on. Reduce one with
// fuzz/reduce.mjs. A program the native build rejects is the generator's bug, and counted as such.
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { compare, compileJs, oracle, runJs, ROOT } from "../harness/lib.mjs";
import { generate } from "./gen.mjs";

const argv = process.argv.slice(2);
const opt = (k, d) => { const i = argv.indexOf(k); return i >= 0 ? Number(argv[i + 1]) : d; };
const from = opt("--from", 1), count = opt("--count", 100), jobs = opt("--jobs", Math.max(1, Math.floor(os.availableParallelism() / 2)));
const shard = argv.includes("--shard") ? argv[argv.indexOf("--shard") + 1].split("/").map(Number) : null;
export const work = process.env.LIMONITE_FUZZ_WORK ?? path.join(os.tmpdir(), "limonite-fuzz");

/** One program: "same", or what differs (and the files kept for it) */
export function check(src, keep) {
  const want = oracle(src);
  // (the oracle's build of it, which the harness keeps beside the repository's tests: not for fuzzed programs)
  const wasm = path.join(ROOT, "build/oracle", path.relative(ROOT, src).replaceAll("/", "_").replace(/\.rs$/, ".wasm"));
  fs.rmSync(wasm, { force: true });
  // (a panic, 101, is an outcome to compare: the harness's compare checks its message and location)
  if (want.kind !== "ran" || (want.code !== 0 && want.code !== 101)) return { kind: "generator", detail: (want.err ?? "").slice(0, 400) };
  // (a program that prints nothing proves nothing: the harness's compare says so, which is no difference)
  if (want.out === "") return { kind: "generator", detail: "prints nothing" };
  const js = src.replace(/\.rs$/, ".js");
  const c = compileJs(src, js);
  const got = c.kind === "ok" ? runJs(js) : c;
  const p = compare(want, got);
  if (!p.length) return { kind: "same" };
  // without the optimizer: a lowering bug if it still differs, an optimizer bug if not
  const noopt = src.replace(/\.rs$/, ".noopt.js");
  process.env.JS_NOOPT = "1";
  const c2 = compileJs(src, noopt);
  delete process.env.JS_NOOPT;
  const got2 = c2.kind === "ok" ? runJs(noopt) : c2;
  const p2 = compare(want, got2);
  if (keep) {
    fs.writeFileSync(path.join(path.dirname(src), "native.txt"), want.out + (want.err ? "\n--- stderr\n" + want.err : ""));
    fs.writeFileSync(path.join(path.dirname(src), "js.txt"), (got.out ?? "") + "\n--- stderr\n" + (got.err ?? ""));
  }
  return { kind: got.kind === "ran" ? (got.code === 0 ? "differs" : "js fails") : "js does not compile", optimizer: p2.length === 0, detail: p[0].slice(0, 400) };
}

async function main() {
  if (!shard && jobs > 1) {
    // the seeds dealt to `jobs` workers, each a process of its own (the compilers are single-threaded)
    const ws = Array.from({ length: jobs }, (_, i) => new Promise((res) => {
      const c = spawn(process.execPath, [import.meta.filename, "--from", String(from), "--count", String(count), "--shard", `${i}/${jobs}`], { stdio: ["ignore", "inherit", "inherit"] });
      c.on("close", res);
    }));
    await Promise.all(ws);
    const found = fs.existsSync(path.join(work, "found")) ? fs.readdirSync(path.join(work, "found")) : [];
    console.log(`fuzz: seeds ${from}..${from + count - 1} done; ${found.length} kept in ${path.join(work, "found")}`);
    return;
  }
  const [k, n] = shard ?? [0, 1];
  const tmp = path.join(work, `w${k}`);
  fs.mkdirSync(tmp, { recursive: true });
  for (let seed = from; seed < from + count; seed++) {
    if (seed % n !== k) continue;
    const src = path.join(tmp, `p${seed}.rs`);
    fs.writeFileSync(src, generate(seed));
    const r = check(src, false);
    if (r.kind === "same") continue;
    if (r.kind === "generator") { console.log(`seed ${seed}: generator bug (native build or run failed): ${r.detail.split("\n")[0]}`); continue; }
    const dir = path.join(work, "found", String(seed));
    fs.mkdirSync(dir, { recursive: true });
    fs.copyFileSync(src, path.join(dir, "prog.rs"));
    check(path.join(dir, "prog.rs"), true);
    console.log(`seed ${seed}: ${r.kind}${r.optimizer ? " (only with the optimizer)" : ""}: ${r.detail.split("\n").slice(0, 3).join(" | ")}`);
  }
  fs.rmSync(tmp, { recursive: true, force: true });
}
if (import.meta.url === `file://${process.argv[1]}`) await main();
