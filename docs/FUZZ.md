# Differential fuzzing

Status: built 2026-11-29 (fuzz/). The harness tests programs people wrote; the optimizer passes and the lowering are
tested by those programs only. Two optimizer bugs found this way late (`init_blank` rewriting a store through a
pointer, a `$psub` that only failed without the optimizer) made the case for generated programs.

## How it works

* **fuzz/gen.mjs `generate(seed)`**: a random Rust program, the same for the same seed. Typed bottom-up: a scope of
  variables with their types, and for a wanted type a literal, a variable, or an operation over smaller expressions.
  Integers of every width (wrapping, checked and saturating arithmetic, shifts, rotations, casts between widths and from
  floats and bools), `bool`, `f64`, tuples, arrays, `Vec`, `Option`, generated structs (some `Copy`, some `Ord`), an enum
  with payloads, `String`; `if`, `match`, bounded loops; functions taking values, `&` and `&mut`; closures and
  iterator chains; a trait called through `dyn`. It prints every value it computes. Well defined by construction: no
  panic and no UB (divisions by `(y | 1)`, shift amounts masked, indices modulo a length that is never 0).
* **fuzz/run.mjs** `[--from N] [--count N] [--jobs N]`: each seed's program run natively (the harness's oracle:
  wasm32-wasip1, a 4-byte `usize` as in JS) and compiled to JS, and compared as the harness compares. A difference is
  kept in `$LIMONITE_FUZZ_WORK/found/<seed>/` (default `<tmp>/limonite-fuzz`) with both outputs, and built again with
  `JS_NOOPT`: "only with the optimizer" when that one agrees. A program the native build rejects is the generator's bug.
* **fuzz/reduce.mjs** `<found>/<seed>/prog.rs`: the program cut down, lines taken away while it still builds natively
  and differs the same way, as `small.rs` beside it. The repro becomes a test in tests/ once the bug is fixed.

## Growing it

What the generator doesn't make, it can't find: unsafe code and raw pointers, `Rc`/`RefCell`, `HashMap`/`BTreeMap`,
slices and their methods, string methods, generics and trait bounds, `char`, panics (a `should_panic` mode, comparing
the message), and deeper nesting. Each is a few rules in gen.mjs; add them one at a time, with a run of a few thousand
seeds after each.
