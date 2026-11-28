Not a copy: a small replacement for js-sys 0.3 (MIT OR Apache-2.0, the original's license) with the same names. `Date`
is written by hand; the other built-ins web-sys uses are declared with the wasm-bindgen drop-in's extern-block macro,
generic as in js-sys 0.3.107 (`Promise<T>`, `Array<T>`). `limonite` patches it in with `[patch.crates-io]`.
