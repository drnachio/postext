#!/usr/bin/env bash
# Require both public kernels to match the frozen controls. For live projects,
# compare ordered keys on every edition, including the archive adoption path.
set -euo pipefail
: "${POSTEXT_NATIVE_PATH:?supply the postext addon}"
export POSTEXT_THREADS=1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
base=rust/migration
examples=rust/target/debug/examples
(cd rust && cargo build --locked --no-default-features -p postext-engine --example config_keys --example project_probe)
PATH="" "$examples/config_keys" --typescript | cmp - packages/postext/src/checks/configWarnings/keyTables.ts
python3 -B "$base/project-cases.py" > "$work/editions"
for mode in wasm native; do
  POSTEXT_ENGINE="$mode" node "$base/config/keys.mjs" > "$work/cases-$mode"
  POSTEXT_ENGINE="$mode" node "$base/config/keys.mjs" --styles > "$work/styles-$mode"
  POSTEXT_ENGINE="$mode" node "$base/project-host.mjs" --keys < "$work/editions" > "$work/editions-$mode"
done
PATH="" "$examples/config_keys" --smoke < "$work/cases-wasm" > "$work/cases-rust"
python3 -B "$base/config/verify-keys.py" "$work/cases-wasm" "$work/cases-native" "$work/cases-rust" --require
PATH="" "$examples/config_keys" --smoke < "$work/styles-wasm" > "$work/styles-rust"
python3 -B "$base/config/verify-keys.py" "$work/styles-wasm" "$work/styles-native" "$work/styles-rust" --styles --require
PATH="" "$examples/project_probe" --keys < "$work/editions" > "$work/editions-rust"
PATH="" "$examples/project_probe" --keys --adopt < "$work/editions" > "$work/editions-parts"
python3 -B "$base/config/verify-projects.py" "$work/editions" "$work/editions-"{wasm,native,rust,parts}
