# crates

* `js.rs`, `js_macro.rs`: JS interop for Rust code (`js::Promise`, `#[js::async_fn]`); built by `build-crates.sh`.
* `solid.rs`, `solid_macro.rs`: the Solid binding and its `view!` macro (the card examples).

## Drop-in replacements

Some crates refuse to build for `wasm32-unknown-unknown` unless wasm-bindgen is in the build. When one is a dependency
(usually a dev-dependency of a test suite), `limonite` patches in a copy that works with this backend, through
`cargo --config patch.crates-io.<name>.path=...`; the project's `Cargo.toml` and `Cargo.lock` are not changed. Cargo
keeps a locked version over a patch of another version, so `limonite` copies the drop-in into `target/js-build/limonite-patches`
with the version the lockfile has (the code is the newest release of that series, which older ones are compatible
with). The list is `DROP_INS` in [bin/limonite.mjs](../bin/limonite.mjs).

| Drop-in | Original | Change |
|---|---|---|
| [getrandom02](getrandom02) | getrandom 0.2.17 | on `wasm32-unknown-unknown`, the bytes come from the runtime's `crypto.getRandomValues` (`src/limonite.rs`), with or without the `js` feature, which is kept and empty |
| [wait-timeout](wait-timeout) | wait-timeout 0.2.1 | on targets other than Unix and Windows, `wait_timeout` reports `ErrorKind::Unsupported` |
| [rusty-fork](rusty-fork) | rusty-fork 0.3.1 | `unix_signal` is Unix-only (it was "everything but Windows") |
| [os_pipe](os_pipe) | os_pipe 1.2.2 | the Unix code is Unix-only; elsewhere `pipe` and `dup_*` report `ErrorKind::Unsupported` |
| [wasm-bindgen-test](wasm-bindgen-test) | wasm-bindgen-test 0.3 | not a copy: `#[wasm_bindgen_test]` is `#[test]`; async tests run on a small executor, and fail with a clear message if they wait for a Promise or a timer, `wasm_bindgen_test_configure!` does nothing, `console_log!`/`console_error!` print |
| [wasm-bindgen](wasm-bindgen) | wasm-bindgen 0.2 | not a copy: a `JsValue` is the JS value itself; `JsValue`, `JsCast`, `Closure`, and `#[wasm_bindgen]`: exported functions, structs (classes), impls, number enums, `start` and async exports ([EXPORTS.md](../docs/EXPORTS.md)), `JsError`, `throw_val`, and `extern` blocks of JS imports translated into the backend's `js:` imports (methods, getters and setters, constructors, static methods, namespaces, modules, `catch`, `extends`, `variadic`, statics, generic types), string enums, `Clamped`. All of web-sys 0.3.107 compiles |
| [js-sys](js-sys) | js-sys 0.3 | not a copy: `Date` by hand, and declared with the extern-block macro: `Object`, `Function`, `Array`, `Promise`, `Iterator`, `JsString`, `Number`, `Boolean`, `Error`, `ArrayBuffer`, `DataView`, the typed arrays, `Reflect`, `JSON`, `AsyncIterator` and `global()`, generic where 0.3.107 is (web-sys names them so) |
| [wasm-bindgen-futures](wasm-bindgen-futures) | wasm-bindgen-futures 0.4 | not a copy: `spawn_local` (tasks polled from the microtask queue), `JsFuture`, `future_to_promise`, and `stream::JsStream` (feature `futures-core-03-stream`); a panic in a task ends the program |

The copies keep their licenses: MIT OR Apache-2.0, except os_pipe, which is MIT. The replacements are MIT OR Apache-2.0,
as the originals are. Each has a `LIMONITE.md` saying what changed.
getrandom 0.3 needs no drop-in: `limonite` sets `--cfg getrandom_backend="custom"`, and the backend provides its hook.
