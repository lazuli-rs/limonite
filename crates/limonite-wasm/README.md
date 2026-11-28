# limonite-wasm

`#[wasm]`: a function of an ordinary crate that, compiled to JavaScript by
[Limonite](https://github.com/lazuli-rs/limonite), runs as WebAssembly while the rest of the crate is JS. Natively it's
the same Rust function.

```rust
use limonite_wasm::wasm;

#[wasm]
pub fn checksum(data: &[u8]) -> u32 { /* any Rust: helpers, other crates */ }

// callers, on every target:
let n = checksum(&bytes).await;
```

`limonite build` builds the marked functions to `<crate>.wasm` beside the JS, which fetches it on the first call (so
the function is `async` on every target). Integers, floats, `bool`, `&str`, `String`, and slices and `Vec`s of numbers
cross; anything else is a compile error saying what crosses. A panic in the wasm is the same panic as in JS. The crate
docs have the details.

## License

MIT or Apache-2.0, at your option.
