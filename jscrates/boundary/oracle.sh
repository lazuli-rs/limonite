#!/bin/sh
# Prints what test.mjs prints against this crate built for wasm by wasm-bindgen: expected.out comes from it
# (`./oracle.sh <work dir outside the repository> > expected.out`). Needs the wasm32-unknown-unknown target and a
# wasm-bindgen CLI; the crate is copied to the work directory and pinned to the CLI's version.
set -e
here=$(cd "$(dirname "$0")" && pwd); work=${1:?usage: oracle.sh <work dir>}
v=$(wasm-bindgen --version | awk '{print $2}')
mkdir -p "$work"; rm -rf "$work/crate"; mkdir "$work/crate"; cp -R "$here/Cargo.toml" "$here/src" "$work/crate/"
sed -i.bak "s/^wasm-bindgen = .*/wasm-bindgen = \"=$v\"/" "$work/crate/Cargo.toml"
(cd "$work/crate" && cargo +stable build --quiet --release --target wasm32-unknown-unknown) >&2
wasm-bindgen --target experimental-nodejs-module --out-dir "$work/pkg" "$work/crate/target/wasm32-unknown-unknown/release/boundary.wasm" >&2
cd "$here" && node test.mjs "$work/pkg/boundary.js"
