#!/bin/sh
# Run from the repository root after building both host accelerators.
set -eu
out=$1
mkdir "$out"
export POSTEXT_THREADS=1
for n in 100 500 1000 5000; do
  for engine in wasm native; do
    POSTEXT_ENGINE=$engine node --max-old-space-size=8192 rust/migration/host.mjs "$n" 101 --math > "$out/host-$n-$engine.json"
  done
done
python3 rust/migration/report.py "$out"
(cd rust && cargo build --release --locked -p postext-engine --example native_bench)
python3 rust/migration/measure-native.py "$out/rust" --math-references "$out"
python3 rust/migration/report.py "$out/rust"
