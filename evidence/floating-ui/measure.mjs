// node measure.mjs <entry> [alias=path ...]: the entry bundled with esbuild (ESM, minified), its size, gzip and brotli
import fs from "node:fs"; import zlib from "node:zlib"; import { spawnSync } from "node:child_process"; import path from "node:path"; import os from "node:os";
const [entry, ...aliases] = process.argv.slice(2);
const out = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "m-")), "out.js");
const r = spawnSync("npx", ["--yes", "esbuild", entry, "--bundle", "--format=esm", "--minify", `--outfile=${out}`, "--log-level=error", ...aliases.map((a) => `--alias:${a}`)], { encoding: "utf8" });
if (r.status) { console.error(r.stderr); process.exit(1); }
const b = fs.readFileSync(out), kb = (n) => (n / 1024).toFixed(1).padStart(6) + " KB";
console.log(`${kb(b.length)} minified ${kb(zlib.gzipSync(b, { level: 9 }).length)} gzip ${kb(zlib.brotliCompressSync(b).length)} brotli  ${path.basename(entry)}`);
if (process.env.KEEP) fs.copyFileSync(out, process.env.KEEP);
