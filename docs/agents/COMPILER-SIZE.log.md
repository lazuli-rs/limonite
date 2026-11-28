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
