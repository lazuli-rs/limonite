# Tests that need unwinding: a corpus of rewrites (idea, not started)

Status: agreed direction, not built yet (2026-11-26). Comes after the remaining bug fixes.

## Why

Builds made by this backend use `panic = "abort"` (as wasm32-unknown-unknown does by default), and that is not going
to change for debug or production builds. Tests should therefore run under abort too: a test that passes only under
`panic = "unwind"` says nothing about the code that ships, because the two builds differ wherever cleanup code is
involved.

About 40 tests in the crate survey use `catch_unwind` (or otherwise keep running after a panic) and cannot run under
abort. Running them under unwind instead (a second sysroot and a try/finally lowering, "2C" in the discussion) is
dropped for now. It would only be needed if someone wants `panic = "unwind"` in production.

## The three kinds of test

1. **Checks that something panics, or what the message is** (`assert!(catch_unwind(|| f()).is_err())`). Rewrite:
   `#[should_panic(expected = "...")]` on a test that calls `f()`.
2. **Panics, catches it, then goes on to test unrelated logic.** Rewrite: split it. The panicking part becomes a
   `should_panic` test (one per expected panic, each repeating the setup up to that panic), and the rest becomes a
   test of its own.
3. **Panic safety**: panic in the middle of `extend`, `clone_from` or similar, then check that the container is still
   valid or that nothing was dropped twice. The state these tests inspect cannot exist under abort, in tests or in
   production. They are skipped, and reported as "needs unwind: checks state after a caught panic", not as failures.

Only kinds 1 and 2 go in the corpus.

## Layout

```
survey/rewrites/<crate>-<version>/
  manifest.toml      # one entry per rewrite
  <test file>.rs     # the rewritten tests
  LICENSE-*          # the crate's own license files, kept as with crates/
```

Each manifest entry gives:
* the upstream test's path and name;
* a hash of the upstream test's source;
* its kind;
* the names of the tests that replace it.

The survey runs the rewrites both natively and in JS, and compares them like any other test.

## Keeping it in step with upstream

* When a crate's version in the survey changes, any upstream test whose source hash no longer matches marks its
  rewrite as **stale**. A stale rewrite is reported, not run. Running an old rewrite against new code would test the
  wrong thing.
* New upstream tests that reach `catch_unwind` are listed as **needing a rewrite**.
* That gives people a clear way to report problems: "crate X at version Y has a new or changed test that is not
  covered".

## Writing rewrites

* **Mechanical first.** A script turns the common patterns into kind 1 rewrites
  (`catch_unwind(|| expr).is_err()`, `assert!(result.is_err())` after `catch_unwind`). Only the rest is written by
  hand, which keeps drift down.
* **Small reductions of our own** in [tests/](tests/) are still preferred when a test's logic matters to the backend
  more than its exact upstream form. They do not drift and carry no licensing burden.
* **Licensing**: rewrites are derived from the crates' tests, almost all MIT OR Apache-2.0. Each crate directory keeps
  the crate's license files and a note naming the upstream file the rewrites come from.

## First steps

1. Classify the current ~40 tests into the three kinds, to size the corpus.
2. Add the manifest format and the hash check to [survey/suites.mjs](survey/suites.mjs).
3. Write the mechanical rewriter, then the hand-written rewrites.
