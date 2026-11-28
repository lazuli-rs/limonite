# Roadmap

What's planned for Limonite and not built yet, roughly by priority within each section. The design notes in `docs/`
have the history behind each item; `survey/REPORT.md` and `survey/expected.toml` say where the crate survey stands.

## Using it

* **Install without building: the first release.** Built: `release/bundle.sh` (the backend and std prebuilt for a
  platform), `cli/` (`limonite-cli`: installs the nightly through rustup, downloads the bundle once and checks it
  against the sha256 built into it) and the release workflow (a bundle per platform, checked by the harness, in a
  draft release). Left: running it, publishing (release/README.md), and pointing lazuli-cli at the installed
  Limonite (`limonite home`) instead of a checkout beside it.
* **Windows.** macOS and Linux work; the backend's library name and the build scripts are the starting points.
* **Releases on crates.io.** `limonite-port`, `limonite-wasm` and the CLI as 0.1.0 (the names are reserved with 0.0.0
  placeholders).
* **Tooling.** A Vite plugin, and a `limonite dev` command built on Vite as a library.
* **From Rust.js's ideas** (github.com/rust-js-lang/rust-js, compared 2026-11-26): TypeScript declarations for
  exported modules, bindings generated from the browsers' WebIDL, mutation testing of the backend.

## Correctness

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

* **Compare like with like:** run the native side as a release build too, so the "debug-assertions" category (tests
  that exist only with debug assertions) goes away.
* Crates that can't be surveyed yet: base64 (a test dependency no longer compiles on the pinned nightly), winnow (its
  tests need snapbox, which doesn't build for wasm). Watch for newer versions.
* More crates: the survey has 53; popular crates with real test suites are welcome.

## Size and speed

* **Smaller output.** `docs/agents/COMPILER-SIZE.md` is the brief: the Lazuli counter is 37.8 KB brotli where Solid's
  own is 12.3 KB. Leads: enums as plain JS values, structured control flow (never from anything named `structurizer`:
  LGPL), panic sites, rt.js, capture-free closures.
* **Slow spots:** `u128` (BigInt: ppv-lite86), num-bigint, ryu; a size regression of about 900 bytes per program from
  `Vec::retain` through `$copy`; the `words` benchmark (91 ms → 128 ms).

## Debugging

* **Debug info per crate:** separate files in debug builds, so DevTools shows each crate as its own script.
* The DevTools formatter shows enums without fields poorly.

## Other frameworks

Limonite isn't tied to Lazuli. React's or Vue's reactivity could be ported to Rust the way Solid's was (lazuli-rs/lazuli
is the example). Interest is welcome in an issue.
