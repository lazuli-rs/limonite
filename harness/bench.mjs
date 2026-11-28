// Speed (whole process, minus an empty one) and size, against handwritten JS and LLVM wasm.
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import { spawnSync } from "node:child_process"; import { ROOT, oracle, compileJs, runJs } from "./lib.mjs";
const esbuild = await import(path.join(process.env.ESBUILD, "lib/main.js")).then(m => m.default ?? m);
const time = (f) => { let best = 1e9, out; for (let i = 0; i < 3; i++) { const t = performance.now(); const r = spawnSync("node", [f], { encoding: "utf8" }); best = Math.min(best, performance.now() - t); out = r.out ?? r.stdout + (r.status ? r.stderr.slice(0, 200) : ""); } return [best, out]; };
const empty = path.join(ROOT, "build/out/empty.mjs"); fs.writeFileSync(empty, ""); const base = time(empty)[0];
console.log("startup", base.toFixed(0), "ms\n\nname          Rust->JS  handwritten   ratio   wasm(LLVM)");
for (const f of fs.readdirSync(path.join(ROOT, "bench")).filter(f => f.endsWith(".rs"))) {
  const n = path.basename(f, ".rs"), src = path.join(ROOT, "bench", f), out = path.join(ROOT, "build/bench", n + ".js");
  const c = compileJs(src, out); if (c.kind !== "ok") { console.log(n, "did not compile", c.err.slice(0, 300)); continue; }
  fs.writeFileSync(path.join(ROOT, "build/bench/package.json"), '{"type":"module"}');
  const want = oracle(src); let wt = 1e9; for (let i = 0; i < 2; i++) { const t = performance.now(); oracle(src); wt = Math.min(wt, performance.now() - t); }
  const [a, ao] = time(out), [h, ho] = time(path.join(ROOT, "bench", n + ".js"));
  const ok = ao === want.out && ho === want.out;
  console.log(n.padEnd(13), (a - base).toFixed(0).padStart(6), "ms", (h - base).toFixed(0).padStart(8), "ms", ((a - base) / (h - base)).toFixed(1).padStart(7) + "x", (wt - base).toFixed(0).padStart(8), "ms", ok ? "" : `  OUTPUT DIFFERS ${JSON.stringify([want.out, ao, ho])}`);
}
console.log("\nprogram      Rust->JS min  brotli   handwritten min  brotli    wasm  brotli   user code only (min)");
const br = (b) => zlib.brotliCompressSync(b).length;
for (const f of fs.readdirSync(path.join(ROOT, "programs")).filter(f => f.endsWith(".rs"))) {
  const n = path.basename(f, ".rs"), out = path.join(ROOT, "build/out", n + ".js"); const c = compileJs(path.join(ROOT, "programs", f), out); if (c.kind !== "ok") continue;
  const b = esbuild.buildSync({ entryPoints: [out], bundle: true, minify: true, format: "esm", write: false, platform: "neutral" }).outputFiles[0].contents;
  const h = esbuild.buildSync({ entryPoints: [path.join(ROOT, "programs", n + ".js")], bundle: true, minify: true, format: "esm", write: false }).outputFiles[0].contents;
  const user = fs.readFileSync(out, "utf8").split("// ---- standard library")[0].replace(/\n\$main\(.*\n?$/, ""); const u = esbuild.transformSync(user, { minify: true, format: "esm", minifyIdentifiers: false, treeShaking: false }).code.length;
  oracle(path.join(ROOT, "programs", f)); const w = fs.readFileSync(path.join(ROOT, "build/oracle/programs_" + n + ".wasm"));
  console.log(n.padEnd(12), String(b.length).padStart(10), String(br(b)).padStart(9), String(h.length).padStart(13), String(br(h)).padStart(9), String(w.length).padStart(9), String(br(w)).padStart(7), String(u).padStart(12));
}
