# Floating UI: Lazuli's port against the original, and the port lowered by hand

Measured 2026-12-02 on macOS/arm64, node v22.21.1. The question: how far is port code's JS from the JS it was ported
from, why, and is the distance in the Rust or in how Limonite lowers it?

Subjects: `@floating-ui/core` and `@floating-ui/utils` at floating-ui/floating-ui 12d94738, and Lazuli's port of them
(`lazuli/ui/floating-ui`, crate `lazuli-floating-ui`, written module by module against `port::Value` and its own
`support.rs` helpers). Both are bundled alike (esbuild, ESM, minified; brotli by Node's zlib).

## Whole package

| | minified | brotli | per `computePosition` (offset, flip, shift, hide) |
|---|---|---|---|
| Floating UI | 11.0 KB | 4.0 KB | 3–4 µs |
| the port, Limonite 0.1.8 | 217.7 KB | 44.8 KB | ~137 µs |
| the port, after ec06bbc (literals once per module, str searches on JS's) | 206.0 KB | 43.1 KB | ~120 µs |

Both give the same 200 positions (`bench.mjs` checks before it times). Where the port's own generated code went, by
line: `?` checks 38%, async state machines 16%, `$s("..")` keys 8%, objects built from a `Vec` of tuples ~6%. Outside
it, ~99 KB (before minifying) of core: panics, formatting, std's string search. The profile: converting between JS
values and `port::Value` boxes (`value_to_js`, `$tidEq`, `get_key`, `object`), the async machinery, `$s`.

## Lowered by hand

`lowered.mjs` is the port's Rust for `detectOverflow`, `flip` (with its `fn`), `computePosition`, `getOppositePlacement`
and `getAlignmentSides`, lowered by hand to the JS a compiler would write if it knew what the Rust means. It lowers the
Rust, not the TypeScript: where the Rust reads a value once, checks that a placement is a string or converts to a
number first, so does the JS. Each line is tagged with what the lowering had to know:

| tag | knowledge | who can supply it |
|---|---|---|
| V | `port::Value` is the JS value on the web | port's representation |
| H | a `support.rs` helper is the JS construct its docs name (`get` is `.k`, `object` is `{}`, `rest` is `...r`, `awaited` is `await`, `sort` is `Array#sort`) | declared once per helper: a native body and a `js:` template |
| E | `?` on `Result<_, Thrown>` is a JS exception passing through | the compiler, by type |
| A | an `async fn` whose future becomes a promise at once is an `async function` | the compiler, by type and call site |
| S | `&str`/`String` are JS strings; a slice at a boundary the same text gave can't panic | the compiler |
| C | a `Vec<Value>` only pushed, read and handed out is a JS array | a representation choice, or `port::Array` |
| L | the JS form differs from the Rust's literal behaviour: argument getters before the method read, no tick when awaiting a non-object, the TypeErrors' wording | implied by H: each is the Rust imitating the JS construct |

Put in place of Floating UI's own functions (`hybrid`), it agrees with the original on 4,000 cases (placements, flip's
options, cramped viewports; flip changes the placement in about half), at the same speed:

| | Floating UI | lowered by hand | Limonite now |
|---|---|---|---|
| `detectOverflow` | 1.0 KB (0.4 br) | 1.0 KB (0.5 br) | 13.5 KB (2.8 br) |
| `flip` and its `fn` | 1.4 KB (0.7 br) | 1.5 KB (0.8 br) | 13.2 KB (3.0 br) |
| `computePosition` | 0.8 KB (0.4 br) | 0.8 KB (0.4 br) | 11.7 KB (2.8 br) |
| `getOppositePlacement`, `getAlignmentSides` | 0.4 KB (0.2 br) | 0.4 KB (0.2 br) | 1.1 KB (0.5 br) |
| total | 3.5 KB (1.7 br) | 3.8 KB (1.9 br) | 39.5 KB (9.1 br) |
| per `computePosition` | 2.9–3.5 µs | 3.0–3.5 µs | ~120 µs |

So the distance is in the lowering, not in this Rust, and for code written against a vocabulary like `support.rs` the
knowledge is declared (once per helper), not inferred. The caveat: this style (dynamic `port::Value` objects, kept for
JS callers) is slow natively; typed idiomatic Rust is fast natively, and lowering it well to JS is the harder case.

## Rerun

```
git clone https://github.com/floating-ui/floating-ui.git <checkout> && git -C <checkout> checkout 12d94738
evidence/floating-ui/setup.sh <checkout> <work folder>     # outside the repository; builds the port with this checkout
cd <work folder>
node measure.mjs ref/core/src/index.ts @floating-ui/utils=./ref/utils/src/index.ts   # Floating UI, bundled
node measure.mjs port-fui/target/js/port_fui.js                                       # the port, bundled
node bench.mjs      # the port against Floating UI: 200 positions agree, then the time per call
node agree.mjs      # the hand-lowered functions in Floating UI against Floating UI: 4,000 cases
node bench3.mjs     # the same two, timed
node fnsize.mjs     # the table above
```

`lowered.mjs` is derived from Lazuli's port of Floating UI and so from Floating UI (MIT, Copyright (c) 2021 Floating UI
contributors; LICENSE-FLOATING-UI.md). `port-fui/src/lib.rs` exports the port as Floating UI's index does.
