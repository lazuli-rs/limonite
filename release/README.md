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

## Versions

Every release gives all of Limonite one version, changed or not: the bundles and `limonite-cli`, `limonite-port`,
`limonite-wasm` and `limonite-wasm-macro`. "Limonite 0.1.2" is then all of them at 0.1.2, and nobody has to work out
which port goes with which compiler, which matters because they depend on each other (the backend knows port's
`Identity` type by its path, for one). Inside the family, `limonite-wasm` pins its macro exactly (`=x.y.z`: the macro
writes code for that version) and asks for at least its own version of port.

## Releasing a version

1. Set the version in all four manifests (`cli/`, `port/`, `crates/limonite-wasm/` and its `macro/`) and in
   `limonite-wasm`'s two dependencies, empty `cli/bundles.txt` but for its header, check (`cargo publish --dry-run`
   in `port/`, `crates/limonite-wasm/macro/` and `cli/`; `release/bundle.sh` and the harness on that bundle), and
   commit.
2. Push, and run the **release** workflow (Actions, by hand). It builds a bundle on each platform (macOS arm64, Linux
   x86-64, Linux arm64), runs the harness on each bundle's backend and std, and drafts the GitHub release `v<version>`
   with the bundles and `bundles.txt` (their sha256 sums).
3. Copy the draft's `bundles.txt` into `cli/bundles.txt`, commit, and check: `cargo build` in `cli/`, then
   `LIMONITE_CACHE=$(mktemp -d) LIMONITE_DOWNLOAD=file://<folder with the draft's files> cli/target/debug/limonite install`,
   and the harness on what it installed.
4. Push, publish the draft release, then `cargo publish` in this order: `crates/limonite-wasm/macro/`, `port/`,
   `crates/limonite-wasm/`, `cli/` (each needs the ones before it on crates.io).

A platform without a line in `bundles.txt` gets a clear error from the CLI, pointing at building from source.
