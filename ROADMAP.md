# Roadmap

What's planned for Limonite and not built yet, roughly by priority within each section. The design notes in `docs/`
have the history behind each item; `survey/REPORT.md` and `survey/expected.toml` say where the crate survey stands.

## Using it

* **Releases after 0.1.0** (2026-11-28: the bundles on GitHub, limonite-cli, limonite-port, limonite-wasm and its
  macro on crates.io; release/README.md has the steps). An Intel Mac bundle when GitHub has a runner for it.
* **Windows.** macOS and Linux work; the backend's library name and the build scripts are the starting points.
* **Tooling.** A Vite plugin, and a `limonite dev` command built on Vite as a library.
* **From Rust.js's ideas** (github.com/rust-js-lang/rust-js, compared 2026-11-26): TypeScript declarations for
  exported modules, bindings generated from the browsers' WebIDL, mutation testing of the backend.

## Correctness

* **`Box<String>::clone()`** compiles to `undefined.$v = $owned(..)` and throws (`Box::new(String::from("hi")).clone()`).

* **The address of a reference to a plain value** that arrived as an argument or return value (4 survey tests: slab,
  once_cell): such references are the value itself, and taking their address is refused. Fixing it means giving only
  the references whose address is taken a pointer form, across calls. Deferred as the riskiest change left.
* **Unwinding.** `catch_unwind` (48 survey tests) needs `panic = unwind`. Decide between rewriting those tests to run
  under abort (docs/TEST-CORPUS.md) and supporting unwinding.
* **Text before a formatting error:** when a `Display` returns `Err`, `write!` returns the Err, but the text written
  before it isn't kept (natively, a `String` has it; `println!` has printed it). The Arguments are formatted as one
  string, which a failure discards.
* **Under `JS_NOOPT`** (no optimizer, for telling a lowering bug from an optimizer bug), `tests/ptrmath.rs` fails: a
  pointer difference between pointers it takes as unrelated. Cargo doesn't see `JS_NOOPT`, so clear a jscrate's
  `target/` when switching.
* **Not run yet:** the torture tests and gates 3 and 4 of docs/DESIGN.md; the optimizer passes are tested by programs,
  not proven or fuzzed.

## The crate survey

* Crates that can't be surveyed yet: base64 (a test dependency no longer compiles on the pinned nightly), winnow (its
  tests need snapbox, which doesn't build for wasm). Watch for newer versions.
* More crates: the survey has 53; popular crates with real test suites are welcome.

## Size and speed

* **Smaller output.** `docs/agents/COMPILER-SIZE.md` is the brief and `COMPILER-SIZE.log.md` the rounds so far: the
  Lazuli counter is 36.7 KB brotli where Solid's own is 12.3 KB. Round 1 (enums as plain JS values) saved 0.4%, round 2
  (structured control flow: `&&`/`||` from chained tests, 449 labelled blocks down to 79) 2.7%. Next, by expected size:
  panic sites (58, 6.8 KB), temporaries copied into named variables (about 100 in the counter), port's JS handles as
  values the backend can trust to be non-null objects (then `Option<Array|Map|..>` and Lazuli's `Disposal` become plain
  values too: a change to port's types, so Lazuli's), rt.js, capture-free closures.
* **TypeIds that compare with `===`:** every TypeId is an array of four address objects compared word by word
  (`$tidEq`), and port's `value_to_js` compares a value's with up to 15. Sharing one array per type made Lazuli's
  store writes about 15% faster, but it isn't safe: `mem::swap` and writes through a `&mut TypeId` change a TypeId's
  array in place (`tests/typeids.rs`). It needs to know which TypeIds are ever written through a pointer, the same
  analysis as the address-of-a-reference item above.
* **Slow spots:** `u128` (BigInt: ppv-lite86), num-bigint, ryu; a size regression of about 900 bytes per program from
  `Vec::retain` through `$copy`; the `words` benchmark (91 ms → 128 ms).

## Debugging

* **Debug info per crate:** separate files in debug builds, so DevTools shows each crate as its own script.
* The DevTools formatter shows enums without fields poorly.

## Other frameworks

Limonite isn't tied to Lazuli. React's or Vue's reactivity could be ported to Rust the way Solid's was (lazuli-rs/lazuli
is the example). Interest is welcome in an issue.
