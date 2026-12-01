#!/bin/sh
# linux.sh <crate>...: the survey of these crates on Linux, in a container (Docker), to see locally what the weekly
# survey (survey.yml, Linux x86-64) sees and macOS doesn't: tests only Linux compiles, dependencies with Linux-only code.
# It is Linux on this machine's architecture (arm64 on Apple silicon): x86-only tests need the workflow
# (`gh workflow run survey.yml -f crates="..."`).
#
# The container works on its own copy of the repository (in a volume, refreshed from this checkout each run, so builds
# are incremental) and writes into the checkout only its results: each crate's result goes to
# survey/target/linux/<crate>.json, and what differs and isn't explained is printed. The first run builds the backend
# and std for Linux (several minutes, a few GB in Docker volumes; `docker volume rm limonite-linux-tools
# limonite-linux-work` frees them).
set -e
[ $# -gt 0 ] || { echo "usage: survey/linux.sh <crate>..."; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/survey/target/linux"; mkdir -p "$out"
docker build -q -t limonite-survey-linux -f "$root/survey/linux.Dockerfile" "$root/survey" >/dev/null
docker run --rm \
  -v "$root":/src:ro -v "$out":/out \
  -v limonite-linux-tools:/opt -v limonite-linux-work:/work \
  limonite-survey-linux sh -c '
    set -e
    [ -x /opt/cargo/bin/rustup ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --default-toolchain none >/dev/null
    rustup toolchain install nightly-2026-11-24 --profile minimal \
      --component rust-src,rustc-dev,llvm-tools --target wasm32-unknown-unknown,wasm32-wasip1 >/dev/null 2>&1
    # (a copy of the checkout without its builds: the container keeps its own, for Linux)
    rsync -a --delete --exclude target/ --exclude build/ --exclude node_modules/ --exclude .git/ /src/ /work/limonite/
    cd /work/limonite
    (cd compiler && cargo build -q)
    ./build-sysroot.sh >/dev/null
    (cd survey && cargo +nightly-2026-11-24 fetch -q)
    node survey/suites.mjs "$@"
    for c in "$@"; do cp survey/target/results/$c.json /out/; done
    # what differs in these crates and is not explained (the report covers every crate; only these are new)
    node survey/suites.mjs --report >/dev/null
    for c in "$@"; do grep "^| $c | " survey/target/REPORT.md | grep -v "^| $c | [0-9.]* | " || true; done
  ' linux "$@"
echo "results: $out"
