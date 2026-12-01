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

* **Addresses inside arrays and structs, the case left** (docs/ADDRESSES.md, "Left out"): a reference to an array's
  element that came from JS (through an export or import) still gets the object's own address, silently. References
  stored in memory are done (docs/STORED.md); if a case turns up that its recording sites miss, its option A (a
  pointer form for the types concerned) is the fallback.

* **Unwinding** (decided 2026-11-29: not supported): the survey's tests that need it are rewritten to run under abort
  where they test something (docs/TEST-CORPUS.md, survey/rewrites: 11 tests, 30 rewrites); the rest check state
  after a caught panic, or need threads.
* **A fresh start after poisoning** (DESIGN.md 6's `onFatal: "restart"`, docs/TORTURE.md T33): a panic, or a JS
  exception through Rust frames, poisons the module for the rest of the process, as the runtime's state is one per
  realm. Starting it fresh in place (thread-locals and statics back to their initial values, as the test runner does
  between tests) is not built.
* **Fuzzing** (docs/FUZZ.md, fuzz/; built 2026-11-29): generated programs, native against JS. 22,000 seeds over five
  sets of features (the fourth raw pointers and addresses, the fifth hash maps, deques, f32, traits and parsing)
  found six bugs, all fixed (docs/FUZZ.md lists them and their tests). Next: raw pointers stored in structs, deeper
  nesting, generic traits with more bounds, a few thousand seeds after each addition. The torture tests (docs/TORTURE.md) are written and run, what they left in pending/README.md. Not run yet: gates 3 and 4 of docs/DESIGN.md.

## The crate survey

* Crates that can't be surveyed yet: base64 (a test dependency no longer compiles on the pinned nightly), winnow (its
  tests need snapbox, which doesn't build for wasm). Watch for newer versions.
* More crates: the survey has 53; popular crates with real test suites are welcome.

## Size and speed

* **Smaller output: rounds stopped** (decided 2026-11-29). Three rounds of the backend's lowering
  (`docs/agents/COMPILER-SIZE.log.md`) gave 0.4%, 2.7% and 0.3% (plus 2% behind `-Zlocation-detail`); the Lazuli
  counter is 39.6 KB brotli where Solid's is 12.3 KB. The gap is in what the Rust program asks for (RefCell flags,
  clones, Option tags, UTF-8 strings, bounds checks, panic sites, std's formatting), not in how it is lowered. Next
  size work is global, from a corpus of ports (JS original, Rust port, Limonite's output): which of that machinery a
  JS program never needed, and whether the compiler can prove it away or the port should say it differently (a
  macro layer or DSL). It waits for Lazuli to have more ports.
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
