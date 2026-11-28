#!/bin/bash
# Builds core, alloc and std with MIR for every function, for use by the JS backend.
set -euo pipefail
cd "$(dirname "$0")"
TC=nightly-2026-11-24; T=wasm32-unknown-unknown
(cd compiler && cargo build -q)
W=build/sysroot-work; S=build/sysroot/lib/rustlib/$T/lib
mkdir -p $W/src $S
cat > $W/Cargo.toml <<'T'
[package]
name = "sysroot_dummy"
version = "0.0.0"
edition = "2024"
[profile.release]
panic = "abort"
[workspace]
T
echo '#![no_std]' > $W/src/lib.rs
case "$(uname)" in Darwin) DL=dylib;; *) DL=so;; esac
B="$PWD/compiler/target/debug/librustc_codegen_js.$DL"
python3 patch-std.py build/rust-src
SUM=$(command -v shasum || command -v sha1sum)
REV=$(cat compiler/src/overlay.rs patch-std.py "$0" | $SUM | cut -c1-12)   # cargo cannot see that the overlay changed
export RUSTC_ICE=0
(cd $W && __CARGO_TESTS_ONLY_SRC_ROOT=$(cd ../..; pwd)/build/rust-src/library RUSTFLAGS="-Zcodegen-backend=$B -Zalways-encode-mir -Zub-checks=no -Zinline-mir-threshold=100 -Zinline-mir-hint-threshold=300 --remap-path-prefix=$(cd ../..; pwd)/build/rust-src/library=library --cfg=overlay_rev=\"r$REV\"" \
  cargo +$TC build --release -Zbuild-std=core,alloc,std,panic_abort,test --target $T --target-dir target --message-format=json-render-diagnostics > out.json)
find build/sysroot -name '*.rlib' -delete; find build/sysroot -name '*.rmeta' -delete
python3 - $W/out.json $S <<'P'
import json,sys,shutil
n=0
for l in open(sys.argv[1]):
    m=json.loads(l)
    if m.get('reason')=='compiler-artifact' and m['target']['name']!='sysroot_dummy':
        for f in m['filenames']:
            if f.endswith((".rlib",".rmeta")): shutil.copy(f,sys.argv[2]); n+=1
print(n,'rlibs')
P
