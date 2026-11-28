import { build } from "vite"; import vue from "@vitejs/plugin-vue"; import { svelte } from "@sveltejs/vite-plugin-svelte"; import fs from "fs"; import zlib from "zlib"; import path from "path";
const br = (b) => zlib.brotliCompressSync(b, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 } }).length;
const out = process.argv[2];
for (const k of ["vapor", "vdom", "svelte"]) { const r = [];
  for (const n of [1, 50]) { const root = path.resolve(k + n);
    await build({ root, logLevel: "error", configFile: false, plugins: k === "svelte" ? [svelte({ configFile: false })] : [vue({ features: { optionsAPI: false } })], define: { __VUE_OPTIONS_API__: "false", __VUE_PROD_DEVTOOLS__: "false" }, build: { emptyOutDir: false, modulePreload: { polyfill: false }, rollupOptions: { output: { entryFileNames: "app.js" } } } });
    const b = fs.readFileSync(path.join(root, "dist/app.js")); fs.writeFileSync(path.join(out, k + n + ".min.js"), b); r.push(b.length, br(b)); }
  console.log(k.padEnd(7), r.map((x) => String(x).padStart(7)).join(" "), " per card", ((r[2] - r[0]) / 49).toFixed(0)); }
