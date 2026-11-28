import fs from "node:fs"; import zlib from "node:zlib"; import path from "node:path"; import { spawnSync } from "node:child_process";
const [A, B, P] = process.argv.slice(2);
const strip = (b) => { const out = [b.subarray(0, 8)]; let i = 8; const leb = () => { let r = 0, s = 0, x; do { x = b[i++]; r |= (x & 127) << s; s += 7; } while (x & 128); return r; }; while (i < b.length) { const st = i, id = b[i++], n = leb(), end = i + n; if (id !== 0) out.push(b.subarray(st, end)); i = end; } return Buffer.concat(out); };
const br = (f) => zlib.brotliCompressSync(strip(fs.readFileSync(f))).length;
const run = (f) => spawnSync("node", ["--no-warnings", "--input-type=module", "-e", `import{WASI}from"node:wasi";import fs from"node:fs";const w=new WASI({version:"preview1",args:["p"],returnOnExit:true});const m=await WebAssembly.compile(fs.readFileSync(${JSON.stringify(f)}));const i=await WebAssembly.instantiate(m,w.getImportObject());try{process.exitCode=w.start(i)}catch(e){console.log("TRAP "+e);process.exitCode=101}`], { encoding: "utf8", timeout: 30000 });
const names = fs.readdirSync(P).filter((f) => f.endsWith(".rs")).map((f) => f.slice(0, -3)).sort();
const rows = []; let same = 0, eh = 0;
for (const n of names) {
  const a = path.join(A, n + ".wasm"), b = path.join(B, n + ".wasm");
  const sa = br(a), sb = br(b);
  // 0x06 is the legacy `try` opcode, 0x08 `throw`, 0x1f `try_table`: a crude check that EH instructions appear: use the tag section (id 13)
  const buf = fs.readFileSync(b); let i = 8, tag = false; const leb = () => { let r = 0, s = 0, x; do { x = buf[i++]; r |= (x & 127) << s; s += 7; } while (x & 128); return r; }; while (i < buf.length) { const id = buf[i++], len = leb(); if (id === 13) tag = true; i += len; }
  if (tag) eh++;
  const ra = run(a), rb = run(b); if (ra.stdout === rb.stdout && ra.status === rb.status) same++; else console.log("differs:", n, ra.status, rb.status, rb.stdout.slice(-200));
  rows.push([n, sa, sb, sb / sa]);
}
rows.sort((x, y) => x[3] - y[3]);
for (const r of rows) console.log(r[0].padEnd(16), (r[1] / 1024).toFixed(1).padStart(7), (r[2] / 1024).toFixed(1).padStart(7), ((r[3] - 1) * 100).toFixed(1).padStart(6) + "%");
const med = rows.map((r) => r[3]).sort((a, b) => a - b)[rows.length >> 1];
const tot = (k) => rows.reduce((s, r) => s + r[k], 0);
console.log(`programs ${rows.length}, same output ${same}, with a wasm exception tag ${eh}; median growth ${((med - 1) * 100).toFixed(1)}%, total ${(tot(1) / 1024).toFixed(0)} KB -> ${(tot(2) / 1024).toFixed(0)} KB (${((tot(2) / tot(1) - 1) * 100).toFixed(1)}%)`);
