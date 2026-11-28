#!/bin/bash
# Compiles the js and solid crates (and the view! macro) for use by --extern.
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p build/crates; export RUSTC_ICE=0
case "$(uname)" in Darwin) DL=dylib;; *) DL=so;; esac   # dynamic libraries: .dylib on macOS, .so on Linux
R="rustc +nightly-2026-11-24 --edition 2024 -Awarnings"
$R --crate-type proc-macro crates/solid_macro.rs -o build/crates/libsolid_macro.$DL
$R --crate-type proc-macro crates/js_macro.rs -o build/crates/libjs_macro.$DL
J="$R -Zcodegen-backend=$PWD/compiler/target/debug/librustc_codegen_js.$DL --sysroot build/sysroot --target wasm32-unknown-unknown -Copt-level=3 -Cpanic=abort -Zub-checks=no -Zalways-encode-mir -Zinline-mir-threshold=100 -Zinline-mir-hint-threshold=300 --crate-type rlib -L build/crates"
$J crates/js.rs --extern js_macro=build/crates/libjs_macro.$DL -o build/crates/libjs.rlib
$J crates/solid.rs --extern solid_macro=build/crates/libsolid_macro.$DL -o build/crates/libsolid.rlib
