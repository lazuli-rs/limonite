Not a copy: a small replacement for wasm-bindgen-test 0.3 (MIT OR Apache-2.0, the original's license) with the same
names. `#[wasm_bindgen_test]` is `#[test]` (an `async` test runs on a small executor, and fails with a clear message if it
waits for a Promise or a timer), `wasm_bindgen_test_configure!` is nothing, `console_log!`/`console_error!`
print. `limonite` patches it in with `[patch.crates-io]`.
