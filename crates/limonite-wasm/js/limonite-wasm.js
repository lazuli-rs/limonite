// limonite-wasm's glue (crates/limonite-wasm): the JS side of `#[wasm]` functions. `limonite build` copies it next to the program's
// module when a stub uses it. Each stub holds one `wasmFunction(url, export, params, result)`, made once when the module
// loads; nothing is fetched until the first call awaits `f.load()`. Then `f(...args)` copies the arguments into the
// module's memory, calls the export and copies the result out. Works in browsers (fetch) and in Node (file: URLs).
import { RustPanic } from "./rt.js";

const ARRAYS = { i8: Int8Array, u8: Uint8Array, i16: Int16Array, u16: Uint16Array, i32: Int32Array, u32: Uint32Array, f32: Float32Array, f64: Float64Array };
const utf8in = new TextEncoder(), utf8out = new TextDecoder();
// one per .wasm file: its compiled module, the current instance's exports, and the message of a panic in progress
const modules = new Map();

export function wasmFunction(url, name, params, result) {
  const key = String(url);
  let m = modules.get(key);
  if (m === undefined) modules.set(key, (m = { url, file: key.slice(key.lastIndexOf("/") + 1), module: null, ex: null, loading: null, failed: null, panic: null }));
  const ps = params === "" ? [] : params.split(",");
  const f = (...args) => call(m, name, ps, result, args);
  Object.defineProperty(f, "ready", { get: () => m.ex !== null || m.failed !== null });
  f.load = () => load(m);
  return f;
}

// resolves when the instance is ready or loading failed (the call that follows throws then); never rejects
function load(m) {
  return (m.loading ??= (async () => {
    try {
      m.module ??= await compile(m.url);
      const imports = { limonite: { panicked: (p, n) => { m.panic = utf8out.decode(new Uint8Array(m.ex.memory.buffer, p, n)); } } };
      const inst = await WebAssembly.instantiate(m.module, imports);
      m.ex = inst.exports;
      m.ex.limonite_wasm_init();
    } catch (e) {
      m.failed = new RustPanic(`panicked at ${m.file}:\ncould not load the WebAssembly module ${m.url}: ${e?.message ?? e}`);
    } finally { m.loading = null; }
  })());
}
async function compile(url) {
  if (url.protocol === "file:") {
    // Node (its fetch does not read files); the name is a variable so that bundlers leave it alone
    const fsp = "node:fs/promises";
    return WebAssembly.compile(await (await import(fsp)).readFile(url));
  }
  const r = await fetch(url);
  if (!r.ok) throw new Error(`HTTP ${r.status} ${r.statusText}`);
  if (WebAssembly.compileStreaming && (r.headers.get("content-type") ?? "").startsWith("application/wasm")) return WebAssembly.compileStreaming(r);
  return WebAssembly.compile(await r.arrayBuffer());
}

function call(m, name, ps, result, args) {
  if (m.failed !== null) throw m.failed;
  const ex = m.ex, alloc = ex.limonite_wasm_alloc;
  const wargs = [], temp = [], back = [];
  // bytes or elements into fresh memory of the module; a view is made after each alloc, which may grow the memory
  const put = (C, a, owned) => {
    const n = a.length, size = C.BYTES_PER_ELEMENT, p = alloc(n * size, size) >>> 0;
    new C(ex.memory.buffer, p, n).set(a);
    wargs.push(p, n);
    if (!owned) temp.push([p, n * size, size]);
    return p;
  };
  for (let i = 0; i < ps.length; i++) {
    const k = ps[i], a = args[i];
    if (k === "&str" || k === "String") put(Uint8Array, utf8in.encode(a), k === "String");
    else if (k.startsWith("&mut [")) { const C = ARRAYS[k.slice(6, -1)]; back.push([C, put(C, a, false), a]); }
    else if (k.startsWith("&[")) put(ARRAYS[k.slice(2, -1)], a, false);
    else if (k.startsWith("Vec<")) put(ARRAYS[k.slice(4, -1)], a, true);
    else if (k === "bool") wargs.push(a ? 1 : 0);
    else wargs.push(a);
  }
  let r;
  try { r = ex[name](...wargs); }
  catch (e) {
    // a trap (a panic, after its hook ran; or a stack overflow): what was in the instance may be half-changed, so it
    // is dropped (a later call, which only a fresh test makes, instantiates the module again), and the panic is
    // thrown as a JS panic is: it poisons the program where it reaches JS (rt.js)
    const msg = m.panic ?? `panicked at ${m.file}:\nWebAssembly trapped in ${name.replace(/^limonite_wasm_/, "")}: ${e?.message ?? e}`;
    m.ex = null; m.panic = null;
    throw new RustPanic(msg);
  }
  const buf = () => ex.memory.buffer;
  for (const [C, p, a] of back) a.set(new C(buf(), p, a.length));
  let out;
  if (result === "String" || result.startsWith("Vec<")) {
    const [p, n, cap] = new Uint32Array(buf(), r >>> 0, 3);
    const C = result === "String" ? Uint8Array : ARRAYS[result.slice(4, -1)];
    const v = new C(buf(), p, n);
    out = result === "String" ? utf8out.decode(v) : v.slice();
    ex.limonite_wasm_free(p, cap * C.BYTES_PER_ELEMENT, C.BYTES_PER_ELEMENT);
  } else out = result === "u32" ? r >>> 0 : result === "u8" ? r & 0xff : result === "u16" ? r & 0xffff : result === "i8" ? (r << 24) >> 24
    : result === "i16" ? (r << 16) >> 16 : result === "u64" ? BigInt.asUintN(64, r) : result === "bool" ? r !== 0 : r;
  for (const [p, n, a] of temp) ex.limonite_wasm_free(p, n, a);
  return out;
}
