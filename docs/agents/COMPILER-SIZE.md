# Brief: the backend's output, smaller (and not slower)

You are a Claude Code session working on Limonite's `rustc_codegen_js`, the rustc backend that turns Rust into readable
ES modules (`compiler/`, driven by `bin/limonite.mjs`). Lazuli's apps (the `lazuli` repository, checked out beside this
one) are built with it. Your job is to make what it emits smaller,
measured on two real apps, without making it slower or less correct. You work in rounds and report each one. The main
conversation decides what gets committed.

## Where things stand (2026-11-27; the figures are still current on 2026-11-28)

The Lazuli counter is 37.8 KB brotli, minified. Solid 2.0.4's own counter, the same app in JS, is 12.3 KB. TodoMVC is
51.8 KB. The lazuli repository's `docs/SIZE.md` has the history of what was cut. Its last section, "Where the rest is", explains what is left:

* the app doesn't keep more of Solid than Solid's own bundle does;
* the same functions compile to 2.7x the text;
* rt.js is 18 KB of the minified bundle;
* vtables, closure environments and closure shims are about 10%;
* core, alloc and std together are under 10%.

Reproduce it before you start:

```
cd ../lazuli/examples/counter && node ../../../limonite/bin/limonite.mjs size
node ../../harness/size.mjs . --solid <a folder with Solid installed: see the top of size.mjs>
```

## Candidates, roughly by expected size

Measure each one yourself. These are leads, not promises.

1. **Enums as plain JS values.** Generalize what was done for `Result` (rep.rs `may_be_err`: `Ok(v)` is `v`, `Err(e)`
   is `$err(e)`). An enum whose variants JS can tell apart without a tag could be the values themselves, as Solid
   keeps `null | fn | fn[]` in one field. `lazuli_signals`' `Disposal { None, One(f), Many(vec) }` is the example
   (see `runDisposal` in the output). The same rules apply as for Result: refuse what you can't prove, and refuse
   loudly.
2. **Structured control flow.** 1,083 labels and breaks (7.4 KB) plus their temporaries, where Solid's code has
   plain `if`/`for`. **Do not read, copy or look up anything named `structurizer`** (LGPL): write your own from the
   MIR's CFG, or improve `tree.rs`.
3. **Panic sites.** 58 sites carry a message and a source location (5.0 KB). Options:
   * a release-mode build without the text (a panic still throws, with a short code);
   * dropping the `x===null&&$panic(..)` check before a field read, where JS throws on its own.

   A panic must still stop the program (fail fast); only its text may go.
4. **rt.js.** 18 KB of the minified bundle. See what the counter actually reaches, and whether helpers can be
   smaller or emitted only when used.
5. **Closures.** A capture-free closure could be one shared constant instead of `new Dyn(new RcInner(1,1,env), vt)`.
   Look at the vtables and closure environments (7% of the counter).
6. The previous agent's leftovers:
   * `TypeId::of` allocates four address objects per call (constants, if writes to a whole TypeId place are ruled
     out);
   * the Err class for `Result<.., Thrown>` could hold the Thrown's fields directly;
   * `Rc::from_raw` of an unsized `Rc<dyn Fn>` gives a silent wrong answer. It must at least throw; fix this first,
     it is a correctness bug.

* A correctness gap, found while adding source maps: `format_args!` that the optimizer doesn't turn into a template
  goes through the runtime `$args`/`$show` path. There a formatter's error is a panic (`$fmtFailed`), not the
  `Err(fmt::Error)` the program should see. `tests/fmterr.rs` fails that way under `JS_NOOPT`. Fix it; it isn't
  about size, but it's in your area.

Not yours: `Signal<Vec<T>>::get` cloning the whole Vec on every read (the lazuli repository's facade). It is TodoMVC's biggest speed
cost; report it if you measure it, but leave the facade alone.

Already measured, don't redo:

* MIR inlining: Limonite's thresholds 100/300 are the best of those tried; lower is bigger (lazuli's docs/SIZE.md);
* renaming fields as Solid's build does: 0.6 KB.

## Rules

* **Gates, all of them, after every change you keep:**
  * `node harness/run.mjs` (109/109 programs; jscrates 10/10);
  * `limonite test` in `port/`, and in the lazuli repository's `signals/`;
  * the crate survey stays fully explained: `node survey/suites.mjs --report --strict` after rerunning the crates a
    change could affect;
  * Solid's suite at 6666/7218 or more, and its universal renderer's tests at 55/63 or more
    (the lazuli repository's `harness/solid-suite/README.md`: set it up once, outside the repository);
  * every one of the lazuli repository's `examples/*`: `node web-check.mjs` after `limonite build`, and `cargo test`.

  A change that loses a test is reverted, not excused.
* **Speed:** `node harness/speed.mjs <example>/target/js counter` (in the lazuli repository) and `.. todomvc`, before and after. Today's
  medians are 42 ms and 173 ms. A size win that costs more than noise in speed needs the main conversation's call.
* **One change at a time,** each measured on the counter and TodoMVC (brotli minified, as SIZE.md measures). Give
  each an environment switch that turns it off (as `JS_RESULT_CLASS=1` does), for A/B runs. Cargo doesn't notice
  the switch: touch `src/main.rs` after switching.
* **Your area:** `compiler/`, `runtime/rt.js`, `patch-std.py`, and new programs in `tests/`. Not lazuli, not port.
  If a lead needs a change there, write it up instead.
* Rebuild the backend with `cargo build` in `compiler/`: limonite uses the debug build.
* No unstable features in port or Lazuli code. The backend may use rustc internals, as it does.
* Temporary files go outside the repository. Don't commit; at most 2–3 subagents at once.

## Report, each round

Keep a log in `docs/agents/COMPILER-SIZE.log.md`. Per change:

* what it does;
* counter and TodoMVC bytes before and after (unminified, `limonite size` brotli, minified brotli);
* speed before and after;
* the gates' results;
* its switch;
* what you tried and reverted, and why.

End each round with the next leads, ranked.
