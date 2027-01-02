# postext's Rust engine

A Cargo workspace beside the pnpm one. Most of the low-level crates
have no third-party dependencies. `shaping` uses `rustybuzz` and
`ttf-parser`. The measurer and native engine share `unicode-script`
with the shaper. The WASM and Node packages use `wuff` for WOFF2 and
the Node package uses `rayon` to process chapters and lookup tables in
parallel. See the [dependency inventory](migration/AUDIT.md) and
`cargo tree -p postext-engine` for the full book engine.

| Crate | What it is |
|---|---|
| `crates/shaping` | OpenType text shaping, glyph metrics, outlines, and COLR painting over `rustybuzz` and `ttf-parser` |
| `crates/measure` | Unified text measurement, Arabic marks, glyph fallback, CJK horizontal/vertical composer, and rich/RTL paragraph breaking |
| `crates/parse` | Enriched-Markdown block/inline parser and exact UTF-16 source mapper |
| `crates/layout` | Pagination, column-balancing, pass-finish geometry, and compact VDT codec kernels |
| `crates/linebreak` | Knuth–Plass line breaking (`packages/postext/src/knuthPlass`), with the two-pass looseness of #780 |
| `crates/hyphen` | TeX/Liang hyphenation: compact flat CSR trie over UTF-16 words |
| `crates/wordseg` | Southeast Asian word segmentation (Thai, Lao, Khmer, Myanmar): flat CSR trie and DP breaker |
| `crates/bidi` | Unicode 18 UAX #9 bidirectional algorithm |
| `crates/kashida` | Arabic kashida pattern engine (`naskh`, `simple`, `nastaliq`) |
| `crates/colorlut` | Tetrahedral 3D RGB LUT separation (CMYK) and soft-proofing (sRGB) |
| `crates/compress` | Zero-dependency DEFLATE (RFC 1951), zlib (RFC 1950), and PKZIP codec |
| `crates/diagrams` | Mermaid, DOT and D2 diagrams: readers, themes, graph layout and SVG drawing. Only the independent engine uses it |
| `crates/engine` | The native book engine: projects, layout, edits, findings and publications in process ([guide](crates/engine/README.md)) |
| `crates/session` | Sessions of that engine for C, Python, Node and WebAssembly ([guide](crates/session/README.md)) |
| `crates/core_maths` | Std-backed `CoreFloat` shim keeping `libm` out of the legacy `postext-wasm` kernel. The independent engine uses `pxfm` for [lettering](migration/DECISIONS.md#241--preserve-side-selection-at-a-sampled-vertex-2605-2587). |
| `crates/wasm` | The unified WebAssembly module (`postext-wasm`): a C ABI over linear memory (no binding generator) plus `wuff` WOFF2 decoding |
| `crates/native` | Native Node N-API addon (`postext-native`) with Rayon chapter & batch parallelism and transparent WASM fallback |
| `tools/package-sdk` | Stages the public Rust package with the workspace crates that it needs |
| `bench` | Replays corpora recorded from real books against the Rust engine, natively |

## Toolchain

```sh
brew install rustup binaryen
```

`rust-toolchain.toml` pins the compiler (1.99.0, with the wasm32 target, clippy and rustfmt); rustup installs it on the first `cargo` call in this directory. The module is built with binaryen 133 (`wasm-opt --version`). The build is reproducible: CI's WebAssembly job rebuilds `packages/postext/src/knuthPlass/wasm/bytes.generated.ts` with the same versions and fails when the bytes differ, and a test of the engine fails when the Rust sources changed without a rebuild (`scripts/sourcesHash.mjs`, #1463). After any change here:

```sh
node rust/scripts/build-wasm.mjs
```

## Build and test

```sh
cargo test                       # unit tests
cargo build --release --target wasm32-unknown-unknown -p postext-wasm
wasm-opt -O3 target/wasm32-unknown-unknown/release/postext_wasm.wasm -o target/postext_wasm.opt.wasm
```

## Benchmarks

Every change is judged on real books. Record a corpus with the CLI's benchmark, which also prints the time, the memory and the VDT hash of a whole-book layout:

```sh
cd packages/postext-cli
bun scripts/bench-layout.ts --runs 3 <book>                    # time, RSS, VDT hash
bun scripts/bench-layout.ts --runs 3 --stages <book>           # and where the time went, stage by stage
```

The [Layout timing workflow](../.github/workflows/layout-timing.yml)
compares base and head on the same runner, alternating their order.
Compare the difference with the spread across rounds. `--stages`
reports only observable stages. In 2.x the command reports the bundle
stages and combines Rust composition with the remaining host time.
For the native executable, see [the command measurements](migration/BENCHMARKS.md#native-command-on-a-56-page-book).

The line-break corpus (`--kp-dump`), the 1.x TypeScript breaker
(`--ts-kp`), `pass-trace.ts` and `rust/bench/shorter.mjs` use hooks
in the checkout reference. They cannot observe Rust's internal calls.
Run these commands from the repository root with a book that exercises
justification. A book with no calls contributes no rows. The trace
records one hash per placement pass. `--full` adds each block and line.

```sh
out=$(mktemp -d)
book="$PWD/apps/web/public/presets/don-quijote"
pnpm --dir packages/postext run build:reference
(
  cd packages/postext-cli
  pnpm exec bun scripts/bench-layout.ts --runs 1 --kp-dump "$out/kp.jsonl" "$book"
  pnpm exec bun scripts/pass-trace.ts --out "$out/a.trace" "$book"
  pnpm exec bun scripts/pass-trace.ts --ts-kp --out "$out/b.trace" "$book"
)
diff "$out/a.trace" "$out/b.trace"
pnpm --dir packages/postext run build:native
node packages/postext/scripts/engine-package.mjs --verify
```

Replay the saved arrays from the repository root.

```sh
(cd rust && cargo run --release -p postext-bench -- "$out/kp.jsonl")                       # native Rust
(cd rust && cargo run --release -p postext-bench -- --rounds 20 "$out/kp.jsonl")           # the engine's search alone, repeated
packages/postext-cli/node_modules/.bin/bun rust/bench/replay.mjs --embedded "$out/kp.jsonl"      # TS vs WASM, same process
```

`--rounds` is the one to put under a profiler or an instruction counter (`/usr/bin/time -l` on macOS, `perf stat` on Linux): instructions do not move with the machine's load, where times do. The count with `--rounds 0` is what loading the corpus takes.

### Strict paragraph replay

Run the following from the repository root after installing the
workspace. `--embedded` loads the exact WASM shipped in the TypeScript
package. Without that flag the benchmark reads the optimized file built
above. `--addon` additionally requires the native module. Supply its
location through `POSTEXT_NATIVE_PATH` when it is outside the package.

```sh
out=$(mktemp -d)
bun=packages/postext-cli/node_modules/.bin/bun
"$bun" rust/bench/controls.mjs > "$out/controls.jsonl"
"$bun" rust/bench/replay.mjs --require --embedded "$out/controls.jsonl"
(cd rust && cargo build --locked --release -p postext-bench)
PATH="" rust/target/release/postext-bench --require "$out/controls.jsonl"
```

For Node, first compile the unbundled reference. The regular package
build bundles internal modules. The benchmark loads the TypeScript
reference and production WASM adapter separately from the same tree.

```sh
pnpm --dir packages/postext exec tsc --project tsconfig.build.json \
  --outDir "$PWD/rust/target/replay" --declaration false --declarationMap false
node rust/bench/replay.mjs --embedded --require "$out/controls.jsonl"
```

Both runners fail `--require` when a production path differs from
the recording. They report the older single search independently.
A recorded space carries its break cost in the penalty slot. Old
ordinary records remain readable. Record older runs again if they
omitted space costs or required rules. When stacks are active the
dump includes original box text as well as the edge ids used by
Rust. Keep recordings of unpublished material local.
See the [25-book checks](migration/CONFORMANCE.md#replaying-actual-paragraph-rules-2547).

## The search's short cut for loose lines

Most of what a natural search evaluates are lines far too short for their measure (84 % of the evaluations on a novel): every active node gives one at each break until its line fills up, and each costs more than any setting without one. `Search::run` (`crates/linebreak/src/dp.rs`) does not price them where the paragraph allows it (every line after the first of one width, no tracking, no hyphenation zone, no stacks): a loose line still leaves its node, at an infinite cost, so the nodes and their order are those of the full search, and the first loose line at a break ends that break. When a priced line costs as much as a loose one, or no priced setting ends the paragraph, the search is run again in full, so the breaks are the same in every case (`short_cut_tests.rs` compares the two on generated paragraphs; the corpora compare them on books). `--rounds` prints how many searches took the short cut and how many gave it up. The TypeScript breaker, the fallback where WebAssembly is missing, searches in full.

Corpora of private books stay outside the repository.
