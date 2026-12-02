#!/bin/sh
# setup.sh <@solidjs/signals 2.0.4 package folder> <work folder>: the workloads built in a work folder outside the
# repository: Solid's own signals (JS), lazuli-signals natively and through this checkout's Limonite, Leptos's
# reactive_graph (native and wasm32-wasip1), floem_reactive and sycamore-reactive.
#   npm pack @solidjs/signals@2.0.4 && tar xzf solidjs-signals-2.0.4.tgz   # the folder is ./package
# Needs Lazuli beside this repository (../lazuli/signals is the port measured).
set -e
[ -f "$1/dist/prod/index.js" ] && [ -n "$2" ] || { echo "usage: setup.sh <@solidjs/signals package folder> <work folder>"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
lazuli=$(cd "${LAZULI:-$root/../lazuli}" && pwd)   # LAZULI: another checkout (a worktree pinned for experiments)
mkdir -p "$2" && work=$(cd "$2" && pwd)
rm -rf "$work/signals-npm" && cp -R "$1" "$work/signals-npm"
cp "$here"/*.mjs "$work/"
cp -R "$here/leptosbench" "$here/baselines" "$work/"
mkdir -p "$work/sigbench/src" && cp "$here/sigbench/src/main.rs" "$work/sigbench/src/"
cat > "$work/sigbench/Cargo.toml" <<EOF
[package]
name = "sigbench"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
lazuli-signals = { path = "$lazuli/signals" }
limonite-port = "0.1.8"

[workspace]

[profile.release]
debug = true

[lints.rust]
unexpected_cfgs = { level = "allow", check-cfg = ["cfg(limonite)"] }
EOF
cd "$work/sigbench" && cargo build --release && node "$root/bin/limonite.mjs" build
cd "$work/baselines" && cargo +stable build --release
cd "$work/leptosbench" && cargo build --release && cargo +nightly-2026-11-24 build --release --target wasm32-wasip1
echo "ready: $work (README.md says what to run)"
