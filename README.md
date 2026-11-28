# Limonite

**A Rust to JavaScript compiler that keeps Rust's behaviour.** Limonite compiles Rust to readable ES modules. Existing
crates run unchanged and pass their own tests. Code that must be fast goes to WebAssembly in the same build, and
browser features come as explicit, portable types rather than changes to `std`.

> Early and unreleased: nothing is on crates.io or npm yet. It runs on macOS today.

## Why another one

Compiling Rust to JS means choosing what to do where Rust and JS disagree: hash-map ordering, integer overflow,
`String` versus a JS string, when a future runs, when a value is dropped. Limonite always picks Rust's answer:

* **`std` behaves as documented.** A `HashMap` is Rust's `HashMap`, a `u64` is 64 bits, drops happen when Rust says.
  That is what lets crates run as they are: their tests pass compiled to JS as they do natively.
* **Speed where it matters, from WebAssembly.** Rust kept faithful in JS is slower than idiomatic JS. Code that has to
  be fast is marked `#[wasm]` and compiled to WebAssembly in the same build, callable from the JS side
  (`crates/limonite-wasm`).
* **Browser features are explicit.** `port` (published as `limonite-port`) has types that are the real JS built-ins on
  the web and Rust implementations natively: `Map`, `fetch`, promises, timers. You choose them; `std` is never swapped
  out underneath you.

## Where it stands

* 109 test programs print exactly what their native builds print (`harness/run.mjs`).
* Popular crates' own test suites, compiled to JS: 13,745 of 14,239 tests (96.5%) over 53 crates have the same
  outcome as native (November 28, 2026). Every difference is explained in
  [survey/expected.toml](survey/expected.toml): threads and unwinding aren't emulated, some tests exist only on 64-bit
  or Unix, and one crate's test dependency doesn't build for the web. [survey/REPORT.md](survey/REPORT.md) has every
  crate, and [the Ecosystem page](https://lazuli-rs.github.io/ecosystem) each crate's differences.
* Size: the JS is a median 0.76× the size of the same crate as stripped WebAssembly, brotli-compressed, over 51 crates
  (`survey/sizes.txt`).
* Debugging: source maps back to the Rust, and DevTools formatters that show Rust values as Rust.

[Lazuli](https://github.com/lazuli-rs/lazuli), a UI framework, is built on it.

## How it works

Limonite is a `rustc` codegen backend (`compiler/`, `rustc_codegen_js`): rustc does parsing, type checking and borrow
checking as usual, and the backend turns MIR into JavaScript. It needs a pinned nightly toolchain because it links
rustc's internals. `bin/limonite.mjs` selects that toolchain itself for every build, so the projects it compiles
can stay on stable Rust. `std` is compiled with it, with small patches (`patch-std.py`), into a sysroot
(`build-sysroot.sh`).

## Trying it

You need rustup, Node 20+, and macOS.

```sh
git clone https://github.com/lazuli-rs/limonite && cd limonite
rustup toolchain install nightly-2026-11-24 --component rust-src rustc-dev llvm-tools
./build-sysroot.sh                         # builds the backend, then std for it
cd examples/app && node ../../bin/limonite.mjs run     # a small app using anyhow and semver, under Node
```

(It ends with an error on purpose: it shows an `anyhow` error returned from `main`, cause and all.)

In a crate of your own: `node <limonite>/bin/limonite.mjs build` writes `target/js/<bin>.js`; `run` runs it under Node;
`test` runs the crate's tests compiled to JS; `size` reports what the output is made of.

## Repository

| | |
|---|---|
| `compiler/` | the codegen backend |
| `runtime/` | the JS runtime the output imports (`rt.js`) |
| `bin/limonite.mjs` | the command |
| `port/` | portable types: JS built-ins on the web, Rust natively |
| `crates/` | `limonite-wasm`, and drop-in replacements (wasm-bindgen, js-sys, getrandom, ...) used through `[patch]` |
| `harness/`, `tests/`, `programs/`, `jscrates/` | the differential tests |
| `survey/` | running popular crates' own test suites |
| `docs/` | design notes: `DESIGN.md` first |

## License

MIT OR Apache-2.0, at your option. The drop-in crates under `crates/` that are changed copies of others keep their
own licenses (see each one's `LIMONITE.md`).
