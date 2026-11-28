#!/bin/sh
# Builds the survey programs as wasm32-wasip1 twice, with build-std, panic=abort and panic=unwind, and compares
# stripped brotli sizes and outputs. Usage: sh run.sh <scratch dir>
set -e; S=${1:?scratch dir}; H=$(cd "$(dirname "$0")" && pwd); cd "$H/../../../survey"
CARGO_TARGET_DIR=$S/w-abort cargo build --release --bins --target wasm32-wasip1 -Zbuild-std=std,panic_abort
RUSTFLAGS="-Cpanic=unwind -Cllvm-args=-wasm-use-legacy-eh" CARGO_TARGET_DIR=$S/w-unwind cargo build --release --bins --target wasm32-wasip1 -Zbuild-std=std,panic_unwind
node "$H/wsize.mjs" $S/w-abort/wasm32-wasip1/release $S/w-unwind/wasm32-wasip1/release src/bin
