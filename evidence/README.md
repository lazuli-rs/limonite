# Evidence behind DESIGN.md

Measured 2026-11-25 on macOS/arm64, node v22.21.1 (V8) and the system `jsc` shell (JavaScriptCore).
These are microbenchmarks: use them to rank representations, not to predict application speed.

| what | how to rerun |
|---|---|
| V8 benches | `node bench/{u64,ptr,alloc,enums,label}.mjs`, `node bench/{sip,probe}.js` |
| JSC benches | `/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc bench/{sip,probe}.js` |
| pointer deref | `node bench/deref.js {bo,v} 0,1,2,3,4` (one process per row, so inline caches are isolated). Under jsc, put `--` before the arguments. |
| Miri table | `python3 aliasing/run.py "$PWD/aliasing"`, `i686-unknown-linux-gnu`, both borrow models |
| cast census | `python3 census/census.py <files from rustc --emit=mir>` |

`bench/ptr.mjs`'s `&mut i32` rows share one process and are polluted by each other. Trust `deref.js` for
those numbers.

`bench/label.mjs` reimplements the spike's `str_bytes` helper (MIT, topcoat fork) to measure it. It is
not code this project should reuse.

## Added after the design conversation

* `panic/`, `bench/checks.*`: panic and runtime-check experiments behind DESIGN sections 6 and 6.1.
* `solid/` (Solid 2.0.4, `npm i solid-js jsdom`, `node --conditions=browser`): hand-written JS in the shape the backend is
  planned to emit, run against Solid's signals, stores and error boundary. Not compiler output.
* `boa/`: backend-shaped micro-benchmarks run by Boa 0.22 (`host.rs`) and by Node, with and without `--jitless`.
  Boa is the engine used by Blitz's `blitz-vibey-script`.
* `size/`: the same card (counter, input, conditional, list) 1 and 50 times in Preact 11, Solid 2, Svelte 5, React 19,
  Leptos 0.8.23 and Dioxus 0.7.10. All 12 builds were clicked through in headless Chrome. Solid must be built with
  `@solidjs/vite-plugin` (`solid.vite.config.mjs`); with `babel-preset-solid` 2.0.0-rc.2 the app rendered but did not
  update. `wasm-opt --all-features` emits compact imports, which Chrome rejected, hence the flag list in `opt.sh`.
  Scripts contain scratch paths and need editing to rerun.
* `strings/`: three string containers (`node s.mjs {bytes,bin,u16} {label,label_uni,scan,slice_uni,push}`, one process per cell) and a census of byte-level string APIs in popular crates (comments stripped, text matches only).
  `rstr.js` is a UTF-8 string object with a native-JS-string form and a byte form; `fuzz.mjs` checks it against Node Buffer, `mut.py` breaks it on purpose to check the fuzzer, and `bench.js` (concatenate after `rstr.js`) compares it with byte arrays and native strings.
* `frameworks/` (2026-11-25): the card in Vue 3.6.0-rc.16 (Vapor and VDOM) and Svelte 5.59.2, bundled with the same Vite as Solid;
  all behave identically under `web/behavior.mjs`. Brotli, 1 card / 50 cards: Solid 12.6 / 14.0 KB, Rust + Solid 13.7 / 15.1,
  Svelte 16.3 / 17.8, Vapor 19.7 / 21.0, Vue VDOM 20.7 / 21.9. `err.mjs`: a Vapor handler error reaches `onErrorCaptured`.
  `re.mjs`: `shallowRef` + `triggerRef` accepts in-place changes. `solid-batching.mjs`: Solid 2 reads are stale until flush.
* `floating-ui/` (2026-12-02): Lazuli's port of Floating UI's core against the original (218 KB / 44.8 KB brotli against
  11 / 4.0 KB, ~137 µs against 3–4 µs per `computePosition`), and four of its functions lowered by hand from the Rust to
  what a compiler that knew the Rust's meaning would write: 3.8 KB against Floating UI's 3.5 KB, same speed, 4,000 cases
  agree. Each line says what the lowering had to know. `setup.sh` builds it from a Floating UI checkout.
* `signals/` (2026-12-02): lazuli-signals (Solid 2's signals ported to typed Rust) on three workloads (wide, deep,
  many effects) against Solid's own JS, and natively against Sycamore, Floem and Leptos (also as wasm). Its JS is
  faster than Solid's on the wide one and about 2x slower on the others; natively Sycamore is 4.5–6x faster. Size 5x
  Solid's; `setSignal` lowered by hand from the Rust is 927 B against Solid's 700 B (Limonite: 2,275 B). A native
  profile: 59% goes to allocation, thread-locals, closure shims and reference counts. Basis of docs/LOWERING.md.
