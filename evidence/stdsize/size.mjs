import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import { ROOT, compileJs, runJs } from "../../harness/lib.mjs"; import esbuild from "../../web/node_modules/esbuild/lib/main.js";
const br = (b) => zlib.brotliCompressSync(b).length;
for (const n of ["empty", "map_int", "map_string", "map_iter", "sort", "split", "trim", "lower"]) {
  const out = path.join(ROOT, "build/sz", n + "_out.js"); const c = compileJs(path.join(ROOT, "build/sz", n + ".rs"), out); if (c.kind !== "ok") { console.log(n, c.err.slice(0, 300)); continue; }
  const b = esbuild.buildSync({ entryPoints: [out], bundle: true, minify: true, format: "esm", write: false, platform: "neutral" }).outputFiles[0].contents; const r = runJs(out);
  console.log(n.padEnd(11), String(b.length).padStart(7), "min", String(br(b)).padStart(6), "brotli", " ran:", JSON.stringify(r.out).slice(0, 50), r.code);
}
