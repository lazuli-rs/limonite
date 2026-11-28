Not a copy: a small replacement for wasm-bindgen 0.2 (MIT OR Apache-2.0, the original's license) with the same names.
A `JsValue` is the JS value itself. Covered: `JsValue` (conversions, checks, equality), `JsCast`, `Closure` (`new`,
`wrap`, `once`, `forget`; the JS garbage collector owns the function), and `#[wasm_bindgen]`: exported items stay as
they are, and `extern` blocks of JS imports become functions calling the backend's `js:` imports, with imported types as
newtypes over `JsValue` (see macro/src/lib.rs). An attribute it does not handle is a compile error naming it. `limonite`
patches it in with `[patch.crates-io]`.
