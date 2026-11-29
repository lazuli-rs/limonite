# Log: the backend's output, smaller (docs/agents/COMPILER-SIZE.md)

## Round 1 (2026-11-28): enums as plain JS values

Measured on copies of the lazuli repository's counter and TodoMVC (limonite-port 0.1 from crates.io), built with this
branch's backend. "Minified" is esbuild `--bundle --minify` and brotli of that, as lazuli's `harness/size.mjs`
measures, in exact bytes; `limonite size` is the unminified figure it prints.

### The change: `Kind::EnumAny` (rep.rs), switch `JS_ENUM_CLASS=1`

An enum whose variants JS can tell apart by the value alone is kept as those values, with no class: a variant with a
value is that value; a variant without one is `null`, or its discriminant number when there are several or a value
may be null. As Solid keeps `null | fn | fn[]` in one field.

Which enums: every variant holds at most one value, and the JS values each variant can be (rep.rs `cats`: null,
boolean, number, bigint, a trait object, any other object) never meet. Tests: `=== null`, `typeof`, and `$isDyn`
(rt.js: a `Dyn` or the function of a `dyn Fn`) to tell a trait object from another object; the plain object is what
is left. Refused (still a class):

* a value that may be any JS value: a raw pointer (`port::js::Js`), a function pointer, a slice, `fmt` values;
* two variants of the same kind (`A(u32) | B(u32)`, two structs, a struct and a `Vec`): no `instanceof` on the
  program's classes, because a value of one struct type can be an object of another (a transmute or pointer cast
  between `Foo<A>` and `Foo<B>`, a `$pun`);
* `Option` and `Result` (kept for JS imports' `$optionFrom`/`$optionTo`; Result has EnumErr);
* an enum with a `repr` (its bytes may be read);
* a Copy enum holding something it only points at (rt.js's generic copies `$clone` objects; as err_kind);
* an enum that comes back to itself while deciding (as err_kind);
* never `undefined` for a variant: port's `Array` reads `undefined` as a hole.

Written in place like EnumOpt: a write to a variant's field writes the whole place, SetDiscriminant of a variant
without a value writes its constant. The discriminant is a chain of conditionals; js.rs now folds `chain === k` to the
tests that lead to `k` (`cond_is`), `typeof <literal>`, `l && r` when `r` implies `l` (`typeof x === "number"` means
`x !== null`), and a `switch` on such a chain becomes `if`s.

Which of Lazuli's enums qualify: `Mixed`, `LaneErrored`, `Flight`, `WriteArg`, `Keyed`, `MapFn`, some `ControlFlow`s,
and std's (flt2dec's `FullDecoded`, ...). **`Disposal` does not**: `Many(Array<Disposable>)` is a `port::js::Js`,
which may be any JS value (null, a function, a `Dyn`), so it cannot be told from `One(Func)`. Nor `Named`,
`WriteSubject`, `GuessItem` (two kinds of object), nor any `Option<Array | Map | Set | Object | ...>` (a `Js` may be
null).

| | before | after | `JS_ENUM_CLASS=1` (rest of the branch) |
|---|---|---|---|
| counter, `limonite size` | 296.6 KB, 47.3 KB brotli | 293.7 KB, 47.1 KB brotli | 296.6 KB, 47.4 KB brotli |
| counter, minified | 161129 B, 39058 B brotli | 160220 B, 38893 B brotli | 161133 B, 39027 B brotli |
| TodoMVC, `limonite size` | 456.9 KB, 65.1 KB brotli | 452.9 KB, 64.7 KB brotli | 456.9 KB, 65.3 KB brotli |
| TodoMVC, minified | 242481 B, 53308 B brotli | 241113 B, 53090 B brotli | 242485 B, 53327 B brotli |

So about 0.9 KB minified on the counter and 1.4 KB on TodoMVC, 0.1–0.2 KB brotli (0.4%): real, but small, and near
brotli's own noise (a change of a few hundred bytes moves brotli by ±50 B either way).

Speed (lazuli `harness/speed.mjs`, median ms, before / after, runs interleaved): counter 41, 42 (5 rounds) and 47, 45,
47 / 46, 47, 48 (10 rounds); TodoMVC 176, 174, 173 / 176, 173, 181. No difference beyond noise.

Gates: `node harness/run.mjs` 114 of 114 agree (with the new tests/enumvalues.rs, repeatnested.rs, bigcond.rs) and
jscrates 10 of 10; `limonite test` in port/ (49 passed) and in lazuli's signals/ (the copy, 9 passed); every lazuli
example's `web-check.mjs` passes (counter, daisy, data, flow, install, router, serverfn, ssr, styled, todomvc,
wasmfn); the crate survey: anyhow to nom (alphabetically) on the first build, then bytes, serde_json, regex, chrono,
petgraph (toml has no tests to run) on the final one: every crate's outcomes the same as before, test by test, and
`--report --strict` clean. The bench programs' output (harness/bench.mjs) is byte for byte the same with and without
the 64-bit fix below. Solid's suite was not run (not set up). `cargo test` of the examples (native) not rerun: the
change is in the JS backend only.

Found on the way, fixed separately:

* rt.js `$repeat` copied an array element with `slice()`, so `[[P { .. }; 2]; 3]` shared its objects between rows
  (tests/repeatnested.rs);
* the survey's first pass found bytes' `try_get_int_sign_extends` broken: `let v: u64 = r?` folds to `v` being the
  Result itself, and js.rs local_copies then gave the Result's local `v`'s 64-bit mark, so pairs.rs stored the Err in
  a BigInt64Array. The copy now keeps its own mark, and pairs.rs `ty` no longer calls `c ? <64-bit> : <other>` 64-bit
  (tests/bigcond.rs). Latent with Result alone.

Found, not fixed (not this round's): `Box<String>::clone()` compiles to `undefined.$v = $owned(..)` and throws
(also with classes): `let b = Box::new(String::from("hi")); b.clone()`.

Tried and dropped: a general simp rule `c ? x : d ? x : y` to `(c || d) ? x : y`, which stopped a later
`x === null ? null : x` from collapsing; the merge is made only in EnumAny's own chains.

### Next leads, ranked

1. Structured control flow (brief's 2): still 1,077 labelled blocks and breaks in the counter.
2. Panic sites (3): 58 sites, 7.5 KB names-kept.
3. Let `port::js::Js` handles be known objects: `port`'s `Array`, `Map`, `Set`, `Object`... are a `Js` (any JS
   value), which keeps `Disposal` and every `Option<Array | Map | ...>` a class (the counter's `Option$2`/`Option$3`
   alone have ~65 construction sites; 93 `.$tag` reads remain). If port held them in a type the backend can trust
   to be a non-null object (an array for `Array`), these become `null | value` (EnumOpt) and `Disposal` an EnumAny.
   That is a contract between port and the backend: the main conversation's call (port is shared with Lazuli).
4. rt.js (4), closures (5).

## Round 2 (2026-11-28): structured control flow

Measured on a copy of the lazuli repository (examples built against this branch's `port/` through a
`[patch.crates-io]`), counter and TodoMVC. "Minified" is esbuild `--bundle --format=esm --minify` and brotli 11 of
that, as lazuli's `harness/size.mjs`, in exact bytes; "labels" counts `L<n>:` in the app's module. "Before" is the
build with `JS_LABELS=1`, which is byte for byte the output of `main`.

### The changes (three commits)

The structuring itself (tree.rs: dominator tree, a labelled block per shared block) stays; what changed is the graph
it gets and the tidying after it.

1. **4b118e6**:
   * js.rs `shortcircuit`: a block that is only a test, with one way in, from another test, joins it:
     `if (a) { if (b) X else C } else C` is `if (a && b) X else C` (and the `||`, `!b` forms). `b` is still evaluated
     only when `a` decides so;
   * js.rs `sink`: a statement every way into a block ends with (all by a plain jump) moves into it, so
     `if (c) { s; x = y } else { x = y }` leaves an empty branch, which needs no label;
   * tree.rs `drop_tail`: `if (c) { a; break L } rest`, where going on after the list is `break L`, is
     `if (c) { a } else { rest }`; also when `a` never ends normally but breaks to L inside (then those breaks go);
     and a loop last in such a list takes `break L` as its own `break`;
   * tree.rs `branch`: a jump to a shared block that only returns a small value (`return null`) is that return.

   The two CFG passes run when the optimizer's other passes have nothing left to do, so thread and tail_test still
   see the shapes they look for, and the others (diamonds, copies) run again after them.
2. **f5a26f3**, js.rs `not`: De Morgan when one side negates without a `!` (a comparison, a `!`, a boolean):
   `!(a === null || !b)` is `a !== null && b`. The joined tests are often negated by tidy, which had printed 102
   `if (!(` in the counter.
3. **968b5e0**, js.rs `hoist_default`: `if (a) { s; if (b) { x = v; break L } } x = null` (an `Option` or `Result`
   match with a default: `LazyStorage::initialize`, `unwrap_or`): when `x` is dead where the tests start, and nothing
   on the way to the default sets it, the constant goes before them: `x = null; if (a) { s; if (b) x = v }`. After
   diamonds, which writes `x = b ? v : null` when there is one test. Also: js.rs `idoms`, the immediate dominators,
   which tree.rs uses too.

Switches: `JS_LABELS=1` turns all of them off; `JS_SKIP=sink,shortcircuit,hoist_default` the CFG passes one by one.

| | before | 1 | 1+2 | 1+2+3 |
|---|---|---|---|---|
| counter, minified | 156170 B, 38654 B brotli | 150115 B, 37657 B | 149852 B, 37551 B | 149747 B, 37610 B |
| counter, labels / `break L` / `continue L` | 449 / 752 / 12 | 86 / 128 / 8 | 86 / 128 / 8 | 79 / 121 / 8 |
| TodoMVC, minified | 235662 B, 52863 B brotli | 228504 B, 51724 B | 228225 B, 51625 B | 228074 B, 51581 B |
| TodoMVC, labels / `break L` / `continue L` | 555 / 900 / 21 | 109 / 161 / 16 | 109 / 161 / 16 | 100 / 147 / 16 |

Within 1, on the counter (minified, brotli, labels): shortcircuit + sink + the `else` 150263, 37830, 113; the loop's
own break 150235, 37801, 109; the return 150201, 37738, 97; the `else` when `a` ends 150115, 37657, 86.

3 is neutral in brotli (+59 B counter, -44 B TodoMVC; gzip -15 B and -27 B; minified -105 B and -151 B): kept as
the plain form, in a commit of its own so it can be dropped alone.

So in all: counter -6.4 KB minified (4.1%), **-1044 B brotli (2.7%)**; TodoMVC -7.6 KB minified (3.2%),
**-1282 B brotli (2.4%)**; labelled blocks down 82%. `let` declarations: counter 271 to 214.

`limonite size` (unminified, brotli): counter 289.8 KB, 46.9 KB before, 259.2 KB, 43.5 KB after; TodoMVC 447.5 KB,
64.7 KB before, 410.7 KB, 60.8 KB after. lazuli's `harness/size.mjs`: the counter 152.5 KB minified, 37.7 KB brotli
before, 146.2 KB and 36.7 KB after; "labelled blocks and breaks" 1077 sites, 7.4 KB before, 200 sites, 1.4 KB after
(TodoMVC: 247 sites, 1.7 KB).

Speed (lazuli `harness/speed.mjs`, 5 rounds, median ms, off / on, interleaved three times): counter 36 / 37, 37 / 38,
38 / 37; TodoMVC 164 / 164, 164 / 164, 171 / 167. No difference beyond noise.

Gates: `node harness/run.mjs` 115 of 115 agree (with the new tests/plainflow.rs: every shape above, with tests whose
side effects show their order and count; 11 labelled blocks, 50 with `JS_LABELS=1`, the same output both ways) and
jscrates 10 of 10; `limonite test` in port/ (64 passed) and in lazuli's signals/ (the copy, 9 passed); every lazuli
example's `web-check.mjs` passes (counter, flow, router, todomvc, serverfn, ssr, wasmfn after `limonite build`;
daisy, data, styled, install through the copy's lazuli CLI with `LIMONITE` set); the crate survey on regex,
serde_json, toml (no tests to run), nom, chrono: `survey/changed.mjs` says no outcome changed, `--report --strict`
clean (the regenerated files not committed). Solid's suite was not run (not set up); the examples' `cargo test`
(native) not rerun: the change is in the JS backend only. The backend's own `cargo test` does not compile, before
this round too: tree.rs's `gcd` test builds a `Func` without `big_fields`, `fields`, `tags`.

What stays labelled (79 in the counter): a shared block reached from tests at different depths whose statements are
not a constant, mostly `x = v; break L` with a default that computes something (`t1 = new Dyn(..)`,
`t2 = Result.Ok(nodes)`); tests whose block does work first (`t = f(); if (t.$v !== null)`), which `&&` could only
absorb as a comma expression; and breaks or continues out of a nested loop (8 `continue L`).

Tried and dropped:

* copying a block that only sets a variable to a small value into each test that jumps to it (tail duplication):
  counter 86 to 73 labels, but minified +45 B and brotli +64 B (values up to 3 nodes); with only literals and
  variables, 78 labels, minified -71 B, brotli +41 B;
* `x === 1` implies `x !== null`, and `l || r` is `r` when `l` implies it (`custom === null || custom !== true`):
  minified -70 B and -86 B, brotli +67 B and +105 B (counter, TodoMVC);
* `hoist_default` in the same step as shortcircuit: it took a test that diamonds would have made `x = c ? v : d`;
  it now runs only when nothing else changed.

### Next leads, ranked

1. Panic sites (brief's 3): 58 sites, 6.8 KB names-kept in the counter, now the largest of Rust's patterns there.
2. Copies of a temporary into a named variable (`const id = t18`, about 100 in the counter): `t18` set on several
   ways, `id` once, after them. Where `t18` is not set again after the copy (and both have the same 64-bit mark, and
   neither is a cell), one variable, with the name. About 1 KB minified, in brotli less.
3. Let `port::js::Js` handles be known objects (round 1's 3), rt.js (4), closures (5).
4. The rest of the labels: the default that computes something would need a copy per test (does not pay, above) or
   a comma expression in the test (smaller, less readable); not worth it at 1.4 KB names-kept.

## Round 3 (2026-11-29): panic sites, copies into named variables

Measured on a copy of the lazuli repository (outside both repositories; limonite-port 0.1.3 from crates.io), built
with this branch's backend, with `LIMONITE_RUSTFLAGS=--remap-path-prefix=<copy>=~/career/lazuli-rs/lazuli`, so the
panic locations are those of a build in the real checkout (without it, the copy's longer path alone adds 7.7 KB
minified to the counter). "Minified" is esbuild `--bundle --format=esm --minify` and brotli 11 of that, as lazuli's
`harness/size.mjs`, in exact bytes. "Before" is `main` at fca3e56 (Limonite 0.1.3): the counter is 161707 B
minified, 40043 B brotli, TodoMVC 234039 B and 53840 B. (Both are about 12 KB minified larger than after round 2,
from the lazuli changes since; none of it is refaddr's: no `SubField`, `SameAt` or `slotOf` in either.)

Panic sites in the counter, names kept: 58 `$panic(msg, loc)`, 6.8 KB; with `$oob` and the borrow panics, 151
location strings, 8.8 KB minified (TodoMVC 266, 14.9 KB). Nearly all are cold (`x === null && $panic(..)`): 67
`$panic`, 63 `$oob`, 18 `panic_already_(mutably_)borrowed`, 2 `slice_index_fail`, 1 `swap`.

### Kept

1. **f5faf84, rustc's `-Zlocation-detail`** (cg.rs `loc_str`). The backend wrote every location itself and ignored
   the flag. Now a location leaves out what the flag leaves out, as rustc's caller_location does: `<redacted>` for
   the file, 0 for a line or column. So `-Zlocation-detail=none` makes a panic print `panicked at <redacted>:0:0:`
   with its message, and `Location::caller()` say `<redacted>`, exactly as the native build with the flag (checked
   natively with the pinned nightly). An explicit opt-in, Rust's own, passed in `LIMONITE_RUSTFLAGS`; without it the
   output is byte for byte the same (counter and TodoMVC compared). A panic still stops the program with its
   message; only the location goes. Tests: tests/locdetail.rs (`=line`: Location's fields, Display and Debug, through
   `#[track_caller]`), programs/panics/locdetail.rs (`=none`, an unwrap); the harness reads a `// rustc-flags:` line
   for both builds. Not covered: std's non-generic functions compiled in std natively keep their locations there,
   and rt.js's own two (`capacity overflow`, the print failure) are written out; the backend redacts std code it
   compiles, as the native build does for what it compiles.

   | | default | `-Zlocation-detail=none` |
   |---|---|---|
   | counter, minified | 161707 B, 40043 B brotli | 155347 B, **39240 B brotli** (-803 B, 2.0%) |
   | TodoMVC, minified | 234039 B, 53840 B brotli | 223465 B, **52790 B brotli** (-1050 B, 1.95%) |

   Whether Lazuli's release builds should pass it is Lazuli's call (it changes what a panic prints): written up
   below, not done.
2. **2133414, js.rs `merge_copies`** (lead 2). `let (id, gen) = match .. { .. }` left `const id = t18; const gen =
   t19;` after the match: t18 is set on each way, so `copies` (single assignments only) kept the copy, and
   `local_copies` works within a block. The new pass gives the copy's uses to the first variable, with the copy's
   name, when the copy dominates them (js.rs `idoms`) and no way from it sets the first again (no assignment later in
   its block or in a block reachable from it). Refused: cells; a different 64-bit (`big`) or `slice` mark; a
   variable assigned in an arrow, through a pointer (`E::Ref`) or by `$postinc`; a copy that is a parameter's second
   value. It also lets shortcircuit join tests the copy sat between (`if (c !== null) { const t17 = c; if (..)`).
   Switch: `JS_SKIP=merge_copies` (byte for byte the output of `main`). Test: tests/mergecopies.rs, the merged
   shapes and the copies that must stay (the first variable set again after the copy, in a loop with a closure per
   round, 64-bit values).

   | | before | after |
   |---|---|---|
   | counter, `limonite size` | 279.7 KB, 46.1 KB brotli | 278.5 KB, 45.8 KB brotli |
   | counter, minified | 161707 B, 40043 B brotli | 161430 B, **39921 B brotli** (-122 B) |
   | TodoMVC, `limonite size` | 424.1 KB, 63.1 KB brotli | 422.5 KB, 62.8 KB brotli |
   | TodoMVC, minified | 234039 B, 53840 B brotli | 233603 B, **53745 B brotli** (-95 B) |

   `x = y` copies left in the counter (`const|let a = b;`): 84 to 65. What is left is mostly a copy whose source is
   set again after it (`const l = s` at the top of a list walk, a loop's `let t2 = t`), which is a real second value.

   Speed (lazuli `harness/speed.mjs`, 5 rounds, median ms, off / on, interleaved three times): counter 30 / 31,
   29 / 29, 30 / 30; TodoMVC 152 / 152, 149 / 151, 151 / 148. No difference beyond noise. (`-Zlocation-detail` only
   shortens strings read when a program panics: not measured.)

Gates, on the final tree: `cargo build` and `cargo test` in compiler/ (1 passed); `node harness/run.mjs` 132 of 132
agree (with the three new programs) and jscrates 10 of 10; `limonite test` in port/ 64 passed (in 8 runs; one other
run, right after a `cargo test`, reported 63 passed and 1 failed, which its log did not keep and 7 reruns did not
repeat); the crate survey on regex, serde_json, nom, chrono, bytes, smallvec (toml has no tests to run):
`survey/changed.mjs` says no outcome changed, `--report --strict` clean (13748 of 14236; the regenerated files not
committed); lazuli's `harness/check.mjs examples` on the copy with `LIMONITE` set to this branch: all 32 checks passed (every example's `limonite build`, `web-check.mjs` and native `cargo test`, Blitz offscreen); and the counter and TodoMVC built with `-Zlocation-detail=none` pass their `web-check.mjs`. Solid's suite was not run (not set up).

### Tried and dropped

* **The file of each cold location a module constant**: `$panic(msg, scheduler$rs + ":918:40")`, with
  `const scheduler$rs = "~/career/lazuli-rs/lazuli/signals/src/core/scheduler.rs"` once (cg.rs `loc_cold`, only
  where the string is made when the program panics: `$panic`, `$oob`, a call that never returns, so no path that
  goes on concatenates). The same text when printed. Minified 161707 to 155952 B (counter) and 234039 to 223824 B
  (TodoMVC), gzip -153 B and -280 B, but brotli -33 B and **+49 B** (constants at the end of the module), -44 B and
  **+45 B** (at its start). Brotli already codes a repeated path as a short back-reference; the minifier's two-letter
  names cost about as much. (A text rewrite of the bundle with names `Q0`..`Qr` at the top gave -73 B and -251 B, so
  the outcome depends on what names esbuild picks: noise.)
* **One constant for "called `Option::unwrap()` on a `None` value"** (40 of the counter's 58 `$panic`s): estimated
  on the bundle, -51 B (counter), +83 B (TodoMVC) brotli.
* **`merge_copies` for a source set again later, when every use of the copy comes before that** (and the copy is in
  no arrow): 3 more copies in the counter; brotli -31 B (counter), +12 B (TodoMVC). Not worth the harder reasoning.
* Not tried, as not allowed by default: dropping the `x === null && $panic(..)` before a field read (JS would throw
  a TypeError instead of Rust's panic message).

### For Lazuli (not done: the main conversation's call)

`lazuli build` for release could pass `-Zlocation-detail=none` (through `LIMONITE_RUSTFLAGS`, which the lazuli CLI
already sets for the platform cfg), with a flag or a profile setting that says panics then name no source
location. -0.8 KB brotli on the counter, -1.0 KB on TodoMVC.

### Found, not fixed

* `undefined;` statements in the output, where a dead `new Value(undefined, TYPEID22, call_once$22)` was: 1 in the
  counter on `main` (2 with merge_copies), 9 in TodoMVC; and `if (args.len < 1) { new Value(..) }` (handler$closure,
  a branch that does nothing). Harmless, but a statement with no effect that the optimizer's last pass should have
  dropped: something after it (module.rs's printing) turns the `new` into `undefined`.
* `limonite` sets `CARGO_ENCODED_RUSTFLAGS`, so a user's `RUSTFLAGS` are silently ignored; `LIMONITE_RUSTFLAGS` is the
  way in, documented only in bin/limonite.mjs.
* A crate outside the home folder (a path dependency in /tmp, say) keeps its absolute path in panic locations: the
  remappings cover only the home folder, the checkout and the working directory.

### Next leads, ranked

1. `-Cpanic=immediate-abort` (Rust's own opt-in, nightly): panics with no message at all, so no message text and no
   formatting of a panic's arguments (`$show(t.e, Thrown$fmt)` and the Debug impls it keeps). rustc refuses it with
   a std built for `panic=abort`: it needs a second sysroot built with it, and the backend to compile a panic to an
   abort. Measure first how much of the counter only panics reach (`limonite size --why`).
2. Let `port::js::Js` handles be known objects (round 1's 3), rt.js (4), closures (5): unchanged.
3. The `undefined;` statements above, and dead `new X(..)` statements generally (about 4 in the counter).
4. Panic sites by default: nothing left that pays in brotli without changing what is printed (both tries above are
   noise). The location strings are 5% of the minified counter, 2% of its brotli (what `=none` saves).
