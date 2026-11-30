// Every boundary type both ways, printed with its JS type. The module is the JS build (target/js/boundary.js), or
// the one given, the wasm-bindgen build of the same crate that expected.out comes from (oracle.sh).
const m = await import(process.argv[2] ?? "./target/js/boundary.js");
const show = (x) =>
  x === undefined ? "undefined" : x === null ? "null"
  : typeof x === "boolean" ? String(x)
  : typeof x === "bigint" ? `${x}n`
  : typeof x === "number" ? (Object.is(x, -0) ? "-0" : String(x))
  : typeof x === "string" ? JSON.stringify(x)
  : ArrayBuffer.isView(x) ? `${x.constructor.name}[${Array.from(x, show).join(", ")}]`
  : Array.isArray(x) ? `[${x.map(show).join(", ")}]`
  : typeof x;
const t = (f) => { try { return show(f()); } catch (e) { return `throws ${e?.constructor?.name}: ${String(e?.message ?? e).split("\n")[0]}`; } };
const row = (name, f, xs) => console.log(name, xs.map((x) => t(() => f(x))).join(" | "));

row("u8", m.u8_, [0, 255]);
row("i8", m.i8_, [-128, 127]);
row("u16", m.u16_, [0, 65535]);
row("i16", m.i16_, [-32768, 32767]);
row("u32", m.u32_, [0, 4294967295]);
row("i32", m.i32_, [-2147483648, 2147483647]);
row("u64", m.u64_, [0n, 2n ** 64n - 1n, 2n ** 53n + 1n]);
row("i64", m.i64_, [-(2n ** 63n), 2n ** 63n - 1n, -1n]);
row("u128", m.u128_, [0n, 2n ** 128n - 1n]);
row("i128", m.i128_, [-(2n ** 127n), 2n ** 127n - 1n]);
row("usize", m.usize_, [0, 4294967295]);
row("isize", m.isize_, [-2147483648, 2147483647]);
row("f32", m.f32_, [0.1, -0, 3.4e38, 1e-46, NaN, Infinity]);
row("f64", m.f64_, [0.1, -0, Number.MAX_VALUE, 5e-324, NaN, -Infinity]);
row("bool", m.bool_, [true, false]);
row("char", m.char_, ["a", "é", "😀", "\u{10ffff}"]);
row("str_seen", m.str_seen, ["", "abc", "é😀", "\ud800", "a\udc00b", "􏿿", "﻿x", "a\0b"]);
row("string", m.string_, ["", "é😀", "x\ud800y", "\ud83d"]);
row("string_out", m.string_out, [0, 1, 2, 3, 4]);
row("opt_string", m.opt_string, [undefined, null, "", "s"]);
row("opt_u32", m.opt_u32, [undefined, null, 0, 4294967295]);
row("opt_u64", m.opt_u64, [undefined, 0n, 2n ** 64n - 1n]);
row("opt_f64", m.opt_f64, [undefined, 0, -0, NaN, 1.5]);
row("opt_bool", m.opt_bool, [undefined, true, false]);
row("opt_char", m.opt_char, [undefined, "z", "😀"]);
row("opt_i8", m.opt_i8, [undefined, -128, 0, 127]);
row("bytes_seen", m.bytes_seen, [new Uint8Array(0), new Uint8Array([1, 2, 255])]);
{ const b = new Uint8Array([1, 2, 200]); m.bytes_mut(b); console.log("bytes_mut", show(b)); }
row("bytes_out", m.bytes_out, [0, 6]);
row("f64s", m.f64s, [new Float64Array(0), new Float64Array([1.5, -0, NaN])]);
row("i32s", m.i32s, [new Int32Array(0), new Int32Array([1, -2147483648])]);
row("u64s", m.u64s, [new BigUint64Array([0n, 2n ** 64n - 1n])]);
row("opt_bytes", m.opt_bytes, [undefined, new Uint8Array(0), new Uint8Array([7])]);
row("strings", m.strings, [[], ["a", "ß", ""]]);
row("value", m.value, [undefined, null, 1.5, "s", 7n]);
console.log("value object", m.value(m) === m, (() => { const o = {}; return m.value(o) === o; })());
row("value_kind", m.value_kind, [undefined, null, "x\ud800", 2, false]);
row("checked", m.checked, [2, 3000000]);
row("checked_value", m.checked_value, [1, 0]);
row("shade", m.shade, [m.Shade.Light, m.Shade.Dark, m.Shade.Mid]);
console.log("Shade", m.Shade.Light, m.Shade.Dark, m.Shade.Mid, m.Shade[7]);
row("opt_shade", m.opt_shade, [undefined, m.Shade.Mid]);
const p = new m.Pair(2n ** 64n - 1n, 0.1, "ab\ud800");
console.log("Pair", show(p.a), show(p.b), show(p.name));
p.a = 5n; p.b = -0; p.name = "xyz";
const q = p.swapped();
console.log("swapped", show(q.a), show(q.b), show(q.name), show(p.a));
row("opt_pair", m.opt_pair, [undefined]);
console.log("opt_pair", show(m.opt_pair(new m.Pair(1n, 2, "n"))));
// T38: JsString against String
row("js_eq", (x) => m.js_eq(x[0], x[1]), [["a", "a"], ["é", "é"], ["\ud800", "�"], ["﻿a", "a"], ["😀", "😀"]]);
row("js_len", m.js_len, ["", "é", "😀", "\ud800", "a\udc00\ud800b"]);
row("js_to_string", m.js_to_string, ["\ud800", "x\udfffy", "﻿", "ok"]);
row("js_units", m.js_units, ["", "é😀", "\ud800"]);
row("js_from", m.js_from, ["", "﻿é😀", "a\0b"]);
row("js_concat", (x) => m.js_concat(x, "\ud83d"), ["a", "\ude00"]);
row("keys", m.keys, ["é", "é", "\ud800", "x"]);
