# Limonite

**Rust that runs as JavaScript, for porting JS frameworks and libraries to Rust.** Limonite compiles Rust to readable
ES modules. Write a library against `port` (portable types that are the real JS built-ins on the web: objects, `Map`,
promises, timers, `fetch`; and Rust implementations natively), and the same code runs natively on every platform and
as plain JavaScript in the browser. [Lazuli](https://github.com/lazuli-rs/lazuli), a UI framework whose reactive core is
ported from Solid (and passes Solid's own tests), is built this way.

> **Preview.** Limonite is experimental: use it to try things out, not in production. Versions are 0.x, and anything
> can change between releases, `port`'s API included. Prebuilt for macOS on Apple silicon and Linux (x86-64, arm64);
> not for Windows yet.

## What it's for

* **The web side of a portable library, close to hand-written JS.** Code written against `port` compiles to JS that
  uses JS's own objects, strings and event loop. Making that output as small and fast as the JavaScript it replaces
  is the main goal of the work ahead.
* **Rust's behaviour, always.** Where Rust and JS disagree (hash-map ordering, integer overflow, `String` versus a JS
  string, when a value is dropped), Limonite picks Rust's answer: `std` behaves as documented. So `std` and existing
  crates run unchanged, as an emulation: correct, their own test suites pass (below), but bigger and slower than code
  written against `port`. Use them where you need them; on the web, prefer `port`.
* **Speed from WebAssembly.** Code that JS can't run fast enough is marked `#[wasm]` and compiled to WebAssembly in
  the same build, callable from the JS side (`crates/limonite-wasm`).
* **Loud failures.** What can't work in JS (threads, processes, sockets, the file system, catching a panic) fails at
  the point of use with a clear error, and `limonite build` warns about it ahead of time. Nothing runs "sort of".

## Where it stands

* 188 test programs print exactly what their native builds print, and 12 crates that use JS interop match their
  expected output (`harness/run.mjs`).
* Popular crates' own test suites, compiled to JS: 13,778 of 14,270 tests (96.6%) over 53 crates have the same
  outcome as native (the weekly run on Linux, December 1, 2026). Every difference is explained in
  [survey/expected.toml](survey/expected.toml): threads and unwinding aren't emulated, some tests exist only on 64-bit,
  Linux or x86, and one crate's test dependency doesn't build for the web. [survey/REPORT.md](survey/REPORT.md) has
  every crate, and [the Ecosystem page](https://lazuli-rs.github.io/ecosystem) each crate's differences.
* Size: the JS is a median 0.76× the size of the same crate as stripped WebAssembly, brotli-compressed, over 51 crates
  (`survey/sizes.txt`).
* Debugging: source maps back to the Rust, and DevTools formatters that show Rust values as Rust.

## How it works

Limonite is a `rustc` codegen backend (`compiler/`, `rustc_codegen_js`): rustc does parsing, type checking and borrow
checking as usual, and the backend turns MIR into JavaScript. It needs a pinned nightly toolchain because it links
rustc's internals. `bin/limonite.mjs` selects that toolchain itself for every build, so the projects it compiles
can stay on stable Rust. `std` is compiled with it, with small patches (`patch-std.py`), into a sysroot
(`build-sysroot.sh`).

## Trying it

You need rustup and Node.js 22 or later.

```sh
cargo install limonite-cli
limonite run          # in a crate of yours: builds target/js/<bin>.js and runs it under Node
```

A first program with `port`: in `Cargo.toml`, `port = { package = "limonite-port", version = "0.1" }`, and

```rust
use port::{set_timeout, Map};

fn main() {
    // a JS Map on the web, a Rust implementation of it natively
    let counts: Map<String, u32> = Map::new();
    for w in "the cat saw the dog".split(' ') {
        counts.set(w.to_string(), counts.get(&w.to_string()).unwrap_or(0) + 1);
    }
    counts.for_each(|word, n| println!("{word}: {n}"));
    // a JS timer on the web, port's event loop natively
    set_timeout(|| println!("half a second later"), 500.0);
    port::run();
}
```

`limonite run` and `cargo run` print the same.

The first run installs the pinned nightly through rustup (your projects keep their own toolchain) and downloads the
prebuilt backend and std for your platform, checked against the checksum built into the command
([cli/README.md](cli/README.md)). `build` writes `target/js/<bin>.js`, `run` runs it under Node, `test` runs the
crate's tests compiled to JS, and `size` reports what the output is made of. For `#[wasm]` functions, depend on
`limonite-wasm`.

From a checkout instead (to work on Limonite itself):

```sh
git clone https://github.com/lazuli-rs/limonite && cd limonite
rustup toolchain install nightly-2026-11-24 --component rust-src rustc-dev llvm-tools
./build-sysroot.sh                         # builds the backend, then std for it
cd examples/app && node ../../bin/limonite.mjs run     # a small app using anyhow and semver, under Node
```

(It ends with an error on purpose: it shows an `anyhow` error returned from `main`, cause and all.)

### What can't run in JS

Threads, processes, sockets and (so far) the file system don't exist in the JS output, and a panic ends the program
(there is no unwinding to catch). Code that reaches them fails at the point of use, as `std` does on a platform
without them: an `Unsupported` error, or a clear exception. `limonite build` says so ahead of time, as warnings at
the calls in your own code (`std::thread::spawn`, `catch_unwind`, `std::fs`, `std::net`, `Command`, the working
directory), and at any of your code the backend can't compile yet. Dependencies' code that can't run is one summary
line (`JS_ZOMBIES=1` lists it). `LIMONITE_WARN=0` turns the warnings off.

## Repository

| | |
|---|---|
| `compiler/` | the codegen backend |
| `runtime/` | the JS runtime the output imports (`rt.js`) |
| `bin/limonite.mjs` | the command (`cli/`: `limonite-cli`, which installs a prebuilt one; `release/`: how) |
| `port/` | portable types: JS built-ins on the web, Rust natively |
| `crates/` | `limonite-wasm`, and drop-in replacements (wasm-bindgen, js-sys, getrandom, ...) used through `[patch]` |
| `harness/`, `tests/`, `programs/`, `jscrates/` | the differential tests |
| `survey/` | running popular crates' own test suites |
| `docs/` | design notes: `DESIGN.md` first |

## License

MIT OR Apache-2.0, at your option. The drop-in crates under `crates/` that are changed copies of others keep their
own licenses (see each one's `LIMONITE.md`).
