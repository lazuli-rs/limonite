// Bundles the Rust cards and the JSX cards with the same tool (Vite, no plugins: the JSX is already compiled) and compares sizes.
// node web/measure.mjs <directory holding jsx1.compiled.js and jsx50.compiled.js>
import { build } from "vite";
import fs from "node:fs";
import zlib from "node:zlib";
import path from "node:path";
const root = path.resolve(import.meta.dirname, "..");
const out = path.join(root, "build/web");
const jsx = process.argv[2];
const br = (b) => zlib.brotliCompressSync(b, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 } }).length;
const bundle = async (name, code, extra) => {
  const dir = path.join(root, "web/tmp", name);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "main.js"), code);
  for (const [k, v] of Object.entries(extra ?? {})) fs.writeFileSync(path.join(dir, k), v);
  fs.writeFileSync(path.join(dir, "index.html"), '<!doctype html><body><script type="module" src="/main.js"></script></body>');
  await build({
    root: dir,
    logLevel: "error",
    build: { emptyOutDir: false, modulePreload: { polyfill: false }, rollupOptions: { output: { entryFileNames: "app.js" } } },
  });
  const b = fs.readFileSync(path.join(dir, "dist/app.js"));
  fs.writeFileSync(path.join(out, name + ".min.js"), b);
  return b;
};
const rows = [];
for (const n of [1, 50]) {
  const rust = await bundle("rust" + n, fs.readFileSync(path.join(out, `cards${n}.js`)), { "rt.js": fs.readFileSync(path.join(out, "rt.js")) });
  const solid = await bundle("jsx" + n, fs.readFileSync(path.join(jsx, `jsx${n}.compiled.js`)));
  rows.push([n, rust.length, br(rust), solid.length, br(solid)]);
}
console.log("cards   Rust min  brotli    JSX min  brotli");
for (const r of rows) console.log(r.map((x) => String(x).padStart(8)).join(" "));
const per = (i) => ((rows[1][i] - rows[0][i]) / 49).toFixed(0);
console.log(`per card: Rust ${per(1)} bytes (${per(2)} brotli), JSX ${per(3)} (${per(4)} brotli): ${(per(1) / per(3)).toFixed(2)}x`);
console.log(`fixed cost over JSX: ${rows[0][2] - rows[0][4]} bytes brotli`);
