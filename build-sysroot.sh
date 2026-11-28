#!/bin/bash
# Builds core, alloc and std with MIR for every function, for use by the JS backend.
# LIMONITE_BACKEND / LIMONITE_SYSROOT: build std with another build of the backend, into another folder (release/bundle.sh);
# LIMONITE_SYSROOT_FLAGS: more rustc flags for it (the bundle's path remappings)
set -euo pipefail
cd "$(dirname "$0")"
TC=nightly-2026-11-24; T=wasm32-unknown-unknown
[ -n "${LIMONITE_BACKEND:-}" ] || (cd compiler && cargo build -q)
OUT=${LIMONITE_SYSROOT:-build/sysroot}
W=${LIMONITE_SYSROOT:+$OUT-work}; W=${W:-build/sysroot-work}; S=$OUT/lib/rustlib/$T/lib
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
B="${LIMONITE_BACKEND:-$PWD/compiler/target/debug/librustc_codegen_js.$DL}"
python3 patch-std.py build/rust-src
SUM=$(command -v shasum || command -v sha1sum)
REV=$(cat compiler/src/overlay.rs patch-std.py "$0" | $SUM | cut -c1-12)   # cargo cannot see that the overlay changed
export RUSTC_ICE=0
R="$PWD"
(cd $W && __CARGO_TESTS_ONLY_SRC_ROOT=$R/build/rust-src/library RUSTFLAGS="-Zcodegen-backend=$B -Zalways-encode-mir -Zub-checks=no -Zinline-mir-threshold=100 -Zinline-mir-hint-threshold=300 --remap-path-prefix=$R/build/rust-src/library=library --cfg=overlay_rev=\"r$REV\" ${LIMONITE_SYSROOT_FLAGS:-}" \
  cargo +$TC build --release -Zbuild-std=core,alloc,std,panic_abort,test --target $T --target-dir target --message-format=json-render-diagnostics > out.json)
find $OUT -name '*.rlib' -delete; find $OUT -name '*.rmeta' -delete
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
