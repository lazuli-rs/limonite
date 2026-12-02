// node runwasi.mjs <file.wasm>: runs a wasm32-wasip1 program under Node's WASI
import fs from "node:fs"; import { WASI } from "node:wasi";
const wasi = new WASI({ version: "preview1", args: [], env: {}, preopens: {} });
const { instance } = await WebAssembly.instantiate(fs.readFileSync(process.argv[2]), wasi.getImportObject());
wasi.start(instance);
