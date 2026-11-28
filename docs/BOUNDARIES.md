# Boundaries: one source, compiled per side

Status: design only. Companion to [PORTABLE.md](PORTABLE.md).

An application is one set of crates. Parts of it run in different places: the browser as JS, the browser as wasm, a
server, a lazily loaded chunk. Instead of separate crates per place, an **attribute marks the boundary**; `limonite` compiles
the same source once per side, and on each side the attribute expands to either the real function (with an entry point)
or a stub with the same signature that crosses the boundary. Code stays next to the code that calls it.

| Attribute | Sides | The stub | Constraint |
|---|---|---|---|
| `#[server]` | client, server | `fetch` to the server; the server registers a handler | arguments and result serializable; `async` |
| `#[limonite::wasm]` | JS, wasm (web build only) | copies arguments into wasm memory, calls the export, copies results back | boundary types only; no shared statics |
| `#[limonite::lazy]` / `#[limonite::chunk("name")]` | main bundle, chunk | dynamic `import()`, then the call | `async` (loading is) |

A native build ignores `#[limonite::wasm]` and `#[limonite::lazy]`: the call is direct.

## wasm pieces

```rust
#[limonite::wasm]
pub fn blur(pixels: &mut [u8], w: u32, h: u32, radius: f32) { /* any helpers, any crates */ }
```

* `limonite` builds the crate twice for the web: with this backend to JS, and with LLVM to `wasm32` under `--cfg limonite_wasm`.
* In the wasm build the macro adds an `extern "C"` export around the function. The linker's dead-code removal keeps
  only the marked functions and what they reach.
* In the JS build the function becomes a stub. Boundary types: numbers (free; i64/u64 are BigInt on both sides), byte
  slices (copied in and out), strings (encoded once), types implementing a boundary trait (serialized), and opaque handles
  for values that should stay inside wasm. The macro checks the signature at compile time.
* Statics are not shared: each side has its own. A marked function that touches a static gets a warning.
* A panic in wasm traps; the stub turns it into the same JS error a panic raises.
* Loading is asynchronous except for very small modules; the ES module uses top-level `await`.
* Later: worker threads with `SharedArrayBuffer` for parallel work (needs cross-origin isolation headers).

Size is not always worse: a math crate without std formatting can be smaller as wasm than as JS (from the survey: sha2
26 KB as JS, 22 KB as wasm; num-bigint 25 KB against 43 KB, because that wasm carries its own allocator and formatting).

## Lazy chunks

No macro work is needed: the backend sees the whole program, so it splits it.

```rust
#[limonite::lazy]
pub async fn open_editor(doc: Doc) -> Editor { ... }
```

Functions reachable only through a lazy entry go into their own ES module; code used by several chunks goes into a
shared module; the call becomes `await import("./chunk-editor.js")` and the call. A bundler then treats them as ordinary
chunks.

## Server functions and SSR

The server build is native (or Node), the client build JS plus wasm pieces. `#[server]` functions are a fetch on the
client and a handler on the server (as Dioxus does it; read Dioxus 0.7's client stub before designing ours). Hydration
needs the server and the client to render the same tree, which one meaning on every target (PORTABLE.md) gives.

## What `limonite` does

One command builds every side: JS with this backend, the wasm pieces with LLVM, the server natively, and writes the
glue between them. `limonite size` and a profile can suggest what to mark: per-crate sizes and per-function times already
exist.

## Open questions

* The boundary trait for structs: serde, a small derive of our own, or handles only at first.
* Whether `#[limonite::wasm]` should also accept a module, to mark several functions at once.
* Chunk naming and how a lazy entry used from several places is named.
