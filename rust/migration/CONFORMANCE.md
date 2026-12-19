# Native differential checks

## Project and language selection

Build the JavaScript reference as in [the benchmark protocol](BENCHMARKS.md).
Use a new scratch directory, leaving all tracked test fixtures unchanged.

```sh
out=$(mktemp -d)
python3 rust/migration/project-cases.py > "$out/cases"
POSTEXT_ENGINE=wasm node rust/migration/project-host.mjs < "$out/cases" > "$out/reference"
(cd rust && cargo build --locked --release -p postext-engine --example project_probe)
rust/target/release/examples/project_probe < "$out/cases" > "$out/native"
python3 rust/migration/project-diff.py "$out/reference" "$out/native"
node rust/migration/resource-data.mjs | cmp - rust/crates/engine/data/resource-types.json
POSTEXT_ENGINE=wasm node rust/migration/parse-host.mjs < "$out/reference" > "$out/parsed"
```

On 2026-12-19 the 1.149.1 corpus contained 602 tracked archives, 11 folder
presets, 2,445 default or explicitly named editions and 3,479 chapters.
The reader comparison found zero differences in selected language, name, declared
chapter title, file, Markdown, full effective configuration, resource ids and
warning strings. It compares JSON values independent of map order, with no
numeric tolerance. Execution time is excluded. These inputs produced no reader
warnings. Dedicated cases exercise ambiguous ids, locale fallbacks, lazy reads,
budgets, corrupt members, malformed paths, design-only input and deterministic
saving. The TS reference eagerly reads most assets. The native reader validates
their bytes lazily. Neither the order of asset reads nor all malformed-input
diagnostics are assumed identical.

The initial differential found 348 mismatching editions. Enabling exact decimal
round trips prevented adjacent binary64 values in dimensions. Inspecting all
lines in a verse fence preserved the paired metre used by Alf Layla. Both have
regression tests. No host fixture changed.

The separate parser reference saw 140,865 blocks and 24,263,545 UTF-16 body
units in these chapters. It calls the public front matter and chapter-option
resolvers before parsing each chapter. Matching project settings alone establishes
no block, page or export parity.
