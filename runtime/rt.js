// Runtime support for compiled Rust. Exports are imported by name, so unused ones can be dropped by a bundler.

// ---- pointers: everything that points at a value answers `.$v`
export class Obj {
  get $v() { return this; }
  set $v(x) { this.$set(x); }
}
export class Cell {
  constructor(v) { this.$v = v; }
}
// Stands in when a reference to a plain number, bool or pointer is turned into a raw pointer.
export class Copied extends Cell {}
export class FieldRef {
  constructor(o, k) { this.o = o; this.k = k; }
  get $v() { return this.o[this.k]; }
  set $v(x) { this.o[this.k] = x; }
}
// a field reached by moving a pointer to its struct by the field's offset in bytes; casts leave it as it is
class OffField extends FieldRef {}
// A field of the place pointer `p` points at, `o` bytes into it (rustc's layout), in a struct of `n` bytes: the pointer
// kept beside a reference to a field whose address is used (docs/ADDRESSES.md). Its address is its owner's plus `o`, so
// it agrees with the owner's pointer, whether the owner is a local, an array's element, or a field itself.
// It is a FieldRef (of the owner's object, `o`, as it is now) to everything that doesn't need its address.
export class SubField {
  constructor(p, k, at, n) { this.p = p; this.k = k; this.at = at; this.n = n; }
  get o() { return $arr(this.p); }
  get $v() { return $arr(this.p)[this.k]; }
  set $v(x) { $arr(this.p)[this.k] = x; }
}
Object.setPrototypeOf(SubField.prototype, FieldRef.prototype);
// A part of the place `p` points at that is the same JS value as the whole, `o` bytes into it, in a value of `n` bytes:
// an enum kept as its payload alone (`Occupied(t)` is `t`), or a newtype kept as its field
// It is a Cell to everything that doesn't need its address.
export class SameAt {
  constructor(p, at, n) { this.p = p; this.at = at; this.n = n; }
  // (an owner that is an array is its own pointer, `$arr`; written whole, it is written in place)
  get $v() { return $arr(this.p); }
  set $v(x) { if (Array.isArray(this.p) || ArrayBuffer.isView(this.p)) $setArr(this.p, x); else this.p.$v = x; }
}
Object.setPrototypeOf(SameAt.prototype, Cell.prototype);
export class Elem {
  constructor(b, o) { this.b = b; this.o = o; }
  get $v() { return this.b[this.o]; }
  set $v(x) { this.b[this.o] = x; }
}
export class Addr {
  constructor(a) { this.a = a >>> 0; }
  get $v() { throw new Error(`dereferenced address ${this.a}`); }
  set $v(x) { throw new Error(`wrote to address ${this.a}`); }
}
// A pointer to a zero-sized value whose place the JS output does not keep (a `&()` field, a `&ZST` from a slice):
// natively its address is where the value sits, here it is made up (its alignment). It works as a pointer (passed
// around, compared, stored, tested for null); `ptr as usize` ($exposeAddr) throws, rather than give a position that is
// wrong (slab's `key_of` of a `&()`). Core's own `ptr.addr()` still gets the made-up number: NonNull::new uses it.
export class ZstAddr extends Addr {}
// a pointer as an Option of its nonzero address (`NonNull::addr`): None for null
export const $optAddr = (p, size, inline) => (p === null ? null : $addrOf(p, size, inline));
// `ptr as usize`
export function $exposeAddr(p, size, inline) {
  if (p instanceof ZstAddr) throw new Error("the address of a reference to a zero-sized value is not known in the JS output (the value is not stored anywhere), so it cannot be used as a number");
  return $addrOf(p, size, inline);
}
// Raw memory: bytes, plus a map for values that have no byte form (objects and pointers).
class Block {
  constructor(buf, vals) { this.buf = buf; this.dv = new DataView(buf); this.u8 = new Uint8Array(buf); this.vals = vals; }
}
class BlkPtr {
  // `c`: the class of the struct pointed at, when known: a struct written field by field into fresh memory (Arc's
  // allocation) starts as a blank object of it
  constructor(k, o, d, size, c) { this.k = k; this.o = o; this.d = d; this.size = size; this.c = c; }
  get $v() {
    if (this.c !== undefined) {
      const m = this.k.vals ?? (this.k.vals = new Map());
      let v = m.get(this.o);
      if (v === undefined && !m.has(this.o)) { v = this.c.$blank(); m.set(this.o, v); objSlots = true; }
      return v;
    }
    return this.d.get(this.k, this.o);
  }
  set $v(x) { this.d.set(this.k, this.o, x); }
}
// (built with calls marked pure, not spreads, so a bundler can drop the table when nothing uses it)
const dv = (name, ctor = null) => ({
  ctor,
  get: (k, o) => k.dv["get" + name](o, true),
  set: (k, o, x) => k.dv["set" + name](o, x, true),
});
const vals = (k) => { if (k.vals === null) throw new Error("reading an object out of raw bytes"); return k.vals; };
export const $D = {
  Uint8Array: { ctor: Uint8Array, get: (k, o) => k.u8[o], set: (k, o, x) => { k.u8[o] = x; } },
  Int8Array: /* @__PURE__ */ dv("Int8", Int8Array), Uint16Array: /* @__PURE__ */ dv("Uint16", Uint16Array), Int16Array: /* @__PURE__ */ dv("Int16", Int16Array),
  Uint32Array: /* @__PURE__ */ dv("Uint32", Uint32Array), Int32Array: /* @__PURE__ */ dv("Int32", Int32Array), Float32Array: /* @__PURE__ */ dv("Float32", Float32Array),
  Float64Array: /* @__PURE__ */ dv("Float64", Float64Array), BigInt64Array: /* @__PURE__ */ dv("BigInt64", BigInt64Array), BigUint64Array: /* @__PURE__ */ dv("BigUint64", BigUint64Array),
  bool: { ctor: null, get: (k, o) => k.u8[o] !== 0, set: (k, o, x) => { k.u8[o] = x ? 1 : 0; } },
  // a thin pointer in bytes is its address; read back, it is a bare address
  // a thin pointer in bytes is its address, and its object is kept beside it: read back while the bytes still hold that
  // address, it is the pointer again (a Box or Rc stored in raw memory); otherwise a bare address
  ptr: { ctor: null, get: (k, o) => { const a = k.dv.getUint32(o, true), v = k.vals?.get(o); return v !== undefined && v !== null && typeof v === "object" && $addrOf(v) === a ? v : $addr(a); },
    set: (k, o, x) => { const a = $addrOf(x); k.dv.setUint32(o, a, true); if (x !== null && typeof x === "object" && !(x instanceof Addr)) { if (k.vals === null) k.vals = new Map(); objSlots = true; k.vals.set(o, x); } else k.vals?.delete(o); } },
  obj: { ctor: null, get: (k, o) => { const v = vals(k).get(o); if (v === undefined && !vals(k).has(o)) throw new Error("reading an object out of raw bytes"); return v; }, set: (k, o, x) => { objSlots = true; vals(k).set(o, x); } },
};
const blockOf = new WeakMap(); // ArrayBuffer -> Block, for raw allocations
// raw memory from the allocator; null when it cannot be had (Rust's allocation failure), as in a 32-bit address space
export function $alloc(size) {
  let buf;
  try { buf = new ArrayBuffer(size); } catch { return null; }
  if (tryPlace(buf, size) < 0) return null;
  const k = new Block(buf, new Map()); k.alloc = true; blockOf.set(buf, k); return new Elem(k.u8, 0);
}
// raw memory that may hold objects: allocated by $alloc, or already holding some
// std's catch_unwind. Programs are built with panic=abort, so nothing is unwound: a panic that gets this far
// stops with an error saying so, rather than being caught with its destructors skipped.
export function $catchUnwind(f, data) {
  try { f(data); return 0; } catch (e) {
    if (e instanceof RustPanic) throw new Error("not supported by the JS backend: catch_unwind caught a panic (unwinding needs panic=unwind)\n" + e.message);
    throw e;
  }
}
// std's clocks, as a Duration (class C: whole seconds as a u64, then nanoseconds), both the time origin (a fixed
// point in Unix time) plus performance.now(): monotonic for Instant, and far enough from zero that `now() - 5 s` does
// not underflow, as it would counting from the time origin
export function $now(C) {
  const ms = performance.timeOrigin + performance.now();
  const s = Math.floor(ms / 1000);
  return new C(BigInt(s), Math.min(999999999, Math.round((ms - s * 1000) * 1e6)));
}
// thread::sleep: blocks with Atomics.wait, which Node, Bun, Deno and web workers allow; a browser's main thread does not
// (nor a page without SharedArrayBuffer), and there it panics as std does where it cannot sleep
let sleepCell;
export function $sleep(secs, nanos) {
  const ms = Number(secs) * 1000 + nanos / 1e6;
  sleepCell ??= typeof SharedArrayBuffer === "function" ? new Int32Array(new SharedArrayBuffer(4)) : null;
  const cannot = (why) => $panic(`can't sleep: ${why}`, "std::thread::sleep");
  if (sleepCell === null) cannot("this host has no SharedArrayBuffer to wait on (a page that is not cross-origin isolated)");
  const end = performance.now() + ms;
  // at least the time asked for: Atomics.wait may wake early
  for (let left = ms; left > 0; left = end - performance.now()) {
    try { Atomics.wait(sleepCell, 0, 0, left); } catch (e) { cannot("a browser's main thread cannot block (sleep in a worker, or await a timer)"); }
  }
}
// environment variables: the host's process.env (Node, Bun, Deno); a browser has none
const hostEnv = () => globalThis.process?.env ?? null;
export function $envAll() { const e = hostEnv(); return e === null ? "" : Object.entries(e).map(([k, v]) => k + "\0" + v).join("\0"); }
export function $envGet(k) { const v = hostEnv()?.[k]; return typeof v === "string" ? v : null; }
export function $envSet(k, v) { const e = hostEnv(); if (e === null) return false; if (v === null) delete e[k]; else e[k] = v; return true; }
// fills n bytes at p from crypto.getRandomValues (getrandom's custom backend)
export function $fillRandom(p, n) {
  const r = new Uint8Array(n);
  for (let i = 0; i < n; i += 65536) globalThis.crypto.getRandomValues(r.subarray(i, Math.min(n, i + 65536)));
  if (p instanceof Elem && p.b instanceof Uint8Array) p.b.set(r, p.o); else for (let i = 0; i < n; i++) $padd(p, i).$v = r[i];
}
export function $realloc(p, n, m) { const q = $alloc(m); $copy(p, q, Math.min(n, m)); return q; }
// set once any raw memory holds an object; until then, bytes are only bytes and copies need not look for objects
let objSlots = false;
const holdsObjects = (buf) => { const k = blockOf.get(buf); return !!k && (k.alloc || k.vals?.size > 0); };
const raw = (p) => (p instanceof Elem && ArrayBuffer.isView(p.b) && holdsObjects(p.b.buffer) ? $pcast(p, $D.obj, p.b.BYTES_PER_ELEMENT) : p);
const block = (buf) => { let k = blockOf.get(buf); if (!k) blockOf.set(buf, (k = new Block(buf, new Map()))); return k; };
// A pointer to part of a single number held in a cell, a field, or an element.
class PunPtr {
  constructor(p, from, o, d, size) { this.p = p; this.from = from; this.o = o; this.d = d; this.size = size; }
  load() { if (this.from === $D.obj || this.from === undefined) throw new Error("reading the bytes of an object"); const k = new Block(new ArrayBuffer(this.from.n ?? 16), null); this.from.set(k, 0, this.p.$v); return k; }
  get $v() { return this.d.get(this.load(), this.o); }
  set $v(x) { const k = this.load(); this.d.set(k, this.o, x); this.p.$v = this.from.get(k, 0); }
}
// The byte form of a plain struct, used like a $D entry: [field, offset, kind], where kind is a $D entry,
// a nested layout, "ptr", or the length of a byte array. Pointers read back out of bytes are bare addresses.
// (one per class and size: a pointer cast to bytes and back (`map_addr`, `with_addr`) recognizes its own layout,
// and is the pointer it was, writes through it reaching the struct)
const layouts = new WeakMap();
export const $layout = (C, n, F) => { let m = layouts.get(C); if (m === undefined) layouts.set(C, (m = new Map())); let L = m.get(n); if (L === undefined) m.set(n, (L = mkLayout(C, n, F))); return L; };
const mkLayout = (C, n, F) => ({ n, C, F,
  get: (k, o) => new C(...F.map(([, at, d]) => (typeof d === "number" ? k.u8.slice(o + at, o + at + d) : d === "ptr" ? $addr(k.dv.getUint32(o + at, true)) : d.get(k, o + at)))),
  set: (k, o, x) => { for (const [f, at, d] of F) { const v = x[f]; if (typeof d === "number") k.u8.set(v, o + at); else if (d === "ptr") k.dv.setUint32(o + at, $addrOf(v), true); else d.set(k, o + at, v); } },
});
// a whole aggregate local a raw pointer may point into, assigned (cg.rs `whole_in_place`): its object written in place
// once it has one, as natively its memory is
export const $inPlace = (cur, x) => (cur === undefined || cur === x ? x : (cur.$set(x), cur));
export const $inPlaceArr = (cur, x) => (cur === undefined || cur === x ? x : ($setArr(cur, x), cur));
// an array of one-byte Options kept as null-or-value (a number or bool), as bytes with None as the niche's value, and back
export const $nicheOut = (a, nv, C) => Uint8Array.from(a, (x) => (x === null ? nv : x === true ? 1 : x === false ? 0 : x));
export const $unNiche = (x, nv) => (x === nv ? null : x);
export const $nicheIn = (u, nv, bool, n) => Array.from({ length: n }, (_, i) => (u[i] === nv ? null : bool ? u[i] !== 0 : u[i]));
// An array of plain structs as bytes, and bytes as `n` of them, through the struct's layout (cg.rs `transmute`;
// an array of objects that are references is their addresses, `$bits`)
export function $structsToBytes(a, L) { const k = new Block(new ArrayBuffer(a.length * L.n), null); for (let i = 0; i < a.length; i++) L.set(k, i * L.n, a[i]); return k.u8; }
export function $bytesToStructs(u8, L, n) { const k = new Block(u8.slice().buffer, null); return Array.from({ length: n }, (_, i) => L.get(k, i * L.n)); }
// A union's struct member, kept in the union's bytes (cg.rs `field`, docs/FLATTEN.md): a view whose fields read and
// write the bytes, decoded whole as a copy ($clone), written whole field by field ($set)
const blocks = new WeakMap();
const blockAt = (u) => { let k = blocks.get(u.buffer); if (k === undefined) blocks.set(u.buffer, (k = new Block(u.buffer, null))); return k; };
function viewProto(L) {
  if (L.proto) return L.proto;
  const P = Object.create(L.C.prototype);
  for (const [f, at, d] of L.F) {
    Object.defineProperty(P, f, typeof d === "number"
      ? { get() { return this.$k.u8.subarray(this.$o + at, this.$o + at + d); }, set(x) { this.$k.u8.set(x, this.$o + at); } }
      : d.F ? { get() { return view(this.$k, this.$o + at, d); }, set(x) { d.set(this.$k, this.$o + at, x); } }
      : { get() { return d.get(this.$k, this.$o + at); }, set(x) { d.set(this.$k, this.$o + at, x); } });
  }
  Object.defineProperty(P, "$clone", { value() { return L.get(this.$k, this.$o); } });
  Object.defineProperty(P, "$set", { value(x) { L.set(this.$k, this.$o, x); } });
  Object.defineProperty(P, "$v", { get() { return this; }, set(x) { L.set(this.$k, this.$o, x); } });
  return (L.proto = P);
}
const view = (k, o, L) => { const v = Object.create(viewProto(L)); v.$k = k; v.$o = o; return v; };
export const $structAt = (u, o, L) => view(blockAt(u), u.byteOffset + o, L);
export const $unionOfStruct = (n, L, v) => { const r = new Uint8Array(n); L.set(blockAt(r), 0, v); return r; };
// A byte pointer to a struct. `ro` (from a *const cast) lets it hand out copies of its bytes as arrays.
export function $bytesOf(p, L, ro) {
  if (p === null || p instanceof Addr || p instanceof Off || p instanceof Copied) return $pun(p);
  // (a struct in raw memory: its bytes are that memory's, with the objects it holds, as realloc and copies need)
  if (p instanceof BlkPtr) return new BlkPtr(p.k, p.o, $D.Uint8Array, 1);
  // (a struct's bytes viewed at an offset, as that struct: the same bytes, `map_addr` untagging a tagged pointer)
  if (p instanceof PunPtr) { const v = new PunPtr(p.p, p.from, p.o, $D.Uint8Array, 1); v.ro = ro; return v; }
  const v = new PunPtr(p, L, 0, $D.Uint8Array, 1); v.ro = ro; return v;
}
// an array of `m` numbers as bytes, whole: copies in and out
export const $arrLayout = (D, m) => { const n = m * D.ctor.BYTES_PER_ELEMENT; return { n, get: (k, o) => new D.ctor(k.u8.slice(o, o + n).buffer), set: (k, o, x) => { k.u8.set(new Uint8Array(x.buffer, x.byteOffset, n), o); } }; };
const byteRun = (n) => ({ n, get: (k, o) => k.u8.slice(o, o + n), set: (k, o, x) => { k.u8.set(x, o); } });
export function $pcast(p, d, size, from, c) {
  if (p instanceof PunByte) return p.f ?? p;
  if (p instanceof Off || p instanceof OffField) return p;
  // (a pointer made unreadable by a cast, `*mut [T]` as `*mut u8`, cast back to objects: the pointer it was)
  if (p instanceof Pun) p = p.p;
  // (a pointer into an array of objects, seen as bytes for a while (`*mut [T]` as `*mut u8`), cast back to objects:
  // the pointer it is)
  if (d === $D.obj && p instanceof Elem && !ArrayBuffer.isView(p.b)) return p;
  if (p instanceof BlkPtr) return new BlkPtr(p.k, p.o, d, size, c);
  if (p instanceof PunPtr) return p.o === 0 && (p.from === d || d === $D.obj || p.from?.owner) ? p.p : new PunPtr(p.p, p.from, p.o, d, size);
  // a struct's pointer as a pointer to the number at its offset 0 (a #[repr(C)] header such as a reference count)
  if (p instanceof Obj && p.constructor.$first !== undefined && $D[p.constructor.$first[1]] === d) return new FieldRef(p, p.constructor.$first[0]);
  if (from === undefined && d !== $D.obj && !(p instanceof Elem) && !(p instanceof Addr) && p !== null) return new PunPtr(p, $D.obj, 0, d, size);
  if (from && from !== d && (p instanceof Cell || p instanceof FieldRef || (p instanceof Elem && !ArrayBuffer.isView(p.b)))) return new PunPtr(p, from, 0, d, size);
  if (p instanceof Elem && ArrayBuffer.isView(p.b)) {
    const at = p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT;
    // (into an array that is a field, as the struct it is in, `container_of`: that struct, when the pointer is at its
    // start, or the element at that distance in an array of them)
    const fo = d === $D.obj && c !== undefined ? fieldOfBuffer.get(p.b.buffer) : undefined;
    if (fo !== undefined) {
      let pos = at - fo[3] + fo[1], ow = fo[0], n = fo[2];
      // (only a struct of the class asked for: a byte array field cast to another type, a sort's scratch space in
      // `AlignedStorage`, is raw memory of that type, below)
      const isC = (o) => o instanceof c || (o !== null && typeof o === "object" && o.$v instanceof c);
      // (the owner a field itself, `&s.inner.b[2]` back to `s`: up to the struct as big as asked for)
      while (ow instanceof SubField && (size > n || pos < 0 || !isC(ow))) { pos += ow.at; n = ow.n; ow = ow.p; }
      if (pos === 0 && isC(ow)) return ow;
      if (ow instanceof Elem && !ArrayBuffer.isView(ow.b) && pos % n === 0 && ow.b[ow.o + pos / n] instanceof c) return new Elem(ow.b, ow.o + pos / n);
    }
    if (d.ctor && d.ctor === p.b.constructor) return p;
    if (d.ctor && at % size === 0) return new Elem(new d.ctor(p.b.buffer, 0, Math.floor(p.b.buffer.byteLength / size)), at / size);
    return new BlkPtr(block(p.b.buffer), at, d, size, c);
  }
  return p;
}
export function $load32(p, k = 0) {
  if (p instanceof Elem && p.b instanceof Uint8Array && p.o + k + 4 <= p.b.length) { const b = p.b, o = p.o + k; return (b[o] | (b[o + 1] << 8) | (b[o + 2] << 16) | (b[o + 3] << 24)) >>> 0; }
  return $pcast(k ? $padd(p, k) : p, $D.Uint32Array, 4, $D.Uint8Array).$v;
}
// (a row of an array of arrays: its first element in a flat view of all the rows, so a pointer or a slice from it
// may run past the row's end, as natively the rows are one run, docs/FLATTEN.md)
export const $arrPtr = (a) => (a instanceof ArrWin ? new Elem(a.b, a.o) : a instanceof Elem && isRow(a.b, a.o) ? new Elem(flatOf(a.b), a.o * a.b[a.o].length) : a instanceof Elem || a instanceof FieldRef || a instanceof Cell ? new Elem(a.$v, 0) : a instanceof Addr ? a : new Elem(a, 0));
const isRow = (b, o) => !ArrayBuffer.isView(b) && o < b.length && (ArrayBuffer.isView(b[o]) || Array.isArray(b[o]));
// An array of arrays (rows) seen as one run of their elements, one level down: element k is rows[k / N][k % N], read
// and written there; its length follows the rows (a Vec<[T; N]> that grows). One view per array of rows.
const flats = new WeakMap();
function flatOf(rows) {
  let v = flats.get(rows);
  if (v !== undefined) return v;
  const N = () => (rows.length ? rows[0].length : 0), len = () => rows.length * N();
  const ix = (k) => (typeof k === "string" && /^\d+$/.test(k) ? +k : -1);
  const at = (i) => { const n = N(); return [rows[Math.floor(i / n)], i % n]; };
  v = new Proxy([], {
    get: (t, k, r) => {
      const i = ix(k);
      if (i >= 0) { if (i >= len()) return undefined; const [row, j] = at(i); return row[j]; }
      if (k === "length") return len();
      // (a copy, `[T; N * M]` read by value: of the rows' element type)
      if (k === "slice") return (a = 0, e = len()) => { const C = ArrayBuffer.isView(rows[0]) ? rows[0].constructor : Array, c = new C(Math.max(0, e - a)); for (let i = a; i < e; i++) c[i - a] = r[i]; return c; };
      // (as a typed array's: a live view of a part, and a copy into it, for windows over the run, `ArrWin`)
      if (k === "subarray") return (a = 0, e = len()) => partOf(r, a, e);
      if (k === "set") return (src, o = 0) => { for (let i = 0; i < src.length; i++) r[o + i] = src[i]; };
      return Reflect.get(t, k, r);
    },
    set: (t, k, x) => { const i = ix(k); if (i < 0) return Reflect.set(t, k, x); if (i < len()) { const [row, j] = at(i); row[j] = x; } return true; },
  });
  flats.set(rows, v);
  rowsOf.set(v, rows);
  // (its addresses are the rows': it starts where its outer array does, its elements as far apart as theirs)
  fieldOf.set(v, [rows, 0, 16]);
  if (rows.length && ArrayBuffer.isView(rows[0])) strides.set(v, rows[0].BYTES_PER_ELEMENT);
  return v;
}
const rowsOf = new WeakMap();
// the bytes of a field's owner, reached from the field (`container_of`), known by their size only
const ownerViews = new Map();
const ownerBytes = (n) => { let o = ownerViews.get(n); if (o === undefined) ownerViews.set(n, (o = { n, owner: true, get() { throw new Error("reading the bytes of a struct reached from its field"); }, set() { throw new Error("writing the bytes of a struct reached from its field"); } })); return o; };
// elements a to e of a flat view, live
function partOf(f, a, e) {
  const n = e - a, ix = (k) => (typeof k === "string" && /^\d+$/.test(k) ? +k : -1);
  return new Proxy([], {
    get: (t, k, r) => { const i = ix(k); if (i >= 0) return i < n ? f[a + i] : undefined; if (k === "length") return n; if (k === "slice") return (x = 0, y = n) => f.slice(a + x, a + y); if (k === "subarray") return (x = 0, y = n) => partOf(f, a + x, a + y); if (k === "set") return (src, o = 0) => f.set(src, a + o); return Reflect.get(t, k, r); },
    set: (t, k, x) => { const i = ix(k); if (i < 0) return Reflect.set(t, k, x); if (i < n) f[a + i] = x; return true; },
  });
}
// `*const [[T; N]; M]` as `*const [T; N * M]`: the flat view of the rows
export const $flatRows = (p) => flatOf($arr(p));
// `*const [[T; N]; M]` as `*const [[T; K]; L]` (N * M = K * L): rows of K over the flat view, live (swaps copy first)
export function $reshape(p, k) {
  const f = flatOf($arr(p)), m = () => Math.floor(f.length / k), ix = (x) => (typeof x === "string" && /^\d+$/.test(x) ? +x : -1);
  const v = new Proxy([], {
    get: (t, x, r) => { const i = ix(x); if (i >= 0) return i < m() ? partOf(f, i * k, (i + 1) * k) : undefined; if (x === "length") return m(); return Reflect.get(t, x, r); },
    set: (t, x, y) => { const i = ix(x); if (i < 0) return Reflect.set(t, x, y); if (i < m()) for (let j = 0; j < k; j++) f[i * k + j] = y[j]; return true; },
  });
  windows.add(v);
  return v;
}
// `*const [T; N]` to `*const [T]`: the slice at the array's first element, whichever form its pointer takes
export const $arrSlice = (a, n) => { const p = $arrPtr(a); return new Slice(p.b, p.o, n); };
// A pointer to [T; N] inside a longer run of T. The arrays it hands out are views of the same memory.
class ArrWin {
  constructor(b, o, n) { this.b = b; this.o = o; this.n = n; }
  get $v() { return this.b.subarray(this.o, this.o + this.n); }
  set $v(x) { this.b.set(x, this.o); }
}
// A shared pointer to one object, as a pointer to [T; 1]. Objects are shared, so the array aliases it.
export function $one(p) {
  // (a String, Vec or slice, or a trait object, is a value that stands for itself, as an Obj does)
  const v = p instanceof Obj || p instanceof Slice || p instanceof Dyn || (typeof p === "function" && p.vt !== undefined) || Array.isArray(p) || ArrayBuffer.isView(p) ? p : p instanceof Elem || p instanceof FieldRef || p instanceof Cell ? p.$v : undefined;
  if (typeof v === "object" && v !== null) return [v];
  return $ptrArr(p, 1);
}
// [T; N] at an unaligned place in raw memory. Valid Rust reads and writes it only whole (read/write_unaligned),
// so reads hand out a copy and writes store every element.
class BlkArr {
  constructor(k, o, d, size, n) { this.k = k; this.o = o; this.d = d; this.size = size; this.n = n; }
  get $v() { const r = this.d.ctor ? new this.d.ctor(this.n) : new Array(this.n); for (let i = 0; i < this.n; i++) r[i] = this.d.get(this.k, this.o + i * this.size); return r; }
  set $v(x) { for (let i = 0; i < this.n; i++) this.d.set(this.k, this.o + i * this.size, x[i]); }
}
// `slice::from_mut` of a plain value in a field or cell: an array of one whose element is the field itself
class Alias1 {
  constructor(p) { this.p = p; }
  get 0() { return this.p.$v; }
  set 0(x) { this.p.$v = x; }
  get length() { return 1; }
}
export const $oneMut = (p, C) => (p instanceof Elem || p instanceof Addr || p instanceof BlkPtr ? $ptrArr(p, 1) : new Alias1(p));
// a flat array built from its parts (generic-array's tree of structs)
export function $cat(C, n, parts) { const r = new C(n); let o = 0; for (const p of parts) { if (typeof p === "object" && p !== null && "length" in p) { r.set(p, o); o += p.length; } else r[o++] = p; } return r; }
// a union of numbers, as its bytes, with one field written
// (small arrays go through the scratch buffer: a view onto a fresh array's buffer costs V8 far more than the copy)
// a byte union's 128-bit member, as a place: its first 16 bytes, little-endian
class U128At {
  constructor(u, s) { this.u = u; this.s = s; }
  get $v() { let x = 0n; for (let j = 15; j >= 0; j--) x = (x << 8n) | BigInt(this.u[j]); return this.s ? BigInt.asIntN(128, x) : x; }
  set $v(v) { let x = BigInt.asUintN(128, v); for (let j = 0; j < 16; j++) { this.u[j] = Number(x & 255n); x >>= 8n; } }
}
export const $u128At = (u, s) => new U128At(u, s);
export function $unionOf(n, C, v) { const r = new Uint8Array(n); if (ArrayBuffer.isView(v)) putBytes(r, v);
  // (a 128-bit integer: its 16 bytes, little-endian)
  else if (typeof v === "bigint" && !setter.has(C)) { let x = BigInt.asUintN(128, v); for (let j = 0; j < 16 && j < n; j++) { r[j] = Number(x & 255n); x >>= 8n; } } else if (C === Float32Array || C === Float64Array) new C(r.buffer, 0, 1)[0] = v; else { scratch[setter.get(C)](0, v, true); for (let j = 0; j < C.BYTES_PER_ELEMENT; j++) r[j] = scratchBytes[j]; } return r; }
export const $oneOf = (p, C) => (p instanceof Elem || p instanceof Addr || p instanceof BlkPtr ? $ptrArr(p, 1) : C === Array ? [p.$v] : C.of(p.$v));
export function $ptrArr(p, n, ro) {
  if (p instanceof Addr) return p;
  if (p instanceof OffField) return p.$v; // a field holding the whole array
  if (p instanceof BlkPtr) return new BlkArr(p.k, p.o, p.d, p.size, n);
  if (p instanceof PunPtr && p.d === $D.Uint8Array && p.from.n) {
    if (!p.ro) throw new Error("a writable array view of a struct's bytes is not supported");
    const v = new PunPtr(p.p, p.from, p.o, byteRun(n), n); v.ro = true; return v;
  }
  // a pointer to a whole array is the array itself; to part of a longer one, a window onto it
  if (p instanceof Elem) {
    // (in a flat view of rows, at a row's start, as a pointer to that row, which slices go on from: as_chunks of an
    // as_flattened)
    const rows = rowsOf.get(p.b);
    if (rows !== undefined && rows.length && rows[0].length === n && p.o % n === 0) return new Elem(rows, p.o / n);
    if (p.o === 0 && p.b.length === n) return p.b;
    if (ArrayBuffer.isView(p.b) || rows !== undefined) return new ArrWin(p.b, p.o, n);
    // part of a plain JS array: nothing can change it while it is shared, so a copy reads the same
    if (ro) return p.b.slice(p.o, p.o + n);
  }
  throw new Error("cannot view this pointer as an array");
}
// `n` counts elements of `size` bytes. Arrays and raw memory move by elements; addresses move by bytes.
// `$padd(p, n, size).$v` and its store, without making the pointer when it is an index into an array
export const $at = (p, n, size) => (p instanceof Elem ? p.b[p.o + (n | 0)] : $padd(p, n, size).$v);
export function $setAt(p, n, size, x) { if (p instanceof Elem) p.b[p.o + (n | 0)] = x; else $padd(p, n, size).$v = x; }
// (the width of what a byte view sees: a layout's size, or a number's)
const wd = (f) => f?.n ?? f?.ctor?.BYTES_PER_ELEMENT;
export function $padd(p, n, size = 1) {
  n |= 0;
  if (n === 0) return p;
  if (p instanceof Elem) return new Elem(p.b, p.o + n);
  if (p instanceof BlkPtr) return new BlkPtr(p.k, p.o + n * p.size, p.d, p.size, p.c);
  if (p instanceof PunPtr) {
    let base = p.p, o = p.o + n * p.size, from = p.from;
    // (outside a field's bytes, `container_of`: the owner's bytes at the field's offset plus this; the owner's layout
    // isn't known here, only its size, so the view is its owner's until cast back to it)
    while ((base instanceof SubField || base instanceof SameAt) && wd(from) && (o < 0 || o >= wd(from))) { o += base.at; from = ownerBytes(base.n); base = base.p; }
    // (the bytes of an element of an array of structs, past its end or before its start: those of the element there)
    const w = from?.n;
    if (w && base instanceof Elem && !ArrayBuffer.isView(base.b) && (o < 0 || o >= w)) { const k = Math.floor(o / w); base = new Elem(base.b, base.o + k); o -= k * w; }
    const q = new PunPtr(base, from, o, p.d, p.size); q.ro = p.ro; return q;
  }
  if (p instanceof ArrWin) return new ArrWin(p.b, p.o + n * p.n, p.n);
  if (p instanceof PunByte) return $padd(p.p, p.o + n * size, 1);
  if (p === null) return new Addr(n * size);
  if (p instanceof Addr) return $addr(p.a + n * size);
  if (p instanceof Off) return off(p.p, p.o + n * size);
  if (p instanceof Pun) {
    const f = offField(p.p, n * size);
    // (a byte of a struct that holds pointers: a byte to copy, ByteOf, or cast, the field at that offset)
    if (p.n && size === 1 && n > 0 && n < p.n) return new PunByte(p, n, f);
    if (f !== null) return f;
    // (past the counts of an Rc's or Arc's inner object of a slice or str, shims.rs `allocate_for_ptr`: the value's
    // first element, as std's UniqueRcUninit::data_ptr finds it by offset)
    const q = p.p;
    if (n * size > 0 && q !== null && typeof q === "object" && Object.getPrototypeOf(q) === Object.prototype && "strong" in q) {
      const v = q.value ?? q.data;
      if (Array.isArray(v) || ArrayBuffer.isView(v)) return new Elem(v, 0);
    }
  }
  return off(p, n * size);
}
// A pointer moved off a value that has no byte form (a tagged pointer, or one step past an object).
// Its address is right, and moving it back gives the original pointer, but nothing can be read or written through it.
class Off {
  constructor(p, o) { this.p = p; this.o = o; }
  get $v() { throw new Error("reading through a pointer moved off its object"); }
  set $v(x) { throw new Error("writing through a pointer moved off its object"); }
}
const off = (p, o) => (o === 0 ? p : new Off(p, o));
// the field `o` bytes into the struct a pointer points at, when its class knows its fields' offsets
function offField(q, o) {
  const x = q instanceof Obj ? q : q instanceof Elem || q instanceof FieldRef || q instanceof Cell || (q instanceof BlkPtr && (q.c !== undefined || q.k.vals?.has(q.o))) ? q.$v : null;
  const k = x?.constructor?.$offs?.[o];
  return k === undefined ? null : new OffField(x, k);
}
const base = (p) => (p instanceof Off ? [p.p, p.o] : [p, 0]);
// where a pointer into bytes sits: its buffer and byte offset. Views made by casts differ as objects, not as places.
const bytePos = (p) => (p instanceof Elem && ArrayBuffer.isView(p.b) ? [p.b.buffer, p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT] : p instanceof BlkPtr ? [p.k.buf, p.o] : p instanceof ArrWin ? [p.b.buffer, p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT] : null);
export function $psub(a, c, size = 1) {
  if (a === c) return 0;
  if (a instanceof Elem && c instanceof Elem && a.b === c.b) return a.o - c.o;
  if (a instanceof ArrWin && c instanceof ArrWin && a.b === c.b) return (a.o - c.o) / a.n;
  if (a instanceof BlkPtr && c instanceof BlkPtr && a.k === c.k) return ((a.o - c.o) / a.size) | 0;
  if (a instanceof PunPtr && c instanceof PunPtr && a.p === c.p) return ((a.o - c.o) / a.size) | 0;
  const x = bytePos(a), y = x && bytePos(c);
  if (y && x[0] === y[0]) return ((x[1] - y[1]) / size) | 0;
  if ((a === null || a instanceof Addr) && (c === null || c instanceof Addr)) return (($addrOf(a) - $addrOf(c)) / size) | 0;
  // (two pointers to one place may be two objects: `&x` made twice is two FieldRefs of the same cell)
  if (a instanceof Off || c instanceof Off) { const [x, i] = base(a), [y, j] = base(c); if (x === y || $peq(x, y)) return ((i - j) / size) | 0; }
  throw new Error("pointer difference between unrelated pointers");
}
export function $peq(a, c) {
  if (a === c) return true;
  if (a instanceof Copied && c !== null || c instanceof Copied && a !== null) throw new Error("comparing the addresses of references to plain values is not supported");
  if (a instanceof Elem && c instanceof Elem && a.b === c.b) return a.o === c.o;
  // an element that is an object, and that object (`&v[i]`, kept as the object, against `v.as_ptr().add(i)`)
  if (a instanceof Elem && !ArrayBuffer.isView(a.b) && a.b[a.o] === c && typeof c === "object") return true;
  if (c instanceof Elem && !ArrayBuffer.isView(c.b) && c.b[c.o] === a && typeof a === "object") return true;
  if (a instanceof SameAt && c instanceof SameAt) return a.at === c.at && $peq(a.p, c.p);
  // a field's pointer (SubField), and another pointer to that field: the same owner's, or the object the field holds
  if (a instanceof SubField || c instanceof SubField) {
    const [x, y] = a instanceof SubField ? [a, c] : [c, a];
    if (y instanceof SubField) return x.k === y.k && x.at === y.at && $peq(x.p, y.p);
    if (y instanceof FieldRef) return x.k === y.k && x.p.$v === y.o;
    const v = x.$v; if (typeof v === "object" && v !== null && v === y) return true;
  }
  const x = bytePos(a), y = x && bytePos(c);
  if (y) return x[0] === y[0] && x[1] === y[1];
  if (a instanceof ArrWin && c instanceof ArrWin) return a.b === c.b && a.o === c.o;
  if (a instanceof FieldRef && c instanceof FieldRef) return a.o === c.o && a.k === c.k;
  if (a instanceof Addr && c instanceof Addr) return a.a === c.a;
  if (a instanceof Off && c instanceof Off) return a.p === c.p && a.o === c.o;
  if (a instanceof PunPtr && c instanceof PunPtr) return a.p === c.p && a.o === c.o;
  // pointers into different objects are equal only at the same address. Two objects that have none yet are apart;
  // if one side has an address, the other gets one to compare (a freed range can be given again, as natively)
  const u = knownAddr(a), v = knownAddr(c);
  if (u === undefined && v === undefined) return false;
  try { return (u ?? $addrOf(a)) === (v ?? $addrOf(c)); } catch { return false; }
}
// a pointer's address if its object already has one (without giving it one)
function knownAddr(p) {
  if (p === null) return 0;
  if (p instanceof Addr) return p.a;
  if (p instanceof BlkPtr) { const a = addrs.get(p.k.buf); return a === undefined ? undefined : a + p.o; }
  if (p instanceof SubField || p instanceof SameAt) { const a = knownAddr(p.p); return a === undefined ? undefined : a + p.at; }
  if (p instanceof Elem) {
    if (ArrayBuffer.isView(p.b)) { const a = addrs.get(p.b.buffer); return a === undefined ? undefined : a + p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT; }
    // (past its range, it is placed again when asked: not known yet)
    const a = addrs.get(p.b), s = strides.get(p.b) ?? 16, n = spans.get(p.b); return a === undefined || n !== undefined && (p.o + 1) * s > n ? undefined : a + p.o * s;
  }
  return undefined;
}
// `<` on pointers compares addresses, for any two pointers (offset_from needs one allocation; ordering does not)
export const $pcmp = (a, c, size, inline) => {
  if ($peq(a, c)) return 0;
  if (a instanceof Elem && c instanceof Elem && a.b === c.b) return a.o - c.o;
  const x = $addrOf(a, size, inline), y = $addrOf(c, size, inline);
  return x < y ? -1 : x > y ? 1 : 0;
};
export const $feq = (a, c) => a instanceof Slice ? a.b === c.b && a.o === c.o && a.len === c.len : $peq(a.p, c.p) && a.vt === c.vt;
export const $addr = (n) => (n === 0 ? null : new Addr(n));
// TypeId equality (core's type_id_eq): its pointer-sized words, which hold bits of the type's hash, compared as addresses
const tidWord = (x) => (x instanceof Addr ? x.a : $addrOf(x));
export const $tidEq = (a, b) => { if (a === b) return true; for (let i = 0; i < a.length; i++) if (tidWord(a[i]) !== tidWord(b[i])) return false; return true; };
// Addresses are made up when first asked for. An element of a JS array (one that isn't a typed array) is at the array's
// address plus its index times the array's stride, whether it is a number or an object (docs/ADDRESSES.md).
const addrs = new WeakMap();
// Each JS array's stride: the size of its elements, learned from the first address asked for with the element's size
// (cg.rs `addr_size`: the pointee's, except for type-erased views, `*const u8` or `*const ()`, which give none). Asked
// for without one, the stride is 16 until a size is known. A size that disagrees with what was used before, or comes
// after addresses were given at 16, stops the program: two strides would give one element two addresses.
const strides = new WeakMap(), at16 = new WeakSet();
// objects that are an array's elements, at the slot last asked for them ([array, index]): a bare reference to one (the
// object itself) gives that slot's address while the object is still there, so it agrees with the element's pointer
// (and follows the array when it moves). Moved elsewhere, the object gets its new slot's address when that is asked
// for, as natively a moved value is somewhere else, and its own until then.
const slotOf = new WeakMap();
// a reference to an element that is an object of a type whose addresses the program uses (cg.rs `addressed`,
// docs/STORED.md): the object, with where it sits recorded, as the reference may be stored and its address asked later
export function $slot(b, i) { const v = b[i]; if (typeof v === "object" && v !== null && !ArrayBuffer.isView(b)) slotOf.set(v, [b, i]); return v; }
// (a field: its owner and offset, the owner's own place found the same way)
const ownerOf = new WeakMap();
export function $slotIn(o, k, at, n) { const v = o[k]; if (typeof v === "object" && v !== null) ownerOf.set(v, [o, k, at, n]); return v; }
// (`v`: the object the pointer `p` points at, as the code reads it; recorded when `p` is an element's)
export function $slotted(p, v) { if (p instanceof Elem && !ArrayBuffer.isView(p.b) && typeof v === "object" && v !== null && p.b[p.o] === v) slotOf.set(v, [p.b, p.o]); return v; }
function strideOf(b, size) {
  const s = strides.get(b);
  if (s !== undefined) {
    if (size !== undefined && size !== s) throw new Error(`the address of an element as ${size} bytes, in an array whose elements' addresses were taken as ${s} bytes (a pointer cast to another type?)`);
    return s;
  }
  if (size === undefined) { at16.add(b); return 16; }
  if (at16.has(b) && size !== 16) throw new Error(`the address of an element as ${size} bytes, in an array whose elements' addresses were already taken without a size (as 16 bytes)`);
  strides.set(b, size);
  return size;
}
// the range an array's addresses take (bytes): room for it to grow in place, twice its length. A Vec's array grows in
// place; natively it would move, so an element past the range moves the array to a new one (`arrayBase`), rather than
// share addresses with the next allocation
const arraySpan = (b, s, o) => Math.max(2 * (Math.max(b.length, o) + 1), 16) * s;
const spans = new WeakMap();
function arrayBase(b, s, o) {
  const a = addrs.get(b), n0 = spans.get(b);
  // (an array pinned at an address, `$slice` of one, or placed as a whole: it stays where it is)
  if (a !== undefined && (n0 === undefined || (o + 1) * s <= n0)) return a;
  if (a !== undefined) release(b, n0);
  const n = arraySpan(b, s, o), at = place(b, n);
  spans.set(b, n);
  return at;
}
// arrays that are a field of an object, by the array: [the owner's pointer, the field's offset, the owner's size]. An
// array is its own pointer, so one into a field doesn't know its owner; where the program uses addresses, a pointer
// made to such a field (or into it) says (cg.rs `arr_field`), and its address is the owner's plus the offset
const fieldOf = new WeakMap();
export function $inField(p, owner, at, n) {
  // (a row's pointer as an element of its outer array, the owner's own array: its address is that already)
  if (p instanceof Elem && owner instanceof Elem && p.b === owner.b) return p;
  const b = p instanceof Elem ? p.b : p;
  // (the objects it is in, written whole in place from now on, $inPlaceRaw)
  for (let o = owner; o !== null && typeof o === "object"; o = o instanceof SubField ? o.p : null) { const x = o.$v; if (x !== null && typeof x === "object" && !ArrayBuffer.isView(x) && !Array.isArray(x)) pinned.add(x); }
  if (Array.isArray(b) || ArrayBuffer.isView(b)) fieldOf.set(b, [owner, at, n]);
  // (a typed array's buffer too: a byte view of it, made by a cast, is a different object over the same bytes)
  if (ArrayBuffer.isView(b)) fieldOfBuffer.set(b.buffer, [owner, at, n, b.byteOffset]);
  return p;
}
const fieldOfBuffer = new WeakMap();
// objects with a pointer into one of their array fields: a whole write through a raw pointer goes into them, so that
// the pointer, which is the array, sees it (cg.rs `store`); other objects are replaced, as std's moves need
const pinned = new WeakSet();
export function $inPlaceRaw(p, x) {
  if (p instanceof Elem && !ArrayBuffer.isView(p.b)) { const old = p.b[p.o]; if (pinned.has(old) && x !== null && typeof x === "object" && old.constructor === x.constructor && old.$set) old.$set(x); else p.b[p.o] = x; return; }
  p.$v = x;
}
const fieldAt = (f) => ($addrOf(f[0], f[2], 1) + f[1]) >>> 0;
// where an array's elements start: in its owner, if it is a field of one, else in its own range
const startOf = (b, s, o) => { const f = fieldOf.get(b); return f !== undefined ? fieldAt(f) : arrayBase(b, s, o); };
let nextAddr = 0x10000;
// every placed value by its address, so an address can be turned back into a pointer (exposed provenance).
// The sorted list of addresses is built only when such a lookup needs it.
const placed = new Map(); // address -> [size, WeakRef]
let sortedAddrs = null;
const ADDR_END = 0xf0000000;
const span = (size) => (size + 31) & ~15;
// address ranges given back by dealloc, by length, so allocation and freeing take constant time
const freeBySpan = new Map();
function takeRange(need) {
  const same = freeBySpan.get(need);
  if (same && same.length) return same.pop();
  if (nextAddr + need <= ADDR_END) { const s = nextAddr; nextAddr += need; return s; }
  for (const [n, l] of freeBySpan) if (n > need && l.length) { const s = l.pop(); giveBack(s + need, n - need); return s; }
  return -1;
}
function giveBack(a, n) { let l = freeBySpan.get(n); if (!l) freeBySpan.set(n, (l = [])); l.push(a); }
// a new address for `o`, or -1 when the 32-bit address space is used up (as a wasm32 program would run out of memory)
function tryPlace(o, size) {
  let a = addrs.get(o);
  if (a !== undefined) return a;
  a = takeRange(span(size));
  if (a < 0) return -1;
  addrs.set(o, a);
  if (trackExposed) { placed.set(a, [size, new WeakRef(o)]); sortedAddrs = null; }
  return a;
}
// set by programs that use $fromExposed, before anything is placed (a WeakRef per object costs more than the placing)
let trackExposed = false;
export const $trackExposed = () => { trackExposed = true; };
const place = (o, size) => { const a = tryPlace(o, size); if (a < 0) throw new Error("out of synthetic addresses"); return a; };
// dealloc: the block's address range can be used again
function release(o, size) {
  const a = addrs.get(o);
  if (a === undefined) return;
  addrs.delete(o);
  if (trackExposed) { placed.delete(a); sortedAddrs = null; }
  giveBack(a, span(size));
}
export function $dealloc(p) { if (p instanceof Elem && ArrayBuffer.isView(p.b)) release(p.b.buffer, p.b.buffer.byteLength); }
// `addr as *const T` (with_exposed_provenance): a pointer into whatever was placed at that address, else a bare address
export function $fromExposed(n) {
  if (n === 0) return null;
  if (sortedAddrs === null) sortedAddrs = [...placed.keys()].sort((x, y) => x - y);
  let lo = 0, hi = sortedAddrs.length - 1;
  while (lo <= hi) { const m = (lo + hi) >> 1; if (sortedAddrs[m] <= n) lo = m + 1; else hi = m - 1; }
  if (hi < 0) return new Addr(n);
  const start = sortedAddrs[hi], [size, ref] = placed.get(start);
  if (n > start + size) return new Addr(n);
  const o = ref.deref(), at = n - start;
  if (o === undefined) return new Addr(n);
  if (o instanceof ArrayBuffer) return new Elem(new Uint8Array(o), at);
  if (Array.isArray(o)) {
    const s = strides.get(o) ?? 16;
    if (at % s === 0) return new Elem(o, at / s);
    // (inside a row of an array of rows: the element there, in the rows' flat view)
    let f = o; while (isRow(f, 0) && !ArrayBuffer.isView(f[0])) f = flatOf(f);
    if (isRow(f, 0) && ArrayBuffer.isView(f[0])) { const w = f[0].BYTES_PER_ELEMENT; if (at % w === 0) return new Elem(flatOf(f), at / w); }
    return new Addr(n);
  }
  return at === 0 ? o : new Off(o, at);
}
// the low 4 bits of a pointer's address (alignment checks: `p as usize & 7`), without giving its object an address:
// every placed object starts at a multiple of 16, so they follow from the offset alone
export function $addrLow(p, size) {
  if (p === null) return 0;
  if (p instanceof Elem) {
    if (fieldOf.has(p.b)) return $addrOf(p, size) & 15;
    if (ArrayBuffer.isView(p.b)) return (p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT) & 15;
    // (an array is placed at a multiple of 16, so its elements' low bits follow from the stride alone)
    const s = size === undefined ? strides.get(p.b) ?? 16 : strideOf(p.b, size);
    return ((addrs.get(p.b) ?? 0) + p.o * s) & 15;
  }
  if (p instanceof Addr) return p.a & 15;
  if (p instanceof BlkPtr) return p.o & 15;
  return $addrOf(p) & 15;
}
export function $addrOf(p, size, inline) {
  if (p === null) return 0;
  if (p instanceof Copied) throw new Error("taking the address of a reference to a plain value is not supported");
  if (p instanceof Addr) return p.a;
  if (p instanceof Pun) return $addrOf(p.p);
  if (p instanceof Off) return ($addrOf(p.p) + p.o) >>> 0;
  if (p instanceof PunPtr) return $addrOf(p.p) + p.o;
  if (p instanceof BlkPtr) return place(p.k.buf, p.k.buf.byteLength) + p.o;
  if (p instanceof Elem) {
    const f = fieldOf.get(p.b);
    if (f !== undefined && ArrayBuffer.isView(p.b)) return (fieldAt(f) + p.o * p.b.BYTES_PER_ELEMENT) >>> 0;
    if (ArrayBuffer.isView(p.b)) return place(p.b.buffer, p.b.buffer.byteLength) + p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT;
    const w = viewOf.get(p.b);
    if (w !== undefined) return place(w.k.buf, w.k.buf.byteLength) + w.o + p.o * w.size;
    const s = strideOf(p.b, size), a = (startOf(p.b, s, p.o) + p.o * s) >>> 0;
    // an object that is the element itself (`inline`: the pointee is a struct, not a Box or reference to one) is at
    // its slot, so the object reached bare (`&v[i]`, kept as the object) gives that slot's address from now on
    if (inline) { const v = p.b[p.o]; if (typeof v === "object" && v !== null) slotOf.set(v, [p.b, p.o]); }
    return a;
  }
  if (p instanceof SubField) return ($addrOf(p.p, p.n, 1) + p.at) >>> 0;
  if (p instanceof SameAt) return ($addrOf(p.p, p.n) + p.at) >>> 0;
  if (p instanceof FieldRef) { let h = 0; for (const c of p.k) h = (h * 31 + c.charCodeAt(0)) & 255; return place(p.o, 16) + 4 + h * 4; }
  if (typeof p === "function") { const a = place(p, 16); fnAt.set(a, p); return a; }
  const f = fieldOf.get(p);
  if (f !== undefined) return fieldAt(f);
  const w = ownerOf.get(p);
  if (w !== undefined && w[0][w[1]] === p) return ($addrOf(w[0], w[3], 1) + w[2]) >>> 0;
  const e = slotOf.get(p);
  if (e !== undefined && e[0][e[1]] === p) { const s = size ? strideOf(e[0], size) : strides.get(e[0]) ?? 16; return (startOf(e[0], s, e[1]) + e[1] * s) >>> 0; }
  return place(p, 2048);
}
// functions by the address they were given, so that one kept as an integer can be called again
const fnAt = new Map();
export function $fnAt(x) {
  if (typeof x === "function") return x;
  const a = x instanceof Addr ? x.a : x, f = fnAt.get(a);
  if (f === undefined) throw new Error(`not supported by the JS backend: calling address ${a}, which is not that of a function`);
  return f;
}
// A pointer that was cast to a type it cannot be read as. Casting it back is fine; using it is not.
class Pun {
  // (`from` and `to`: the layouts of both types, when both are plain, for a Vec's buffer taken over as the other, $vecFrom;
  // `n`: a struct's size, when this is a byte pointer to it, for copies of it as bytes, ByteOf)
  constructor(p, from, to, n) { this.p = p; this.from = from; this.to = to; this.n = n; }
  get $v() { if (this.n) return new ByteOf(this.p.$v, 0, this.n); throw new Error("reading one aggregate type as another"); }
  set $v(x) { if (this.n) { putByte(this, 0, x); return; } throw new Error("writing one aggregate type as another"); }
}
export const $pun = (p, from, to, n) => (p === null || p instanceof Addr || p instanceof Off ? p : p instanceof Pun ? p.p : new Pun(p, from, to, n));
// A byte of a struct that holds pointers (a Box, a String), read through a byte pointer to it: it has no value as a
// number, but copied with the others in order into another such struct's bytes (a hand-written memcpy, A16), the
// whole struct is copied there when the last arrives, as natively its pointers' bytes are
class ByteOf {
  constructor(obj, i, n) { this.obj = obj; this.i = i; this.n = n; }
  valueOf() { throw new Error("reading a byte of a value that holds pointers: it has no bytes in the JS output"); }
}
// byte `o` through pun `p`: a pointer moved off it (a tag in its low bits, map_addr), the field there when cast (`f`),
// or a byte to copy
class PunByte extends Off {
  constructor(p, o, f) { super(p, o); this.f = f; }
  get $v() { return new ByteOf(this.p.p.$v, this.o, this.p.n); }
  set $v(x) { putByte(this.p, this.o, x); }
}
function putByte(p, i, x) {
  if (!(x instanceof ByteOf) || x.i !== i || x.n !== p.n || (i > 0 && p.pending !== x.obj)) { p.pending = undefined; throw new Error("writing bytes into a value that holds pointers: only a copy of all of another's, in order, works in the JS output"); }
  if (i === 0) p.pending = x.obj;
  if (i === p.n - 1) { p.p.$v = dup(x.obj); p.pending = undefined; }
}
// what a raw pointer points at, not yet copied: a pointer object's `$v`; an aggregate or array is its own pointer.
// The compiler copies it by its type (cg.rs `clone_e`): `ptr::read` of an aggregate is a copy, whichever form the
// pointer has (an element of an array, a field), while a Box or a reference in it is copied as a pointer
export const $readRaw = (p) => (typeof p === "object" && p !== null && !Array.isArray(p) && !ArrayBuffer.isView(p) ? p.$v : p);
export const $read = (p) => (p instanceof Elem || p instanceof Off || p instanceof Addr || p instanceof BlkPtr || p instanceof FieldRef || p instanceof Cell ? p.$v : p.$clone ? p.$clone() : p.slice());
// Where a pointer into bytes sits: its block and byte offset, with the size of one element.
const peek = (buf) => blockOf.get(buf) ?? new Block(buf, null); // looks, without marking the buffer as raw memory
const inBytes = (p) => (p instanceof Elem && ArrayBuffer.isView(p.b) ? [peek(p.b.buffer), p.b.byteOffset + p.o * p.b.BYTES_PER_ELEMENT, p.b.BYTES_PER_ELEMENT] : p instanceof BlkPtr ? [p.k, p.o, p.size] : null);
// copy_nonoverlapping / copy of `n` elements. Bytes copy as bytes, together with any objects stored in raw memory.
// a Copy value kept as an object (an array, a struct) duplicated by a copy: each place gets its own
const dup = (x) => (x === null || typeof x !== "object" ? x : x.$clone ? x.$clone() : Array.isArray(x) || ArrayBuffer.isView(x) ? $cloneArr(x) : x);
export function $copyDup(s, d, n) {
  if (n === 0) return;
  if (s instanceof Elem && d instanceof Elem && !ArrayBuffer.isView(s.b)) {
    if (s.b === d.b && s.o < d.o) for (let i = n - 1; i >= 0; i--) d.b[d.o + i] = dup(s.b[s.o + i]);
    else for (let i = 0; i < n; i++) d.b[d.o + i] = dup(s.b[s.o + i]);
    return;
  }
  // from anything else that is not bytes (a struct, which is its own pointer; a field; a cell): each place still gets
  // its own value
  if (inBytes(s) === null && inBytes(d) === null && !bareArr(s) && !bareArr(d)) { for (let i = 0; i < n; i++) $padd(d, i).$v = dup($padd(s, i).$v); return; }
  $copy(s, d, n, true);
}
// copy_nonoverlapping of arrays (`*const [T; N]`): one array is the array itself, which `$copy` would take for its first
// element; the compiler says when the copied unit is an array
export function $copyArrs(s, d, n) {
  if (n === 0) return;
  if (n === 1) { $setArr(d, $cloneArr($arr(s))); return; }
  for (let i = 0; i < n; i++) $setArr($padd(d, i), $cloneArr($arr($padd(s, i))));
}
// (dupe: the elements are a Copy type kept as objects, so each place gets its own; see $copyDup)
export function $copy(s, d, n, dupe = false) {
  if (n === 0) return;
  // (all the bytes of a struct that holds pointers, into another's: a copy of it, as natively its pointers' bytes)
  if (s instanceof Pun && d instanceof Pun && s.n === n && d.n === n) { d.p.$v = dup(s.p.$v); return; }
  // (whole pointers between arrays of them seen as bytes, `[Box<T>; N]` copied as bytes: the pointers)
  if (s instanceof PunPtr && d instanceof PunPtr && s.from === $D.ptr && d.from === $D.ptr && s.p instanceof Elem && d.p instanceof Elem && !ArrayBuffer.isView(s.p.b) && !ArrayBuffer.isView(d.p.b) && (s.o | d.o | n) % 4 === 0) {
    const sb = s.p.b, db = d.p.b, so = s.p.o + s.o / 4, dO = d.p.o + d.o / 4, m = n / 4;
    if (sb === db && so < dO) for (let i = m - 1; i >= 0; i--) db[dO + i] = sb[so + i];
    else for (let i = 0; i < m; i++) db[dO + i] = sb[so + i];
    return;
  }
  if (s instanceof Elem && d instanceof Elem) {
    const sb = s.b, db = d.b;
    if (ArrayBuffer.isView(sb) && sb.constructor === db.constructor && (!objSlots || (!blockOf.get(sb.buffer)?.vals?.size && !blockOf.get(db.buffer)?.vals?.size))) {
      // a few integers: a loop (floats copy as bytes, which keeps a NaN's payload)
      if (n <= 32 && !(sb instanceof Float64Array || sb instanceof Float32Array)) {
        const so = s.o, dO = d.o;
        if (sb === db && so < dO) for (let i = n - 1; i >= 0; i--) db[dO + i] = sb[so + i];
        else for (let i = 0; i < n; i++) db[dO + i] = sb[so + i];
      } else if (sb === db) db.copyWithin(d.o, s.o, s.o + n); else db.set(sb.subarray(s.o, s.o + n), d.o);
      return;
    }
  }
  const x = inBytes(s), y = inBytes(d);
  if (x && y) {
    const [k, o, a] = x, [m, q, c] = y, len = n * Math.max(a, c);
    const moved = k.vals?.size ? [...k.vals].filter(([i]) => i >= o && i < o + len).map(([i, v]) => [i - o, dupe ? dup(v) : v]) : [];
    m.u8.set(k.u8.slice(o, o + len), q);
    if (m.vals?.size) for (let i = 0; i < len; i++) m.vals.delete(q + i);
    if (moved.length) { objSlots = true; const r = block(m.buf); for (const [i, v] of moved) vals(r).set(q + i, v); }
    return;
  }
  // one side holds values (a JS array, a field, a cell), the other is raw memory: numbers are written and read as its
  // bytes (a sort's element kept in a local and put back, over an alloc'ed [u64]); objects as its object slots
  if (!x !== !y && !(s instanceof PunPtr) && !(d instanceof PunPtr)) {
    const plain = (v) => v === undefined || v === null || (typeof v !== "object" && typeof v !== "function");
    if (x === null) {
      const vs = []; for (let i = 0; i < n; i++) vs.push($padd(s, i).$v);
      if (vs.every(plain)) { for (let i = 0; i < n; i++) $padd(d, i).$v = vs[i]; return; }
    } else {
      const [k, o, a] = x, len = n * a;
      const objs = !!k.vals?.size && [...k.vals.keys()].some((i) => i >= o && i < o + len);
      let fits = !objs; for (let i = 0; fits && i < n; i++) fits = plain($padd(d, i).$v);
      if (fits) { const vs = []; for (let i = 0; i < n; i++) vs.push($padd(s, i).$v); for (let i = 0; i < n; i++) $padd(d, i).$v = vs[i]; return; }
    }
    s = raw(s); d = raw(d);
  }
  if (s instanceof Elem && d instanceof Elem && !ArrayBuffer.isView(s.b)) {
    const f = dupe ? dup : (v) => v;
    if (s.b === d.b && s.o < d.o) for (let i = n - 1; i >= 0; i--) d.b[d.o + i] = f(s.b[s.o + i]);
    else for (let i = 0; i < n; i++) d.b[d.o + i] = f(s.b[s.o + i]);
    return;
  }
  const t = [];
  for (let i = 0; i < n; i++) t.push(dupe ? dup($padd(s, i).$v) : $padd(s, i).$v);
  for (let i = 0; i < n; i++) $padd(d, i).$v = t[i];
}
// a pointer to a whole array is the array itself, which has no `$v`: its elements are swapped
const bareArr = (p) => Array.isArray(p) || (ArrayBuffer.isView(p) && !(p instanceof DataView));
export function $swap(a, c) { let x = $read(a); const y = $read(c); if (a instanceof Elem && windows.has(a.b)) x = x.slice(); if (bareArr(a)) $setArr(a, y); else a.$v = y; if (bareArr(c)) $setArr(c, x); else c.$v = x; }
// the next of a vector iterator over zero-sized elements: whether there was one
export const $step = (it) => (it.i < it.e ? (it.i++, true) : false);
export function $swapN(a, c, n, size) {
  if (a instanceof Elem && c instanceof Elem && !bareArr(a) && !bareArr(c)) { const x = a.b, y = c.b; for (let i = 0; i < n; i++) { const t = x[a.o + i]; x[a.o + i] = y[c.o + i]; y[c.o + i] = t; } return; }
  for (let i = 0; i < n; i++) $swap($padd(a, i, size), $padd(c, i, size));
}
export function $writeBytes(p, x, n) {
  if (p instanceof BlkPtr) { p.k.u8.fill(x, p.o, p.o + n * p.size); return; }
  if (p instanceof Elem && ArrayBuffer.isView(p.b)) { const w = p.b.BYTES_PER_ELEMENT; new Uint8Array(p.b.buffer, p.b.byteOffset).fill(x, p.o * w, (p.o + n) * w); return; }
  // one whole array of numbers (a pointer to [T; N] is the array)
  if (n === 1 && ArrayBuffer.isView(p) && !(p instanceof DataView)) { new Uint8Array(p.buffer, p.byteOffset, p.byteLength).fill(x); return; }
  if (n === 0) return;
  throw new Error("write_bytes on objects");
}
export const $memcmp = (a, c, n) => { for (let i = 0; i < n; i++) { const x = $padd(a, i).$v, y = $padd(c, i).$v; if (x !== y) return x - y; } return 0; };

// ---- slices and vectors
export class Slice {
  constructor(b, o, len) { this.b = b; this.o = o; this.len = len; }
  iter() { return new SliceIter(this.b, this.o, this.o + this.len); }
  [Symbol.iterator]() { return new Cursor(this.b, this.o, this.o + this.len); }
  swap(i, j, loc) {
    if (i >= this.len) $oob(i, this.len, loc);
    if (j >= this.len) $oob(j, this.len, loc);
    const b = this.b, w = windows.has(b), t = w ? b[this.o + i].slice() : b[this.o + i];
    b[this.o + i] = b[this.o + j];
    b[this.o + j] = t;
  }
}
class Cursor {
  constructor(b, i, e) { this.b = b; this.i = i; this.e = e; }
  next() { return this.i < this.e ? { value: this.b[this.i++], done: false } : { value: undefined, done: true }; }
}
export class Vec extends Slice {
  // `c`: the capacity of a vector over a plain array, which stays packed (V8 makes arrays with holes slower); a typed
  // array's length is its capacity
  constructor(b, len) { super(b, 0, len); this.c = -1; }
  get room() { return ArrayBuffer.isView(this.b) ? this.b.length : Math.max(this.c, this.b.length); }
  push(x, size) {
    const n = this.len++;
    if (n >= this.b.length && n >= this.c) this.grow(size);
    this.b[n] = x;
  }
  pop() { return this.len === 0 ? null : this.b[--this.len]; }
  // RawVec's growth (alloc/src/raw_vec): at least double, at least a minimum that depends on the element size (8 for
  // bytes, 4 up to 1 KiB, else 1), or exactly what is asked for; asking for more than fits panics, as on wasm32
  grow(size = 0) { this.reserve(this.room, 1, size); }
  reserve(len, n, size = 0, exact = false) { if (!this.tryReserve(len, n, size, exact)) capacityOverflow(); }
  // false when the capacity would not fit (try_reserve's CapacityOverflow)
  tryReserve(len, n, size = 0, exact = false) {
    const cap = this.room;
    if (size === 0 && ArrayBuffer.isView(this.b)) size = this.b.BYTES_PER_ELEMENT;
    if (n <= cap - len) return true;
    const need = len + n;
    if (need > 0xffffffff) return false;
    const c = exact ? need : Math.max(cap * 2, need, size === 0 ? 4 : size === 1 ? 8 : size <= 1024 ? 4 : 1);
    if (c * Math.max(size, 1) > 0x7fffffff) return false;
    this.realloc(c);
    return true;
  }
  realloc(n) {
    const b = this.b;
    if (!ArrayBuffer.isView(b)) { this.c = n; if (b.length > n) b.length = n; return; }
    this.b = new b.constructor(n);
    this.b.set(b);
  }
  shrink(n) { if (!ArrayBuffer.isView(this.b)) this.c = n; if (n < this.b.length) this.b = this.b.slice(0, n); }
  mut() { return this; } // before the elements may be changed
  $clone() { const v = new Vec(this.b, this.len); v.c = this.c; return v; }
  $set(o) { this.b = o.b; this.len = o.len; }
  get $v() { return this; }
  set $v(o) { this.$set(o); }
}
export const $cap = (v) => (v instanceof Text && v.js !== null ? Math.max(v.cap, v.len) : v instanceof Vec ? v.room : v.b.length);
export function $vecFrom(p, cap) {
  // (the rows of a Vec<[T; N]> as one run, `Vec<[u8; 4]>` as `Vec<u8>`: their elements, copied into a buffer of their own)
  if (p instanceof Elem && p.o === 0 && rowsOf.has(p.b)) { const r = rowsOf.get(p.b), f = p.b, b = ArrayBuffer.isView(r[0]) ? new r[0].constructor(Math.max(cap ?? 0, f.length)) : new Array(f.length); for (let i = 0; i < f.length; i++) b[i] = f[i]; return new Vec(b, 0); }
  if (p instanceof Elem && p.o === 0) return new Vec(p.b, 0);
  if (p instanceof Addr) return new Vec([], 0);
  // (a Vec's elements as another plain type of the same size, `Vec<Point>` as `Vec<[i32; 2]>`: each through its bytes)
  if (p instanceof Pun && p.to && p.p instanceof Elem && p.p.o === 0 && !ArrayBuffer.isView(p.p.b) && p.from.n === p.to.n) {
    const a = p.p.b, k = new Block(new ArrayBuffer(p.from.n), null), b = new Array(a.length);
    for (let i = 0; i < a.length; i++) if (a[i] !== undefined) { p.from.set(k, 0, a[i]); b[i] = p.to.get(k, 0); }
    return new Vec(b, 0);
  }
  // raw memory from the allocator becomes the Vec's: its elements move into an array of their own
  if (p instanceof BlkPtr && cap !== undefined) {
    const b = p.d.ctor ? new p.d.ctor(cap) : new Array(cap);
    for (let i = 0; i < cap; i++) b[i] = p.d === $D.obj ? p.k.vals?.get(p.o + i * p.size) : p.d.get(p.k, p.o + i * p.size);
    return new Vec(b, 0);
  }
  throw new Error("Vec from an unknown pointer");
}
// views of raw memory as arrays, and where each starts (for its elements' addresses)
const viewOf = new WeakMap();
const windows = new WeakSet();
function winView(p, n) {
  const ix = (k) => (typeof k === "string" && /^\d+$/.test(k) ? +k : -1);
  const v = new Proxy(new Array(n), {
    get: (t, k, r) => { const i = ix(k); return i < 0 ? Reflect.get(t, k, r) : i < n ? p.b.subarray(p.o + i * p.n, p.o + (i + 1) * p.n) : undefined; },
    set: (t, k, x) => { const i = ix(k); if (i < 0) return Reflect.set(t, k, x); if (i < n) p.b.set(x, p.o + i * p.n); return true; },
  });
  windows.add(v);
  return v;
}
function blkView(p, n) {
  const C = p.d.ctor, obj = p.d === $D.obj, at = (i) => p.o + i * p.size;
  if (C && p.size === C.BYTES_PER_ELEMENT && p.o % p.size === 0) return new C(p.k.buf, p.o, n);
  // object slots with nothing stored yet are uninitialized memory (a sort's scratch buffer): they read as undefined
  const ix = (k) => (typeof k === "string" && /^\d+$/.test(k) ? +k : -1);
  const v = new Proxy(new Array(n), {
    get: (t, k, r) => { const i = ix(k); return i < 0 ? Reflect.get(t, k, r) : i < n ? (obj ? p.k.vals?.get(at(i)) : p.d.get(p.k, at(i))) : undefined; },
    set: (t, k, x) => { const i = ix(k); if (i < 0) return Reflect.set(t, k, x); if (i < n) { if (obj) { objSlots = true; p.k.vals ??= new Map(); } p.d.set(p.k, at(i), x); } return true; },
  });
  viewOf.set(v, p);
  return v;
}
export function $slice(p, n) {
  if (p instanceof Elem) return new Slice(p.b, p.o, n);
  // a slice at a bare address (an empty one, or of zero-sized values) keeps that address for as_ptr()
  if (p instanceof Addr) { const b = []; addrs.set(b, p.a); return new Slice(b, 0, n); }
  // (a slice of arrays over a run of numbers, `[[u8; 4]]` over `[u32]`: element i is a view of its bytes, and writing it
  // writes them, so that swaps and copies reach the memory)
  if (p instanceof ArrWin) return new Slice(winView(p, n), 0, n);
  // object slots with nothing stored yet are uninitialized memory (a sort's scratch buffer): they start empty
  // a slice of raw memory is a view of it (writes through `&mut [T]` must reach the memory): numbers as a typed array
  // on the same bytes, anything else as an array whose elements are the memory's slots
  if (p instanceof BlkPtr) return new Slice(blkView(p, n), 0, n);
  if (p instanceof PunPtr && p.d === $D.Uint8Array && p.from.n) {
    if (!p.ro) throw new Error("a writable slice of a struct's bytes is not supported");
    return new Slice(p.load().u8.slice(p.o, p.o + n), 0, n);
  }
  if (n === 0) return new Slice([], 0, 0);
  if (n === 1 && p instanceof Obj) return new Slice([p], 0, 1); // an object is its own pointer
  // a pointer to a whole array is the array; nothing follows it, so it starts a slice of one
  if (n === 1 && (Array.isArray(p) || ArrayBuffer.isView(p))) return new Slice([p], 0, 1);
  throw new Error(`cannot make a slice of ${n} from this pointer`);
}
export class SliceIter {
  constructor(b, i, e) { this.b = b; this.i = i; this.e = e; }
  next() { return this.i < this.e ? this.b[this.i++] : null; }
  nextBack() { return this.i < this.e ? this.b[--this.e] : null; }
  nextPtr() { return this.i < this.e ? new Elem(this.b, this.i++) : null; }
  // (an element whose type's addresses the program uses: where it sits recorded, docs/STORED.md)
  nextSlot() { return this.i < this.e ? $slot(this.b, this.i++) : null; }
  nextBackSlot() { return this.i < this.e ? $slot(this.b, --this.e) : null; }
  nextBackPtr() { return this.i < this.e ? new Elem(this.b, --this.e) : null; }
  get ptr() { return new Elem(this.b, this.i); }
  set ptr(p) { this.i = p.o; }
  get end() { return new Elem(this.b, this.e); }
  set end(p) { this.e = p.o; }
  // zero-sized elements: std reads and writes the remaining count as the address of `end`
  get zlen() { return $addr(this.e - this.i); }
  set zlen(p) { this.e = this.i + $addrOf(p); }
  $clone() { return new SliceIter(this.b, this.i, this.e); }
  $set(o) { this.b = o.b; this.i = o.i; this.e = o.e; }
  get $v() { return this; }
  set $v(o) { this.$set(o); }
}
export const $sliceIter = (p, e) => (p instanceof Elem ? new SliceIter(p.b, p.o, e.o) : new SliceIter([], 0, 0));
export const $rows = (a, n) => Array.from({ length: a.length / n }, (_, i) => a.slice(i * n, i * n + n)); // a constant table of short rows
export const $array = (v) => Array.from(v.b.subarray ? v.b.subarray(v.o, v.o + v.len) : v.b.slice(v.o, v.o + v.len)); // Vec -> JS array
export const $arrIter = (b, i, e) => new SliceIter(b, i, e);
export function $rotate(s, mid, loc) {
  if (mid < 0 || mid > s.len) $panic("assertion failed: mid <= self.len()", loc);
  const head = s.b.slice(s.o, s.o + mid), tail = s.b.slice(s.o + mid, s.o + s.len);
  for (let i = 0; i < tail.length; i++) s.b[s.o + i] = tail[i];
  for (let i = 0; i < head.length; i++) s.b[s.o + tail.length + i] = head[i];
}
// (an element that is an array is copied in turn; any other object without `$clone` is a value copied as it is: an
// address word of a TypeId, a pointer)
export const $cloneArr = (a) => (ArrayBuffer.isView(a) ? a.slice() : a.map((x) => (x === null || typeof x !== "object" ? x : x.$clone ? x.$clone() : Array.isArray(x) || ArrayBuffer.isView(x) ? $cloneArr(x) : x)));
export const $repeat = (x, n) => Array.from({ length: n }, () => (x === undefined || x === null || typeof x !== "object" ? x : x.$clone ? x.$clone() : $cloneArr(x)));
export const $arr = (p) => (Array.isArray(p) || ArrayBuffer.isView(p) || p instanceof Alias1 ? p : p.$v);
export function $setArr(a, s) {
  if (a instanceof BlkArr || a instanceof PunPtr) { a.$v = s; return; }
  // an array written into a slot that holds none yet (a vector's spare capacity): the slot gets a copy
  if (a instanceof Elem && !ArrayBuffer.isView(a.b) && (a.b[a.o] === undefined || a.b[a.o] === null)) { a.b[a.o] = s.slice(); return; }
  // (the same in raw memory holding objects, a hash table's slot: one never written has nothing to copy into)
  if (a instanceof BlkPtr && a.d === $D.obj && !a.k.vals?.has(a.o)) { a.$v = $cloneArr(s); return; }
  a = $arr(a); for (let i = 0; i < a.length; i++) a[i] = s[i];
}
// the bits of an array read as another number type. Bools are kept as true/false in a plain array; their bytes are 0 and 1.
export const $bools = (u8) => Array.from(u8, (x) => x !== 0);
export const $bits = (a, T) => {
  if (T === Array) throw new Error("reading bits as an array of objects");
  // a plain array holds bools (1 byte), 128-bit integers (16 bytes) or pointers (their 4-byte address)
  if (Array.isArray(a)) {
    if (a.every((x) => typeof x === "boolean")) a = Uint8Array.from(a, (x) => (x ? 1 : 0));
    else if (a.length > 0 && a.every((x) => ArrayBuffer.isView(x) || Array.isArray(x))) { const parts = a.map((x) => (ArrayBuffer.isView(x) ? x : $bits(x, Uint8Array))); const u = new Uint8Array(parts.reduce((n, x) => n + x.byteLength, 0)); let o = 0; for (const x of parts) { u.set(new Uint8Array(x.buffer, x.byteOffset, x.byteLength), o); o += x.byteLength; } a = u; } // an array of arrays: their bytes one after another
    else if (a.every((x) => typeof x === "bigint")) { const u = new BigUint64Array(a.length * 2); a.forEach((x, i) => { const v = BigInt.asUintN(128, x); u[2 * i] = v & 0xffffffffffffffffn; u[2 * i + 1] = v >> 64n; }); a = new Uint8Array(u.buffer); }
    else a = new Uint8Array(Uint32Array.from(a, (p) => $addrOf(p)).buffer);
  }
  if (a.byteLength <= SMALL && !isFloat(a) && T !== Float32Array && T !== Float64Array) { if (a instanceof Uint8Array) return $fromBytes(a, T, Math.floor(a.length / T.BYTES_PER_ELEMENT)); const u = new Uint8Array(a.byteLength); putBytes(u, a); return T === Uint8Array ? u : $fromBytes(u, T, Math.floor(u.length / T.BYTES_PER_ELEMENT)); }
  return new T(a.buffer, a.byteOffset, a.byteLength / T.BYTES_PER_ELEMENT).slice();
};
// a number read from the bytes of an array (little-endian unless `be`), through an 8-byte scratch buffer
const getter = new Map([[Uint8ClampedArray, "getUint8"], [Uint8Array, "getUint8"], [Int8Array, "getInt8"], [Uint16Array, "getUint16"], [Int16Array, "getInt16"], [Uint32Array, "getUint32"], [Int32Array, "getInt32"], [BigUint64Array, "getBigUint64"], [BigInt64Array, "getBigInt64"], [Float32Array, "getFloat32"], [Float64Array, "getFloat64"]]);
const setter = new Map([[Uint8ClampedArray, "setUint8"], [Uint8Array, "setUint8"], [Int8Array, "setInt8"], [Uint16Array, "setUint16"], [Int16Array, "setInt16"], [Uint32Array, "setUint32"], [Int32Array, "setInt32"], [BigUint64Array, "setBigUint64"], [BigInt64Array, "setBigInt64"], [Float32Array, "setFloat32"], [Float64Array, "setFloat64"]]);
const scratch = /* @__PURE__ */ new DataView(/* @__PURE__ */ new ArrayBuffer(8)), scratchBytes = /* @__PURE__ */ new Uint8Array(scratch.buffer);
const swapped = (x, T) => (T === BigUint64Array || T === BigInt64Array ? $bswapBig(x, 64) : T.BYTES_PER_ELEMENT === 1 ? x : $bswap(x, 8 * T.BYTES_PER_ELEMENT));
// the bytes of `a` from byte `at`, if it is a byte array that has them
function readBytes(a, at, T, be) {
  const n = T.BYTES_PER_ELEMENT;
  if (!(a instanceof Uint8Array) || at < 0 || at + n > a.length) return undefined;
  for (let i = 0; i < n; i++) scratchBytes[i] = a[at + i];
  return scratch[getter.get(T)](0, !be);
}
export const $readNum = (a, T, be) => { const r = readBytes(a, 0, T, be); return r !== undefined ? r : be ? swapped($bits(a, T)[0], T) : $bits(a, T)[0]; };
export const $readAt = (b, o, n, T, be) => { const r = n >= T.BYTES_PER_ELEMENT && o + n <= b.length ? readBytes(b, o, T, be) : undefined; return r !== undefined ? r : $readNum($arr($ptrArr(new Elem(b, o), n)), T, be); };
// a number's bytes written into a byte array (`buf[o..].copy_from_slice(&x.to_le_bytes())`), without building them first
export function $writeAt(b, o, T, x, be) {
  const n = T.BYTES_PER_ELEMENT;
  if (b instanceof Uint8Array && o >= 0 && o + n <= b.length && (!objSlots || !blockOf.get(b.buffer)?.vals?.size)) { scratch[setter.get(T)](0, x, !be); for (let i = 0; i < n; i++) b[o + i] = scratchBytes[i]; return; }
  $copy(new Elem($bits(T.of(be ? swapped(x, T) : x), Uint8Array), 0), new Elem(b, o), n);
}
// the bytes of the numbers in typed array `v`, written into byte array `r` (little-endian)
const SMALL = 64;
const isFloat = (a) => a instanceof Float32Array || a instanceof Float64Array;
function putBytes(r, v) {
  if (v instanceof Uint8Array || v instanceof Int8Array) { for (let i = 0; i < v.length; i++) r[i] = v[i]; return; }
  // floats keep their exact bits (a NaN's payload) only through a view
  if (v.byteLength > SMALL || isFloat(v)) { r.set(new Uint8Array(v.buffer, v.byteOffset, v.byteLength)); return; }
  const k = v.BYTES_PER_ELEMENT, set = setter.get(v.constructor);
  for (let i = 0; i < v.length; i++) { scratch[set](0, v[i], true); for (let j = 0; j < k; j++) r[i * k + j] = scratchBytes[j]; }
}
// `n` numbers of type T read from the start of byte array `u` (a union's field)
export function $fromBytes(u, T, n) {
  const k = T.BYTES_PER_ELEMENT;
  if (!(u instanceof Uint8Array) || n * k > SMALL || T === Float32Array || T === Float64Array) return new T(u.buffer, u.byteOffset, n).slice();
  const get = getter.get(T), r = new T(n);
  for (let i = 0; i < n; i++) { for (let j = 0; j < k; j++) scratchBytes[j] = u[i * k + j]; r[i] = scratch[get](0, true); }
  return r;
}
// u64::from_ne_bytes([x; 8])
export const $splat64 = (x) => BigInt(Math.imul(x & 255, 16843009) >>> 0) * 4294967297n;
// the u64 in 8 bytes
export function $load64(p) {
  if (p instanceof Elem && p.b instanceof Uint8Array && p.o + 8 <= p.b.length) { const r = readBytes(p.b, p.o, BigUint64Array); if (r !== undefined) return r; }
  return $pcast(p, $D.BigUint64Array, 8, $D.Uint8Array).$v;
}
export function $seeds() { const a = new BigUint64Array(2); globalThis.crypto.getRandomValues(a); return a; }
export const $u128 = (x) => BigUint64Array.of(BigInt.asUintN(64, x), BigInt.asUintN(64, x >> 64n));
export const $u128of = (a, s) => { const x = a[0] | (a[1] << 64n); return s ? BigInt.asIntN(128, x) : x; };
// raw_eq: the bytes of two arrays compare equal; their elements may be arrays themselves
export const $arrEq = (a, c) => { for (let i = 0; i < a.length; i++) { const x = a[i], y = c[i]; if (x !== y && !(typeof x === "object" && x !== null && typeof y === "object" && y !== null && x.length === y.length && $arrEq(x, y))) return false; } return true; };

// the unsized last field of a struct
const owners = new WeakMap();
export function $tail(o, k) { const a = o[k]; if (a instanceof Slice) return a; owners.set(a, o); return new Slice(a, 0, a.length); }
export const $obj = (p) => { if (p instanceof Elem || p instanceof BlkPtr || p instanceof Addr || p instanceof Cell || p instanceof FieldRef) throw new Error("raw memory used as a struct"); return p; };
export function $owner(s) { const o = owners.get(s.b); if (!o) throw new Error("pointer to an unsized value whose container is unknown"); return o; }
export function $rdBytes(b, o, d) { return d.get(block(b.buffer), b.byteOffset + o); }
export function $wrBytes(n, parts) { const r = new Uint8Array(n), k = block(r.buffer); for (const [o, [d, v]] of parts) { if (d === null) r.set(v, o); else d.set(k, o, v); } return r; }
// what a struct field holds for the value behind a trait object: the object itself, or a plain value out of its cell
// a Promise's outcome as a value, so Rust can match on it: { ok, v }
export const $settle = (p) => Promise.resolve(p).then((v) => ({ ok: true, v }), (v) => ({ ok: false, v }));
export const $dynVal = (d) => (d.vt.$ind ? d.p : d.p.$v);
// (obj: the field is a struct holding the trait object, so an object whatever the vtable's type)
export const $dynTail = (d, k, obj) => new Dyn(obj || d.vt.$ind ? d.p[k] : new FieldRef(d.p, k), d.vt);
// A pointer to exactly `dyn Fn(..)` (m 0) or `dyn FnMut(..)` (m 1) is a function calling that slot of the vtable with
// the data pointer, and a trait object (`.p`, `.vt`) to everything else (compiler/src/rep.rs, `fn_dyn`).
export const $fnDyn = (p, vt, m = 0) => { const g = (m ? vt.call_mut : vt.call).bind(undefined, p); g.p = p; g.vt = vt; return g; };
export const $asFn = (d, m) => (d === null ? d : $fnDyn(d.p, d.vt, m));
// the closure at the end of an `Rc<dyn Fn>`'s block: made once for that pointer (shared by its clones), not per call.
// Its data pointer is the closure object, or a field pointer that reads the block's field each time.
export const $dynTailFn = (d, k = "value", m = 0) => {
  if (d.$fk === k && d.$fm === m) return d.$fn;
  const g = $fnDyn(d.vt.$ind ? d.p[k] : new FieldRef(d.p, k), d.vt, m);
  d.$fk = k; d.$fm = m; d.$fn = g;
  return g;
};

// ---- Result<T, E> (compiler/src/rep.rs, `EnumErr`): `Ok(v)` is `v`, `Err(e)` is one of these
// (copied as a Copy value: the Err's own object, and its value when that is an aggregate it owns, `$ErrD`)
export class $Err {
  constructor(e) { this.e = e; }
  $clone() { return new $Err(this.e); }
}
export class $ErrD extends $Err {
  $clone() { return new $ErrD(dup(this.e)); }
}
export const $err = (e) => new $Err(e);
export const $errD = (e) => new $ErrD(e);
export const $isErr = (x) => x instanceof $Err;

// ---- trait objects
export class Dyn {
  // ($fk, $fm, $fn: $dynTailFn's)
  constructor(p, vt) { this.p = p; this.vt = vt; this.$fk = undefined; this.$fm = 0; this.$fn = undefined; }
}
// a trait object (a Dyn, or the function calling a `dyn Fn`'s slot), told from any other object: an enum kept as
// its variants' values (rep.rs EnumAny)
export const $isDyn = (x) => x instanceof Dyn || typeof x === "function";
export const $dropDyn = (d) => { if (d.vt.$drop) d.vt.$drop(d.p); };
export const $vtVoid = (f) => (p, ...a) => f(...a);
export const $vtVal = (f) => (p, ...a) => f(p.$v, ...a);

// a pointer to a struct, seen as a pointer to its first field, and back
const parents = new WeakMap();
// what a pointer points at; an object is its own pointer, whether or not its class has `$v`
const target = (p) => (p instanceof Cell || p instanceof FieldRef || p instanceof Elem || p instanceof BlkPtr ? p.$v : p);
export function $first(p, k) { if (p === null || p instanceof Addr) return p; const o = target(p), c = o[k]; parents.set(c, o); return c; }
// a pointer to a struct as a pointer to its first field, when that field is a plain value or a pointer
export function $field(p, k) { if (p === null || p instanceof Addr) return p; return new FieldRef(target(p), k); }
// the pointer to a zero-sized value in an Rc or Arc (`Arc::into_raw` of an `Arc<()>` or of a closure without
// captures): nothing to read or write, but it knows its block
export class ZstIn {
  constructor(o) { this.o = o; }
  get $v() { return undefined; }
  set $v(x) {}
}
// Rc/Arc::as_ptr and from_raw of a trait object (compiler/src/shims.rs). The value's pointer is a field pointer into
// its block, or the value's own object, which as_ptr notes the block of
export function $dynRaw(d, o) { if (!(d.p instanceof FieldRef) && Object(d.p) === d.p) parents.set(d.p, o); return d; }
export function $dynInner(d) {
  if (d.p instanceof Addr) return d; // a dangling Weak's
  const o = d.p instanceof FieldRef ? d.p.o : parents.get(d.p);
  if (o === undefined) throw new Error("Rc::from_raw of a trait object pointer that Rc::as_ptr or into_raw did not give");
  return new Dyn(o, d.vt);
}
// a parameter passed as the pointer to a reference to a plain value (compiler/src/refaddr.rs): checked, while that is
// new, to be one (a pointer has `$v`; an Option's may be null)
export function $refPtr(p, opt) { if ((p === null && opt) || (p !== null && typeof p === "object" && ("$v" in p || Array.isArray(p) || ArrayBuffer.isView(p)))) return p; throw new Error("refaddr: a value where a pointer was expected"); }
export function $container(p, d, size, from, depth = 1) {
  if (p instanceof ZstIn) return p.o;
  if (p === null || p instanceof Addr) return p;
  // through a cast to another pointee (`*const ()`) and back
  while (p instanceof Pun || (p instanceof PunPtr && p.o === 0 && !(p.p instanceof Elem && ArrayBuffer.isView(p.p.b)))) p = p.p;
  // (`depth` structs up, through fields at offset 0)
  if (depth > 1 && (p instanceof SubField || p instanceof SameAt)) return $container(p.p, d, size, from, depth - 1);
  if (p instanceof SubField || p instanceof SameAt) return p.p;
  if (p instanceof FieldRef) { if (depth > 1) { const o = parents.get(p.o); if (o) return depth > 2 ? $container(o, d, size, from, depth - 2) : o; throw new Error("pointer to the struct around an unknown field"); } return p.o; }
  if (d && ((p instanceof Elem && ArrayBuffer.isView(p.b)) || p instanceof BlkPtr)) return $pcast(p, d, size, from); const o = parents.get(target(p)); if (!o) throw new Error("pointer to the struct around an unknown field"); return o; }

// ---- strings
// A String (or literal) that still has its text as a JS string. The UTF-8 bytes are made when something asks for them.
// Any access that could change the bytes turns it into a plain byte vector for good, so the two forms never disagree.
export class Text extends Vec {
  constructor(js, cap = 0) { super(null, 0); this.js = js; this._b = null; this._n = -1; this.cap = cap; }
  // a literal fmt::Arguments is its &str (a Text); in templates and concatenation it reads as its text
  toString() { return $str(this); }
  // (with capacity reserved beyond the text, the bytes are made once at that capacity and the String becomes a byte
  // vector: a pointer taken now still points into the buffer it keeps)
  get b() {
    if (this._b === null) { const e = encode(this.js); if (this.cap > e.length) { const r = new Uint8Array(this.cap); r.set(e); this._n = e.length; this._b = r; this.js = null; } else this._b = e; }
    return this._b;
  }
  set b(x) { this._b = x; this.js = null; }
  get len() { return this._n >= 0 ? this._n : (this._n = this._b !== null ? this._b.length : utf8Length(this.js)); }
  set len(n) {
    if (n === 0 && this.js !== null) { this.js = ""; this._b = null; this._n = 0; return; }
    this.mut();
    this._n = n;
  }
  mut() {
    if (this.js !== null) {
      let b = this.b;
      // (the bytes made at the capacity reserved: a byte vector already, its length kept)
      if (this.js === null) return this;
      this._n = b.length;
      if (this.cap > b.length) { const r = new Uint8Array(this.cap); r.set(b); b = r; }
      this._b = b;
      this.js = null;
    }
    return this;
  }
  push(x) { this.mut(); super.push(x); }
  pop() { this.mut(); return super.pop(); }
  grow(size) { this.mut(); super.grow(size); }
  reserve(len, n, size, exact) { this.mut(); super.reserve(len, n, size, exact); }
  tryReserve(len, n, size, exact) { this.mut(); return super.tryReserve(len, n, size, exact); }
  shrink(n) { this.cap = 0; if (this.js === null) super.shrink(n); }
  reserveText(n) { if (this.js === null) super.reserve(this.len, n, 1); else { const len = this.len; if (n > Math.max(this.cap, len) - len) textGrew(this, len, len + n); } }
  $clone() { const t = new Text(this.js, this.cap); t._b = this._b; t._n = this._n; return t; }
  $set(o) { if (o instanceof Text) { this.cap = o.cap; this.js = o.js; this._b = o._b; this._n = o._n; } else { this._b = o.b; this._n = o.len; this.js = null; } }
}
const utf8Length = (s) => {
  let n = s.length;
  for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); if (c > 127) n += c < 2048 || (c >= 0xd800 && c < 0xe000) ? 1 : 2; }
  return n;
};
const enc = new TextEncoder(), dec = new TextDecoder("utf-8", { ignoreBOM: true });
const texts = new Map();
export function $s(s) {
  let x = texts.get(s);
  if (!x) texts.set(s, (x = new Text(s)));
  return x;
}
export function $str(x) {
  if (x instanceof Text && x.js !== null) return x.js;
  const b = x.b, o = x.o, n = x.len;
  if (n < 48) {
    let s = "";
    for (let i = o; i < o + n; i++) { const c = b[i]; if (c > 127) return dec.decode(b.subarray(o, o + n)); s += String.fromCharCode(c); }
    return s;
  }
  return dec.decode(b.subarray(o, o + n));
}
const encode = (s) => {
  const n = s.length;
  if (n > 64) return enc.encode(s);
  const b = new Uint8Array(n);
  for (let i = 0; i < n; i++) { const c = s.charCodeAt(i); if (c > 127) return enc.encode(s); b[i] = c; }
  return b;
};
export const $string = (s) => new Text(typeof s === "string" ? s : s instanceof FmtFail ? $fmtFailed() : $str(s));
// fmt::Arguments::as_str: the &'static str of a literal, None for formatted text
export const $argsStr = (a) => (typeof a === "string" || a instanceof FmtFail ? null : a);
export const $stringFrom = (s) => new Text(s.isWellFormed() ? s : s.toWellFormed()); // from JS, which allows lone surrogates
// an Option of text across the boundary (imports.rs): null or undefined from JS is None; None to JS is undefined
export const $optStringFrom = (s) => (s === null || s === undefined ? null : $stringFrom(s));
export const $optStrToJs = (s) => (s === null ? undefined : $str(s));
export const $owned = (s) => (s instanceof Text && s.js !== null ? new Text(s.js) : new Vec(s.b.slice(s.o, s.o + s.len), s.len));
export const $reserve = (v, n) => (v instanceof Text ? v.reserveText(n) : v.reserve(v.len, n));
// a String still held as JS text grows its capacity as Vec<u8> would (it is observable through capacity())
function textGrew(v, before, n) { const cap = Math.max(v.cap, before); if (n > cap) { if (n > 0x7fffffff) capacityOverflow(); v.cap = Math.max(cap * 2, n, 8); } }
export function $pushStr(v, s) {
  if (v instanceof Text && v.js !== null && v._b === null) {
    const before = v.len, n = before + s.len;
    v.js += $str(s);
    v._n = n;
    textGrew(v, before, n);
    return;
  }
  v.reserve(v.len, s.len); v.b.set(s.b.subarray(s.o, s.o + s.len), v.len); v.len += s.len; }
export function $pushChar(v, c) {
  if (v instanceof Text && v.js !== null && v._b === null) { const before = v.len, n = before + (c < 128 ? 1 : c < 2048 ? 2 : c < 65536 ? 3 : 4); v.js += String.fromCodePoint(c); v._n = n; textGrew(v, before, n); return; }
  if (c < 128) v.push(c); else $pushStr(v, $text(String.fromCodePoint(c))); }
export const $text = (s) => (s instanceof Text ? s : new Text(s)); // like $s, for text that is not a literal (a literal fmt::Arguments is already a Text)
export function $streq(a, c) {
  if (a instanceof Text && c instanceof Text && a.js !== null && c.js !== null) return a.js === c.js;
  const n = a.len;
  if (n !== c.len) return false;
  const x = a.b, y = c.b, i = a.o, j = c.o;
  for (let k = 0; k < n; k++) if (x[i + k] !== y[j + k]) return false;
  return true;
}
const nonAscii = /[^\x00-\x7f]/;
export function $ascii(s) { if (s instanceof Text && s.js !== null) return !nonAscii.test(s.js); const b = s.b; for (let i = s.o, e = s.o + s.len; i < e; i++) if (b[i] > 127) return false; return true; }
export function $lower(s) { if (s instanceof Text && s.js !== null) return new Text(s.js.toLowerCase()); const n = s.len, r = new Uint8Array(n); for (let i = 0; i < n; i++) { const c = s.b[s.o + i]; r[i] = c >= 65 && c <= 90 ? c + 32 : c; } return new Vec(r, n); }
export function $upper(s) { if (s instanceof Text && s.js !== null) return new Text(s.js.toUpperCase()); const n = s.len, r = new Uint8Array(n); for (let i = 0; i < n; i++) { const c = s.b[s.o + i]; r[i] = c >= 97 && c <= 122 ? c - 32 : c; } return new Vec(r, n); }
export const $char = (c) => String.fromCodePoint(c);
// str::replace and replacen (shims.rs) with a &str or char pattern, on JS text: the first n matches (n: a usize; the
// largest for replace) replaced with `to`. An empty pattern matches at every char boundary, the end included.
export function $replaceText(s, from, to, n) {
  let r = "", k = 0;
  if (from === "") {
    for (const ch of s) { if (k < n) { r += to; k++; } r += ch; }
    return new Text(k < n ? r + to : r);
  }
  let i = 0;
  for (let j; k < n && (j = s.indexOf(from, i)) >= 0; k++) { r += s.slice(i, j) + to; i = j + from.length; }
  return new Text(r + s.slice(i));
}

// ---- numbers
// 64-bit integers: the same 8 bytes as one BigInt or two 32-bit numbers (little endian)
const shared = new ArrayBuffer(8);
export const $B = new BigUint64Array(shared);
export const $S = new BigInt64Array(shared);
export const $I = new Int32Array(shared);
const sharedBytes = new Uint8Array(shared);
// u64/i64 struct fields kept as two halves (fields64.rs): their own 8 bytes, as $B/$I may hold a value the caller has
// not read yet (pairs.rs sets $I, then reads $B[0] as an argument after other arguments ran)
const shared2 = new ArrayBuffer(8);
export const $B2 = new BigUint64Array(shared2);
export const $S2 = new BigInt64Array(shared2);
export const $I2 = new Int32Array(shared2);
export const $big64 = (lo, hi) => { $I2[0] = lo; $I2[1] = hi; return $B2[0]; };
export const $sbig64 = (lo, hi) => { $I2[0] = lo; $I2[1] = hi; return $S2[0]; };
// the 8 bytes now in $B/$I (a u64 made from halves, as bytes)
export const $bytesScratch = () => sharedBytes.slice();
export function $bytes8(x) { const r = new Uint8Array(8); $B[0] = x; for (let i = 0; i < 8; i++) r[i] = sharedBytes[i]; return r; }
// u128 as four 32-bit limbs, lowest first (see pairs.rs): helpers leave their result in $Q
export const $Q = /* @__PURE__ */ new Int32Array(4);
const qa = /* @__PURE__ */ new Uint32Array(4), qb = /* @__PURE__ */ new Uint32Array(4), qc = /* @__PURE__ */ new Float64Array(4);
// the low 128 bits of a product
export function $mulq(a0, a1, a2, a3, b0, b1, b2, b3) {
  qa[0] = a0; qa[1] = a1; qa[2] = a2; qa[3] = a3; qb[0] = b0; qb[1] = b1; qb[2] = b2; qb[3] = b3;
  qc[0] = qc[1] = qc[2] = qc[3] = 0;
  for (let i = 0; i < 4; i++) {
    const x = qa[i]; if (x === 0) continue;
    for (let j = 0; i + j < 4; j++) {
      const y = qb[j]; if (y === 0) continue;
      qc[i + j] += Math.imul(x, y) >>> 0;
      if (i + j < 3) qc[i + j + 1] += $mulhi(x, y) >>> 0;
    }
  }
  // each column is below 2^36, so the carries are exact
  let c = 0;
  for (let k = 0; k < 4; k++) { const v = qc[k] + c; const lo = v % 4294967296; $Q[k] = lo; c = (v - lo) / 4294967296; }
}
// 64 x 64 -> 128 bits: four 32-bit products, added by column (each column stays below 2^35, so it is exact)
export function $mul64q(a0, a1, b0, b1) {
  a0 >>>= 0; a1 >>>= 0; b0 >>>= 0; b1 >>>= 0;
  const c1 = ($mulhi(a0, b0) >>> 0) + (Math.imul(a0, b1) >>> 0) + (Math.imul(a1, b0) >>> 0);
  const r1 = c1 % 4294967296;
  const c2 = ($mulhi(a0, b1) >>> 0) + ($mulhi(a1, b0) >>> 0) + (Math.imul(a1, b1) >>> 0) + (c1 - r1) / 4294967296;
  const r2 = c2 % 4294967296;
  $Q[0] = Math.imul(a0, b0); $Q[1] = r1; $Q[2] = r2; $Q[3] = ($mulhi(a1, b1) >>> 0) + (c2 - r2) / 4294967296;
}
// a logical right shift by 0 to 127
export function $shrq(a0, a1, a2, a3, n) {
  qa[0] = a0; qa[1] = a1; qa[2] = a2; qa[3] = a3;
  const w = n >>> 5, b = n & 31;
  for (let i = 0; i < 4; i++) { const lo = i + w < 4 ? qa[i + w] : 0, hi = i + w + 1 < 4 ? qa[i + w + 1] : 0; $Q[i] = b === 0 ? lo : (lo >>> b) | (hi << (32 - b)); }
}
// a BigInt to f32 with one rounding: keep 53 significant bits, the lowest one set if anything below was cut ("round to
// odd"), which makes the conversion to a double exact; then the double rounds to f32 once
export function $big2f32(x) {
  const neg = x < 0n; let m = neg ? -x : x;
  const n = m.toString(2).length - 53;
  if (n > 0) { const cut = m & ((1n << BigInt(n)) - 1n); m >>= BigInt(n); if (cut !== 0n) m |= 1n; }
  const v = Math.fround(Number(m) * 2 ** Math.max(n, 0));
  return neg ? -v : v;
}
export function $mulhi(a, c) {
  const al = a & 65535, ah = a >>> 16, cl = c & 65535, ch = c >>> 16;
  const m = ah * cl + ((al * cl) >>> 16), n = al * ch + (m & 65535);
  return (ah * ch + (m / 65536 | 0) + (n / 65536 | 0)) | 0;
}
export const $cmp = (a, c) => (a < c ? -1 : a > c ? 1 : 0);
export const $f2i32 = (x) => (x >= 2147483647 ? 2147483647 : x <= -2147483648 ? -2147483648 : x | 0);
export const $f2u32 = (x) => (x >= 4294967295 ? 4294967295 : x > 0 ? x >>> 0 : 0);
export const $f2i = (x, lo, hi) => (x >= hi ? hi : x <= lo ? lo : Math.trunc(x) | 0);
export function $f2big(x, n, s) {
  if (Number.isNaN(x)) return 0n;
  const hi = s ? (1n << BigInt(n - 1)) - 1n : (1n << BigInt(n)) - 1n, lo = s ? -(1n << BigInt(n - 1)) : 0n;
  if (x === Infinity) return hi; if (x === -Infinity) return lo;
  const v = BigInt(Math.trunc(x));
  return v > hi ? hi : v < lo ? lo : v;
}
export const $satBig = (v, n, s) => { const hi = s ? (1n << BigInt(n - 1)) - 1n : (1n << BigInt(n)) - 1n, lo = s ? -(1n << BigInt(n - 1)) : 0n; return v > hi ? hi : v < lo ? lo : v; };
// exact product of two 32-bit integers; a BigInt when a Number could round it
export const $mulx = (a, c) => { const p = a * c; return Number.isSafeInteger(p) ? p : BigInt(a) * BigInt(c); };
export const $toI32 = (x) => (typeof x === "bigint" ? Number(BigInt.asIntN(32, x)) : x | 0);
export const $toU32 = (x) => (typeof x === "bigint" ? Number(BigInt.asUintN(32, x)) : x >>> 0);
export const $rotl = (x, n) => (x << n) | (x >>> (32 - (n & 31) & 31) & (n & 31 ? -1 : 0));
export const $rotr = (x, n) => $rotl(x, 32 - (n & 31));
export const $rotSmall = (x, n, w) => ((x << n) | (x >>> (w - n))) & ((1 << w) - 1);
export const $rotlBig = (x, n, w) => { const W = BigInt(w), u = BigInt.asUintN(w, x), k = BigInt(n) % W; return BigInt.asUintN(w, (u << k) | (u >> (W - k))); };
export const $rotrBig = (x, n, w) => $rotlBig(x, w - (n % w), w);
export const $popcnt = (x) => { x = x - ((x >>> 1) & 0x55555555); x = (x & 0x33333333) + ((x >>> 2) & 0x33333333); return Math.imul((x + (x >>> 4)) & 0x0f0f0f0f, 0x01010101) >>> 24; };
// 64-bit bit counts on the two halves, through a buffer of their own ($B/$I may be in use by the caller)
const big64 = /* @__PURE__ */ new BigUint64Array(1), big32 = /* @__PURE__ */ new Uint32Array(big64.buffer);
const ctz32 = (x) => 31 - Math.clz32(x & -x);
export const $popcntBig = (x, w) => { if (w <= 64) { big64[0] = BigInt.asUintN(w, x); return $popcnt(big32[0]) + $popcnt(big32[1]); } let n = 0; for (x = BigInt.asUintN(w, x); x; x &= x - 1n) n++; return n; };
export const $ctz = (x, w) => (x === 0 ? w : 31 - Math.clz32(x & -x));
export const $clzBig = (x, w) => { if (w === 64) { big64[0] = x; const h = big32[1]; return h ? Math.clz32(h) : 32 + Math.clz32(big32[0]); } x = BigInt.asUintN(w, x); return x === 0n ? w : w - x.toString(2).length; };
export const $ctzBig = (x, w) => { if (w === 64) { big64[0] = x; const l = big32[0], h = big32[1]; return l ? ctz32(l) : h ? 32 + ctz32(h) : 64; } x = BigInt.asUintN(w, x); if (x === 0n) return w; let n = 0; while (!(x & 1n)) { x >>= 1n; n++; } return n; };
export const $bswap = (x, w) => (w === 32 ? ((x & 255) << 24) | ((x & 0xff00) << 8) | ((x >>> 8) & 0xff00) | ((x >>> 24) & 255) : w === 16 ? ((x & 255) << 8) | ((x >>> 8) & 255) : x);
export const $bitrev = (x, w) => { let r = 0; for (let i = 0; i < w; i++) r = (r << 1) | ((x >>> i) & 1); return r; };
export const $bswapBig = (x, w) => {
  if (w === 64) { conv.setBigUint64(0, BigInt.asUintN(64, x), true); return conv.getBigUint64(0, false); }
  let r = 0n; x = BigInt.asUintN(w, x); for (let i = 0; i < w; i += 8) { r = (r << 8n) | (x & 255n); x >>= 8n; } return r;
};
export const $bitrevBig = (x, w) => { let r = 0n; x = BigInt.asUintN(w, x); for (let i = 0; i < w; i++) { r = (r << 1n) | (x & 1n); x >>= 1n; } return r; };
const conv = new DataView(new ArrayBuffer(8));
export const $f32u = (x) => (conv.setFloat32(0, x), conv.getUint32(0));
export const $f32i = (x) => (conv.setFloat32(0, x), conv.getInt32(0));
export const $u32f = (x) => (conv.setUint32(0, x), conv.getFloat32(0));
export const $f64u = (x) => (conv.setFloat64(0, x), conv.getBigUint64(0));
export const $f64i = (x) => (conv.setFloat64(0, x), conv.getBigInt64(0));
export const $u64f = (x) => (conv.setBigUint64(0, x), conv.getFloat64(0));
export const $round = (x) => (Number.isInteger(x) ? x : Math.sign(x) * Math.round(Math.abs(x)) || Math.sign(x) * 0);
export const $roundEven = (x) => { const r = Math.round(x); return Math.abs(x % 1) === 0.5 && r % 2 !== 0 ? r - 1 : r; };
export const $exp2 = (x) => 2 ** x;
export const $copysign = (x, s) => { const a = Math.abs(x); return s < 0 || Object.is(s, -0) ? -a : a; };
// `mul_add` (fmaf64, fmaf32): a * b + c rounded once. The finite case exactly, in BigInt: each value as m * 2^e, the
// product and sum exact, then rounded to nearest, ties to even, at `bits` significant bits and no lower than 2^emin
const fmaF = new Float64Array(1), fmaU = new BigUint64Array(fmaF.buffer);
function fmaParts(x) {
  fmaF[0] = x;
  const b = fmaU[0], ex = Number((b >> 52n) & 0x7ffn);
  let m = b & 0xfffffffffffffn, e = -1074;
  if (ex !== 0) { m |= 1n << 52n; e = ex - 1075; }
  return [b >> 63n ? -m : m, e];
}
function fmaRound(m, e, bits, emin) {
  const neg = m < 0n;
  if (neg) m = -m;
  let shift = m.toString(2).length - bits;
  if (e + shift < emin) shift = emin - e;
  if (shift > 0) {
    const sh = BigInt(shift), q = m >> sh, r = m - (q << sh), half = 1n << (sh - 1n);
    m = r > half || (r === half && (q & 1n)) ? q + 1n : q;
    e += shift;
  }
  // (m has at most bits + 1 bits, and e >= emin: the value is m * 2^e exactly, or past the largest finite one)
  const r = e > 1023 ? Infinity : Number(m) * 2 ** e;
  return neg ? -r : r;
}
function fmaExact(a, b, c, bits, emin) {
  const [ma, ea] = fmaParts(a), [mb, eb] = fmaParts(b), [mc, ec] = fmaParts(c);
  let m = ma * mb, e = ea + eb;
  if (ec < e) { m = (m << BigInt(e - ec)) + mc; e = ec; } else m += mc << BigInt(ec - e);
  // (an exact zero from nonzero terms is +0)
  return m === 0n ? 0 : fmaRound(m, e, bits, emin);
}
export function $fma(a, b, c) {
  // (infinities and NaN: as the plain expression, except a finite product whose rounding overflows, beside an
  // infinite c: c)
  if (!Number.isFinite(a) || !Number.isFinite(b)) return a * b + c;
  if (!Number.isFinite(c)) return c;
  // (a zero product: exact, its sign as IEEE's; c a zero beside a nonzero product: the product rounded once)
  if (a === 0 || b === 0) return a * b + c;
  if (c === 0) return a * b;
  return fmaExact(a, b, c, 53, -1074);
}
// (f32 operands: their product is exact in an f64, so only the sum needs care; the result an f32's rounding)
export function $fma32(a, b, c) {
  if (!Number.isFinite(a) || !Number.isFinite(b) || !Number.isFinite(c) || a === 0 || b === 0) return Math.fround(a * b + c);
  if (c === 0) return Math.fround(a * b);
  return Math.fround(fmaExact(a, b, c, 24, -149));
}
export const $fmin = (a, c) => (a !== a ? c : c !== c ? a : Math.min(a, c));
export const $fmax = (a, c) => (a !== a ? c : c !== c ? a : Math.max(a, c));
// Rust never uses exponents for {}
const plain = (s) => {
  const m = /^(-?)(\d)(?:\.(\d+))?e([+-]\d+)$/.exec(s);
  if (!m) return s;
  const e = Number(m[4]), d = m[2] + (m[3] ?? "");
  return m[1] + (e < 0 ? "0." + "0".repeat(-e - 1) + d : d + "0".repeat(e + 1 - d.length));
};
export const $fl = (x) => (x !== x ? "NaN" : x === Infinity ? "inf" : x === -Infinity ? "-inf" : Object.is(x, -0) ? "-0" : plain(tieUp(x, String(x))));
// JS's shortest digits, except where 17 are needed and the exact value is halfway between two 17-digit decimals: JS
// takes the even one, Rust's (Grisu, then Dragon) the one above (100 + 2^-15 is 100.000030517578125: "...813")
function tieUp(x, s) {
  if (s.length < 18) return s;
  const [mant, exp] = s.split("e"), digits = mant.replace(/[-.]/g, "").replace(/^0+/, "");
  if (digits.length !== 17) return s;
  // the exact decimal expansion: x = m * 2^e, so the digits of m * 5^-e with -e places after the point
  fmaF[0] = Math.abs(x);
  const b = fmaU[0], ex = Number((b >> 52n) & 0x7ffn);
  let m = b & 0xfffffffffffffn, e = -1074;
  if (ex !== 0) { m |= 1n << 52n; e = ex - 1075; }
  if (e >= 0) return s;
  const all = (m * 5n ** BigInt(-e)).toString().replace(/^0+/, "");
  if (!all.startsWith(digits) || !/^50*$/.test(all.slice(17))) return s;
  // a tie: the last digit one more, carried
  const cs = mant.split("");
  for (let i = cs.length - 1; i >= 0; i--) {
    if (cs[i] === "." || cs[i] === "-") continue;
    if (cs[i] !== "9") { cs[i] = String(+cs[i] + 1); return cs.join("") + (exp !== undefined ? "e" + exp : ""); }
    cs[i] = "0";
  }
  return s;
}
// (zero as it is: -0's shortest digits are "0", and 0 === -0)
export const $f32s = (x) => { if (!Number.isFinite(x) || x === 0) return $fl(x); for (let p = 1; p < 12; p++) { const s = x.toPrecision(p); if (Math.fround(Number(s)) === x) return $fl(Number(s)); } return $fl(x); };
// `{:.d}` of an f64: its exact decimal expansion rounded to d places, as Rust's (not the shortest digits)
export function $fixed(x, d) {
  if (!Number.isFinite(x)) return $fl(x);
  // (toFixed gives exponents from 1e21 up; a float that large is an integer, which BigInt converts exactly)
  if (Math.abs(x) >= 1e21) return (x < 0 ? "-" : "") + BigInt(Math.abs(x)).toString() + (d ? "." + "0".repeat(d) : "");
  let s = x.toFixed(d);
  // toFixed rounds an exact half up; Rust rounds it to even
  const more = Math.abs(x).toFixed(Math.min(100, d + 30)), cut = more.indexOf(".") + 1 + d;
  if (/^50*$/.test(more.slice(cut)) && Number(more) === Math.abs(x)) { const down = more.slice(0, d ? cut : cut - 1); if (Number(down.at(-1)) % 2 === 0) s = (x < 0 ? "-" : "") + down; }
  return Object.is(x, -0) && !s.startsWith("-") ? "-" + s : s;
}

// ---- output, panics
let line = "", sink = null; // the test runner collects a test's output in `sink`
const out = (s) => (sink ? sink.push(s) : console.log(s)), err = (s) => (sink ? sink.push(s) : console.error(s));
// (print! of Arguments whose formatting failed: what std's line-buffered stdout had flushed, the text up to the last
// newline before the failure, then std's panic; stderr is unbuffered, so all of it)
export function $print(s) { if (s instanceof FmtFail) { const i = s.part.lastIndexOf("\n"); if (i >= 0) $print(s.part.slice(0, i + 1)); printFailed(); } line += s; const i = line.lastIndexOf("\n"); if (i >= 0) { out(line.slice(0, i)); line = line.slice(i + 1); } }
export function $println(s) { if (s instanceof FmtFail) $print(s); if (line === "") out(String(s)); else $print(s + "\n"); }
let eline = "";
export function $eprint(s) { if (s instanceof FmtFail) { if (s.part) $eprint(s.part); printFailed(); } eline += s; const i = eline.lastIndexOf("\n"); if (i >= 0) { err(eline.slice(0, i)); eline = eline.slice(i + 1); } }
// bytes written to std's stdout/stderr, decoded as UTF-8 a piece at a time
const utf8 = { out: new TextDecoder(), err: new TextDecoder() };
export function $writeOut(s) { $print(utf8.out.decode(s.b.subarray(s.o, s.o + s.len), { stream: true })); }
export function $writeErr(s) { $eprint(utf8.err.decode(s.b.subarray(s.o, s.o + s.len), { stream: true })); }
export class RustPanic extends Error {}
// a formatting trait implementation returned Err: core::fmt::write gives that back ($fmtTry); anywhere else (format!)
// it is the panic std has for it
class FmtErr extends RustPanic {}
export function $fmtFailed() { throw new FmtErr("panicked at library/alloc/src/fmt.rs:658:14:\na formatting trait implementation returned an error when the underlying stream did not: Error"); }
// fmt::Arguments whose formatting failed, with the text written before the failure (`part`): core::fmt::write writes
// that, then gives Err ($fmtTo); anything that takes their text as a whole panics
class FmtFail { constructor(part) { this.part = part; } toString() { $fmtFailed(); } }
export const $fmtFail = new FmtFail("");
export function $fmtTry(f) { try { return f(); } catch (e) { if (e instanceof FmtErr) return $fmtFail; throw e; } }
// Formatting as core::fmt::write does it, piece after piece: a Display that returns Err ($show gives `$fmtStop` of
// what it wrote) stops it, the arguments after it aren't formatted (their Display isn't called: `fmtSkip`), and the
// result is the failure with the text before it. `$f` is the tag of the template the Arguments are printed as.
class FmtStop { constructor(part) { this.part = part; } toString() { fmtSkip = false; $fmtFailed(); } }
let fmtSkip = false;
export const $fmtSkipping = () => fmtSkip;
export const $fmtStop = (part) => { fmtSkip = true; return new FmtStop(part); };
export function $f(strings, ...vals) {
  let s = strings[0];
  for (let i = 0; i < vals.length; i++) {
    const v = vals[i];
    if (v instanceof FmtStop) { fmtSkip = false; return new FmtFail(s + v.part); }
    s += String(v) + strings[i + 1];
  }
  return s;
}
// core::fmt::write(out, args): the text into `out` with its `write_str` (`m`), Ok; for Arguments whose formatting
// failed, the text before the failure, and `err`
export function $fmtTo(out, m, t, err) {
  if (t instanceof FmtFail) { if (t.part !== "") out.vt[m](out.p, $text(t.part)); return err; }
  return out.vt[m](out.p, $text(t));
}
// print! and eprint! of Arguments whose formatting failed: std's panic for it
const printFailed = () => $panic("a formatting trait implementation returned an error when the underlying stream did not", "library/core/src/io/write.rs:411:17");
const capacityOverflow = () => $panic("capacity overflow", "library/alloc/src/raw_vec/mod.rs:29:5");
export function $panic(msg, loc) { throw new RustPanic(`panicked at ${loc}:\n${msg}`); }
export function $oob(i, n, loc) { $panic(`index out of bounds: the len is ${n} but the index is ${i}`, loc); }
export function $unsupported(what) { throw new Error("not supported by the JS backend: " + what); }
export function $unreachable() { throw new Error("entered unreachable code"); }
class Exit { constructor(code) { this.code = code; } }
export function $exit(code) { throw new Exit(code); }
export function $abort() { throw new Error("aborted"); }
const flush = () => { if (line !== "" && globalThis.process) globalThis.process.stdout.write(line); line = ""; };
// libtest's entry point for `#[test]` functions: runs each one, catching panics, and prints what libtest prints.
// Errors that are not Rust panics (a feature the JS output lacks) fail the test and are counted on their own.
// a Rust slice or Vec given to JS (an import's argument): a view of the elements; and a JS array back as a Vec
export const $sliceToJs = (s) => (ArrayBuffer.isView(s.b) ? s.b.subarray(s.o ?? 0, (s.o ?? 0) + s.len) : s.b.slice(s.o ?? 0, (s.o ?? 0) + s.len));
export const $vecFromJs = (a) => new Vec(ArrayBuffer.isView(a) ? a.slice() : Array.from(a), a.length);
// After a Rust panic reaches JS (a callback that panicked, caught by JS code), Rust's state may be half-changed: under
// panic = "abort" nothing would ever run again natively. So every later call from JS into Rust fails at once with
// RustPoisoned, which carries the first panic (DESIGN.md 6, "poison").
// A JS exception that went through Rust frames (an infallible import or a JS callback that threw) skipped their
// destructors as a panic does, so it poisons too; an exception Rust throws on purpose (an export's `Err`, a refused
// argument, `throw_val`: $throwOwn) does not, nor one a fallible import caught.
export class RustPoisoned extends Error {}
let poisoned = null;
const poisonHooks = [];
let ownThrow;
export function $throwOwn(v) { ownThrow = v; throw v; }
function poison(e) {
  if (poisoned !== null) return;
  if (ownThrow !== undefined && e === ownThrow) { ownThrow = undefined; return; }
  if (e instanceof Exit || e instanceof RustPoisoned) return;
  poisoned = e;
  for (const h of poisonHooks) { try { h(e); } catch (x) { console.error(x); } }
}
const poisonText = () => (poisoned instanceof RustPanic ? "Rust code panicked earlier, so it does not run again:\n" + poisoned.message
  : "a JS exception went through Rust code earlier, skipping its cleanup, so it does not run again:\n" + (poisoned?.constructor?.name ?? typeof poisoned) + ": " + (poisoned?.message ?? String(poisoned)));
function checkPoison() { if (poisoned !== null) throw new RustPoisoned(poisonText()); }
// `onRustPoisoned((e) => ...)`: called once, when Rust code first panics (a framework shows an error page, say), or a
// JS exception first goes through it. A panic is a RustPanic, with the panic's message and Rust location.
export function onRustPoisoned(f) { poisonHooks.push(f); }
// a Rust closure given to JS (an event handler, a Promise callback)
export const $entry = (f) => function (...a) {
  checkPoison();
  try { return f.apply(this, a); } catch (e) { poison(e); throw e; }
};
// ---- exports (compiler/src/exports.rs): JS calling the module's exported functions and classes
// every call from JS into an export
export function $call(f, ...a) {
  checkPoison();
  try { return f(...a); } catch (e) { poison(e); throw e; } finally { flush(); }
}
// An exported struct's JS object holds the Rust value (a pointer to it, in a RefCell) under this symbol; only Rust
// code reads it, through $unwrap, which also checks the object's class.
const $R = Symbol("rust value");
const exportedClasses = new Map();
export function $register(name, C) {
  if (exportedClasses.has(name)) throw new Error(`two Rust modules export a class named ${name}: build them together (one limonite build) so they share one copy`);
  exportedClasses.set(name, C);
}
// an argument an export refused (crates/wasm-bindgen/src/rt.rs, ArgErr): kind 0, not of type `what`; 1, an object
// whose class is `what` that a `&mut self` method is still using; 2, one whose value was moved out
const an = (n) => (/^[aeiou]/i.test(n) ? "an " : "a ") + n;
const describeArg = (v) => v === null ? "null" : v === undefined ? "undefined" : Array.isArray(v) ? "an array" : typeof v === "function" ? "a function"
  : typeof v === "object" ? (!v.constructor || v.constructor === Object ? "an object" : an(v.constructor.name)) : an(typeof v) + " (" + String(v).slice(0, 40) + ")";
export function $argError(at, param, kind, what, v) {
  const m = kind === 0 ? `expected ${an(what.replace(/\b\w+::/g, ""))}, got ${describeArg(v)}`
    : kind === 1 ? `this ${what} is already in use by Rust (a method of it that changes it is still running)`
    : `this ${what} was moved into Rust earlier (by a method that takes it by value, or [Symbol.dispose]), so it is no longer usable`;
  return new TypeError(`${at}: ${param}: ${m}`);
}
export function $wrap(name, raw) { const o = Object.create(exportedClasses.get(name).prototype); o[$R] = raw; return o; }
export const $unwrap = (name, o) => (o instanceof exportedClasses.get(name) ? o[$R] : null);
// an Option kept as an object (class C, with None and Some), to and from a JS value that may be null or undefined
export const $optionFrom = (v, C) => (v === null || v === undefined ? C.None() : C.Some(v));
export const $optionTo = (o) => (o.$tag === 1 ? o._0 : undefined);
// one poll of a wasm-bindgen-futures task, from the microtask queue. A panic (or process::exit) ends the program as it
// would in main: under panic = "abort" nothing runs after it, so later tasks do not run either
let tasksStopped = false;
export function $queueTask(f) { queueMicrotask(() => runTask(f)); }
function runTask(f) {
  if (tasksStopped || poisoned !== null) return;
  try { f(); flush(); } catch (e) {
    flush();
    tasksStopped = true;
    poison(e);
    if (e instanceof Exit) { if (globalThis.process) globalThis.process.exitCode = e.code; return; }
    if (e instanceof RustPanic) { console.error("\nthread 'main' " + e.message); if (globalThis.process) globalThis.process.exitCode = 101; return; }
    throw e;
  }
}
// libtest runs each test on a thread of its own, so each starts with fresh thread-locals; here the backend registers
// a function that gives them their initial values again, called before every test
let freshThreadLocals = null;
export function $onTest(f) { freshThreadLocals = f; }
// A test that finishes later (`port::test_async` on the web) hands the runner a promise here; the runner waits for it
// before the next test. A panic in such a test happens in a microtask, so it arrives as the promise's rejection.
let pendingTest = null, pendingReject = null;
// returns the function that ends the test
export function $testPending() { let res; pendingTest = new Promise((a, b) => { res = a; pendingReject = b; }); return res; }
// what a microtask or timer of such a test threw (port's event loop calls this): fails the test; false outside one
export function $testThrow(e) { if (pendingReject === null) return false; const r = pendingReject; pendingReject = null; r(e); return true; }
export function $testMain(tests) {
  const argv = globalThis.process ? globalThis.process.argv.slice(2) : [];
  const opt = new Set(argv.filter((a) => a.startsWith("--"))), filters = argv.filter((a) => !a.startsWith("-"));
  const name = (t) => { let n = t.desc.name._0; if (n && n._0 !== undefined) n = n._0; return $str(n); };
  const all = Array.from({ length: tests.len }, (_, i) => tests.b[tests.o + i]);
  let picked = all.filter((t) => !filters.length || filters.some((f) => (opt.has("--exact") ? name(t) === f : name(t).includes(f))));
  // LIMONITE_TEST_SHARD=k/n: every n-th test from the k-th, one of n processes running a binary's tests between them
  // (`limonite test` with LIMONITE_TEST_JOBS: libtest runs them on threads, the JS output in one process at a time)
  const shard = globalThis.process?.env?.LIMONITE_TEST_SHARD?.match(/^(\d+)\/(\d+)$/);
  if (shard) picked = picked.filter((_, i) => i % +shard[2] === +shard[1]);
  console.log(`\nrunning ${picked.length} test${picked.length === 1 ? "" : "s"}`);
  let passed = 0, ignored = 0, js = 0;
  const failed = [];
  // what a test's run gave: its result, or what it threw (now, or later through its pending promise)
  const finish = (t, n, wantPanic, sp, lines, r, thrown) => {
    let outcome = "ok", panic = null;
    if (thrown === undefined) {
      if (!(r === null || r === undefined || r.$tag === 0)) { outcome = "FAILED"; const e = r instanceof $Err ? r.e : r._0 ?? r; lines.push(typeof e === "object" ? $str(e) : String(e)); }
    } else {
      const e = thrown;
      line = ""; eline = "";
      if (e instanceof RustPanic) { panic = e.message; lines.push(`\nthread '${n}' ${e.message}`); }
      else { outcome = "FAILED"; js++; lines.push(`error in the JS output, not a Rust panic: ${e && e.stack ? e.stack.split("\n").slice(0, 1 + +($envGet("LIMONITE_STACK") ?? 2)).join("\n") : e}`); }
    }
    sink = null;
    if (outcome === "ok" && panic !== null && !wantPanic) outcome = "FAILED";
    if (outcome === "ok" && panic === null && wantPanic) { outcome = "FAILED"; lines.push("note: test did not panic as expected"); }
    if (outcome === "ok" && panic !== null && sp.$tag === 2) {
      const want = $str(sp._0), msg = panic.slice(panic.indexOf("\n") + 1);
      if (!msg.includes(want)) { outcome = "FAILED"; lines.push(`note: panic did not contain expected string\n      panic message: ${JSON.stringify(msg)}\n expected substring: ${JSON.stringify(want)}`); }
    }
    if (globalThis.process) console.log(outcome); else console.log(`test ${n}${wantPanic ? " - should panic" : ""} ... ${outcome}`);
    if (outcome === "ok") passed++; else failed.push([n, lines]);
  };
  const report = () => {
    if (failed.length) {
      console.log("\nfailures:\n");
      for (const [n, l] of failed) console.log(`---- ${n} stdout ----\n${l.join("\n")}\n`);
      console.log("\nfailures:\n" + failed.map(([n]) => "    " + n).join("\n"));
    }
    const filtered = all.length - picked.length;
    console.log(`\ntest result: ${failed.length ? "FAILED" : "ok"}. ${passed} passed; ${failed.length} failed; ${ignored} ignored; 0 measured; ${filtered} filtered out${js ? `; ${js} of the failures are errors in the JS output` : ""}\n`);
    return failed.length ? 101 : 0;
  };
  // runs the tests from `i` on; returns the exit code, or a promise of it once a test is pending
  const run = (i) => {
    for (; i < picked.length; i++) {
      const t = picked[i];
      const n = name(t), sp = t.desc.should_panic, wantPanic = sp.$tag !== 0;
      if (opt.has("--ignored") ? !t.desc.ignore : t.desc.ignore && !opt.has("--include-ignored")) { console.log(`test ${n} ... ignored`); ignored++; continue; }
      if (t.testfn.$tag !== 0) { console.log(`test ${n} ... ignored, not a plain #[test]`); ignored++; continue; }
      const lines = [];
      // the name goes out first, as in libtest, so a test that never finishes is the last one named
      if (globalThis.process) globalThis.process.stdout.write(`test ${n}${wantPanic ? " - should panic" : ""} ... `);
      sink = lines;
      // each test is a fresh start, as on a thread of its own: an earlier test's panic does not poison it
      poisoned = null; tasksStopped = false; pendingTest = null; pendingReject = null;
      let r, thrown;
      try {
        freshThreadLocals?.();
        r = t.testfn._0();
        flush(); if (eline) { err(eline); eline = ""; }
      } catch (e) { thrown = e; }
      if (thrown === undefined && pendingTest !== null) {
        const p = pendingTest, k = i;
        pendingTest = null;
        const done = () => { pendingReject = null; };
        p.then(done, done);
        return p.then(() => { flush(); if (eline) { err(eline); eline = ""; } finish(t, n, wantPanic, sp, lines, r, undefined); return run(k + 1); },
          (e) => { finish(t, n, wantPanic, sp, lines, r, e ?? new Error("rejected without a reason")); return run(k + 1); });
      }
      finish(t, n, wantPanic, sp, lines, r, thrown);
    }
    return report();
  };
  return run(0);
}
export function $main(f) {
  try {
    const code = f();
    flush();
    // a test run with tests that finish later: its exit code comes later
    if (code && typeof code.then === "function") { code.then((c) => { flush(); if (c && globalThis.process) globalThis.process.exitCode = Number(c); }); return; }
    if (code && globalThis.process) globalThis.process.exitCode = Number(code);
  } catch (e) {
    flush();
    if (e instanceof Exit) { if (globalThis.process) globalThis.process.exitCode = e.code; return; }
    if (e instanceof RustPanic && globalThis.process) { console.error("\nthread 'main' " + e.message); globalThis.process.exitCode = 101; return; }
    throw e;
  }
}
