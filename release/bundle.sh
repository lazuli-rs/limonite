#!/bin/bash
# Limonite for this machine's platform, ready to use without building it: the backend (a release build), std built
# with it, and the files bin/limonite.mjs reads, in the repository's own layout. limonite-cli downloads one of these
# (release/README.md).
#   release/bundle.sh [out-dir]     -> <out-dir>/limonite-<version>-<host>.tar.gz and its .sha256 (default build/bundle)
# The bundle must not carry the machine it was built on: paths are remapped, and the script refuses to package if
# the home directory or the checkout's path appears in any file.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
TC=nightly-2026-11-24
OUT=$(mkdir -p "${1:-build/bundle}" && cd "${1:-build/bundle}" && pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' cli/Cargo.toml | head -1)
HOST=$(rustc +$TC -vV | sed -n 's/^host: //p')
case "$(uname)" in Darwin) LIB=librustc_codegen_js.dylib;; MINGW*|MSYS*|CYGWIN*) LIB=rustc_codegen_js.dll;; *) LIB=librustc_codegen_js.so;; esac
NAME=limonite-$VERSION-$HOST
echo "bundle: $NAME"

# cargo's folder (its registry holds the crates.io sources that builds name)
CARGO_DIR=$(mkdir -p "${CARGO_HOME:-$HOME/.cargo}" && cd "${CARGO_HOME:-$HOME/.cargo}" && pwd)

# the backend: a release build whose paths say nothing of this machine
FLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$CARGO_DIR/registry/src=/rust/deps --remap-path-prefix=$ROOT=limonite"
[ "$(uname)" = Darwin ] && FLAGS="$FLAGS -Clink-arg=-Wl,-install_name,@rpath/$LIB"
(cd compiler && RUSTFLAGS="$FLAGS" CARGO_TARGET_DIR="$OUT/target" cargo build --release -q)
BACKEND="$OUT/target/release/$LIB"

# std, built with that backend; its dependencies from crates.io under /rust/deps, as the official std names them. (The
# whole registry folder: on a fresh machine it doesn't exist until this build downloads into it.)
LIMONITE_BACKEND="$BACKEND" LIMONITE_SYSROOT="$OUT/sysroot" LIMONITE_SYSROOT_FLAGS="--remap-path-prefix=$CARGO_DIR/registry/src=/rust/deps" ./build-sysroot.sh

# the bundle, in the repository's layout (bin/limonite.mjs finds lib/ and sysroot/ beside itself)
D="$OUT/$NAME"
rm -rf "$D"; mkdir -p "$D/bin" "$D/lib" "$D/runtime"
cp bin/limonite.mjs "$D/bin/"
cp runtime/rt.js runtime/rt-debug.js "$D/runtime/"
cp "$BACKEND" "$D/lib/"
cp -R "$OUT/sysroot" "$D/sysroot"
# the drop-ins and limonite-wasm's loader (no build output)
rsync -a --exclude target --exclude Cargo.lock crates "$D/"
cp LICENSE-MIT LICENSE-APACHE "$D/"
printf '{ "version": "%s", "host": "%s", "toolchain": "%s" }\n' "$VERSION" "$HOST" "$TC" > "$D/bundle.json"

# nothing of this machine in it
LEAK=$(grep -rlaF -e "$HOME" -e "$ROOT" -e "$OUT" -e "$CARGO_DIR" "$D" || true)
if [ -n "$LEAK" ]; then echo "bundle: refused, these files name this machine's paths:"; echo "$LEAK"; exit 1; fi

(cd "$OUT" && tar -czf "$NAME.tar.gz" "$NAME" && (command -v sha256sum >/dev/null && sha256sum "$NAME.tar.gz" || shasum -a 256 "$NAME.tar.gz") > "$NAME.tar.gz.sha256")
echo "bundle: $OUT/$NAME.tar.gz ($(du -h "$OUT/$NAME.tar.gz" | cut -f1)), sha256 $(cut -d' ' -f1 "$OUT/$NAME.tar.gz.sha256")"
