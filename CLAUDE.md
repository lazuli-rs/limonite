# Working on Limonite

Limonite compiles Rust to JavaScript, keeping Rust's behaviour. Read `README.md` first, then `docs/DESIGN.md`;
`ROADMAP.md` has what's planned. Lazuli (the UI framework built on Limonite) is a separate repository, checked out
beside this one as `../lazuli`.

## Checks

Run what a change could affect before calling it done, and say what you ran:

* `cargo build` and `cargo test` in `compiler/` after changing the backend (`bin/limonite.mjs` uses the debug build); `./build-sysroot.sh`
  after changing `patch-std.py` or what std needs;
* `node harness/run.mjs`: every program in `tests/` and `programs/` must print what its native build prints
  (109 of 109), and `jscrates/` must match (10 of 10);
* `node bin/limonite.mjs test` in `port/`;
* `release/bundle.sh <dir outside the repo>` after changing what a build reads from the checkout (`bin/`, `runtime/`,
  `crates/`, the build scripts), then the harness on it: `LIMONITE_BACKEND=<bundle>/lib/<lib> LIMONITE_SYSROOT=<bundle>/sysroot
  node harness/run.mjs`; `cargo +stable build` in `cli/` after changing it (release/README.md);
* the crate survey, for changes that can move it: `node survey/suites.mjs <crate> ...` for the crates concerned, then
  `node survey/suites.mjs --report --strict`. Every difference must stay explained in `survey/expected.toml`; a new one
  is a bug to fix or, with its reason, a known difference to list. Never list one to make a number look better.
  Local runs write to `survey/target/` (results, REPORT.md), laid over the committed ones, which only the weekly
  survey on Linux updates; `survey/linux.sh <crate> ...` (Docker) shows locally what differs there;
* Lazuli is Limonite's biggest user: when the change touches the output or `port/`, run lazuli's checks against this
  checkout too. Lazuli uses releases (limonite-port from crates.io, the installed `limonite`), so point it here:
  `LIMONITE=$PWD/bin/limonite.mjs node ../lazuli/harness/check.mjs examples`, and for `port/` changes a
  `[patch.crates-io] limonite-port = { path = ".../limonite/port" }` in an uncommitted `../lazuli/.cargo/config.toml`.

CI (`.github/workflows/check.yml`) runs the backend, std and the harness on Linux for every push.

## Rules

* **Keep Rust's behaviour.** std types behave as documented. Emulate a platform feature only if it genuinely works in
  JS (environment variables under Node, yes; threads, no). Anything that can't work fails fast with a clear error at
  the point of use: not run "sort of", not silently skipped, and not reported as "ignored".
* **No unstable features in `port/`** (nor in Lazuli): no `specialization` or `min_specialization`. The pinned nightly
  is for the backend only, which may use rustc's internals.
* **Never read, copy or look up anything named `structurizer`** (it says it is a port of js_of_ocaml's relooper,
  which may be LGPL). Write control-flow structuring from the MIR's CFG.
* **`port/` is shared with Lazuli.** Changing its API changes Lazuli's code when it moves to the release that has it:
  check `../lazuli` builds against the change (above) before releasing, or coordinate.
* Programs with a window run only after a successful build, under a watchdog (`perl -e 'alarm 60; exec @ARGV' ...`),
  headless where possible. Never capture the screen.
* Temporary files go outside the repository.

## Commits and publishing

* Commit at checkpoints, with a message that says what changed and why. End each with
  `Co-Authored-By: Claude <noreply@anthropic.com>` (or the model's attribution line).
* **Ask before anything leaves the machine:** pushing, opening or closing pull requests, creating issues or labels,
  changing repository settings, running the release workflow, publishing a release or crates (release/README.md). `main` is protected against force pushes and deletion.
* The site's Limonite pages (lazuli-rs.github.io/limonite) are built from the lazuli repository's `site/`, which reads
  this repository's `ecosystem.toml` and `survey/`.
