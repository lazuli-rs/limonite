# Exports: Rust libraries that JS code imports

Status: built 2026-11-27. Tested by [jscrates/exports](jscrates/exports/), whose [test.mjs](jscrates/exports/test.mjs)
uses the library from plain JS, wrong arguments and a panic included. Code: the macro in
[crates/wasm-bindgen/macro/src/export.rs](crates/wasm-bindgen/macro/src/export.rs), conversions in
[crates/wasm-bindgen/src/rt.rs](crates/wasm-bindgen/src/rt.rs), the JS side in
[compiler/src/exports.rs](compiler/src/exports.rs), and `$call`/`$wrap` in [runtime/rt.js](runtime/rt.js).

## Decisions

* **Marked with `#[wasm_bindgen]`**, with wasm-bindgen's options (`js_name`, `js_class`, `constructor`, `getter`,
  `setter`, `readonly`, `skip`, `start`, `getter_with_clone`), so crates written for wasm-bindgen export unchanged.
  An option this does not handle is a compile error that names it.
* **A library is a `cdylib`** (`crate-type = ["cdylib", "rlib"]`, as for wasm-bindgen). `limonite build` writes
  `target/js/<crate>.js`, `<crate>.d.ts`, the runtime `rt.js` and a `package.json` naming the module, so the folder can be
  used as a package. A program (`main`) may export too; its `main` still runs when the module loads.
* **Only the crate being built exports**, plus what its root re-exports from dependencies (`pub use dep::{f, S}` or
  `pub use dep::*`). A dependency's other exports stay out.
* **One copy of each crate per app.** Every Rust library a JS app uses is built together, so a crate's code and statics
  exist once (two copies of a reactive core would be two separate graphs). Libraries published separately for unrelated
  apps each carry their own copy, as bundled JS libraries do; two modules exporting the same class name are refused at
  load, with a message saying to build them together.
* **Exported structs are opaque objects with methods.** JS sees a class with a constructor, methods, static methods,
  getters and setters (`pub` fields become properties, as in wasm-bindgen); never the representation's own fields. The
  Rust value sits in the object, in a `RefCell`, under a private symbol.
* **No `free()`.** The garbage collector reclaims the value. `[Symbol.dispose]()` exists only for a struct whose drop does
  something a program can see (a user `Drop`, an `Rc` count); for the rest dropping it would be invisible.
* **Errors:** inside Rust, `Err` is an ordinary return value. Only at an export does `Result<T, E>` (with
  `E: Into<JsValue>`, as in wasm-bindgen; `JsError` for a message) become "return `T`, or throw `E`". A panic poisons
  the module (below).
* **Arguments are checked** by default: JS callers are not type-checked, so a wrong argument is a `TypeError` naming the
  function and the parameter. `limonite build --trust-boundary` turns the checks of plain types off, for callers type-checked
  against the `.d.ts`; an exported object is still checked (its class, whether it was moved), as using a wrong one would
  corrupt memory rather than give a wrong value.
* **Names stay as written** unless `js_name` says otherwise, as in wasm-bindgen.

## What JS sees

```rust
#[wasm_bindgen]
pub struct Signal { inner: Rc<RefCell<Inner>> }

#[wasm_bindgen]
impl Signal {
    #[wasm_bindgen(constructor)]
    pub fn new(initial: JsValue) -> Signal { .. }
    pub fn get(&self) -> JsValue { .. }
    pub fn set(&self, v: JsValue) -> Result<(), JsValue> { .. }   // an observer's exception comes back as Err
    pub fn subscribe(&self, f: js_sys::Function) { .. }
    #[wasm_bindgen(getter)]
    pub fn observers(&self) -> u32 { .. }
}

#[wasm_bindgen(js_name = createSignal)]
pub fn create_signal(initial: JsValue) -> Signal { Signal::new(initial) }
```

```js
import { createSignal, Signal } from "./target/js/exports.js";
const s = createSignal(1);
s.subscribe((v) => console.log("saw", v, s.get()));   // re-entrant calls of &self methods are fine
s.set(2);
s.observers;                // 1
s instanceof Signal;        // true
s.get.call({});             // TypeError: Signal.prototype.get: this: expected a Signal, got an object
```

The generated module is readable: `class Signal { get() { return $call(limonite_export_Signal_get, this); } ... }`, with the
`.d.ts` beside it (`export class Signal { constructor(initial: any); get(): any; ... readonly observers: number; }`).

| Rust | JS | checked |
|---|---|---|
| `i8`..`i32`, `u8`..`u32`, `usize`, `isize` | number | an integer in range |
| `f32`, `f64` | number | a number |
| `i64`, `u64`, `i128`, `u128` | bigint | a BigInt in range |
| `bool`, `char` | boolean, a one-character string | |
| `String`, `&str` | string | a string |
| `JsValue` | anything | |
| `js_sys`/`web_sys` types, imported types | the JS object | `instanceof` |
| `Option<T>` | `T`, or `undefined` (null and undefined both mean `None` going in) | |
| `Vec<u8>`, `&[u8]` (and the other number types) | `Uint8Array` (and the matching typed array), copied | the typed array's type |
| `Vec<JsValue>` | an array | |
| an exported struct, `&S`, `&mut S`, `S` by value | its JS object | its class; not moved; not in use by a `&mut` method |
| an exported number enum | a number; `E` is `{ A: 0, B: 5, 0: "A", 5: "B" }` | one of its values |
| `Result<T, E>` (result only) | `T`, or throws `E` | |
| `async fn` | a Promise (needs `wasm-bindgen-futures`, as in wasm-bindgen) | arguments before it starts |

A method taking `self` moves the value out: afterwards the JS object throws a `TypeError` saying it was moved. A `&mut
self` method called again while it is still running (from a callback) is a `TypeError` too, as in wasm-bindgen, rather
than two `&mut` to the same value. `#[wasm_bindgen(start)]` runs when the module loads.

## Errors and panics

Each export is a small Rust function (written by the macro) that converts the arguments, calls the item and converts
the result. A refused argument or an `Err` is thrown only after that function has returned, so every destructor in it
has run (a `RefCell` borrow is released). The messages are put together by the runtime from static strings, so the
checks add little: 0.5 KB brotli for the test library (19 exports, 31 KB in all).

A panic is different. Under `panic = "abort"` the panic skips destructors, so Rust state may be half-changed (a borrow
never released). The module is **poisoned**: the panic reaches JS as a `RustPanic`, and every later call of any export
throws `RustPoisoned`, which carries the first panic. This matches wasm-bindgen's "Module terminated" for wasm hard aborts;
Dioxus and Leptos on the web keep running on the broken state instead. `onRustPoisoned((panic) => ...)` (from `rt.js`)
is called once, when it happens, so a framework can show an error page.

A JS exception that goes through Rust frames, thrown by an infallible import or by a JS callback Rust called, skips
their destructors in the same way, so it poisons too (DESIGN.md 6; `jscrates/throws`, docs/TORTURE.md T34): the call
throws it, and later calls throw `RustPoisoned` naming it. What Rust throws on purpose does not poison: an export's
`Err`, a refused argument, `throw_val` (the drop-in throws them through rt.js `$throwOwn`). Nor does an exception a
fallible import (`#[wasm_bindgen(catch)]`, js-sys's `Function::call*`) turns into an `Err`. The poisoned state belongs
to the runtime, one per JS realm: a fresh instance of the module in the same process is not built (DESIGN.md's
`onFatal: "restart"`); a test runner's tests each start fresh. With unwinding (not built; see
[DESIGN.md](DESIGN.md) section 6 and [evidence/panic/wasm-unwind-size](evidence/panic/wasm-unwind-size/)) a panic
would become an ordinary exception and poisoning would remain only for stack overflow.

## Not yet

* `Vec<String>` and other vectors of non-numbers besides `JsValue`; `&mut [u8]` written back; `Box<[T]>`.
* Rust closures as arguments (`&dyn Fn`); a JS function comes in as `js_sys::Function`.
* `js_namespace` on exports, `typescript_custom_section`, `inspectable`'s `toJSON`, `skip_typescript`'s effect.
* Async methods borrowing `self` (wasm-bindgen refuses them too, unless the future is `'static`).
* A JS-friendly name for a re-export renamed with `pub use x as y` (the JS name stays the item's own).
* Exports from `#[limonite::wasm]` pieces (BOUNDARIES.md): the wasm side's own exports, with restart after a trap.
