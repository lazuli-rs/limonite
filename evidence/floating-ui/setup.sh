#!/bin/sh
# setup.sh <floating-ui checkout> <work folder>: everything the scripts here read, built in a work folder outside the
# repository (Floating UI's files are copied there, never into this repository).
#   git clone https://github.com/floating-ui/floating-ui.git <checkout> && git -C <checkout> checkout 12d94738
# Needs Lazuli beside this repository (../lazuli: its ui/floating-ui is the port measured) and this checkout's
# limonite (bin/limonite.mjs) built.
set -e
[ -d "$1/packages/core/src" ] && [ -n "$2" ] || { echo "usage: setup.sh <floating-ui checkout> <work folder>"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
lazuli=$(cd "${LAZULI:-$root/../lazuli}" && pwd)   # LAZULI: another checkout (a worktree pinned for experiments)
mkdir -p "$2" && work=$(cd "$2" && pwd)
cd "$work"
# Floating UI's source, and a copy of it with the hand-lowered functions in place of its own
rm -rf ref hybrid && mkdir -p ref/core ref/utils
cp -R "$1/packages/core/src" ref/core/ && cp -R "$1/packages/utils/src" ref/utils/
cp -R ref hybrid && cp "$here/lowered.mjs" hybrid/core/src/lowered.mjs
printf "export * from './index';\nexport {computePosition, detectOverflow, flip} from './lowered.mjs';\n" > hybrid/core/src/hindex.ts
esb() { npx --yes esbuild "$@" --bundle --format=esm --log-level=error; }
esb ref/core/src/index.ts --minify --alias:@floating-ui/utils=./ref/utils/src/index.ts --outfile=ref-core.mjs
esb ref/core/src/index.ts --alias:@floating-ui/utils=./ref/utils/src/index.ts --outfile=ref-core-plain.mjs
esb hybrid/core/src/hindex.ts --alias:@floating-ui/utils=./hybrid/utils/src/index.ts --outfile=hybrid-core.mjs
# the port, exported as Floating UI's index is, built by Limonite
mkdir -p port-fui/src ideal && cp "$here/port-fui/src/lib.rs" port-fui/src/ && cp "$here/lowered.mjs" ideal/
cat > port-fui/Cargo.toml <<EOF
[package]
name = "port_fui"
version = "0.0.0"
edition = "2021"
publish = false

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
lazuli-floating-ui = { path = "$lazuli/ui/floating-ui" }
limonite-port = "0.1.8"
wasm-bindgen = "0.2"

[workspace]

[lints.rust]
unexpected_cfgs = { level = "allow", check-cfg = ["cfg(limonite)"] }
EOF
(cd port-fui && node "$root/bin/limonite.mjs" size)
cp "$here"/*.mjs .
echo "ready: $work (README.md says what to run)"
