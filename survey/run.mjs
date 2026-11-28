// Builds every survey program with LLVM (wasm32-wasip1) and with the JS backend, runs both and compares.
import { spawnSync } from "node:child_process"; import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib";
const here = path.dirname(new URL(import.meta.url).pathname), only = process.argv[2];
const names = fs.readdirSync(path.join(here, "src/bin")).map((f) => f.replace(/\.rs$/, "")).filter((n) => !only || n.includes(only)).sort();
const js = spawnSync("node", [path.join(here, "../bin/limonite.mjs"), "build", "--keep-going", ...(only ? names.flatMap((n) => ["--bin", n]) : ["--bins"])], { cwd: here, encoding: "utf8", maxBuffer: 1 << 28 });
const wasi = (n) => { const f = path.join(here, "target/wasm32-wasip1/release", n + ".wasm"); const s = `import{WASI}from"node:wasi";import fs from"node:fs";const w=new WASI({version:"preview1",args:["p"],returnOnExit:true});const m=await WebAssembly.compile(fs.readFileSync(${JSON.stringify(f)}));const i=await WebAssembly.instantiate(m,w.getImportObject());try{process.exitCode=w.start(i)}catch(e){process.exitCode=101}`; return spawnSync("node", ["--no-warnings", "--input-type=module", "-e", s], { encoding: "utf8", timeout: 30000 }); };
// the .wasm without its custom sections (names, producers): what a stripped release build ships
const strip = (b) => { const out = [b.subarray(0, 8)]; let i = 8; const leb = () => { let r = 0, s = 0, x; do { x = b[i++]; r |= (x & 127) << s; s += 7; } while (x & 128); return r; }; while (i < b.length) { const st = i, id = b[i++], n = leb(), end = i + n; if (id !== 0) out.push(b.subarray(st, end)); i = end; } return Buffer.concat(out); };
let ok = 0; const rows = [];
for (const n of names) {
  const want = wasi(n), f = path.join(here, "target/js", n + ".js");
  if (!fs.existsSync(f)) { rows.push([n, "does not compile", (js.stderr.match(new RegExp(`(error[^\\n]*\\n[^]*?)could not compile .survey. \\(bin "${n}"\\)`)) ?? [, ""])[1].split("\n").slice(0, 3).join(" ").slice(0, 200)]); continue; }
  const got = spawnSync("node", [f], { encoding: "utf8", timeout: 30000 });
  const a = want.stdout.split("\n"), b = got.stdout.split("\n"), i = a.findIndex((x, k) => x !== b[k]);
  // shipped size: bundled with rt.js and minified by esbuild, against the LLVM .wasm; both brotli
  const min = spawnSync(path.join(here, "../web/node_modules/.bin/esbuild"), [f, "--bundle", "--minify", "--format=esm", "--platform=node"], { encoding: "buffer", maxBuffer: 1 << 28 }).stdout;
  const br = (b) => zlib.brotliCompressSync(b).length / 1024, size = br(min), wsize = br(strip(fs.readFileSync(path.join(here, "target/wasm32-wasip1/release", n + ".wasm"))));
  if (want.status !== 0) rows.push([n, "LLVM run fails", want.stderr.slice(0, 120)]);
  else if (i < 0 && got.status === 0) { ok++; rows.push([n, "ok", `${size.toFixed(1).padStart(6)} KB  (LLVM wasm ${wsize.toFixed(1)} KB)`, size / wsize]); }
  else rows.push([n, got.status === 0 ? "WRONG OUTPUT" : "fails", i >= 0 && got.status === 0 ? `line ${i + 1}: want ${JSON.stringify(a[i]).slice(0, 70)} got ${JSON.stringify(b[i]).slice(0, 70)}` : (got.stderr.match(/(Error|panicked)[^\n]*\n?[^\n]*/) ?? [got.stderr.slice(0, 150)])[0].replace(/\s+/g, " ").slice(0, 170)]);
}
for (const r of rows) console.log(r[0].padEnd(22), r[1].padEnd(17), r[2]);
console.log(`${ok} of ${names.length} match LLVM`);
const okr = rows.filter((r) => r[1] === "ok"); if (okr.length) console.log(`sizes are brotli; JS minified with rt.js; wasm stripped of custom sections, no wasm-opt. median JS/wasm ratio over the matching programs: ${(() => { // (from the exact sizes: whole kilobytes would move the median by rounding alone)
const q = okr.map((r) => r[3]).sort((a, b) => a - b); return q[q.length >> 1].toFixed(2); })()}`);
