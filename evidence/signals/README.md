# Signals: lazuli-signals against Solid, natively against Sycamore, Floem and Leptos

Measured 2026-12-02 on macOS/arm64, node v22.21.1. Lazuli's reactive core (`lazuli/signals`, crate `lazuli-signals`)
is Solid 2.0.4's `@solidjs/signals` ported to typed Rust (nodes are `port::Obj<Node>` with `Cell`/`Slot` fields;
values are `port::Value`). The question, after `../floating-ui/`: for typed port code, how far is the JS from the
original, how fast is it natively, and what would close the gaps?

## Three workloads

The same in every implementation (`sigbench/src/main.rs`, `solid.mjs`, `leptosbench`, `baselines/src/bin`):

* **A wide**: 1,000 signals, a memo on each (x2), a memo summing them, an effect on the sum; a round writes one signal
  and flushes (20,000 rounds).
* **B deep**: a chain of 1,000 memos (+1 each) from one signal, an effect on the last; a round writes the signal
  (2,000 rounds; `SCALE=n` multiplies them, for profiling).
* **C effects**: 1,000 signals with an effect each; a round writes all of them, then one flush (200 rounds).

Each prints a checksum, and all agree: C's differs by the first round where Floem, Sycamore and Leptos run effects
for a write of an equal value, which Solid and lazuli-signals skip.

| µs per round | A wide | B deep | C effects |
|---|---|---|---|
| Sycamore 0.9.4, native | 8.6 | 38 | 48 |
| lazuli-signals, native | 39 | 198 | 285 |
| Floem's floem_reactive 0.2.0, native | 84 | 516 | 1,095 |
| Leptos's reactive_graph 0.2.16, native | 142 | 35,185 | 195 |
| Leptos's reactive_graph, wasm32-wasip1 under Node | 156 | 32,430 | 266 |
| Solid 2.0.4, JS | 34 | 131 | 220 |
| lazuli-signals through Limonite, JS | 28 | 290 | 440 |

Solid 2 (and so the port) does much more than Sycamore (transitions, async, optimistic writes, lanes), so part of
the native gap is features. Leptos is tuned for wasm in the browser and server rendering natively (effects need its
`effects` feature); its wasm numbers leave out the cost of crossing into JS for the DOM, which the others don't pay.

## Size

The program bundled and minified alike: Solid 25.1 KB (9.7 KB brotli), lazuli-signals 127.8 KB (32.8 KB). The 100
functions both have, by name (`byname.mjs`): 31 KB in Solid, 59 KB in the port (1.9x). The rest is code Solid has no
counterpart for (`bymod.mjs`): core's formatting and panics, `port::Value`'s machinery, lazily initialised
thread-locals, closure call shims, port's sort. Shortening private property names, as Solid's build does, saves 6% of
the minified size and 2.5% brotli.

`lowered-setSignal.mjs` is the port's `setSignal` lowered by hand from the Rust: 927 B minified, against Solid's 700 B
and Limonite's 2,275 B. What it had to know: a `port::thread_local!` is a module variable (made at load when its
initializer is pure), a `port::Func` is a JS function (call, `===`), a `port::Value` is the JS value (clone is nothing),
an enum whose payloads differ by JS class needs no wrapper, `?` on `Thrown` is an exception. All are facts about
port's types or provable by the compiler: no macros, no inference of intent.

## Native profile

`sample` (macOS) on workload B, release with debug symbols: 41% Solid's logic (recompute, read, heap, scheduler), 16%
allocation (each `Value` boxed), 13% thread-locals (each of Solid's module variables a `thread_local!`, looked up
through `_tlv_get_addr`), 11% closure call shims, 9% gcmodule's reference counts, 8% port's collections and `Value`.
The same port types cost on both targets.

## Rerun

```
npm pack @solidjs/signals@2.0.4 && tar xzf solidjs-signals-2.0.4.tgz                # outside the repository
evidence/signals/setup.sh <folder>/package <work folder>
cd <work folder>
node solid.mjs                                        # Solid
sigbench/target/release/sigbench                      # lazuli-signals, native
node sigbench/target/js/sigbench.js                   # lazuli-signals, JS
baselines/target/release/sycamore; baselines/target/release/floem
leptosbench/target/release/leptosbench
node --no-warnings runwasi.mjs leptosbench/target/wasm32-wasip1/release/leptosbench.wasm
```

`lowered-setSignal.mjs` is derived from Lazuli's port of Solid's signals and so from Solid (MIT, Copyright (c)
2023-2025 Ryan Carniato; LICENSE-SOLID).
