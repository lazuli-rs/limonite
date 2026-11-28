# Releases

Limonite reaches users as `limonite-cli` (crates.io; the command is `limonite`). The CLI is small: on its first run it
installs the pinned nightly through rustup, then downloads the **bundle** for the machine's platform, checks it
against the sha256 built into the CLI (`cli/bundles.txt`), and unpacks it into the cache. Every command after that
is `bin/limonite.mjs` from the bundle, under Node.

## The bundle

`release/bundle.sh [out-dir]` builds one for the machine it runs on: `limonite-<version>-<host>.tar.gz`, about 32 MB.
The version is the CLI's (`cli/Cargo.toml`). It holds the repository's own layout, so `bin/limonite.mjs` works
unchanged:

| | |
|---|---|
| `bin/limonite.mjs`, `runtime/`, `crates/` | as in the repository (`crates/`: the drop-ins and limonite-wasm's loader) |
| `lib/` | the backend, a release build |
| `sysroot/` | std, built with that backend |
| `bundle.json` | version, host, toolchain. Its presence tells `limonite.mjs` it runs from a bundle |

It must not carry the machine it was built on: the backend's paths are remapped, std's dependencies are named
`/rust/deps/..` as the official std names them, and the script refuses to package if the home directory, the
checkout or the output folder appears in any file.

To try one without releasing it: `LIMONITE_HOME=<unpacked bundle> limonite build`, or point `LIMONITE` (lazuli-cli)
at `<unpacked bundle>/bin/limonite.mjs`.

## Releasing a version

1. Set the version in `cli/Cargo.toml` (the bundles and the CLI share it) and commit.
2. Run the **release** workflow (Actions, by hand). It builds a bundle on each platform (macOS arm64, Linux x86-64,
   Linux arm64), runs the harness on each bundle's backend and std, and drafts the GitHub release `v<version>` with
   the bundles and `bundles.txt` (their sha256 sums).
3. Copy the draft's `bundles.txt` into `cli/bundles.txt`, commit, and check: `cargo build` in `cli/`, then
   `LIMONITE_CACHE=$(mktemp -d) cli/target/debug/limonite install` once the release is public, or before that with
   `LIMONITE_DOWNLOAD=file://<folder with the downloaded bundles>`.
4. Publish the draft release, then `cargo publish` in `cli/` (and `port/`, `crates/limonite-wasm` at the same
   version).

A platform without a line in `bundles.txt` gets a clear error from the CLI, pointing at building from source.
