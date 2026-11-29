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

* **Addresses inside arrays and structs, the case left** (docs/ADDRESSES.md, "Left out"; `pending/addr_stored.rs`): a
  reference to an array's element that the analysis didn't follow (stored in memory and read back, or from JS through
  an export or import) still gets the object's own address, silently. Not seen in the survey; a per-type pointer form
  would fix it.

* **Unwinding** (decided 2026-11-29: not supported): the survey's tests that need it are rewritten to run under abort
  where they test something (docs/TEST-CORPUS.md, survey/rewrites: 11 tests, 30 rewrites); the rest check state
  after a caught panic, or need threads.
* **Text before a formatting error:** when a `Display` returns `Err`, `write!` returns the Err, but the text written
  before it isn't kept (natively, a `String` has it; `println!` has printed it). The Arguments are formatted as one
  JS template, which a failure abandons with nothing to say how far it got; keeping the text would cost either code
  at every `format!` site or formatting part of it again on failure. Only a `Display` that breaks its contract hits
  it (fmt's docs: return `Err` only when the writer underneath does, and a `String` never fails), so it waits.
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
* **TypeIds shared only program-wide:** a program that never writes a TypeId in place (no `&mut`/`*mut` to one in
  any function: rep.rs `type_id_writes`) shares one array per type, which made Lazuli's store writes 20% faster; one
  that does (a `HashMap<TypeId, _>`, `mem::swap` of TypeIds) copies them all. Knowing it per place instead, with the
  facts of the references work (docs/REFERENCES.md, "What it opens"), would share them in those programs too.
* **Slow spots:** `u128` (BigInt: ppv-lite86), num-bigint, ryu; a size regression of about 900 bytes per program from
  `Vec::retain` through `$copy`; the `words` benchmark (91 ms → 128 ms).

## Debugging

* **Debug info per crate:** separate files in debug builds, so DevTools shows each crate as its own script.
* The DevTools formatter shows enums without fields poorly.

## Other frameworks

Limonite isn't tied to Lazuli. React's or Vue's reactivity could be ported to Rust the way Solid's was (lazuli-rs/lazuli
is the example). Interest is welcome in an issue.
