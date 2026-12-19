#!/bin/sh
# Use a fresh directory, never overwrite checked-in measurements.
set -eu
out=${1:?usage: sh rust/migration/measure-host.sh NEW-DIRECTORY}
mkdir "$out"
export POSTEXT_THREADS=1
for n in 100 500 1000 5000; do
  for engine in wasm native; do
    POSTEXT_ENGINE=$engine node --max-old-space-size=8192 rust/migration/host.mjs "$n" 101 > "$out/host-$n-$engine.json"
  done
done
for engine in wasm native; do
  POSTEXT_ENGINE=$engine node rust/migration/boundary.mjs > "$out/boundary-$engine.json"
  for book in don-quijote paradise-lost openstax-fisica alf-layla kokoro hongloumeng; do
    POSTEXT_ENGINE=$engine packages/postext-cli/node_modules/.bin/bun rust/migration/showcase.ts "$book" 4 > "$out/$book-$engine.json"
  done
done
python3 rust/migration/report.py "$out"
