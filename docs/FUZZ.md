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

## What it covers, and what it found

* **First set** (2026-11-29): integers of every width, `bool`, `f64`, tuples, arrays, `Vec`, `Option`, structs, an
  enum, `String`; branches and loops; functions by value, `&` and `&mut`; closures and iterator chains; `dyn`. 2,000
  seeds: one bug, a 64-bit value widened into a 128-bit &, | or ^ (tests/widen128.rs).
* **Second set**: `Rc<RefCell<..>>` (aliases written through), `BTreeMap` (insert, remove, entry, retain, lookups),
  `char`, slice and `Vec` methods (windows, chunks, sub-slices, swap, rotate, retain, insert, truncate), `String`
  methods, a generic function and struct. 3,000 seeds: nothing.
* **Third set**: format specs on every value printed (radixes, width, fill and alignment, sign, zero padding,
  precision, exponents, `{:#?}`), more iterators (zip, scan, take_while, skip_while, flat_map, step_by, min_by_key),
  closures with state, and a panic ending one program in ten (out of bounds, unwrap, panic! with a message, expect,
  division by zero, a RefCell borrowed twice), its message and location compared. 3,000 seeds: one bug, `{:.N}` of
  an f64 of 1e21 or more (tests/fmtbigfloat.rs); then 6,000 more: nothing.
* **Fourth set**: raw pointers and addresses: `as_ptr().add`, `offset_from`, an element's index from its address,
  `slice::from_raw_parts`, `ptr::read`, `ptr::write` and `ptr::swap`, writes through `as_mut_ptr`, elements' and
  fields' addresses ordered and compared with `offset_of!`, `size_of` and `align_of`; `mem::swap`, `replace` and
  `take`; `Rc::ptr_eq` and `Rc::as_ptr`. 5,000 seeds: 15 programs, one bug, the address of an array that is a field
  and of its elements, which was the array's own and not its owner's plus the offset (tests/addr_arrfield.rs).
* **Fifth set**: `HashMap` and `HashSet` (printed sorted: their order is random natively), `VecDeque`,
  `BinaryHeap`, `f32`; a trait with an associated const and a default method, for every integer type and generic
  over them; an iterator of our own; closures returned (`impl Fn`) and boxed; `Ord` on tuples and structs; parsing
  (`parse`, `from_str_radix`). 3,000 seeds: three bugs, `mul_add` (f64's recursed forever, f32's called a missing
  `fmaf`; tests/mul_add.rs), an f32's `-0` displayed as `0` (tests/fmtf32zero.rs), and a 64-bit value compared with a
  wider 128-bit one (pairs.rs; tests/widen128cmp.rs). Left out as Rust leaves them unspecified: `powi`'s precision
  (natively it depends on what the optimizer folds) and which zero `max` and `min` give for +0.0 and -0.0.
* **Sixth set**: when values are dropped. `D(n)` prints when dropped, `N` prints and then its fields drop; held in
  locals, `Vec`, `Option`, `Rc`, `Box`, tuples; moved, overwritten, taken, replaced, dropped early, moved on one
  branch only (drop flags), partially moved, captured by `move` closures, passed to and returned from functions,
  temporaries in expressions, blocks and loop iterations of their own. The generator keeps what is moved, and moves a
  value only in the loop it was declared in. 3,000 seeds: nothing.
* **Seventh set**: control flow and errors. `?` on `Result` and `Option` in functions and closures, a custom error
  made `From` std's, the `Debug` of std's parse errors; labeled `break` with a value and `continue` to an outer
  label, `while let`, slice patterns (`[first, .., last]`, `rest @ ..`), range patterns with bindings and guards,
  matches on tuples, early returns from closures, `let ... else`, shadowing, `try_fold` and `collect` into a
  `Result`. 3,000 seeds: nothing.
* **Eighth set**: overflow checks. Three programs in ten are built with `-C overflow-checks=on` (a `// rustc-flags:`
  line, which the harness gives both builds) and use plain arithmetic: `+ - *`, `/` and `%` (`MIN / -1`), negation,
  shifts past the width, `abs`, `pow`, `+=`, `sum` and `product`, each overflow a panic whose message and location are
  compared. Mostly with a small operand, or a value shifted down, so that a program goes on a while. 3,000 seeds:
  nothing.

* **Ninth set** (2026-12-01): references to elements of a `Vec` or array of structs stored in memory and read back
  (docs/STORED.md): in a `Vec<&S>`, an `Option` field of a local struct, a `Cell<Option<&S>>`, a `RefCell<Vec<&S>>`
  filled by iterating, made from raw element pointers, and fields of elements; each one's index found from its address,
  orders, `ptr::eq`, sets and maps keyed by address. 3,000 seeds: 55 programs, one bug, an element with two addresses:
  references made by std's slice iterator inside `fold` and chained adaptors (the address analysis's `nextPtr` route,
  `Option<&T>` included, and a `NonNull` element pointer) didn't record where the element sits, so its address was
  made up until another route recorded it (tests/addr_iterset.rs, addr_iterrefs.rs). Left out, as before: the zero
  `min` and `max` give for +0.0 and -0.0, which natively depends on how the optimizer folds the expression (seed
  901817).

## Growing it

Not generated yet: recursive data (`Box` trees), trait objects inside generics and more trait bounds, deeper nesting, threads (which
don't work in JS anyway, and fail loudly). Each is a few rules in gen.mjs; add them one at a time, with a run of a few
thousand seeds after each. The yield has fallen: the sixth to eighth sets (drops, control flow, overflow checks) found
nothing in 9,000 seeds; what found bugs was new ground in values and the runtime (f32, the float intrinsics,
addresses, 128-bit arithmetic).
