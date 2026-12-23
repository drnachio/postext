# Native engine measurement protocol

Compare only rows with the same input, fonts, configuration, work, backend and
correctness checks. Times below are wall milliseconds unless marked otherwise.
A host using the N-API accelerator still runs TypeScript. At the reference revision
there is no standalone Rust application path to benchmark.

## Reproduce the reference

Use the engine and packages at 658012a7a (1.149.1) with the harness in this directory.
Start from the root with a clean build and an idle machine. Build the locked packages
first. Keep the 1.149.1 runtime next to the harness if comparing to later results.

```sh
pnpm install --frozen-lockfile
pnpm turbo run build --filter='postext-cli...'
node rust/scripts/build-native.mjs
sh rust/migration/measure-host.sh /tmp/postext-host-results
python3 rust/migration/report.py rust/migration/baseline
```

The runner creates a new directory. No test writes a golden. The report fails when
matching backends disagree on the captured fingerprints, glyph vectors or page counts.
Use the full check suites for fields outside those fingerprints.

**Reference machine** — Apple M4, arm64, ten logical CPUs, 32 GiB RAM, macOS 27.2.1
(26B131), Rust 1.99.0 (b940084d7), binaryen 133, pnpm 12.4.1, Node 24.22.1 and the
CLI workspace's Bun 1.4.5. One requested addon thread. Each row runs in a fresh
process, sequentially. The workstation is shared. These exploratory observations do
not establish a service level. The checked-in module is 1,266,301 bytes, 526,633
raw-DEFLATE bytes before base64. The local release addon was 2,137,352 bytes
(the local toolchain warned that the final symbol stripping step failed). The entire
built postext dist directory was 10,328,760 bytes, including declarations and assets.

**Fixed edit workload** — [host.mjs](host.mjs) generates a single source with two
short paragraphs per page, forced page breaks, one column, no hyphenation, the CLI's
EB Garamond 400 and Open Sans 600. A synthetic workload isolates a fixed three-byte
replacement at 75% of the book. The input strings are prepared outside timing.
The first build creates a persistent cache and records tapes. Each of 101 operations
alternates One/Two, then hits the edited page and constructs its display list.
A full rebuild verifies the final state. The fingerprint covers text, page and column,
source range, line rectangle, baseline to 0.01 px and hyphen flag. A content face miss
fails. The two generic 100px font-detection probes are recorded separately.

Initialization includes module imports, backend activation and registering in-memory
fonts. Full includes the VDT. The synchronous host does not expose a finished first
page sooner. Parse is a separate, warm public parser call. Encoding PVDT measures
serialization, not tree construction. HTML is the public HTML writer. RSS is sampled
just after layout. Peak is process.resourceUsage().maxRSS in KiB before the final
verification build, including transfer, output and edits. The runtime has no portable
exact allocation counter for both the JS heap and native allocations. Those cells are
unmeasured. Do not substitute heap size or GC events for allocation counts.

**Boundary** — [boundary.mjs](boundary.mjs) opens the two-chapter
[Lantern](../../docs/examples/open-bundle/lantern.postext) from memory 101 times.
It also records 101 batches each of 10,000 scalar coverage queries and 100 shaped
runs, with full glyph-vector return. Times are per operation, including the actual
kernel work. They bound the cost of the bridge rather than isolating it by subtraction.

**Public books** — [showcase.ts](showcase.ts) uses the offline CLI path, resolving
fonts and opening the project separately. Its startup sample begins before the
canvas environment is installed, after the static imports. One cold and three
cache-reusing layouts per book with the same VDT hash. These real workloads include
multi-column content, images, tables, notes, references, maths, RTL and vertical
text. Keep all runs and avoid reporting tail percentiles for four samples.

**Statistics** — Nearest rank over all observations, including the first. p99 of
101 samples is the second largest observation. Do not infer the p99 of end-to-end
input response from marginal percentiles for different stages. Compare warm fraction,
recomposed blocks, allocation volume and output fidelity as well as time. For a late
or failed operation, preserve the error and input rather than discarding an outlier.

## Observations on 2026-12-19

Measured at 1.149.1, with other development work on the same machine. Each pair
agreed on the captured fingerprints, both before and after the edit. The two
host rows include the same JavaScript orchestration. "Addon" means a native
accelerator loaded in Node. The numbers are milliseconds.

| Pages | Node accelerator | Full, one run | Edit p50 | Edit p95 | Edit p99 | Hit p50 | Peak KiB |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | WASM | 92.69 | 17.20 | 39.80 | 51.26 | 0.354 | 458256 |
| 100 | Addon | 114.09 | 23.79 | 64.12 | 101.22 | 0.382 | 400336 |
| 500 | WASM | 457.37 | 127.83 | 454.96 | 602.80 | 12.28 | 575056 |
| 500 | Addon | 218.54 | 155.13 | 446.82 | 519.01 | 12.39 | 539712 |
| 1000 | WASM | 647.11 | 363.04 | 507.75 | 579.12 | 43.32 | 743200 |
| 1000 | Addon | 499.23 | 350.83 | 489.70 | 536.63 | 36.67 | 690960 |
| 5000 | WASM | 3585.38 | 3596.49 | 5671.10 | 6296.66 | 1606.76 | 3069488 |
| 5000 | Addon | 1090.60 | 1536.82 | 1968.38 | 2918.96 | 642.02 | 3322896 |

At every tested size the host's median edit exceeded the 16 ms hypothesis.
At 5,000 pages even the first hit on a newly built result scales poorly. A
standalone query benchmark should record that first hit separately from a
repeated hit. Precomputing the index inside composition should also count in
the edit measurement.

| Offline CLI book | Pages | Cold WASM | Cold addon | Shared VDT hash |
| --- | ---: | ---: | ---: | --- |
| Don Quijote | 142 | 308.40 | 268.43 | 0ec32ef282b3b73c |
| Paradise Lost | 402 | 781.28 | 736.17 | 766c54399437e9c8 |
| OpenStax Física | 122 | 1292.45 | 1042.43 | b3e810e31327d7c4 |
| Alf Layla | 2700 | 3738.34 | 3279.92 | dc803d2bdc18e61b |
| Kokoro | 344 | 288.40 | 270.34 | 2533a356c5b074b9 |
| Hongloumeng | 2030 | 429.60 | 401.73 | 6f3d012fcabee463 |

At the boundary the median per-call glyph-vector round trip cost 5.483 µs
with WASM and 4.081 µs with the addon. Opening The Lantern took 0.279 ms
and 0.250 ms at the median. See [the raw observations](baseline/) for every
sample, module startup, RSS, parse, PVDT encoding, export, preflight count
and transfer size. The high spread and single cold samples preclude ranking
the two accelerators on these results alone.

## Structured reader observation

The [reader comparison](CONFORMANCE.md) also emits an `elapsed` field per
chapter. These observations use the 3,479 chapters of different sizes in
corpus order, one sample per chapter. The percentiles describe that mix
of inputs. They do not predict repeated edits of one paragraph.

| Read path | p50 ms | p95 ms | p99 ms | Total ms |
| --- | ---: | ---: | ---: | ---: |
| 1.149.1 host, WASM kernels | 0.14029 | 1.01275 | 2.13600 | 1,027.29 |
| In-process release reader | 0.08325 | 1.05412 | 14.72283 | 2,136.01 |

The Rust run on this shared M4 overlapped sustained unrelated video encoding.
The host timer also excludes front matter and chapter-option resolution. The
native timer includes metadata parsing, conditional projection and persistent
block construction. Both exclude JSONL output. These are descriptive readings
only. A lower median and substantially higher tail warrant an interleaved
comparison with identical boundaries on a quiet machine before attributing
any change to the migration.

## Native revision 66a8dfb21

[Raw samples](results/66a8dfb21/) use the same machine, input generator,
two faces, configuration, edit position, 101 replacements and reference
projections as the original fixed workload. The standalone child runs with
an empty PATH. It verifies clean recomposition after the last edit. The
measurement driver hashes each line and requires both original host
fingerprints at both points in time. A runtime or folder is never selected
as a fallback. Run from the repository root with a new output directory.

```sh
(cd rust && cargo build --release --locked -p postext-engine --example native_bench)
python3 rust/migration/measure-native.py /tmp/postext-native-results
python3 rust/migration/report.py /tmp/postext-native-results
```

All times in this table are milliseconds. The first page time starts at
composition and measures the first provisional page callback. Full includes
the complete page tree, source index and immutable result. Assembly starts
after flow decisions and ends at the completed snapshot. Each of these
three durations is a single sample. The edit is a direct range replacement
and returns a revision with damage. The old host accepts a new full source
string. Independent preview and position-to-fragment lookups run after
each timed edit. They are reported separately in the raw files. The latter
lookup has a different contract from a point hit.

| Pages | First page | Full | Assembly | Edit p50 | Edit p95 | Edit p99 | Reused pages |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 2.027 | 3.193 | 1.212 | 0.010917 | 0.013708 | 0.017125 | 99 |
| 500 | 10.424 | 16.489 | 6.091 | 0.005208 | 0.006334 | 0.041583 | 499 |
| 1,000 | 19.475 | 28.749 | 9.310 | 0.005583 | 0.005792 | 0.007792 | 999 |
| 5,000 | 133.412 | 225.036 | 91.700 | 0.012083 | 0.013667 | 0.038792 | 4,999 |

The standalone benchmark executable was 3,627,280 bytes. Only this
benchmark installs an instrumented system allocator. It counts allocation
requests and requested bytes including the new size on reallocation.
It neither estimates live bytes nor accounts for the operating system's
allocator overhead. The parent samples RSS with ps after layout and edits.
Peak includes generation of a second snapshot for verification and is
therefore measured over a wider interval than the host peak.

| Pages | RSS after layout, bytes | Peak KiB | Full requests | Full requested bytes | Median edit requests | Median edit bytes |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 8372224 | 10448 | 17345 | 3977599 | 135 | 18613 |
| 500 | 15204352 | 24144 | 85344 | 18793087 | 161 | 21780 |
| 1,000 | 23855104 | 40896 | 170332 | 37345047 | 168 | 23261 |
| 5,000 | 95404032 | 173328 | 849752 | 187945255 | 197 | 23521 |

Each edit read and measured one paragraph. These measurements support the
4 ms hypothesis for a very short repeating edit in isolation. They do not
establish tail latency with new vocabulary, layout dependencies, a graphic
backend, or concurrent jobs. Machine load varied during the original and
native runs. This is a feasibility test, not a speedup factor or an
end-to-end input latency estimate.

## Publication baseline before the Rust writers

The [command measurements](baseline/publication.json) start one Bun
1.4.5 process per output on the same M4. They include startup, offline
loading and writing from the checked-in two-chapter *The Lantern* project
with its own WOFF2 fonts, figure and table. Each format ran seven times in
rotation. Only medians are appropriate at this sample size. Per-command
stage timings, main-file bytes, warning counts and process peak RSS are
in the raw file. Sidecar files are excluded from output length.

```sh
python3 rust/migration/publication.py /tmp/postext-current-exports
POSTEXT_ENGINE=wasm node rust/migration/scorm-host.mjs > /tmp/scorm-wasm.json
POSTEXT_ENGINE=native node rust/migration/scorm-host.mjs > /tmp/scorm-addon.json
```

| Command output | Median elapsed ms |
| --- | ---: |
| Page 1 PNG, JPEG, WebP | 233.45 / 211.60 / 246.65 |
| HTML | 211.13 |
| PDF | 302.95 |
| EPUB fixed, reflowable | 253.62 / 250.45 |
| DOCX semantic, formatted, facsimile | 176.63 / 230.44 / 273.34 |
| IDML | 225.59 |
| JATS, BITS | 160.93 / 162.87 |
| BRF, PEF | 163.76 / 162.58 |

The original image command writes a PNG for an unrecognized extension
including .svg. File signature checks prevent counting that as full-page
SVG. The original book triggers a warning for IDML SVG compatibility,
a missing alternative for the BITS illustration, and three JATS findings
including missing journal metadata. Conformance measurements require
separate books with the required metadata.

SCORM has a library API. The [WASM host](baseline/scorm-wasm.json)
and [addon host](baseline/scorm-native.json) used Node v24.22.1 and
101 exports from retained documents with two exercise types. Each
cell lists p50 / p95 / p99 in ms, using nearest rank. No CLI startup,
layout or disk I/O is included.

| SCORM | WASM host | Addon host |
| --- | ---: | ---: |
| 1.2 fixed | 2.269 / 2.475 / 4.058 | 2.041 / 2.241 / 2.849 |
| 1.2 reflowable | 3.386 / 3.750 / 4.415 | 3.163 / 3.618 / 4.230 |
| 2004 fixed | 2.637 / 2.842 / 2.905 | 2.349 / 2.627 / 3.610 |
| 2004 reflowable | 3.768 / 4.219 / 5.207 | 3.464 / 3.893 / 4.212 |

## Markers and note bands

The 24 inputs include citations at explicit breaks, paragraph splits,
a long note, numbering feedback, emphasis, scripts and separator styles.
The host benchmark invokes `buildDocument` with pre-registered faces.
The Rust test invokes `Engine::compose` with a pre-opened document.
These both include Markdown parsing and full layout. The initial Rust
version also rebuilds language tables and resolves styles in every new
session. Neither includes creation of the application font library.
There are five unrecorded warm-ups and 101 timed calls per case.
These are warm-process measurements, not cold CLI or editor keystrokes.

```sh
for kind in wasm native
do
  POSTEXT_ENGINE="$kind" node rust/migration/layout-host.mjs --notes-bench > "times-$kind.json"
done
cargo build --manifest-path rust/Cargo.toml --release --locked -p postext-engine --example note_probe
rust/target/release/examples/note_probe --bench < notes-wasm.ndjson 2> timings.log
```

All times in this table are p50 / p95 / p99 in milliseconds on the
reference M4. Full series of case summaries in
[host WASM](baseline/notes-wasm.json), [host addon](baseline/notes-native.json)
and [initial Rust](results/notes/initial.json). A shorter tail in one
sample does not establish a general latency bound.

| Case | 1.149.1 WASM | 1.149.1 addon | Initial Rust |
| --- | --- | --- | --- |
| One note | 0.305 / 0.957 / 1.499 | 0.291 / 0.873 / 1.212 | 0.603 / 0.718 / 0.778 |
| Renumber | 0.266 / 0.378 / 3.948 | 0.232 / 0.462 / 3.586 | 0.728 / 0.940 / 1.310 |
| Long note | 0.219 / 0.303 / 0.426 | 0.214 / 0.290 / 0.315 | 0.720 / 0.845 / 0.926 |
| Split paragraph | 0.281 / 0.421 / 0.563 | 0.275 / 0.372 / 0.494 | 0.810 / 1.170 / 1.572 |

### Repeatability across session lifetimes

The revised `--bench` reports three distinct operations. `newDocument`
constructs another in-memory Markdown document from the same raw settings
and composes it. `newSession` opens a session on the existing document.
`retained` composes again in the existing session. Every mode parses and
composes the complete source. These runs do not time the edit fast path.
Warm-up checks compare complete pages against a clean result. The public
host records are verified outside the timed interval.

[Before sharing](results/notes/before.json) and
[after sharing](results/notes/after.json) were recorded with identical
bench code. All 209 projected records still match. Each value below is
p50 / p95 / p99 in ms, with 101 measurements in the same process after
five warm-ups. A retained session was already reusing its dictionaries.
For very small inputs creating a document from scratch still costs more
than the warm host call in some samples.

| Operation | Before | After |
| --- | --- | --- |
| One note, new document | 0.706 / 1.368 / 1.754 | 0.331 / 0.500 / 0.615 |
| One note, new session | 0.613 / 0.662 / 0.754 | 0.094 / 0.101 / 0.138 |
| One note, retained | 0.021 / 0.022 / 0.022 | 0.024 / 0.024 / 0.024 |
| Split paragraph, new session | 0.724 / 0.775 / 0.827 | 0.197 / 0.202 / 0.219 |
| Split paragraph, retained | 0.120 / 0.121 / 0.124 | 0.120 / 0.123 / 0.127 |

## ICC transforms

The release probe consumes the unchanged NDJSON stream documented in
[Conformance](CONFORMANCE.md#icc-and-image-separation). Each timing is
the p50, p95 and p99 wall time of 101 iterations after five warm-ups
on the reference M4. The buffers already reside in memory. Parsing
includes validation and initialization of the transforms. The other
two columns of work reuse the transforms for 106 device values or 106
sRGB separations with a paper proof. The Rust LUT stages retain views
into the input instead of expanding sampled tables into doubles.

```sh
for e in wasm native
do
  POSTEXT_ENGINE="$e" node rust/migration/color-host.mjs --bench > "icc-host-$e.json"
done
cargo run --manifest-path rust/Cargo.toml --release --locked -p postext-engine \
  --features press-profiles --example color_probe -- --bench < color-wasm.ndjson > icc-rust.json
```

| FOGRA39, milliseconds | 1.149.1 WASM host | 1.149.1 addon host | Rust |
| --- | --- | --- | --- |
| Read profile | 0.871 / 0.943 / 1.020 | 0.807 / 0.867 / 1.137 | 0.017 / 0.017 / 0.018 |
| Device to XYZ | 0.047 / 0.064 / 0.109 | 0.047 / 0.064 / 0.105 | 0.010 / 0.011 / 0.014 |
| Separate and proof | 0.075 / 0.116 / 0.155 | 0.076 / 0.122 / 0.179 | 0.031 / 0.034 / 0.037 |

The two host choices still run the JavaScript profile policy. These
are component timings, independent of file I/O and PDF generation.
All profiles are in [host WASM](baseline/color-wasm.json),
[host addon](baseline/color-native.json) and
[native Rust](results/color/native.json).

## Preflight on retained pages

Run the preflight differential in [CONFORMANCE](CONFORMANCE.md) first.
Use `--preflight-bench` in place of `--preflight` in both Node calls.
Run `target/release/examples/preflight_probe --bench < /tmp/press-wasm`
from this workspace. The same M4 host, five warmups, 101 observations,
p50 / p95 / p99 below in **microseconds**. Raw files use milliseconds.

| Check | 1.149.1 WASM host | 1.149.1 addon host | Rust |
| --- | --- | --- | --- |
| Simple page | 62.67 / 108.13 / 304.54 | 55.92 / 106.04 / 136.33 | 0.63 / 0.67 / 2.75 |
| Two placements, five findings | 77.67 / 92.00 / 98.63 | 78.71 / 88.79 / 99.75 | 0.88 / 0.92 / 0.96 |
| FOGRA39, restricted plates | 275.04 / 359.83 / 422.00 | 266.42 / 406.29 / 481.58 | 80.17 / 90.17 / 90.42 |
| 100 pages, 102 findings | 271.21 / 730.42 / 802.96 | 273.04 / 360.17 / 483.04 | 38.21 / 40.29 / 40.38 |

All three runs reuse existing page geometry and any supplied transform.
File dimensions are supplied by the same in-memory callback. The native
call also returns measured placements. The Rust style sheet retains the
ink table between checks. Both previous hosts execute JavaScript policy.
These results exclude opening, composing, ICC loading and serialization.
See [WASM host](baseline/preflight-wasm.json), [addon host](baseline/preflight-native.json)
and [Rust](results/preflight/native.json).

## Reading formats on retained pages

Use the reference packages built at 1.149.1 with the same fonts and
four-page bundle. Each row gives p50 / p95 / p99 in milliseconds for
101 exports after five warmups. These are warm writer timings on the
reference Mac above. They exclude loading, composition and disk I/O.
Output sizes exclude fonts and a cover in this fixture.

| Output | 1.x JS + WASM | 1.x JS + addon | Native Rust | 1.x / Rust bytes |
| --- | ---: | ---: | ---: | ---: |
| Fixed HTML | .181 / .425 / 1.116 | .181 / .310 / .815 | .385 / .447 / .617 | 19,514 / 85,412 |
| Reflowable HTML | — | — | .0074 / .0075 / .0076 | — / 3,567 |
| Reflowable EPUB | .716 / 1.031 / 1.114 | .721 / 1.168 / 1.360 | .099 / .108 / .153 | 6,845 / 4,227 |
| Fixed EPUB | 1.010 / 1.311 / 1.413 | .948 / 1.212 / 1.380 | 3.668 / 4.051 / 4.326 | 7,430 / 45,897 |

The fixed targets do different work. Rust emits vector glyph outlines
and a second reading layer. The host writes styled spans. HTML shares
path definitions across pages. Each EPUB image is self-contained.
The speed and size cost of the fixed writer is a regression to track.
The 1.x setup reports fallback measurements for generic CSS font
probes. No CSS font probe occurs inside the timed Rust loop.

```sh
POSTEXT_ENGINE=wasm node rust/migration/reader-host.mjs /tmp/reader-js --bundle
POSTEXT_ENGINE=native node rust/migration/reader-host.mjs /tmp/reader-addon --bundle
(cd rust && cargo run --locked --release -p postext-engine --example reader_probe -- /tmp/reader-rust --bench)
```

Raw samples are summarized in [WASM](baseline/reader-bundle-wasm.json),
[addon](baseline/reader-bundle-native.json) and
[Rust](results/reader/native.json). The original separate-document
runs [WASM](baseline/reader-wasm.json) and [addon](baseline/reader-native.json)
reset numbering in each chapter. They emit three pages. Keep them
separate from the bundle with the recto opening and its blank verso.

## Exercises before native expansion

`POSTEXT_ENGINE=wasm node rust/migration/exercises-host.mjs` and
`POSTEXT_ENGINE=native node rust/migration/exercises-host.mjs` capture
the [same 19 cases](baseline/exercises.json) from 1.149.1. Records,
answer-key policy, digital settings and points matched in both hosts.
After five warmups, 101 full builds rotating through the first four
inputs, including exercise-data extraction, gave p50 / p95 / p99 of
8.594 / 77.452 / 126.615 ms on the WASM host and
8.400 / 77.926 / 89.561 ms on the addon host. Concurrent unrelated
video work saturated the reference machine. These samples are retained
for reproducibility and cannot support an isolated speedup claim.

Use `POSTEXT_ENGINE=wasm node rust/migration/scorm-host.mjs /tmp/host-course`
to capture the four packages and source exercise data without changing
the timed runs. Without the folder argument the script reproduces the
original 101-iteration SCORM workload.

### EPUB working set across book sizes

The release example at `bd4487920` assembled a list of the raw members
before deflating. The next revision emits each member immediately and
retains its central directory entry. Reproduce in `rust/` with
`cargo build -p postext-engine --locked --release --example publication_bench`,
then `python3 migration/measure-publication.py /tmp/new-samples.json`.
The driver starts three independent processes per size and format with an
empty PATH. It reads RSS at each barrier and the process high-water mark
after completion. The allocation counts and total requested MiB cover
export from an existing view, including the output. Peak RSS includes
composition and the retained snapshot. The table shows medians except for
peak RSS, which is the maximum. All 24 pairs have matching byte counts
and CRC32. The executable grew from 3,935,792 to 3,935,888 bytes.

| Mode | Pages | Prior ms | Calls | Total MiB | Peak MiB | New ms | Calls | Total MiB | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fixed | 100 | 905.74 | 27784 | 121.91 | 13.72 | 619.14 | 27364 | 118.76 | 10.44 |
| Fixed | 500 | 7653.29 | 139516 | 604.22 | 40.52 | 4743.15 | 137494 | 587.93 | 22.97 |
| Fixed | 1000 | 16813.70 | 279176 | 1204.63 | 58.06 | 10295.58 | 275153 | 1171.88 | 37.58 |
| Fixed | 5000 | 74335.33 | 1408998 | 6039.96 | 196.47 | 68684.64 | 1388972 | 5870.51 | 125.52 |
| Flow | 100 | 1.15 | 1490 | 2.58 | 8.81 | 1.14 | 1473 | 2.55 | 8.66 |
| Flow | 500 | 9.02 | 6061 | 3.36 | 16.47 | 3.90 | 6044 | 3.22 | 16.34 |
| Flow | 1000 | 7.32 | 11788 | 4.38 | 25.89 | 6.21 | 11771 | 4.09 | 25.97 |
| Flow | 5000 | 219.63 | 57670 | 16.18 | 104.47 | 39.89 | 57653 | 14.72 | 102.92 |

[Before](results/reader/zip-before.json) and [after](results/reader/zip-after.json)
on the same Apple M4 with Rust 1.99.0. Concurrent video encoding caused
considerable timing noise. Three samples do not establish p95, p99 or
a throughput guarantee. At 5000 fixed pages the observed peak fell by
70.95 MiB (36%). Fixed pages still generate considerable temporary data
during vector export. Flowing pages reuse a chapter file and benefit less
from releasing individual members.

### Repeat after background encoding finished

The [same prior](results/reader/zip-repeat-before.json) and
[streaming](results/reader/zip-repeat-after.json) release executables
were run again without competing encoders. Sizes and CRC32 matched for
all 24 sample pairs. Allocation counts and cumulative bytes matched the
first run for each implementation. Resident memory varied substantially
with the machine's memory pressure. At 5000 fixed pages the repeat
observed 390.11 versus 160.38 MiB. The reduction in working set held in
both runs. The fixed-page times show no meaningful speedup.

| Mode | Pages | Prior median ms | New median ms | Prior peak MiB | New peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fixed | 100 | 84.91 | 92.01 | 13.31 | 10.02 |
| Fixed | 500 | 439.64 | 444.17 | 44.41 | 24.02 |
| Fixed | 1000 | 887.21 | 889.94 | 79.97 | 38.81 |
| Fixed | 5000 | 4638.39 | 4640.49 | 390.11 | 160.38 |
| Flow | 100 | 0.48 | 0.48 | 8.55 | 8.38 |
| Flow | 500 | 1.70 | 1.73 | 15.88 | 15.81 |
| Flow | 1000 | 2.99 | 3.06 | 25.14 | 25.19 |
| Flow | 5000 | 15.10 | 14.92 | 102.78 | 103.03 |

## Native assessments, counters and full style resolution

Same machine after background encoding finished, against `0ae883309`.
Reproduce with `exercises-host.mjs` and `numerals-host.mjs` for both
values of `POSTEXT_ENGINE`, then run `cargo run --locked --release
-p postext-engine --example assessment_bench` under `rust/`.
Reference data for the grid comes from `grid-host.mjs` fed the chapter
projection in [CONFORMANCE](CONFORMANCE.md). The reference host only
computes the character grid. The native grid timing includes resolving
all styles and merging the entire configuration, so these two timings
cannot be compared. Settings are retained within a document session.

[101 timed samples](results/assessment/timings.json) per row. Times are
p50 / p95 / p99 in milliseconds. Assessment builds rotate through the
first four sentinels, including authoring-to-reader projection. Series
timings cover the complete 39-series matrix. Native allocation counts
include the new size on realloc and exclude embedded fonts on setup.

| Workload | TS with WASM kernels | TS with addon | In-process Rust | Rust p50 allocations | Requested bytes |
| --- | --- | --- | --- | ---: | ---: |
| Assessment | 0.567 / 0.964 / 2.072 | 0.572 / 0.963 / 1.998 | 0.266 / 0.308 / 0.333 | 8442 | 1103420 |
| Numbers | 0.198 / 0.267 / 0.312 | 0.197 / 0.343 / 0.619 | 0.199 / 0.204 / 0.209 | 5094 | 106523 |
| Resolve 127 complete configurations | — | — | 20.423 / 20.790 / 21.043 | 938570 | 87293426 |

The samples do not cover drawn grids, interactive latency or LMS startup.
Configuration materialization is a significant remaining source of
allocations for short-lived sessions.

### Native course publishing

On the same M4 host, the [Rust samples](results/course/samples.json) and
the two original [WASM](baseline/scorm-wasm.json) and [addon](baseline/scorm-native.json)
samples cover 101 calls per variant. Each call exports the same two short
chapters, with embedded text controls, one question apiece and a 60 percent
passing score. Times are p50 / p95 / p99 in ms, nearest rank, with the
first sample retained. The [validation notes](CONFORMANCE.md#course-packages)
explain the independent-document versus book difference.

| SCORM | TS with WASM kernels | TS with addon | In-process Rust | Rust bytes out | Median requests / requested bytes |
| --- | --- | --- | --- | ---: | ---: |
| 1.2 fixed | 2.269 / 2.475 / 4.058 | 2.041 / 2.241 / 2.849 | 1.892 / 2.236 / 2.814 | 52,760 | 1,392 / 4,277,919 |
| 1.2 reflowable | 3.386 / 3.750 / 4.415 | 3.163 / 3.618 / 4.230 | 0.175 / 0.210 / 0.278 | 30,220 | 937 / 2,627,415 |
| 2004 fixed | 2.637 / 2.842 / 2.905 | 2.349 / 2.627 / 3.610 | 1.905 / 2.146 / 2.626 | 60,689 | 1,404 / 4,207,675 |
| 2004 reflowable | 3.769 / 4.219 / 5.207 | 3.464 / 3.893 / 4.212 | 0.182 / 0.209 / 0.253 | 38,150 | 950 / 2,656,013 |

The Rust process reached 10,174,464 bytes maximum RSS. It caches up to four
static ZIP prefixes, one per schema set and interactivity setting. The first
fixed calls took 6.08 and 5.30 ms including compression of those assets.
No user content enters the cache. Original fixed archives measured 31,962
and 40,031 bytes respectively. Native archives include independent SVG
outlines, which increase size in exchange for preserving the selected
shapes without depending on fonts installed in the player. This test
excludes composition, DOM startup and an actual LMS. Reproduce with
`cargo run --locked --release -p postext-engine --features course --example course_probe`
from `rust/`, with no output path.

### Rust client before in-process integration

The [old client samples](baseline/sdk-host.json) time
`client.html(bundle_bytes).bytes()` in an optimized 1.149.1 build
with default features disabled. `POSTEXT_BIN` selects the release
sources run by the CLI workspace's Bun 1.4.5 on this M4. The client
has offline mode on. The 101 calls on the Lantern ZIP returned
1,120,763 bytes each. Wall p50 / p95 / p99 was 227.867 / 411.961 /
454.136 ms, including the process, temporary files, composition,
font work and fixed HTML generation. A different Bun build or a
compiled release executable can have a different startup cost. The
measurement includes contention from local builds. Preserve these
samples even when publishing a separate quiet run.

To reproduce from the 1.149.1 checkout, put
[the timing program](sdk-host.rs) in `packages/postext-rust/examples/`.
Run `cargo run --release --no-default-features --example sdk-host -- /absolute/path/to/lantern.postext`
in that package with an explicit matching `POSTEXT_BIN`. Running the old
client with an empty cache and no executable fails before the first
chapter can be typeset.

### Standalone SDK consumer

The [new samples](results/sdk/native.json) are 101 calls on the
same M4 and Lantern ZIP as the client baseline. A release binary
built against the extracted Cargo package, with no executable or temp
path available, clones the bytes, opens the project, composes it and
exports fixed HTML. The engine is reused, the document and the
composition session are new each time. The book provides its fonts.

| Stage | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| Input copy and open | 0.054 | 0.077 | 0.125 |
| Session setup and composition | 2.632 | 3.228 | 4.632 |
| Fixed HTML generation | 0.624 | 0.685 | 0.755 |
| Total native | 3.307 | 4.004 | 5.424 |
| Total 1.149.1 client with local CLI | 227.867 | 411.961 | 454.136 |

The first native run took 6.026 ms. The two implementations emit
different HTML. Native files are 198,815 bytes including SVG paths
and a text overlay. The original viewer embeds additional code and
fonts. Do not attribute the entire elapsed difference to the boundary
or assume viewer-equivalent functionality. [Reproduction](CONFORMANCE.md#standalone-rust-sdk)
includes the package check and independent consumer sources.

### Standalone command with no host on PATH

The [native command samples](results/commands/publication.json) are seven
fresh process executions per format on the same M4 machine and two-page
input as the [1.149.1 measurements](baseline/publication.json). Reproduce
from the repository root with a fresh results directory.

```sh
cargo build --manifest-path packages/postext-rust/Cargo.toml --release \
  --no-default-features --features cli --bin postext-native
native="$PWD/packages/postext-rust/target/release/postext-native"
python3 rust/migration/publication.py /tmp/native-cold --command "$native" \
  --cases page.svg page.png page.jpeg page.webp book.html fixed.epub flow.epub
```

| Output | Bun wall p50 ms | Rust wall p50 ms | Bun peak p50 MiB | Rust peak p50 MiB | Rust bytes |
|---|---:|---:|---:|---:|---:|
| SVG | unavailable | 11.52 | unavailable | 14.31 | 101282 |
| PNG | 233.45 | 20.14 | 127.05 | 21.98 | 175047 |
| JPEG | 211.60 | 29.68 | 130.73 | 25.80 | 135921 |
| WebP | 246.65 | 23.62 | 137.62 | 27.19 | 49968 |
| HTML | 211.13 | 11.88 | 125.59 | 14.70 | 201431 |
| Fixed EPUB | 253.62 | 18.26 | 148.73 | 14.89 | 56229 |
| Reflowable EPUB | 250.45 | 16.71 | 142.69 | 14.55 | 65651 |

The unstripped release executable occupied 14,232,416 bytes. These are
cold process measurements with warm filesystem caches. The CLI
implementations have different feature coverage, font packaging, raster
codecs and viewer assets. For instance the original image command writes
PNG for an SVG suffix. The results describe latency and memory for the
specified commands only. With seven runs the tail is too noisy to use as
a regression threshold. Full samples include read, first provisional page
relative to layout start, layout, encoder and total command time. Compare
again once viewer controls, font subsetting and all publication rules match.

[Command reports](baseline/commands.json) record another 108 independent
runs (36 inputs × 3) of the original CLI before porting its remaining
quality checks. The [first native run](results/commands/before-quality.json)
matched the two inventory cases, including font selection. Overall medians
were 205.538 ms and 11.307 ms. The latter initially omitted four check
fields. Their work must be included in any parity-based comparison.

### Callout and float baseline before placement changes

Use 1.149.1 with the measured faces of the CLI, 5 warm-ups and 101
compositions per case. The four `baseline/boxes-*.json` and
`baseline/floats-*.json` records report p50, p95 and p99 by input.
The median of the per-input medians was 0.385 ms for 23 callout
examples on the WASM host and 0.422 ms on the Node addon host. For
26 resource-placement cases the corresponding medians were 0.428
and 0.214 ms. The reference Mac was also encoding video. This run
documents the prior implementation. Repeat on a quiet machine before
drawing performance conclusions. The addon still uses JS orchestration.

```sh
for backend in wasm native
do
  for group in boxes floats
  do
    POSTEXT_ENGINE="$backend" node rust/migration/layout-host.mjs "--$group" > "$work/$group-$backend"
    POSTEXT_ENGINE="$backend" node rust/migration/layout-host.mjs "--$group-bench" > "$work/$group-$backend.json"
  done
done
cmp "$work/boxes-native" "$work/boxes-wasm"
cmp "$work/floats-native" "$work/floats-wasm"
(cd rust && cargo run --locked -p postext-engine --example float_probe < "$work/floats-wasm")
(cd rust && cargo run --locked -p postext-engine --example layout_probe < "$work/boxes-wasm")
```

Both original hosts emitted identical geometry. A first input draft
used the unsupported layout name `two-columns`. Replacing it with the
documented `double` preceded both official captures. The corresponding
pre-migration Rust run differed in all 23 callout documents (24 pages,
96 lines) and in 36 groups of float, block and line coordinates across
147 records. The projection deliberately distinguishes members of
`doc.blocks` from image floats, including footnote blocks only once.
### Native placement after the frame changes

Use the same inputs as above. The release probes now check the expected
projection and optionally measure the composition of a prepared document
with the same registered faces. The five warm-ups precede 101 samples.
Values below are the median across cases of the respective percentiles.
The allocator counts all requests including reallocations. Project loading,
font registration, projection and result destruction are outside the timer.

| Corpus | Native p50 ms | p95 ms | p99 ms | Requests p50 | Requested bytes p50 |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Callouts](results/placement/boxes.jsonl) | 0.100 | 0.107 | 0.112 | 1,511 | 592,095 |
| [Floats](results/placement/floats.jsonl) | 0.083 | 0.095 | 0.098 | 846 | 566,811 |

```sh
(cd rust && cargo run --locked --release -p postext-engine --example float_probe -- --bench < "$work/floats-wasm")
(cd rust && cargo run --locked --release -p postext-engine --example layout_probe -- --bench < "$work/boxes-wasm")
python3 rust/migration/command-diff.py "$work/native-checks.json" --command "$native"
python3 rust/migration/command-diff.py "$work/native-checks.json" --compare rust/migration/baseline/commands.json
```

The [native command results](results/commands/quality.json) now include
all the quality fields, 36 cases and three launches each with an empty
executable search path. The overall median was 5.494 ms versus 205.538
ms for the original command. These are command wall times, including
process launch. Hardware is unchanged but the native placement samples
were taken after the video encoder finished. Repeat side by side under
equivalent load for any release performance claim.
### Python command boundary before the session binding

The 1.149.1 Python command client exported The Lantern from memory
to fixed HTML 101 times through the same explicit offline Bun executable
as the original Cargo client. [Samples](baseline/python-host.json)
include staging, process startup, the complete command and the returned
1,120,763 bytes. They measure 245.609 / 305.089 / 356.128 ms for
p50 / p95 / p99. The first call is included. This is separate from
the [WASM](baseline/boundary-wasm.json) and
[Node](baseline/boundary-native.json) kernel and opening benchmarks.

```sh
PYTHONPATH=packages/postext-python/src POSTEXT_BIN="$absolute_cli" \
  python3 rust/migration/python-host.py > "$work/python-host.json"
```

### Retained sessions across the language boundary

[Raw samples](results/session) use the reference M4 and Node 24.22.1, the
same source, font digests, forced breaks, 101 alternating edits and both
reference fingerprints. Build the [protocol 1 artifacts](../crates/session/README.md)
and `pnpm --dir packages/postext build` first. Run each size in a fresh process.

```sh
mkdir "$work/sessions"
for n in 100 500 1000 5000; do
  for module in "$addon" "$wasm"; do
    node rust/migration/session-bench.mjs "$module" "$n" > "$work/sessions/session-$n-${module##*.}.json"
  done
done
PYTHONPATH=packages/postext-python/src python3 rust/migration/session-bench.py "$shared" > "$work/sessions/python.json"
```

| Binding | Pages | Init | Open | Full | Edit p50 / p95 / p99 | Preview p50 | Nearest caret p50 | Layout RSS MiB |
| --- | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| N-API | 100 | 1.805 | 0.575 | 1.942 | 0.0145 / 0.0191 / 0.0291 | 0.0099 | 0.0050 | 59.1 |
| WASM | 100 | 5.919 | 3.895 | 22.417 | 0.0378 / 0.0593 / 0.2412 | 0.0265 | 0.0122 | 118.3 |
| N-API | 500 | 1.802 | 0.574 | 9.056 | 0.0146 / 0.0192 / 0.0235 | 0.0098 | 0.0047 | 66.5 |
| WASM | 500 | 5.715 | 3.925 | 48.221 | 0.0240 / 0.0300 / 0.1584 | 0.0159 | 0.0076 | 140.0 |
| N-API | 1,000 | 1.756 | 0.587 | 17.885 | 0.0148 / 0.0192 / 0.0252 | 0.0100 | 0.0048 | 75.8 |
| WASM | 1,000 | 6.935 | 4.131 | 71.527 | 0.0250 / 0.0305 / 0.0491 | 0.0166 | 0.0080 | 141.6 |
| N-API | 5,000 | 1.843 | 0.732 | 94.968 | 0.0156 / 0.0220 / 0.0683 | 0.0105 | 0.0048 | 153.8 |
| WASM | 5,000 | 6.064 | 4.296 | 208.095 | 0.0249 / 0.0299 / 0.0374 | 0.0166 | 0.0076 | 199.2 |

The input is in memory at init. Init includes adapter import, module loading,
instantiation and font registration. Open includes the Rust session. Full builds
and retains the VDT. Both are single observations. Edit includes encoding the
replacement and decoding the damage response. Every edit parses and measures
one block and reuses every other page. In the 1.149.1 comparison the caller
supplies a new Markdown string and requests a complete JS document. The
session API instead returns only a change summary. The check walks all pages
outside edit timing before and after the loop. Each resulting digest must match
both 1.149.1 backends. These timings do not predict frame rate, worker transport,
complex changes or downstream redraw time.

At 5,000 pages the median protocol summary round trip was 2.875 µs in N-API
and 3.750 µs in WASM. The scalar version calls reached 0.125 µs and include
timer overhead. The 5,491,968 byte add-on also includes the previous kernels.
The WASM file was 5,140,860 bytes. The TypeScript module was 4,323 bytes.
Process RSS after edits reached 162.3 and 204.5 MiB. Peak including exhaustive
verification and an HTML export reached 295.8 and 376.9 MiB respectively.
No allocation counts are inferred from RSS. See the Rust probe for allocation
counts within the engine.

[In-process Python](results/session/python.json) loaded a 5,070,192 byte
library once in 0.728 ms. The same 101 Lantern inputs used in the Python
command baseline went through a fresh session, open, compose, fixed HTML
export, copy and close with an empty PATH. Median, p95 and p99 were 4.042,
4.731 and 5.289 ms. The native HTML was 198,815 bytes. The command baseline
includes process startup and emits a different 1,120,763 byte representation.
See the reading-order and export differences in [conformance](CONFORMANCE.md)
before interpreting the latency difference.

### Braille before native translation

[WASM](baseline/braille-wasm.json) and [N-API](baseline/braille-native.json)
measure the original 1.149.1 public `postext/braille` writer. Both coordinate
translation and pagination in TypeScript. The installed MathJax and speech
engines were available in the reference host. All 3,365 records, including
125 editions with BRF, PEF, metadata and warnings, were identical between
the two hosts. Fixtures prime the modules before the 101 time samples.
Times include parsing preloaded chapters, numbering, translation, pagination
and BRF encoding. PEF from those cells is timed separately.

| Workload | WASM host p50 / p95 / p99 | N-API host p50 / p95 / p99 | Bytes BRF / PEF | Pages |
| --- | --- | --- | --- | ---: |
| The Lantern | 0.424 / 0.837 / 1.604 | 0.405 / 0.577 / 0.750 | 1,771 / 6,986 | 3 |
| Grade 2 samples | 0.700 / 1.343 / 1.440 | 0.746 / 1.345 / 1.971 | 2,258 / 9,233 | 5 |
| One inline formula | 0.831 / 1.338 / 5.025 | 0.813 / 1.605 / 3.213 | 119 / 1,199 | 1 |

```sh
for backend in wasm native; do
  POSTEXT_ENGINE="$backend" node rust/migration/braille-host.mjs "$work/$backend.ndjson" > "$work/$backend.json"
done
cmp "$work/wasm.ndjson" "$work/native.ndjson"
```

### Formula conversion before native MathML and Nemeth

[Reference measurements](baseline/math.json) cover 2,339 formula uses
in the original chapter records. Each of the 1,040 distinct TeX and
display-mode pairs is measured once, in descending frequency order.
Both 1.149.1 hosts agreed on the complete output including diagnostics
and labels. 1,038 returned braille. The figures below are a distribution
across expressions of different complexity, including first use of the
speech engine. They are separate from print shaping and math rasterization.

| 1.149.1 host | Math initialization | MathML p50 / p95 / p99 | Nemeth on cached MathML p50 / p95 / p99 | Peak KiB |
| --- | ---: | --- | --- | ---: |
| WASM | 51.413 | 0.263 / 1.700 / 4.176 | 1.142 / 9.810 / 23.025 | 642,416 |
| N-API | 43.983 | 0.218 / 1.612 / 3.552 | 1.008 / 8.825 / 19.850 | 633,680 |

Use the [original parsing procedure](CONFORMANCE.md#project-and-language-selection)
to produce `$work/parsed`. The comparison discards timing fields from the
reference hash, preserving all other returned fields.

```sh
python3 rust/migration/math-cases.py < "$work/parsed" > "$work/math-input"
for backend in wasm native; do
  POSTEXT_ENGINE="$backend" node rust/migration/math-host.mjs < "$work/math-input" \
    > "$work/math-$backend" 2> "$work/math-$backend-log"
done
python3 rust/migration/math-report.py "$work/math-wasm" "$work/math-native"
```

### Scholarly publication before migration

[scholarly-host.mjs](scholarly-host.mjs) exercises the installed 1.149.1
public JATS and BITS writers. It imports the same research article, book,
numbered citation processor and resources as the package tests and opens
The Lantern as a real bundle. It first compares the default XML with the
checked-in fixtures. It captures 78 variants covering both versions of
each vocabulary, the three tag sets, math and citation choices, PMC and
SciELO profiles, companion assets, six archive results and one Crossref
deposit. For each default article and book it times 101 serial publications
and MECA encodings in memory. Opening the bundle and initializing the math
engine are outside the timed operations.

```sh
# From the repository root, against a built copy of the reference package.
work=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" node rust/migration/scholarly-host.mjs \
    "$work/$backend" > "$work/$backend.json"
done
cmp "$work/wasm" "$work/native"
python3 rust/migration/scholarly-validate.py "$work/wasm" "$dtd_directory"
```

Pass a directory containing unpacked NLM MathML3 DTDs for JATS 1.3 and
1.4 and BITS DTDs 2.1 and 2.2. Validation uses `xmllint --nonet` with
each local grammar and checks that every supplied image has a reference.
The [first capture](baseline/scholarly-loaded.json) used Europe/Madrid
and the existing M4 host while unrelated video jobs and Rust builds were
running. It records output identity and raw observations. Exclude these
timings from performance comparisons. With this environment the original
writer encoded the fixed UTC zip date as 01:00 local time.

### Native embossed output and math projection

The release probes take only standard input and run with an empty PATH.
Use the working directories and control records from the two preceding
braille and formula baseline sections. All three native book cases
include parsing, translation and BRF encoding, then reuse the edition for
PEF. The runner checks lengths and page counts before reporting timing.
The differential script compares the actual contents in a separate run.

```sh
cd rust
cargo build --locked --release -p postext-engine --example braille_probe --example math_probe
PATH="" target/release/examples/braille_probe < "$work/wasm.ndjson" > "$work/brf-rust"
python3 migration/braille-diff.py "$work/wasm.ndjson" "$work/brf-rust"
python3 migration/braille-bench.py "$work/wasm.ndjson" target/release/examples/braille_probe
PATH="" target/release/examples/math_probe < "$work/math-input" > "$work/math-rust"
python3 migration/math-rust-report.py "$work/math-wasm" "$work/math-rust"
python3 migration/math-diff.py "$work/math-wasm" "$work/math-rust" "$work/differences"
```

The [initial Rust run](results/braille/native-loaded.json) recorded 101
samples per job under heavy simultaneous encoding load. The range from
0.734 ms at p50 to 82.511 ms at p99 for the twelve passages shows why
these timings are excluded from comparisons. The [formula ledger](results/braille/formulas-loaded.json)
also records one measurement per expression on this shared machine.
The first column measures parsing and MathML generation. The second
measures direct transcription of the existing tree. The 1.x speech
engine reprocesses TeX. Do not equate its work with a visit to a retained
tree. See the [parity counts](CONFORMANCE.md) before comparing speed.

### Bibliography input

Use the complete NDJSON output of [project-host.mjs](project-host.mjs),
before removing chapter Markdown. The reader also visits the two scholarly
fixtures and a matrix of BibTeX entry kinds, names, string concatenation,
dates, escapes and malformed data.

```sh
for be in wasm native; do
  POSTEXT_ENGINE="$be" node rust/migration/bibtex-host.mjs "$projects" > "$out/bib-$be" 2> "$out/bib-$be.json"
done
cmp "$out/bib-wasm" "$out/bib-native"
```

[Pre-port controls](baseline/bibtex-loaded.json) include 101 passes each
on 1.149.1. Both kernels use the same TypeScript reader. Their 233 inputs,
542 CSL records and four diagnostics match exactly. Twenty-six inputs came
from real bibliography blocks. This run overlapped unrelated CPU-intensive
work on the reference machine (one-minute load above 100). Keep it as a
correctness control and repeat in isolation before comparing latency.

The [native bibliography replay](baseline/bibtex-native-loaded.json) on
the same busy machine took 4.375 / 27.986 / 34.291 ms at p50 / p95 / p99
per pass. The original measurements took 120.423 / 192.929 / 213.831 ms
and 149.120 / 267.815 / 308.079 ms with the WASM and addon kernels
respectively. Load changed substantially between measurements. Do not
infer a speedup or set a latency gate from these data.

### Numbered statements and equation labels

[The original source](statements-host.ts) runs under the CLI's pinned
Bun 1.4.5 because the pure numbering pass is internal. It accepts the same
chapter stream as the bibliography test. Timing excludes parsing and
configuration resolution. It includes all 45 documents per sample, with
seven distinct corpus chapters, 308 display formulas, 186 callouts and
485 named targets. The [101 samples](baseline/statements-loaded.json)
were collected under the same high-load conditions.

```sh
POSTEXT_ENGINE=wasm packages/postext-cli/node_modules/.bin/bun rust/migration/statements-host.ts "$projects" > "$out/stmt-host" 2> "$out/stmt-time"
```

### Sequential repeat after the competing CPU workload ended

The same Mac ran the original and Rust probes in series, UTC, with no
other compiler or media work observed. No CPU affinity or exclusive system
access. All distributions have 101 complete samples, including the first
pass. Times are milliseconds. Use [the input commands above](#bibliography-input)
and [the numbering commands](CONFORMANCE.md#statement-numbering) with
`TZ=UTC`. Each row for references counts a full pass over 233 inputs.
Statement rows include all 45 documents after chapter front matter removal.

| [Raw distributions](baseline/citations-serial.json) | p50 | p95 | p99 |
|---|---:|---:|---:|
| BibTeX, TypeScript with WASM selected | 7.041 | 7.267 | 7.779 |
| BibTeX, TypeScript with addon selected | 7.135 | 7.542 | 8.752 |
| BibTeX, native Rust | 1.979 | 2.040 | 2.127 |
| Statement pass, TypeScript under Bun | 0.353 | 0.834 | 2.358 |
| Statement pass, native Rust | 0.322 | 0.332 | 0.356 |

These are subsystem costs with parsing of bibliography inputs included,
Markdown parsing outside the statement pass, and serialization excluded.
They do not measure keystroke latency, a full book or a binding transfer.
The two BibTeX host choices still run the same TypeScript function.

[The new scholarly controls](baseline/scholarly-serial.json) cover the
same 78 operations as the original run. The two hosts agree byte for byte
under UTC. The article p50 for JATS is 0.910 / 0.997 ms (WASM / addon)
and the book p50 for BITS is 1.094 / 1.157 ms. Across the time zones,
all XML, warnings, references to companion files, file data and Crossref
output match. The six old archives stamp the local hour (01 in Madrid,
00 in UTC), with identical uncompressed entries. Keep the UTC files for a
direct archive comparison. Native packaging uses fixed UTC fields.

### Native scholarly delivery

The [native samples](baseline/scholarly-rust.json) take the same input
and selectors as the [serial control](baseline/scholarly-serial.json).
See the [reproduction commands](CONFORMANCE.md#native-jats-bits-and-delivery-packages).
Each observation starts with an open document, parses the manuscript,
creates the record including checks and sidecars, then separately writes
a MECA container. Timings exclude opening the input files and the probe's
JSON/base64 transport. Times are milliseconds, measured serially on the
reference M4 with 101 observations per row. Percentiles use nearest rank.

| Fixture | Hosted WASM p50/95/99 | Hosted addon p50/95/99 | Cargo release p50/95/99 | Native MECA p50/95/99 |
| --- | --- | --- | --- | --- |
| Article JATS | 0.909/1.591/2.641 | 0.997/1.926/2.332 | 0.358/0.709/1.113 | 0.202/0.441/0.734 |
| Book BITS | 1.094/1.428/1.808 | 1.157/1.926/2.576 | 0.244/0.280/0.312 | 0.131/0.141/0.153 |
| Lantern JATS | 0.103/0.152/0.272 | 0.106/0.145/0.168 | 0.044/0.045/0.053 | 0.041/0.046/0.052 |
| Lantern BITS | 0.144/0.238/0.348 | 0.145/0.182/0.234 | 0.049/0.053/0.060 | 0.043/0.044/0.054 |

In an [initial run](baseline/scholarly-uncached.json) repeated style
resolution made the small Lantern cases slower than either host (0.198
and 0.205 ms median). Reusing the edition's existing resolved style cache
removed that work. The native process including fixture I/O and transport
reached 9,453,568 bytes maximum RSS and 6,848,896 bytes peak memory
footprint, reported by `/usr/bin/time -l`. The article archive p99 remains
higher than the host (0.734 vs 0.441 and 0.350 ms). The timestamped ZIP
bytes, XML and diagnostics agree throughout. These small fixtures use
citation-order labels and original graphics. Measure real CSL styles and
raster conversion separately.

### CSL before the formatter migration

The [control](csl-host.mjs) uses the same citeproc-js adapter in both
1.149.1 host configurations. Build the public packages and run the
following commands from the root with a fresh output directory.

```sh
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" node rust/migration/csl-host.mjs \
    "$out/csl-$backend" > "$out/csl-$backend-timing"
done
cmp "$out/csl-wasm" "$out/csl-native"
```

The [WASM host](baseline/csl-wasm.json) and
[addon host](baseline/csl-native.json) agreed on 508 complete records,
5,659 citations and 4,295 bibliography entries. Inputs include the
article's BibTeX, the full 22 × 21 style and locale product, option
overrides for each style, and one custom CSL XML document. The control
includes both labelled and unlabelled bibliographies, explicit locators,
suppress-author, note positions, unavailable keys, HTML affixes, uncited
works, repeated authors and multilingual data.

Each timed iteration constructs a processor, cites the clusters and
requests the bibliography and numbering map. The six cases have 101
observations each. Checks are outside the timed interval. Milliseconds,
nearest rank, same reference Mac and Node as the scholarly controls.

| Workload | WASM host p50/95/99 | Addon host p50/95/99 |
| --- | --- | --- |
| Research article, APA | 8.817/14.434/27.485 | 8.757/14.878/29.333 |
| APA, Spanish | 14.794/18.661/35.970 | 14.563/17.798/34.482 |
| IEEE, US English | 4.535/8.048/9.285 | 4.522/8.150/8.833 |
| GB/T 7714 2015 numeric, Simplified Chinese | 6.020/9.779/11.385 | 6.064/9.867/11.946 |
| SIST 02, Japanese | 3.364/6.804/7.883 | 3.326/6.499/6.538 |
| Chicago notes, US English | 35.877/48.916/58.387 | 36.200/40.917/58.206 |

Peak RSS of the whole Node processes was 543,504 and 543,440 KiB.
Creation alone took 17.428 ms at p50 on the Chicago WASM host. Expose
style reuse separately from the cost of processing edited references.

### PDF controls before the native writer

```sh
# Use an empty output directory and built 1.149.1 workspace packages.
for be in wasm native
do
  TZ=UTC POSTEXT_ENGINE="$be" node rust/migration/pdf-host.mjs "$out/pdf-$be" --bench > "$out/$be.json"
done
diff -qr "$out/pdf-wasm" "$out/pdf-native"
python3 rust/migration/pdf-diff.py "$out/pdf-wasm" "$out/pdf-native"
python3 rust/migration/pdf-validate.py "$out/pdf-wasm/cases.ndjson" "$out/pdf-wasm" /path/to/verapdf
```

[The fixture builder](pdf-host.mjs) exercises 17 repository conformance
cases plus six controls. It pins the UTC timestamp and maps every family,
weight and style to the same Lora Regular file. This isolates publication
from platform font lookup. The resulting 23 one-page PDFs were byte
identical across the two JS hosts. Poppler also agreed on all [observed
fields](pdf-diff.py). veraPDF 1.28.2 passed all 29 explicit PDF/A and
PDF/UA machine checks, including independent checks on combined claims.
The PDF/X-4 case uses FOGRA39. A and UA checks do not validate X.

The following observations were made on the reference M4 with concurrent
video encodes and compiler jobs. The one-minute load average reached 70.
These are **contention samples**, unsuitable for inferring backend speedup.
The host composes once per case. After the first export the driver calls
`renderToPdf` 101 times on the same book, checks the byte length and
records wall time in ms. The two hosts were run serially. P50, p95 and
p99 use nearest rank.

| Claim | [WASM host](baseline/pdf-wasm-loaded.json) | [Addon host](baseline/pdf-native-loaded.json) | File bytes |
|---|---:|---:|---:|
| A-2u, UA-1, forms | 181.781 / 461.008 / 658.029 | 101.923 / 195.489 / 241.331 | 84,134 |
| A-4f, UA-2, two attachments | 97.052 / 194.465 / 237.571 | 123.088 / 205.235 / 246.324 | 84,645 |
| A-2b, UA-1, X-4 | 80.602 / 170.778 / 214.571 | 44.181 / 96.483 / 112.319 | 107,617 |
| A-2u plain text | 60.675 / 143.506 / 176.652 | 19.879 / 60.525 / 89.728 | 12,960 |

Peak RSS over all 23 cases was 453,664 and 418,176 KiB respectively.
Both paths use the TypeScript PDF writer. An addon in this baseline only
accelerates selected operations. The independent validator, Poppler and
Python are test tools.

### Atomic inline objects

Run `POSTEXT_ENGINE=wasm node rust/migration/chip-host.mjs --bench` and
repeat with `POSTEXT_ENGINE=native`. The 13 stdout records were identical
across the two hosts, including 21 lines and 37 boxes. The pre-integration
Rust engine had 18 lines, zero boxes and differences in all 13 documents.
The [WASM control](baseline/chips-wasm.json) and [addon control](baseline/chips-native.json)
record 101 warm end-to-end builds in ms per input on the reference M4
with competing video encodes. The driver deliberately measures the cost
of the full host build, including the paragraph solver.

| Input | WASM host p50 / p95 / p99 | Addon host p50 / p95 / p99 |
|---|---:|---:|
| Three fields | 0.2995 / 0.9187 / 1.5209 | 0.2901 / 1.2009 / 1.5550 |
| Nine fields | 0.3246 / 0.4835 / 1.6391 | 0.2993 / 0.5065 / 1.7242 |
| Nine labels in prose | 0.3656 / 0.6145 / 2.2753 | 0.3430 / 0.4827 / 1.9366 |

### Standalone CSL

On the same machine, the [Rust samples](baseline/csl-rust.json) cover
the same work as the two host controls above. Run after generating
`csl-wasm`. The Rust probe also compares all 508 records outside the
timed intervals. Results are milliseconds per processor construction,
cluster processing and bibliography serialization, 101 samples each.

```sh
cargo build --manifest-path rust/Cargo.toml --locked --release -p postext-engine --example csl_probe
env PATH='' rust/target/release/examples/csl_probe --timings < "$out/csl-wasm" \
  > "$out/csl-differences" 2> "$out/csl-rust.json"
```

| Workload | Rust p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| Research article, APA | 0.0607 | 0.0681 | 0.0808 |
| APA, Spanish | 0.2327 | 0.2469 | 0.2634 |
| IEEE, US English | 0.0885 | 0.0922 | 0.0958 |
| GB/T 7714 numeric, Chinese | 0.0860 | 0.0897 | 0.0937 |
| SIST02, Japanese | 0.0703 | 0.0869 | 0.1541 |
| Chicago notes, US English | 0.5017 | 0.5175 | 0.5590 |

The standalone 1,912,912-byte release probe reached 18,055,168 bytes
peak RSS on macOS (`/usr/bin/time -l`). The host runs use citeproc-js.
This comparison concerns the measured catalog, citations and outputs.
It cannot establish equivalence for arbitrary CSL extensions.

### Inline labels and fields

Generate both controls serially and leave other CPU jobs idle. Run
from the repository root. See [the control](chip-host.mjs) and
[the Rust probe](../crates/engine/examples/chip_probe.rs). The commands
compare all thirteen documents even without `--bench`.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/chip-host.mjs --bench \
    > "$out/chips-$be" 2> "$out/chips-$be.json"
done
cmp "$out/chips-wasm" "$out/chips-native"
cargo build --manifest-path rust/Cargo.toml --locked --release -p postext-engine --example chip_probe
env PATH='' rust/target/release/examples/chip_probe --bench < "$out/chips-wasm" \
  > "$out/chip-differences" 2> "$out/chips-rust.json"
```

Each case builds the document again with a registered Lora family.
Times include composition. They exclude fixture loading and inspection.
Same Mac, 101 samples, nearest-rank p50/p95/p99 in milliseconds.

| Case | [WASM host](baseline/chips-wasm-serial.json) | [Addon host](baseline/chips-native-serial.json) | [Rust](baseline/chips-rust-serial.json) |
| --- | --- | --- | --- |
| fields | 0.2740/0.9062/1.2347 | 0.2678/0.9142/1.2431 | 0.2568/0.2804/0.2913 |
| wrap | 0.3127/0.4525/1.5473 | 0.2946/0.4723/1.5384 | 0.2755/0.3417/0.3813 |
| wrap2 | 0.3380/0.5349/2.0453 | 0.3253/0.4491/2.2212 | 0.3512/0.3957/0.4448 |

The [first Rust implementation](baseline/chips-rust-initial.json)
used 0.4404/0.4610/0.4916 ms for wrap2. Sharing shaped labels in
one paragraph improved the median, which still trails both JS hosts.
Peak RSS for the final native process was 9,224,192 bytes. These small
paragraphs do not exercise changes of page flow or large form catalogs.

### Quiet PDF controls and additional field cases

As promised in the loaded run, repeat the same commands after the
unrelated CPU jobs stop. No generated PDF changed. The 101-sample
nearest-rank distribution in milliseconds now reads as follows.

| Case | [WASM host](baseline/pdf-wasm-serial.json) | [Addon host](baseline/pdf-native-serial.json) |
| --- | --- | --- |
| 04 A-2u + UA-1 | 16.854/18.655/20.591 | 16.567/18.335/20.164 |
| 12 A-4f + UA-2 | 16.756/17.652/19.367 | 16.567/17.380/18.512 |
| 13 A-2b + UA-1 + X-4 | 14.135/15.443/20.481 | 13.661/14.835/16.018 |
| 23 A-2u, plain text | 6.487/7.580/7.885 | 6.617/7.259/8.859 |

Peak RSS was 466,896 and 547,840 KiB for the respective Node processes.
The [fourteen extra cases](pdf-extra.mjs) use separate destinations.
Run the same host command with `--extended --bench`. The two original
hosts produced identical files, including the two invalid files
documented in [conformance](CONFORMANCE.md).

| Case | [WASM host](baseline/pdf-extended-wasm.json) | [Addon host](baseline/pdf-extended-native.json) |
| --- | --- | --- |
| 34 Calculated totals | 16.522/18.298/19.939 | 16.196/18.204/19.209 |
| 36 Localized currency | 18.202/19.089/19.860 | 17.913/18.529/18.763 |

### Form values before native calculation and number formatting

From the repository root with built packages, use each actual host.
The probe compares 910 number, language and separator combinations and
the normalized field returned in 22 composed examples. Both produced
identical records including malformed expressions, repeated names,
nested calls, signed constants and field references.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/field-host.mjs \
    > "$out/fields-$be" 2> "$out/fields-$be.json"
done
cmp "$out/fields-wasm" "$out/fields-native"
```

Warm 101-sample p50/p95/p99 in milliseconds per 910 formatted values,
with resolved number styles and checks outside the timed interval.
[WASM host](baseline/fields-wasm.json) 0.1546/0.2112/0.6648.
[Addon host](baseline/fields-native.json) 0.1634/0.2596/0.6490.
Both hosts use the same JavaScript format routine at this boundary.

Native replay from the same directory with no JS executable on PATH

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked -p postext-engine --example field_probe
env PATH='' rust/target/release/examples/field_probe --bench < "$out/fields-wasm"
```

[Native Rust](baseline/fields-rust.json) matched all 932 records and
took 0.0613/0.0620/0.0684 ms for the 910-value formatting loop
(101 observations, same M4). Rust takes a typed number format. Parsing
field expressions and comparing normalized values happen separately.
These figures do not include glyph shaping, PDF generation, reader
actions or loading the library.

### Physical sheets and colour controls

18 additional documents in [pdf-print.mjs](pdf-print.mjs), before native
sheet expansion, gray, process and negative support. Reuse the PDF host
command with `--print --bench` and fresh output directories. Both hosts
produced byte-identical PDFs, the same two warnings for forbidden negative
blending and ten successful veraPDF checks. Times in milliseconds for
101 exports from an existing layout on the same M4, p50/p95/p99.

| Control | [WASM host](baseline/pdf-print-wasm.json) | [Addon host](baseline/pdf-print-native.json) |
| --- | --- | --- |
| 52 Gray | 6.286/8.140/9.234 | 6.482/8.467/9.136 |
| 56 PDF/X-1a | 14.396/15.440/16.592 | 14.167/16.070/21.395 |
| 60 PDF/X-4, A-2b, UA-1, marks | 13.314/14.147/16.397 | 13.109/13.816/15.447 |
| 63 Negative | 6.133/7.176/7.632 | 6.049/7.412/7.816 |

### Native PDF writer

Run from the root after producing the host controls. Use the same
`cases.ndjson` across backends. Here `host` is a fresh standard, extended
or print control directory and `dest` must not exist. The executable
reads the local Lora and FOGRA39 fixtures. The API itself accepts bytes.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-engine --all-features --example pdf_probe
/usr/bin/time -l env PATH='' rust/target/release/examples/pdf_probe "$dest" --bench \
  < "$host/cases.ndjson" > "$out/rust-times.json"
```

Wall ms per publication, nearest-rank p50/p95/p99, 101 samples after
two exports. Same M4 and input definitions as the controls. Comparisons
and output file writes sit outside the timed interval. The executable
checks every output byte against the first export. The first layout and
publication are separate samples. Each group uses a fresh process. Peak
resident memory is the maximum reported by macOS time for the whole
process divided by 1024. The JSON files include that observation in KiB.

| Sample | Native Rust | Bytes | TypeScript with WASM p50 | TypeScript with addon p50 |
| --- | --- | ---: | ---: | ---: |
| 04 A-2u, UA-1, forms | 5.9410/6.1246/6.2845 | 90,227 | 16.854 | 16.567 |
| 12 A-4f, UA-2 | 6.1747/6.7515/9.7483 | 91,168 | 16.756 | 16.567 |
| 13 A-2b, UA-1, X-4 | 2.9832/3.5137/5.2967 | 110,375 | 14.135 | 13.661 |
| 23 A-2u, plain | 0.1576/0.2287/0.2637 | 12,832 | 6.487 | 6.617 |
| 34 Calculated totals | 5.9637/6.1244/6.1791 | 84,155 | 16.522 | 16.196 |
| 36 Currency | 6.0254/6.2596/6.5016 | 84,584 | 18.202 | 17.913 |
| 52 Gray | 0.1075/0.1182/0.1635 | 9,126 | 6.286 | 6.482 |
| 56 X-1a | 2.9503/3.5295/3.8696 | 105,957 | 14.396 | 14.167 |
| 60 X-4, A-2b, UA-1, marks | 2.8617/2.9921/3.0450 | 109,174 | 13.314 | 13.109 |
| 63 Negative | 0.1095/0.1263/0.1892 | 9,347 | 6.133 | 6.049 |

[Standard](baseline/pdf-rust-serial.json) peaked at 10,976 KiB,
[extended](baseline/pdf-extended-rust.json) at 10,432 KiB and
[print](baseline/pdf-print-rust.json) at 10,448 KiB. Standard host
controls use the [WASM](baseline/pdf-wasm-serial.json) and
[addon](baseline/pdf-native-serial.json) serial observations. Their
processes also load the JS packages. These are small, mostly one-page
reports. They measure neither long-book throughput nor editing latency.
RSS may include different allocations and mappings on each path. The
editable font and Unicode mapping increase file size on some controls.

A second native run after adding the annotation tab order for tagged
PDF 1.4 files is available for [standard](baseline/pdf-standard-rust-repeat.json),
[extended](baseline/pdf-extended-rust-repeat.json) and
[print](baseline/pdf-print-rust-repeat.json). Only 02, 56, 65 and 66
changed bytes, adding nine bytes per page. Concurrent SDK and validation
jobs ran during the repeat. Its case 04 took 6.3673/9.3878/11.9067 ms,
with the same 90,227 bytes. Retain both samples to make the scheduling
sensitivity explicit.

### Vector artwork controls

Measure the existing Markdown route before changing the PDF image
writer. The [twenty controls](pdf-vector.mjs) cover 27 pages, including
an eight-page repetition of the same 250-curve illustration. In each
pair, use the same local TTF file, resource bytes, default body language,
metadata, chapter text, date and PDF conformance request. The JS hosts
use the installed publication entry points and the native probe opens a
virtual project. All inputs are in the output directory. Set `out` to a
fresh directory and `verapdf` to the validator executable.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/pdf-host.mjs "$out/$be" --vector --bench > "$out/$be.json"
done
diff -rq "$out/wasm" "$out/native"
python3 rust/migration/pdf-validate.py "$out/wasm/cases.ndjson" "$out/wasm" "$verapdf"
cargo build --manifest-path rust/Cargo.toml --release --locked --all-features -p postext-engine --example pdf_probe
env PATH='' "$PWD/rust/target/release/examples/pdf_probe" "$out/raster" --bench \
  < "$out/wasm/cases.ndjson" > "$out/raster.json"
python3 rust/migration/pdf-diff.py "$out/wasm" "$out/raster"
python3 rust/migration/pdf-paint.py "$out/wasm" "$out/raster" --exact-pixels
```

Both JS hosts returned the same files byte for byte and registered no
missing fonts. [39 validator checks](results/pdf/vector-host-validators.ndjson)
passed. The host emitted `missingImage` for the gradient stroke and filter,
and `pdfaTransparency` for the opaque target. The following wall times are
from a heavily contended M4, with concurrent video encoding and compilation
and one-minute system load above 150. Retain them as a record of the
starting state. Do not compare them with runs under normal scheduling.

| Plate | [WASM host](baseline/pdf-vector-wasm.json) p50/95/99 ms | [Addon host](baseline/pdf-vector-native.json) p50/95/99 ms | Host bytes |
| --- | ---: | ---: | ---: |
| 71, four shapes | 90.28/227.69/295.50 | 61.97/231.73/261.75 | 11,687 |
| 76, eight placements | 170.98/295.00/368.19 | 158.51/308.26/386.13 | 22,409 |
| 90, one placement | 157.49/278.02/297.11 | 145.05/263.88/342.74 | 17,871 |

The [first native probe](baseline/pdf-vector-raster-debug.json) reported
`pdfRasterizedSvg` in every document. Debug times are diagnostic only.
All [27 painted pages differed](results/pdf/vector-raster-pixels.ndjson).
[The structure comparison](results/pdf/vector-raster-structure.ndjson)
found missing layout attributes on every figure and different extracted
text and words for SVG text. Poppler also appended a NUL in its display
of a literal ASCII Alt string. MuPDF read the expected alternative and
the PDF string itself contained no trailing zero. Keep the two readers
independent. After changing the writer, keep `raster` and repeat the same
probe with a fresh `candidate` path. Compare the cropped illustrations
at 288 dpi including all placements.

```sh
python3 rust/migration/pdf-vector.py "$out/wasm" "$out/raster" "$out/candidate" --require-reuse
```

#### Same-host repeat with native vector forms

The [initial release build](baseline/pdf-vector-raster-release.json) also
ran under contention. After encoding had stopped, run all four release
paths in sequence on the same M4. Use the pre-change binary from
`aa92cffeb` for `raster`, then build the current probe and rerun it in a
fresh directory for `candidate`. The inputs and emitted files in each
series were identical to the respective earlier runs. Each cell below
shows 101 warm exports from the retained composition in milliseconds
(p50/p95/p99), plus output bytes. CPU time for layout is separate.

| Implementation | 71, four shapes | 76, eight placements | 90, one placement | Process peak KiB |
| --- | ---: | ---: | ---: | ---: |
| [Raster](baseline/pdf-vector-quiet-raster.json) | 2.112/2.247/2.323 · 18,255 | 30.431/31.865/32.449 · 153,382 | 30.115/30.696/30.755 · 147,409 | 12,448 |
| [Native forms](baseline/pdf-vector-quiet-rust.json) | 0.133/0.176/0.227 · 11,371 | 1.673/1.841/2.119 · 26,391 | 1.337/1.462/1.514 · 19,750 | 12,432 |
| [WASM host](baseline/pdf-vector-quiet-wasm.json) | 4.996/6.903/7.884 · 11,687 | 9.744/11.036/11.796 · 22,409 | 7.489/8.041/8.553 · 17,871 | 418,288 |
| [Addon host](baseline/pdf-vector-quiet-native.json) | 5.031/6.406/7.619 · 11,687 | 9.759/10.800/12.104 · 22,409 | 7.405/8.224/13.925 · 17,871 | 411,968 |

Peak RSS is the high-water mark over all 20 controls from macOS
`/usr/bin/time -l` divided by 1,024. The Node processes include both
the host and the publication libraries. The reduction in repeated art
cost is specific to these paths. See [visual differences and exceptions](CONFORMANCE.md#vector-art-in-pdf).

### Word publication before the Rust writer

Capture all three variants from the public 1.x API. The CLI's existing
cold Lantern measurements include the installed font plan. This
additional set does not request embedded fonts. The marked paragraph
is measured over 101 iterations with explicit metadata, date, chapter id
and export id. Each sample records writing, reading the DOCX model and
applying it unchanged to the original chapters. The facsimile starts
with composed pages. The other writers start with Markdown and settings.
These first measurements were taken under the same concurrent video
encoding load as the SVG controls and are unsuitable for speedup claims.

| Host and variant | Write p50/95/99 ms | Read p50/95/99 ms | Apply p50/95/99 ms | Bytes |
| --- | ---: | ---: | ---: | ---: |
| [WASM](baseline/word-wasm.json), semantic | 16.459/74.193/138.587 | 1.054/21.350/47.497 | 1.970/41.798/91.592 | 8,009 |
| WASM, formatted | 10.823/97.876/126.142 | 0.965/43.712/74.375 | 1.116/27.312/37.471 | 9,581 |
| WASM, facsimile | 1.764/44.283/97.183 | 2.599/48.970/75.242 | 1.388/52.130/98.736 | 8,219 |
| [Addon](baseline/word-native.json), semantic | 10.801/77.301/152.996 | 0.844/51.154/104.929 | 1.178/56.349/82.040 | 8,009 |
| Addon, formatted | 15.141/72.271/106.416 | 0.847/30.150/48.831 | 0.940/38.890/58.705 | 9,581 |
| Addon, facsimile | 2.398/39.811/67.178 | 1.256/43.825/110.343 | 1.240/44.709/64.230 | 8,219 |

The processes peaked at 181,472 KiB and 194,768 KiB respectively.
Both use TypeScript to prepare Word packages. The two hosts emitted
identical bytes across [20 stories](word-cases.mjs), 60 packages,
510,711 bytes, 136 imported top-level blocks and 169 export map
fragments. The public importer applied no unsolicited changes. An initial
dry run omitted math initialization and a code-family alias. Enabling
both changed only the formula facsimile. The registered aliases all
use Lora. No family went unmeasured, but a registered family does not
guarantee coverage of every script. The facsimile formula fixture warns
about an unavailable PNG alternate for an SVG. Keep this finding.

```sh
out=$(mktemp -d)
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/word-host.mjs "$out/$be" --bench > "$out/$be.json"
done
diff -rq "$out/wasm" "$out/native"
python3 rust/migration/word-package.py "$out/wasm" > "$out/parts.ndjson"
mkdir "$out/office"
profile=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve().as_uri())' "$out/profile")
soffice -env:UserInstallation="$profile" --headless --norestore --convert-to pdf --outdir "$out/office" "$out/wasm"/*.docx
```

An independent [package check](word-package.py) found no missing
relationships or content types in [913 parts](results/word/parts.ndjson).
It parsed every XML part and found one map per file. LibreOffice
26.8.2.2 converted all 60 to nonempty PDFs. Fontconfig warned about its
cache directory. This is an opening test. It does not assess page
fidelity, validate the entire OOXML schema or demonstrate compatibility
with a particular Microsoft Word version. Supply a second directory to
`word-package.py` to compare a candidate with the same case names.

### Editable Word repeat

Run [the original controls](#word-publication-before-the-rust-writer)
after competing video jobs have stopped. The same 60 host packages and
observations reproduced exactly. Run the [Rust probe](../crates/engine/examples/word_probe.rs)
on the recorded inputs with an empty executable search path. The probe
checks that the bytes of every repeat are identical. These two Rust
variants borrow already parsed chapters. The existing writers take the
Markdown and resolved settings, including their own parsing. Measure
end-to-end application costs separately.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked --all-features -p postext-engine --example word_probe
/usr/bin/time -l env PATH='' "$PWD/rust/target/release/examples/word_probe" "$out/rust" --bench \
  < "$out/wasm/cases.ndjson" > "$out/word-rust.json"
```

Wall times in ms for 101 exports of the marked paragraph, p50/p95/p99.
The paired [WASM](baseline/word-quiet-wasm.json) and
[addon](baseline/word-quiet-native.json) contain all three host
variants. The [native measurements](baseline/word-flow-rust.json)
cover both flow designs and include the process peak in KiB from
`/usr/bin/time -l`. The benchmark uses the same M4 and fixture font
aliases as the source controls.

| Writer | Neutral | Book | Facsimile | Peak KiB |
| --- | ---: | ---: | ---: | ---: |
| TypeScript with WASM | 1.094/1.466/1.669 | 1.001/1.228/1.411 | 0.509/0.706/0.825 | 237,072 |
| TypeScript with addon | 0.997/1.304/1.710 | 0.925/1.040/1.264 | 0.476/0.683/0.776 | 212,400 |
| Rust flow | 0.426/0.444/0.473 | 0.518/0.663/1.176 | separate workload | 7,040 |

The 40 native files totalled 336,099 bytes. The sample documents were
7,910 and 9,409 bytes. Process peaks cover different workloads and
host environments. No per-document memory ratio follows from them.
In an earlier native pass the same medians were 0.543/0.463 ms. Treat
the observed change as timing variation. The subsequent implementation
streams two review fingerprints over the original chapters to avoid two
whole-manuscript strings. Coverage is in the [flow report](CONFORMANCE.md#editable-word-manuscripts).

### Word reading before native import

Run the [editable controls](CONFORMANCE.md#editable-word-manuscripts)
first. Use the same fixture directories. The two host processes handle
60 current exports, 42 edited copies and 14 older checked-in DOCX files
from the engine and Sandbox packages, including the old template format.
Read and convert both as a single chapter and at chapter boundaries.
Where the original chapters are known, call the public revision API.
Its timing starts at the compressed bytes.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/word-return.mjs "$out/wasm" "$out/revised/host" "$out/read-$be" > "$out/read-$be.json"
done
diff -rq "$out/read-wasm" "$out/read-native"
```

The two directories agreed exactly on 116 packages (953,603 bytes), 334
top-level blocks and 129 chapters after splitting. Each table cell gives
p50/95/99 milliseconds over 101 runs on the same M4. Full measurements
are [WASM](baseline/word-read-wasm.json) and
[addon](baseline/word-read-native.json). Both run the TypeScript Word
code. Peak RSS was 136,352 KiB and 130,192 KiB respectively.

| Input | Read | Convert single | Apply to source |
| --- | ---: | ---: | ---: |
| WASM, styled | 0.307/0.379/0.397 | 0.017/0.028/0.030 | 0.319/0.374/0.434 |
| Addon, styled | 0.285/0.372/0.413 | 0.018/0.028/0.035 | 0.297/0.362/0.407 |
| WASM, edited | 0.311/0.360/0.407 | 0.020/0.034/0.047 | 0.345/0.437/0.491 |
| Addon, edited | 0.300/0.356/0.438 | 0.020/0.032/0.041 | 0.327/0.425/0.453 |
| WASM, old Lantern | 0.322/0.430/0.501 | 0.074/0.115/0.138 | no map |
| Addon, old Lantern | 0.298/0.373/0.441 | 0.071/0.103/0.117 | no map |

### Native Word reading and conversion

The [native probe](CONFORMANCE.md#native-word-import) ran from the same
compressed bytes with an empty executable search path. These numbers
cover archive and XML reading including the private map, then conversion
of the parsed text to one chapter. They exclude disk access, project
materialization, subsequent composition and merging. Values are
p50/95/99 over 101 runs, in milliseconds, on the same M4. The full
[raw times](baseline/word-import-rust.json) retain the five cases and
the single observations on the remaining inputs. The process peak was
7,056 KiB according to `/usr/bin/time -l` on macOS. The host process
also loads the binding and the reference scripts, so RSS here describes
the whole test process, not an isolated cost per file.

| Input | Read | Convert single |
| --- | ---: | ---: |
| Styled | 0.167/0.197/0.233 | 0.008/0.010/0.020 |
| Edited | 0.117/0.124/0.125 | 0.006/0.006/0.008 |
| Old Lantern | 0.117/0.128/0.132 | 0.031/0.033/0.034 |

These are short controls. Do not extrapolate to whole books. A first
run before sharing the preflight image header reader gave 0.166 ms at
the median for the styled file.

### Native Word revisions

The [probe](CONFORMANCE.md#native-word-revisions) measures opening
the package again and applying its embedded review to a resident
document. Each observation excludes disk and fixture construction.
The earlier read-only probe did not include this operation. These
are milliseconds at p50/95/99 over 101 runs on the same M4. The
[raw observations](baseline/word-review-rust.json) retain the separate
read and conversion costs. The native run overlapped the long corpus
recording. Do not interpret small differences in tail latency as a
binding cost. Its process peak was 7,408 KiB.

| Input | Rust read and apply |
| --- | ---: |
| Semantic marks | 0.1145/0.1535/0.2042 |
| Book marks | 0.1250/0.1375/0.2723 |
| Facsimile marks | 0.1622/0.2006/0.2656 |
| Edited book marks | 0.1271/0.1381/0.1732 |

For the edited input the two [earlier host medians](#word-reading-before-native-import)
were 0.345 and 0.327 ms. These are small review packets. The corpus
replay measures read and apply individually per file in microseconds.
Its first full semantic run processed 1,586 returns in 45.87 seconds
including test I/O and checks with a 599,195,648-byte process peak.
Those returns have different sizes and content. They are not repeated
measurements of one workload.

### Sequential ZIP and Word XML batches

[Raw measurements](baseline/word-batches-rust.json) from an M4 include
the compressed input in resident memory. Separate the cost of extracting
one entry from that of retaining the visible story, private review map,
source manuscript and result. The programs read original compressed bytes.
For the [recorded corpus](CONFORMANCE.md#native-word-revisions), identify
the files by `name` and `variant` in their manifests. Numbering below is
from a full run of both writers.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-compress --example zip_member
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-engine --example word_corpus
for mode in full stream
do
  /usr/bin/time -l rust/target/release/examples/zip_member \
    "$corpus/formatted-001299.docx" word/document.xml "$mode"
  rust/target/release/examples/zip_member \
    "$corpus/formatted-001299.docx" word/document.xml "$mode" 7
done
PATH=/nonexistent /usr/bin/time -l rust/target/release/examples/word_corpus \
  "$corpus" formatted-001299 --large --unchanged
```

Maximum resident bytes come from a fresh process for **one** extraction.
Times come from separate repeated decodes of the same compressed bytes.
The sequential mode validates each entry at EOF and discards its output.
It keeps the 32 KiB DEFLATE history plus a bounded output buffer.

| ZIP member | Mode | XML bytes | Peak bytes | Median ms | p95 / p99 ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Arabic guide | Full | 11,586,464 | 15,695,872 | 26.743 | 35.598 / 39.540 |
| Arabic guide | Sequential | 11,586,464 | 2,801,664 | 26.230 | 27.931 / 29.430 |
| Alf Layla | Full | 366,689,544 | 385,630,208 | 1,002.426 | — |
| Alf Layla | Sequential | 366,689,544 | 19,152,896 | 833.820 | — |

The first two rows use 101 samples. Seven repetitions for the largest
member do not establish tail latency. The difference in whole-file
time includes allocation, retention and scheduler effects.

The Rust Word importer in `a51024ee9` rejected the large entry at the
default file budget. The defaults still reject it. With an explicit
512 MiB entry budget and 24 million nodes, the 68-chapter return opened
in 3,095.631 ms and applied in 47.924 ms with a 319,684,608-byte process
peak. This is a single observation. An independent run with other tests
active is included in the raw measurements. For the Arabic guide,
the entire single-case peak fell from 86,032,384 to 24,657,920 bytes.
The median open time **increased** from 124.191 to 146.821 ms over 32
alternating pairs after two warmup pairs, while the host corpus was
still recording. Batching makes an additional XML pass to identify
complete subtrees and trades CPU time for lower peak memory.

For 646 consecutive guide and recipe returns the process peak fell from
1,588,723,712 to 37,879,808 bytes, with elapsed time increasing from
13.35 to 16.85 seconds. These process numbers include allocator reuse
and fixture verification and do not estimate the cost of an edit to
an already open chapter.

### Source listings with native frames

Follow [the listing procedure](./CONFORMANCE.md#code-listing-controls-before-native-placement)
with the bench switches and save stdout and stderr separately. Both
hosts reproduced the original projection. Results from the reference M4
are in milliseconds, p50 / p95 / p99, with 101 complete compositions
after five warmups. The Rust probe reuses an engine and document, then
calls `Engine::compose` with a fresh session. The two Node processes
reuse loaded fonts and call `buildDocument`. These are end-to-end entry
points, with different cache lifetimes. Native timings include allocation
counting. A concurrent Word corpus job shared this machine. Treat these
as exploratory values and repeat on an idle host before setting gates.

| Case | TS with WASM | TS with N-API | Direct Rust | Rust allocations p50 | Requested bytes p50 |
| --- | --- | --- | --- | ---: | ---: |
| Single row | 0.288 / 1.103 / 1.422 | 0.306 / 1.087 / 1.405 | 0.210 / 0.545 / 0.629 | 2,624 | 2,008,661 |
| Tabs | 0.145 / 0.442 / 0.712 | 0.126 / 0.241 / 0.347 | 0.223 / 0.505 / 0.550 | 2,684 | 2,016,343 |
| Wrapped | 0.153 / 0.226 / 0.316 | 0.164 / 0.853 / 1.416 | 0.217 / 0.632 / 0.678 | 2,886 | 2,034,617 |
| Numbered | 0.154 / 0.301 / 0.662 | 0.136 / 0.230 / 0.450 | 0.240 / 0.478 / 0.591 | 2,794 | 2,023,668 |
| 73 rows, three pages | 0.704 / 1.483 / 2.802 | 0.796 / 1.469 / 2.800 | 1.134 / 1.154 / 1.178 | 4,377 | 2,335,662 |

The median of the 24 per-document medians was 0.177 ms with WASM,
0.157 ms with the addon and 0.220 ms in direct Rust. A single-row
job still requests about 2 MB cumulatively. This identifies session
setup and scratch reuse as candidates for profiling. Requested bytes
include reallocations and cannot be interpreted as peak or live memory.
Time for a local edit requires a separate retained-session test.

### First use and worker reuse

The [session probe](../crates/engine/examples/session_cost.rs) separates
the creation of a session, its first full composition, a second full
composition and a text edit against that second result. The library and
resolved style cache are warm. Each of the 106 trials starts a fresh
session. The edited pages and diagnostics must agree with a cold
composition. Observe both request counts and cumulative bytes. This
probe serializes only the final aggregate metrics.

```sh
(cd rust && cargo build --locked --release -p postext-engine --example session_cost)
env PATH='' "$PWD/rust/target/release/examples/session_cost"
```

Baseline on the reference M4 before sharing parsed face tables
(394e8aac9, concurrent corpus job). Times are **microseconds** after
dropping the first five samples.

| Case and stage | p50 | p95 | p99 | Requests p50 | Bytes p50 |
| --- | ---: | ---: | ---: | ---: | ---: |
| One row, session | 0.25 | 0.29 | 0.38 | 2 | 40 |
| One row, first composition | 164.54 | 170.71 | 188.08 | 2,622 | 2,009,211 |
| One row, full repeat | 27.25 | 28.33 | 29.50 | 295 | 29,145 |
| One row, code edit | 36.38 | 37.42 | 38.12 | 312 | 30,217 |
| 73 rows, first composition | 759.04 | 808.62 | 868.38 | 4,373 | 2,322,570 |
| 73 rows, full repeat | 140.00 | 147.58 | 153.62 | 1,656 | 300,998 |
| 73 rows, code edit | 151.08 | 162.83 | 185.46 | 1,673 | 305,779 |
| Prose before 73 rows, edit | 11.71 | 14.58 | 18.79 | 78 | 9,347 |

Editing the listing currently remeasures that block. Editing an isolated
prose paragraph with unchanged flow reuses the neighboring listing. The
small numbers here do not characterize repagination of a long book.

### Listing tokens before the shared scanner

Run [code-tokens.mjs](./code-tokens.mjs) with `--bench` under each of
`POSTEXT_ENGINE=wasm` and `POSTEXT_ENGINE=native`. Redirect stdout to
save the public controls and stderr for timing. The 1.149.1 hosts both
use the legacy TypeScript scanner. A timed sample processes nine listings
of sixteen repeated snippets, yielding 617 lines. In 101 trials after
five warmups the two runs measured 1.269 / 2.088 / 2.203 ms and
1.110 / 1.532 / 2.083 ms p50 / p95 / p99 respectively, under shared
load. Both controls have 595 cases (537 supported), 270,952 bytes and
SHA-256 `8c29ee761ac22d86af4353fc71243d964918519e275f87d54685a48eda43b24f`.
The scanner test includes seeded adversarial strings. Require exact
text and classification, even for adjacent runs with the same color.
### Sharing prepared faces and growing the word cache

Use `session_cost` as above. In a separate release build run
`cargo build --locked --release -p postext-engine --example word_cache`
from `rust` and run `target/release/examples/word_cache` with an empty
`PATH`. The second probe measures a fresh cache of distinct EBGaramond
words with a warm registry, checks all glyph advances, ascents and
descents in reverse order, and reports a signature over the metric bits.
The probe source can also be run unchanged against 44dbe22ac.

The first composition in each new session used the following median
**cumulative allocation bytes**. They include the work of the composer.
They are neither peak live bytes nor RSS. Each worker still owns its
own shape plans, variation changes and extent caches. Used immutable
OpenType tables live with the registered face and any current workers.

| Work | Original | Shared tables | Shared tables and small initial cache | Requests before → after |
| --- | ---: | ---: | ---: | ---: |
| Prose | 2,044,546 | 315,738 | 122,202 | 2,627 → 417 |
| One row | 2,009,211 | 280,403 | 86,867 | 2,622 → 412 |
| 73 rows | 2,322,570 | 593,762 | 400,226 | 4,373 → 2,163 |
| Prose and 73 rows | 2,400,861 | 672,053 | 478,517 | 4,679 → 2,469 |

Session creation still uses two requests for 40 bytes. A retained
session's edit to the independent paragraph still uses 78 requests
for 9,347 bytes. Cold and incremental results agree. For this build
the release session probe grew from 5,107,616 to 5,108,976 bytes.
The bundled kernel went from 1,271,570 to 1,284,295 bytes,
or 529,460 to 533,954 deflated.

| Words | Previous bytes | Current bytes | Requests before → after | Metric signature |
| ---: | ---: | ---: | ---: | --- |
| 1 | 196,794 | 3,258 | 5 → 5 | `dfa72bfdea2ce96a` |
| 32 | 198,054 | 4,518 | 11 → 11 | `e68d313411705308` |
| 128 | 201,894 | 32,934 | 13 → 14 | `0fff3fbaace91e0f` |
| 1,000 | 237,734 | 265,382 | 16 → 18 | `680b432ab625a5c4` |
| 5,000 | 753,830 | 781,478 | 19 → 21 | `4e3945657af92b30` |

Start with 64 slots, grow to 512 and then 4,096. Larger tables keep
the previous doubling policy and cap. The extra 27,648 cumulative
bytes at large vocabulary sizes come from the two small intermediate
tables. All five signatures match before and after the change.
Four paired repeats (ABBA twice, 101 samples after five warmups each)
reproduce the allocation medians and signatures. Concurrent video
encoding introduced scheduler stalls in both builds, so do not use
those wall clock samples to claim an interactive latency improvement.

### Shared listing scanner

Build `cargo build --locked --release -p postext-engine --example token_probe`
from `rust`. Feed a saved control from [the host generator](code-tokens.mjs)
to `target/release/examples/token_probe --bench` with an empty `PATH`.
Run the public host command above on the rebuilt packages. All three
use the first sample in each of the same nine grammars, repeated 16
times per grammar, 617 rows per trial, five warmups and 101 samples.

| Timed operation | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| Rust, 5,698 tokens into a retained vector | 0.196 | 0.207 | 0.271 |
| Public `highlightCode`, embedded WASM | 0.328 | 0.802 | 1.446 |
| Public `highlightCode`, Node addon | 0.309 | 0.692 | 0.714 |

The two host measurements also transfer the source and build the
public arrays of rows, strings and classifications. The native sample
measures scanning alone. All correctness comparisons run outside the
timer. These are exploratory runs under shared load, including video
encoding. Recheck on an idle machine before using the difference from
the TypeScript baseline as a performance budget. The embedded WASM
grew from 1,284,295 to 1,308,910 bytes, or 533,954 to 543,933 deflated.
The darwin-arm64 addon grew from 2,114,912 to 2,148,656 bytes.

### Word pictures before embedding them in native exports

Run `POSTEXT_ENGINE=wasm node rust/migration/word-host.mjs <new-dir> --media --bench`
and repeat under `native` with a separate directory. Both use the public
1.x TypeScript writer, the same font file, the repository's two bitmap
fixtures and an in-memory SVG with an explicitly supplied renderer.
No system font discovery. Capture each package before running the native
writer. The timing arrays are [WASM](baseline/word-images-wasm.json) and
[Node addon](baseline/word-images-native.json), from a repeat after the
concurrent encoder finished. Both repeats matched the first capture byte
for byte. The whole host peaked at 274,320 and 236,528 KiB respectively.

Each triplet is p50 / p95 / p99 in ms, using sorted indices 50, 95, 99
of 101 trials after the first export, read and unchanged review. The PNG
case is one page. Publication excludes initial composition. Every timed
export also has to match its untimed counterpart outside the timer.

| Host and design | Publish | Open | Apply |
| --- | --- | --- | --- |
| WASM plain | 1.370 / 2.975 / 3.537 | .425 / 1.067 / 1.394 | .455 / 1.203 / 1.305 |
| WASM book | 1.140 / 1.370 / 1.626 | .394 / .532 / .613 | .417 / .549 / .593 |
| WASM fixed | .596 / .826 / .945 | .470 / .643 / .772 | .468 / .608 / .716 |
| Addon plain | 1.123 / 1.634 / 1.794 | .344 / .499 / .545 | .373 / .589 / .731 |
| Addon book | 1.035 / 1.226 / 1.298 | .363 / .464 / .571 | .378 / .479 / .527 |
| Addon fixed | .519 / .741 / .898 | .440 / .558 / .612 | .431 / .557 / .650 |

Nine cases cover PNG, JPEG, SVG, a crop, two resources sharing a file,
three different files, formatted caption text, a missing file and invalid
bytes. The two hosts agreed on the 27 input records (43,479 bytes,
SHA-256 `4b77b45297823f195b5e437ff834012b64a1ffaaadf52db183b786fd2fca10dd`)
and all 27 packages (310,850 bytes). Before embedding pictures the Rust
writers returned the original text through all 27 legacy reviews, but
all 27 block lists, 18 style projections and 23 media lists differed.

The captured host included the terminal note fix in #2458 and preceded
the signature fix in #2461. Two flow cases accepted three arbitrary
bytes as PNG. In a separate comparison against `31c516003`, only these
two packages lost the invalid media part and changed the main document,
its relationships and the media fingerprint. All 27 inputs, other parts
and unchanged review results are stable. Retain the original controls.

### Native Word pages and images

Build the [Word probe](../crates/engine/examples/word_probe.rs) using
`cargo build --locked --release --all-features -p postext-engine --example word_probe`.
Run the probe with `--bench` and an empty `PATH` on the same saved
inputs. The binary consumed both streams without a JS or Office host.
It writes a package twice and compares the bytes. On the timed cases it
performs 101 additional write, open and unchanged revision cycles.
It checks each output byte sequence and the revision state outside
the timed sections.

| Case and design | Publish ms | Open ms | Apply ms |
| --- | --- | --- | --- |
| PNG plain | .492 / .600 / .657 | .136 / .180 / .201 | .0018 / .0047 / .0074 |
| PNG book | .605 / .786 / .945 | .170 / .217 / .240 | .0022 / .0039 / .0049 |
| PNG fixed | .362 / .430 / .514 | .191 / .224 / .256 | .0021 / .0038 / .0055 |
| Marks plain | .453 / .527 / .624 | .114 / .149 / .179 | .0019 / .0034 / .0048 |
| Marks book | .530 / .657 / .721 | .128 / .168 / .189 | .0020 / .0035 / .0140 |
| Marks fixed | .321 / .416 / .462 | .169 / .211 / .237 | .0018 / .0038 / .0050 |

Entries are p50 / p95 / p99. Raw [image samples](baseline/word-images-rust.json)
and [page samples](baseline/word-pages-rust.json) retain the first layout
and export separately. The complete processes peaked at 33,783,808 and
13,025,280 resident bytes respectively. They include all controls, I/O
and fonts. This is a shared host run. The native `apply` interval reuses
the parsed `WordDocument`. The TS API accepts package bytes and parses
them again. Include open when comparing the cost of applying a new file.
The benchmark does not include composition in the publish samples.

### Word command and session baseline before exposing the writer

At `43cd99eb7` the in-process session returned `unsupported` for all
three Word format names and the Rust CLI rejected `docx` with exit 2.
The TypeScript CLI (Bun 1.4.5, 1.149.1 with the image and map repairs)
wrote all twelve packages below. Each pair is WASM / native accelerator,
`POSTEXT_ENGINE=wasm|native`, using `docx INPUT --variant DESIGN
--no-embed-fonts --offline --json -o OUTPUT`. Use the Lantern ZIP and
the short Markdown in the command comparison. These are single cold
process observations from `timings`, not latency estimates.

| Input | Design | Writer ms | Total ms | Package bytes |
| --- | --- | ---: | ---: | ---: |
| Short | semantic | 11.1 / 7.1 | 223 / 96 | 8,031 / 8,028 |
| Short | formatted | 8.7 / 8.0 | 123 / 98 | 9,790 / 9,791 |
| Short | facsimile | 5.5 / 5.4 | 523 / 212 | 8,296 / 8,293 |
| Lantern | semantic | 93.6 / 84.7 | 204 / 171 | 17,367 / 17,364 |
| Lantern | formatted | 106.9 / 111 | 217 / 197 | 30,882 / 30,882 |
| Lantern | facsimile | 39.2 / 40.9 | 279 / 246 | 30,405 / 30,399 |

The 1.x writer includes creation timestamps and identifiers. Verify
the logical package, review and page contents separately from size.

### Implicit figures and Word tables

Run `word-host.mjs OUTPUT --tables --bench` with `POSTEXT_ENGINE` set
to `wasm` and `native` separately. The fifteen stories include implicit
and repeated references, a figure that requires an explicit block,
mixed scripts, merged and ragged cells and a Markdown pipe table. Both
hosts agreed on 45 packages under `word-package.py`. In the native
pre-change probe 13/15 semantic, 13/15 formatted and 8/15 fixed
packages differed. All 45 could still return unchanged Markdown.
For the Lantern ZIP only the fixed output contained its two picture
parts, table and generated chapter numbers in the initial Rust CLI.

The following p50 / p95 / p99 are writer milliseconds over 101 samples
of `tbl-body` (three rows, two cells per row, caption and surrounding
prose), after a repeatability check. Parsing and applying the review
are timed separately. The Node addon here accelerates the 1.x writer.

| Design | 1.x WASM | 1.x addon | Bytes |
| --- | ---: | ---: | ---: |
| Semantic | 1.314 / 1.941 / 2.652 | 1.207 / 1.777 / 1.965 | 8,885 |
| Formatted | 1.198 / 1.409 / 1.486 | 1.149 / 1.376 / 2.204 | 9,819 |
| Facsimile | 0.834 / 1.155 / 1.267 | 0.732 / 1.048 / 1.157 | 9,104 |

The first release Rust table writer recorded the following times in
the same control with `word_probe --bench` and an empty executable
search path. Each repetition checks output stability. Initial parse,
composition, execution through the CLI and import are outside the writer
sample. The rows are not a benchmark of full table pagination. The
raw [WASM](baseline/word-tables-wasm.json), [Node](baseline/word-tables-native.json)
and [Rust](baseline/word-tables-rust.json) samples also include read and
apply times. The development machine was shared during the runs.

| Design | Rust p50 / p95 / p99 ms | Bytes |
| --- | ---: | ---: |
| Semantic | 0.549 / 0.719 / 0.984 | 8,820 |
| Formatted | 0.592 / 0.692 / 0.785 | 9,717 |
| Facsimile | 0.414 / 0.495 / 0.532 | 9,173 |

### Resource text inside placed tables and figure notes

`word-host.mjs OUTPUT --cells` selects ten additional stories with
strong/emphasis, links, literal code, captions and notes, row rules,
different scripts, alignment, an inline cell image and a 2D span.
Thirty packages agreed across the two 1.x accelerators, including table
grid and cell properties. In the first release candidate the two flow
designs matched the structural checks, but eight fixed pages differed.
The external page comparison found nine different pages, five with
different text. Re-importing all thirty still recovered the chapters.

Before changing the VDT the small `tbl-note-facsimile` measured the
following single observations in milliseconds (layout / export).
WASM 2.73 / 1.24, Node addon 2.43 / 1.97, Rust 0.59 / 0.50.
The Rust output omitted the note and is not a speed comparison.
For `tbl-markup-facsimile`, both original hosts wrote 10,972 bytes
versus 9,304 in Rust, missing mathematical media and inline formatting.

### Selective table rules, cell stacks and named styles

`word-host.mjs OUTPUT --rules` covers 54 additional files in three
designs. The 1.x hosts agree across all 54 structural comparisons.
Before placing selective borders, preserving in-cell hard breaks and
resolving in-cell images, the native development build differed on 22
packages. The same 54 files opened in LibreOffice with 19 page
differences at 144 dpi. All revisited source chapters were unchanged.
Single observations below give layout / publication in ms to identify
the control runs, with no speed inference across profiles.

| Facsimile | 1.x WASM | 1.x N-API | Rust debug | 1.x / Rust bytes |
|---|---:|---:|---:|---:|
| Group and span rules | 2.204 / 1.201 | 1.807 / 1.105 | 23.88 / 3.973 | 9361 / 9342 |
| Three lines | 1.241 / 1.052 | 1.547 / 1.359 | 15.325 / 3.285 | 8998 / 9032 |
| Cell SVG | 1.100 / 1.504 | 1.245 / 1.402 | 12.229 / 3.125 | 10448 / 8944 |

For a release comparison use `--rules --bench` with the 1.x host
and `--bench` with the release Rust probe, as for the table measurements
above. Each record times the writer, excluding layout and the subsequent
read and apply. These are p50 / p95 / p99 in milliseconds from 101
observations after a determinism check. The original 1.x control files
were read again to check all 54 release outputs before reporting the
four fixed-layout timings.

| Facsimile | [1.x WASM](baseline/word-rules-wasm.json) | [1.x Node addon](baseline/word-rules-native.json) | [Rust](baseline/word-rules-rust.json) |
| --- | ---: | ---: | ---: |
| Group and span rules | 0.839 / 1.004 / 1.077 | 0.798 / 0.988 / 1.063 | 0.476 / 0.495 / 0.514 |
| Three lines | 0.608 / 0.805 / 0.845 | 0.550 / 0.695 / 0.813 | 0.390 / 0.412 / 0.427 |
| Partial-width SVG | 0.887 / 1.101 / 1.182 | 0.864 / 1.114 / 1.432 | 0.641 / 0.682 / 0.753 |
| Full-width SVG | 4.600 / 4.837 / 4.935 | 4.550 / 4.780 / 4.838 | 2.844 / 2.975 / 3.117 |

The full-width SVG writes a 1000 × 500 fallback. Its earlier Rust
release wrote 8,956 bytes without that drawing. The new one writes
14,023, compared to 14,658 with the 1.x encoder. See the [independent
pixel and warning checks](CONFORMANCE.md#named-tables-resource-text-and-pictures-in-cells).

### Word command and embedded font baseline

Run [word-command.py](word-command.py) with the existing CLI and the
release native CLI in separate, unused directories. `record` starts
a fresh process per sample. For Rust it clears the environment apart
from an empty executable search path. Both books, three designs and
two embedding settings produced 1,212 runs per host. The scripts keep
the unmodified 1.x review metadata, including generated timestamps.

```sh
python3 rust/migration/word-command.py record "$legacy" wasm "$out/wasm" --samples 101
python3 rust/migration/word-command.py record "$legacy" native "$out/native" --samples 101
python3 rust/migration/word-command.py record "$rust_cli" rust "$out/rust" --samples 101
python3 rust/migration/word-command.py compare "$out/wasm" "$out/rust"
```

Wall p50 / p95 / p99 in ms, including startup, file access and shutdown,
for The Lantern. The JSON arrays additionally record the command's own
total and DOCX stage. The initial Rust command did not implement
embedding, so its repeated default runs are ineligible for that comparison.

| Host | Formatted external | Facsimile external | Facsimile embedded |
| --- | ---: | ---: | ---: |
| [1.x WASM](baseline/word-command-wasm.json) | 246.290 / 261.717 / 270.841 | 294.694 / 305.991 / 309.828 | 330.180 / 340.319 / 354.711 |
| [1.x Node addon](baseline/word-command-native.json) | 225.338 / 245.407 / 265.875 | 259.421 / 265.595 / 266.227 | 287.201 / 294.087 / 297.680 |
| [Rust before embedding](baseline/word-command-rust-before.json) | 7.712 / 8.242 / 9.037 | 18.329 / 18.935 / 20.350 | Missing 8 faces |
| [Rust with font and run fitting](baseline/word-command-rust.json) | 6.920 / 7.723 / 7.889 | 17.132 / 17.577 / 17.810 | 38.916 / 40.162 / 41.018 |

The short Markdown case embeds nine faces in both 1.x hosts. The
first Rust output omitted them. The 1.x neutral design embeds none,
regardless of the flag. Six Lantern comparisons between the two 1.x
hosts differ in review-resource metadata. Do not equate complete
package byte identity with equivalent font parts.

The final native run produced identical bytes on all 101 invocations of
one command per case. The formatted Lantern with eight faces took
30.028 / 31.147 / 31.744 ms including startup. Its DOCX stage alone took
26.848 / 27.880 / 28.226 ms. The facsimile's 31.036 / 31.959 / 32.755 ms
DOCX stage includes packaging those eight faces. These are command
measurements. They do not measure an interactive keystroke or an editor
keeping a session open. See [the rendering and review comparison](CONFORMANCE.md#word-command-authorized-faces-and-fitted-runs)
for the remaining differences.

### Word inspection and conversion baseline

Use the official 1.x CLI executable as `legacy`. Reuse its original
formatted Lantern export from the previous command test. Both reference
hosts produced identical bundles for all nine tracked reader fixtures,
the two-chapter control and the illustrated Lantern, before implementing
native import at the command boundary. For the archive comparison
inspect the manifest, every member's content, warnings, detected styles,
applied and skipped tracking, the verdict and the ordered findings.

```sh
base=$(mktemp -d)
mkdir "$base/inputs"
cp packages/postext/src/word/__fixtures__/*.docx "$base/inputs/"
cp "$out/wasm/lantern-formatted-external.docx" "$base/inputs/lantern.docx"
# Optionally add chapters-semantic.docx from the Word reading protocol as chapters.docx.
for h in wasm native; do
  POSTEXT_ENGINE="$h" node rust/migration/word-inspection.mjs "$base/inputs" > "$base/$h.ndjson"
  POSTEXT_ENGINE="$h" node rust/migration/word-inspection.mjs "$base/inputs" --bench > "$base/$h.times"
  python3 rust/migration/word-convert.py record "$legacy" "$h" "$base/inputs" "$base/$h" \
    --samples 101 --case lantern --case old-book --case old-tracking
done
cmp "$base/wasm.ndjson" "$base/native.ndjson"
python3 rust/migration/word-convert.py compare "$base/wasm" "$base/native"
```

`word-inspection.mjs` excludes ZIP, XML parsing and file I/O and checks
the result on every iteration. `word-convert.py` starts a process per
sample and checks byte stability from the first conversion. Disable
cover generation here to isolate import from layout. Its observations
are [wall, command total, read, convert] in milliseconds. Concurrent
rendering on the first inspection run caused interference at the
tail (old-tracking, WASM host, 0.0085 / 0.0171 / 6.1641 ms). Keep
those samples separate from unloaded host comparisons. Both 1.x hosts
execute the inspection rules in TypeScript.

### Native Word inspection and conversion

Run the previous protocol with all 11 inputs. Retain the reference files.
Build the native inspection probe and CLI in release mode. The former
accepts one complete JSON object per line, checks both reports and
times only inspection. The latter checks all 11 reports and archives.

```sh
(cd rust && cargo build --locked --release --all-features -p postext-engine --example word_inspection)
env PATH='' rust/target/release/examples/word_inspection "$base/inputs" --bench \
  < "$base/wasm.ndjson" > "$base/rust.times"
python3 rust/migration/word-convert.py record "$rust_cli" rust "$base/inputs" "$base/rust" \
  --samples 101 --case lantern --case old-book --case old-tracking
python3 rust/migration/word-convert.py compare "$base/wasm" "$base/rust"
```

Wall p50 / p95 / p99 in milliseconds with a new process every time.
All three cases used 101 samples per host without thumbnail generation.
These measurements include loading the CLI. Keep them separate from a
warm document in an editor.

| Host and raw samples | Illustrated Lantern | Old book | Tracked styles |
| --- | ---: | ---: | ---: |
| [1.x WASM](baseline/word-convert-wasm.json) | 137.790 / 141.437 / 143.151 | 133.224 / 140.020 / 160.444 | 133.928 / 137.549 / 141.048 |
| [1.x Node addon](baseline/word-convert-native.json) | 116.466 / 120.073 / 122.980 | 110.392 / 113.933 / 114.812 | 110.537 / 112.394 / 114.677 |
| [Native Rust](baseline/word-convert-rust.json) | 3.440 / 4.555 / 5.456 | 2.973 / 3.235 / 3.383 | 3.047 / 3.235 / 3.470 |

Warm inspection p50 / p95 / p99 in **microseconds** after five warmups.
The native code returns typed results. The comparator checks their JSON
projection outside the timer. The two legacy hosts run the same JS rules.

| Host | Illustrated Lantern | Old book | Tracked styles |
| --- | ---: | ---: | ---: |
| [1.x WASM](baseline/word-inspection-wasm.ndjson) | 27.458 / 41.625 / 53.750 | 5.500 / 9.709 / 16.959 | 8.042 / 11.458 / 22.791 |
| [1.x Node addon](baseline/word-inspection-native.ndjson) | 27.500 / 44.708 / 205.125 | 5.375 / 8.667 / 10.666 | 8.542 / 11.959 / 15.167 |
| [Native Rust](baseline/word-inspection-rust.ndjson) | 12.583 / 14.791 / 17.250 | 4.375 / 4.500 / 9.000 | 8.791 / 8.917 / 9.125 |

Inspection of the three parsed stories requested 8,701, 3,787 and
8,097 cumulative bytes at the median (101, 51 and 120 allocations).
The tracking control's native median is slightly higher than either
legacy median. Differences below a microsecond in isolation are not
evidence of an application-level regression or improvement.

### Closing column controls

Reuse the [closing column corpus](CONFORMANCE.md#closing-column-balance-and-explicit-column-counts).
Compare the same four controls whose output was already correct before
the change. Five warmups and 101 samples per input. The public hosts
include JS orchestration and the native probe reads the same full
configuration and supplied faces. See `layout_probe` for the timed
boundary. All four hosts agreed on the four pages and 78 lines.

```sh
grep -E '"id":"(2-plain-12|2-pair-12|3-pair-widow-23-3|4-inside-widow-23-3)"' \
  "$out/wasm" > "$out/bench"
for h in wasm native; do
  POSTEXT_ENGINE="$h" node rust/migration/layout-host.mjs --stdin-bench < "$out/bench"
done
env PATH='' rust/target/release/examples/layout_probe --bench < "$out/bench"
```

Wall p50 / p95 / p99 in milliseconds.

| Case | 1.x WASM | 1.x Node addon | Native Rust |
| --- | ---: | ---: | ---: |
| Two columns, plain | 0.518 / 1.283 / 2.007 | 0.495 / 1.219 / 1.849 | 0.089 / 0.093 / 0.096 |
| Two columns, paired | 0.569 / 0.779 / 2.054 | 0.526 / 0.754 / 1.901 | 0.103 / 0.105 / 0.109 |
| Three, paired with widows | 0.566 / 0.823 / 2.074 | 0.584 / 0.783 / 3.344 | 0.108 / 0.114 / 0.138 |
| Four, interior heading with widows | 0.564 / 1.045 / 3.666 | 0.526 / 0.653 / 0.891 | 0.122 / 0.128 / 0.129 |

The prior release probe used a different word cache. Its first two
controls requested 635,603 and 659,846 bytes, versus 166,355 and
190,630 in this run. Do not attribute those savings to column balancing.

### Repeating the face and word cache comparison

Repeat [the allocation experiment](#sharing-prepared-faces-and-growing-the-word-cache)
without concurrent encoding. Four trials per build (ABBA twice), each
with five warmups and 101 samples. The table shows the median of the four
p50 / p95 / p99 measurements in microseconds, not pooled quantiles.

| Work | Original | Shared tables and growable cache |
| --- | ---: | ---: |
| First composition, short row | 164.520 / 168.938 / 223.938 | 45.229 / 47.126 / 59.812 |
| First composition, prose | 177.125 / 196.479 / 353.250 | 56.541 / 59.145 / 75.459 |
| First composition, mixed | 803.208 / 843.042 / 972.687 | 692.625 / 1,211.729 / 1,319.791 |
| Mixed, local edit | 11.583 / 14.229 / 16.833 | 11.750 / 26.749 / 31.354 |
| One distinct word | 4.375 / 4.583 / 5.292 | 1.375 / 1.458 / 2.250 |
| 5,000 distinct words | 9,495.354 / 9,771.625 / 9,815.479 | 9,505.125 / 10,586.751 / 13,454.230 |

The largest benefit is for a fresh small session. Tail latency increased
for mixed and high-vocabulary controls. Keep the allocation and metric
checks as independent signals and retain these slower cases in future
cache experiments.

### Returned Word resource edits before native merging

Use the original exports from [the command baseline](#word-command-and-embedded-font-baseline).
Run against copies generated from the same reference book in a new
directory. Each case tests a dry run, a save and a second dry run.
Four Word runs change. The two changed numbers in one cell produce
separate hunks, so the 1.x reader reports five changes.

```sh
rev=$(mktemp -d)
tool=rust/migration/word-revise.py
for host in wasm native rust; do
  exe=$legacy
  if [ "$host" = rust ]; then exe=$rust_cli; fi
  python3 "$tool" resource_cases "$exe" "$host" "$out/wasm" "$rev/$host" --samples 101
done
python3 "$tool" compare "$rev/wasm" "$rev/native"
python3 "$tool" compare "$rev/wasm" "$rev/rust"
```

The formatted home edition uses 101 cold dry runs. Other cases get a
single functional control. Values in milliseconds, p50 / p95 / p99.
The command stages time different work. The native reader already
decoded XML in its read stage. The initial Rust implementation reported
manual review and never merged resource edits. Its cost cannot serve as
a speedup over a complete import.

| Host | Process wall | Reported edit stage |
| --- | ---: | ---: |
| 1.x WASM | 138.976 / 153.276 / 168.224 | 6.500 / 7.300 / 8.700 |
| 1.x Node addon | 115.277 / 117.965 / 121.685 | 6.100 / 6.600 / 6.700 |
| Rust bcf578fdb, incomplete | 3.927 / 4.384 / 5.433 | 0.041 / 0.052 / 0.069 |

The first run included 27 cases. Both 1.x hosts agreed on all 27 and
Rust differed in all 27. The loose control names a missing file inside
its resource folder. Keep that case and add three more with correct
relative paths. Do not repair the original input in place.

### Returned Word resource edits with native merging

Repeat the same protocol after ADR 050. The three hosts now agree on all
30 cases. The native process wall was 3.734 / 4.345 / 5.285 ms and its
edit stage 0.113 / 0.130 / 0.149 ms. The latter includes real placement
and application, unlike the initial Rust control. The historical corpus
reader and the Markdown review check were also active. Treat these
numbers as process costs under contention. They do not predict a
keystroke latency, and they exclude the time a user spends editing in Word.

Raw [WASM](baseline/word-resource-wasm.json), [Node addon](baseline/word-resource-native.json),
[initial Rust](baseline/word-resource-rust.json) and
[updated Rust](baseline/word-resource-complete.json) samples store pairs
of wall time and internal time in milliseconds. Use only the 101-sample
series for the percentiles. The single controls include loader warmup.

### Placed resource text before field carets

At the repository root with the 1.x packages built, run the two
reference hosts and pass the same resources and config to Rust. All
aliases point to the checkout's Lora Regular. A missing face invalidates
the run. Each timed story uses five warmups and 101 batches of 64 sweeps
over every placed line center, excluding layout and serialization.

```sh
geo=$(mktemp -d)
for host in wasm native; do
  POSTEXT_ENGINE=$host node rust/migration/resource-geometry.mjs > "$geo/$host"
  POSTEXT_ENGINE=$host node rust/migration/resource-geometry.mjs --bench > "$geo/$host-bench"
done
cmp "$geo/wasm" "$geo/native"
(cd rust && cargo build --locked --release --all-features -p postext-engine --example resource_geometry)
reader=rust/target/release/examples/resource_geometry
env PATH='' "$reader" < "$geo/wasm" > "$geo/rust"
env PATH='' "$reader" --bench < "$geo/wasm" > "$geo/rust-bench"
python3 rust/migration/resource-geometry.py "$geo/wasm" "$geo/rust"
```

Microseconds per query for `tbl-body`, seven points, p50 / p95 / p99.
A 1.x segment lookup starts with the lines of a known field. The initial
Rust hit starts with a page and returns the owning object. Neither query
provides an insertion point within the field. The chapter timing on this
story measures a miss.

| Path | Segment or object | Chapter caret |
| --- | ---: | ---: |
| [1.x WASM](baseline/resource-wasm.ndjson) | 0.137 / 0.206 / 0.336 | 0.262 / 0.526 / 0.602 |
| [1.x addon](baseline/resource-native.ndjson) | 0.139 / 0.167 / 0.243 | 0.229 / 0.510 / 0.561 |
| [Rust](baseline/resource-before.ndjson) | 0.017 / 0.017 / 0.018 | 0.013 / 0.013 / 0.013 |

Both hosts agree on all 43 stories. The baseline comparator exits 1.
All 274 lines have matching text, page and baseline, with 274 center
hits. One box differs. The `$x^2$` inline formula in `tbl-markup` cell
3,0 occupies 33.621467 layout units in 1.x and 17.633333 in Rust. On
the caption and note of `tbl-figure-note` the 1.x chapter caret returns
offset zero. The native chapter query returns no position. Neither
reference result denotes a field offset. Keep all three differences
visible until the corresponding contract and implementation agree.

### Cursor positions inside a field

Use the [same commands and sampling](#placed-resource-text-before-field-carets).
All 274 centers now resolve to the right occurrence of the right field.
The Rust probe also resolves each stop back to a source position and a
stroke. Python independently computes UTF-16 lengths from the original
field slices for all 2,088 positions. All three original differences
remain in the output.

Compare the first Rust implementation with a revision that merges coincident
edges before constructing the output and sweeps the source only once. The
two emit byte-identical probe results. Alternate order over four pairs of
release processes (AB, BA, AB, BA). Median of the four batch percentiles,
microseconds per query on `tbl-body`. Allocation columns are calls and
requested bytes averaged over all seven points. The timings exclude
composition, page transport and serialization.

| Implementation | Request | p50 / p95 / p99 | Calls | Bytes |
| --- | --- | ---: | ---: | ---: |
| Initial | Point to caret | 0.296 / 0.307 / 0.354 | 2 | 571 |
| Compact | Point to caret | 0.288 / 0.310 / 0.351 | 2 | 571 |
| Initial | All stops on one line | 0.393 / 0.409 / 0.433 | 5.14 | 5,749 |
| Compact | All stops on one line | 0.322 / 0.338 / 0.420 | 4 | 1,991 |

[Paired observations](baseline/resource-queries.json) include every story.
Initial unpaired runs [before](baseline/resource-post.ndjson) and
[after](baseline/resource-compact.ndjson) include a p99 increase, from
0.399 to 0.733 µs for all stops on the same line. The paired measurements
support a smaller allocation footprint. They do not establish an
improvement to tail latency.

### Placed resource frames before sizing and turns

Extend the [line probe](#placed-resource-text-before-field-carets) with
two resources, inline and floating positions, one and two columns, a
vertical flow, both quarter turns, fractional and metric widths, and
five alignments. Map a point through resourceBlockToPage and then
flowToPage. A body rectangle is relative to the block origin unless
there is an explicit resource frame. The baseline uses both physical
coordinates of the start of the line. Compare the body text before
and after the object independently of the object.

```sh
frames=$(mktemp -d)
for host in wasm native; do
  POSTEXT_ENGINE=$host node rust/migration/resource-geometry.mjs --placement > "$frames/$host"
  POSTEXT_ENGINE=$host node rust/migration/resource-geometry.mjs --placement --compose > "$frames/$host-times"
done
cmp "$frames/wasm" "$frames/native"
(cd rust && cargo build --locked --release --all-features -p postext-engine --example resource_geometry)
reader=rust/target/release/examples/resource_geometry
env PATH='' "$reader" < "$frames/wasm" > "$frames/rust"
env PATH='' "$reader" --compose < "$frames/wasm" > "$frames/rust-times"
python3 rust/migration/resource-geometry.py "$frames/wasm" "$frames/rust"
```

Before ADR 052 the reference hosts agree on all 120 documents and 708
resource lines. Rust differs in 96 documents. In 73 there is at least
one physical layout difference. In 23 more only the chapter caret
differs. Compare the 600 lines with counterparts and report the 108
unmatched lines separately. Among the 600, 322 advance boxes and 322
baseline points differ. Frame, page, warning, body, text and chapter
results overlap. The initial Rust run cannot represent the cost of a
complete turned or vertical layout.

Five warmups and 101 compositions on each of five documents per host.
Each iteration starts at buildDocument or Engine::compose with loaded
source and fonts. Exclude font registration, project opening, transport
and queries. Microseconds, p50 / p95 / p99, with raw samples for other
cases and native allocation counters in the linked files.

| Engine | Full inline table | Centered 40% table |
| --- | ---: | ---: |
| [1.x WASM](baseline/placement-wasm.ndjson) | 431 / 1,121 / 1,863 | 181 / 223 / 398 |
| [1.x Node addon](baseline/placement-native.ndjson) | 425 / 1,105 / 2,618 | 184 / 245 / 530 |
| [Native baseline](baseline/placement-baseline.ndjson) | 419 / 438 / 502 | 348 / 367 / 396 |

Use these numbers to track regressions under the same workload. The
1.x builds share process caches while each Rust call starts an independent
composition. Tests of persistent sessions have their own protocol.

### Placed resource frames after sizing and turns

Repeated the [same five cases](#placed-resource-frames-before-sizing-and-turns)
with both release executables in A B B A order without rebuilding the
inputs. [All 20 rows](baseline/placement-frames.ndjson) include call and
byte counts. Values below are microseconds per complete composition,
p50 / p95 / p99, in execution order. Each cell represents 101 samples.

| Case | Before | Frames | Frames | Before |
| --- | ---: | ---: | ---: | ---: |
| Full inline table | 449 / 807 / 899 | 457 / 584 / 965 | 468 / 700 / 862 | 461 / 823 / 864 |
| Clockwise table | 440 / 724 / 887 | 492 / 843 / 909 | 521 / 784 / 992 | 446 / 634 / 862 |
| Two columns, counterclockwise | 448 / 810 / 897 | 500 / 672 / 991 | 510 / 872 / 963 | 457 / 798 / 915 |
| Centered 40% table | 366 / 563 / 735 | 383 / 650 / 696 | 380 / 687 / 875 | 370 / 401 / 637 |
| Upright figure in vertical text | 229 / 376 / 534 | 249 / 281 / 386 | 244 / 467 / 578 | 229 / 435 / 510 |

The inline controls keep the same allocation counts. A turned table
now reserves a sheet, increasing allocation calls from 833 to 886 in
one column. The vertical figure adds 176 calls and 142,428 allocated
bytes. The baseline misplaced those objects. Keep this cost visible
when optimizing the solver. These are small standalone projects and
do not establish a bound on book pagination or editing latency.

### Word publication before placement projection

Apply the [resource placement controls](#placed-resource-frames-before-sizing-and-turns)
to the [Word host](word-host.mjs). Both legacy engines produce the same
source contracts and equivalent packages on the 120 cases in all three
designs. The Rust probe also opens and applies the unmodified timed
outputs in memory. Sample columns are publish, open and apply in
milliseconds. The 1.x apply function reopens the input. For comparison
of publishing alone, use the first value in each of 101 warm samples.
These rows exclude project loading and page composition.

```sh
out=$(mktemp -d)
for host in wasm native; do
  POSTEXT_ENGINE=$host node rust/migration/word-host.mjs "$out/$host" --placement --bench > "$out/$host.json"
done
cmp "$out/wasm/cases.ndjson" "$out/native/cases.ndjson"
python3 rust/migration/word-package.py "$out/wasm" "$out/native"
(cd rust && cargo build --locked --release --all-features -p postext-engine --example word_probe)
env PATH='' rust/target/release/examples/word_probe "$out/rust" --bench \
  < "$out/wasm/cases.ndjson" > "$out/rust.json"
python3 rust/migration/word-package.py "$out/wasm" "$out/rust"
```

Positioned publication in milliseconds, p50 / p95 / p99. Raw files
retain all timed cases including plain and book designs.

| Engine | Counterclockwise table | Clockwise image |
| --- | ---: | ---: |
| [1.x WASM](baseline/word-frames-wasm.json) | 0.993 / 1.483 / 1.645 | 0.749 / 1.122 / 1.296 |
| [1.x Node addon](baseline/word-frames-native.json) | 0.999 / 1.697 / 2.021 | 0.671 / 0.960 / 1.272 |
| [Rust before projection](baseline/word-frames-before.json) | 0.444 / 0.460 / 0.468 | 0.368 / 0.387 / 0.427 |

Before ADR 053, 84/360 packages differ. In 40 only the configuration
digest differs. Another 36 have different drawing anchors or rotation,
including eight with misplaced table content. The other eight use the
wrong section or table width in a multi-column flowing story. Treat
the baseline as incomplete work.

### Spine and break defaults before regional resolution

The 40 divergent Word configuration digests led to an independent
comparison at the style boundary. The 174 controls cover direction
and script tags, vertical text, explicit overrides, comic reading
order, four CJK regions, Korean defaults and grid pagination.

```sh
out=$(mktemp -d)
for host in wasm native; do
  POSTEXT_ENGINE=$host node rust/migration/page-defaults.mjs > "$out/$host"
done
cmp "$out/wasm" "$out/native"
(cd rust && cargo build --locked --release -p postext-engine --example page_defaults)
env PATH='' rust/target/release/examples/page_defaults --bench < "$out/wasm" > "$out/diff" 2> "$out/times"
```

The reference hosts agree. Before regional resolution, 157 configurations
differ. The overlapping counts are 94 spine edges, 84 sets of CJK
rules, 46 balancing flags, 30 body directions, 12 widow controls and
seven orphan controls. Compare the effective flags and CJK settings
without the computed dimensions of a grid. The [release baseline](baseline/page-defaults-before.json)
is 27.695 / 28.612 / 29.116 ms per batch of 174 complete style
resolutions, p50 / p95 / p99, 101 samples after five warmups. Excludes
reading records, comparisons and article pagination. The reference
probe builds an empty document to obtain its resolved settings.

### Spine and break defaults after regional resolution

Compared 02e0078d3 and 6332fc9c0 against the same input in A B B A order.
[Raw timings](baseline/page-defaults-regional.ndjson) include 101 samples
of each 174-configuration batch after five warmups. Other CPU-intensive
work was running on the reference machine, including during parts of the
first pair. These runs show shared-host variability. Do not compare them
to the earlier quieter baseline to infer a change in throughput.

| Run | Differences | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| Before | 157 | 56.275 | 74.361 | 87.923 |
| Regional | 0 | 55.238 | 80.154 | 100.518 |
| Regional | 0 | 53.052 | 71.687 | 75.127 |
| Before | 157 | 53.588 | 69.287 | 90.993 |

The corrected settings cost about 0.30–0.32 ms per resolution at the
batch median under this load. Changes in tail timing are larger than
the difference in medians. These runs do not establish a speedup.

### Adjacent column reservations

[Two paired passes](baseline/placement-groups.json) compare 2631ed095 and
516c3c807 on the same M4 under concurrent video encoding. Build
`resource_geometry` in release with all features at each revision.
Using today's fixtures, run `resource-geometry.mjs --placement` with
each of `--groups`, `--bands` and `--spans`. Take the five inputs named
in the ledger in order. The old timing harness only selects five
literal names. Replace the top-level `id` with the ledger's `selector`
before feeding the same lines to both builds with `--compose`. No
project bytes or document settings change. Run A, B, B, A using a
fresh process, empty PATH and five warmups followed by 101 timed
compositions per input. The ledger preserves source IDs and selector
names separately. Use the complete unmodified controls for parity.

| Scenario | Median calls A → B | Median requested bytes A → B | Median µs A (two runs) | Median µs B (two runs) |
| --- | ---: | ---: | ---: | ---: |
| Three columns, automatic | 968 → 841 | 292803 → 220190 | 645 / 868 | 698 / 865 |
| Four columns, head, two covered | 1219 → 779 | 547943 → 214661 | 918 / 535 | 820 / 776 |
| Four columns, foot, three covered | 914 → 876 | 230760 → 230394 | 582 / 845 | 656 / 462 |
| Closing table between paragraphs | 978 → 969 | 237738 → 237330 | 1030 / 1012 | 983 / 971 |
| Page-wide picture | 631 → 624 | 193902 → 194454 | 445 / 239 | 437 / 334 |

Allocation counts and volumes repeated in both trials. The one-page
picture case requests 552 more bytes. The old reader placed the stories
incorrectly. A 34.59 one-minute load average, differing p95/p99 and
interleaved medians do not support a latency improvement claim.

### Word publication after placement projection

Repeat [the original measurement](#word-publication-before-placement-projection)
with the same inputs. [Native results](baseline/word-frames-result.json)
include both flow designs, import and apply. These are warmed publish
times from 101 iterations after composing the two-sheet input.

| Positioned export | Bytes | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| Counterclockwise table | 9377 | 0.461 | 0.556 | 0.622 |
| Clockwise image | 9711 | 0.377 | 0.507 | 0.554 |

These medians exceed the earlier incomplete projection by 0.017 and
0.009 ms. The runs were not paired and the machine was busy encoding
other content. Do not treat either delta as an isolated effect.

### Literal Markdown tables before review projection

Repeat [the Word controls](#word-publication-before-placement-projection)
with `--pipe --bench`. Thirteen stories cover a table on its own,
neighbors, captions and explicit IDs, alignment, short rows, rich
content, escapes, links, line breaks, repetition, wrapping and Unicode.
Both legacy hosts agree on all 39 packages. Native c8b779d73 differs
in 23 packages, including all 13 facsimiles. The original 39 renders
have equal page counts and sizes, eight text differences and 15 pixel
differences with LibreOffice 26.8.2.2 at 144 dpi. Preserve these inputs.

| Publisher, standalone facsimile | Bytes | p50 / p95 / p99 ms |
| --- | ---: | ---: |
| [1.x WASM](baseline/word-pipe-wasm.json) | 8633 | 1.427 / 4.779 / 6.571 |
| [1.x Node addon](baseline/word-pipe-native.json) | 8633 | 1.530 / 10.721 / 15.860 |
| [Native before](baseline/word-pipe-before.json) | 8394 | 0.336 / 0.405 / 0.492 |

Each measurement uses 101 calls with the layout already built. The
machine was under load and the native result lacks cell bookmarks.
The columns do not establish an equivalent-work speedup.

### Placement under lighter load

[Two more ABBA rounds](baseline/placement-paired.json) use the same
two column binaries, stored as `frames2` and `widecol` in order of
revision, and the same two Word binaries as the projection check.
The later one-minute load average was 5.53. Use the same CLI and
profiles as above. For Word, pass just the two timed facsimile inputs
in fixture order. Each trial starts a fresh process. Four trials of
101 calls give 404 publish samples per build per case. These pooled
samples use nearest-rank percentiles. The column probe retains one
set of percentiles per trial, so its summary uses the median of the
four trial medians.

| Facsimile | Before p50 / p95 / p99 ms | Projected p50 / p95 / p99 ms |
| --- | ---: | ---: |
| Counterclockwise table | 0.435 / 0.500 / 0.590 | 0.443 / 0.536 / 0.664 |
| Clockwise image | 0.366 / 0.413 / 0.470 | 0.353 / 0.398 / 0.471 |

Column timings in µs for the five stories in [the earlier order](#adjacent-column-reservations)
were 433.4, 415.4, 376.5, 481.4, 203.1 before and 409.0, 382.5,
378.9, 488.2, 212.8 after. The allocation counts and volumes in the
original comparison are unchanged in these repeats. Avoid extrapolating
whole-book or interactive latency from these static controls.

### Literal Markdown tables after review projection

The [same controls](#literal-markdown-tables-before-review-projection)
now include six cell bookmarks in the standalone facsimile.
[Native results](baseline/word-pipe-after.json) are 8,699 bytes and
0.380 / 0.464 / 0.498 ms for p50 / p95 / p99 publication. The 305
extra bytes are in a compressed package with review information. These
measurements have no claim to a speedup over the incomplete output.

## Formula geometry before native painting

On the reference M4 at 4a7964396, the two 1.149.1 hosts produced
identical geometry for 1,040 expressions (2,339 uses, 255 distinct
displays). The ordered run includes two duplicate label errors. Both
hosts use MathJax in JS for this operation. The native backend in the
second column selects the Node addon for the available kernels only.
Rust composed **zero** formula objects and all 1,040 pages differed.
Its raw-source timings quantify the previous work and cannot count
as a speedup.

| Operation | Node + WASM | Node + addon | Rust release |
|---|---:|---:|---:|
| Renderer init, ms | 44.210 | 42.890 | unavailable |
| Formula, cleared cache, ms | .394 / 2.713 / 6.111 | .398 / 2.575 / 5.459 | unavailable |
| Immediate repeat, µs | .667 / 1.625 / 2.833 | .667 / 1.708 / 2.667 | unavailable |
| Markdown through VDT, ms | .907 / 5.190 / 9.526 | .893 / 5.100 / 9.715 | .233 / .479 / .674 |
| Page process peak RSS, KiB | 694304 | 681856 | 8768 |

Triples are nearest-rank p50/p95/p99 over distinct expressions, once
in corpus frequency order. Formula runs use 16 px, a 20 px inline cap,
480 px display measure and 17,872 flattened paths. The page pass adds
surrounding words with the shared Lora test face and 300 × 400 pt
pages. Timings exclude face registration and JSON I/O. Peak memory
includes that overhead and is process-wide. The release page probe
(5,329,376 bytes) used 8,233 / 8,971 / 9,280 allocations and requested
832,905 / 964,370 / 1,084,871 bytes per page operation. Neither process
peak nor requested bytes measure retained document storage.

```sh
# Use the math-input stream from math-cases.py above.
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" node rust/migration/math-geometry.mjs \
    < "$work/math-input" > "$work/geo-$backend"
  POSTEXT_ENGINE="$backend" node rust/migration/math-page.mjs \
    < "$work/math-input" > "$work/m-page-$backend"
done
compare=rust/migration/math-geometry-diff.py
python3 "$compare" "$work/geo-wasm" "$work/geo-native"
python3 "$compare" --page "$work/m-page-wasm" "$work/m-page-native"
cargo build --manifest-path rust/Cargo.toml --release -p postext-engine --example math_page
/usr/bin/time -l rust/target/release/examples/math_page \
  < "$work/m-page-wasm" > "$work/m-page-rust"
python3 "$compare" --page "$work/m-page-wasm" "$work/m-page-rust"
```

The comparator prints the differing input indices and fields, reports
distributions on stderr and exits unsuccessfully on any divergence.
The page grid uses hundredths of a pixel. Standalone dimensions allow
1e-8 px, view boxes 1e-7 units and outline coordinates 1e-6 units.

### Standalone native math

The Rust release example reads the same 1,040 records from stdin.
It measures two stages separately. The first includes parsing,
placement and destruction of the expression tree. The second visits
the retained ink and builds path strings and their colors. The
combined measurement ends before serializing the result record.
Unlike the JS comparison it does not also produce an HTML SVG tree.
The legacy runs exercise their installed 1.149.1 public API. The
combined times describe work for these clients, not the same set of
internal stages. [Ordered samples](baseline/math-geometry.json) on the
reference M4, in ms unless noted.

| Stage | p50 | p95 | p99 |
|---|---:|---:|---:|
| Native source through immutable placement | .003292 | .022583 | .051917 |
| Native path projection | .045875 | .347708 | .627125 |
| Native combined | .049833 | .369209 | .664458 |
| Native placement allocation requests | 37 | 238 | 475 |
| Native placement requested bytes | 8,000 | 75,672 | 199,111 |
| Node + WASM cleared renderer | .393792 | 2.713166 | 6.110792 |
| Node + addon cleared renderer | .398084 | 2.575417 | 5.459125 |

The standalone release probe occupies 1,196,272 bytes on disk and
peaked at 5,128,192 resident bytes in this process. The packaged
glyph index, metrics and outlines occupy 525,898 bytes, plus 6,624
bytes of operator data and the delimiter constants compiled from
Rust. There is no separate runtime font loader or per-process math
initialization step. The probe does not exercise a page or font
registration. Compiling it requires Cargo only.

```sh
# Use the same input and host files as above.
cargo build --manifest-path rust/Cargo.toml --release -p postext-engine --example math_geometry
probe=rust/target/release/examples/math_geometry
/usr/bin/time -l env PATH="" "$probe" < "$work/math-input" > "$work/geo-rust"
python3 rust/migration/math-geometry-report.py "$work/geo-wasm" "$work/geo-native" "$work/geo-rust"
python3 rust/migration/math-geometry-diff.py "$work/geo-wasm" "$work/geo-rust"
```

The final command reports the two repeat-label errors on the ordered
stream. Run each of these comparisons separately to test resolution
in an isolated scope and the additional structural matrix. Remove
`--isolate` to test each full ordered corpus at that size, with the
same visible two differences.

```sh
for size in small screen print
do
  python3 rust/migration/math-geometry-cases.py "$size" --isolate \
    < "$work/math-input" > "$work/$size"
done
node rust/migration/math-structures.mjs > "$work/structures"
for test in small screen print structures
do
  for backend in wasm native
  do
    POSTEXT_ENGINE="$backend" node rust/migration/math-geometry.mjs \
      < "$work/$test" > "$work/$test-$backend"
  done
  PATH="" "$probe" < "$work/$test" > "$work/$test-rust"
  python3 rust/migration/math-geometry-diff.py "$work/$test-wasm" "$work/$test-native"
  python3 rust/migration/math-geometry-diff.py "$work/$test-wasm" "$work/$test-rust"
done
```

### Native page equations and tagged export

Repeat the 1,040 page stream from the standalone math section, with a
fresh process, release profile, Lora test registrations and the same
M4 reference machine. All 1,040 changed from raw source in the native
baseline to measured equations. All match the original host projection.
The word “page” here means opening and composing a small Markdown control
into the VDT. It does not include rasterization or extraction of paths.

| Page probe | p50 | p95 | p99 |
|---|---:|---:|---:|
| Native page with equations, ms | .213458 | .264334 | .297959 |
| Allocation requests | 8,221 | 8,539 | 8,842 |
| Requested bytes | 830,194 | 910,562 | 1,041,216 |

The executable grew to 6,033,264 bytes. The process peaked at 9,469,952
resident bytes with an empty PATH. The earlier raw-source and host
numbers are above. Rerunning the same candidate under concurrent load
gave .223333 / .543000 / .721458 ms. Do not treat the small reduction
from the raw-source median as a throughput guarantee.

Use 101 successive PDF exports of `90-inline-0` after the first export
from an already composed document. Figures include writing an in-memory
byte buffer and exclude writing it to disk. RSS covers the whole 22-case
process including font preparation, layout, other exports and I/O.

| PDF path | p50 ms | p95 ms | p99 ms | PDF bytes | Peak RSS bytes |
|---|---:|---:|---:|---:|---:|
| Previous Rust, literal source only | .127250 | .230250 | .285167 | 11,828 | 10,420,224 |
| Rust with equation paths and tags | .354167 | .524166 | .594792 | 16,861 | 10,747,904 |
| 1.x host with WASM after curve fix | 8.989416 | 14.340084 | 17.883333 | 16,857 | 405,913,600 |
| 1.x host with addon after curve fix | 7.944625 | 11.933875 | 17.975542 | 16,857 | 363,560,960 |

The faster old Rust result failed the equation contract. The two host
rows run the TypeScript PDF writer. They are not measurements of a
Rust PDF writer through a binding. The pre-integration probes can be
rebuilt with the engine at `cc2b6531f` and the current fixture drivers.

```sh
# The math_geometry binary is built in the previous section.
POSTEXT_ENGINE=wasm node rust/migration/math-geometry.mjs \
  < rust/migration/math-rows.ndjson > "$work/rows-wasm"
PATH="" rust/target/release/examples/math_geometry \
  < rust/migration/math-rows.ndjson > "$work/rows-rust"
python3 rust/migration/math-geometry-diff.py "$work/rows-wasm" "$work/rows-rust"
node rust/migration/math-page-controls.mjs > "$work/editions"
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" node rust/migration/math-page.mjs \
    < "$work/editions" > "$work/editions-$backend"
  POSTEXT_ENGINE="$backend" node rust/migration/pdf-host.mjs \
    "$work/eq-$backend" --equations --bench > "$work/eq-$backend.json"
done
cargo build --manifest-path rust/Cargo.toml --release -p postext-engine --example math_page
PATH="" rust/target/release/examples/math_page < "$work/editions-wasm" > "$work/editions-rust"
python3 rust/migration/math-geometry-diff.py --page "$work/editions-wasm" "$work/editions-rust"
cargo build --manifest-path rust/Cargo.toml --release -p postext-engine --all-features --example pdf_probe
PATH="" rust/target/release/examples/pdf_probe "$work/eq-rust" --bench \
  < "$work/eq-wasm/cases.ndjson" > "$work/eq-rust.json"
python3 rust/migration/pdf-equations.py "$work/eq-wasm" "$work/eq-native"
python3 rust/migration/pdf-equations.py "$work/eq-wasm" "$work/eq-rust"
python3 rust/migration/pdf-validate.py "$work/eq-wasm/cases.ndjson" "$work/eq-rust" "$VERAPDF"
# These strict checks report the residual differences described in CONFORMANCE.md.
python3 rust/migration/pdf-diff.py "$work/eq-wasm" "$work/eq-rust"
python3 rust/migration/pdf-paint.py "$work/eq-wasm" "$work/eq-rust"
```

### Word equation baseline (ADR 057)

With page equations in `a0535c7de` and the previous Word adapters, 53 of
72 packages differed on one or more projections. All 24 facsimiles had
a difference. The 1.x hosts agree on all projections. Use the same M4
setup, 101 successive exports per case, nearest-rank p50/p95/p99 in ms.
The first column measures an inline Pythagorean identity. The second
measures 21 occurrences in a paragraph. Both columns exclude composition.

| Writer | Inline | Repeated |
|---|---:|---:|
| 1.x with WASM | .800 / 1.394 / 1.738 | 1.352 / 1.678 / 3.072 |
| 1.x with addon | .709 / 1.283 / 1.922 | 1.294 / 1.733 / 2.598 |
| Previous Rust, missing positioned drawings | .338 / .685 / .782 | .516 / .767 / .963 |

```sh
for b in wasm native
do
  POSTEXT_ENGINE=$b node rust/migration/word-host.mjs "$work/word-eq-$b" --equations --bench \
    > "$work/word-eq-$b.json"
done
cargo build --manifest-path rust/Cargo.toml --release --locked -p postext-engine --all-features --example word_probe
PATH="" rust/target/release/examples/word_probe "$work/word-eq-rust" --bench \
  < "$work/word-eq-wasm/cases.ndjson" > "$work/word-eq-rust.json"
python3 rust/migration/word-package.py "$work/word-eq-wasm" "$work/word-eq-native"
python3 rust/migration/word-package.py "$work/word-eq-wasm" "$work/word-eq-rust"
```

### Standalone Office Math baseline (ADR 058)

Before extending the editable writer, call the public 1.x converter and
the existing Rust converter without measuring a page or writing a ZIP.
Inputs are ordinary TeX and the display flag. Use 22 half-points for
both. Compare XML trees including whitespace, properties and slot order.
Count literal XML matches separately. The public 1.x call returns null
when it cannot express the source. Keep these records in the denominator
and measure the additional display-tag API separately at the package level.

| Input | Records | 1.x conversions | Rust exact before | XML differences before |
|---|---:|---:|---:|---:|
| Book expressions | 1,040 | 992 | 476 | 564 |
| Structural controls | 429 | 420 | 132 | 297 |
| Tagged rows | 6 | 0 | 0 | 6 |

The WASM and addon hosts agree on every record. The original Rust
probe is 638,672 bytes. During simultaneous video encoding its release
p50/p95/p99 was .007708 / .053834 / .126333 ms per book expression.
The overloaded host tails exceeded 100 ms. Treat these numbers only as
a record of the initial run. Repeat all timings together without the
competing jobs before making any claim about speed.

```sh
# Use math-input from the formula baseline.
node rust/migration/math-structures.mjs > "$work/structures"
cp rust/migration/math-rows.ndjson "$work/rows"
cargo build --manifest-path rust/Cargo.toml --release --locked -p postext-engine \
  --features publication --example word_math
for cases in math-input structures rows
do
  for backend in wasm native
  do
    POSTEXT_ENGINE="$backend" node rust/migration/word-math.mjs \
      < "$work/$cases" > "$work/omml-$cases-$backend"
  done
  PATH="" rust/target/release/examples/word_math < "$work/$cases" > "$work/omml-$cases-rust"
  python3 rust/migration/word-math-diff.py "$work/omml-$cases-wasm" "$work/omml-$cases-native"
  python3 rust/migration/word-math-diff.py "$work/omml-$cases-wasm" "$work/omml-$cases-rust"
done
```

The return path uses the 72 corrected scientific packages
(`--equations --raster`), 60 general packages (`--raster`)
and 14 pre-existing writer and Sandbox fixtures. The two 1.x readers
agree on all 146 records. Native import before ADR 058 reads all 146
and preserves the mapped review results, but differs in 20 fields.
Both the single and split projections of ten files lose a sum or
integral, change the brace and missing right delimiter of cases, or
expose layout tabs and a number as body text. The five stories are
`eq-sum`, `eq-integral`, `eq-cases`, `eq-label` and `eq-colour`
in both editable styles.

```sh
POSTEXT_ENGINE=wasm node rust/migration/word-host.mjs "$work/general-with-png" \
  --raster > "$work/general-with-png.json"
POSTEXT_ENGINE=wasm node rust/migration/word-return.mjs \
  "$work/word-eq-wasm" "$work/general-with-png" "$work/return-eq" > "$work/return-eq.json"
cargo build --manifest-path rust/Cargo.toml --release --locked -p postext-engine \
  --features publication --example word_import_probe
python3 rust/migration/word-return-diff.py "$work/return-eq" > "$work/eq-ids"
PATH="" rust/target/release/examples/word_import_probe "$work/return-eq" --bench \
  < "$work/eq-ids" > "$work/eq-reads"
python3 rust/migration/word-return-diff.py "$work/return-eq" "$work/eq-reads" \
  --timings "$work/eq-reads.json"
```

### Standalone and editable Office Math after ADR 058

The isolated replay uses the same Apple M4 host, release profile, 1,040
ordered book expressions and no concurrent encoding jobs. Both Node
hosts use the public 1.x converter with [#2468](https://github.com/drnachio/postext/issues/2468).
They measure **JS and MathJax** on both backends. Selecting N-API or WASM
for other Postext stages does not turn this converter into a native
implementation. The native process reads JSON lines outside the timed
conversion and runs with `PATH=""`. The distribution is across different
expressions, including rejections. Compare the original with the updated
controls separately.

| Converter | Exact results | p50 / p95 / p99 ms | Process peak MiB | Probe bytes |
|---|---:|---:|---:|---:|
| Node, WASM host | 1,040 | .185500 / 1.474541 / 3.140625 | 312.48 | — |
| Node, native host | 1,040 | .187167 / 1.435584 / 2.995041 | 308.50 | — |
| Rust before ADR 058 (`c7b3db2bf`) | 476 | .013875 / .074000 / .157541 | 4.94 | 638,672 |
| Rust including review hash | 1,040 | .008791 / .052459 / .112291 | 4.81 | 691,296 |
| Rust standalone | 1,040 | .004708 / .031292 / .064625 | 3.50 | 616,464 |

The last two executions produce byte-identical fragments or the same
no-result as the corrected host. The instrumented version performed
the XML parse and fingerprint needed for a mapped Word review on
every direct conversion. The engine now does this only for
mapped documents. The process peaks include the driver, runtime and
IO. The executable sizes are for the specific examples. The earlier
Rust version accepted nine more expressions in aggregate, with
missing, extra and structurally different equations. Comparing time
alone would obscure that distinction.

Repeat the `--equations --raster` capture above with `--bench` and
use the same 101-sample publication loop in `word_probe`. Each row uses
one fixed input and an already prepared manuscript or page composition.
Numbers are p50 / p95 / p99 in milliseconds, including package encoding.

| Writer | Inline plain | Repeated plain | Repeated facsimile | Process peak MiB |
|---|---:|---:|---:|---:|
| WASM host | 1.280 / 1.920 / 2.163 | 2.712 / 3.309 / 3.685 | 1.358 / 1.625 / 1.708 | 394.80 |
| Native host | 1.312 / 1.804 / 2.260 | 2.604 / 3.230 / 3.778 | 1.249 / 1.551 / 1.589 | 371.69 |
| Rust before the facsimile fix | .429 / .502 / .617 | .525 / .546 / .559 | .488 / .506 / .569 | 11.45 |
| Rust with drawn pages, before ADR 058 | .426 / .453 / .491 | .533 / .577 / .641 | .933 / .962 / 1.012 | 14.53 |
| Rust with drawn pages and editable structures | .557 / 1.046 / 1.431 | .516 / .538 / .588 | .944 / .994 / 1.067 | 14.73 |

53, 27 and 0 of the 72 packages differ on the structural projection
in those Rust builds respectively. The original fixed-page writer
omitted equation ink. The repeated facsimile grows from 8,804 to
15,707 bytes. The corresponding host file is 14,080 bytes. The
higher tail for the plain inline input relative to the intermediate
Rust writer is visible. This measurement does not establish a general
speedup over that revision.

For the 8,893-byte formatted matrix file use the 146-file reader
command above. Both native builds run on the **same host file**.
The first stage opens and reads the package. The second imports the
parsed story as a single chapter. Applying a review includes reopening.

| Reader | Read p50 / p95 / p99 ms | Import p50 / p95 / p99 ms | Review p50 / p95 / p99 ms |
|---|---:|---:|---:|
| WASM host | .316 / .386 / .409 | .011 / .019 / .025 | .336 / .424 / .454 |
| Native host | .297 / .372 / .387 | .015 / .024 / .027 | .316 / .396 / .414 |
| Rust before ADR 058 | .134 / .134 / .137 | .0055 / .0058 / .0066 | .137 / .140 / .146 |
| Rust after ADR 058 | .133 / .137 / .140 | .0057 / .0060 / .0064 | .137 / .140 / .156 |

The previous reader failed 20 field checks elsewhere in this run.
The current reader matches all 146 records. For the independent
[controls without review maps](CONFORMANCE.md#editable-office-math-adr-058),
the previous reader differed on 766 of 1,484 inputs. Use only a
fully matching run when establishing a future regression threshold.

### Editing an inline equation

[Pre-change samples](baseline-math/) from `37b485eab` on the same M4,
2026-12-20. Each forced page of the original editing control now has a
second paragraph `The rule $x^2 + 1$ is used here.`. Replace the final
digit inside the delimiters with `2` and alternate 101 times at 75% of
the book. One process per size and backend. Keep the one-column setting,
two faces, font checksum, source length, caret coordinates, timing and
allocation methodology above. Initialize math before host composition.
This deliberately isolates a short local edit with unchanged flow and
one repeated formula, not a representative scientific book.

| Pages | TS + WASM edit p50 / p95 / p99 | TS + addon edit p50 / p95 / p99 | Rust edit p50 / p95 / p99 | Rust requests/edit | Rust MB requested/edit |
| ---: | --- | --- | --- | ---: | ---: |
| 100 | 9.340 / 14.663 / 23.295 | 9.000 / 12.522 / 14.139 | 0.576 / 0.618 / 0.668 | 9,773 | 1.22 |
| 500 | 49.192 / 57.674 / 65.447 | 48.187 / 56.391 / 63.698 | 2.993 / 3.328 / 3.510 | 48,249 | 6.03 |
| 1,000 | 113.931 / 128.108 / 135.721 | 113.571 / 131.182 / 149.686 | 6.439 / 6.883 / 7.447 | 96,335 | 12.05 |
| 5,000 | 1397.018 / 1479.678 / 1491.516 | 1472.87 / 1576.87 / 1611.24 | 35.742 / 36.268 / 37.031 | 480,517 | 61.18 |

All three paths agreed before and after the edit, including the line
fields defined above, one equation per page, TeX, advance, width, height,
ascent and depth at 0.01 px. Final incremental and clean pages agree in
Rust. Verify diagnostics separately. The TS preflight count includes the
small process-colour page numbers. The Rust probe checks composition
diagnostics and does not run press preflight. The TS probes rebuild the
JS result with a warm measurement cache and layout tapes. Some of the
largest host samples overlap development builds. A difference between
the two accelerators on this experiment is not a backend ranking.

The Rust session measured one paragraph and reused all other pages,
but all 404 edits still took a publication pass. All 404 speculative
previews returned `None`. Ignore their timings. The allocator counts
include reallocations and measure requested bytes, not retained size.
The 5,000-page Rust process held 118.8 MiB after layout and peaked at
230,560 KiB including verification. The corresponding host RSS values
after layout were 750.5 MiB (WASM) and 709.4 MiB (addon).

After building both host accelerators, run from the root with a new
directory. The regular benchmark requires one parsed and measured block,
one damaged page and an available, flow-preserving preview per edit.
Only for replaying this baseline at the preceding engine revision, pass
`--allow-publication` to the Python command.

```sh
sh rust/migration/measure-math-edit.sh /tmp/postext-edit-equations
# For a Rust-only replay against the two frozen host results
(cd rust && cargo build --release --locked -p postext-engine --example native_bench)
python3 rust/migration/measure-native.py /tmp/postext-edit-rust --math-references rust/migration/baseline-math
python3 rust/migration/report.py /tmp/postext-edit-rust
```

[Native results with local equation composition](results/inline-math/)
using the same release profile. All latency columns in the next table
are **microseconds** except full composition (ms). Counts are medians.
The commands and frozen controls are the same as above.

| Pages | Full ms | Edit p50 / p95 / p99 µs | Preview p50 / p95 / p99 µs | Requests/edit | Bytes requested/edit | RSS MiB |
| ---: | ---: | --- | --- | ---: | ---: | ---: |
| 100 | 2.906 | 7.625 / 9.334 / 19.416 | 6.709 / 7.459 / 14.750 | 166 | 28,199 | 9.2 |
| 500 | 10.619 | 8.000 / 8.792 / 12.334 | 6.916 / 7.125 / 8.459 | 189 | 29,806 | 18.0 |
| 1,000 | 21.765 | 8.125 / 8.333 / 13.625 | 6.917 / 7.125 / 9.125 | 200 | 29,621 | 29.0 |
| 5,000 | 107.283 | 8.250 / 8.750 / 12.334 | 7.167 / 7.459 / 10.875 | 228 | 32,765 | 118.2 |

404/404 edits used the paragraph path, each with one damaged page,
one block parsed and measured and all other pages retained. All 404
reverse previews preserved flow. Both host digests match for every
size. The original plain-text controls still pass, independently of
the new scenario. At 5,000 pages the peak including verification was
226,240 KiB. These results include ordinary development activity.
The four-millisecond hypothesis holds on this input. The test does
not measure model updates in an editor, drawing, renumbering,
typesetting a large matrix or extensive reflow.

### Session object projection

[Pre-change N-API](baseline/objects-node.json) and
[WASM](baseline/objects-wasm.json) from commit `37b485eab`, protocol 1.
Run `node rust/migration/session-objects.mjs "$module" --baseline`
with the release add-on and WASM module. Supply the program in this
revision and an engine from before the projection change. The same
M4 and Node 24.22.1 were used for 101 queries per operation after one
composition. Some host benchmarks ran concurrently. Encoded sizes
are UTF-8 bytes after decoding a response and serializing its value
again with `JSON.stringify`. Exclude that serialization, hashing and
assertions from the measured round trip. Timing units here are µs.

| Projection | JSON bytes | N-API p50 / p95 / p99 | WASM p50 / p95 / p99 |
| --- | ---: | --- | --- |
| Summary | 199 | 2.833 / 7.209 / 17.834 | 5.583 / 11.958 / 24.583 |
| Page | 6,966 | 89.500 / 109.875 / 218.750 | 134.209 / 193.791 / 740.917 |
| Page with glyphs | 12,906 | 161.500 / 202.292 / 258.167 | 222.417 / 284.208 / 370.125 |
| One line with glyphs | 2,591 | 20.708 / 23.833 / 37.125 | 28.416 / 32.375 / 110.959 |

Both backends returned identical hashes. The detailed projection
exposed neither of the two equations, none of the six source column
indexes, no table rule pattern and no letter spacing. That is a
coverage baseline, not a reference for the fields to add.

[Updated N-API](results/inline-math/objects-node.json) and
[WASM](results/inline-math/objects-wasm.json) agree on the response
hashes, the two expressions, all six source columns, the rule pattern
and letter spacing. Run the same probe without `--baseline`. The last
row additionally serializes the retained presentation tree. No other
operation in this table generates MathML.

| Projection | JSON bytes | N-API p50 / p95 / p99 µs | WASM p50 / p95 / p99 µs |
| --- | ---: | --- | --- |
| Summary | 199 | 2.875 / 6.791 / 14.459 | 5.584 / 11.792 / 24.334 |
| Page | 7,571 | 96.500 / 116.833 / 218.125 | 146.500 / 276.375 / 716.333 |
| Page with glyphs | 14,513 | 175.167 / 220.292 / 262.250 | 242.834 / 299.500 / 339.500 |
| One line with glyphs | 3,111 | 24.292 / 28.083 / 35.625 | 34.250 / 37.792 / 87.750 |
| One equation with MathML | 732 | 6.792 / 12.209 / 38.375 | 10.125 / 13.750 / 23.292 |

### Retained sessions editing equations

Run `node rust/migration/session-bench.mjs "$module" "$n" --math` for each
[session build](../crates/session/README.md) and size. See the [samples](results/inline-math/)
for cold init, open, hit, block lookup, summary, version, HTML export
and verification as well as the latencies below. The same 101 local
edits, previews, work counts and fingerprints as the [direct Rust test](#editing-an-inline-equation)
are required. Verification retrieves every page with glyphs before and
after the loop. It is not part of edit time. Latencies after the full
column are **microseconds**. Peak includes verification and HTML.

| Pages | Binding | Full ms | Edit p50 / p95 / p99 µs | Preview p50 µs | Nearest p50 µs | Layout RSS MiB | Peak MiB |
| ---: | --- | ---: | --- | ---: | ---: | ---: | ---: |
| 100 | N-API | 2.291 | 17.583 / 23.000 / 48.959 | 13.000 | 5.042 | 59.9 | 75.1 |
| 100 | WASM | 26.656 | 31.917 / 37.459 / 55.125 | 23.333 | 8.250 | 127.0 | 166.6 |
| 500 | N-API | 11.511 | 17.500 / 23.875 / 36.042 | 12.625 | 4.875 | 69.6 | 97.4 |
| 500 | WASM | 60.788 | 30.333 / 38.834 / 1039.417 | 21.417 | 8.083 | 154.0 | 178.7 |
| 1,000 | N-API | 21.511 | 17.833 / 24.042 / 180.417 | 12.833 | 4.875 | 80.2 | 141.1 |
| 1,000 | WASM | 93.058 | 29.417 / 35.708 / 48.916 | 21.250 | 8.000 | 165.3 | 215.7 |
| 5,000 | N-API | 111.702 | 18.666 / 27.166 / 224.833 | 13.500 | 4.916 | 171.5 | 396.2 |
| 5,000 | WASM | 281.598 | 30.708 / 39.625 / 54.916 | 21.792 | 7.958 | 234.7 | 504.3 |

The 500-page WASM p99 of 1.039 ms is retained. The slowest two
observations are too few to attribute a cause. The first verification
walk of 5,000 pages took 1,120 ms through the add-on and 1,525 ms in
WASM, compared with query latencies in microseconds. An interactive
client should fetch visible regions. The fixed HTML export was
70,250,789 bytes in both runs. These are times at the JavaScript
boundary with the publication retained in Rust. They exclude editor
and screen updates.

### PVDT v1 before a native object codec

[WASM host](baseline/compact-wasm.json) and
[add-on host](baseline/compact-native.json) at da47cf779. Same M4
and Node 24.22.1. Both use the TS writer and reader with the selected
layout kernels. Build both accelerators and the JS package. Run
`POSTEXT_ENGINE=wasm POSTEXT_THREADS=1 node --max-old-space-size=8192 rust/migration/compact-host.mjs /tmp/compact-wasm --baseline`
and repeat using `native` and a different new directory. Redirect
stdout to a new file to retain all 101 timings per operation. Startup,
composition, final value comparison, I/O and digesting are external to
the samples. Each decode includes its own frame verification. Each host
process visits all cases in the same order. Times in this table are
milliseconds. No cases were dropped.

| Pages | Frame bytes | TS + WASM encode p50 / p95 / p99 | Decode p50 / p95 / p99 | TS + addon encode p50 / p95 / p99 | Decode p50 / p95 / p99 |
| ---: | ---: | --- | --- | --- | --- |
| 100 | 273,589 | 1.834 / 2.129 / 2.177 | 1.233 / 1.710 / 2.294 | 1.903 / 2.194 / 2.322 | 1.227 / 1.657 / 1.850 |
| 500 | 1,317,190 | 8.990 / 10.133 / 10.387 | 5.783 / 6.082 / 6.340 | 9.020 / 9.419 / 10.070 | 5.790 / 7.191 / 7.269 |
| 1,000 | 2,622,695 | 18.201 / 20.952 / 22.839 | 13.996 / 16.153 / 17.760 | 18.122 / 21.034 / 26.034 | 13.880 / 15.778 / 16.392 |
| 5,000 | 13,115,415 | 100.833 / 120.726 / 125.126 | 70.562 / 90.843 / 95.218 | 98.316 / 117.325 / 126.067 | 69.809 / 89.946 / 96.749 |

All nine frames match between host selections. Additional inputs
cover rich flow and notes, math and a table, Arabic verse, vertical
ruby, nonfinite numbers and extension properties. The eight
ordinary frames round-trip. Both readers lose the leading U+FEFF in
a key and a value, drop an own data property, and return a dependent
byte view for the Node Buffer input in `edge`. See
[#2470](https://github.com/drnachio/postext/issues/2470). The 5,000-page
sample has 10,000 blocks, 25,637 interned strings, 675,105 f64s and
957,786 delta integers. Peak process RSS including verification was
1,129,056 KiB (WASM) and 1,123,856 KiB (add-on).

### Native PVDT v1 archive access

Run the host capture above first, using a fresh destination for each
backend. The measurement harness requires both reference manifests to
agree with the input bytes. On the reference M4 use Rust 1.99.0 release
and Python 3.14. The driver monitors a separate executable per fixture
with an empty PATH. It needs POSIX wait4, ps and Python 3.11 or later.
Neither Python nor the host codec is linked into that executable.

```sh
(cd rust && cargo build --locked --release -p postext-engine --example compact_probe)
for mode in fresh reuse; do
  extra=""
  if [ "$mode" = reuse ]; then extra=--reuse; fi
  python3 rust/migration/measure-compact.py "$frames" "$results/$mode" $extra
  for kernel in wasm native; do
    POSTEXT_ENGINE="$kernel" POSTEXT_THREADS=1 \
      node rust/migration/compact-read.mjs "$results/$mode"
  done
done
```

`frames` names either folder of nine host-produced .pvdt files.
`results` must exist without either child directory. Each row has
101 observations including the first allocation. The sample includes
the call and allocation requests, excluding destruction of the returned
object, comparison, file I/O and process launch. Open verifies and
scans a complete frame and builds a directory. Page and block read one
item three quarters through that directory. Decode has no dependency
on the directory and validates the input again. Encode rebuilds all
streams and the checksum. These are **archive** operations, separate
from composing a document or projecting a newly composed snapshot.

| Pages | Index p50 / p95 / p99 ms | One page, µs | One block, µs | Full decode, ms | Encode, ms | RSS after index / process peak, MiB |
| ---: | --- | --- | --- | --- | --- | --- |
| 100 | 0.605 / 0.664 / 0.699 | 1.917 / 1.959 / 2.667 | 1.041 / 1.042 / 1.083 | 0.695 / 0.723 / 0.779 | 1.124 / 1.157 / 1.190 | 2.4 / 6.5 |
| 500 | 2.912 / 3.002 / 3.183 | 1.958 / 2.000 / 3.000 | 1.041 / 1.083 / 1.583 | 3.396 / 3.472 / 4.491 | 5.416 / 5.540 / 5.692 | 3.5 / 23.0 |
| 1,000 | 5.800 / 5.911 / 5.942 | 2.208 / 2.292 / 2.667 | 1.167 / 1.209 / 1.333 | 6.826 / 7.186 / 7.949 | 10.894 / 11.275 / 11.746 | 5.0 / 42.2 |
| 5,000 | 29.048 / 29.450 / 29.577 | 1.958 / 2.000 / 2.500 | 1.041 / 1.084 / 1.125 | 34.641 / 36.223 / 47.212 | 54.918 / 57.868 / 64.604 | 16.5 / 186.0 |

The table uses [reusable storage](results/compact/reuse-rust.json).
The [same executable with fresh outputs](results/compact/fresh-rust.json)
took 42.896 / 44.423 / 47.343 ms to decode and 57.687 / 59.179 / 64.021 ms
to encode the largest frame. Reusing the buffers improved the medians
but left similar tails. Peak RSS over the full 101 repeated operations
fell from 746.8 to 186.0 MiB. The OS high-water mark includes allocator
behavior and the final correctness pass. It is not a live-heap measure.
The release probe with instrumentation was 534,304 bytes.

On the first decode of that frame both modes request 127,200,100 bytes
in 495,457 calls. The next decode into the same tree requests 1,071,820
bytes in nine calls. Encoding goes from 112 requests for 80,469,058
bytes to one for 819,208. The first page and block use 57 and 30
allocations. The second read of each using the same output needs zero.
Changes to the object shape or string count can grow the buffers again.
For provenance the [first experimental reader](results/compact/first-rust.json)
was measured before introducing reusable storage. Use the paired runs
of the current executable above for reproducible comparisons.

### PVDT before retained session access

The ABI 1 modules from da47cf779 cannot accept a compact archive. The
[WASM](baseline/session-compact-wasm.json) and
[Node](baseline/session-compact-native.json) controls contain 101
observations per input. Run `node rust/migration/compact-bindings.mjs
MODULE FRAMES --baseline` with either pre-extension module and the
original nine PVDT files. The harness asserts that the capability is
absent, stages each entire file and checks for a configuration error.
This measures staging, dispatch and a small error response only. On
the reference M4 the 5,000-page case took 0.409 / 0.513 / 0.629 ms
for WASM and 0.273 / 0.392 / 1.251 ms for Node at p50 / p95 / p99.
A capabilities call in the same process took 3.917 / 5.459 / 10.167
and 3.166 / 3.334 / 3.833 µs respectively. Do not subtract these
samples from end-to-end timings or label them successful archive reads.

### Retained PVDT sessions

After building the [three session artifacts](../crates/session/README.md)
and the release probe, repeat the host capture and use its folder of
nine frames. The binding script takes a session module, independently
of the 1.x kernel selected to verify its output. Example on macOS, with
`frames` pointing to the input directory and `results` a new folder:

```sh
mkdir "$results"
python3 rust/migration/measure-compact.py "$frames" "$results/rust" --retained
POSTEXT_ENGINE=native POSTEXT_THREADS=1 node rust/migration/compact-bindings.mjs \
  /tmp/postext-session.node "$frames" > "$results/session-native.json"
POSTEXT_ENGINE=wasm POSTEXT_THREADS=1 node rust/migration/compact-bindings.mjs \
  rust/target/wasm32-unknown-unknown/release/postext_session.wasm "$frames" \
  > "$results/session-wasm.json"
python3 rust/migration/compact-bindings.py rust/target/release/libpostext_session.dylib \
  "$frames" "$results/rust/compact-rust.json" "$results" > "$results/session-python.json"
```

Each case opens the archive 101 times (including copying input and
validation). It then uses the last index to return **binary value
frames** for the three-quarter page and block, and requests a complete
checksummed rebuild. Each operation has 101 samples. The JS and Python
calls include dispatch and returning owned host bytes. Direct Rust
includes encoding the selected value but excludes the host boundary.
The 5,000-page case returns 2,624 bytes for the page and 1,440 for the
block. The earlier borrowed timings above end before encoding anything.
All cells below give p50 / p95 / p99. Full results include the 100, 500
and 1,000-page cases, startup, bytes and control calls.

| 5,000 pages | Open ms | Page µs | Block µs | Rebuild ms | Peak MiB |
| --- | --- | --- | --- | --- | ---: |
| [Rust](results/compact/retained/compact-rust.json) | 30.161 / 31.255 / 32.126 | 17.292 / 20.167 / 24.375 | 10.375 / 10.917 / 13.167 | 104.342 / 107.646 / 113.649 | 761.2 |
| [Node](results/compact/retained/session-native.json) | 30.754 / 31.438 / 31.776 | 19.000 / 21.583 / 26.666 | 11.792 / 12.375 / 14.750 | 110.982 / 112.682 / 118.653 | 1,305.7 |
| [WASM on Node](results/compact/retained/session-wasm.json) | 52.686 / 53.371 / 54.403 | 26.541 / 28.792 / 33.917 | 16.042 / 16.542 / 18.416 | 155.980 / 162.285 / 181.385 | 538.7 |
| [Python](results/compact/retained/session-python.json) | 31.421 / 32.134 / 33.469 | 22.708 / 23.958 / 32.875 | 15.125 / 15.541 / 16.167 | 110.487 / 118.711 / 132.576 | 804.8 |

A direct Rust sample creates a new process per input. The others reuse
a process sequentially, with process-wide peaks taken before independent
1.x value checks. The OS counts runtime and allocator behavior. Each full
Rust request makes 495,560 allocation requests for the largest archive.
These figures precede any reuse of an already rebuilt document.

### Repeated full PVDT requests

Run the [same commands](#retained-pvdt-sessions) at 3a18708d4 for the
uncached control and again after enabling per-archive reuse. The table
separates the first complete request on the 5,000-page case from the
distribution of **all 101** requests on the final retained archive.
All requests return an owned 13,115,415-byte result, including the Rust
probe. The caller of the Rust API can instead borrow the result without
the copy. The first call always runs the full decoder and writer.

| Backend | First before / after, ms | All requests after, p50 / p95 / p99 ms | Process peak before / after, MiB |
| --- | --- | --- | --- |
| [Rust](results/compact/memo/compact-rust.json) | 117.155 / 122.882 | 0.249 / 0.406 / 0.458 | 761.2 / 211.5 |
| [Node](results/compact/memo/session-native.json) | 121.945 / 122.810 | 1.081 / 1.643 / 2.058 | 1,305.7 / 462.3 |
| [WASM on Node](results/compact/memo/session-wasm.json) | 282.244 / 286.730 | 0.711 / 1.199 / 1.404 | 538.7 / 567.8 |
| [Python](results/compact/memo/session-python.json) | 130.478 / 133.814 | 0.667 / 0.778 / 1.375 | 804.8 / 262.2 |

The first sample did not improve. The WASM process high-water mark
increased by 29.1 MiB in this run. One sample of startup or peak memory
cannot establish a causal regression. Direct Rust requests for the first
delivery used 495,561 allocation calls and 219,712,753 bytes. The next
request used a single allocation of exactly the response size. These
savings apply only when the caller asks again for the same immutable
document. Page and block requests still encode independent values.

### IDML reading and conversion before migration

At fdf2e743d the TypeScript package coordinates both modes, uses fflate
for the parts and its own XML reader. The configured Postext accelerator
does not make the reader native. Build `postext`, its kernel add-on
and `postext-idml`. Run from the repository root with a new destination
for each profile. The [fixture driver](idml/host.mjs) writes detailed
projections locally, and emits digests and raw timings on stdout.

```sh
mkdir "$controls"
for mode in wasm native; do
  POSTEXT_ENGINE="$mode" POSTEXT_THREADS=1 node --max-old-space-size=8192 \
    rust/migration/idml/host.mjs "$controls/$mode" > "$controls/read-$mode.json"
done
diff -qr "$controls/wasm" "$controls/native"
```

Measurements use the reference M4 and Node 24.22.1. Each of the eight
cases has 101 samples per operation, including the first. For a concise
corpus comparison sum equal sample indexes across cases for each
operation, sort the 101 totals and select indexes 50, 95 and 99 (ms).
These are aggregate samples over sequential per-case measurements,
not an interleaved file batch. Loading files, recording fields and
digest comparisons are external to these timers. Operations overlap
in scope, so their times should not be added.

| Operation | [WASM host](baseline/idml/read-wasm.json) p50 / p95 / p99 | [N-API host](baseline/idml/read-native.json) p50 / p95 / p99 |
| --- | --- | --- |
| Open package, including host eager XML inflation | 4.455 / 5.748 / 8.377 | 4.324 / 5.194 / 6.006 |
| Read complete authoring model | 16.214 / 17.343 / 18.960 | 15.969 / 16.869 / 19.299 |
| Locate items, transforms and content boxes | 0.293 / 0.497 / 0.719 | 0.293 / 0.379 / 0.711 |
| Resolve all named styles | 0.053 / 0.064 / 0.083 | 0.053 / 0.064 / 0.085 |
| Format top-level paragraphs and runs | 6.839 / 7.357 / 8.363 | 6.949 / 7.437 / 7.667 |
| Resolve swatches, full and 50% | 0.070 / 0.108 / 0.133 | 0.071 / 0.108 / 0.133 |
| Establish reading order | 0.177 / 0.218 / 0.302 | 0.184 / 0.295 / 0.447 |
| Inspect document | 0.651 / 0.797 / 0.983 | 0.635 / 0.791 / 0.964 |
| Convert retained model to book | 9.808 / 11.190 / 15.247 | 10.310 / 13.102 / 16.164 |
| Import directly from bytes | 37.914 / 39.426 / 40.476 | 37.920 / 40.528 / 42.349 |

Imports of the two modules took 94.566 and 94.871 ms respectively.
Process peak RSS including verification was 439,152 and 505,152 KiB.
The JS API does not expose a count or volume of allocator requests.

### IDML output before a native writer

Use the nine compact documents from the PVDT v1 baseline above.
Keep the PVDT digest check enabled for both host controls. Build
`postext-idml` alongside `postext`, then run in a new directory.

```sh
controls=$(mktemp -d)
for backend in wasm native; do
  POSTEXT_ENGINE=$backend POSTEXT_THREADS=1 node --max-old-space-size=8192 \
    rust/migration/idml/publish.mjs "/tmp/compact-$backend" "$controls/$backend" \
    > "$controls/write-$backend.json"
done
diff -qr "$controls/wasm" "$controls/native"
```

Host code from 1.149.1 on the same M4 and Node 24.22.1. Each sample
measures `idmlDocument` over a retained document. Decoding the VDT,
checking determinism, reopening and hashing the package are outside
the operation. Each cell gives p50 / p95 / p99 in ms, using indexes
50, 95 and 99 of 101 sorted values including the first call.

| Pages | IDML bytes | [TS + WASM](baseline/idml/write-wasm.json) | [TS + N-API](baseline/idml/write-native.json) | [N-API repeat](baseline/idml/write-native-repeat.json) |
| ---: | ---: | --- | --- | --- |
| 100 | 134,605 | 18.739 / 20.233 / 22.517 | 20.391 / 28.069 / 35.195 | 20.262 / 32.465 / 45.815 |
| 500 | 637,663 | 113.877 / 119.628 / 126.905 | 121.082 / 251.261 / 317.199 | 122.314 / 132.210 / 135.957 |
| 1,000 | 1,265,289 | 238.693 / 247.389 / 253.749 | 238.367 / 245.184 / 251.558 | 264.638 / 283.535 / 294.750 |
| 5,000 | 6,325,309 | 1755.188 / 1849.036 / 1945.582 | 1870.534 / 3184.469 / 6435.836 | 1864.087 / 2107.798 / 2326.861 |

The initial add-on run overlapped compiler activity. The repeat ran
without concurrent builds. All three raw series are retained. The tails
are sensitive to host load. Module startup measured 91.736 / 102.389 /
140.960 ms and process peak RSS reached 1,055,056 / 1,169,696 /
1,142,912 KiB in column order. Peak includes control generation. JS
allocation counts and volumes are unavailable. These are measurements
of the TypeScript exporter under two kernel configurations.

### Native IDML directory, design map and resources

Build with `cd rust && cargo build --release --locked -p postext-engine --example idml_probe`.
From the repository root pass one fresh control directory from the host
reader run above to `python3 rust/migration/idml/measure.py "$controls/wasm" "$controls/rust"`.
[Raw readings before optimizing ownership](baseline/idml/design-rust.json)
use the same M4, 101 samples and sum-by-index method as the read controls.
Each archive has a separate process with an empty PATH. File I/O, output
projections and verification are outside the timers. The two resource
calls take a retained package. Style queries borrow computed properties
and build the chains and paths on demand with a cache initially empty.

| Eight files | p50 / p95 / p99 ms | Median allocation requests | Median requested bytes |
| --- | --- | ---: | ---: |
| ZIP index and MIME type | 0.0187 / 0.0324 / 0.0534 | 382 | 33,130 |
| Design map | 2.0210 / 2.5000 / 3.1052 | 33,845 | 3,567,092 |
| Graphic, fonts, styles, preferences | 7.5868 / 9.1147 / 15.8070 | 138,808 | 14,864,307 |
| Resolve all named styles | 0.0197 / 0.0321 / 0.0419 | 665 | 37,560 |

The measurement binary occupied 831,312 bytes. Largest resident
sample with the styles retained was 6,733,824 bytes and peak including
output was 8,768 KiB. Allocation counters measure requests, including
reallocations. They do not measure live memory. These phases exclude
spread and story parsing. Compare only the style query against its
corresponding 1.x operation at this stage.

### Transferring IDML properties to the model

[Same probe after moving the XML values](baseline/idml/design-moved-rust.json).
No control changed. Styles and preferences now take ownership of their
attribute maps and property subtrees. Plain text leaves no longer
allocate a traversal stack. On the same eight documents, the resource
phase took 6.6567 / 7.4815 / 8.4520 ms at p50 / p95 / p99. Its median
fell 12.26% and it requested 94,755 allocations (−31.74%) totaling
12,307,960 bytes (−17.20%). Largest retained sample 6,340,608 bytes,
peak 8,368 KiB, binary 830,944 bytes. Times describe this run. The
request counts measure the direct effect of removing copies. Directory,
design, resources and all computed style fields still matched exactly.

### Owned IDML model

The [first complete read](baseline/idml/model-first-rust.json) added
`Document::read_with` on the original input bytes to the eight-case
probe. The sum-by-index p50 / p95 / p99 was 21.8721 / 25.6975 /
27.2819 ms, with 192,833 allocation requests and 25,306,208 requested
bytes at p50. Largest RSS at the resident marker was 9,928,704 bytes,
peak 9,936 KiB, binary 1,133,680 bytes. The process also visits the
partial entry points before timing a fresh full read. Cargo runs the
probe as a separate executable only during development. Applications
call the library in process.

### Reopening 1.x IDML jobs

The following measures reading from bytes, with no VDT composition,
writing, conversion to Markdown, export or JSON timing. Use the
directories written by `publish.mjs`. The Node scripts check all three
frozen writer manifests. Rust runs once per file with an empty PATH,
while each Node process visits all 19 cases. Output validation checks
every field against the two digest-verified control sets.

```sh
models=$(mktemp -d)
for backend in wasm native; do
  POSTEXT_ENGINE=$backend POSTEXT_THREADS=1 node --max-old-space-size=8192 \
    rust/migration/idml/reopen.mjs "$controls/$backend" "$models/$backend" \
    > "$models/reopen-$backend.json"
done
diff -qr "$models/wasm" "$models/native"
python3 -B rust/migration/idml/reopen.py "$controls/wasm" "$models/wasm" "$models/rust" \
  > "$models/reopen-rust.json"
```

Initial sample of 11 observations including the first. Each pair is
median / maximum milliseconds. The machine was shared with unrelated
rendering tasks, so retain these observations as a check of scale.
The sample is too small to estimate p99. For 101 observations add
`--long` to both Node commands and `--iterations 101` to Python.

| Pages | [TS + WASM](baseline/idml/reopen-wasm.json) | [TS + N-API](baseline/idml/reopen-native.json) | [Rust](baseline/idml/reopen-rust.json) | Rust p50 requests / bytes | Rust peak KiB |
| ---: | --- | --- | --- | --- | ---: |
| 100 | 18.638 / 37.538 | 9.184 / 13.450 | 7.775 / 11.431 | 59,037 / 8,535,921 | 10,224 |
| 500 | 45.088 / 69.444 | 40.958 / 66.768 | 36.997 / 43.725 | 284,465 / 40,934,099 | 33,568 |
| 1,000 | 77.141 / 91.538 | 89.546 / 102.167 | 69.132 / 92.373 | 566,229 / 81,407,156 | 63,488 |
| 5,000 | 398.094 / 503.011 | 449.530 / 541.799 | 327.057 / 397.104 | 2,820,260 / 402,949,079 | 342,528 |

Peak includes serialization for checking. Node process peaks across all
19 models were 825,504 and 938,176 KiB respectively, including retained
earlier values and the JS runtime. Differences in process lifetimes
preclude a direct memory savings estimate.

### IDML measurements under concurrent rendering

A sequential repeat of the eight-file controls coincided with a
substantial increase in machine load. The one-minute load average was
17.57 before the [WASM host](baseline/idml/read-busy-wasm.json), 153.06
before [Rust](baseline/idml/read-busy-rust.json), 139.53 before the
[N-API host](baseline/idml/read-busy-native.json) and 85.61 at the end.
Sum-by-index read p50 / p95 / p99 in that order was 272.614 / 549.718 /
730.007 ms, 283.078 / 544.834 / 600.108 ms and 213.560 / 464.797 /
589.058 ms. The two sets of 96 host projections and the checked native
fields remained unchanged. Retain the timing series as evidence of
interference. They are unsuitable for a performance threshold.

### Isolating the IDML writer

Before writing the native producer, both 1.x backends projected the
same nine frozen PVDT publications into 33,038 display items across
6,606 pages. The [add-on](baseline/idml/display-native.json) and
[WASM](baseline/idml/display-wasm.json) manifests agree byte for byte
on the nine writer inputs, 62,497,227 bytes in all. These counts refer
to each publication once. The existing 19 writer jobs reuse the five
short publications with two additional policies each.

To regenerate into a new directory, run `POSTEXT_ENGINE=wasm
POSTEXT_THREADS=1 node rust/migration/idml/display.mjs "$frames"
"$displays"` with the compact controls and repeat with `native` in
a separate directory. Keep both out of the checkout. The adapter verifies
both PVDT source digests and derives the display items and furniture
boundary without grouping text, assigning masters or choosing styles.
Time the writer after deserializing this test input. Include projection
in an end-to-end benchmark from a native snapshot.

### IDML reading after the concurrent workload ended

The M4 run below used the same eight Adobe inputs, the same writer
jobs and 101 observations per operation. The host engines still run
the TypeScript reader. `native` in a host filename means Node with
the N-API accelerator. Rust is a separate release executable running
with an empty PATH. Timing excludes output serialization. These
observations are from a developer machine after the concurrent video
workload finished. The one-minute load average fell from 14.63 to
11.80 during the eight-input series and 11.80 to 5.13 during the
large-file repeat. Compare with the busy run above before drawing
conclusions about tail latency.

For the eight files, sum matching observation indices across files,
then use the nearest rank for p50, p95 and p99. All times are in ms.
The [WASM host](baseline/idml/read-quiet-wasm.json) measured
16.714 / 18.397 / 20.403. The [N-API host](baseline/idml/read-quiet-native.json)
measured 16.699 / 18.125 / 21.583. [Rust](baseline/idml/read-quiet-rust.json)
measured 13.634 / 14.482 / 15.524 with 192,833 allocation requests
and 25,306,208 requested bytes at the median. Native query medians
on the same eight models were 0.0068 for geometry, 0.0138 for story
order, 0.9427 for paragraph and character formats and 0.9099 for
inspection. Index construction has only one sample per input.
The native probe was 1,351,456 bytes. These measurements cover the
reader and queries only. They imply no layout or writer speedup.

Run the 19-package commands above with `--long` for both Node commands
and `--iterations 101` for the Python comparator. Every field of
the reopened models matched both controls. Timings are p50 / p95 / p99
in ms per file. The four sizes are one document design with repeated
content. Earlier raw runs are unchanged.

| Pages | [TS + WASM](baseline/idml/reopen-quiet-wasm.json) | [TS + N-API](baseline/idml/reopen-quiet-native.json) | [Rust](baseline/idml/reopen-quiet-rust.json) | Rust peak KiB |
| ---: | --- | --- | --- | ---: |
| 100 | 5.195 / 5.950 / 6.395 | 5.542 / 6.823 / 9.074 | 3.556 / 3.709 / 4.023 | 10,048 |
| 500 | 27.788 / 31.152 / 32.223 | 28.874 / 44.932 / 71.376 | 17.362 / 17.817 / 18.387 | 32,576 |
| 1,000 | 56.247 / 62.658 / 68.268 | 57.351 / 63.641 / 71.441 | 35.966 / 37.854 / 38.976 | 62,656 |
| 5,000 | 298.826 / 324.145 / 331.215 | 292.551 / 323.247 / 333.251 | 182.219 / 193.881 / 226.134 | 684,048 |

#### Retained requests versus process residency

The 5,000-page peak prompted a separate lifetime experiment. Build
`cargo build --locked --release -p postext-engine --example idml_lifetime`
from `rust`. From the repository root run `python3 -B
rust/migration/idml/lifetime.py "$packages" --iterations 101` against the
frozen writer jobs. The driver uses a fresh process for each ownership
policy, measures RSS with `ps` between reads and checks requested live
bytes relative to a baseline after input loading. No serialization or
progress I/O occurs inside the measured read and release sequence.
The allocation observer is confined to the example. Cumulative requested
bytes still include the new size on reallocation in the timing probes.

Across [both sets of 101 reads](baseline/idml/lifetime-rust.json),
each retained model accounted for 85,224,507 live bytes. With the
previous model still available during the next read, the live peak was
236,828,999 bytes. Dropping first reduced that to 151,604,492 bytes.
Both reached zero additional live requested bytes on final drop.
Sampled process residency reached 694,173,696 and 590,987,264 bytes
respectively. This excludes a growing set of live Rust allocations
in this experiment. It does not explain all OS and allocator behavior.
The discrepancy and the 402,949,079 requested bytes per read warrant
further work. Do not equate any of these measurements with a bound on
resident memory or apply them to incremental layout.

### First standalone IDML producer

The [native writer control](baseline/idml/write-rust-first.json) is
the reference for #2472. Use the same PVDT display inputs and the same
host control archives as above. Run from the repository root with
`displays` and `packages` pointing to the directories that contain the
individual traces and archives for one host.

```sh
(cd rust && cargo build --locked --release -p postext-engine --example idml_write_probe)
run=$(mktemp -d)
python3 -B rust/migration/idml/produce.py "$displays" "$packages" "$run/out" \
  --iterations 101 > "$run/write-rust.json"
for backend in wasm native; do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 node --max-old-space-size=8192 \
    rust/migration/idml/verify-writer.mjs "$run/out" "$run/write-rust.json"
done
```

Each Rust process has an empty PATH. It decodes the trace before
timing, retains the first result and compares every repeated result
after timing. The clock includes both writer passes, styles and
packing. It excludes upstream composition, projection, trace decoding,
the differential and read-back. The host clock includes the host's
VDT-to-display step. These measurements do not time the native
`Snapshot::export` end to end. Both host columns run the original
TypeScript writer. The noisy first [Node run](baseline/idml/write-native.json)
remains available alongside the [repeat](baseline/idml/write-native-repeat.json).

| Pages | [TS + WASM](baseline/idml/write-wasm.json) ms | TS + N-API repeat ms | Rust ms | Rust requested bytes | Rust peak KiB |
|---:|---:|---:|---:|---:|---:|
| 100 | 18.739 / 20.233 / 22.517 | 20.262 / 32.465 / 45.815 | 5.117 / 5.252 / 5.361 | 74,164,693 | 9,792 |
| 500 | 113.877 / 119.628 / 126.905 | 122.314 / 132.210 / 135.957 | 23.674 / 25.045 / 28.017 | 342,354,524 | 27,200 |
| 1,000 | 238.693 / 247.389 / 253.749 | 264.638 / 283.535 / 294.750 | 47.020 / 50.502 / 55.881 | 677,314,382 | 47,904 |
| 5,000 | 1755.188 / 1849.036 / 1945.582 | 1864.087 / 2107.798 / 2326.861 | 239.793 / 251.283 / 255.644 | 3,379,965,582 | 539,280 |

Times use nearest-rank p50 / p95 / p99 on the M4. Bytes are cumulative
allocator requests for the first operation. They include growth of
existing buffers. Peak process RSS spans the trace loader and 101
observations. In the 5,000-page case 7,513 compressed members each
reserve three 32,768-element u32 buffers in the current codec. That
alone accounts for 2,954,231,808 requested bytes. Check aggregate
allocation volume separately from the wall clock and residency.

### ZIP member buffer reuse

The [repeated run](baseline/idml/write-rust-reuse.json) uses the same
M4, release profile, writer inputs, process boundaries and 101 samples
as the [first producer](baseline/idml/write-rust-first.json). Use the
same `produce.py` and `verify-writer.mjs` commands. The harness now also
checks the 19 SHA-256 values of the original Rust ZIP files. Every
archive stayed byte-identical. Both host readers recovered the same
authoring models. No newer result replaces the first measurement.

| Pages | Rust ms p50 / p95 / p99 | First requests | New requests | First bytes | New bytes | First / new peak KiB |
|---:|---:|---:|---:|---:|---:|---:|
| 100 | 5.072 / 5.214 / 5.417 | 51,109 | 50,623 | 74,164,693 | 10,463,701 | 9,792 / 9,728 |
| 500 | 23.382 / 24.547 / 24.787 | 189,256 | 186,970 | 342,354,524 | 42,723,932 | 27,200 / 26,496 |
| 1,000 | 46.776 / 48.770 / 49.351 | 361,941 | 357,405 | 677,314,382 | 82,771,790 | 47,904 / 46,960 |
| 5,000 | 238.409 / 245.738 / 251.637 | 1,743,144 | 1,720,608 | 3,379,965,582 | 426,126,990 | 539,280 / 538,272 |

At 5,000 pages the measured reduction of 2,953,838,592 requested
bytes (87.39%) is exactly 7,512 avoided sets of three 128 KiB buffers.
The median moved by just 1.384 ms and peak RSS changed by less than
one percent. Sampled resident memory actually rose from 463,749,120 to
475,430,912 bytes. The change removes repeated allocation volume. No
claim of lower resident memory or significant CPU acceleration follows.

### Packaged IDML and font controls (#2471)

Run from the root with the built 1.x packages and Node 24. The control
uses the existing test fixture builder, OFL fonts and Adobe corpus.
The outer ZIP is 466,704 bytes. The two processes agree byte-for-byte
on the generated package, selected links, extracted faces, metadata
and both import results including the files' lengths and digests.

```sh
folder=$(mktemp -d)
for k in wasm native; do
    POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/idml/archive.mjs \
        "$folder/$k" > "$folder/$k.json"
done
diff -rq "$folder/wasm" "$folder/native"
```

101 iterations per stage, milliseconds p50 / p95 / p99. The current
reader runs in TypeScript on both backend selections. Links means six
requests on the same retained reader. Open and read means a fresh index,
two IDMLs and four font files each time. Font metadata includes both
extracted faces. Conversion starts with a retained Adobe model.

| Stage | [TS + WASM](baseline/idml/archive-wasm.json) | [TS + N-API](baseline/idml/archive-native.json) |
| --- | ---: | ---: |
| Index | .021 / .035 / .052 | .021 / .038 / .057 |
| Links | .008 / .014 / .034 | .011 / .018 / .467 |
| Open and read | 3.857 / 4.242 / 7.052 | 3.847 / 3.948 / 6.672 |
| Split TTC | .128 / .153 / .456 | .130 / .153 / .184 |
| Metadata | .028 / .160 / .528 | .029 / .154 / .493 |
| Convert book | 1.830 / 2.576 / 6.828 | 1.842 / 2.839 / 6.459 |
| Convert links | .776 / 1.018 / 1.207 | .779 / .996 / 1.194 |

Whole Node process peaks of 238,304 and 240,480 KiB include fixture
construction and controls. Compare those separately from engine costs.

Build the engine example and use the exact same temporary controls.
The verifier rejects any unpinned reference or input, launches with an
empty PATH and compares expanded files by length and digest. Timers
exclude I/O, JSON and the verifier. Native output verification includes
the ZIP CRC and exact length. The host can return an inflated member
without those checks.

```sh
(cd rust && cargo build --release --locked -p postext-engine --example idml_archive)
python3 -B rust/migration/idml/archive.py "$folder" "$folder/rust" > "$folder/rust.json"
```

| [First Rust probe](baseline/idml/archive-rust-first.json) | p50 / p95 / p99 ms | Median calls | Requested bytes |
| --- | ---: | ---: | ---: |
| Index | .0043 / .0063 / .0088 | 117 | 7,027 |
| Links | .0035 / .0049 / .0273 | 71 | 1,359 |
| Open and read | 4.408 / 4.483 / 6.295 | 206 | 3,189,601 |
| Split TTC | .0199 / .0202 / .0438 | 9 | 573,392 |
| Metadata | .00083 / .00092 / .00175 | 36 | 1,109 |

The 748,432-byte probe reached 8,464 KiB peak, with 8,486,912 bytes
resident after the measured stages. Two entry lists, checked data,
the queries and split faces are retained at that point. All twelve
paths and declared sizes, six link lookups, six freshly read members,
both reconstructed faces and six metadata results matched both
controls. The read regression is tracked in #2473. Conversion is
a separate experiment and is excluded here.

### Isolate verified member reads (#2473)

With the same generated delivery controls, measure CRC separately on
already expanded bytes. Full and stream include inflation plus validation
of the length and CRC. Each mode runs in a new process with an empty PATH.
The CRC timer batches small calls up to 65,536 repeats per sample and
reports per-call time. The 101-sample [initial run](baseline/idml/members-first.json)
uses a 434,624-byte release executable. At 571,740 bytes the stand-alone
CRC costs .968 / .985 / 1.009 ms p50 / p95 / p99. The full read takes
3.143 / 3.302 / 3.490 ms and streaming takes 3.189 / 3.248 / 3.273 ms.
The kernel WASM currently weighs 1,309,870 bytes before raw DEFLATE and
544,360 afterwards. Keep the four-byte, 790-byte and intermediate
controls alongside the collection when comparing changes.

```sh
(cd rust && cargo build --release --locked -p postext-compress --example zip_member)
python3 -B rust/migration/idml/members.py "$folder" > "$folder/members.json"
```

### CRC throughput and WASM footprint (#2473)

The [WASM control](idml/zip-wasm.mjs) stages the full 466,704-byte input
in the shipped ABI, verifies the decoded manifest on each iteration
and measures the return copy separately. The first-decode column uses a
fresh instance of the same compiled module per sample. Decoding includes
CRC, strict expanded lengths and manifest assembly. Native member numbers
are from [members.py](idml/members.py) on the 571,740-byte collection
only. All columns except size are medians in ms, 101 samples.

```sh
node rust/migration/idml/zip-wasm.mjs "$folder/wasm/shop.zip" \
    packages/postext/src/knuthPlass/wasm/bytes.generated.ts > "$folder/wasm-reader.json"
```

| Native variant | CRC | Full | Stream | WASM variant | First decode | Reused decode | Compressed bytes |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| [Byte](baseline/idml/members-first.json) | .968 | 3.143 | 3.189 | [Byte](baseline/idml/zip-wasm-first.json) | 5.621 | 5.665 | 544,360 |
| [Four](baseline/idml/members-four.json) | .380 | 2.501 | 2.489 | [Four](baseline/idml/zip-wasm-four.json) | 4.639 | 4.691 | 547,365 |
| [Eight](baseline/idml/members-eight.json) | .214 | 2.315 | 2.314 | [Eight](baseline/idml/zip-wasm-eight.json) | 4.480 | 4.538 | 551,847 |
| [Eight on demand](baseline/idml/members-lazy.json) | .215 | 2.297 | 2.333 | [Eight on demand](baseline/idml/zip-wasm-lazy.json) | 4.493 | 4.559 | 544,548 |

Keep the last variant. One shared 8 KiB table per instance adds 188
compressed bytes to the old module. Linear memory after the operation is
69 pages for all four releases. The complete packed output has the same
digest. Reused WASM p95 / p99 fell from 5.918 / 6.536 to 4.629 / 4.786 ms.
Input staging and output copying took .006 and .030 ms median. The tiny
four-byte CRC increased from 1.6 to 3.5 ns in the batched microbenchmark.
The after-change native member executable weighs 435,584 bytes. The
[native delivery](baseline/idml/archive-after-crc.json) now opens and
reads in 3.385 / 5.370 / 6.959 ms. The high tail prompted a
[second run](baseline/idml/archive-after-crc-2.json) at 3.458 / 3.590 /
3.679 ms. Both passed the full delivery differential. This change has
no effect on the 206 allocation requests or 3,189,601 requested bytes.

### Retain one output buffer per read (#2473)

With the same inputs, [the final delivery probe](baseline/idml/archive-after-buffer.json)
uses the verified decoder's output as its owned byte vector. CRC,
length checks and cancellation remain active. Fresh open plus six reads
takes 3.597 / 3.671 / 3.793 ms. Median allocation calls fall from 206
to 141 and requested bytes from 3,189,601 to 866,981 (−72.8%).
Peak memory is 5,888 KiB and the executable weighs 748,240 bytes.
This stage reduces memory traffic. Its median is a little slower than
the CRC-only variant, and 18.4% below the original native median.
The comparison covers one delivery and cannot predict whole-book
conversion times or relative performance for other compression ratios.

### Transferring an already parsed manuscript (#2443, #2471)

[The provider control](baseline/project-parts-provider.json) starts
with a native manifest, already decoded chapter sources and one shared
SVG asset. It reproduces the Word importer's encode and reopen step.
Each observation starts with prepared input. Setup, cloning the input for
the next operation, saving and verification are outside the timer.
Resident bytes are sampled after adoption. Peak includes a save and
independent reopening of the resulting project. Four sizes represent
chapter counts, not composed page counts. Hardware and toolchain are as
above. Each case runs 101 times with an empty PATH.

```sh
(cd rust && cargo build --release --locked -p postext-engine --example project_parts)
out=$(mktemp -d)
python3 -B rust/migration/project-parts.py "$out/provider" > "$out/provider.json"
```

| Chapters | Source bytes | Provider p50 / p95 / p99 ms | Median calls | Requested bytes | Peak KiB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 110,492 | .141 / .150 / .171 | 1,828 | 391,761 | 5,344 |
| 500 | 552,892 | .700 / .753 / .855 | 8,366 | 1,848,377 | 11,904 |
| 1,000 | 1,105,893 | 1.445 / 1.975 / 3.803 | 16,539 | 3,684,554 | 20,080 |
| 5,000 | 5,533,893 | 7.311 / 7.488 / 8.232 | 81,885 | 19,058,754 | 83,648 |

Archive fingerprints include the actual generated manifests, Markdown
and attachment bytes. Compare the effective configuration and complete
file map after reopening. The source uses CRLF, accents, CJK, Arabic
and a supplementary-plane character.

### Native chapter adoption

Run `python3 -B rust/migration/project-parts.py "$out/direct" --mode direct > "$out/direct.json"`
after the build above. The probe checks every source, every saved file
and the resolved settings. The driver requires the exact pinned archive
fingerprint at each size.

| Chapters | [Direct](baseline/project-parts-direct.json) p50 / p95 / p99 ms | Median calls | Requested bytes | Peak KiB |
| ---: | ---: | ---: | ---: | ---: |
| 100 | .018 / .020 / .025 | 336 | 35,954 | 4,832 |
| 500 | .080 / .083 / .119 | 1,137 | 138,242 | 10,128 |
| 1,000 | .153 / .160 / .169 | 2,138 | 266,242 | 16,496 |
| 5,000 | .743 / .765 / .839 | 10,144 | 1,290,586 | 68,032 |

The [first version](baseline/project-parts-map.json) used a B-tree of
the original sources. At 5,000 chapters its median was 2.337 ms.
The final sorted vector shares the same buffers and supports binary
search. The synthetic names start in path order, favorable to sorting.
Compared to the provider, median adoption drops 89.8% and requested
bytes fall 93.2%. Resident memory sampled after adoption falls from
56,672,256 to 22,413,312 bytes in this process. Peak includes independent
ZIP validation and does not isolate the working set of the constructor.
These measurements exclude creating the caller's chapter objects,
parsing Word or IDML and subsequent composition.

### Saving converted Adobe books (#2471)

Run the delivery controls above first, then time only `createBundle` on
the retained converted result. Require the exact 34 original 1.x import
result digests, including chapter text, resources, fonts and findings.
The sample is eight independent document models under four policies
and two deliveries with assets. The two configurations produce 55
chapters in 138 member paths across the 34 books. All 34 expanded
outputs agree between backends, including manifests and warnings.
No generated thumbnail is requested.

```sh
books=$(mktemp -d)
for k in wasm native; do
    POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/idml/books.mjs \
        "$folder/$k" "$books/$k" > "$books/$k.json"
done
diff -rq "$books/wasm" "$books/native"
```

101 calls per case, p50 / p95 / p99 in ms. The harness asserts
identical bytes across calls within each process and checks the
original model projection again after saving.

| Case | [.postext via WASM](baseline/idml/books-wasm.json) | [.postext via N-API](baseline/idml/books-native.json) | Bytes |
| --- | ---: | ---: | ---: |
| Reference auto | .688 / 1.656 / 2.850 | .521 / .757 / 1.000 | 6,981 |
| Book flow | .563 / .626 / .779 | .417 / .457 / .767 | 6,980 |
| Magazine pages | .517 / .581 / .792 | .396 / .906 / 1.152 | 5,036 |
| Delivery with font | 10.841 / 13.240 / 15.579 | 8.848 / 9.299 / 10.637 | 148,680 |
| Delivery with links | .144 / .152 / .188 | .116 / .125 / .175 | 2,508 |

### Native IDML conversion, project adoption and storage (#2471)

Run the reader, archive and saved-book controls above. Compare
`idmlToPostext(model)` with `Document::import` on a retained model.
For a full import start at IDML bytes. For a saved project start at
a retained editable book. Profile adoption, ZIP output, both operations
together and reopening separately. Clone each consumed input before
the timer starts. The combined interval includes disposal of the
temporary project. The test checks the native ZIP bytes on every run
and validates the expanded final result against both original writers.
File I/O for controls and test serialization stay outside the timers.

```sh
(cd rust && cargo build --locked --release -p postext-engine --example idml_books)
jobs=$(mktemp -d)
python3 -B rust/migration/idml/books.py "$controls/wasm" "$folder" "$books" \
    "$jobs/run" --iterations 101 > "$jobs/results.json"
```

Apple M4, 32 GiB, macOS 27.2.1, Rust 1.99.0 release and Node
24.22.1. All times are p50 / p95 / p99 in ms, nearest rank, with
101 calls per case. The controls measure two 1.x host configurations.
Both use the original TypeScript converter. The Rust probe is a
3,158,480-byte executable with allocation metering. It uses one fresh
process per book with an empty PATH. Background load varied between
runs. These are engineering measurements on one machine.

| Automatic operation | [1.x WASM](baseline/idml/read-wasm.json) | [1.x N-API](baseline/idml/read-native.json) | [Rust](baseline/idml/books-rust.json) | Rust requests / bytes at p50 |
| --- | ---: | ---: | ---: | ---: |
| Reference convert | 1.709 / 2.401 / 5.799 | 1.757 / 2.415 / 5.969 | 1.021 / 1.186 / 1.269 | 30,119 / 2,201,895 |
| Reference import | 6.939 / 7.699 / 8.048 | 6.843 / 7.512 / 9.305 | 3.455 / 3.777 / 4.216 | 64,205 / 5,858,061 |
| Book convert | 3.526 / 3.821 / 4.121 | 3.597 / 3.930 / 4.233 | 1.817 / 1.985 / 2.108 | 37,243 / 3,383,382 |
| Book import | 10.139 / 10.526 / 10.707 | 10.227 / 11.655 / 12.839 | 4.139 / 4.344 / 4.459 | 70,757 / 7,017,651 |
| Mixed script import | 2.788 / 3.277 / 3.411 | 2.791 / 3.286 / 3.578 | 1.483 / 1.642 / 1.782 | 25,735 / 2,473,425 |
| Tables import | 3.801 / 4.216 / 4.496 | 3.833 / 4.297 / 4.458 | 1.784 / 1.916 / 2.047 | 32,893 / 3,047,513 |

Compare the combined column with the `createBundle` table above.

| Case | Adopt | Save | Adopt and save | Open | ZIP bytes | Peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reference auto | .178 / .214 / .265 | .049 / .057 / .081 | .269 / .289 / .303 | .143 / .156 / .188 | 24,460 | 12,352 |
| Book flow | .188 / .208 / .261 | .052 / .063 / .077 | .275 / .304 / .352 | .143 / .161 / .182 | 38,542 | 11,232 |
| Magazine pages | .107 / .126 / .151 | .048 / .049 / .055 | .191 / .239 / .367 | .137 / .150 / .183 | 27,460 | 9,632 |
| Delivery with font | .192 / .256 / .332 | .172 / .188 / .199 | .400 / .437 / .466 | .148 / .181 / .209 | 309,992 | 12,960 |
| Delivery with links | .083 / .111 / .350 | .012 / .012 / .014 | .102 / .103 / .110 | .035 / .053 / .092 | 6,168 | 10,160 |

An [independent repeat](baseline/idml/books-repeat.json) produced 34
identical native ZIP hashes. The median for combined adoption and saving
was lower than both host measurements in all 34 cases on both runs.
Part of the difference comes from the stable STORE policy. The flow
book costs 38,542 bytes versus 6,980 in the compressed control. Preserve
that distinction when comparing CPU or transfer costs. The native
combined operation requests 667,448 bytes across 4,126 allocations
on the reference and 1,474,297 bytes across 4,203 on the font delivery.
Raw traces include RSS after reopening and whole-process peak memory
including the retained input, expanded book and validation. These times
end before repagination, export and thumbnail generation.

### The original import-idml command (#2471, #2449)

Use the unchanged 1.149.1 command and the archive controls above.
The [command harness](idml/command.py) runs each invocation in a
new process. It checks which engine Bun loads from the CLI package
before running each series. The command still performs the conversion
in TypeScript. Run both configurations with the original packages
available and supply a fresh output directory for each run.

```sh
cmd=$(mktemp -d)
for k in wasm native; do
    python3 -B rust/migration/idml/command.py "$folder" "$cmd/$k" \
      --engine "$k" --iterations 101 > "$cmd/$k.json"
done
for p in "$cmd/wasm/"*.json; do cmp "$p" "$cmd/native/${p##*/}"; done
```

The inventory covers 19 cases. Thirteen write a project, including
a directory, linked art, a selected package member, a single-member
delivery, explicit font and image overrides, hidden content, tracked
changes and locale overrides. Six exercise invalid requests. The
controls check exit status, warnings, complete structured reports,
output paths, manifests and SHA-256 of every member. The recorded
output byte count must agree with the actual container. It may vary
across implementations. Each command runs offline with automatic
thumbnails disabled. Cold wall time includes loading the executable,
reading the file and writing the result and report. Use nearest-rank
percentiles for the three repeated cases. Each other case runs once.

Apple M4, Bun 1.4.5, 101 separate launches per repeated command,
p50 / p95 / p99 in ms. Both environments agreed on all 19 projections.
The two selected documents are members of the same delivery. Separate
single-member cases exercise link resolution and replacement of a
picture with different bytes.

| Input | [Bun, WASM](baseline/idml/command-wasm.json) | [Bun, N-API](baseline/idml/command-native.json) |
| --- | ---: | ---: |
| Reference | 165.616 / 178.305 / 196.479 | 149.258 / 163.243 / 179.771 |
| Delivery, first member | 192.400 / 199.716 / 217.090 | 172.795 / 186.014 / 206.465 |
| Delivery, second member | 170.949 / 185.865 / 224.191 | 150.779 / 161.095 / 180.647 |

### The native import-idml command

Run the previous controls, then supply a release executable.
The harness gives the child an empty PATH and a fresh home directory
under the run folder. It compares all 19 records to the original
projection hashes for both hosts before counting the run as successful.

```sh
cargo build --manifest-path packages/postext-rust/Cargo.toml --release \
    --locked --no-default-features --features cli --bin postext-native
native="$PWD/packages/postext-rust/target/release/postext-native"
python3 -B rust/migration/idml/command.py "$folder" "$cmd/rust" \
    --reference "$cmd/wasm" --program "$native" --iterations 101 > "$cmd/rust.json"
```

| Input | [Native p50 / p95 / p99, ms](baseline/idml/command-rust.json) |
| --- | ---: |
| Reference | 8.481 / 9.488 / 9.950 |
| Delivery, first member | 12.243 / 12.957 / 13.087 |
| Delivery, second member | 9.399 / 9.820 / 9.850 |

The local executable is 23,985,008 bytes, including its fonts, rasterizer
and publication backends. Cold startup, host loading and ZIP policy
contribute to the difference from Bun. The command timing cannot be
used to estimate a local edit.

### Transferring an IDML into a live session before direct admission

The preceding 1.x API accepts IDML. Protocol 1 previously required an
intermediate project. The [live-session probe](idml/session.mjs) starts
from a retained IDML or delivery, selects the requested document, runs
the original converter and `createBundle` and opens that result in the
corresponding Rust session build. The timer includes building and
transferring the ZIP. Each sample has a new session. Initialization,
fixture reads, checks, the final bundle query and closing are separate.
Use the release modules from the [session instructions](../crates/session/README.md)
without the optional IDML input features. Set `addon` to the copied
`.node` file and `wasm` to `postext_session.wasm`.

```sh
POSTEXT_ENGINE=wasm POSTEXT_THREADS=1 node rust/migration/idml/session.mjs \
    "$wasm" "$folder" "$books" > "$cmd/before-wasm.json"
POSTEXT_ENGINE=native POSTEXT_THREADS=1 node rust/migration/idml/session.mjs \
    "$addon" "$folder" "$books" > "$cmd/before-native.json"
```

Apple M4, Node 24.22.1, 101 samples per input. The first and last
imports verify the captured original conversion, the expanded project
and every file. Session summaries agree in all iterations. Times are
nearest-rank p50 / p95 / p99 in ms. The two modules are 9,322,456
and 9,327,520 bytes. The raw traces include initialization, input and
report fingerprints, RSS and process peak. Both hosts load the original
JavaScript integration in this measurement.

| Case | [Via WASM](baseline/idml/session-wasm.json) | [Via N-API](baseline/idml/session-native.json) | Intermediate ZIP bytes |
| --- | ---: | ---: | ---: |
| Reference | 9.619 / 13.560 / 28.726 | 9.322 / 12.040 / 18.692 | 6,981 |
| Book flow | 12.373 / 13.317 / 17.978 | 12.178 / 12.801 / 13.524 | 6,980 |
| Mixed script | 3.955 / 4.701 / 4.910 | 3.756 / 4.545 / 5.259 | 2,365 |
| First delivery member | 25.382 / 26.980 / 29.507 | 22.634 / 24.178 / 24.687 | 148,680 |
| Second delivery member | 8.204 / 9.129 / 10.238 | 7.932 / 8.505 / 8.626 | 2,508 |

### Direct admission to a session (#2450, #2471)

Use the same inputs with the reader features from the
[adapter guide](../crates/session/README.md#opening-idml-directly).
The timed region starts with the original ZIP and ends with the
document summary and full conversion report in the host. The open
operation materializes no .postext. The script asks for that output
after the first and last sample and checks every member independently.
It compares the session summary and conversion report on each sample.
The direct path loads the session adapter and test helpers only.

```sh
node rust/migration/idml/session.mjs "$wasm" "$folder" "$books" \
    --direct "$controls" > "$cmd/direct-wasm.json"
node rust/migration/idml/session.mjs "$addon" "$folder" "$books" \
    --direct "$controls" > "$cmd/direct-native.json"
```

| Case | [WASM p50 / p95 / p99, ms](baseline/idml/admit-new-wasm.json) | [N-API p50 / p95 / p99, ms](baseline/idml/admit-new-native.json) | Input bytes |
| --- | ---: | ---: | ---: |
| Reference | 6.084 / 7.383 / 9.591 | 4.476 / 4.745 / 4.978 | 59,790 |
| Book flow | 6.607 / 6.960 / 7.226 | 5.110 / 8.552 / 10.910 | 61,620 |
| Mixed script | 2.588 / 2.703 / 2.863 | 1.950 / 2.173 / 2.241 | 36,733 |
| First delivery member | 10.515 / 10.968 / 11.370 | 8.017 / 8.502 / 8.547 | 466,704 |
| Second delivery member | 8.010 / 10.572 / 68.439 | 5.732 / 5.978 / 6.063 | 466,704 |

Median open time fell in all ten cases on both hosts. The full
original archive now crosses the boundary, which moves more input
bytes in these examples. The gain comes from eliminating the transfer
ZIP and changing conversion and resolution, with the combined effect
measured here. Two adjacent WASM calls on the second member took
68.439 and 94.939 ms. The [WASM repeat](baseline/idml/admit-confirm-wasm.json)
measured 7.611 / 7.827 / 7.897 ms for this input and a higher p99
on the reference (23.008 ms). The [N-API repeat](baseline/idml/admit-confirm-native.json)
measured 5.758 / 5.981 / 6.105 ms on the second member. These samples
do not establish a bounded tail or isolate the source of the stalls.
Keep both raw series. This operation precedes interactive composition.

On the same revision, enabling the optional reader changes the
release WASM size from 9,338,094 to 10,977,562 bytes. The N-API module
grows from 9,364,160 to 10,746,320 bytes and the shared library from
8,925,360 to 10,307,488 bytes. Peak process RSS for the first direct
series is 172,736 KiB in Node with WASM and 79,392 KiB in Node with
the add-on. The original process loaded additional TypeScript modules
and reached 526,512 and 531,248 KiB respectively, including test data
and validation. These are whole-process peaks.

### Live page templates before Rust composition (#2474)

Use the [conformance instructions](CONFORMANCE.md#composed-page-controls-before-native-placement)
with the Apple M4 host described above and Node 24.22.1. The original
TypeScript pipeline used a single thread and explicit EB Garamond and
Open Sans files. Each operation has five warm-ups and 101 samples.
Values are nearest-rank p50 / p95 / p99 in milliseconds. Use the linked
raw series for short calls subject to timer resolution.

| Operation | [1.x with WASM](baseline/composed/wasm.json) | [1.x with N-API](baseline/composed/native.json) |
| --- | ---: | ---: |
| Bind one parsed page | .003833 / .005084 / .007083 | .003750 / .004708 / .015292 |
| Check slots | .005833 / .008458 / .009750 | .005750 / .007917 / .010667 |
| Resolve new design | .030834 / .038458 / .044125 | .031042 / .037250 / .041375 |
| Resolve cached variant | .000500 / .000625 / .001083 | .000500 / .000625 / .000875 |
| Design rectangles | .007750 / .011917 / .026375 | .008500 / .010875 / .011875 |
| Template validation | .033417 / .045292 / .048667 | .033709 / .042500 / .050375 |
| Build 20 pages | 8.721 / 11.887 / 13.402 | 8.751 / 11.968 / 12.509 |
| Alternate paragraph versions | 8.270 / 11.082 / 12.306 | 8.277 / 10.899 / 10.971 |
| Source stack at a point | .010792 / .013875 / .016500 | .011000 / .014709 / .017958 |

The short tests use the Spanish page 8 fixture. Fresh configuration
copies are prepared outside timing. Design rectangles use a fallback
height, with no paragraph measurements. The multi-page workload repeats
that page with 20 titles. Build uses the ordinary cache policy. The edit
test alternates two prepared Markdown strings (34,530 and 34,583 UTF-8
bytes) at the tenth page, passing a shared measurement cache to
`buildDocument`. It includes a new document request. It excludes string
construction, rendering, incremental editor protocols and input events.
Do not generalize this cache pattern to novel keystrokes.

Loading the production modules and registering the fonts took 115.637
and 85.952 ms in individual runs. The whole harness reached 762,944
and 731,856 KiB peak RSS respectively, including reference documents,
project I/O, digests and trace construction. Neither figure isolates the
page layout engine. No equivalent native operation was available at the
start of this measurement.

### Native page design costs (#2474)

Use the Spanish page exercise and rectangles from the preceding
[template control](#live-page-templates-before-rust-composition-2474).
Run the native example compiled without optional features, after verifying
the hosts. The file argument for measurements must be new.

```sh
python3 -B rust/migration/composed/bench.py "$out/wasm" \
    rust/target/release/examples/composed_probe "$out/design.json"
```

The [native series](results/composed/design.json) uses the same five
warm-ups and nearest ranks of 101 samples. The benchmark executable
uses the shared allocation meter. Counts and bytes are median successful
requests, including new sizes on reallocation. It checks every fresh
resolution against its retained counterpart outside timing.

| Operation | p50 / p95 / p99, ms | Requests | Bytes |
| --- | ---: | ---: | ---: |
| Catalog plus first recto | .031417 / .032500 / .033750 | 1,139 | 100,217 |
| Retained lookup | .000041 / .000042 / .000042 | 0 | 0 |
| Design rectangles | .003084 / .003250 / .003875 | 2 | 768 |
| Visit with retained buffer | .002792 / .002917 / .003000 | 0 | 0 |
| Validate new catalog | .061583 / .064750 / .066000 | 1,420 | 108,659 |
| Revalidate used catalog | .012667 / .013125 / .013292 | 281 | 8,442 |

The [first local run](results/composed/first.json) requested 134,329
bytes in 1,221 allocations to resolve the same design. Reserving space
for the normalized fields reduced those totals. Template lookup and
the buffered visit allocated nothing in all measured calls. Cold
validation still costs more than both original hosts. The instrumented
probe occupied 877,600 bytes on disk with a peak process RSS of 3,538,944
bytes. A [repeat](results/composed/repeat.json) while compiling the test suite produced p99 values
of .086125 for first resolution and .262791 for validation. Avoid
inferring latency guarantees from these short runs. They exclude text,
flow, rasterization, document edits and serialization.

### Page scopes before native slot assignment

Run `POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/composed/fence-bench.mjs
"$out/$k"` for each host on the original template corpus. With
five warm-ups and 101 measured requests the median times (ms) cover
the chapter body parser, projection of parsed blocks into page slots
and the slot checker. Extraction and options precede the timer. The
raw series also record process peaks.

| Request | [WASM parse / bind / check](baseline/composed/fences-wasm.json) | [N-API parse / bind / check](baseline/composed/fences-native.json) |
| --- | ---: | ---: |
| Spanish textbook | .073125 / .005208 / .007959 | .068042 / .005125 / .008125 |
| Fixed IDML, first chapter | .127834 / .003834 / .015250 | .113417 / .003375 / .013292 |
| English organization chart | .179167 / .012500 / .027458 | .174500 / .012167 / .029000 |

These use the existing TypeScript fallback when the arena declines a
chapter. The three parser p95 / p99 pairs in the same order are .229542 /
1.250666, .355667 / 1.133167 and .392334 / .749542 with WASM and .126833 /
.868333, .189625 / .234291 and .262209 / .505791 with N-API.

### Native story indexing and live placement (#2474)

Use the original inputs and reference traces from the
[conformance recipe](CONFORMANCE.md#native-source-binding-diagnostics-and-story-chains).
From the repository root, build `composed_source` and `composed_layout`
with the release profile, locked dependencies and no default features
of `postext-engine`. Supply a new output file for every measurement.

```sh
bin=rust/target/release/examples
python3 -B rust/migration/composed/source-bench.py "$out/wasm" \
  "$fences/wasm.ndjson" "$stories/wasm.ndjson" "$bin/composed_source" \
  "$out/source-samples.ndjson"
python3 -B rust/migration/composed/placed-bench.py "$out/wasm" \
  "$bin/composed_layout" "$out/placed-samples.json"
```

[Native measurements](results/composed/source.ndjson) and the existing
[WASM](baseline/composed/stories-wasm.ndjson) and
[Node add-on](baseline/composed/stories-native.ndjson) controls
on the reference M4. Plan means ordering the stories and assigning
slots after parsing. The two hosts use the TypeScript controller.

| Story planning | WASM host p50, ms | Node host p50, ms | Rust p50 / p95 / p99, ms | Rust requests / bytes, median |
| --- | ---: | ---: | ---: | ---: |
| Spanish textbook | .033875 | .030500 | .007083 / .007334 / .007833 | 161 / 22,991 |
| First fixed IDML | .021542 | .023958 | .004875 / .005125 / .006125 | 129 / 23,760 |
| Organization chart | .124584 | .140792 | .204500 / .229959 / .257834 | 8,621 / 888,321 |
| Paired cells | .019000 | .021375 | .014875 / .015458 / .032834 | 637 / 79,862 |

The chart spends more time in Rust. Repeated expansion and copying of
module settings are candidates for removal. Its untimed identity checks
remain part of the benchmark.

The [first complete placement measurement](results/composed/placed.json)
is a baseline for editing a real template. It uses 20 Spanish textbook
pages and 440 VDT lines with a 53-byte change inside the tenth page.
The program verifies that the final revision agrees with a separate
composition. Measured on Apple M4, 32 GiB, macOS 27.2.1, Rust 1.99.0,
five warm-ups and 101 samples. Percentiles use nearest ranks. The
allocator counts successful requests, including reallocations. Timings
are local observations on a shared machine, with build jobs active.
The original unplaced Rust probe produced only 17 ordinary pages and
cannot serve as a like-for-like latency reference.

| Stage | p50 / p95 / p99, ms | Requests | Requested bytes |
| --- | ---: | ---: | ---: |
| Adopt in memory | .075833 / .084584 / .087000 | 2,417 | 217,904 |
| First page callback | 10.996875 / 11.532792 / 11.973125 | within build | within build |
| Session plus complete layout | 11.207916 / 11.788833 / 12.231250 | 86,476 | 15,251,898 |
| Edit | 2.877250 / 3.171542 / 3.286875 | 22,990 | 3,785,824 |
| Hit | .006791 / .009000 / .009833 | 3 | 7,936 |

The hit uses the physical center of the tenth content area. Initial font
registration, rasterization, file I/O and JSON reporting are outside
timing. Every edit retained 19 sheets, reparsed 460 blocks, measured
61 paragraphs including label text and reused 239. The low latency
for this example conceals work proportional to the document length.

### Isolated frame edits in a long textbook (#2446, #2474)

Use the same control and binary as above. The
[pre-retention series](baseline/composed/edits.ndjson) was built from
957a836b3. The [incremental results](results/composed/edits.ndjson)
include a third case that changes the line count. Keep the two
historical samples separate from a new measurement.

```sh
python3 -B rust/migration/composed/sheet-series.py "$out/wasm" \
  "$bin/composed_layout" "$out/sheet-edits.ndjson"
python3 -B rust/migration/composed/check-series.py
python3 -B rust/migration/composed/check-series.py --after "$out/sheet-edits.ndjson"
```

One process per size, no executable search path, M4, 32 GiB,
macOS 27.2.1, Rust 1.99.0. The repeated Spanish school page has eight
frames, three image placements and a varying topic number. Reusing the
three image IDs produces three duplicate-anchor diagnostics per extra
sheet. One chapter, 8,643,892 bytes at 5,000 pages. Each case alternates
a replacement in the middle page with its inverse. Each has five
warm-ups then 101 measured edits. The harness asserts the page count,
line count change or preservation, one changed page and convergence.
It compares the first and last direction against full composition,
including page contents, findings and frame sources at the start,
edit site and end. Times exclude those checks and the separate queries.
The long initial layouts are single observations. Timing conditions
vary on this shared machine.

| Pages | Same length before, p50 / p95 / p99 ms | Same length after | +53 bytes after | Change line count after |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 14.0497 / 15.1375 / 15.4378 | .0358 / .0362 / .0383 | .0483 / .0559 / .0592 | .0584 / .0903 / .0910 |
| 500 | 72.6658 / 79.7318 / 95.6588 | .0326 / .0374 / .0430 | .0398 / .0595 / .0658 | .0587 / .0915 / .0988 |
| 1,000 | 137.5974 / 142.3568 / 147.2175 | .0358 / .0369 / .0418 | .0524 / .0671 / .1057 | .0601 / .0929 / .1103 |
| 5,000 | 689.7659 / 720.7166 / 794.6239 | .0343 / .0373 / .0391 | .0621 / .0955 / .1281 | .0855 / .1079 / .1305 |

At 5,000 pages, the 53-byte change started at 695.1046 / 747.0046 /
770.8116 ms. Work dropped from 115,000 parsed blocks and 15,001
measurements to one of each. The same-length case dropped from
5,655,372 allocation requests for 929,592,582 bytes to 491 requests
for 66,291 bytes at the median. Growth used 494 requests for 66,451
bytes. A change of line count reused eleven other measurements
and reran the sheet solver, with 707 requests for 105,509 bytes.
All other sheets retained their page objects. The [20-page
repeat](results/composed/local.json) used .067833 / .102583 / .219875 ms
and 378 requests for 60,812 bytes on the edit from the previous section.

| Pages | Resident before / after MiB | Peak before / after MiB | First page after, ms | Full layout after, ms | Resolve all after growth, p50 / p95 / p99 ms |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 37.30 / 38.05 | 63.59 / 64.53 | 49.30 | 50.23 | .0085 / .0088 / .0095 |
| 500 | 145.95 / 148.94 | 273.25 / 275.64 | 235.72 | 240.84 | .0624 / .0662 / .0717 |
| 1,000 | 274.25 / 287.97 | 540.22 / 557.78 | 470.30 | 480.34 | .1627 / .1885 / .2696 |
| 5,000 | 1,354.33 / 1,390.73 | 2,638.91 / 2,779.64 | 2,328.54 | 2,383.71 | 1.0150 / 1.2082 / 1.6361 |

RSS is sampled with `ps` after layout, before edits. Peak from `wait4`
includes a second complete document for verification. The probe grew
from 5,892,448 to 5,914,384 bytes. Resolving all 14,997 findings for a
changed length costs another 2,094,581 requested bytes at the median.
Reading only the middle finding beforehand took .000167 / .000333 /
.000500 ms, near the resolution of the clock. The unchanged-length
case reuses the list. The measurements support sub-4 ms edits under the
specific independence proof. They leave the initial wait for a page,
cross-frame reflow and full publication invalidation as separate problems.

### Baseline for notes cited inside template pages (#2474)

Use the original inputs and aliases in the [placement checks](CONFORMANCE.md).
Run the following commands at the repository root with the locked release
build of `composed_layout` without default features. The two host runs
use the original controller. They independently verify the backend.
The script pins the input, faces and physical projection of the 17 cases.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$be" "$out/notes-$be" --notes
done
cmp "$out/notes-wasm/expected.ndjson" "$out/notes-native/expected.ndjson"
python3 -B rust/migration/composed/sheet-notes.py "$out/notes-wasm" \
  rust/target/release/examples/composed_layout "$out/notes-rust.ndjson"
```

Measured on M4, five warm-ups and 101 samples. Times in ms, nearest-rank
p50 / p95 / p99. The [WASM host](baseline/composed/notes-wasm.ndjson) and
[Node add-on host](baseline/composed/notes-native.ndjson) build a document
from in-memory Markdown, config and resource metadata. The
[native control](baseline/composed/notes-rust.ndjson) creates a session
and composes an adopted document, including the independent template
stream. It had incorrect note positioning and cannot establish equivalent
rendering performance. The controls include concurrent background builds.

| Input | WASM host | Node add-on host | Native control |
| --- | ---: | ---: | ---: |
| Simple | 1.1015 / 3.8094 / 5.8807 | .4858 / 1.6024 / 1.9555 | .7602 / .8446 / .8503 |
| Mixed flow | 1.8627 / 8.5028 / 15.4281 | .5839 / 1.2094 / 2.2359 | 2.2525 / 2.9177 / 3.3753 |
| IDML reference | 70.4383 / 111.5168 / 117.0692 | 39.8795 / 59.8940 / 64.0979 | 39.0360 / 46.6019 / 56.2700 |
| IDML links | 3.2355 / 4.9128 / 6.3588 | 3.9880 / 7.6058 / 11.3870 | 9.4633 / 9.9940 / 10.5436 |

The [first sheet-aware result](results/composed/notes.ndjson) adds
the actual page-width measurement, foot reservation and attachment.
It also eliminates one extra sheet from each of the three converted books.
The following run used the same host and sample count while other jobs
were active. The measurements include the cost of constructing the new
geometry. They do not establish a speedup.

| Input | p50 / p95 / p99, ms | Median requests | Median bytes |
| --- | ---: | ---: | ---: |
| Simple | .8050 / 1.3988 / 1.5850 | 682 | 151,119 |
| Mixed flow | 2.3441 / 2.7209 / 3.2084 | 1,184 | 191,749 |
| IDML reference | 42.1523 / 58.7010 / 73.0605 | 27,193 | 5,607,705 |
| IDML links | 10.7581 / 24.2724 / 38.1380 | 3,869 | 1,036,485 |

### Progressive delivery while composing one long chapter (#2446, #2474)

Use the [unchanged control](baseline/composed/progress.ndjson) at
fc5b5bf23 and the [streamed measurements](results/composed/progress.ndjson)
at fe3ec05f7. Keep a separate copy of the release executable at each
revision. Each process receives the same pinned `school-es` input,
registered fonts, one chapter of distinct sheets with eight named frames
and three picture placements per sheet, no note dependencies and no
executable search path. The probe checks every provisional page number
and compares the retained first page against the final revision. Timing
starts on entry to composition, after opening and session creation.
The full result includes the immutable indexes. The first page time
includes parsing the whole chapter. No page is returned as a finished
revision before convergence.

Run from the root with the original traces in `$out`. Keep `$before`
and `$after` outside Cargo's target directory.

```sh
(cd rust && cargo build --locked --release --no-default-features \
  -p postext-engine --example composed_layout)
# Save rust/target/release/examples/composed_layout as $before or $after.
python3 -B rust/migration/composed/progress.py "$out/wasm" "$after" "$out/stream.ndjson"
python3 -B rust/migration/composed/progress-pair.py "$out/wasm" "$before" "$after" "$out/paired.ndjson"
```

Pass `--read` to check or summarize saved measurements. The same Apple
M4 with 32 GiB of RAM, macOS 27.2.1, Rust 1.99.0. Nearest-rank
p50 / p95 / p99 in milliseconds, 101 samples after five warm-ups.
The two long runs were taken at different times on a shared machine.
There was concurrent build activity. They show lower first-page latency
and higher observed full time. Do not attribute the entire latter
difference to the new path.

| Pages | First before | First after | Full before | Full after |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 48.64 / 56.74 / 66.10 | 4.85 / 6.42 / 7.82 | 49.59 / 57.79 / 67.23 | 53.88 / 71.96 / 85.02 |
| 500 | 242.32 / 282.62 / 305.26 | 18.72 / 29.87 / 36.94 | 247.73 / 288.52 / 311.11 | 310.39 / 494.43 / 548.79 |
| 1,000 | 482.26 / 641.35 / 1,206.58 | 34.29 / 56.60 / 71.15 | 492.64 / 652.26 / 1,217.08 | 539.63 / 963.60 / 1,043.02 |
| 5,000 | 2,562.31 / 3,394.04 / 4,028.99 | 186.99 / 304.37 / 351.03 | 2,619.09 / 3,468.62 / 4,088.25 | 3,277.49 / 4,706.47 / 5,310.93 |

At 5,000 sheets the new median parser milestone was 168.12 ms. Page ten
arrived at 192.82 ms and the middle page at 1,708.64 ms. This leaves an
important whole-chapter startup cost. The control reported a known total
on every page. Every streamed callback had an unknown total. The binary
grew from 6,041,056 to 6,042,672 bytes. The allocation counter covers
requests made over the full operation, distinct from resident memory.

| Pages | Requests before | Requests after | Bytes before | Bytes after |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 374,270 | 373,752 | 69,586,933 | 69,088,133 |
| 500 | 1,854,006 | 1,851,423 | 342,736,541 | 339,710,685 |
| 1,000 | 3,703,676 | 3,698,508 | 684,782,594 | 678,539,906 |
| 5,000 | 18,524,496 | 18,498,665 | 3,468,755,026 | 3,436,633,042 |

The [alternating control](results/composed/paired.ndjson) ran without
other project builds. Other workloads on the same host included sustained
video encoding. There are 34 adjacent process pairs per size in alternating
order. Each process performs five warm-ups then three measured compositions.
The same input and allocation counts are verified on both binaries across
all 102 observations per version. Per-version p50 / p95 / p99 in ms follow.

| Pages | First before | First after | Full before | Full after |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 51.41 / 189.10 / 220.44 | 4.90 / 22.81 / 31.77 | 52.44 / 192.08 / 221.78 | 52.34 / 206.43 / 299.20 |
| 500 | 378.04 / 797.20 / 907.93 | 19.33 / 80.41 / 118.54 | 439.33 / 815.99 / 922.27 | 461.91 / 885.05 / 1,179.70 |

Compare the median observation in each process to its neighbor.
For 100 pages the median relative first-page change across the 34 pairs
was −90.57%. For 500 it was −93.12%. The paired full-time changes were
+0.05% (quartiles −3.23%, +7.42%) and +1.86% (−2.77%, +8.62%).
Scheduling variability is visible in both tails. These data support
earlier access to actual pages. Full time needs a separate regression
budget on an idle reference machine.

### Named destinations on authored sheets (#2474)

Use the original 61-case trace at `$out` and the same alias file as in
the [sheet note control](#baseline-for-notes-cited-inside-template-pages-2474).
Generate both reference traces in fresh directories. The two host builds
produced byte-identical inputs, font metadata and layout projections.
The comparison fails unless every requested case matches. Omitting
`--require` requires the entire corpus. Use `--read` with a captured trace
in place of the binary for an independent comparison.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$be" "$out/jumps-$be" --jumps
done
cmp "$out/jumps-wasm/expected.ndjson" "$out/jumps-native/expected.ndjson"
python3 -B rust/migration/composed/layout.py "$out/jumps-wasm" \
  rust/target/release/examples/composed_layout --jumps --measure \
  --capture "$out/jumps-rust.ndjson" --report "$out/jumps-report.json"
```

Before native routing, one of 25 inputs matched completely. All opened
and converged. Eighteen agreed on page count, 46/95 frame successors
and 46/95 predecessors agreed. Two documents lacked missing-destination
warnings. The sole complete match did not overflow. Compare
[WASM](baseline/composed/jumps-wasm.ndjson) and
[Node add-on](baseline/composed/jumps-native.ndjson) using the existing
TS controller with the [native control](baseline/composed/jumps-rust.ndjson)
on the shared M4, five warm-ups then 101 builds in ms, nearest-rank
p50 / p95 / p99. As for notes the old hosts adopt input during the
build, and Rust works on an already adopted document. Counts and bytes
are the medians of the Rust allocator requests. The failed controls
were performing different layout work. Other project jobs were running.

| Case | WASM host | Node add-on host | Native control | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| No overflow | .6316 / 1.2930 / 1.9089 | .8693 / 2.7152 / 3.9662 | .5969 / .8018 / .8280 | 494 | 152,476 |
| Intervening page | 1.1938 / 2.0733 / 2.8076 | 1.4553 / 3.9183 / 4.4113 | 6.9785 / 9.7206 / 17.1710 | 1,208 | 252,914 |
| One long paragraph | 3.9857 / 6.7669 / 11.0735 | 3.8742 / 8.3656 / 13.9138 | 5.5613 / 8.3410 / 9.0343 | 4,173 | 2,076,554 |
| Competing stories | 1.5325 / 1.8800 / 2.9085 | 2.2631 / 6.5709 / 9.6701 | 13.3828 / 17.7698 / 22.6378 | 1,527 | 301,255 |
| Lighthouse book | 84.7698 / 111.4380 / 144.5421 | 90.6672 / 127.9163 / 173.7839 | 56.0744 / 67.5441 / 73.5467 | 58,529 | 8,345,256 |

The [first routed run](results/composed/jumps-rust.ndjson) uses the
same requests and sample counts. The native examples assert that
repeated layouts reproduce the same sheets. The guard checks the
empty search path, font aliases and pinned host output. See the
[layout comparison](CONFORMANCE.md#named-story-continuations) for the
two remaining IDML mismatches. The measurements below include changes
to both the work and scheduling. They do not prove a general speedup.

| Case | Native p50 / p95 / p99, ms | Requests | Bytes |
| --- | ---: | ---: | ---: |
| No overflow | .3683 / .4056 / .4958 | 487 | 151,196 |
| Intervening page | 3.1271 / 3.3293 / 3.4635 | 1,176 | 256,342 |
| One long paragraph | 2.3936 / 2.7136 / 2.9955 | 2,793 | 1,709,275 |
| Competing stories | 5.4802 / 5.6390 / 5.7342 | 1,320 | 275,043 |
| Lighthouse book | 54.7957 / 57.1762 / 60.7533 | 59,378 | 8,402,947 |

### Looking up a physical continuation in a long book (#2445, #2446)

Run the [named controls](#named-destinations-on-authored-sheets-2474)
to obtain the verified attribute rule and reference fonts. The
[pre-index run](baseline/composed/linked.ndjson) generates two kinds
of chapter. A single jump from the first to the last sheet passes
intervening authored content in the sparse case. In the dense case a
single story goes through every sheet in order. Each sheet contains
exactly two lines. The probe checks every frame name, link, receiving
ID, line and page number during a complete in-process layout. Only the
lookup is repeated. The opaque target ID is for the last sheet. A
consumer searching the complete page stream by ID was the fallback
being measured. A consumer that happens to know the page number can
already look up the page by index.

```sh
python3 -B rust/migration/composed/linked.py "$out/jumps-wasm" \
  rust/target/release/examples/composed_layout "$out/addresses.ndjson"
```

The same shared M4, five warm-up lookups, 101 samples. Wall ms,
nearest-rank p50 / p95 / p99. First page and total composition are single
observations with concurrent builds. They include the work of resolving
multiple jumps but exclude input construction and opening. The scan had
two allocation requests (96 bytes) at 100 pages and three (224 bytes)
at every larger size for the traversal stack. No data are exchanged with
a language host within the query.

| Pages | Links | First / full, ms | Composition requests | Composition bytes | Lookup, ms |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 1 | 2.61 / 6.43 | 42,742 | 6,321,854 | .000416 / .000458 / .000459 |
| 100 | 99 | 5.72 / 7.24 | 36,364 | 4,925,633 | .000417 / .001250 / .009292 |
| 500 | 1 | 5.06 / 25.47 | 164,207 | 25,611,307 | .007708 / .007917 / .016750 |
| 500 | 499 | 17.13 / 24.90 | 131,701 | 18,477,441 | .002417 / .002542 / .002625 |
| 1,000 | 1 | 13.27 / 54.51 | 316,039 | 49,397,552 | .015583 / .026291 / .067625 |
| 1,000 | 999 | 46.13 / 87.50 | 250,874 | 35,430,715 | .015291 / .016834 / .078417 |
| 5,000 | 1 | 52.90 / 405.62 | 1,530,648 | 242,355,585 | .070709 / 1.860833 / 4.363750 |
| 5,000 | 4,999 | 204.53 / 596.72 | 1,204,159 | 179,001,707 | .034083 / .379916 / 6.862000 |

### Indexed navigation of frame links (#2445, #2446)

The same command now checks that following a link returns the very same
page and frame as the scan. [All samples](results/composed/linked.ndjson)
include the scan on the same snapshot. The indexed lookup makes **zero**
allocation requests at all eight sizes and densities. On 5,000 pages the
extra *composition* requests over [the original measurement](baseline/composed/linked.ndjson)
are 3 for one jump (+784 requested bytes) and 769 for a fully linked
story (+292,656 bytes). These are cumulative heap requests, not RSS.

Shared M4 under substantial unrelated video encoding load. The single
first and full wall times record that load and cannot establish the effect
on composition throughput. Both query columns are p50 / p95 / p99 µs,
five warmups then 101 individual calls. The fastest values are around one
clock tick. Scheduling also affects the long tails, especially the scans.
The public operation checks the source frame, resolves the physical
chapter, looks up the linked ID and returns references into the snapshot.

| Pages | Links | First / full ms (n=1) | Scan µs | Index µs |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 1 | 4.14 / 17.56 | 1.125 / 1.208 / 1.250 | .083 / .084 / .125 |
| 100 | 99 | 5.19 / 6.31 | .416 / .458 / .459 | .042 / .042 / .042 |
| 500 | 1 | 7.64 / 175.11 | 2.459 / 3.125 / 11.708 | .042 / .125 / .292 |
| 500 | 499 | 63.76 / 81.09 | 7.292 / 7.583 / 9.333 | .250 / .250 / .292 |
| 1,000 | 1 | 14.67 / 918.72 | 5.542 / 20.458 / 3,903.708 | .084 / .167 / 2.750 |
| 1,000 | 999 | 698.20 / 915.08 | 16.250 / 80.709 / 308.459 | .250 / .917 / 398.625 |
| 5,000 | 1 | 233.10 / 4,600.84 | 34.958 / 30,182.542 / 90,227.208 | .125 / 2.709 / 3.167 |
| 5,000 | 4,999 | 1,778.11 / 7,895.53 | 52.583 / 36,636.500 / 76,292.333 | .208 / 5.584 / 10.458 |

### Named frame typography and inner resource placement (#2474)

Use the original 61 inputs and the same recorded aliases as the
named-page test. The additional fixtures exercise quoted text, adjacent
paragraph styles, one style around multiple paragraphs, hanging indents,
numbered runs, Roman numbering and bullet lists. The inner object control
covers the original inputs, independent of the additional twenty.

```sh
for be in wasm native; do
  for suite in objects spacing; do
    POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
      "$out/$be" "$out/$suite-$be" "--$suite"
  done
done
for suite in objects spacing; do
  cmp "$out/$suite-wasm/expected.ndjson" "$out/$suite-native/expected.ndjson"
done
bin=rust/target/release/examples/composed_layout
python3 -B rust/migration/composed/objects.py "$out/wasm" "$out/objects-wasm" \
  "$bin" --report "$out/object-gaps.json" --strict
python3 -B rust/migration/composed/layout.py "$out/spacing-wasm" \
  "$bin" --spacing --measure --report "$out/spacing-gaps.json"
```

Both 1.x engines agree byte for byte on the [spacing](baseline/composed/spacing.sha256)
and [inner geometry](baseline/composed/objects.sha256) traces.
The two commands check the full sets and exit unsuccessfully while gaps
remain. Run each independently in a fresh output directory. Reports
keep the controls and identify the first divergent coordinate or value
within each comparison. The old release probe chose its timed examples
by key. For compatibility the spacing runner reuses three timing slots,
restores the case IDs and leaves the Markdown, resources and settings
unchanged. The reference and result must have the same ordered IDs.

Before the spacing work, the native binary from bc77a05a9 matched 2/20
projections and 19/20 line break arrays. Loaded M4, five warm-ups then
101 builds per row, ms p50 / p95 / p99. Node runs include the JS pipeline
with the selected accelerator. Rust times complete composition of the
already opened publication. Heavy concurrent encoding makes wall-time
differences inconclusive. Keep these samples to document contention and
use fresh pairs to study throughput. Requested bytes include reallocations.

| Control | [1.x WASM](baseline/composed/spacing-wasm.ndjson) | [1.x Node native](baseline/composed/spacing-native.ndjson) | [Rust](baseline/composed/spacing-rust.ndjson) | Rust requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Quotation | 4.686 / 81.288 / 101.938 | 2.042 / 62.793 / 98.982 | .933 / 36.855 / 89.574 | 523 / 147,766 |
| 75 px and 30 px | 7.740 / 70.759 / 107.235 | 1.868 / 81.688 / 125.807 | 1.876 / 67.782 / 82.201 | 446 / 127,954 |
| Numbers 8 through 11 | 3.683 / 65.377 / 91.649 | 1.788 / 82.704 / 114.194 | 33.053 / 130.802 / 165.935 | 664 / 141,658 |

### Repeating the placement measurements after contention (#2446, #2474)

Same M4, binaries and commands. The four unrelated video encoders had
finished. [New linked runs](results/composed/linked-repeat.ndjson)
retain all eight samples for first and full layout (one per size and
density) and 101 samples per query after five warm-ups. For 5,000 pages
and one jump the first page took 25.52 ms, full layout 134.32 ms.
For 4,999 jumps those values were 88.50 and 240.88 ms. The two
indexed lookups still allocated nothing.

| Links in 5,000 pages | Scan p50 / p95 / p99 µs | Index p50 / p95 / p99 µs |
| ---: | ---: | ---: |
| 1 | 33.375 / 34.458 / 34.792 | .125 / .167 / .167 |
| 4,999 | 33.542 / 34.125 / 34.416 | .166 / .167 / .208 |

The [first post-change spacing run](results/composed/spacing-rust.ndjson)
has different load from its control. A fresh paired run follows, with
unchanged trace hashes. Times are ms p50 / p95 / p99 over 101 warm
calls. Rust composes an open project, the 1.x JS controller builds from
the source request. In this small list the Rust path remains slower in
wall time even though requests fell from 664 to 641 (141,658 to
123,958 requested bytes) and all the compared geometry now agrees.

| Control | [1.x WASM](baseline/composed/spacing-repeat-wasm.ndjson) | [1.x Node native](baseline/composed/spacing-repeat-native.ndjson) | [bc77a05a9](baseline/composed/spacing-repeat-rust.ndjson) | [177663c4f](results/composed/spacing-repeat-rust.ndjson) |
| --- | ---: | ---: | ---: | ---: |
| Quotation | .363 / .867 / 1.289 | .365 / .968 / 1.399 | .377 / .393 / .402 | .374 / .384 / .386 |
| Collapsed margins | .347 / .465 / 1.452 | .349 / .451 / 1.369 | .706 / .733 / .757 | .699 / .725 / .732 |
| Numbers 8 through 11 | .338 / .549 / 1.653 | .345 / .578 / .651 | 2.613 / 3.242 / 4.620 | 2.748 / 3.856 / 5.814 |

### Figure words, labels and notes (#2474)

Use the original output directory from the placement controls and a
release build of `composed_layout` as above. The figure suite checks
the placeholder and the independent field model in two invocations.
A failed comparison exits with status 1. The optional `--only KEY`
selects a case after validating the entire input and reference.
Acceptance runs and benchmarks must include the complete input.

```sh
for be in wasm native; do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$be" "$out/figures-$be" --figures
done
for file in inputs.ndjson expected.ndjson fields.ndjson aliases.json; do
  cmp "$out/figures-wasm/$file" "$out/figures-native/$file"
done
python3 -B rust/migration/composed/layout.py "$out/figures-wasm" "$bin" \
  --figures --measure --report "$out/figure-gaps.json"
python3 -B rust/migration/composed/objects.py "$out/wasm" "$out/figures-wasm" \
  "$bin" --figures --strict --report "$out/field-gaps.json"
```

Both 1.x hosts agree on the [four pinned files](baseline/composed/figures.sha256).
The pre-wording release runner agrees on 0/23 frame projections and
2/23 inner records. Its very short times on figure fences reflect work
it skipped, including setting the actual caption. Do not compare them
as equivalent throughput. Same warm-up and sampling rules, ms.

| Control | [1.x WASM](baseline/composed/figures-wasm.ndjson) | [1.x Node native](baseline/composed/figures-native.ndjson) | [Rust before](baseline/composed/figures-rust.ndjson) | Rust requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Catalog only | .391 / 1.008 / 1.583 | .397 / 1.091 / 1.909 | .694 / .741 / .754 | 489 / 207,905 |
| Figure fields | .343 / .422 / 1.714 | .351 / .540 / 1.921 | .010 / .011 / .011 | 272 / 41,491 |
| Mixed language | .347 / .516 / 2.982 | .355 / .514 / .641 | .010 / .011 / .011 | 278 / 43,079 |

The [native repeat after caption layout](results/composed/figures-rust.ndjson)
matches 23/23 frame and 23/23 inner projections. The three medians
remain higher than either 1.x host. This measures a new composition of
the same input on a warm engine. It does not measure isolated edits.

| Control | Rust ms p50 / p95 / p99 | Requests / bytes p50 |
| --- | ---: | ---: |
| Catalog only | .722 / .789 / 1.188 | 490 / 208,385 |
| Figure fields | .735 / 1.423 / 2.330 | 642 / 211,090 |
| Mixed language | .729 / .759 / .779 | 702 / 245,218 |

### Balanced columns in a named frame (#2474)

Use the fixed aliases and the original pair of output directories.
The [input, host projection and faces](baseline/composed/columns.sha256)
match across 1.x WASM and the Node native binding. The 37 cases exercise
one to six columns, an excessive count, headings, independent body
minima, authored and natural heights, padding, shrink, continuations
and a linked pair. Reproduce from the repository root.

```sh
for be in wasm native; do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$be" "$out/columns-$be" --columns
done
for file in inputs.ndjson expected.ndjson aliases.json; do
  cmp "$out/columns-wasm/$file" "$out/columns-native/$file"
done
python3 -B rust/migration/composed/layout.py "$out/columns-wasm" "$bin" \
  --columns --measure --report "$out/column-gaps.json"
```

At `841f921b8` the Rust runner matches 4/37 complete projections and
37/47 line break arrays. Common failures include estimating height
from a mean, shrinking before choosing legal cuts and placing the
second column using a scaled gap. Times in ms, five warmups then 101
samples per control. Each cell reports p50 / p95 / p99.

| Control | [1.x WASM](baseline/composed/columns-wasm.ndjson) | [1.x Node native](baseline/composed/columns-native.ndjson) | [Rust before](baseline/composed/columns-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Nine lines | .355 / .511 / 1.295 | .387 / .954 / 1.444 | 1.279 / 1.351 / 1.439 | 999 / 154,758 |
| Keep heading | .352 / .436 / 1.581 | .327 / .391 / 1.297 | 4.151 / 5.131 / 13.176 | 1,315 / 200,293 |
| Two paragraphs and a heading | .357 / .447 / .529 | .328 / .406 / .492 | 3.804 / 3.956 / 3.976 | 1,439 / 459,067 |

The [first balanced Rust repeat](results/composed/columns-rust.ndjson)
matches all 37 projections. Reducing speculative shrink trials lowers
work, especially when an authored heading moves into the second column.
The heading cases still trail the warm 1.x hosts.

| Control | Rust ms p50 / p95 / p99 | Requests / bytes p50 |
| --- | ---: | ---: |
| Nine lines | .386 / .435 / .439 | 562 / 109,435 |
| Keep heading | .970 / .987 / 1.003 | 712 / 136,583 |
| Two paragraphs and a heading | 1.010 / 1.026 / 1.033 | 811 / 250,756 |

### Stop matching when the font stack is full (#2446, #2474)

The differential fixtures deliberately stress family matching. The
fixed alias run registers 30 extra family names using four Garamond
faces per name. These numbers characterize that many-family workload.
Do not extrapolate the ratios to a small font library, a long native
book, a cold process or JavaScript bindings.

Run the spacing, columns and figures commands above with `--measure`
and `--capture` at `b82fbfa56` and after the change. The release
profile times `Engine::compose` on the same document without JSON
output in the timer. Five warmups and 101 samples per case. Read the
[before](baseline/composed/font-stacks.ndjson) and
[after](results/composed/font-stacks.ndjson) samples in ms. Both
columns use p50 / p95 / p99. Median allocation count and requested
bytes are unchanged across every row.

| Control | Before | After |
| --- | ---: | ---: |
| Quotation | .3414 / .3764 / .3812 | .0486 / .0522 / .0549 |
| Collapsed margins | .6289 / .6935 / .7315 | .0316 / .0326 / .0344 |
| List crossing ten | 2.4933 / 2.6778 / 2.8040 | .0458 / .0470 / .0496 |
| Nine lines | .3713 / .3968 / .4062 | .0475 / .0650 / .3246 |
| Keep heading | 1.0117 / 1.0781 / 1.1393 | .0641 / .1591 / .1693 |
| Two paragraphs and a heading | 1.1062 / 1.1252 / 1.1415 | .0982 / .1010 / .1052 |
| Catalog only | .6749 / .7003 / .7118 | .0475 / .0504 / .0515 |
| Figure fields | .6846 / .7869 / .8802 | .0624 / .0655 / .0664 |
| Mixed language | .6455 / .6763 / .6995 | .0606 / .0611 / .0637 |

A sampling profile of the heading probe identified repeated trimming
inside the face scan and continued matching after four distinct slots
were occupied. Normalize the requested name once, stop at the first
exact rank, and stop visiting fallbacks at the shaper's capacity.
There is no new cache or synchronization. The 80 focused layout
values agree before and after. The full 61-document native captures
compare byte for byte under both font policies and in the inner
geometry trace, including the still-open differences from 1.x.

### Capitals in composed paragraphs (#2444, #2474)

Use the same pinned aliases. Primary inputs and both host projections
are checked against [three hashes](baseline/composed/caps.sha256).

```sh
for be in wasm native; do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$be" "$out/caps-$be" --caps
done
for file in inputs.ndjson expected.ndjson aliases.json; do
  cmp "$out/caps-wasm/$file" "$out/caps-native/$file"
done
python3 -B rust/migration/composed/layout.py "$out/caps-wasm" "$bin" \
  --caps --measure --report "$out/caps-gaps.json"
```

At `13890c138` the existing Rust probe matches only 3 of 30 controls.
It measures the original letters without a capital transformation,
so this comparison includes unequal work. Same five warmups, 101
samples, p50 / p95 / p99 in ms.

| Control | [1.x WASM](baseline/composed/caps-wasm.ndjson) | [1.x Node native](baseline/composed/caps-native.ndjson) | [Rust before](baseline/composed/caps-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Inline | .481 / 1.311 / 2.346 | .379 / 1.282 / 2.188 | .026 / .030 / .053 | 365 / 94,664 |
| Mixed marks | .453 / 1.091 / 2.903 | .342 / 1.016 / 2.301 | .057 / .060 / .072 | 503 / 195,751 |
| Wrapped | .424 / 1.340 / 4.037 | .365 / .881 / 1.249 | .076 / .080 / .093 | 594 / 165,759 |

The [native run with case-aware runs](results/composed/caps-rust.ndjson)
matches all 30 projections. The inline median is .0275 ms (.0712 / .0810
at p95 / p99, 382 requests for 64,535 bytes). Mixed marks measure
.0616 / .0651 / .0868 ms (527 / 198,178), wrapped text measures
.0814 / .1279 / .5929 ms (619 / 169,694). These are isolated frames.
The new segmentation increases request counts, and the wrapped tail
is sensitive to concurrent test load. There is no interactive book
latency claim from these samples.

### Inline swatches (#2444, #2474)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `swatch` in place of `caps`. The 30 controls include authored
and missing palette keys, shape dimensions, continuations, adjacency
to links, script routing and wrapping. The 1.x WASM and native addon
return identical [inputs and projections](baseline/composed/swatch.sha256).
Only one projection matches the Rust probe at `371a23e1a`. Values
in ms are p50 / p95 / p99 across 101 timed compositions.

| Control | [1.x WASM](baseline/composed/swatch-wasm.ndjson) | [1.x Node native](baseline/composed/swatch-native.ndjson) | [Rust before](baseline/composed/swatch-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Attached | .356 / .600 / 1.368 | .359 / .669 / 1.469 | .0277 / .0296 / .0299 | 381 / 112,569 |
| Rounded | .307 / .474 / 2.018 | .305 / .399 / 1.453 | .0244 / .0271 / .0577 | 404 / 102,184 |
| Wrapped | .340 / 1.073 / 1.362 | .328 / .432 / 1.587 | .0605 / .0626 / .0645 | 588 / 175,434 |

The Rust run has zero advance for these objects and fewer lines in
the wrapped case. Compare costs only with that limitation in view.

With [native color boxes](results/composed/swatch-rust.ndjson) all
30 controls match. Attached runs measure .0258 / .0278 / .0327 ms
(390 requests for 73,088 bytes at p50), rounded .0230 / .0299 /
.0635 ms (422 / 76,093) and wrapped .0594 / .0694 / .0996 ms
(630 / 176,529). The extra requests include retained vector geometry.
These local composition measurements exclude rasterization.

### Named paragraphs inside callouts (#2444, #2474)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `insets` in place of `caps`. Both 1.x paths agree on
[34 controls](baseline/composed/insets.sha256) across 47 pages.
The Rust release probe at `2d43992a3` matches 12 cases. Differences
include ignored spacing inherited by the box and incomplete fence
ranges at a frame cut. Times are p50 / p95 / p99 in ms, 101 samples
after five warmups.

| Control | [1.x WASM](baseline/composed/insets-wasm.ndjson) | [1.x Node native](baseline/composed/insets-native.ndjson) | [Rust before](baseline/composed/insets-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Plain | .411 / .942 / 1.657 | .411 / 1.173 / 2.187 | .0457 / .0538 / .1392 | 980 / 171,545 |
| Two styles | .370 / .520 / 1.558 | .362 / .517 / 1.326 | .0470 / .0599 / .1340 | 1,040 / 183,067 |
| Continuation | 1.014 / 1.885 / 2.483 | .900 / 1.316 / 2.382 | .0741 / .1105 / .1550 | 1,381 / 238,803 |

The [native follow-up](results/composed/insets-rust.ndjson) matches
all 34 cases, including the IDML import. Plain text measures .0470 /
.0584 / .0933 ms (982 requests for 171,621 bytes), the two named
styles .0506 / .1185 / .1444 ms (1,044 / 184,023) and the continued
story .0826 / .1934 / .2155 ms (1,385 / 239,759). Full workspace
tests were running during the latter capture. The tail has wide
variance and the medians are slightly higher. This is a correctness
change with extra layout work.

### Facing page content (#2445, #2447, #2474)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `spreads` in place of `caps`. The 1.x paths agree on
[41 controls](baseline/composed/spreads.sha256) including 84 composed
pages. Unlike the basic layout trace, this gate also checks the
opposite page, bleed clip and reversed or translated lines on the
other page. At `4e6e8f79a` the native probe lacks those fields
entirely, so it matches zero whole projections. Six match if only
the two new page fields are set aside. The gate keeps those fields.

| Control | [1.x WASM](baseline/composed/spreads-wasm.ndjson) | [1.x Node native](baseline/composed/spreads-native.ndjson) | [Rust before](baseline/composed/spreads-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Centered | 1.385 / 30.120 / 56.017 | 1.378 / 60.642 / 108.413 | .0764 / .0863 / .1116 | 427 / 121,124 |
| Other frames | 1.825 / 33.291 / 48.587 | 2.804 / 81.216 / 108.796 | .1298 / .1545 / 8.9588 | 681 / 160,919 |
| Gutter resize | .659 / 51.906 / 73.774 | 1.032 / 36.909 / 66.662 | .0264 / .0383 / .2179 | 406 / 115,818 |

The capture includes unrelated simultaneous video encoding and
compiler activity. Keep the 101 measured samples and five warmups
per case, with p50 / p95 / p99 in ms, for diagnosis. Do not rank
implementations from these wall times. Allocation counts come from
the measured process alone.

### One long story in a multicolumn frame (#2475)

Reuse the immutable `columns-wasm` capture above and the release build
of `composed_layout` without default features. `chains.py` verifies the
input hashes, keeps the design and font of `next-paragraphs` and gives
one frame 6 lines per sheet. Each line is a separate paragraph or a
hard break within a single paragraph. The program checks every line,
source interval, column position and chain link. It retains a digest
of the entire placement for exact replays.

```sh
python3 -B rust/migration/composed/chains.py "$out/columns-wasm" "$bin" \
  --compare rust/migration/baseline/composed/chains.ndjson
```

[Initial run](baseline/composed/chains.ndjson) at `4e6e8f79a`, five
warmups and two counted compositions after the initial reference.
Both counted runs agree on request counts and sizes. The load included
separate video encoders. Use the short run for allocations and
correctness. Add `--full` to collect 101 samples for latency. The
short run does not estimate tail percentiles.

| Sheets | Paragraph requests | Requested bytes | Hard break requests | Requested bytes |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 34,351 | 14,865,925 | 22,380 | 9,100,926 |
| 500 | 173,553 | 259,555,381 | 112,681 | 159,178,430 |
| 1,000 | 349,659 | 983,953,650 | 226,959 | 604,044,955 |
| 5,000 | 1,780,418 | 21,940,844,946 | 1,155,798 | 13,500,866,651 |

Counts cover composition only, including reallocations. The timed
operation excludes validation, JSON projection and process startup.
The peak resident size from `/usr/bin/time -lp` around the complete
driver was 415,137,792 bytes and includes work outside the measured
operation. The allocation columns are cumulative traffic.

### Facing page replay with shared glyphs

The [native replay](results/composed/spreads-rust.ndjson) of the
[41 controls](#facing-page-content-2445-2447-2474) measured the following
p50 / p95 / p99 in ms, again under concurrent video encoding.

| Control | Compose | Median requests | Requested bytes |
| --- | ---: | ---: | ---: |
| Centered | .0327 / .0882 / .1339 | 437 | 123,742 |
| Other frames | .1393 / 1.4421 / 9.8486 | 687 | 161,737 |
| Gutter resize | .0625 / 2.0599 / 8.1680 | 406 | 115,938 |

The centered frame adds ten allocations and 2,618 requested bytes.
The new page stores a view. An integration test also checks pointer
identity of the borrowed fragment. Do not infer a latency improvement
from these noisy measurements.

### Containing areas of stacks and rows (#2474)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `groupbox` in place of `caps`. The [pinned projections](baseline/composed/groupbox.sha256)
cover 36 cases and 48 pages. Both 1.x paths agree on every field.
The Rust spread layout at `c573b48f7` matches 3/36 complete cases
and 54/77 line break arrays. There are 292 open comparisons across
the 36 cases. Most start at a member which should inherit the
declared group area. Other cases include elastic groups, pins,
local anchors, grid cells, row growth, spreads and writing axes.

| Control | [1.x WASM](baseline/composed/groupbox-wasm.ndjson) | [1.x Node native](baseline/composed/groupbox-native.ndjson) | [Rust before](baseline/composed/groupbox-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Placement | 1.3335 / 38.3799 / 58.9721 | 1.7262 / 35.6004 / 41.1508 | .0772 / .2687 / 1.8034 | 604 / 186,469 |
| Grid cell | 5.0412 / 60.8315 / 104.1824 | 1.5885 / 75.1555 / 94.5642 | .2106 / 3.7142 / 15.7156 | 604 / 186,469 |
| First side | 2.2666 / 59.8825 / 103.1886 | 2.2148 / 45.3959 / 78.7653 | .1875 / 7.6818 / 22.1510 | 641 / 186,689 |

Five warmups and 101 observations. Wall times are p50 / p95 / p99
in ms. Video encoding and compilation ran concurrently on the host.
Preserve the raw samples for attribution. Avoid speed comparisons.

### Querying a single template page from a binding (#2450, #2474)

Use the [spread inputs](#facing-page-content-2445-2447-2474).
Run a persistent protocol 1 host with one EB Garamond face. After
opening and composing, send a prebuilt `page` request for each half
with and without glyphs. The clock covers Rust request decoding,
projection and response encoding. It excludes consumer parsing,
transport, layout and validation. Compare every response byte for
byte with the first reply. Discard five warmups. The [12 initial
series](baseline/composed/frame-query.ndjson) retain all 101 samples
in ms. The table gives selected p50 / p95 / p99 values in µs.

```sh
(cd rust && cargo build --locked --release -p postext-session \
  --no-default-features --example frame_query)
PATH="" rust/target/release/examples/frame_query < "$out/spreads-wasm/inputs.ndjson"
```

| Control | Page | Glyphs | Reply bytes | Query µs |
| --- | ---: | --- | ---: | ---: |
| Centered | 1 | No | 1,126 | 25.46 / 32.67 / 50.17 |
| Centered | 1 | Yes | 4,597 | 44.75 / 99.38 / 211.29 |
| Centered | 2 | Yes | 272 | 2.29 / 2.38 / 2.38 |
| Other frames | 1 | Yes | 6,663 | 69.75 / 173.58 / 245.62 |
| Other frames | 2 | Yes | 2,490 | 24.58 / 28.58 / 69.50 |

In the initial host all twelve responses omit the template and frame
addresses. The 272-byte response has no local fragments and no way
to find the facing content. The capture ran with concurrent builds
and video encoding. Compare reply sizes independently of elapsed time.

### Replaying the same spread and group binaries after video encoding

The following measurements come from a second capture of the exact
same inputs and binaries after the external encoders finished. The
input, expected and alias files matched the original hashes. The host
still had one compiler and, briefly, one native benchmark running.
p50 / p95 / p99 in ms, 101 samples after five warmups.

| Spread | [1.x WASM](results/composed/spreads-quiet-wasm.ndjson) | [1.x Node native](results/composed/spreads-quiet-native.ndjson) | [Rust before](results/composed/spreads-quiet-before.ndjson) | [Rust replay](results/composed/spreads-quiet-after.ndjson) |
| --- | ---: | ---: | ---: | ---: |
| Centered | .4233 / 1.1990 / 1.7235 | .4057 / 1.7919 / 2.5517 | .0318 / .0349 / .0390 | .0321 / .0338 / .0458 |
| Other frames | .4965 / .6968 / 1.9790 | .5213 / 1.1123 / 3.3170 | .0564 / .0672 / .0932 | .0563 / .2037 / .3339 |
| Gutter resize | .2883 / .4699 / .5686 | .2867 / .3722 / .5463 | .0266 / .0340 / .0387 | .0269 / .1438 / .3222 |

All three Rust medians are within .0003 ms of their previous
implementation. The two latter p99s are higher. The match counts
remain 0/41 and 39/41. Rust allocation counts and volumes repeat
exactly.

| Group | [1.x WASM](results/composed/groupbox-quiet-wasm.ndjson) | [1.x Node native](results/composed/groupbox-quiet-native.ndjson) | [Rust before](results/composed/groupbox-quiet-before.ndjson) |
| --- | ---: | ---: | ---: |
| Placement | .3940 / .5765 / 1.4642 | .4082 / 1.5170 / 2.6032 | .0756 / .0811 / .1142 |
| Grid cell | .3399 / .8042 / 2.3037 | .3399 / .7001 / 1.2263 | .0739 / .0808 / .1123 |
| First side | .5170 / 1.4832 / 2.7989 | .4720 / .7920 / 2.9758 | .0745 / .0775 / .0804 |

The group baseline still matches 3/36 placements. A shorter, wrongly
measured line stack can be cheaper to compose. Keep this table for
the cost of correcting the layout.

### Limiting the remaining story at a column cut

[Replaying the allocation probe](results/composed/chains.ndjson)
against the [eight original digests](baseline/composed/chains.ndjson)
gives the following allocation requests per composition. Both counted
iterations agreed on every value. The original measurements are in
[the multicolumn baseline](#one-long-story-in-a-multicolumn-frame-2475).

| Sheets | Paragraph requests | Requested bytes | Hard break requests | Requested bytes |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 32,731 | 5,633,893 | 21,207 | 3,433,182 |
| 500 | 162,060 | 27,489,557 | 104,528 | 16,393,886 |
| 1,000 | 323,709 | 55,402,034 | 208,670 | 33,028,827 |
| 5,000 | 1,616,747 | 271,968,722 | 1,041,697 | 167,477,147 |

At 5,000 pages the requested volume drops by about 98.8% with
either separator. The first replay's peak RSS from the complete
driver was 491,241,472 bytes, up from 415,137,792 in the initial
capture under much greater system pressure. The result requires
a separate residency check. No memory ceiling follows from the
reduction in cumulative allocator traffic.

### Resolving group areas before shaping

The [native replay](results/composed/groupbox-rust.ndjson) uses the
[same 36 cases](#containing-areas-of-stacks-and-rows-2474) after
the video work finished, alongside a compiler and the column probe.
Times give p50 / p95 / p99 in ms, five warmups and 101 samples.

| Control | Compose | Median requests | Requested bytes |
| --- | ---: | ---: | ---: |
| Placement | .1885 / .2092 / .2532 | 1,263 | 342,447 |
| Grid cell | .0776 / .0784 / .0862 | 672 | 189,515 |
| First side | .0780 / .0803 / .0919 | 698 | 192,780 |

The placement case now breaks the lead into two lines in its real
490 px width. Its median exceeds the earlier .0756 ms. The grid
case now has three lines. Both use the same heights as the hosts.

### Per-page binding cost with frame addresses

Repeat the [single-page recipe](#querying-a-single-template-page-from-a-binding-2450-2474)
with the same inputs and native release flags, five warmups and
101 replies after video encoding. One column benchmark ran alongside
the probe. Selected p50 / p95 / p99 values are in µs.

| Control | Page | Glyphs | Bytes before → after | [Before](results/composed/frame-query-before.ndjson) | [After](results/composed/frame-query-after.ndjson) |
| --- | ---: | --- | ---: | ---: | ---: |
| Centered | 1 | No | 1,126 → 2,144 | 11.83 / 12.67 / 13.21 | 19.96 / 21.42 / 22.79 |
| Centered | 1 | Yes | 4,597 → 5,615 | 44.29 / 44.58 / 44.92 | 52.46 / 53.04 / 58.58 |
| Centered | 2 | Yes | 272 → 1,296 | 2.46 / 2.50 / 2.54 | 10.33 / 24.50 / 31.83 |
| Other frames | 1 | Yes | 6,663 → 8,221 | 66.08 / 146.00 / 163.46 | 78.50 / 82.50 / 99.42 |
| Other frames | 2 | Yes | 2,490 → 4,052 | 24.83 / 25.04 / 25.17 | 35.67 / 36.50 / 42.33 |

The facing page of the centered spread now carries one frame with
the address of its original. It still has zero local fragments.
The additional 1,024 bytes are independent of the glyph option for
this text frame. Titles and panel labels can contain their own glyphs.
Direct Rust calls can still borrow the original fragment and skip
all protocol encoding.

### Stacked frames with insufficient space (#2444, #2474)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `stacks` in place of `caps`. The [pinned projections](baseline/composed/stacks.sha256)
cover 32 cases, 37 reference pages and 89 comparable frames.
Both 1.x paths agree. Native Rust at `3d4638bc9` matches seven
complete cases, 29 page counts and 78 line break arrays. The 308
open comparisons include mismatched sizes and scales, empty slots
reporting no overflow and incorrect continuation links.

| Control | [1.x WASM](baseline/composed/stacks-wasm.ndjson) | [1.x Node native](baseline/composed/stacks-native.ndjson) | [Rust before](baseline/composed/stacks-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Fits | .4270 / 1.0673 / 1.7448 | .4608 / 1.4544 / 2.3606 | .0319 / .0340 / .0377 | 500 / 125,977 |
| All minima | .3517 / .7971 / 2.1963 | .3720 / 1.0594 / 2.5604 | .0396 / .0400 / .0402 | 607 / 133,171 |
| Two donors | .3992 / 1.4947 / 3.1996 | .3671 / .5037 / .9354 | .0494 / .0505 / .0559 | 759 / 152,761 |

Times are p50 / p95 / p99 in ms, five warmups and 101 observations
under concurrent build and benchmark work. The two-donor layout
is incorrect in this native build. Preserve these samples to measure
the cost of resolving it.

### Long multicolumn stories, full samples and residency (#2446, #2475)

Run the [same hashed cases](#one-long-story-in-a-multicolumn-frame-2475)
with `--full`. Each line in [before](results/composed/chains-full-before.ndjson)
and [after](results/composed/chains-full-after.ndjson) retains the input
and placement hashes, 101 samples after five discarded warmups,
request counts and volumes. On macOS `--macos-time` invokes
`/usr/bin/time -lp` around each separate probe and adds peak RSS and
peak memory footprint in bytes. The engine is called with an empty
`PATH`. Times are p50 / p95 / p99 in ms. A concurrent build ran on
the same host during part of the test.

| Sheets | Body | 4e6e8f79a | a29ac1052 |
| ---: | --- | ---: | ---: |
| 100 | Paragraphs | 3.46 / 5.51 / 11.68 | 2.80 / 2.91 / 2.92 |
| 100 | Hard breaks | 2.38 / 2.52 / 3.02 | 2.02 / 2.07 / 2.09 |
| 500 | Paragraphs | 26.34 / 26.71 / 26.92 | 15.71 / 16.02 / 16.09 |
| 500 | Hard breaks | 18.09 / 18.80 / 18.95 | 11.69 / 12.00 / 12.06 |
| 1,000 | Paragraphs | 74.53 / 90.00 / 113.65 | 31.83 / 32.08 / 32.27 |
| 1,000 | Hard breaks | 50.06 / 50.74 / 51.20 | 24.70 / 25.69 / 28.19 |
| 5,000 | Paragraphs | 1,164.12 / 1,384.02 / 1,459.42 | 175.75 / 207.67 / 241.95 |
| 5,000 | Hard breaks | 770.30 / 783.38 / 859.32 | 140.52 / 169.75 / 180.58 |
| 5,000 | Paragraphs, reversed order | 1,134.40 / 1,264.04 / 1,437.45 | 191.43 / 342.49 / 599.63 |
| 5,000 | Hard breaks, reversed order | 756.16 / 787.99 / 816.48 | 137.92 / 165.99 / 185.52 |

Each replay validated every line, source interval, coordinate and
link, then matched the original placement digest. The complete
driver holds a reference snapshot throughout and allocates a JSON
view for verification afterwards. With 5,000 pages of paragraphs
its peak RSS was 754,106,368 → 764,985,344 bytes in the first
pair and 561,496,064 → 684,785,664 in the reversed pair. Keep this
increase visible when sizing the differential runner.

#### One fresh composition

Build the [heap probe](../crates/engine/examples/chain_heap.rs) with
the same [observer](../crates/engine/examples/support/live.rs) in
each revision. The probes above predate these two files. Supply
both files from this change when reproducing those builds. Start
a new process per input. Run the following three times, reversing
revision order for the middle pass.

```sh
(cd rust && cargo build --locked --release --no-default-features \
  -p postext-engine --example chain_heap)
python3 -B rust/migration/composed/chains.py "$out/columns-wasm" \
  rust/target/release/examples/chain_heap --heap --macos-time \
  --compare rust/migration/baseline/composed/chains.ndjson
```

The observer subtracts the starting live byte count with the
document open and fonts registered. It records the high-water mark
and the bytes still live immediately after `compose`. The next
checks walk the native pages, text and links without building a
second copy of the layout. After dropping the result, the difference
from the starting count is 841,783 bytes in every run with the engine
and document still alive. The counters observe Rust allocation
requests and successful changes in allocation size. Allocator
metadata, alignment and page residency are separate. The RSS columns
are medians over three whole fresh processes in bytes.

| Sheets | Body | Live after compose | High water | [RSS before](results/composed/chains-heap-before.ndjson) | [RSS after](results/composed/chains-heap-after.ndjson) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 100 | Paragraphs | 2,668,089 | 3,327,467 | 12,206,080 | 12,288,000 |
| 100 | Hard breaks | 2,021,897 | 2,421,036 | 11,010,048 | 11,010,048 |
| 500 | Paragraphs | 10,122,105 | 12,554,795 | 23,412,736 | 23,166,976 |
| 500 | Hard breaks | 6,873,913 | 8,075,964 | 17,956,864 | 17,842,176 |
| 1,000 | Paragraphs | 19,476,365 | 24,313,451 | 38,207,488 | 37,568,512 |
| 1,000 | Hard breaks | 12,972,173 | 15,346,300 | 26,886,144 | 26,755,072 |
| 5,000 | Paragraphs | 95,429,709 | 116,426,131 | 159,023,104 | 156,762,112 |
| 5,000 | Hard breaks | 62,897,517 | 75,013,060 | 95,977,472 | 96,206,848 |

All three high-water and retained counts agree exactly across both
revisions for each input. A shorter column scan cuts total allocator
traffic and elapsed time. The high-water values show no reduction
for these inputs. The two 5,000-page median process peaks change by
less than 1.5% in either direction. Three runs cannot resolve small
RSS differences reliably. These synthetic single-story cases do
not establish latency or memory limits for an illustrated book.

### Resolving shortages and reserved space

The [native replay](results/composed/stacks-rust.ndjson) of the
[stack suite](#stacked-frames-with-insufficient-space-2444-2474)
uses the same five warmups and 101 samples. Times are p50 / p95 / p99
in ms. The two-donor layout now agrees with the reference down to
the unsatisfied heights on the first and last members.

| Control | Compose | Median requests | Requested bytes |
| --- | ---: | ---: | ---: |
| Fits | .0318 / .0338 / .0357 | 489 | 125,937 |
| All minima | .0428 / .0452 / .0731 | 622 | 135,947 |
| Two donors | .0506 / .0567 / .0821 | 708 | 149,979 |

The three medians differ from the original measurements by under
.004 ms. All eight long column controls still match both the original
projection digest and the allocation figures in `a29ac1052`.

### Stacks on continuation sheets (#2444, #2474)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `stackflow` in place of `caps`. The [pinned projections](baseline/composed/stackflow.sha256)
cover 48 cases and 130 pages. Both 1.x captures agree. Native Rust
at `15f6df3b0` matches 10 complete cases, 31 page counts and 192 of
297 line break arrays. The 1,317 open comparisons include wrong
membership and geometry, breaks and marks on later sheets. The
controls retain short cases and probe empty trailing frames, pins,
occupied siblings, multiple senders, explicit height limits, marks,
alignment, inherited placement and a template that retains all slots.

| Control | [1.x WASM](baseline/composed/stackflow-wasm.ndjson) | [1.x Node native](baseline/composed/stackflow-native.ndjson) | [Rust before](baseline/composed/stackflow-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| 32 lines and an answer | 2.4567 / 6.1138 / 10.8344 | 2.2594 / 3.2633 / 3.6739 | .1092 / .1123 / .1463 | 1,368 / 215,471 |
| 22 lines after a lead | 1.4093 / 2.3915 / 3.0936 | 1.2903 / 1.9950 / 2.2723 | .0855 / .0874 / .0906 | 1,120 / 189,123 |
| 18 lines between siblings | 2.2054 / 3.2309 / 3.8559 | 1.9642 / 2.4065 / 2.9276 | .0863 / .0877 / .0892 | 1,222 / 209,295 |

p50 / p95 / p99 in ms, five warmups and 101 samples. Compilation
overlapped the 1.x measurements. All three native layouts selected
for timing have known differences at this revision.

### Placing each continuation in its own stack

The [native replay](results/composed/stackflow-rust.ndjson) of the
[48 original controls](#stacks-on-continuation-sheets-2444-2474)
includes five warmups and 101 samples. Times are p50 / p95 / p99
in ms. The short page-count and link runs use the same release
binary and pinned inputs.

| Control | Compose | Median requests | Requested bytes |
| --- | ---: | ---: | ---: |
| 32 lines and an answer | .1297 / .1335 / .1390 | 1,566 | 244,077 |
| 22 lines after a lead | .0955 / .0987 / .1031 | 1,230 | 205,177 |
| 18 lines between siblings | .0981 / .1013 / .1054 | 1,281 | 217,562 |

Correcting the three layouts adds .0100 to .0205 ms at the median.
Checks of the earlier independent column chain retain all eight
full placement hashes. Using the already measured natural height
in the first fit check reduces a redundant full-story measurement.
The 5,000-page paragraph case requests 267,250,386 bytes, down from
271,968,722, and the hard-break case 165,379,931, down from 167,477,147.

### Long stacks carrying an answer slot (#2476)

Use the [stackflow](#stacks-on-continuation-sheets-2444-2474)
inputs and release `composed_layout` without default features.
For each size N put 6N − 3 numbered lines in the `answer-32` frame.
The last three leave exactly one answer slot on the last sheet.
Check each word, offset, frame and chain link, the two frame boxes
on every page, empty slots, end-of-story alignment and the digest
of the full placement. 1.x caps an added-page chain at 16 extra
sheets. Use the smaller shared suite to compare hosts. The large
cases compare successive native builds with identical limits.

```sh
python3 -B rust/migration/composed/chains.py "$out/stackflow-wasm" "$bin" \
  --stack --macos-time --compare rust/migration/baseline/composed/stack-chains.ndjson
```

Omit `--macos-time` elsewhere. Add `--full` for 101 observations
after five warmups. The [starting measurements](baseline/composed/stack-chains.ndjson)
at `27efd3a2a` use two counted compositions after the five warmups.
Use this run for placement and allocation checks only.

| Sheets | Paragraph requests | Requested bytes | Hard break requests | Requested bytes |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 35,930 | 5,707,711 | 24,479 | 3,754,453 |
| 500 | 180,448 | 28,279,425 | 122,993 | 18,226,756 |
| 1,000 | 361,092 | 57,011,678 | 246,132 | 36,716,449 |
| 5,000 | 1,806,119 | 282,348,000 | 1,231,152 | 186,805,176 |

### Limiting repeated stack cuts (#2446, #2476)

Use the [original inputs](#long-stacks-carrying-an-answer-slot-2476)
with `--full`. Each cell has p50 / p95 / p99 full native composition
time in ms. [Before](results/composed/stack-chains-before.ndjson)
and [after](results/composed/stack-chains-after.ndjson) include
101 samples per entry after five warmups. Each pass checks the
same input and full placement SHA-256. These runs exercise native
pagination beyond the 1.x chain cap.

| Sheets | Paragraphs before | Paragraphs after | Hard breaks before | Hard breaks after |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 3.39 / 7.15 / 8.19 | 4.49 / 7.56 / 13.51 | 2.53 / 3.39 / 6.06 | 3.04 / 6.68 / 11.83 |
| 500 | 20.27 / 20.98 / 21.36 | 21.63 / 37.30 / 49.65 | 15.56 / 19.64 / 26.87 | 14.17 / 14.70 / 15.39 |
| 1,000 | 46.95 / 48.76 / 65.91 | 36.41 / 39.24 / 48.37 | 34.40 / 35.36 / 35.58 | 28.90 / 30.38 / 30.50 |
| 5,000 | 467.62 / 632.99 / 760.00 | 194.51 / 228.24 / 269.92 | 307.95 / 462.76 / 602.14 | 161.20 / 182.69 / 197.46 |

Allocation counts stay fixed at all four sizes. Each stack turn
requests 264 extra bytes for the optional measurement in the run
map, an additional 1,320,000 bytes for a 5,000-sheet composition.
At that size driver peak RSS including the reference, comparison
and JSON rises from 759.0 to 800.7 MB for paragraphs and from
408.9 to 423.0 MB for hard breaks. Compilation shared this machine
and the 100-page and 500-page results show considerable noise.

Reversing the order ([optimized first](results/composed/stack-chains-after-reverse.ndjson),
[original second](results/composed/stack-chains-before-reverse.ndjson))
preserves the improvement on longer stories. The small regression
at 100 sheets remains measurable. Use the same command and binaries.

| Sheets | Paragraphs before | Paragraphs after | Hard breaks before | Hard breaks after |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 3.20 / 3.27 / 3.29 | 3.33 / 3.48 / 3.60 | 2.43 / 2.47 / 2.65 | 2.52 / 2.60 / 2.62 |
| 500 | 19.77 / 20.24 / 20.56 | 17.99 / 18.94 / 28.69 | 14.85 / 15.05 / 15.35 | 14.96 / 18.41 / 26.86 |
| 1,000 | 46.34 / 47.00 / 47.55 | 36.93 / 38.64 / 46.80 | 34.42 / 36.44 / 44.19 | 29.41 / 30.92 / 32.37 |
| 5,000 | 433.43 / 477.63 / 702.84 | 196.64 / 227.31 / 241.76 | 301.96 / 330.77 / 364.29 | 156.38 / 167.19 / 180.37 |

For live memory use the [fresh process protocol](#long-multicolumn-stories-full-samples-and-residency-2446-2475)
and the same `chain_heap` probe on both revisions. Pass `--stack`
and the stack inputs and baseline above to `chains.py --heap --macos-time`.
The [original](results/composed/stack-live-before.ndjson) and
[optimized](results/composed/stack-live-after.ndjson) records include
three fresh processes per case, reversing order for the middle pair.

| 5,000 sheets | Peak live bytes before | Peak live bytes after | Held by completion, both | Median peak RSS before / after, MB |
| --- | ---: | ---: | ---: | ---: |
| Paragraphs | 116,314,703 | 116,314,967 | 98,232,352 | 154.94 / 155.03 |
| Hard breaks | 75,537,707 | 75,537,707 | 64,223,704 | 94.49 / 94.58 |

The live counter measures requested bytes above the open-document
baseline. At all four sizes the paragraph peak rises by 264 bytes
and the hard-break peak stays the same. Every run retains 854,969
bytes above baseline after dropping the snapshot with the engine
and input still alive. The driver RSS increase is not a measure of
memory retained per snapshot.

### Overflow to a different design (#2477)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `templateflow` in place of `caps`. Both 1.x paths agree on
the [50 controls](baseline/composed/templateflow.sha256). They span
172 physical pages and 225 frames including inactive slots. At
`e485e3abd` native Rust matches four projections and eight page
counts, with 4,038 open comparisons. The controls include explicit,
default, inherited and missing targets, a change of side or measure,
alternative frames and competing senders, stack reservations, marks
and local chains on either side of the transfer.

| Control | [1.x WASM](baseline/composed/templateflow-wasm.ndjson) | [1.x Node native](baseline/composed/templateflow-native.ndjson) | [Rust before](baseline/composed/templateflow-rust.ndjson) | Median requests / bytes |
| --- | ---: | ---: | ---: | ---: |
| 14 lines | 1.9264 / 4.4662 / 9.8699 | 1.4766 / 2.9212 / 3.2780 | .0707 / .0787 / .0917 | 958 / 189,951 |
| Narrower receiver | 1.4096 / 3.7564 / 4.8649 | 1.1089 / 2.3126 / 2.7371 | .2328 / .2628 / .3011 | 1,416 / 592,588 |
| Stack and answer | 2.0741 / 4.9766 / 5.3773 | 1.8729 / 3.4791 / 3.9309 | .1320 / .1429 / .1658 | 1,591 / 280,027 |

p50 / p95 / p99 in ms, 101 samples after five warmups. Other
verification jobs shared the machine. All three native controls
have incorrect placement here. These are costs before correction.

### Placing the selected receiver design (#2477)

[Native results](results/composed/templateflow-rust.ndjson) for
the three [destination controls](#overflow-to-a-different-design-2477)
with 101 samples after five warmups. Times are p50 / p95 / p99
composition in ms. All three measured cases now match completely.

| Control | Compose | Median requests | Requested bytes |
| --- | ---: | ---: | ---: |
| 14 lines | .0894 / .0925 / .0940 | 1,167 | 261,952 |
| Narrower receiver | .2344 / .2370 / .2406 | 1,642 | 624,008 |
| Stack and answer | .1357 / .1404 / .1442 | 1,565 | 306,871 |

The long stack and column digest checks also pass at all four
sizes. The optional route map adds 32 bytes per stack turn even
where the template repeats. At 5,000 sheets the stack controls now
request 283,828,000 and 188,285,176 bytes. These values measure
cumulative requests over a composition.

### Supplementary words across two measures (#2479)

Follow the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `scalars` in place of `caps`. Both 1.x paths agree over
[84 cases](baseline/composed/scalars.sha256), 259 pages. These include
an alphabetic control, music, mathematical and emoji scalars, adjacent
letters, joining and modifier sequences, flags, mixed directions,
tracking, alignment and a sweep over destination widths. At `5b035be61`
native Rust matches 33 complete projections, all page counts and
146 of 259 break arrays. The 301 open checks include 113 break
sequences and 93 sets each of source and ink ranges.

| Word | [1.x WASM](baseline/composed/scalars-wasm.ndjson) | [1.x Node native](baseline/composed/scalars-native.ndjson) | [Rust before](baseline/composed/scalars-rust.ndjson) | Median requests / bytes |
| --- | ---: | ---: | ---: | ---: |
| ASCII | 1.5356 / 3.1831 / 3.3428 | 1.5700 / 2.5644 / 2.9934 | .2505 / .2572 / .2930 | 1,808 / 635,557 |
| Owl | 1.4200 / 4.6207 / 14.1467 | 1.2350 / 3.4191 / 8.7075 | .3069 / .3131 / .3190 | 2,498 / 833,592 |
| Family sequence | 1.3047 / 2.1529 / 5.9278 | 1.1233 / 1.6560 / 3.5131 | .3123 / .3171 / .3266 | 2,504 / 834,852 |

p50 / p95 / p99 in ms, five warmups then 101 samples. Some host
samples overlap compilation. Only the ASCII control matches initially.
The pinned faces do not cover every code point. A complete line
projection here would establish placement including missing-glyph
metrics. Test fallback to a covering face separately.

### Greedy wrap text and ranges (#2479)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `greedy` in place of `caps`. Both 1.x paths agree over
[31 cases](baseline/composed/greedy.sha256). At `5b035be61`
native Rust matches 7 complete projections, with 31 open comparisons.
Test simple and repeated spaces, marked spans, character spaces,
discretionaries, lists, blocks, hard breaks and changes of alignment.
The previous `scalars` probe revealed a trailing space that does
not extend a line's source or ink.

| Control | [1.x WASM](baseline/composed/greedy-wasm.ndjson) | [1.x Node native](baseline/composed/greedy-native.ndjson) | [Rust before](baseline/composed/greedy-rust.ndjson) | Median requests / bytes |
| --- | ---: | ---: | ---: | ---: |
| Plain | .4115 / 1.2450 / 1.5444 | .5347 / 1.8514 / 2.0446 | .0720 / .0750 / .0783 | 587 / 219,412 |
| Double space | .3400 / .9361 / 1.8487 | .5070 / 1.2539 / 9.0395 | .0762 / .0775 / .0804 | 595 / 221,983 |
| Bold word | .4010 / 1.1862 / 9.1145 | .5530 / 1.6217 / 3.9068 | .0795 / .0819 / .0828 | 617 / 253,102 |

Times are p50 / p95 / p99 full composition in ms after five warmups
and 101 samples. Only the bold control matches before the change.

### Keeping optimal breaks for supplementary words (#2479)

The first measurements with prepared advances use the same release
probe and corpus as the three preceding controls, five warmups and
101 full compositions. The three links preserve the individual
samples. This run preceded the final guard against malformed scalar
intervals and the replacement of the per-token binary search with
an ordered cursor. Compare a final build separately. The host samples
remain at their original pins.

| Control | p50 / p95 / p99 ms | Median requests | Requested bytes |
| --- | ---: | ---: | ---: |
| [ASCII](results/composed/scalars-prepared-rust.ndjson) | .2525 / .2994 / .3462 | 1,808 | 635,565 |
| Owl | .2612 / .2954 / .3587 | 1,847 | 651,750 |
| Family sequence | .2654 / .3002 / .3189 | 1,858 | 640,904 |
| [14 lines](results/composed/templateflow-prepared-rust.ndjson) | .0928 / .0950 / .0981 | 1,167 | 261,960 |
| Narrower receiver | .2404 / .2464 / .2473 | 1,642 | 624,016 |
| Stack and answer | .1392 / .1419 / .1424 | 1,565 | 306,887 |
| [Plain](results/composed/greedy-prepared-rust.ndjson) | .0720 / .0760 / .0791 | 587 | 219,420 |
| Double space | .0770 / .0803 / .1141 | 595 | 221,991 |
| Bold word | .0793 / .0815 / .1171 | 617 | 253,110 |

The owl and family cases previously requested 833,592 and 834,852
bytes and missed the projected lines. Compare request counts and
absolute costs, since they now perform different work. The ASCII
control keeps its request count and adds eight bytes for the cached
wrap policy in one measurement record. The exchange text accessor
is outside the measured operation. The two corrected cases do not
establish a speedup for every script.

The final guarded build repeated all nine controls. Their median
request counts and byte totals agree with the table in all nine
cases. The machine was concurrently encoding video during the repeat.
Its tail latencies cannot establish a change from the first run.

### Markers in styled stories (#2478, #2481)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
twice with `framelists` and `tasks` instead of `caps`. The two
[frame](baseline/composed/framelists.sha256) and
[task](baseline/composed/tasks.sha256) manifests pin the respective
inputs, face aliases and expected projections. The original host and
its Node native-kernel mode agree byte for byte. Use the Rust probe
with `--markers` (selected by the comparator) and the engine from
`cab0e9cc7`. The command should fail until the missing comparisons
are resolved. Leave the existing cases and their measurements intact.

The first control exercises 45 stories on 49 pages with 161 labels
in all. It compares list spacing, nesting, level inheritance, marker
alignment, vertical offsets, margins, columns and continuation between
two frame styles. Rust matches 15 complete projections. Of the 147
open comparisons, 28 involve line ink, 27 marker centers, 24
baselines and 19 marker positions along the inline axis. The task
control adds 28 cases on 29 pages including ordinary document flow.
There are 109 labels of which 66 use the drawn form. Rust matches
two projections with 111 comparisons open across the remaining 26.
A custom glyph can differ from a drawn square in width even with
the same accessible text. Compare body lines and labels separately.

Five warmups and 101 samples per case. Columns give p50 / p95 / p99
in ms. Concurrent video encoding on the reference machine affected
all three runs. These are records of loaded-machine behavior. Use
the allocation counts for comparison and repeat wall times under
controlled load before drawing performance conclusions.

| Frame | [1.x WASM](baseline/composed/framelists-wasm.ndjson) | [1.x Node native](baseline/composed/framelists-native.ndjson) | [Rust before](baseline/composed/framelists-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Shared spacing | 5.4046 / 42.4550 / 84.2810 | 1.4802 / 51.7977 / 92.2862 | .1235 / .2720 / .4877 | 557 / 151,109 |
| Local marker | 1.2072 / 38.9132 / 66.7295 | 1.6899 / 42.0529 / 70.2650 | .0464 / .8587 / 7.9606 | 541 / 150,537 |
| Continuation | 16.1839 / 61.1262 / 75.6751 | 12.1301 / 70.2190 / 103.4875 | .3542 / 23.9697 / 31.0071 | 1,263 / 373,974 |

| Task | [1.x WASM](baseline/composed/tasks-wasm.ndjson) | [1.x Node native](baseline/composed/tasks-native.ndjson) | [Rust before](baseline/composed/tasks-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Drawn | 1.2582 / 51.0449 / 70.1402 | 1.3196 / 46.7896 / 107.4183 | .1433 / .1986 / .4162 | 498 / 131,494 |
| Character | .6432 / 33.8890 / 70.1163 | .8281 / 57.3583 / 81.1937 | .0590 / .2301 / 5.7669 | 498 / 131,494 |
| Continuation | 7.9069 / 69.9593 / 105.6112 | 5.1722 / 92.6306 / 123.7965 | .2103 / 8.3296 / 37.0515 | 781 / 216,759 |

### List styles on a receiving template (#2478)

Use the [capitals recipe](#capitals-in-composed-paragraphs-2444-2474)
with `listflow` in place of `caps`. Both 1.x captures agree on the
[36 inputs and projections](baseline/composed/listflow.sha256) over
73 pages. The pre-list engine at `77a46dcc4` matches 2 complete
controls. Of the 364 differences, 57 involve body ink and 54 involve
baselines. The probe checks the sender and receiver independently,
including when they use the same frame name. Keep the two unstyled
and styled routes, changes of line height, narrow and wide variants,
a label joined to a panel and a cut within an item in the comparison.

Same reference machine and protocol as the preceding run. These
samples also overlap video encoding. Report p50 / p95 / p99 in ms
and the median Rust allocation requests and bytes.

| Control | [1.x WASM](baseline/composed/listflow-wasm.ndjson) | [1.x Node native](baseline/composed/listflow-native.ndjson) | [Rust before](baseline/composed/listflow-rust.ndjson) | Requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| Numbered | 3.8047 / 32.8767 / 74.4483 | 4.5497 / 34.1172 / 59.0643 | .3673 / .9260 / 1.4359 | 1,262 / 373,829 |
| Narrow | 4.0827 / 47.7807 / 66.5056 | 2.8779 / 17.3816 / 69.6065 | .3834 / 16.9015 / 28.8649 | 1,380 / 427,607 |
| Repeated name | 3.0289 / 7.6144 / 15.2230 | 2.1669 / 10.4768 / 23.5160 | .4314 / 20.0802 / 33.8334 | 1,356 / 392,840 |

### Reapplying list measurements at a transfer (#2478)

The [paired Rust runs](results/composed/markers-framed.ndjson)
repeat all nine timing controls above. Compare `77a46dcc4` (before)
to the implementation with marker and receiver measurements, before
the drawing change in #2481 (after). Run before, after, after, before
for each suite. Five warmups and 101 samples for each case in each
process. Reversing the order repeats the allocation counts, bytes
and field reports. Wall times vary with background activity. The rows
below give p50 / p95 / p99 in ms in the first pair and the reverse
medians. Keep the reverse samples in the linked file as well.

| Case | Before | After | Reverse p50 before / after | After requests / bytes |
| --- | ---: | ---: | ---: | ---: |
| Shared spacing | .0508 / .0537 / .0811 | .0495 / .1258 / .1793 | .1225 / .0509 | 560 / 151,317 |
| Local marker | .0467 / .0502 / .0870 | .0464 / .0478 / .0618 | .0470 / .0464 | 558 / 151,823 |
| Continued | .1395 / .2671 / .3571 | .1393 / .3506 / .4198 | .1614 / .1402 | 1,274 / 377,430 |
| Changed number spacing | .1434 / .3845 / .4659 | .1793 / .4819 / .5403 | .1474 / .1837 | 1,506 / 437,044 |
| Narrow bullets | .1516 / .3802 / .4017 | .3948 / .5270 / .8568 | .1553 / .1769 | 1,465 / 435,190 |
| Opening label | .3739 / .5219 / .6758 | .1505 / .4169 / .7361 | .1552 / .1523 | 1,341 / 391,423 |

The changed number spacing now requires 244 additional allocations
and 63,215 additional requested bytes. This case previously used
the wrong indents, gaps and baselines. Reusing the measurements of
the remaining items when geometry permits is an optimization
opportunity. A repeated label saves 15 allocations by skipping the
opening decoration. No speedup is inferred from individual tails.

### Repeat without video encoding (#2478, #2479, #2481)

The [two 1.x paths](results/composed/markers-host-quiet.ndjson)
repeated 109 controls with byte-identical input, expected placement
and font manifest. The [native pairs](results/composed/markers-framed-quiet.ndjson)
use the same before / after / after / before order as above.
The encoding workload had stopped, and these comparisons ran
serially with no concurrent build. p50 / p95 / p99 in ms, 101
samples after five warmups. The table shows the first order.
The 1.x paths include host orchestration. The Rust probe measures
composition separately from loading and projecting the result.
The last three rows still predate the change to drawing task boxes.

| Case | 1.x WASM | 1.x Node native | Rust before | Rust at `351390d96` |
| --- | ---: | ---: | ---: | ---: |
| Shared spacing | .3692 / .4831 / 1.1394 | .3852 / .5762 / 1.3101 | .0483 / .0492 / .0516 | .0505 / .0597 / .0607 |
| Local marker | .2920 / .3479 / .9563 | .3352 / .4494 / 1.7256 | .0443 / .0452 / .0473 | .0471 / .0546 / .0582 |
| Continued | .9762 / 1.9219 / 2.7676 | 1.1761 / 3.1967 / 5.3493 | .1315 / .1367 / .1460 | .1401 / .1598 / .1952 |
| Changed number spacing | 1.1488 / 1.9310 / 2.1939 | 1.0080 / 1.6405 / 2.1277 | .1450 / .1550 / .1579 | .1719 / .1757 / .1790 |
| Narrow bullets | .9428 / 1.5718 / 2.0402 | .9134 / 1.2599 / 2.1206 | .1547 / .1599 / .1648 | .1604 / .1625 / .1683 |
| Opening label | .8918 / 1.0972 / 2.5145 | .9133 / 1.1473 / 2.6763 | .1565 / .1610 / .1633 | .1460 / .1488 / .1537 |
| Default tasks | .3337 / 1.1419 / 2.0410 | .3684 / 1.3837 / 1.9900 | .0587 / .0601 / .0620 | .0584 / .0611 / .0627 |
| Character tasks | .2400 / .6974 / 2.6507 | .2193 / .3451 / 1.1495 | .0585 / .0590 / .0594 | .0579 / .0582 / .0584 |
| Continued task | .7827 / 1.3247 / 2.2993 | .7758 / 1.0542 / 2.3069 | .0889 / .0900 / .0907 | .0866 / .0875 / .0888 |

In reverse order the change of number spacing takes .1430 / .1459 /
.1515 ms before and .1693 / .1747 / .1781 ms after. This confirms
the extra work in both orders. The [final guarded word
measurements](results/composed/words-guarded-quiet.ndjson) at
`77a46dcc4` also repeat the allocation counts for all nine word,
wrap and transfer controls. The owl takes .2610 / .2732 / .2749 ms,
the family .2586 / .2733 / .2812 ms and the narrow receiver
.2432 / .2471 / .2493 ms. The original source discrepancy in the
historical wrap control remains visible.

### Native task drawing (#2481)

Repeat [the existing controls](#markers-in-styled-stories-2478-2481)
using `--measure` and the unmodified pins. The
[raw native pairs](results/composed/task-drawing.ndjson) use the
same serial order as the [quiet run](#repeat-without-video-encoding-2478-2479-2481).
They include the preceding `351390d96` list work in both binaries.
The table reports p50 / p95 / p99 in milliseconds for the first
order. Requests and cumulative bytes are medians. Reflow and drawing
are separate operations. The timing here ends with composition.

| Case | Shaped default | Drawn default | Requests before → after | Bytes before → after |
| --- | ---: | ---: | ---: | ---: |
| Default tasks | .0560 / .0646 / .0695 | .0437 / .0472 / .0497 | 502 → 408 | 131,686 → 125,069 |
| Character override | .0558 / .0561 / .0585 | .0562 / .0565 / .0596 | 502 → 502 | 131,686 → 131,686 |
| Continued task | .0837 / .0875 / .0910 | .0768 / .0785 / .0821 | 782 → 728 | 217,175 → 209,091 |

In reverse order the default task case takes .0568 / .0623 /
.0646 ms before and .0437 / .0476 / .0512 ms after. The lists
contain three tasks and one ordinary bullet, or one long task
in a continuation. These measurements do not estimate the cost
of editing a book, rendering pixels or creating a PDF.

### Caller-provided families on the original hosts (#2482)

Retain [the previous two comparisons](CONFORMANCE.md#list-markers-runs-and-receiving-frames-2478).
Use [this manifest](composed/named-faces.json) for a third one.
Supply the directory containing the listed per-family subdirectories
as `FONTS`. The `cli` entries come from the checkout. The other
123 files must be provided separately. The [capture](composed/named.mjs)
checks every length and digest before importing Postext. Removing
Andika 400 normal or changing a single byte with the length intact
both failed before creating an output directory. No font files,
private paths, or system registrations are part of the trace.

```sh
# ORIGINAL contains the original wasm and native composed trace directories.
pins="$PWD/rust/migration/baseline/composed/named.sha256"
out=$(mktemp -d)
for be in wasm native
do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/named.mjs "$ORIGINAL/$be" "$FONTS" "$out/$be" || exit 1
  (cd "$out/$be" && shasum -a 256 -c "$pins") || exit 1
done
```

Both 1.x paths and a separate WASM capture agree byte for byte
on the four [pinned files](baseline/composed/named.sha256). All 61 original inputs retain their
existing hashes. The 132 registrations cover 27 families and
134,673,488 bytes. All five unregistered families (Arial, Geeza
Pro, Georgia, Hiragino Mincho ProN and Minion Pro) are visible in
the [request inventory](baseline/composed/named-requests.ndjson).
Nine IDML cases reach the host width estimate.

For 66,490 text runs containing 188,467 Unicode scalars, the display
lists request 73 of the 132 exact family, weight and slope tuples.
The [other 59 ordinals](baseline/composed/named-unused.json) may
still participate in fallback. Ordinals are zero based. Of 264
per-document requests, 34 lack an exact registration and 12 more
have characters absent from the requested cmap. This counts all
display text including U+E1A0 chip placeholders and U+2064 markers.
It cannot establish that a glyph is painted or missing. Check the
native shaped glyphs separately. Counts exclude non-text drawing
instructions, recorded by kind.

Median / p95 / p99 in ms, serial runs on the same M4, five warmups
and 101 samples of `buildDocument`. Registration, projection and
coverage checks stay outside timing. The 1.x Node native mode still
runs the TypeScript coordinator.

| Edition | [1.x WASM](baseline/composed/named-wasm.ndjson) | [1.x Node native](baseline/composed/named-native.ndjson) |
| --- | ---: | ---: |
| English activity book | 4.864 / 6.989 / 14.903 | 4.188 / 6.331 / 6.715 |
| Arabic textbook | 16.429 / 19.256 / 20.286 | 16.237 / 18.722 / 21.104 |
| Japanese textbook | 16.121 / 19.214 / 19.739 | 15.952 / 21.446 / 27.408 |

The optional [setup tool](composed/prepare-named.mjs) can supply
the 123 separate files from their [pinned public locations](composed/named-sources.json).
It uses versioned files identified through the
[Google Fonts CSS service](https://developers.google.com/fonts/docs/css2).
Run the following from the repository root with Node 24. A
consumer that already holds the faces can use just the offline
verification step. The Rust engine needs neither setup step.

~~~sh
FONTS=$(mktemp -d)
node rust/migration/composed/prepare-named.mjs "$FONTS"
node rust/migration/composed/prepare-named.mjs "$FONTS" --verify-only
~~~

Both commands verify the original manifest and all 132 lengths
and digests, including the nine CLI faces. Existing files are
checked in place and never replaced. A clean run downloaded
132,589,568 bytes of font data. The offline run verified the
same files and rejected a second directory with a one-byte
mutation in Andika. Four Fraunces files from the current CSS
response had the correct length and a different digest. The
listed v38 copies for 400 italic, 600 regular and both 700
styles matched the original captures. Availability of these
external copies is independent of the source distribution.
Keep a verified local copy when reproducing a run.

### Direct composition with named faces (#2482)

Rebuild the direct probe, keeping both [named host captures](#caller-provided-families-on-the-original-hosts-2482)
in `out`. The Python harness checks the input corpus, all four host
digests and every registered file. It passes the verified bytes in
manifest order over standard input. The program checks the manifest
against the one compiled into the probe and calls the usual engine
API. No font discovery or subprocess runs inside the engine.

```sh
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example composed_layout)
probe="$PWD/rust/target/release/examples/composed_layout"
python3 -B rust/migration/composed/check-named.py "$ORIGINAL/wasm" "$out/wasm" "$FONTS"
python3 -B rust/migration/composed/layout.py "$ORIGINAL/wasm" "$probe" --named "$out/wasm" --corrected-columns --face-dir "$FONTS" --measure --capture "$out/detail" --report "$out/report.json"
```

The last command returns 1 for an unresolved comparison, including
the results recorded here. Repeat against `native` with new file
names to compare. For `--read`, pass the saved detail file instead
of the probe and omit `--face-dir`. Both drivers reject an absent
file and a one-byte mutation with the correct length. The negative
control uses a disposable copy of one face.

[First direct run](baseline/composed/named-rust.ndjson) at engine
`150444f29`, 101 samples after five warmups. The timer wraps
`Engine::compose`. The two 1.x paths include `buildDocument`.
Font registration, file I/O and serializing the comparison are
outside these measurements. Values for a layout that differs must
not be used to claim a speedup.

| Edition | Native p50 / p95 / p99 ms | Requests p50 | Bytes p50 | Open placement checks |
| --- | ---: | ---: | ---: | ---: |
| English activity book | 1.651 / 1.667 / 1.688 | 9,886 | 2,524,899 | 0 |
| Arabic textbook | 3.924 / 4.045 / 4.142 | 28,915 | 6,826,885 | 85 |
| Japanese textbook | 2.258 / 2.293 / 2.364 | 27,127 | 5,131,354 | 79 |

### Short and extended paragraph stacks (#2483)

Run `cargo run --release --locked --no-default-features -p postext-engine --example fallback_stacks`
from the Rust workspace. [All samples](baseline/composed/fallback-stacks.ndjson)
precede any change to the four-face path. The probe reuses one
registered library and checks full paragraphs for equality. Fresh
includes a new worker with empty word, language and glyph caches.
Retained reuses the same composer. Neither includes file I/O or
face registration. The first five iterations warm up shared font
data. The following 101 samples report p50 / p95 / p99 in µs.
Do not compare a missing glyph against actual shaping as equivalent
work. The [full document run](#direct-composition-with-named-faces-2482)
also records late fallback with caller-supplied faces.

| Control | Glyph zero | Fresh worker | Retained worker |
| --- | ---: | ---: | ---: |
| One family | 0 | 140.83 / 162.00 / 184.50 | 39.71 / 44.71 / 47.33 |
| Latin with 19 families | 0 | 112.38 / 126.71 / 128.42 | 37.00 / 41.88 / 42.04 |
| Early Arabic | 0 | 109.88 / 120.79 / 124.25 | 32.29 / 35.00 / 35.58 |
| Late Arabic | 8 | 58.17 / 58.75 / 60.00 | 10.04 / 10.29 / 11.71 |
| Explicit Arabic | 0 | 94.42 / 99.25 / 99.79 | 28.46 / 29.96 / 30.00 |
| Vertical Japanese | 8 | 15.58 / 16.12 / 16.25 | 7.62 / 7.88 / 7.92 |
| Supplementary | 1 | 15.21 / 15.54 / 16.00 | 3.71 / 3.79 / 3.92 |
| Seven families in use, 19 families | 22 | 1,292.54 / 1,404.00 / 1,505.21 | 34.46 / 35.71 / 44.04 |
| Seven families in use, 71 families | 22 | 1,247.46 / 1,301.50 / 1,624.92 | 34.25 / 35.75 / 44.88 |
| Unavailable scalar and a book symbol | 2 | 57.62 / 62.42 / 64.33 | 30.04 / 32.79 / 38.46 |

### Selecting a late face in Rust (#2483)

A native paragraph now consults the full ordered family list. On
the same M4, [101 samples](results/composed/fallback-stacks.ndjson)
after five warmups give these p50 / p95 / p99 times in µs. The
[pre-change rows](baseline/composed/fallback-stacks.ndjson) and
the definition of the two timers above have not changed.

| Control | Glyph zero | Fresh worker | Retained worker |
| --- | ---: | ---: | ---: |
| One family | 0 | 64.00 / 65.96 / 67.46 | 17.88 / 18.12 / 18.29 |
| Latin with 19 families | 0 | 64.67 / 67.54 / 68.08 | 19.54 / 20.08 / 21.21 |
| Early Arabic | 0 | 83.92 / 84.75 / 89.12 | 23.50 / 23.75 / 24.71 |
| Late Arabic | 0 | 84.50 / 86.83 / 90.42 | 23.62 / 25.96 / 27.83 |
| Explicit Arabic | 0 | 85.25 / 87.67 / 89.38 | 23.88 / 24.25 / 25.67 |
| Vertical Japanese | 0 | 13.38 / 13.62 / 14.25 | 4.21 / 4.33 / 4.42 |
| Supplementary | 0 | 16.42 / 16.71 / 16.96 | 2.58 / 2.67 / 3.62 |
| Seven families in use, 19 families | 0 | 1,310.88 / 1,373.71 / 1,494.79 | 20.50 / 22.04 / 24.29 |
| Seven families in use, 71 families | 0 | 1,243.54 / 1,410.67 / 1,576.33 | 19.50 / 22.62 / 28.04 |
| Unavailable scalar and a book symbol | 1 | 58.08 / 58.50 / 59.25 | 26.79 / 27.12 / 27.25 |

The first cold comparison overstates the change even for one face.
I repeated the release binaries in the order old, new, new, old
with an empty PATH. [All four runs](results/composed/fallback-paired.ndjson)
produced exactly the corresponding recorded lines. The one-family
retained p50 was 17.25, 17.96, 17.17 and 16.71 µs. Requests and
bytes stayed at 201 and 48,608 for a retained worker and 527 and
159,100 for a new one. With early Arabic the four medians were
25.54, 24.88, 23.83 and 24.46 µs. The late case now costs about
as much as the early one. It previously skipped eight glyphs.
Aliases of one allocation in a 71-family library now cost 19.46
and 19.00 µs retained with seven families actually used. Do not
generalize alias timings to 71 independent fonts.

[Repeating the 132-face experiment](results/composed/named-coverage.ndjson)
after this change gives the following composition times in ms. The
new family index and worker-local choice cache cost 231–270 more
allocation requests per fresh composition in these three examples.

| Edition | Native p50 / p95 / p99 ms | Requests p50 | Bytes p50 | Open placement checks |
| --- | ---: | ---: | ---: | ---: |
| English activity book | 1.638 / 1.799 / 1.866 | 10,156 | 2,566,777 | 0 |
| Arabic textbook | 3.921 / 4.660 / 5.145 | 29,147 | 6,864,259 | 85 |
| Japanese textbook | 2.123 / 2.148 / 2.166 | 27,358 | 5,166,286 | 79 |

The [changed frames](results/composed/fallback-lines.ndjson) include
every line and source interval from the host and both direct runs.
To reproduce this historical comparison, save `--capture` from
`composed_layout` at `59f8c1380` as `before`, then repeat with the
new probe as `after`. Use the same verified files. From the project
root, run the following after building both release examples.

```sh
rust/target/release/examples/fallback_stacks > "$out/paragraphs"
python3 -B rust/migration/composed/fallback-audit.py "$out/wasm" "$out/before" "$out/after" "$out/paragraphs"
```

The audit rejects any change on the 58 previously covered documents.
Run it specifically on this step. Later layout fixes have separate
comparisons. It never writes the original reference files.

### Original mixed-direction controls (#2485)

The [WASM](baseline/composed/directions-wasm.ndjson) and
[Node addon](baseline/composed/directions-native.ndjson) captures
use the public 1.x paragraph, line levels, visual order and shaping
APIs. Both agree on all non-timing data, including separate document
builds. [Direct paragraphs](baseline/composed/directions-before.ndjson)
use the engine at `858a70b2a`. All 33 inputs use BMP characters.
The comparison covers 46 script words across 41 native lines. The
direction and shaped word oracles use the actual Arabic and Hebrew
subset fonts in both hosts. Document measurement in 1.x requests the
Latin family, so its widths remain a separate observation.

On this M4, five warmups followed by 101 samples. Times in µs are
p50 / p95 / p99. The first two columns include a 1.x document build.
The last two time a Rust paragraph at a specified measure, first
with a new worker, then with populated caches. Timers exclude
registration, serialization and comparison. Allocation deltas and
the isolated 1.x paragraph-direction timings are in the raw rows.

| Case | 1.x WASM | 1.x Node native | Rust fresh | Rust retained |
| --- | ---: | ---: | ---: | ---: |
| Japanese control | 204.08 / 373.13 / 929.54 | 289.17 / 994.29 / 3471.58 | 21.75 / 23.38 / 25.29 | 6.50 / 7.00 / 8.00 |
| Arabic control | 190.54 / 614.42 / 1481.04 | 187.58 / 532.46 / 1754.04 | 29.79 / 31.04 / 32.50 | 3.88 / 4.00 / 4.08 |
| Mixed | 189.71 / 290.92 / 448.08 | 195.29 / 270.54 / 423.83 | 35.46 / 35.79 / 35.83 | 5.04 / 5.12 / 5.17 |
| RTL words and digits | 189.58 / 396.42 / 810.25 | 185.62 / 250.96 / 385.54 | 44.67 / 45.83 / 46.67 | 8.71 / 8.92 / 9.00 |
| Arabic marks | 193.75 / 282.67 / 778.71 | 193.96 / 297.75 / 810.46 | 35.33 / 35.75 / 37.08 | 4.88 / 5.00 / 5.12 |
| RTL base | 172.29 / 544.29 / 648.83 | 153.08 / 187.58 / 265.87 | 33.17 / 33.42 / 36.08 | 5.17 / 5.25 / 5.29 |
| Wrapped | 103.04 / 142.92 / 260.46 | 92.92 / 124.13 / 147.04 | 43.17 / 43.88 / 48.79 | 10.12 / 10.33 / 10.46 |
| Vertical | 128.62 / 186.79 / 241.33 | 117.83 / 172.29 / 206.25 | 37.00 / 37.88 / 40.46 | 7.17 / 7.33 / 9.12 |

```sh
out=$(mktemp -d)
for be in wasm native; do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/directions.mjs --measure > "$out/$be"
done
(cd rust && cargo build --release --no-default-features --locked -p postext-engine --example directions)
PATH="" rust/target/release/examples/directions --measure < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/directions.py "$out/rust" --wasm "$out/wasm" --native "$out/native" --report "$out/report"
```

Omit both host options to use the original captures. The initial
run returns 1. Only 8/33 controls pass. There are 259 wrong levels,
28 lines out of visual order, 39 incorrectly shaped words, three
wrong advances and eight controls emitted as glyphs. The Arabic word
before Japanese has level zero and ascending clusters. The same word
before English has level one and descending clusters.

### Direction after line breaking

Repeat the preceding commands. The [first repeat](results/composed/directions.ndjson)
uses the same binary as the [second](results/composed/directions-repeat.ndjson)
and [concurrent build run](results/composed/directions-under-load.ndjson).
All three have identical lines and glyphs. The first repeat came after
the full corpus run with a release build still finishing. The second
ran after the builds. The table uses the first repeat, in µs at
p50 / p95 / p99. Requests and bytes show the median retained call.

| Case | Fresh | Retained | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: |
| Japanese control | 20.38 / 21.67 / 23.38 | 6.08 / 6.54 / 7.50 | 33 | 6830 |
| Arabic control | 28.83 / 29.58 / 32.12 | 3.71 / 3.79 / 4.21 | 30 | 6990 |
| Mixed | 33.96 / 34.33 / 34.88 | 5.29 / 5.33 / 5.38 | 33 | 7011 |
| RTL words and digits | 44.67 / 45.54 / 46.29 | 9.33 / 9.46 / 9.54 | 41 | 13867 |
| Arabic marks | 33.96 / 36.54 / 52.58 | 5.21 / 5.67 / 7.54 | 32 | 6477 |
| RTL base | 33.50 / 33.88 / 36.08 | 5.25 / 5.33 / 5.38 | 36 | 7231 |
| Wrapped | 42.62 / 43.33 / 44.92 | 11.04 / 11.25 / 11.67 | 67 | 10703 |
| Vertical | 41.29 / 42.04 / 43.33 | 7.92 / 8.08 / 8.08 | 37 | 11084 |

The mixed paragraph took 5.58 / 5.67 / 5.67 µs retained in the second
repeat and 6.33 / 15.71 / 30.08 under load. Its previous median was
5.04. Wrapping and rotating a mixed paragraph also take more work.
These timings cover short paragraphs in an existing process. Run the
chapter edit benchmarks separately to account for propagation.

### Folios before native digit resolution

[The 1.x capture](composed/folios.mjs) records the VDT, footer text,
restart boundaries and selected configuration and identity warnings.
It covers 187 documents and 297 pages. [The direct probe](../crates/engine/examples/folios.rs)
reads those exact inputs. The original VDT had no resolved id, explicit
label marker or restart list. The original rows record those absences.
The two hosts agree before timing is considered. The comparison pins a
digest of every input and output field except timings, including all
the pages of the long books.

```sh
out=$(mktemp -d)
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example folios)
for size in short 100 500 1000 5000; do
  set --
  if [ "$size" != short ]; then set -- --size "$size"; fi
  for be in wasm native; do
    POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 /usr/bin/time -lp node rust/migration/composed/folios.mjs --measure "$@" > "$out/$be-$size"
  done
  /usr/bin/time -lp env PATH="" rust/target/release/examples/folios --measure < "$out/wasm-$size" > "$out/rust-$size"
  python3 -B rust/migration/composed/folios.py "$out/rust-$size" --wasm "$out/wasm-$size" --native "$out/native-$size" --report "$out/diff-$size"
done
```

On systems without Darwin time use the local equivalent or omit it.
For a quick offline replay of the initial gap use
`python3 -B rust/migration/composed/folios.py rust/migration/baseline/composed/folios-before.ndjson`.
This must exit 1. All 297 footers are wrong. There are also 197
different labels, 192 different style names, 38 wrong counter values,
50 missing ids and 44 missing literal markers. Seven restart lists,
11 configuration warnings and two sets of page warnings differ.
The longer books have 291, 1,451, 2,901 and 14,501 differences.

Apple M4, five warmups then 101 builds in one process. Times are
p50 / p95 / p99 in ms, except for paragraph edits in µs. A 1.x build
uses `buildDocument`. Each Rust build opens new in-memory Markdown
with the same configuration. A separate retained session alternates
one word on the middle page. Comparison and output are outside the
timers. The books have a five-page Roman introduction and a decimal
restart every 100 pages. The supplied EB Garamond permits this test
of **strings**. This control cannot establish Arabic glyph coverage.
Versions without totals do less useful work in the footer.

| Input | 1.x WASM | 1.x Node native | Rust build | Rust edit µs |
| --- | ---: | ---: | ---: | ---: |
| Arabic | 0.280 / 0.867 / 1.255 | 0.260 / 0.396 / 1.499 | 0.205 / 0.217 / 0.285 | — |
| Section | 0.316 / 0.512 / 0.662 | 0.289 / 0.393 / 0.875 | 0.248 / 0.250 / 0.251 | — |
| Literals | 1.034 / 1.436 / 4.359 | 1.065 / 1.478 / 3.646 | 0.323 / 0.333 / 0.355 | — |
| 100 | 1.74 / 3.93 / 4.33 | 1.64 / 3.45 / 4.74 | 1.000 / 1.091 / 1.262 | 6.12 / 13.21 / 21.75 |
| 500 | 5.98 / 9.36 / 10.11 | 6.14 / 10.37 / 12.89 | 2.082 / 2.160 / 2.183 | 7.50 / 12.46 / 19.12 |
| 1,000 | 11.48 / 18.75 / 23.63 | 11.06 / 18.69 / 21.77 | 3.643 / 6.409 / 8.338 | 13.62 / 57.67 / 66.04 |
| 5,000 | 53.54 / 81.24 / 94.54 | 52.47 / 84.71 / 93.73 | 14.755 / 14.977 / 15.193 | 17.38 / 26.67 / 31.54 |

The [native samples](baseline/composed/folios-before-timings.json)
include allocation requests, bytes and process peak RSS. At 5,000
pages the initial build median is 358,551 requests for 51,040,212
bytes, the edit median is 196 requests for 24,517 bytes and the probe
peaks at 65.09 MiB. [Host digests and series](baseline/composed/folios.json)
are separate from [WASM](baseline/composed/folios-wasm.ndjson) and
[Node](baseline/composed/folios-native.ndjson) short traces.

### Folios with resolved labels and totals

Run the [same commands](#folios-before-native-digit-resolution).
[Direct results](results/composed/folios.ndjson) and [raw timings](results/composed/folios-timings.json)
include both a first build series and a paired repeat. Both measure
101 operations after five warmups. The paired run alternates the
order of the two executables between sizes. Builds are in ms, edits
in µs. Each cell gives p50 / p95 / p99. All edits took the paragraph
path. Both binaries use the same test and the same caller font.

| Pages | Paired previous build | Paired current build | Previous edit | Current edit |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 0.960 / 0.980 / 1.038 | 1.342 / 1.440 / 1.500 | 5.54 / 6.83 / 9.50 | 5.62 / 6.21 / 7.33 |
| 500 | 1.956 / 1.979 / 2.003 | 2.373 / 2.431 / 2.452 | 6.33 / 7.92 / 11.08 | 6.33 / 7.62 / 10.42 |
| 1,000 | 3.240 / 3.368 / 3.379 | 3.758 / 3.802 / 3.813 | 6.88 / 10.42 / 15.25 | 6.79 / 9.17 / 16.42 |
| 5,000 | 13.871 / 13.998 / 14.056 | 14.718 / 14.967 / 15.150 | 14.54 / 21.29 / 28.12 | 19.75 / 25.92 / 39.75 |

The extra work for correct footers is measurable. In the first series
the new 5,000-page build took 14.645 / 14.774 / 14.809 ms and the edit
12.92 / 19.42 / 24.04 µs. The paired run cost 0.847 ms more at p50.
Neither edit distribution establishes a speedup. The median full build
uses 358,499 requests for 50,618,835 bytes and the edit still uses
196 for 24,517 bytes. The paired process peaked at 65.08 MiB. The
test preserves the line count, section structure and physical pages.
For an edit to a restart or to a printed label use the separate
[correctness tests](../crates/engine/tests/folios.rs).
### Paper counters before shared formatting (#2486)

[Capture](composed/counters.mjs) and [direct probe](../crates/engine/examples/counters.rs)
register the same regular and bold Amiri files under the three requested
family names. Inputs include the heading, reference, plate, list, note
and restart of the public Arabic numbering test. Additional cases
isolate language tags, overrides, zeros, author literals, alternate
series, chapter furniture and repeated note citations. A plate here
tests a resource record and caption with declared dimensions. There
is no image decode in the timed region.

```sh
out=$(mktemp -d)
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example counters)
for be in wasm native; do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 /usr/bin/time -lp node rust/migration/composed/counters.mjs --measure > "$out/$be"
done
/usr/bin/time -lp env PATH="" rust/target/release/examples/counters --measure < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/counters.py "$out/rust" --wasm "$out/wasm" --native "$out/native" --report "$out/diff"
```

On other systems omit the Darwin time wrapper. Replaying
`python3 -B rust/migration/composed/counters.py rust/migration/baseline/composed/counters-before.ndjson`
returns 1 on the known differences at `7417c941f`. The two 1.x hosts
agree over all 84 documents and 181 pages. The original Rust run produces
173 pages. All 84 differ on the page and footer group, 28 on paragraphs,
24 on notes, 14 on captions, 43 on list markers, 47 on marker or line
geometry, five on headings and four on page-indexed source ranges.
The comparison retains order within roles. It compares all 364 UTF-16
ranges as a multiset with role and page since 1.x appends the note
collection. The 121 marker and body rectangles use the same flow axes
with absolute tolerance 1e-8. Raw records preserve both traversals.
No missing glyphs. The deliberate invalid numeral setting gives one
native diagnostic.

M4, five warmups then 101 measured builds, p50/p95/p99 in µs. The
first two columns call `buildDocument` from Node. Direct Rust includes
opening the in-memory parts. Retained Rust composes a clean session.
All skip font registration, projection and I/O. Both native operations
count allocation requests and requested bytes including reallocations.
The last column reports median requests/bytes for fresh and retained.
Peak process RSS was 355713024, 320962560 and 11452416 bytes respectively
including startup, checks and output.

| Input | 1.x WASM | 1.x addon | Rust | Retained | Allocations |
|---|---|---|---|---|---|
| lang-ar | 1440.6/3636.2/4582.3 | 1292.7/3678.3/4955.1 | 383.0/421.4/517.6 | 65.9/73.5/95.3 | 10209/1533632 · 855/258618 |
| lang-fa | 923.2/2606.5/3692.6 | 662.1/1436.8/3213.4 | 390.5/465.1/558.6 | 67.7/78.8/105.8 | 10194/1541195 · 855/258604 |
| lang-en | 728.7/2078.5/4285.9 | 678.5/2007.4/4200.9 | 378.7/436.7/618.8 | 60.1/67.1/80.4 | 10012/1585226 · 812/249854 |
| list-abjad | 427.3/1103.5/1693.7 | 231.2/433.2/1180.2 | 283.8/317.9/564.3 | 25.2/28.2/34.5 | 9502/1133592 · 320/38770 |
| note-decimal | 342.2/1418.2/1504.3 | 308.4/529.9/637.1 | 269.8/290.3/358.7 | 23.4/26.0/33.1 | 9463/1044458 · 345/56390 |
| heading-padded | 822.5/1323.2/1660.2 | 319.3/603.1/690.8 | 295.5/314.2/388.1 | 31.9/34.5/48.8 | 9622/1146505 · 436/59762 |
| caption-lower-alpha | 760.3/2862.7/7773.4 | 639.5/2282.5/3131.9 | 398.1/1439.0/2212.2 | 70.4/305.4/566.5 | 10210/1533659 · 856/258633 |

A high tail on a short run deserves a repeat. These are measurements
of different amounts of work during migration. The old native output
has incorrect labels and pagination.
### Resolving generated counters before measuring

The same [84 cases](composed/counters.py) now match on 80 documents.
Four running-head documents still lack the correct forced separators
([#2487](https://github.com/drnachio/postext/issues/2487)). They are
outside the seven timed groups. On the M4, elapsed µs p50/p95/p99 and
median allocation requests/bytes, same protocol as above. Peak RSS
was 11485184 bytes. The sample below includes other machine activity.
A preceding development run had 370.1/409.5/475.7 µs in lang-ar and a
failure in unrelated chip and equation tests. The corrected build
below cleared stale inline objects before shaping the next mark.

| Input | Rust | Retained | Fresh requests/bytes | Retained requests/bytes |
|---|---|---|---|---|
| lang-ar | 398.6/961.8/1188.8 | 70.5/218.5/281.5 | 10289/1456473 | 882/256029 |
| lang-fa | 392.8/795.2/1242.3 | 69.2/135.4/204.6 | 10280/1636699 | 878/257058 |
| lang-en | 384.8/975.9/1506.5 | 62.1/206.8/337.7 | 9965/1579525 | 805/245921 |
| list-abjad | 282.3/894.2/1274.8 | 25.1/103.8/250.7 | 9483/1364529 | 331/35613 |
| note-decimal | 256.4/639.2/855.5 | 24.1/64.6/120.9 | 9428/1110235 | 350/56924 |
| heading-padded | 307.3/716.4/862.8 | 32.1/95.1/100.0 | 9654/1225705 | 446/52513 |
| caption-lower-alpha | 382.8/595.4/789.6 | 69.2/101.7/204.8 | 10300/1621521 | 885/257175 |

The fresh Arabic publication used 77159 fewer requested bytes. The
Persian publication used 95504 more. Treat the full table as a cost
of the verified scope. No general speedup follows from these runs.
### Forced separators before distinguishing blank pages (#2487)

[Section controls](composed/chapter-breaks.mjs) add 104 documents to
the [counter probe](../crates/engine/examples/counters.rs). Run from
the root with the same fonts, Node and toolchain as the paper counters.

```sh
out=$(mktemp -d)
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example counters)
for be in wasm native; do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 /usr/bin/time -lp node rust/migration/composed/counters.mjs --breaks --measure > "$out/$be"
done
/usr/bin/time -lp env PATH="" rust/target/release/examples/counters --measure --edits < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/counters.py --breaks "$out/rust" --wasm "$out/wasm" --native "$out/native" --report "$out/diff"
```

Offline replay of `baseline/composed/chapter-breaks-before.ndjson`
with `counters.py --breaks` returns 1 for the recorded failures. Both
original hosts produce 605 pages including 142 forced separators and
90 parity blanks. The native run at `110742ce0` produced 486 pages.
The old VDT distinguishes a blank only by its role. Record that as
`blank` instead of inferring the cause. The runs agree completely for
35/104 documents. There are 239 different document/field pairs. The
page and footer group differs 52 times, blank flags 69, headings 38,
paragraphs 38 and page-indexed UTF-16 ranges 42.

M4 measurements in µs, p50/p95/p99 over 101 observations after five
warmups. Same boundaries as for paper counters. The last column gives
median fresh and retained allocation requests/bytes. Peak RSS for
WASM, Node addon and the direct executable was 487047168, 438894592
and 22298624 bytes, including checks and the extra direct edit runs.
The 100-chapter book has 299 pages in the original hosts and 199
in this native run. Timing different page counts cannot establish a win.

| Input | 1.x WASM | 1.x addon | Rust | Retained | Allocations |
|---|---|---|---|---|---|
| heading-even-odd | 525.3/2422.4/3361.8 | 479.1/1458.7/1979.7 | 283.9/293.6/301.2 | 39.8/41.6/42.8 | 9756/1374706 · 556/199738 |
| heading-even-always-odd | 436.4/1581.1/3689.8 | 401.7/1923.5/2806.0 | 284.5/325.3/417.9 | 40.0/41.8/65.7 | 9756/1374790 · 556/199738 |
| command-odd-always-even | 469.5/2024.3/3646.7 | 254.7/867.3/2770.4 | 271.6/282.4/336.2 | 34.3/35.5/38.5 | 9648/1298684 · 476/125781 |
| two-column-always-even | 716.7/2282.1/5095.6 | 691.0/2152.0/4962.8 | 295.8/311.3/340.7 | 45.6/48.0/49.2 | 9833/1382650 · 620/207315 |
| reference-always-even | 563.1/5731.9/7732.1 | 404.4/690.7/5572.1 | 321.0/360.1/552.2 | 69.9/74.8/107.4 | 10192/1433490 · 954/257233 |
| book | 6846.5/15263.1/19507.1 | 6809.4/15398.1/45060.3 | 3945.5/4509.2/5645.6 | 2232.0/2645.5/3278.5 | 37882/11969717 · 25728/10582268 |

On the same book, alternate three local changes and their inverse at
chapter 51. Compare the entire view, diagnostics and restarts outside
the timed call with two separately composed versions. Below are the
forward timings in **ms** and median request counts and bytes. The
[raw rows](baseline/composed/chapter-breaks-before.ndjson) include
both directions and invalidation results. A replacement of `Text.` by
`Next.` took 0.0044/0.0116/0.0258 (128/16746, one damaged page).
Changing `Heading 51` to `Chapter 51` took 1.2885/1.4546/2.8247
(18584/3036093, two damaged pages). Removing a page break and the
following `More.` paragraph took 1.5989/1.7017/1.8673
(21559/6664022, 74 damaged pages). Both latter edits traversed the
publication. The last change failed to remove any pages because the
original run was already missing required separators.

### Placement of module instances before the local pass (#2488)

Use the [capitals procedure](#capitals-in-composed-paragraphs-2444-2474)
with `modular` in place of `caps`. Use the same engine example with
`--locked --no-default-features --release`. The [51 inputs](composed/modular.mjs)
probe required and inferred names, astral characters in attribute
values, anchors to preceding groups, room negotiation, inner rows,
stacks, grids, repeats, clipped and continued rows, a spread and
writing directions. The original hosts agree on [all three digests](baseline/composed/modular.sha256).
The projector also compares module metadata, optional bounds and
custom attribute sources. The frame, content and ink comparisons
remain independent of the new fields.

At `110742ce0` the 51 inputs open and converge. Of the 59 expected
pages the frame comparisons cover 220 members. Only 41 rectangles
and 183 line-break sequences match. Page counts match for 46 inputs.
All 191 expected module records including deferred rows are absent
from the direct projection. No complete document matches.

The following **contended** M4 sample is retained to distinguish a
failed placement from a fast correct result. Another workload was
running, with one-minute system load averages exceeding 250. These are
wall times including scheduler delays, unsuitable for estimating an
interactive budget or a speedup. Five warmups and 101 samples, ms
p50/p95/p99 and median native allocation requests/bytes. The last row
does less work on the direct path because the second sheet is absent.

| Input | [Original WASM](baseline/composed/modular-load-wasm.ndjson) | [Original Node addon](baseline/composed/modular-load-native.ndjson) | [Direct](baseline/composed/modular-load-rust.ndjson) | Allocations |
|---|---|---|---|---|
| grow | 1.475/65.900/100.355 | 1.708/58.433/87.178 | 0.177/0.239/0.281 | 1408/231057 |
| nested | 2.461/79.257/105.924 | 3.272/60.361/88.634 | 0.221/13.923/48.181 | 2805/447785 |
| turn-grid | 76.774/210.433/235.611 | 58.334/231.457/327.493 | 0.247/18.292/50.998 | 3404/535292 |

### Chapter separators and local changes

Use the [separator protocol](#forced-separators-before-distinguishing-blank-pages-2487)
with `--measure --edits`. At `4736c4274` the direct engine returns
all 605 pages, including the 299-page book. [Replay the measured
rows](results/composed/chapter-breaks-load.ndjson) without timing
anything on the reader's machine.

```sh
python3 -B rust/migration/composed/counters.py --breaks rust/migration/results/composed/chapter-breaks-load.ndjson
```

The [earlier development run](results/composed/chapter-breaks-prototype.ndjson)
used separate enum cases for mandatory blanks. That changed an
existing API expectation. The committed representation keeps the
public side unchanged and adds a flag. All 104 projections, edit
transitions and median allocation counts agree between these runs.
The final executable ran while the load average exceeded 300. Keep
the results separate. In particular the 35.15 s of wall time for
the contended executable included only 3.85 s user and 0.12 s system
time. Peak RSS was 22888448 bytes, versus 25460736 for the prototype.

| Book operation | Earlier p50/p95/p99 ms | Contended p50/p95/p99 ms | Requests/bytes | Damage |
|---|---|---|---|---|
| Fresh composition | 9.255/16.939/21.249 | 82.947/190.005/302.848 | 44218/13022317 | 299 pages |
| Retained composition | 4.830/9.765/15.835 | 32.557/135.340/195.480 | 31547/11607224 | Same source |
| Local word | 0.0045/0.0140/0.0424 | 0.0045/0.0331/0.0599 | 128/16746 | 1 page |
| Chapter name | 2.1538/3.1118/3.6376 | 15.8345/82.4930/107.7278 | 24403/4061049 | 3 pages |
| Remove a break | 2.5168/3.4495/3.9362 | 22.6361/123.4868/142.7836 | 27266/7718144 | 297 pages and 2 removed |

The word replacement reuses the rest of the publication. The two
structural changes still run a publication pass. The last change
also modifies the printed total on surviving pages. A small final
damage list alone does not measure work avoided. The numbers support
low cost for this short local edit and show why the level of system
contention and the cost of updating references must be reported.
Keep the publication cases open for further work under #2446.

### Repeated grid anchors (#2489)

Run the [capitals procedure](#capitals-in-composed-paragraphs-2444-2474)
twice with `cells` and `cards` in place of `caps`. Each accepts
`--measure`. [Separate pieces](baseline/composed/cells.sha256) create
their own occurrences. [Nested captions](baseline/composed/cards.sha256)
belong to the same instance as their parent. Each set has 44 documents
and includes a three-member dependency chain, reversed declaration
order, implicit and explicit areas, width and height constraints, an
external reference, a module containing a repeated gallery, clipping,
vertical text, RTL and the four row alignments. Both original hosts
produce identical projections. The baseline uses the release example
at `4736c4274` with the corresponding pinned original-host inputs and
the three timing slots from the script.

| Suite | Frame IDs | Rectangles | Line breaks | Ink | Complete |
|---|---|---|---|---|---|
| Separate | 1011/1011 | 244/1011 | 947/1011 | 724/1011 | 2/44 |
| Nested | 475/475 | 112/475 | 411/475 | 166/475 | 2/44 |

The local module pass alone raises the two rectangle counts to 260
and 117 and the ink counts to 739 and 175. No additional documents
match yet. All other columns in the table are unchanged.

**Contended M4** measurements before the grid pass. System load
averages exceeded 300. Use these samples for the original allocation
traffic and to reproduce the workload. Wall-time percentiles include
large scheduling delays. Five warmups and 101 measured builds, ms
p50/p95/p99 and median allocation requests/bytes.

| Input | Original WASM | Original Node addon | Rust | Requests/bytes |
|---|---|---|---|---|
| Separate below | [2.949/100.175/217.857](baseline/composed/cells-wasm.ndjson) | [1.117/88.963/206.882](baseline/composed/cells-native.ndjson) | [0.239/18.567/27.660](baseline/composed/cells-rust.ndjson) | 3521/652420 |
| Separate three | 2.873/111.290/216.442 | 2.433/113.297/198.685 | 1.154/63.496/104.124 | 6254/1023911 |
| Separate in modules | 4.975/160.976/263.331 | 3.384/135.675/198.600 | 0.426/58.997/93.889 | 8216/1318006 |
| Nested below | [4.064/110.300/147.625](baseline/composed/cards-wasm.ndjson) | [4.640/79.492/145.358](baseline/composed/cards-native.ndjson) | [0.165/0.891/2.158](baseline/composed/cards-rust.ndjson) | 2766/537218 |
| Nested three | 2.537/137.169/192.779 | 2.043/73.777/143.404 | 0.379/25.465/100.833 | 3833/677152 |
| Nested in modules | 3.383/107.669/182.877 | 2.111/64.304/163.302 | 0.367/29.164/105.720 | 6634/1082644 |
## Continuations across a fold (#2477)

Repeat the [two-host template experiment](#overflow-to-a-different-design-2477)
with `foldflow`. The [pinned suite](baseline/composed/foldflow.sha256)
contains 52 controls, including linked columns on the same side or
opposite sides, labels and source marks, changed line widths, binding,
colliding requests, and alternating single pages and facing pairs.
The final ten exercise mixed designs, page numbers and a turn from
a single-page sender. The original hosts agree on 321 physical pages.

The release example at `4736c4274` generated 166 pages and matched
six projections. The local module and grid changes yield the same
5,092 differences. A missing page also affects every field compared
inside that page. Treat the six passing documents as the starting
point. A fast run missing half the pages is incomplete work.

**Contended M4** with a load average over 300. Five warmups followed
by 101 builds in each timing slot. Units are ms p50/p95/p99 and
median allocation requests/bytes in the native build.

| Case | [Original WASM](baseline/composed/foldflow-wasm.ndjson) | [Original addon](baseline/composed/foldflow-native.ndjson) | [Rust before](baseline/composed/foldflow-rust.ndjson) | Requests/bytes |
|---|---|---|---|---|
| 19 lines on the right | 15.187/197.034/254.183 | 19.503/171.782/226.807 | 0.097/4.210/16.569 | 1391/236186 |
| Narrow receiver | 22.175/224.218/261.952 | 7.583/147.569/202.690 | 0.185/10.619/91.692 | 1462/538105 |
| Linked magazine | 8.650/213.680/263.438 | 6.962/149.640/221.228 | 0.137/4.005/16.888 | 1216/423227 |
## Two-host replay and two Rust revisions (#2446, #2488, #2489)

[paired.py](composed/paired.py) runs four builds in sequence. It
checks both original captures against all three pinned digests, runs
the earlier and candidate binaries without a program search path and
retains separate reports. It accepts known differences in the earlier
release. A candidate missing even one field cannot pass. Read the
individual reports before comparing costs. Each host builds from
Markdown and config. Direct Rust times `Engine::compose` after opening
the input. The original host's timer includes parsing. Neither timer
includes the differential projection. Use the two native runs for
the cost of a new feature with the same API boundary.

From the repository root, `src` holds the original `wasm` and
`native` input directories. Save each release's `composed_layout`
executable separately. Use the [earlier recipe](#overflow-to-a-different-design-2477)
to build them. For the set below, `before` is `110742ce0` for modules
and `4736c4274` for the two grid suites. `after` is `2dd80f479`.

```sh
python3 -B rust/migration/composed/paired.py modular "$out/modular" \
  --hosts "$src" --before "$before" --after "$after"
for k in modular cells cards
do
  python3 -B rust/migration/composed/paired.py "$k" "rust/migration/results/composed/$k"
done
```

The second command checks the recorded timing slots and prints
percentiles and allocation medians offline. It rejects missing,
reordered, truncated, negative and nonfinite samples. For full
verification use the first command for each suite in a fresh directory.

The M4 run below followed the heavy background workload. Other local
processes were still active. The one-minute load average fell from
11.64 to 11.03. Each row has five warmups and 101 measured builds.
Times are ms p50/p95/p99. The last column counts requests and total
requested bytes in the direct composition after the change.

| Control | Original WASM | Original Node addon | Rust before | Rust after | Requests/bytes |
|---|---|---|---|---|---|
| [Growing module](results/composed/modular/) | 0.386/0.516/1.296 | 0.388/0.443/1.194 | 0.078/0.081/0.082 | 0.080/0.084/0.085 | 1505/237648 |
| Nested modules | 0.506/0.766/2.443 | 0.440/0.493/1.676 | 0.141/0.162/0.220 | 0.221/0.227/0.228 | 3567/599726 |
| Module row turns | 3.126/4.158/5.639 | 2.815/3.728/4.527 | 0.178/0.180/0.181 | 0.179/0.182/0.183 | 3493/534584 |
| [Separate slot below](results/composed/cells/) | 0.541/1.206/1.414 | 0.584/1.283/2.819 | 0.201/0.206/0.211 | 0.295/0.304/0.313 | 4244/802609 |
| Three separate slots | 0.621/0.760/2.109 | 0.566/0.656/1.667 | 0.308/0.312/0.314 | 0.456/0.463/0.465 | 7003/1177049 |
| Separate slots inside modules | 0.740/0.914/2.649 | 0.708/0.848/2.640 | 0.337/0.358/0.402 | 1.340/2.830/3.858 | 11079/1914278 |
| [Paired caption](results/composed/cards/) | 0.550/1.204/1.523 | 0.568/1.294/2.056 | 0.163/0.174/0.213 | 0.301/0.392/0.484 | 3493/687535 |
| Three paired slots | 0.565/0.856/2.076 | 0.563/0.763/1.709 | 0.206/0.221/0.275 | 0.342/0.386/0.442 | 4568/828132 |
| Pairs inside modules | 0.705/0.786/0.876 | 0.733/0.905/1.106 | 0.297/0.823/2.704 | 0.560/0.588/0.685 | 8047/1359355 |

The candidate matched all 139 documents. The three earlier
comparisons recorded 1,495, 1,573 and 1,193 differences respectively.
The largest increase is the sparse gallery inside modules. Its
2,863 additional allocation requests and repeated trials warrant
profiling under #2446. The candidate now wraps the captions and
remeasures the row when a member changes scale.

### Chapter changes after the background load subsided

The [same release](results/composed/chapter-breaks-rust.ndjson)
as the [contended sample](#chapter-separators-and-local-changes)
still passes all 104 projections. The command finished in 2.33 s
with a peak RSS of 24,920,064 bytes. The sample includes both edit
directions and fresh-composition checks. No damage counts or median
request counts changed for forward edits.

| 299-page book | ms p50/p95/p99 | Requests/bytes |
|---|---|---|
| Fresh composition | 4.8685/7.3248/9.8595 | 44218/13022317 |
| Retained composition | 2.7016/3.6208/5.0035 | 31547/11607224 |
| Word | 0.0044/0.0046/0.0053 | 128/16746 |
| Chapter name | 1.7006/1.8273/1.8560 | 24403/4061049 |
| Remove a break | 1.9603/2.0689/2.1600 | 27266/7718144 |
| Restore the break | 1.9671/2.0498/2.1427 | 27426/7744320 |

The final three operations still use a publication pass. Their
latencies cannot be extrapolated to a 5,000-page book.
### Moving between facing pairs and single sheets

Using [paired.py](composed/paired.py) with `foldflow` and the
[52 unchanged inputs](#continuations-across-a-fold-2477), the before
binary at `2dd80f479` still matches 6/52. The candidate matches
52/52. [Samples](results/composed/foldflow/) use the same timing
boundaries and M4 as the preceding four-way comparison. One-minute
load average 5.91. Five warmups and 101 builds in ms p50/p95/p99.

| Control | Original WASM | Original Node addon | Rust before | Rust after | Requests/bytes after |
|---|---|---|---|---|---|
| 19 lines on the right | 1.417/2.801/3.199 | 1.183/1.894/2.385 | 0.092/0.098/0.123 | 0.203/0.290/0.292 | 1909/359497 |
| Narrow receiver | 0.896/2.639/3.095 | 0.822/1.115/2.543 | 0.176/0.182/0.217 | 0.216/0.241/0.286 | 1655/558253 |
| Linked magazine | 1.109/1.308/3.694 | 1.177/1.628/3.799 | 0.131/0.160/0.201 | 0.199/0.206/0.207 | 1767/606198 |

The old result stops short. For the 19-line control, laying the
additional pages costs 518 extra requests and 123,295 requested bytes.
The magazine sample is a short control with two sender columns and a
two-column receiver. See [the real editions](CONFORMANCE.md#moving-between-facing-pairs-and-single-pages-2477)
for remaining editorial differences.
## Printed continuation folios (#2490)

Run the [template comparison](#overflow-to-a-different-design-2477)
with `pagemarks`. The [61 pinned documents](baseline/composed/pagemarks.sha256)
compare marker strings, aligned x, y, advance and baseline in addition
to frame identities, body breaks, labels, transfers and overflow.
Original hosts agree on 278 physical pages and 348 marker lines in a
population of 237 frames. The release library at `8933892d0` passes
2/61, with 340 marker lines. Of 670 differing fields, 552 concern
marks, including 168 text-array differences. Seven documents also
differ on pagination, numbering or body layout.

M4. Five warmups and 101 builds in ms p50/p95/p99 per host. Native
counts are median allocation requests and requested bytes.
The old Rust path does less work on named and numbered destinations.

| Control | [Original WASM](baseline/composed/pagemarks-wasm.ndjson) | [Original addon](baseline/composed/pagemarks-native.ndjson) | [Rust before](baseline/composed/pagemarks-rust.ndjson) | Requests/bytes |
|---|---|---|---|---|
| Sender on verso | 1.0342/2.0971/3.7113 | 0.8767/1.6299/2.7183 | 0.0942/0.0990/0.0999 | 1287/315378 |
| Long continuation | 9.2538/13.1480/15.5121 | 9.1943/11.1189/12.4754 | 0.4147/0.4236/0.4293 | 5196/1048140 |
| Named jump | 0.7312/0.9100/1.1950 | 0.7552/0.8565/0.9625 | 0.0873/0.0884/0.0906 | 1362/325966 |

### Printed folios after placement

The [four-way replay](results/composed/pagemarks/) uses the probe in
`7ff9c9cb2` for the earlier library, the same M4 and the [paired
protocol](#two-host-replay-and-two-rust-revisions-2446-2488-2489).
The one-minute load average was 2.39 at the start and 2.28 at the
end. The earlier probe passed 2/61, the candidate 61/61. Five
warmups and 101 builds in ms p50/p95/p99 per host. The last column
counts median requests and bytes allocated by the new direct build.

| Control | Original WASM | Original Node addon | Rust before | Rust after | Requests/bytes |
|---|---|---|---|---|---|
| Sender on verso | 0.8628/1.5953/1.9049 | 0.8484/1.3844/2.2443 | 0.0925/0.0957/0.0975 | 0.1470/0.1619/0.1624 | 1466/347982 |
| Long continuation | 8.6417/12.6000/14.6735 | 8.5952/10.1480/11.7576 | 0.4105/0.4203/0.4272 | 0.5043/0.5884/0.5923 | 6485/1281584 |
| Named jump | 0.6899/0.8592/1.8458 | 0.6684/0.7240/0.8056 | 0.0875/0.0922/0.0954 | 0.0960/0.0994/0.1042 | 1461/342846 |

Resolving the long case costs 1,289 extra allocations. It produces
17 pages, two fewer than the earlier Rust result. The terminal
receiver fits the remaining story and reports overflow. Direct
timers start after input opening. The two 1.x hosts include parsing.

## Page replies for modules and folios (#2450)

Before publishing the new fields, build the release artifacts at
`3ca6c22da` with the IDML reader as for the five-host test. Run
[session-timing.mjs](composed/session-timing.mjs) from the repository
root with the built `postext/session` package and Node 24.22.1.

```sh
node rust/migration/composed/session-timing.mjs "$wasm" "$addon" "$out" --baseline
```

Read an already composed physical page five times, then time 101
requests. The timer includes dispatch, serialization, crossing the
binding and decoding into a JavaScript value. It excludes registration,
opening and composition. The sizes count UTF-8 bytes after JavaScript
re-encodes the decoded value. These describe the logical payload,
excluding ABI overhead. Both hosts return identical values.

[Earlier samples](baseline/composed/session-page.ndjson) on the M4
in ms p50/p95/p99. The specific release binaries are 12,038,733
bytes for WASM, 11,647,152 for the Node addon and 11,224,672 for
the C library.

| Control | WASM | Node addon | Payload bytes |
|---|---|---|---|
| Named module | 0.1048/0.1531/0.1983 | 0.0624/0.0665/0.0937 | 4596 |
| First row turn | 0.1225/0.1316/0.1347 | 0.0846/0.0916/0.1008 | 6180 |
| Nested modules | 0.1704/0.1821/0.2355 | 0.1217/0.1306/0.1594 | 9097 |
| Sender on verso | 0.0693/0.0725/0.0942 | 0.0526/0.0550/0.0578 | 3903 |
| Rewrapped number | 0.0695/0.0708/0.0716 | 0.0507/0.0533/0.0577 | 4067 |
| Final receiver | 0.1371/0.2290/0.3312 | 0.0977/0.1005/0.1860 | 6907 |

The [reference fields](baseline/composed/session-frames.ndjson) are
extracted by [session-records.py](composed/session-records.py) from
the original `modular` and `pagemarks` paired runs. Supply their
output directories and a new filename. Both hosts must pass all
existing digest checks before any fields are extracted.

### Projecting assigned modules and continuation reservations

Repeat [the original measurement](#page-replies-for-modules-and-folios-2450)
without `--baseline`. The [101 new samples](results/composed/session-page.ndjson)
in ms p50/p95/p99 per host include the new fields. Page indices, page
counts, document inputs and sampling boundaries are unchanged.

| Control | WASM | Node addon | Payload bytes |
|---|---|---|---|
| Named module | 0.1255/0.1853/0.3083 | 0.0844/0.0909/0.1187 | 5986 |
| First row turn | 0.1369/0.1587/0.2106 | 0.0976/0.1068/0.1246 | 7230 |
| Nested modules | 0.1988/0.2086/0.2686 | 0.1428/0.1519/0.1669 | 10665 |
| Sender on verso | 0.0714/0.0728/0.0794 | 0.0532/0.0542/0.0563 | 3976 |
| Rewrapped number | 0.0723/0.0758/0.0900 | 0.0517/0.0525/0.0555 | 4198 |
| Final receiver | 0.1353/0.2886/0.2985 | 0.0979/0.1018/0.1161 | 6993 |

The nested reply grows by 1,568 bytes and its WASM median grows
by 0.0284 ms. Marker boxes add 73 to 131 bytes in these examples.
The probe excludes glyph arrays. A visible page with embedded glyphs,
tables or images can have a much larger reply. The IDML-enabled
release binaries occupy 12,050,165 bytes for WASM, 11,648,416
for the Node addon and 11,225,936 for the C library.

## Terminal turns and warning locations (#2491)

`composed/terminal.mjs` fixes 59 cases around the final transfer.
Use `composed/bound.mjs` with `--terminal`, `composed/layout.py
--terminal` and `composed/paired.py terminal` as for page marks above.
The checks include continuation addresses, marks, geometry, breaks,
source positions, module windows and the physical page and UTF-16
span of ordinary and terminal overflows. Both original hosts agree
on 1,100 physical pages and 1,051 frames with 177 ordinary overflows
and 37 terminal warnings. One unrelated empty-slot warning falls
outside the two warning projections.

At `029945bba` with the additional diagnostic probe, direct Rust
produces 1,196 pages and 224 ordinary overflows. It passes 38/59
layout comparisons and 22/59 including warning locations. The
reference stops a 32-row example on sheet 17 and retains 16 cards
on that sheet. The candidate produces 32 sheets. An opening two-column
story also loses its column measure on a template change.

Same Apple M4 host and original full composition vs direct retained
input measurement boundaries as above. Times in ms, p50/p95/p99
across 101 observations. Requests and bytes are direct medians.

| Case | 1.x WASM | 1.x Node addon | Rust before | Requests / bytes |
|---|---|---|---|---|
| single-74 | 7.4072/8.6955/9.1010 | 7.5278/8.4448/8.9511 | 0.3030/0.3628/0.4023 | 3572 / 561678 |
| to-marked-83 | 8.0910/8.7539/9.4040 | 8.1375/8.9482/9.2938 | 0.3843/0.3901/0.3938 | 5425 / 1010949 |
| cards-32 | 55.7415/62.0296/69.4400 | 55.9462/60.1254/61.4354 | 1.2865/1.2997/1.3615 | 18932 / 2988226 |

The different page counts preclude a speedup claim on this baseline.

### The final receiver and the physical budget

[Paired samples](results/composed/terminal) compare the probe in
`95b8077a6` with the first change implementing [ADR 111](DECISIONS.md#111--apply-the-continuation-ceiling-to-the-receiving-generation).
Both original hosts reproduced the pinned outputs. The direct pass
went from 22/59 to 59/59 with the number of differing fields falling
from 731 to zero. Read the stored measurements or make a fresh run
using the original pair of host input directories and two release
binaries built without default features.

```sh
cd rust/migration
python3 -B composed/paired.py terminal results/composed/terminal
python3 -B composed/paired.py terminal "$out/new-turns" \
  --hosts "$inputs" --before "$old" --after "$new"
python3 -B composed/session-records.py --terminal "$out/new-turns" "$out/session-terminal.ndjson"
cmp "$out/session-terminal.ndjson" baseline/composed/session-terminal.ndjson
```

| Case | 1.x WASM | 1.x Node addon | Rust before | Rust after | Requests / bytes before → after |
|---|---|---|---|---|---|
| single-74 | 8.0444/10.1098/13.1743 | 8.0352/9.3472/9.6743 | 0.2440/0.2483/0.2502 | 0.2879/0.3174/0.3837 | 3572 / 561678 → 3868 / 634692 |
| to-marked-83 | 8.3673/9.3274/9.5769 | 8.7425/9.7280/10.1993 | 0.4118/0.4645/0.5168 | 0.4138/0.4292/0.4665 | 5425 / 1010949 → 5431 / 1015435 |
| cards-32 | 61.9576/72.9018/97.5833 | 63.1664/68.7360/113.6548 | 1.3337/1.5535/3.9067 | 1.2499/1.3302/1.4178 | 18932 / 2988226 → 16524 / 2701748 |

The 74-line case now pays for fitting and reporting a terminal
overset. Its median rose by 0.0439 ms and the requested volume rose
by 73,014 bytes. Reusing the single-slot design avoided 209 requests
and 138,480 bytes compared with rebuilding a fresh target every turn
in the first working candidate. The switched template already fitted
the last receiver. The 32-card case now generates 15 fewer pages.

The long-chain driver `chains.py` explicitly selects
`--until-page-limit`. The heap and series probes set the same
engine policy themselves. The unchanged `chains.ndjson` and
`stack-chains.ndjson` inputs and placement digests verify both
paragraphs and hard breaks at all four sizes. All 16 checks passed
with an empty `PATH`. Use the default policy for every 1.x comparison.

## Trial grid placement inside a module (#2492)

The [refit controls](composed/refit.mjs) exercise galleries with
different captions in two successive instances. Each of the 23
layouts uses both separate and nested frame fences. Vary the column
count, track height, alignment and member order. Keep clipping,
source spans, frame order, row positions, scale, line breaks and
all 92 module bounds in the comparison. Run `paired.py refit` as for
[terminal receivers](#the-final-receiver-and-the-physical-budget).

The [original captures](baseline/composed/refit.sha256) agree on 46
pages and 1,412 frames. Direct Rust at `4d3392eae` returns 1,416
frames and matches 45/46 cases. There are 60 differing fields on
`sparse-empty`. Empty unstyled captions at occurrences 4 and 10
produce neither a story nor a pair of physical frames in 1.x.
The other occurrences retain their authored numbers. A nested
caption can be empty while its own photo still has a story.

A two-second macOS sample at 1 ms intervals on the M4 covered 1,478
stacks in the direct release example. 1,442 included `Engine::compose`.
498 passed through the fit ladder into `design::boxes` and 126 through
a width trial. The input was the `nested` row from `cells` with the
timing key `short`, repeated 39 times with `--jumps` and the built-in
face registrations. The sampling harness runs outside the engine.
These observations locate work. They do not measure throughput.

Opening is excluded from the direct measurements. The two original
hosts include parsing. The following 101-sample baseline ran alongside
other compilation and rendering work. Time in ms, p50/p95/p99, with
median requested allocations and bytes. Use fresh paired measurements
for timing comparisons.

| Case | [WASM](baseline/composed/refit-wasm.ndjson) | [Node addon](baseline/composed/refit-native.ndjson) | [Direct](baseline/composed/refit-rust.ndjson) | Requests / bytes |
|---|---|---|---|---|
| Sparse original | 2.2191/3.9984/4.5840 | 1.3412/2.8574/3.2886 | 1.8400/5.9478/9.0221 | 11088 / 1916912 |
| Sparse triple | 0.7730/2.4850/3.1490 | 0.9762/2.0507/3.4984 | 3.1434/6.4119/9.5285 | 11157 / 1689972 |
| Dense first | 0.6949/1.7159/4.0221 | 0.9711/2.1825/3.7467 | 0.6971/1.6707/2.3245 | 8157 / 1397018 |

## Inheritance across callout boundaries (#2493)

Run the original 1.x build with both kernel backends. The
[inputs](composed/inherit.mjs) include 27 pairs of a styled slot
and a nested inset. Each contains the same text and declarations.
Compare the original styles before defaults, the parent diagnostics
and the actual pages independently. Both hosts agree on all three.
The reference files are pinned in [inherit.sha256](baseline/composed/inherit.sha256)
and [inherit-styles.sha256](baseline/composed/inherit-styles.sha256).

Use the original 61-chapter input directories for `$inputs` and
a fresh output directory for `$out`. Run from `rust`.

```sh
cargo build --locked --release -p postext-engine --no-default-features \
  --example callout_styles --example composed_layout
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/composed/bound.mjs \
    "$inputs/$host" "$out/$host" --inherit
done
cmp "$out/wasm/styles.ndjson" "$out/native/styles.ndjson"
python3 -B migration/composed/check-inherit.py "$out/wasm" \
  target/release/examples/callout_styles --measure "$out/open.ndjson"
python3 -B migration/composed/layout.py "$out/wasm" \
  target/release/examples/composed_layout --inherit --measure \
  --report "$out/differences.json" --capture "$out/layout.ndjson"
```

At `4d3392eae` only 7/54 layouts match. There are 142 differences.
One case without a parent already places the first line 42 px too
far to the right. The published body has zero indentation. The
built-in note carries a 1.5 em indent at the sample's 28 px type size.

The runs below on the M4 overlap substantial unrelated rendering
activity. Keep them to locate work and compare request counts. Treat
the tails as observations of that load. Both hosts parse and build.
The direct timings below compose an already opened edition, after five
warmups. Each entry gives milliseconds at p50/p95/p99 for 101 samples.

| Case | [WASM](baseline/composed/inherit-wasm.ndjson) | [Node addon](baseline/composed/inherit-native.ndjson) | [Rust](baseline/composed/inherit-rust.ndjson) | Native requests / bytes |
|---|---|---|---|---|
| Frame chain | 3.7648/44.4887/69.0092 | 1.8810/37.1255/74.8480 | 0.1676/0.4248/1.7080 | 676 / 183399 |
| Nested list | 1.5111/42.2383/65.2211 | 1.3791/28.4915/60.4753 | 0.0662/0.3044/1.7987 | 1197 / 257291 |
| Frame long | 2.9335/57.6489/85.6745 | 2.7132/38.1621/68.7512 | 0.0771/5.0482/13.5601 | 676 / 183399 |

The separate declaration probe counts 248 input declarations and 16
inheritance issues across both usage patterns. Direct Rust matches
only the two cases without parent references at `806affc2e`. The
checker requires the same source list after opening and verifies
that two lookups of the edition return the same style sheet.

### Opening and resolving the edition

The [opening baseline](baseline/composed/inherit-open.ndjson) uses
`667324605` before implementing inheritance. `open` constructs
an in-memory manifest and chapter and calls `OpenOptions::from_parts`.
`resolve` reads and caches the complete style sheet for a fresh
edition. The second lookup, `retained`, has zero allocation requests
in all 303 samples. These measurements exclude fonts and layout.

| Case | Open, ms p50/p95/p99 | Resolve, ms p50/p95/p99 | Open requests / bytes | Resolve requests / bytes |
|---|---|---|---|---|
| Frame chain | 0.01979/0.09650/0.29812 | 0.25212/0.99954/1.37829 | 539 / 41233 | 7832 / 722151 |
| Nested list | 0.02038/0.06313/0.48708 | 0.25992/0.69650/1.50767 | 535 / 41095 | 7828 / 722133 |
| Frame long | 0.03254/0.13104/0.27363 | 0.26654/1.33942/4.52725 | 1867 / 131301 | 9164 / 831139 |

## Reusing grid placement order (#2492, #2446)

The measurements at `4d3392eae` and `806affc2e` use the same
inputs and versioned host traces. Replay the [sample files](results/composed/grid-optimized)
from `rust/migration` as follows.

```sh
for set in refit cells cards modular
do
  python3 -B composed/paired.py "$set" "results/composed/grid-optimized/$set"
done
```

| Case | WASM | Node addon | Rust before | Rust after | Native requests / bytes before → after |
|---|---|---|---|---|---|
| refit sparse-original | 11.8277/171.4373/272.9333 | 1.4587/3.2840/3.8890 | 2.3912/5.5633/6.3485 | 1.3557/4.0183/5.2654 | 11088 / 1916912 → 10355 / 1796008 |
| refit sparse-triple | 1.9706/11.9198/31.3541 | 2.0054/6.0871/7.9628 | 2.6557/6.1247/7.8511 | 0.9774/2.5993/2.7357 | 11157 / 1689972 → 10214 / 1511676 |
| refit dense-first | 0.8825/3.9947/5.9365 | 1.0265/3.0969/5.2331 | 0.5714/1.4074/1.8083 | 0.5658/1.8700/2.6014 | 8157 / 1397018 → 8086 / 1389570 |
| cells nested | 1.5768/3.7432/5.6618 | 1.0075/2.8107/5.4073 | 1.8210/5.5253/7.7068 | 4.3678/48.7390/62.1989 | 11088 / 1916912 → 10355 / 1796008 |
| modular turn-grid | 5.8244/12.1577/13.6148 | 8.1780/20.8489/58.1916 | 0.3309/1.3500/1.8189 | 0.4180/1.4505/3.2898 | 3497 / 535360 → 3497 / 535408 |

Time is in ms at p50/p95/p99. The load average rose from 63.53
to 97.64 while other rendering jobs ran. The same nested gallery
appears twice under different keys. Its measured median moved in
opposite directions. Both runs removed 733 requests and 120,904
requested bytes. The triple removed 943 requests and 178,296 bytes.
The three straight module cases each paid 48 extra bytes and had
the same number of allocations. All timings, including the regressions,
remain in the record. Avoid a wall-time speed claim from this run.

Repeating the [sampling procedure](#trial-grid-placement-inside-a-module-2492)
produced 1,458 stacks. Under the main composition call, 248 reached
the placement solver from the fit ladder and 171 reached the width
trial. Independent placement still recomputes all trial-dependent
sizes, clipping, scales and text. A transfer or an external dependency
can require the general solver.

## Resolving and reusing derived styles (#2493)

Repeat the [declaration and layout checks](#inheritance-across-callout-boundaries-2493).
The [native style probe](results/composed/inherit-open.ndjson)
and [layout probe](results/composed/inherit-rust.ndjson) use all 54
cases. The columns below show ms at p50/p95/p99 and the median
number and volume of requested allocations over 101 samples.

| Case | Open | First resolution | Prepared composition | Resolve requests / bytes | Compose requests / bytes |
|---|---|---|---|---|---|
| Frame chain | 0.02212/0.08192/0.11183 | 0.29779/1.00892/1.27329 | 0.0688/0.1857/0.3309 | 7810 / 720298 | 676 / 183399 |
| Nested list | 0.00967/0.04571/0.05838 | 0.13233/0.50792/3.09271 | 0.0707/0.3105/0.4481 | 7808 / 720289 | 1295 / 264075 |
| Frame long | 0.03933/0.11887/0.16517 | 0.34533/0.95396/2.73242 | 0.1836/0.5018/0.7981 | 11954 / 1072236 | 676 / 183399 |

The first style lookup now materializes inherited fields. The chain
of 48 declarations adds 2,790 allocation requests and 241,097 bytes.
The three-definition case saves 22 requests by skipping an edition
merge with the factory list. The second lookup still allocates nothing.
Its median is 0.00004 ms in all three cases. This is a cache access
in the timing harness. Do not extrapolate it to a whole edit.

Both frame cases request the same volume at composition as before.
The nested list requests an additional 98 allocations and 6,784 bytes
when formatting its actual items. The two sets of timings were taken
under different background loads. The [first run](#opening-and-resolving-the-edition)
also lacked inherited fields and reported fewer warnings.

## Table of contents before entry layout (#2494)

The [publication set](composed/contents.mjs) includes 37 page-template
and 30 body cases. They exercise explicit heading styles and attributes,
ranges, numerals, dividers, changed page numbers, widths and directions.
Two controls use unclosed part delimiters to expose recovery behavior.
Both 1.x hosts agree on the [recorded inputs and expectations](baseline/composed/contents.sha256).
There are 114 pages, 207 entries or dividers, 234 lines, 118 markers
and 184 runs of leader text. Retain the per-frame checks alongside
the entry checks. The latter include destination page, heading source,
directive offsets, line rectangles and baselines.

Use the same `$inputs` and a new `$out` as in the
[box tests](#inheritance-across-callout-boundaries-2493).
Run from `rust`.

```sh
cargo build --locked --release -p postext-engine --no-default-features --example composed_layout
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/composed/bound.mjs \
    "$inputs/$host" "$out/$host" --contents
  (cd "$out/$host" && shasum -a 256 -c "$OLDPWD/migration/baseline/composed/contents.sha256")
done
python3 -B migration/composed/layout.py "$out/wasm" \
  target/release/examples/composed_layout --contents --measure \
  --report "$out/differences.json" --capture "$out/layout.ndjson"
```

The native paragraph implementation at `ebacb44a4` opens and converges on all
67 inputs. Only 66 have the expected page count. None match the
full projection. The report lists 2,561 differences, including
missing metadata. For example, the first template places all
three headings in one fragment with 46 px leading. The original
places three entries with 53, 40 and 53 px leading, including two
separate numbers and a 7 px gap before the second entry.

These are 101-sample p50/p95/p99 in ms, with median native allocation
requests and requested bytes for a prepared composition. The machine
was under load. The old native path does less editorial work.

| Case | [WASM](baseline/composed/contents-wasm.ndjson) | [Node addon](baseline/composed/contents-native.ndjson) | [Rust](baseline/composed/contents-rust.ndjson) | Native requests / bytes |
|---|---|---|---|---|
| Frame basic | 3.7210/8.2580/11.2422 | 2.5336/7.7131/8.7860 | 0.1792/0.8741/1.3079 | 1289 / 660958 |
| Frame wrapped | 2.3896/6.2166/9.1149 | 1.7584/5.9967/11.2583 | 0.2458/0.7995/0.9784 | 1690 / 805590 |
| Frame parts | 2.1430/8.0858/10.6236 | 2.7973/9.7245/12.8703 | 0.1294/0.3840/0.6219 | 1326 / 763723 |

## Successive measures on one sheet (#2495)

The [linked controls](composed/links.mjs) repeat 17 cases at
equal, narrowing, widening and alternating widths. Replay
[the contents procedure](#table-of-contents-before-entry-layout-2494)
with `--links` and [links.sha256](baseline/composed/links.sha256).
Both 1.x hosts agree across 68 inputs, 82 pages and 183 frames.
The run at `ebacb44a4` opens and converges on all 68 and agrees
on all page counts. There are 18 complete matches and 332 differences.
The equal-width controls already have four failures. They cover
an empty tail, a very short receiver, a one-line sender and a sender
too short for any line.

For a 510 px sender and a 280 px receiver, both implementations
place the same three lines in the first frame. The receiver has
seven lines in 1.x and four in Rust. Both native widths incur
the same number of allocations at baseline. The table shows
p50/p95/p99 in ms over 101 samples and the median allocation
count and volume in bytes. Concurrent rendering contributes noise.

| Case | [WASM](baseline/composed/links-wasm.ndjson) | [Node addon](baseline/composed/links-native.ndjson) | [Rust](baseline/composed/links-rust.ndjson) | Native requests / bytes |
|---|---|---|---|---|
| Same prose | 0.5438/2.4339/4.3229 | 0.4993/1.6830/3.4995 | 0.1135/0.3382/0.5846 | 901 / 273049 |
| Narrow prose | 0.5693/1.5944/2.7536 | 0.4706/1.8900/2.9240 | 0.1103/0.3820/0.4222 | 901 / 273049 |
| Three slots and repeated pages | 4.4781/9.5255/19.6458 | 4.4331/8.8112/18.5547 | 0.4452/1.0200/1.5847 | 3783 / 1097815 |

## Grid fit under lower concurrent load (#2492, #2446)

Rerun the same four [paired checks](#reusing-grid-placement-order-2492-2446)
with the [second set](results/composed/grid-lower) in place of
`grid-optimized`. The binaries and control hashes are unchanged.
One-minute load averages were 6.69 at the start and 7.37 at the end.
The machine was still rendering other work. Each row gives p50/p95/p99
in ms. The raw files contain all 12 sets of timings and allocation counts.

| Input | Rust at `4d3392eae` | Rust at `806affc2e` |
|---|---|---|
| refit sparse-original | 1.4964/2.3468/2.8852 | 0.9320/2.3705/3.5435 |
| cells nested | 1.5183/4.4373/6.2733 | 0.9082/1.9189/3.1867 |
| refit sparse-triple | 2.0585/6.3413/8.3869 | 0.8885/1.9104/2.3167 |
| refit dense-first | 0.5618/1.0296/1.6341 | 0.5570/1.7778/2.1417 |
| cards nested | 0.5257/1.0602/2.2102 | 0.5397/2.6017/3.7801 |
| modular nested | 0.2287/0.5585/1.0472 | 0.2285/0.4533/0.7081 |

The two identical sparse cases now move together at the median.
The p99 of `sparse-original` rose by 0.6583 ms. The dense and
card cases also have higher tail costs. The independent replays
still show the same allocation savings and exactly the same
field checks as the first run. Keep both distributions. The
measurements do not support a universal reduction in latency.

## Vertical word breaking before #2497

[Controls](composed/sideways.mjs) and [input and output checksums](baseline/composed/sideways.sha256)
cover 24 strings in five settings, including a horizontal control,
two inline measures, justification and greedy breaking. Run the
usual paired capture and placement comparison with `--sideways`.
The unmodified Rust base used in #2495 matches 45/120 complete
projections. Of 199 differences, 64 concern breaks, 64 ink, 53
source intervals, nine baselines and nine hyphen sequences. One
horizontal setting also differs. The digit and CJK cases use
the same font aliases as the frame probes. Some characters have
no glyph in those fonts. Keep direct tests with covering faces.

Warm p50/p95/p99 in ms, 101 samples each. A busy host produced
particularly large upper tails in the native run. Use the raw
samples to distinguish latency from allocation work.

| Case | [WASM](baseline/composed/sideways-wasm.ndjson) | [Node addon](baseline/composed/sideways-native.ndjson) | [Rust](baseline/composed/sideways-rust.ndjson) | Native requests / bytes |
|---|---|---|---|---|
| Sideways words | 0.6200/2.1727/2.6852 | 0.4513/1.6289/2.6820 | 0.2786/0.8769/1.1985 | 857 / 258040 |
| Narrow, accented | 0.4680/1.8927/2.7708 | 0.6274/2.7147/3.7289 | 0.3010/1.3759/14.5943 | 952 / 236435 |
| Justified, four digits | 0.4410/1.6042/2.1303 | 0.3507/1.3261/2.1690 | 0.0991/12.6196/28.8325 | 827 / 230241 |

## Vertical word breaking after #2497

[First candidate](results/composed/sideways-rust.ndjson) and
[paired replay](results/composed/vertical-contents/sideways) use
the same input and output checksums. The replay ran all four
programs in sequence at a one-minute system load of 4.35 to 4.32.
The original native binary is the one used before ADR 114.
The candidate includes the contents and linked-frame changes in
ADRs 114–115. Use `paired.py sideways` with the directory above
as its second argument to recheck the sample counts and statistics.

| Input | WASM | Node addon | Rust before | Rust after | Native requests / bytes before → after |
|---|---|---|---|---|---|
| Sideways words | 0.4254/0.7025/1.3076 | 0.3759/0.5078/1.1943 | 0.0944/0.1085/0.1500 | 0.1031/0.1094/0.1156 | 857 / 258040 → 884 / 271978 |
| Narrow, accented | 0.3295/0.4600/0.5287 | 0.3326/0.4205/0.5018 | 0.1061/0.1202/0.1273 | 0.1244/0.1413/0.1724 | 952 / 236435 → 987 / 277594 |
| Justified, four digits | 0.2866/0.3608/0.4767 | 0.2847/0.3362/0.4683 | 0.0925/0.1029/0.1103 | 0.3273/0.3707/0.4200 | 827 / 230241 → 1276 / 647304 |

The field checks move from 45/120 to 120/120. All times are
p50/p95/p99 in ms. The more expensive justified paragraph now
uses the Western solver including the retries to shorten the
last line. Its median exceeds both 1.x hosts. Avoid materializing
discarded glyph runs in future work. The old, faster setting
returned different line breaks. There is no edit-latency claim
from these whole-document timings.

## Grid fit after concurrent rendering ended (#2492, #2446)

The [third replay](results/composed/grid-quiet) uses the same
[method and release binaries](#reusing-grid-placement-order-2492-2446).
One-minute load averages were 3.70 to 3.44. The four controls
match 185/185 documents. The repeated sparse rows use identical
inputs. Both now show a lower median and p99. Times in ms give
p50/p95/p99 over 101 samples. The other six cases and all 1.x
samples are in the linked directory.

| Input | Rust at `4d3392eae` | Rust at `806affc2e` |
|---|---|---|
| refit sparse-original | 1.2913/1.3882/1.4336 | 0.8403/0.8943/0.9556 |
| cells nested | 1.3008/1.4245/1.5047 | 0.8300/0.9127/0.9555 |
| refit sparse-triple | 1.7910/1.9243/1.9827 | 0.7836/0.8130/0.8743 |
| refit dense-first | 0.5174/0.5396/0.5465 | 0.4773/0.4948/0.5552 |
| cards nested | 0.4993/0.5347/0.5781 | 0.4623/0.5090/0.5391 |
| modular nested | 0.2167/0.2488/0.2815 | 0.2194/0.2751/0.3013 |

`sparse-original` still saves 733 requests and 120,904 bytes.
The dense case costs an additional 0.0087 ms at p99. The
independent nested module has a similar median and a higher p99.
In the sparse case the Node addon still has a lower median than
native Rust. The paired before and after results quantify the
effect of reusing grid placement on the native side.

## Generated rows and linked receivers after #2494 and #2495

The [contents](results/composed/contents-rust.ndjson) and
[links](results/composed/links-rust.ndjson) captures include all
documents. For a direct comparison, use
[the four-way replay](results/composed/vertical-contents) at the
same load as the preceding vertical controls. The following times
in ms cover a complete layout with the specified typefaces. Each
cell gives p50/p95/p99 over 101 samples. The last column reports
the median number and volume of allocation requests.

| Input | WASM | Node addon | Rust before | Rust after | Native requests / bytes before → after |
|---|---|---|---|---|---|
| frame-basic | 0.9151/2.1410/2.3151 | 0.9221/2.0067/2.6495 | 0.1283/0.1442/0.1779 | 0.2026/0.2268/0.2973 | 1289 / 660958 → 1590 / 399163 |
| frame-wrapped | 0.6027/0.9783/3.1441 | 0.5908/0.8971/2.3134 | 0.2062/0.2211/0.2672 | 0.2120/0.2225/0.2540 | 1690 / 805590 → 1842 / 437988 |
| frame-parts | 0.8111/1.4024/3.6867 | 0.8269/1.5012/3.6285 | 0.1187/0.1265/0.1805 | 0.2034/0.2122/0.2312 | 1326 / 763723 → 1762 / 438478 |
| same-prose | 0.3925/0.8248/1.1431 | 0.4071/1.1378/2.1222 | 0.1068/0.1133/0.1177 | 0.1068/0.1132/0.1155 | 901 / 273049 → 901 / 273081 |
| narrow-prose | 0.3656/0.4579/1.9302 | 0.3794/0.5756/1.7502 | 0.1037/0.1109/0.1207 | 0.1198/0.1285/0.1774 | 901 / 273049 → 1047 / 312833 |
| triple-repeat | 2.7153/3.5930/4.5950 | 2.6753/3.6244/4.3971 | 0.3927/0.4110/0.4233 | 0.3952/0.4356/0.4553 | 3783 / 1097815 → 3783 / 1097959 |

Recalculate with `python3 -B composed/paired.py contents results/composed/vertical-contents/contents`
and repeat with `links` for both arguments. A single shared measure
saves 146 allocation requests relative to a narrower second frame
on this text. Tail measurement and leader shaping have real costs.
The earlier timings give no evidence of layout equivalence. The
first Rust program combined a whole list in one paragraph and used
the first frame's measure in subsequent frames. The new contents
cases allocate fewer bytes across more requests. Neither implies
bounded work for a long alternating chain or a changed book outline.

## Two contents lists before publication links (#2494)

Use the [same chapter](contents-book.json) and Lora bytes in
each program. From `rust` run the following with a new temporary
directory. The example creates the output directory itself. A
JavaScript installation is needed for the two historical hosts.

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/contents-book.mjs \
    "$out/$host" > "$out/$host.json"
done
diff -r "$out/wasm" "$out/native"
cargo build --locked --release -p postext-engine --no-default-features \
  --features pdf --example contents_publication
PATH='' target/release/examples/contents_publication "$out/rust" > "$out/rust.json"
```

These are completed exports from a retained four-page book. All
106 calls in a process must reproduce the same bytes. Discard
five warmups. The [WASM](baseline/contents-book-wasm.json) and
[addon](baseline/contents-book-native.json) samples were recorded
while the Rust release example compiled on the M4. The resulting
files match byte for byte between the two 1.x hosts. Both include
six row links in their EPUB and PDF files. The [Rust sample](baseline/contents-book-rust.json)
at `954c33f06` emits none, although the six source and target
page pairs in memory agree. Two entries in the second list
reuse IDs in the first. The fixed reading layer misorders the
first four rows. Compare ms p50/p95/p99 per export below.
The native fixed reader embeds positioned vector artwork. Its
larger compressed payload and the HTML output differ in scope
from those of the original host.

| Format | WASM | Node addon | Rust | Rust requests / bytes |
|---|---|---|---|---|
| HTML book | 0.2115/0.7508/1.3792 | 0.2325/0.3578/0.9468 | 0.4320/0.8175/0.9045 | 457 / 1029047 |
| HTML reflow | — | — | 0.0092/0.0093/0.0093 | 113 / 20712 |
| EPUB reflow | 0.7510/1.0680/1.1601 | 0.7239/1.0278/1.2225 | 0.0852/0.0870/0.1220 | 393 / 505411 |
| EPUB fixed | 1.1227/1.3790/1.5315 | 1.0927/1.2901/1.3783 | 2.5123/2.6385/2.8105 | 1223 / 2020100 |
| A-2u and UA-1 | 8.7343/10.4513/12.9948 | 8.7093/10.6110/11.8317 | 0.3010/0.3162/0.3312 | 976 / 3152078 |
| A-4 and UA-2 | 8.5313/9.4510/9.8387 | 8.6184/9.7796/10.4375 | 0.3114/0.3237/0.4507 | 986 / 3150252 |

## Navigation on the repeated contents book (#2494)

Use the [previous commands](#two-contents-lists-before-publication-links-2494).
The release example runs with an empty executable search path.
[These samples](results/contents-book-rust.json) retain the
five warmups and 101 equal outputs per format. The native
implementation now delivers six working links in each edition.
It creates a separate group for each directive. Time in ms and
allocation requests include the returned bytes.

| Format | p50/p95/p99 | Requests | Allocated bytes | File bytes |
|---|---|---:|---:|---:|
| HTML book | 0.3145/0.3198/0.3605 | 469 | 1030019 | 93347 |
| HTML reflow | 0.0081/0.0082/0.0082 | 125 | 21084 | 3784 |
| EPUB reflow | 0.0793/0.0815/0.0819 | 411 | 506972 | 3732 |
| EPUB fixed | 2.7230/2.9310/2.9780 | 1241 | 2021322 | 38852 |
| A-2u and UA-1 | 0.3275/0.4347/0.5537 | 1136 | 3211186 | 22453 |
| A-4 and UA-2 | 0.3203/0.3453/0.3814 | 1152 | 3209724 | 22655 |

The fixed EPUB has the highest cost and is slower than the
two original hosts in this control. The added links cost 160
more allocation requests in the UA-1 document and 166 in UA-2.
The median UA-1 duration rises by 0.0265 ms in these runs.
Timing includes neither opening nor page layout. See
[the file comparisons](CONFORMANCE.md#two-contents-directives-in-one-publication-2494).

## Contents queries before exposing destinations (#2494, #2450)

The protocol in `25a10f4c2` already emits typed page fragments.
For contents it identifies only the generic generated kind,
ordinal and unadorned strings. Keep the two 1.x directories from
[the contents controls](#table-of-contents-before-entry-layout-2494).
Recreate [the expected rows](baseline/composed/session-contents.ndjson)
and [these 18 timing series](baseline/composed/contents-queries.ndjson)
with the following commands from `rust`. Use the existing
IDML-enabled session build on each host and an empty output
directory. All three queries use the first page.

```sh
python3 -B migration/composed/session-records.py --contents "$cases" "$out/session-contents.ndjson"
cmp "$out/session-contents.ndjson" migration/baseline/composed/session-contents.ndjson
node migration/composed/contents-timing.mjs "$wasm" "$addon" "$out/times.ndjson" --baseline
```

Times include transfer and decoding through the public
`postext/session` API on Node 24.22.1. The standalone row
uses `fragment`. No placement work is timed. Each returned
shape must agree across the two runtimes. Volumes here are UTF-8
bytes after JSON re-encoding. Record ms p50/p95/p99 for the
20-row, two-column page after five warmups.

| Request | Bytes | WASM | Node addon |
|---|---:|---|---|
| Page | 22270 | 0.5053/0.6322/0.8884 | 0.3438/0.3697/0.4476 |
| First row | 1228 | 0.0235/0.0311/0.0334 | 0.0171/0.0174/0.0175 |
| First row with glyphs | 4616 | 0.0706/0.0812/0.1093 | 0.0500/0.0528/0.0727 |

## Querying a generated destination (#2494, #2450)

Repeat the [same test](#contents-queries-before-exposing-destinations-2494)
without `--baseline`. All [18 series](results/composed/contents-queries.ndjson)
contain 101 samples after five warmups. The 20-row first page
gives the following response sizes and latencies in ms.

| Request | Bytes | WASM p50/p95/p99 | Node addon p50/p95/p99 |
|---|---:|---|---|
| Page | 28066 | 0.6019/1.2626/1.3696 | 0.4086/0.5378/0.5943 |
| First row | 1508 | 0.0256/0.0344/0.0423 | 0.0187/0.0217/0.0247 |
| First row with glyphs | 4910 | 0.0690/0.0946/0.1338 | 0.0480/0.0534/0.0555 |

The entry adds 280 bytes in the selected row. The page carries
5,796 additional bytes, with a higher median on each runtime.
The native Rust API borrows the entry and destination directly.
Host applications can query a fragment independently and avoid
the larger page response during pointer movement.

## Alternating measures before bounded fitting (#2498)

From `rust` run these commands against the engine in `af27fea63`.
Use the release example and the session-enabled addon and WASM
builds from the [contents test](#contents-queries-before-exposing-destinations-2494).

```sh
out=$(mktemp -d)
cargo build --locked --release --no-default-features -p postext-engine --example linked_cost
python3 -B migration/composed/linked-cost.py "$out/cost.ndjson"
node migration/composed/linked-proof.mjs "$addon" "$out/node.ndjson"
node migration/composed/linked-proof.mjs "$wasm" "$out/wasm.ndjson"
```

The [projection](baseline/composed/linked-proof.ndjson) hashes
the inputs and every page reply with glyphs, convergence and
diagnostics. Use `--baseline` only with the exhaustive binary in
an empty directory. These are native-to-native controls. The 1.x
comparison is an independent test. Exercise 327 documents including
the earlier 135 inputs, repeated widths, differing widths, short
columns, split items, rich text, forced breaks, lists, boxes,
continuation notices, RTL runs and vertical pages.

The [cost driver](composed/linked-cost.py) starts each sample
with an empty PATH. Four independent lines per page fill two
84 px frames at 42 px leading. The frame widths are 510 and
either 510 or 280 px. A three-byte word at the middle of the
story changes without moving a line. Each child checks both
revisions, all row strings and source lengths, physical links
and the damage count. The first case deliberately reaches the
publication ceiling at 17 pages. All other runs explicitly
enable `UntilPageLimit`. Production policy stays fixed.

[Initial release measurements](baseline/composed/linked-cost.ndjson)
on the M4 had one-minute loads from 4.09 to 2.83. Times are ms
for fresh layout and a committed edit. For 101 independent
processes report p50/p95/p99. The remaining rows give the middle
observation with the sample count shown. Peak RSS covers all
stages including verification, in bytes. Requested bytes include
reallocations over the course of the edit.

| Pages | Widths | Samples | Layout | Edit | Edit measurements | Requested edit bytes | Peak RSS |
|---:|---|---:|---|---|---:|---:|---:|
| 17 | alternate, capped | 101 | 1.5264/1.5947/1.6185 | 1.1321/1.1992/1.2448 | 783 | 2660271 | 8568832 |
| 100 | equal | 101 | 1.8559/1.9013/1.9153 | 0.5031/0.5361/0.5881 | 1 | 1546882 | 10911744 |
| 100 | alternate | 101 | 25.0464/25.8687/26.3952 | 22.8091/23.6231/23.8148 | 20001 | 58784276 | 11730944 |
| 500 | equal | 7 | 9.3014 | 2.4815 | 1 | 7608692 | 21692416 |
| 500 | alternate | 7 | 592.1483 | 585.0806 | 500001 | 1484341086 | 25706496 |
| 1000 | equal | 5 | 18.6256 | 4.9937 | 1 | 15375281 | 35487744 |
| 1000 | alternate | 5 | 2339.7647 | 2335.1125 | 2000001 | 5965107675 | 43745280 |
| 5000 | equal | 1 | 96.8738 | 27.8139 | 1 | 87537435 | 149372928 |
| 5000 | alternate | 1 | 59332.3377 | 57336.7517 | 50000001 | 153710769829 | 182272000 |

In the last sample only one page changes. The edit remeasures
50 million otherwise untouched paragraphs over successive turns.
Both the number of measurements and the cumulative allocation
volume grow quadratically. The equal-measure edit already avoids
repeated shaping but still walks the publication.

## Linked fitting with a bounded prefix (#2498)

Repeat the preceding cost driver with `--full`. The [candidate
samples](baseline/composed/linked-window.ndjson) use 101 independent
processes per row on the M4 with one-minute loads from 4.20 to 4.47.
Times are p50/p95/p99 in ms. Page counts, font bytes, validation
and RSS scope are unchanged.

| Pages | Widths | Layout | Edit | Edit measurements | Requested edit bytes | Peak RSS |
|---:|---|---|---|---:|---:|---:|
| 17 | alternate, capped | 0.7822/0.8510/0.9115 | 0.3339/0.3659/0.4421 | 95 | 781562 | 8667136 |
| 100 | equal | 1.9679/2.0302/2.1252 | 0.5381/0.5731/0.6424 | 1 | 1546882 | 11091968 |
| 100 | alternate | 2.6485/2.7439/2.9056 | 1.2550/1.3476/1.4460 | 498 | 2957972 | 11616256 |
| 500 | equal | 9.5987/9.9079/10.1934 | 2.6556/2.9536/3.0262 | 1 | 7608692 | 21905408 |
| 500 | alternate | 13.0621/13.4047/13.9253 | 6.4091/6.6742/8.6142 | 2498 | 14899032 | 24559616 |
| 1000 | equal | 19.5256/20.0065/20.2438 | 5.3693/5.5938/5.6680 | 1 | 15375281 | 36044800 |
| 1000 | alternate | 26.5095/29.3193/33.5561 | 13.1192/13.8464/15.2210 | 4998 | 30120621 | 41385984 |
| 5000 | equal | 101.6637/106.2454/111.5832 | 29.8526/31.3370/35.8323 | 1 | 87537435 | 150716416 |
| 5000 | alternate | 135.9880/151.1633/158.2455 | 68.1325/74.9660/79.0623 | 24998 | 163435275 | 180191232 |

With two different measures and N extended pages, the measured
paragraph count for the edit fell from 2N² + 1 to 5N − 2. This
workload still traverses the publication for a one-page change.
Equal widths have unchanged allocation counts and slightly higher
observed medians. Keep that control. A single baseline sample at
5,000 pages cannot support a claim about a tail percentile or
a small timing difference. The upper end misses all three proposed
interactive thresholds despite the reduction in shaping.

## Linked edits before retaining the placed measure (#2499)

Use the [previous 101-sample series](baseline/composed/linked-window.ndjson)
for the first frame. From `rust` run the same `linked_cost` build
with this additional driver option against the engine in `7e4e6384d`.

```sh
python3 -B migration/composed/linked-cost.py "$out/receiver.ndjson" --full --receiver
```

The [receiver series](baseline/composed/linked-receiver.ndjson)
edits the first line in the second frame of the middle page.
One-minute loads ranged from 6.13 to 3.83 on the M4. All 909
commits use a publication pass. Each changes the text of one
line and invalidates one page. Report p50/p95/p99 in ms, 101
runs per row. The edit times exclude verification. The driver
keeps counts, bytes, full layout costs, peak RSS and raw samples.

| Pages | Equal measures | 510 → 280 px | Measurements at different widths | Bytes at different widths |
|---:|---|---|---:|---:|
| 17, capped | — | 0.3267/0.3545/0.3826 | 95 | 781546 |
| 100 | 0.5197/0.5763/0.5866 | 1.2048/1.2751/1.3475 | 498 | 2957962 |
| 500 | 2.4854/2.7029/2.8159 | 6.0794/6.4960/7.1396 | 2498 | 14899108 |
| 1000 | 5.2058/5.9178/7.4054 | 12.5538/13.6164/14.4110 | 4998 | 30120505 |
| 5000 | 28.4687/29.2845/29.6723 | 64.6845/66.3168/67.4763 | 24998 | 163435237 |

The capped input has 80 paragraphs and reaches the publication
limit with an overflowing frame. The remaining workloads lift
the cap explicitly and have no overset. The equal-measure edit
shapes just one paragraph but requests 87,537,397 bytes for
the largest case.

## Retained edits in both linked frames (#2499)

Use the preceding steps with `--full` twice, adding `--receiver`
on the second run. [First frame](baseline/composed/linked-head-local.ndjson)
and [receiver](baseline/composed/linked-receiver-local.ndjson)
each have 909 independent observations. Host, fonts, process boundary
and timing scope stay the same. One-minute loads at the start,
between runs and at the end were 4.02, 4.75 and 5.89. These are
unpaired machine loads. Each cell reports p50/p95/p99 in ms for
101 commits. The 17-page input intentionally fails the reuse check.

| Pages | Widths | First frame | Receiver | Measurements | Receiver bytes | Receiver process peak RSS |
|---:|---|---|---|---:|---:|---:|
| 17 | alternate, capped | 0.3329/0.3570/0.3800 | 0.3294/0.3627/0.3734 | 95 | 781714 | 8601600 |
| 100 | equal | 0.0237/0.0328/0.0576 | 0.0247/0.0370/0.0676 | 1 | 18197 | 10141696 |
| 100 | alternate | 0.0284/0.0360/0.0389 | 0.0293/0.0359/0.0492 | 3 | 23935 | 10387456 |
| 500 | equal | 0.0403/0.0526/0.0729 | 0.0419/0.0635/0.0682 | 1 | 20221 | 18219008 |
| 500 | alternate | 0.0446/0.0562/0.0945 | 0.0454/0.0582/0.0605 | 3 | 26185 | 19660800 |
| 1000 | equal | 0.0540/0.0786/0.0990 | 0.0544/0.0724/0.1004 | 1 | 19501 | 29179904 |
| 1000 | alternate | 0.0589/0.0984/0.1219 | 0.0551/0.0742/0.0873 | 3 | 25465 | 31997952 |
| 5000 | equal | 0.0582/0.0751/0.1127 | 0.0558/0.0713/0.0920 | 1 | 22165 | 114737152 |
| 5000 | alternate | 0.0615/0.0811/0.1159 | 0.0620/0.0740/0.1215 | 3 | 28371 | 129253376 |

For 5,000 alternating pages the receiver edit fell from 992,052
allocations to 235, with one replacement page in both cases. The
first composition adds five allocations and 552 requested bytes.
Its median rose from 130.0155 to 135.7061 ms in the receiver runs,
and from 135.9880 to 137.1413 ms in the first-frame runs. Keep
monitoring setup cost separately. The edit reuses 4,999 pages.
A `reusedParagraphs` count of zero means the paragraph cache for
other blocks was never consulted. Three measurements include the
new head and the old and new receiver probes. A single measure
needs only the new head.

The 4 ms hypothesis holds for these short edits. It does not cover
a changed break, a cascading reference, split content, a callout
with a marker, or the costs of rendering and bindings. The
overflow case still takes the publication path. The default ceiling
stays at 16 continuations.

## Frame exclusions before native line insets (#2500)

From the repository root use the original composed corpus directory
`$out` and release `composed_layout` executable `$probe`, following
the [frame comparison](CONFORMANCE.md#placed-frame-regression-set).

```sh
mask=$(mktemp -d)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$host" "$mask/$host" --exclusions
  (cd "$mask/$host" && shasum -a 256 inputs.ndjson expected.ndjson aliases.json)
done
cmp "$mask/wasm/expected.ndjson" "$mask/native/expected.ndjson"
python3 -B rust/migration/composed/layout.py "$mask/wasm" "$probe" \
  --exclusions --measure --capture "$mask/before" --report "$mask/issues-before"
```

The [76 controls](composed/exclusions.mjs) cover anchored boxes,
repeated grids, indents, style changes, both page axes, turns,
a receiving frame, multiple overlapping obstacles, a full-width
band, fractional row edges and SVGs with and without silhouettes.
Both host paths have the [same digests](baseline/composed/exclusions.sha256).
On `0dc04abcf` only 9 of 76 complete projections match, with
356 differences. Line breaks match on 122 of 197 frames. On a
left obstacle 134 px across, four rows still start at 72 px
in Rust. The host moves them to 206 px. Registered font bytes
agree. The mask changes the paragraph from six lines to seven.

After five warmups, 101 builds on an M4, in ms at p50/p95/p99.
One-minute loads were around 8.0 for the hosts and 7.0 for Rust.
[WASM](baseline/composed/exclusions-wasm.ndjson) and
[Node native](baseline/composed/exclusions-native.ndjson) include
the existing host builder. [Rust](baseline/composed/exclusions-rust.ndjson)
measures direct layout separately from opening, including median
allocation counts and cumulative requested bytes during composition.

| Input | Host with WASM | Host with addon | Native Rust | Allocations | Bytes |
|---|---|---|---|---:|---:|
| Unobstructed | 0.3653/0.5061/1.3862 | 0.3679/0.5098/1.2799 | 0.1319/0.1375/0.1498 | 925 | 229067 |
| Three boxes | 0.3304/0.4347/1.3140 | 0.3415/0.5115/1.3479 | 0.1333/0.1397/0.1763 | 957 | 233170 |
| Triangular picture | 0.3977/0.6049/1.8303 | 0.3857/0.5843/1.8333 | 0.1455/0.1490/0.1509 | 1071 | 303466 |

The last two Rust measurements omit the wrapping work. Compare
them with the correctly placed results only after checking the
breaks, source ranges, line geometry and frame heights.

## Picture fitting and forced segments before their native fixes

The first rectangle and silhouette implementation (2f1930e37) for #2500 passes
72 of 76 controls with the three restored host lines (#2501).
Two distinct defects are visible once those insets are in place.
For #2502, [56 image cases](composed/pictures.mjs) compare the
[frame and the inner resource independently](baseline/composed/pictures.sha256).
They cover a step between rungs, declared scaling limits, a disabled
ladder, growth, undersized boxes, 0.5 px boundaries, alignment, a
turned frame, padded captions, mixed stories, notes, crops, a small
bitmap and overlapping text. The `default` control uses the fixture's
default minimum of 0.3. The shipping default of 0.8 requires an
independent check. For #2479 and #2500, [72 controls](composed/obstructed.mjs)
vary authored forced breaks, the minimum available width, inline
styles, direction of adjustment, alignment, indent, tracking cap,
word length and emergency breaks. The two 1.x paths gave the
[same digests](baseline/composed/obstructed.sha256).

Use the established corpus `$out` and a release `composed_layout`
executable `$probe`. Use a fresh directory for each experiment.
The comparison exits 1 when layouts diverge. Inspect all three
reports before interpreting timings.

```sh
fit=$(mktemp -d)
for name in pictures obstructed
do
  mkdir "$fit/$name"
  for host in wasm native
  do
    POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
      "$out/$host" "$fit/$name/$host" --"$name"
    pin="$PWD/rust/migration/baseline/composed/$name.sha256"
    (cd "$fit/$name/$host" && shasum -a 256 -c "$pin")
  done
  python3 -B rust/migration/composed/layout.py "$fit/$name/wasm" "$probe" \
    --"$name" --measure --capture "$fit/$name/native-layout" --report "$fit/$name/layout.json"
done
python3 -B rust/migration/composed/objects.py "$out/wasm" "$fit/pictures/wasm" "$probe" \
  --pictures --capture "$fit/pictures/native-objects" --report "$fit/pictures/objects.json" --strict
```

At this checkpoint 8/56 picture layouts match (289 field
differences), and 9/56 inner resource projections match (151
differences). All 61 individual caption and note strings agree.
Their physical baselines agree only 9 times. The request to fit a
picture must include its fixed lettering. Without the final
adjustment 30/72 forced and emergency cases match (123 differences).

These first **loaded-machine** measurements preserve the cost before
each change. M4, five warm-ups then 101 builds per row. Wall time
in ms at p50/p95/p99. The one-minute system load was around 100 for
the picture hosts, 47 for the text hosts and 28 for native Rust.
Parallel video encoding and compilation distorted latency, especially
the upper percentiles. Use these samples for reproduction and the
allocation baseline. Do not infer a speedup from them. The native
columns exclude opening. The last two columns count allocation
requests and requested bytes during composition, using medians.

| Case | 1.x WASM | 1.x Node native | Rust before | Allocations | Bytes |
|---|---|---|---|---:|---:|
| Tall | 2.0764/36.4042/67.0298 | 1.9732/28.5415/64.8554 | 0.4743/1.8264/3.3927 | 1260 | 432040 |
| Short contour | 1.1315/23.7930/34.5182 | 1.3748/37.4651/41.2754 | 0.2543/5.5516/18.3362 | 1267 | 432730 |
| Inline | 1.3140/51.1530/80.7119 | 1.4601/41.2973/71.4233 | 0.2208/7.0130/15.6744 | 1383 | 536445 |
| Styled forced break | 1.3265/19.9397/45.4894 | 1.3490/17.9969/33.1151 | 0.4783/2.5380/5.1042 | 1313 | 400214 |
| Tightening disabled | 0.5207/21.2098/37.2353 | 1.1298/17.9275/26.8606 | 0.2763/4.0248/8.9774 | 1313 | 400214 |
| Full obstacle | 1.0993/13.5085/45.1802 | 1.0537/10.8813/46.5075 | 0.2072/8.4575/25.2250 | 1306 | 404745 |

Original [picture WASM](baseline/composed/pictures-wasm.ndjson),
[addon](baseline/composed/pictures-native.ndjson) and
[Rust](baseline/composed/pictures-rust.ndjson) runs.
Original [forced line WASM](baseline/composed/obstructed-wasm.ndjson),
[addon](baseline/composed/obstructed-native.ndjson) and
[Rust](baseline/composed/obstructed-rust.ndjson) runs.

## Labelled frames on the block axis before the change (#2503)

The [99 controls](composed/ribbons.mjs) contain 105 frames. Both
original hosts agree on the [input, font mapping and output
digests](baseline/composed/ribbons.sha256). In addition to the body
projection, the probe compares tab bounds and the spelling, inline
start, advance and baseline of every printed title and label.
These include local writing overrides, mirrored and vertical pages,
three repeated frames, a rotated frame, multiple title lines,
joined and inset tabs, and text scaling. Before the change
(`a4ba02efe` plus the measurement probe) Rust matches 37/99 complete
controls. There are 415 field differences. Tab rectangles match
46/105, label strings 105/105, label baselines 69/105 and title
baselines 76/105. Body line breaks alone match 103/105.

Run on the same M4 using 101 compositions after five warm-ups.
The [original WASM](baseline/composed/ribbons-wasm.ndjson) and
[addon](baseline/composed/ribbons-native.ndjson) ran during video
encoding. The [native measurements](baseline/composed/ribbons-rust.ndjson)
ran after that job ended. The table shows milliseconds at
p50/p95/p99 and median allocation requests and requested bytes.
Use this sample as a record of the starting point. Compare wall
time only in a paired rerun under similar load.

| Case | 1.x WASM | 1.x Node native | Rust before | Allocations | Bytes |
|---|---|---|---|---:|---:|
| Horizontal title and tab | 1.2761/23.9629/34.1068 | 1.3678/21.2657/41.0054 | 0.0965/0.1875/0.1981 | 778 | 188722 |
| Vertical title and tab | 3.9782/37.0703/46.2350 | 0.6530/23.2148/29.0362 | 0.1059/0.1077/0.1141 | 777 | 188690 |
| Three vertical cards | 1.4340/41.9622/61.1227 | 1.7160/27.7957/38.5223 | 0.1442/0.1518/0.1535 | 1616 | 307705 |

Use `$out` and `$probe` as in the picture tests. This run exits
with status 1 when any comparison differs.

```sh
ribbons=$(mktemp -d)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$host" "$ribbons/$host" --ribbons
  pin="$PWD/rust/migration/baseline/composed/ribbons.sha256"
  (cd "$ribbons/$host" && shasum -a 256 -c "$pin")
done
python3 -B rust/migration/composed/layout.py "$ribbons/wasm" "$probe" \
  --ribbons --measure --capture "$ribbons/native-layout" --report "$ribbons/layout.json"
```

## Fitted images and authored line endings after the change

The [paired replay](results/composed/picture-fit) ran after the
video encoders exited on the same M4. The one-minute load average
was still decaying from 39.70 to 36.68. Compare two release probes
in sequence against freshly checked WASM and addon results, 101
samples each, ms at p50/p95/p99. Allocation counts and cumulative
requests are medians. The [initial Rust image](results/composed/pictures-rust.ndjson),
[forced](results/composed/obstructed-rust.ndjson) and
[mask](results/composed/exclusions-rust.ndjson) results after the
change are also available. Original host samples are unchanged.

| Input | Rust at `2f1930e37` | Rust at `a4ba02efe` | Calls / bytes before | Calls / bytes after |
|---|---|---|---:|---:|
| Tall | 0.1889/0.1966/0.2005 | 0.1831/0.1980/0.1987 | 1260 / 432040 | 1261 / 432072 |
| Short contour | 0.1857/0.1968/0.1992 | 0.1731/0.1801/0.1844 | 1267 / 432730 | 1250 / 425737 |
| Inline | 0.2096/0.2168/0.2261 | 0.1932/0.2007/0.2048 | 1383 / 536445 | 1406 / 538485 |
| Styled forced break | 0.1903/0.2327/0.2718 | 1.0519/1.0950/1.1813 | 1313 / 400214 | 4969 / 1464888 |
| Tightening disabled | 0.1842/0.1934/0.1979 | 0.1912/0.1988/0.1998 | 1313 / 400214 | 1313 / 400222 |
| Full obstacle | 0.1641/0.1702/0.1743 | 0.1674/0.1757/0.1797 | 1306 / 404745 | 1287 / 404330 |

The styled paragraph now shortens the last segment correctly.
It also pays for repeated tracking trials. This case is **slower**
than the original hosts (0.4300 ms WASM, 0.3864 ms Node addon at
p50) and the incorrect native build. Tightening off remains close
to its earlier cost. Under #2446 measure the break candidates
before allocating glyphs for each one. Preserve the final breaks and
glyph positions as well as edited snapshots.

```sh
fit=$(mktemp -d)
for name in pictures obstructed
do
  python3 -B rust/migration/composed/paired.py "$name" "$fit/$name" \
    --hosts "$out" --before "$old_probe" --after "$probe"
  python3 -B rust/migration/composed/paired.py "$name" \
    "rust/migration/results/composed/picture-fit/$name"
done
```

The strict replay checks all 56 and 72 layout projections. Run the
[separate image body and text comparison](#picture-fitting-and-forced-segments-before-their-native-fixes)
too. See [coverage and limitations](CONFORMANCE.md#picture-destinations-and-story-exclusions-2500-2502-2479).

### Fitted headings, lists and mirrored starts

The [companion inputs](composed/ribbonfit.mjs) add 111 controls
with [independent pins](baseline/composed/ribbonfit.sha256). Repeat
the commands above in new directories using `--ribbonfit`. On the
original release probe 23/111 projections match with 751 field
differences. The two hosts give identical projections. Examples
include one to three title lines, ten fixed heights near the
0.5 px limit, growing and rotated slots, mirrored sides and local
direction overrides. In Japanese, a bracket after a vertical list
marker must leave the marker's width and gap intact.

These measurements use the same M4 after encoding ended, 101
samples each. [WASM](baseline/composed/ribbonfit-wasm.ndjson) and
[addon](baseline/composed/ribbonfit-native.ndjson) include the
1.x build. [Rust](baseline/composed/ribbonfit-rust.ndjson) reports
composition, p50/p95/p99 in ms, median requests and requested bytes.

| Case | 1.x WASM | 1.x Node native | Rust before | Allocations | Bytes |
|---|---|---|---:|---:|
| Horizontal 167 px | 0.3930/0.9244/1.4781 | 0.3948/0.9371/1.5084 | 0.0922/0.0986/0.1000 | 839 | 214129 |
| Multiple vertical lines | 0.3865/0.4527/0.6033 | 0.3498/0.3901/0.4105 | 0.1596/0.1673/0.1678 | 1203 | 338826 |
| Mirrored 187 px | 0.3500/0.6708/1.9227 | 0.3255/0.4065/1.7065 | 0.1331/0.1404/0.1416 | 1117 | 379611 |

### Fitted tabs and titles after the change

The [first paired run](results/composed/panel-fit/) and its
[repeat](results/composed/panel-repeat/) retain all 101 timings per
case on the same M4. Both verify the original pins and reproduce
37/99 and 23/111 before, 99/99 and 111/111 after. Run
`python3 -B rust/migration/composed/paired.py ribbons rust/migration/results/composed/panel-repeat/ribbons`.
Substitute `ribbonfit` in both positions for the second half.
Use `--hosts`, `--before` and `--after` with an empty output
directory to repeat with the 1.x host inputs and release probes
at `6295ed1fa` and `5323719ce`.

Below are the second run's p50/p95/p99 in ms, median allocation count
and requested bytes. The first run's horizontal label and title p50
went from 0.0811 to 0.1832 ms without extra allocation calls. The
repeat under a different system load did not reproduce that slowdown.
A separate release build was running during the repeat.

| Case | 1.x WASM | 1.x Node native | Rust before | Rust after | Requests / bytes before | Requests / bytes after |
|---|---|---|---|---|---:|---:|
| Horizontal title and tab | 0.3933/0.6495/1.2235 | 0.3962/0.6930/1.4514 | 0.0851/0.0922/0.1177 | 0.0835/0.0908/0.1218 | 778 / 188722 | 778 / 189106 |
| Vertical title and tab | 0.3826/0.8980/1.2301 | 0.3665/0.4998/1.9067 | 0.0840/0.0855/0.0883 | 0.0833/0.0853/0.0944 | 777 / 188690 | 777 / 189074 |
| Three vertical cards | 0.4154/0.7106/1.8678 | 0.4155/0.6299/2.0141 | 0.1315/0.1360/0.1669 | 0.1307/0.1382/0.1744 | 1616 / 307705 | 1616 / 309049 |
| Horizontal 167 px | 0.4065/0.9283/1.2265 | 0.3943/0.8889/1.4621 | 0.0944/0.1130/0.1445 | 0.1246/0.2066/0.3856 | 839 / 214129 | 1062 / 311699 |
| Multiple vertical lines | 0.3644/0.4824/0.5561 | 0.3604/0.4787/0.7027 | 0.1616/0.1896/0.2590 | 0.2546/0.2617/0.3001 | 1203 / 338826 | 1959 / 617114 |
| Mirrored 187 px | 0.3253/0.4435/1.7072 | 0.3248/0.4876/1.7231 | 0.1354/0.1488/0.2095 | 0.1335/0.1499/0.1896 | 1117 / 379611 | 1117 / 379995 |

Both runs show a repeatable cost for fitting the multiline title.
The selected scale can change its line count. Measuring that title
increases requests from 1,203 to 1,959. Keep those title lines and
the accepted scale in the regression set when reducing trial work.

## Reading fitted lettering through protocol 1 (#2503, #2450)

The release engine at `b9ed8e325` includes the corrected frame
geometry. The protocol 1 projection passes 156/210 original cases
on both hosts. Every reduced frame fails. The first three labels
start at 38.462, 38.462 and -250.154 px from the start edge in
the protocol, where the original layout places them at 25 px.
[The field extractor](composed/session-records.py) checks both
original captures against the pinned hashes before writing anything.
Create a new file, then compare it with the checked-in sample.
The [two-host check](composed/check-panels.mjs) reports the first
difference per case and fails if there is any difference.

```sh
python3 -B rust/migration/composed/session-records.py --panels \
  "$ribbons" "$ribbonfit" "$out/session-panels.ndjson"
cmp "$out/session-panels.ndjson" rust/migration/baseline/composed/session-panels.ndjson
node rust/migration/composed/check-panels.mjs "$wasm" "$addon"
node rust/migration/composed/panel-timing.mjs "$wasm" "$addon" "$out/pages.ndjson" --baseline
```

Use the reader-enabled release builds from the retained session
suite. On the M4, five warm-ups precede 101 reads of each kind.
[Original reply samples](baseline/composed/panel-session.ndjson)
include command encoding, transfer and decoding. Bytes refer to
the result re-encoded as compact JSON by the reader. Both hosts
must return identical replies. Times are p50/p95/p99 in ms.

| Case | Page bytes | WASM | Node native | Page with glyphs, bytes | WASM with glyphs | Node native with glyphs |
|---|---:|---|---|---:|---|---|
| Horizontal 167 px | 3689 | 0.0853/0.1504/0.1612 | 0.0410/0.0452/0.0645 | 16549 | 0.2874/0.3326/0.3667 | 0.1846/0.2281/0.2650 |
| Vertical multiline | 4056 | 0.0692/0.0763/0.0905 | 0.0491/0.0592/0.0707 | 24779 | 0.3636/0.4080/0.4943 | 0.2572/0.2665/0.3202 |
| Mirrored 187 px | 3807 | 0.0575/0.0631/0.1092 | 0.0411/0.0428/0.0440 | 16695 | 0.2635/0.3020/0.3735 | 0.1874/0.2000/0.2280 |

### Single-point queries after fitting

At `0dd456f91` repeat the above command for `panel-timing.mjs` with a
new output file and omit `--baseline`. All [18 samples](results/composed/panel-session.ndjson)
use the same M4 and procedure. Each gives p50/p95/p99 in ms over
101 measured reads. The lookup returns one title line address, its
bounding rectangle and the source of the complete title. There is
no page request inside the timed lookup. The columns count encoded
reply bytes as above. Totals vary with the printed fractions.

| Case | Query | Bytes | WASM | Node native |
|---|---|---:|---|---|
| Horizontal 167 px | Page | 3568 | 0.0651/0.1056/0.2311 | 0.0407/0.0474/0.0487 |
| | Page with glyphs | 16473 | 0.2643/0.2841/0.3266 | 0.1835/0.2090/0.2830 |
| | Title | 155 | 0.0064/0.0067/0.0078 | 0.0043/0.0052/0.0055 |
| Vertical multiline | Page | 4174 | 0.0700/0.1692/0.1788 | 0.0485/0.0541/0.0816 |
| | Page with glyphs | 25259 | 0.3642/0.4316/0.4608 | 0.2530/0.2760/0.3402 |
| | Title | 172 | 0.0060/0.0071/0.0077 | 0.0042/0.0052/0.0065 |
| Mirrored 187 px | Page | 3751 | 0.0569/0.0639/0.0841 | 0.0408/0.0421/0.0497 |
| | Page with glyphs | 16950 | 0.2646/0.3174/0.3304 | 0.1847/0.2002/0.2735 |
| | Title | 181 | 0.0061/0.0082/0.0160 | 0.0043/0.0057/0.0106 |

The reader-enabled WASM module grows from 12,236,160 to 12,243,376
bytes. The Node addon grows from 11,814,992 to 11,832,160 bytes.
The macOS shared library grows from 11,392,464 to 11,393,136 bytes.

## Paragraph initials before migration (#2504)

The [90 controls](composed/initials.mjs) include 77 printed initials
and 32 findings. Their original WASM and native addon inputs and
outputs agree byte for byte. There are no configuration warnings.
At `c5a50f9fd` all 90 documents open and converge. Six match the
full comparison. There are 1,745 field differences, including
absent initial metadata and associated body lines. The probe
checks source, word, hanging punctuation, sink, baseline, first
fragment and frame layout independently. Both frame and ordinary
flow cases are included. Keep the [digests](baseline/composed/initials.sha256)
unchanged.

Use the capture commands for [labelled frames](#labelled-frames-on-the-block-axis-before-the-change-2503)
with `initials` in place of `ribbons`, a new destination directory
`$initials` and the checked-in probe. The following A/B measurements
were made on the Apple M4 with 32 GiB. Values are p50/p95/p99 in ms
over 101 builds after five warm-ups. See [1.x WASM](baseline/composed/initials-wasm.ndjson),
[1.x addon](baseline/composed/initials-native.ndjson) and [Rust](baseline/composed/initials-rust.ndjson).
The two hosts perform the original layout work. The native engine
here has no initial and performs fewer operations.

| Input | 1.x WASM | 1.x Node native | Rust before | Allocations | Bytes |
|---|---|---|---|---:|---:|
| Three-line initial | 0.3495/0.8665/1.1125 | 0.3689/0.9482/1.2399 | 0.2305/0.3268/0.4093 | 965 | 265877 |
| Small caps on first line | 0.3114/0.4569/1.6420 | 0.3150/0.3944/0.5202 | 0.1443/0.1543/0.1545 | 965 | 265877 |
| Wider receiver | 0.3516/0.5152/0.7279 | 0.3292/0.4266/0.5181 | 0.1219/0.1264/0.1443 | 979 | 266452 |

The [edit probe](../crates/engine/examples/support/opening.rs)
alternates H and W, then sky and horizon on a fresh handle. It
compares every edited page and diagnostic with an independent clean
build outside the timer. The [full sample](baseline/composed/opening-edits.ndjson)
includes preview attempts and retained work counters. No preview
was available on these inputs. The table shows the time to commit
and median requested counts and sizes.

```sh
PATH='' "$probe" --aliases rust/migration/composed/bound-families.json \
  --opening-edits < "$initials/wasm/inputs.ndjson" > "$out/opening-edits.ndjson"
```

| Input | Initial edit | Requests / bytes | Body edit | Requests / bytes |
|---|---|---:|---|---:|
| Three-line initial | 0.0769/0.0830/0.1691 | 404 / 101073 | 0.0571/0.0583/0.0858 | 404 / 101311 |
| First line | 0.0459/0.0510/0.0513 | 404 / 101073 | 0.0422/0.0462/0.0487 | 404 / 101311 |
| Wider receiver | 0.0413/0.0447/0.0448 | 418 / 101648 | 0.0416/0.0473/0.0506 | 418 / 101886 |
| Ordinary flow | 0.0271/0.0327/0.0408 | 237 / 77372 | 0.0267/0.0270/0.0273 | 237 / 77504 |

## Paragraph openings at a page break before changing pagination (#2504)

The [80 flowing controls](composed/sinks.mjs) use eight page
heights around integer multiples of 42 CSS pixels. They include
a raised initial, a heading, inter-paragraph spacing, repeated
initials, a short paragraph, a first-line lead and two controls
without a drop cap. Use the same commands as [paragraph initials](#paragraph-initials-before-migration-2504)
with `sinks` for the collector, comparator and destination name.
The original [pinned hosts](baseline/composed/sinks.sha256) agreed
on 252 pages, 720 body lines, 144 initials and 52 notices with no
configuration warnings. The pre-initial engine at `57070680d`
opened all 80 and matched 32 page counts. That probe had no
separate body trace for these pages. An intermediate measurement
with the shaped letters, before changing the pagination kernel,
matches 54 page counts and 48 entire traces. The comparator
checks every body line, including continuations.

The table reports p50/p95/p99 in ms on the same M4 over 101
runs following five warm-ups. [Rust](baseline/composed/sinks-rust.ndjson)
still has no opening letter in this sample. Compare equivalent
results before drawing conclusions about [WASM](baseline/composed/sinks-wasm.ndjson)
and [Node native](baseline/composed/sinks-native.ndjson).

| Input | 1.x WASM | 1.x Node native | Rust before | Allocations | Bytes |
|---|---|---|---|---:|---:|
| 126 px, three lines | 0.4473/0.7086/1.5538 | 0.4151/0.5375/1.3074 | 0.1400/0.1576/0.1594 | 1147 | 320164 |
| 211 px, two raised | 0.3182/0.3748/1.4955 | 0.3025/0.3654/1.5393 | 0.1597/0.1730/0.1763 | 1281 | 375163 |
| 420 px, small caps | 0.4355/0.6464/1.6005 | 0.3869/0.5314/2.0807 | 0.1404/0.1560/0.1631 | 1090 | 312425 |

## Font coverage at a paragraph opening before policy selection (#2507)

The [56 controls](composed/symbols.mjs) keep EB Garamond and
Open Sans available under the same labels as the [opening controls](#paragraph-initials-before-migration-2504).
Seven settings cover each of eight inputs. These include vowel
points, mixed Hebrew and Latin, a joining pair, Cyrillic, Greek
and a leading number parsed as a list. The [original hashes](baseline/composed/symbols.sha256)
match for the two 1.x hosts. No configuration warnings occur.
The first native implementation with opening letters matches
46/56. Nine differences by document involve Hebrew letters missing
from the declared face. One concerns the family used for the text
of a numbered item within a named paragraph group.

Use the `initials` commands with `symbols` and a fresh destination.
On the Apple M4 with 32 GiB these samples use 101 full builds
after five warm-ups. Values are p50/p95/p99 in ms. The host
and native samples below were captured separately during other
work. They establish the budget of the earlier implementation.
The auto row also has different actual output. See [WASM](baseline/composed/symbols-wasm.ndjson),
[Node native](baseline/composed/symbols-native.ndjson) and [Rust](baseline/composed/symbols-rust.ndjson).

| Input | 1.x WASM | 1.x Node native | Rust before | Allocations | Bytes |
|---|---|---|---|---:|---:|
| Hebrew in EB Garamond alone | 0.6828/1.3983/1.6044 | 0.6702/1.4407/4.1718 | 0.1110/0.3346/0.3718 | 1025 | 405327 |
| Hebrew with Open Sans symbols | 0.6184/0.9958/2.7846 | 0.5912/1.7580/2.3643 | 0.1116/0.3285/0.3822 | 1025 | 405327 |
| Mixed with Open Sans symbols | 0.6106/1.6843/2.6760 | 0.5974/1.4698/2.4826 | 0.1160/0.2843/0.3320 | 1018 | 357973 |

## Initial letters and symbol fonts after migration (#2504, #2507)

[Raw measurements](results/composed/paragraph-initials) include all
101 recorded timings for each probe and both Rust allocation counts
and volumes. Replay the three sets with the [paired reader](composed/paired.py).
For fresh runs build the previous examples at `57070680d` for
`initials` and `sinks` and `7f04fcf8a` for `symbols`. The earlier
flowing probe did not project every body line. Compare page counts
for that baseline. Rebuild the current 1.x package before collecting
corrected data. The previous binary uses its own default font policy.
Use the same inputs for both binaries.

```sh
for suite in initials sinks symbols
do
  python3 -B rust/migration/composed/paired.py "$suite" \
    "rust/migration/results/composed/paragraph-initials/$suite"
done
python3 -B rust/migration/composed/paired.py initials "$fresh" \
  --hosts "$pinned" --before "$old" --after "$probe" --declared-fonts
```

Measurements on the Apple M4 with 32 GiB ran sequentially at a
one-minute load of 5.56 to 5.35. Times are p50/p95/p99 in ms for
full composition. Requests and bytes show Rust medians. These
short documents do not predict an entire book.

| Input | Current 1.x WASM | 1.x Node native | Rust before | Rust declared | Allocations before → after | Bytes before → after |
|---|---|---|---|---|---:|---:|
| Opening | .3961/.8471/1.4100 | .3897/1.1889/1.5376 | .1270/.1414/.1851 | .1276/.1374/.1678 | 965 → 1071 | 265877 → 323523 |
| First line in small caps | .3634/.6460/2.1400 | .3538/.5291/1.5164 | .1240/.1445/.1913 | .1663/.1995/.2464 | 965 → 1308 | 265877 → 389643 |
| Wider receiver | .3594/.4489/.5867 | .3623/.5286/.5578 | .1251/.1318/.1358 | .1335/.1372/.1472 | 979 → 1160 | 266452 → 353673 |
| 126 px pages | .4980/1.1057/1.8645 | .4607/1.0304/1.7225 | .1592/.2109/.2812 | .2087/.2369/.2536 | 1147 → 1737 | 320164 → 438257 |
| Two raised lines | .3468/.5733/1.7863 | .3416/.4602/1.6685 | .1757/.1919/.2258 | .2021/.2121/.2306 | 1281 → 1729 | 375163 → 400848 |
| 420 px with lead | .4703/.7209/2.1087 | .4202/.6380/2.0196 | .1546/.2349/.3933 | .3356/.3769/.7020 | 1090 → 2509 | 312425 → 638116 |
| Hebrew, absent glyph in declared font | .6420/1.3872/1.8487 | .6107/1.1632/1.8901 | .1075/.1182/.1578 | .0991/.1289/.1633 | 1025 → 993 | 405327 → 394484 |
| Hebrew, named symbol font | .5536/.7458/2.3657 | .5553/.6904/1.7387 | .1075/.1161/.1813 | .1075/.1130/.1367 | 1025 → 1030 | 405327 → 405411 |
| Mixed, named symbol font | .5563/.6960/2.4548 | .5613/.7578/2.0429 | .1139/.1391/.1590 | .1153/.1252/.1645 | 1018 → 1023 | 357973 → 358057 |

Compare the [two coverage policies](CONFORMANCE.md#font-declarations-and-paragraph-initials-2507-2504)
before interpreting timing differences. The earlier paragraph code
omitted the initial, its shaping and its first-line retry. The lead
case on 420 px pages more than doubled its median build cost.
Preserve the final breaks and sources when reducing temporary ink
in those first-line probes.

## Editing an initial before retaining the paragraph (#2508)

Build the `composed_layout` release example from `4b6d339e5`.
[Single-page runs](baseline/composed/initial-retention.ndjson) use
the same input and sample count as [the original experiment](#paragraph-initials-before-migration-2504).
Every preview declined. Native edit p50/p95/p99 in ms on the M4
follow. The original implementation now includes opening glyphs.

| Placement | H → W and back | sky → horizon and back | Requests, letter / word | Bytes, letter / word |
|---|---|---|---:|---:|
| Independent | .0437/.0460/.0464 | .1046/.1156/.1320 | 488 / 488 | 107583 / 107821 |
| Small capitals | .0757/.0829/.1640 | .0761/.0829/.0836 | 667 / 667 | 168637 / 168875 |
| Wider receiver | .0558/.0591/.0907 | .0570/.1205/.1951 | 576 / 576 | 137253 / 137491 |
| Flow | .0538/.0657/.1323 | .0524/.0547/.0676 | 314 / 314 | 84168 / 84300 |

The [long driver](composed/initial-cost.py) repeats the independent
frame, with a different opening letter and a different word outside
the middle page. A separate process for each length measures peak
RSS including the fresh comparison copies. Do not equate requests
with live memory. The final two fields of each work record count
shared and damaged pages. This is a fixed-page workload without
headings, links, notes, obstacles or varying measures.

```sh
python3 -B rust/migration/composed/initial-cost.py "$out/initials.ndjson" \
  --program "$probe" --input "$initials/wasm/inputs.ndjson"
python3 -B rust/migration/composed/initial-cost.py "$out/initials.ndjson"
```

The [allocation check](baseline/composed/initial-pages-smoke.ndjson)
uses `--smoke` for five warmups and two observations on a machine
with a load of 168–182. The two samples provide a work count, no
latency estimate. At 100 / 500 / 1,000 / 5,000 pages the initial
edit requested 20,189 / 99,609 / 198,893 / 993,038 allocations
and 3,998,056 / 19,274,092 / 38,309,239 / 193,006,253 bytes. Only
one page changed at each length. All the previews declined.

## Reading words with detached letters before publication changes (#2509, #2510)

Use [this book](initial-book.json) and the existing [publication
driver](contents-book.mjs). Both paths load the same bytes from
`Lora-Regular.ttf`. The hosts also log their generic serif and
monospace probes. Neither generic family is used as the named
body face. The expected opening text is taken from the manuscript.
The [checker](initial-check.py) follows the actual structure tree,
extracts PDF with Poppler and PyMuPDF, examines both EPUB editions
and compares the contents of the HTML main element. It normalizes
whitespace between words. It never removes whitespace inside words
or repairs a detached quotation mark. Run from `rust` with Node,
Python, PyMuPDF and `pdftotext` on the test machine.

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/contents-book.mjs \
    "$out/$host" --initials > "$out/$host.json"
  python3 -B migration/initial-check.py "$out/$host" > "$out/$host-check.json"
done
diff -r "$out/wasm" "$out/native"
cargo build --locked --release -p postext-engine --no-default-features \
  --features pdf --example contents_publication
PATH='' target/release/examples/contents_publication "$out/rust" --initials > "$out/rust.json"
python3 -B migration/initial-check.py "$out/rust" > "$out/rust-check.json"
```

For the structured [WASM](baseline/initial-book-wasm.json) and
[Node addon](baseline/initial-book-native.json) observations,
all 106 exports in each process are byte identical. The two
directories also agree. Each timed group excludes the first
five calls. This capture on the M4 overlaps video encoding and
compiler work at a load of 154–204. It records output size and
tail behavior under contention. Exclude these timings from a
speedup calculation on an idle machine.

| Export | WASM p50/p95/p99 (ms) | Addon p50/p95/p99 (ms) | Bytes |
|---|---|---|---:|
| Fixed HTML | 19.0754/109.9981/180.3028 | 7.3607/89.0393/129.9617 | 49509 |
| EPUB flow | 12.5673/82.1000/88.1915 | 4.6257/70.6898/101.7630 | 6212 |
| EPUB fixed | 48.1260/103.5842/135.3592 | 45.1168/141.9714/155.0196 | 8146 |
| PDF/UA-1 | 159.2705/280.4118/344.7279 | 166.1488/287.5522/325.8090 | 16652 |
| PDF/UA-2 | 148.1860/244.4964/259.0023 | 163.3437/262.2901/270.5456 | 15767 |

The [shared original report](baseline/initial-book-host-check.json)
has eight correct word spans per PDF profile. Raw Poppler output
contains all ten paragraphs. MuPDF gives only three intact paragraphs.
The link in all three web editions reads `iverside` and two paragraphs
lose a separator or change punctuation order. See [#2510](https://github.com/drnachio/postext/issues/2510).

The [native report](baseline/initial-book-rust-check.json) before
publication fixes has the same eight placed initials, including
the decomposed acute accent, two-letter opening and raised A.
Both reflowable editions preserve all ten paragraphs but omit
the eight treatments. The fixed copies separate seven words.
Both PDF profiles lack logical word spans and each extractor
returns three complete paragraphs, with different failures. Both
link rectangles are present.

## Middle-page editing under contention (#2508)

Repeat the [same driver](#editing-an-initial-before-retaining-the-paragraph-2508)
against `4b6d339e5` and `c7eb01234`. The [before](baseline/composed/initial-pages-stress.ndjson)
and [after](results/composed/initial-pages-stress.ndjson) reports
include every sample, both one-minute load readings per length,
work counters and peak process RSS. On the M4 with 32 GiB, video
encoding and other builds were active throughout, with load values
of 121–154 before and 178–218 after. Use the same input and build
settings when repeating this run. These distributions include
scheduler delays. They cannot establish a controlled speed ratio.

Each group has 101 forward or reverse edits, after five warmups.
The initial changes between H and W, the following word between
sky and horizon. Timing triples are p50/p95/p99 in milliseconds.
The right columns are the median allocation calls and requested
bytes during commit.

| Sheets | Edit | Previous | Retained | Requests before → after | Bytes before → after |
|---:|---|---|---|---:|---:|
| 100 | Letter | 11.8430/52.5955/84.5224 | .0595/.4224/3.4687 | 20189 → 337 | 3998056 → 78159 |
| 100 | Word | 7.7794/38.1248/41.5821 | .0898/.1527/.3688 | 20189 → 337 | 3998158 → 78261 |
| 500 | Letter | 68.9081/141.2395/168.7993 | .0563/2.0141/14.1334 | 99609 → 363 | 19274092 → 79839 |
| 500 | Word | 55.0917/116.4657/167.0527 | .0603/2.8946/10.2581 | 99609 → 363 | 19274194 → 79941 |
| 1000 | Letter | 83.5366/169.5812/229.5680 | .1090/6.1390/16.1446 | 198893 → 378 | 38309239 → 83874 |
| 1000 | Word | 107.2528/193.3525/257.8392 | .1084/.9400/7.6255 | 198893 → 378 | 38309341 → 83980 |
| 5000 | Letter | 827.8963/1425.6631/1441.0269 | .1050/5.8462/43.7381 | 993038 → 409 | 193006253 → 84363 |
| 5000 | Word | 1031.7721/1365.2075/1530.2116 | .0586/.4420/20.4810 | 993038 → 409 | 193006355 → 84465 |

The two longest trials retain 4,999 pages. Peak RSS including
the comparison copies fell from 792,854,528 to 700,661,760
bytes. All 808 measured updates were local. A preview of the
letter on 5,000 pages took .1659/3.1924/15.3144 ms and returned
the expected body and initial in all 101 cases. Some p99 commits
exceed even the 16 ms hypothesis.

The separate [short series](results/composed/opening-edits.ndjson)
includes 808 previews, up from zero. The two independent frames
retain their positions in all 404 commits. A wider receiver and
a short flowing paragraph with a reservation warning run the
publication pass for the other 404. See [the proof](CONFORMANCE.md#retaining-an-edited-initial-2508).
The short lead edit has a .0693 ms p50 and 46.0523 ms p99 in
this load regime. Keep the application scheduler and cancellation
in the interactive test matrix.

### Copying the first word on both 1.x hosts (#2510)

The first version of each fixture and its host-specific measurements
stay in `baseline`. Use the same command with `--check` on the new
output. Compare `ua1-book.pdf` and `ua2-book.pdf` with the respective
original using `cmp`. The files are byte identical in this run.

The [updated WASM](results/initial-book-wasm.json) and
[addon](results/initial-book-native.json) observations have the same
two pages, 33 lines and eight initials. Both hosts produce the same
five files. The [manuscript check](results/initial-book-host-check.json)
finds all ten paragraphs in fixed HTML and in both EPUBs, with one
complete `Riverside` link and a separator in `A small`. EPUBCheck 5.4.0
accepts both books without warnings. The two PDF read paths keep
their previous scores, ten paragraphs in Poppler and three in MuPDF.

| Export | WASM p50/p95/p99 (ms) | Addon p50/p95/p99 (ms) | Bytes |
|---|---|---|---:|
| Fixed HTML | 10.4809/96.9712/158.8447 | 9.1148/68.9080/95.3336 | 49587 |
| EPUB flow | 6.1409/72.0590/105.3808 | 3.7888/29.4227/68.3649 | 6224 |
| EPUB fixed | 35.8650/123.6838/182.7171 | 14.9782/66.2575/87.8230 | 8159 |
| PDF/UA-1 | 186.0426/290.3253/366.4060 | 124.9063/242.2270/250.9423 | 16652 |
| PDF/UA-2 | 180.8023/276.4700/314.0430 | 60.2270/136.3706/152.4066 | 15767 |

These 101-sample groups ran on the same busy M4 as the original.
The two byte-identical PDFs illustrate the timing variance. Make
no speed comparison between these runs.

To repeat the [browser check](initial-browser.mjs), preserve the
two original directories from `39c5d0585`. Build both JS packages
before each capture. Set `CHROME` to a local Chrome executable if
it is outside the platform's default location.

```sh
node migration/initial-browser.mjs "$original/wasm" "$out/wasm" "$out/native"
```

At both 1× and 2×, all four new full-page screenshots are identical
to their original at that scale. Of 966 visible character rectangles,
961 match exactly. In `«Inside` the browser rounds the offsets or
widths of the five letters `nside` by up to 1/64 CSS px after the new
absolute element splits the text node. The [trace](results/initial-browser.ndjson)
keeps the count and maximum at each scale. The check rejects a change
to any other character or line, a larger displacement, a lost link
or any change to the PNG. The original book still exposes `iverside`.

### Original in-process timings for ADR 128 (#2509)

The release build from `7e6a50ba4` of the engine, measured via
the driver from `39c5d0585` with an empty executable search path,
reproduces the [original reader results](baseline/initial-book-rust-check.json)
exactly. The [101-call groups](baseline/initial-book-rust.json)
on this M4 overlapped video work and the debug test build. The
allocator counts requests and cumulative requested bytes during
one export. Repeated outputs of the same kind always agreed.

| Output | p50/p95/p99 (ms) | Allocations | Requested bytes | File bytes |
|---|---|---:|---:|---:|
| Fixed HTML | 0.4260/0.9464/2.4259 | 394 | 1563576 | 143504 |
| Reflowable HTML | 0.0172/0.0175/0.0175 | 85 | 19415 | 3561 |
| EPUB flow | 0.0744/0.1906/0.2014 | 338 | 500845 | 3583 |
| EPUB fixed | 3.9951/5.2723/6.7426 | 854 | 2039545 | 31502 |
| PDF/UA-1 | 0.9213/2.2351/5.1220 | 765 | 2443858 | 21423 |
| PDF/UA-2 | 0.7624/1.5755/1.9296 | 769 | 2440092 | 20700 |

## Middle-page editing after the machine settled (#2508)

Repeat the [same two captures](#middle-page-editing-under-contention-2508)
with the same release executables, fonts and work checks. The M4
finished the video workload. The one-minute load observations were
7.00–5.45 [before](baseline/composed/initial-pages-quiet.ndjson)
and 4.74–4.52 [after](results/composed/initial-pages-quiet.ndjson).
The measurements include the entire commit, after five warmups.
Each cell gives p50/p95/p99 in milliseconds over 101 edits.

| Sheets | H ↔ W before | H ↔ W retained | sky ↔ horizon before | sky ↔ horizon retained |
|---:|---|---|---|---|
| 100 | 1.0320/1.0808/1.3494 | .0345/.0361/.0407 | 1.0268/1.0782/1.1750 | .0342/.0377/.0432 |
| 500 | 5.8181/6.3846/6.5305 | .0350/.0361/.0425 | 5.8818/6.1080/6.1501 | .0349/.0366/.0393 |
| 1,000 | 12.9875/13.3369/13.7107 | .0342/.0365/.0477 | 12.9412/13.4363/13.6021 | .0333/.0353/.0355 |
| 5,000 | 68.3584/69.4402/70.3816 | .0348/.0410/.0442 | 68.1985/70.1213/72.1025 | .0354/.0420/.0455 |

All 808 updated revisions retain every unrelated sheet and match
the corresponding complete composition. The allocation counts and
bytes reproduce the previous series. On 5,000 pages the effective
letter preview takes .0504/.0602/.0734 ms. The earlier prompt
return delivered no preview. Peak process RSS for this workload
with verification is 802,471,936 bytes before and 720,224,256 bytes
after. The measured edits support the sub-4 ms hypothesis for a
short, independent frame on this hardware. A flowing receiver or
a change of sink needs its own evidence.

## Publishing a detached initial in Rust (#2509)

The [before](baseline/initial-book-rust-quiet.json) and
[after](results/initial-book-rust-quiet.json) binaries repeat the
[original example](#reading-words-with-detached-letters-before-publication-changes-2509-2510)
on the M4 after video encoding. One-minute load was 4.32 and 3.43.
The three times per cell are p50/p95/p99 in milliseconds, 101
exports per output after five warmups. Each group consumes a
previously composed book. Allocation and output columns always
list the original first.

| Output | Original | With initial | Allocations | Requested bytes | File bytes |
|---|---|---|---:|---:|---:|
| Fixed HTML | .3851/.4030/.4056 | .3790/.4098/.4135 | 394 → 397 | 1563576 → 1563704 | 143504 → 143637 |
| Reflowable HTML | .0070/.0089/.0100 | .0105/.0106/.0107 | 85 → 112 | 19415 → 25023 | 3561 → 5161 |
| EPUB flow | .0664/.0731/.0751 | .0803/.0827/.0860 | 338 → 366 | 500845 → 510663 | 3583 → 3901 |
| EPUB fixed | 2.3005/2.3320/2.3850 | 2.2430/2.3131/2.3739 | 854 → 858 | 2039545 → 2049068 | 31502 → 31540 |
| PDF/UA-1 | .5604/.5818/.6648 | .5903/.6463/.7121 | 765 → 996 | 2443858 → 3351834 | 21423 → 23974 |
| PDF/UA-2 | .5460/.5575/.5628 | .6020/.6125/.6178 | 769 → 1000 | 2440092 → 3348004 | 20700 → 23340 |

The PDFs include two additional sparse ToUnicode streams pointing
to the existing CIDFont. The 907,976 extra requested bytes per
PDF/UA-1 export warrant a longer test of scratch space reuse
([#2511](https://github.com/drnachio/postext/issues/2511)).

## Independent PDF streams before workspace reuse (#2511)

[Original observations](baseline/pdf-streams.ndjson) from `87f357fdf`,
Apple M4, 32 GiB, Rust 1.99 release. Each row has its own process with
an empty PATH. It composes a book from memory, holds one reference PDF,
warms the writer five times in total and measures 101 exports of that
snapshot. A station paragraph with a detached initial precedes a table,
link, styled text or shared vector picture on each forced page. No
layout or export warnings. Process load was 1.91–1.94. The recorder
checks the entire file after every measurement.

| Pages | p50/p95/p99 ms | Requests | Requested bytes | Peak process RSS bytes | Flate streams | PDF bytes |
|---:|---|---:|---:|---:|---:|---:|
| 100 | 9.3127/9.6994/9.8402 | 14418 | 50700597 | 17596416 | 112 | 298247 |
| 500 | 45.6563/47.8671/49.5725 | 66904 | 233259662 | 39518208 | 512 | 1394883 |
| 1000 | 90.1561/93.9839/96.4026 | 132468 | 461048951 | 65191936 | 1012 | 2764704 |
| 5000 | 449.1928/460.4377/464.5140 | 656970 | 2274394130 | 1125498880 | 5012 | 13895708 |

Requests and volume are medians per export, including temporary
allocations. Peak RSS from `wait4` includes composition, reference
output and all 106 exports. The jump in peak residency at 5,000
pages merits a separate check across process lifetimes.

Run from `rust/`, using Python with PyMuPDF on Unix for independent
checks. Use fresh directories, one per build. With `--before ../old`
the verifier requires byte equality with every original file. Each
Flate stream must decode in isolation with no trailing data and yield
the same contents through both Python zlib and MuPDF. The verifier
also checks the station text at the beginning, middle and end.

```sh
cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf,raster --example pdf_stream_cost
python3 migration/pdf-streams.py ../old --program target/release/examples/pdf_stream_cost
python3 migration/pdf-streams.py migration/baseline/pdf-streams.ndjson
```

## Reading detached initials before the session projection (#2450, #2504)

The [session controls](baseline/composed/session-openings.ndjson)
cover 226 cases, 396 pages, 262 initials and 91 notices. Extract them
with `composed/session-records.py --openings` and the corrected
`initials`, corrected `sinks` and original `symbols` captures, in that
order. Both 1.x hosts must reproduce the existing digests, including
the two explicit reversals for #2505 and #2506. From the repository
root, `node rust/migration/composed/check-openings.mjs module.wasm addon.node`
checks retained sessions with the CLI fonts. On `87f357fdf` both
hosts pass only 29/226. An initial or hanging line is labelled
`other` and the page cannot communicate an opening or its notice.

[Session timings](baseline/composed/opening-session.ndjson) use the
same M4 and release builds. Run `node rust/migration/composed/opening-timing.mjs module.wasm addon.node new.ndjson --baseline`
with the original libraries. Five warmups and 101 measured calls
include request and reply conversion. JSON byte sizes exclude the
transport envelope. Preview replaces H with W. Its original reply
omits the new initial. These are p50/p95/p99 in milliseconds for the
default opening. The trace also includes hanging punctuation and a
styled lead.

| Query | Bytes | Node with WASM | Node with addon |
|---|---:|---|---|
| Page | 4068 | .0812/.0987/.1460 | .0553/.0585/.0781 |
| With glyphs | 34060 | .5363/.5926/.6622 | .3872/.4563/.5330 |
| Preview | 841 | .0863/.2177/.2640 | .0387/.0392/.0418 |

## Independent PDF streams with writer-owned storage (#2511)

[New observations](results/pdf-streams.ndjson) follow the
[same measurement](#independent-pdf-streams-before-workspace-reuse-2511)
with `--before`. One-minute load was 4.50–2.72. All 424 exports
matched their original bytes. Python zlib and MuPDF agreed on all
6,648 independent streams across the four files.

| Pages | p50/p95/p99 ms | Requests | Requested bytes | Peak process RSS bytes |
|---:|---|---:|---:|---:|
| 100 | 9.2850/9.6610/9.7567 | 13860 | 6442738 | 17743872 |
| 500 | 45.0388/45.7144/53.2022 | 64346 | 29444333 | 39092224 |
| 1000 | 89.0833/94.7798/99.0605 | 127410 | 57787356 | 65175552 |
| 5000 | 441.9495/454.9566/457.1820 | 631912 | 275505898 | 1132052480 |

At 5,000 pages cumulative requested bytes fell 87.9%. Wall time
changed much less, with higher p99 at 500 and 1,000 pages. Peak
residency on the longest run increased 6,553,600 bytes. Track live
allocations and process residency separately in
[#2512](https://github.com/drnachio/postext/issues/2512).

## Exclusions after a frame handoff before receiver measurement (#2513)

The [threadwrap controls](composed/threadwrap.mjs) include 108 stories,
181 pages and 506 frames with 2,215 lines. Repeat the composed
projection recipe using `--threadwrap`. The two 1.x backends reproduce
[the same hashes](baseline/composed/threadwrap.sha256). Of 108
converged native jobs only 23 match all fields. 340/506 frames
match breaks. On `end-second` the receiver starts at x=606 px in
native output and x=764 px in the reference. The 146 px object and
12 px clearance apply only to the receiver.

Apple M4, five warmups then 101 builds with Node 24, or 101 release
compositions of an already opened document. One-minute host load
was about 11. p50/p95/p99 in ms, with median native requests and
cumulative requested bytes. The raw series preserve each run.

| Case | [1.x WASM](baseline/composed/threadwrap-wasm.ndjson) | [1.x N-API](baseline/composed/threadwrap-native.ndjson) | [Rust](baseline/composed/threadwrap-rust.ndjson) | Requests | Bytes |
|---|---|---|---|---:|---:|
| end-second | .7440/6.6981/9.6174 | .7883/2.3355/3.6059 | .3485/.3916/.4555 | 1894 | 439193 |
| end-three-both | 1.1845/4.7855/7.3143 | .7690/1.5868/3.0720 | .4804/.5487/.6018 | 2902 | 809815 |
| repeat-marks | 7.3262/14.9452/20.7563 | 6.0537/12.1245/14.7298 | .5783/.7860/1.2363 | 3094 | 829600 |
| template-border | 2.3183/4.5131/5.1744 | 2.5872/4.4433/6.7332 | .4533/.7574/.8541 | 2507 | 727784 |

## Live memory before PDF output reuse (#2512)

The mixed [station books](#independent-pdf-streams-before-workspace-reuse-2511)
have a separate live-heap probe. Keep the two recorders independent.
They share the same book, faces, release settings and original PDF
bytes. Run in `rust/`, using `--before ../old` from the original run.

```sh
cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf,raster --example pdf_stream_live
for n in 1 101; do
  python3 migration/pdf-streams.py "../live-$n" --before ../old --rounds "$n" \
    --program target/release/examples/pdf_stream_live
done
```

Apple M4, 32 GiB, empty PATH. [Two exports](baseline/pdf-live-1.ndjson)
and [106 exports](baseline/pdf-live-101.ndjson) run as separate
processes per size. Each process holds its first export for byte
comparisons. The longer run includes four more warmups. Each sample
lists live requested bytes before another export, its high water mark,
live bytes with the result, live bytes after dropping it and output
capacity. The system RSS measurement is independent. All values below
are bytes. Live columns refer to the longer run.

| Pages | Book | Peak live | Output capacity | Peak RSS, two | Peak RSS, 106 |
|---:|---:|---:|---:|---:|---:|
| 100 | 6838008 | 8213646 | 307456 | 17383424 | 18317312 |
| 500 | 20834394 | 26990044 | 2459648 | 40304640 | 41533440 |
| 1000 | 38328680 | 50204186 | 4921344 | 66387968 | 67518464 |
| 5000 | 178754270 | 229199598 | 19685376 | 275562496 | 1135591424 |

After each repeat the live count returns to its starting value.
After dropping the reference, about 17 KB of first-use allocations
remain above the pre-export level across all sizes. The 5,000-page
RSS jump warrants testing explicit reuse of output storage. The
counters alone cannot attribute the difference to a particular
allocator or platform policy.

## Reading detached initials through session queries (#2504, #2450)

[After](results/composed/opening-session.ndjson) and
[before](baseline/composed/opening-session.ndjson) use the
[same measurement](#reading-detached-initials-before-the-session-projection-2450-2504).
Omit `--baseline` for the new session binaries. Each method includes
JSON transfer and decoding. Default paragraph, 101 observed calls
after five warmups, p50/p95/p99 in milliseconds on the M4.

| Query | Bytes | Node with WASM | Node with addon |
|---|---:|---|---|
| Page | 4348 | .1076/.1405/.1860 | .0623/.1081/.2102 |
| With glyphs | 34340 | .5503/.6305/.6393 | .3990/.4664/.5628 |
| Preview | 1191 | .0907/.0968/.1192 | .0432/.0462/.0480 |
| Opening | 267 | .0074/.0088/.0137 | .0054/.0065/.0070 |

The full page grew by 280 bytes and the edit preview by 350 bytes
when the predicted letter was added. Page medians rose on both
hosts. The targeted call never projects glyphs. It returns line
indices so a consumer can fetch the desired line separately.

## Repeated proofs with caller-owned PDF storage (#2512)

On the M4, use `--reuse` with both `pdf_stream_live` and
`pdf_stream_cost` in the [same commands](#live-memory-before-pdf-output-reuse-2512).
Both writers use the same Rust encoder. The first export owns its own
file for comparison. Every subsequent export receives the same vector.
All output bytes match `87f357fdf`. The 16 PDF API tests also cover
simultaneous jobs, replacing a longer file with a shorter one, enforcing
limits below capacity and cancellation even after the last page.

| Pages | [p50/p95/p99 ms](results/pdf-buffer.ndjson) | Requests | Requested bytes | Peak RSS bytes, timed |
|---:|---|---:|---:|---:|
| 100 | 9.3830/10.1416/10.3170 | 13848 | 5830088 | 17055744 |
| 500 | 45.1472/45.8471/46.6883 | 64331 | 24527299 | 39469056 |
| 1000 | 89.4037/90.4667/92.6840 | 127394 | 47946930 | 65159168 |
| 5000 | 443.1234/463.1485/472.8388 | 631894 | 236137408 | 274530304 |

Five warmups, 101 observed exports, load 3.76–2.53. At 5,000
pages this removes 18 allocation requests and 39,368,490 requested
bytes compared with [fresh storage](#independent-pdf-streams-with-writer-owned-storage-2511).
Median time increased from 441.9495 to 443.1234 ms and p99 from
457.1820 to 472.8388 ms. This option addresses memory pressure.

| Pages | Output capacity | Peak live | [Peak RSS, two](results/pdf-live-1.ndjson) | [Peak RSS, 106](results/pdf-live-101.ndjson) |
|---:|---:|---:|---:|---:|
| 100 | 307456 | 8213670 | 16809984 | 17137664 |
| 500 | 2459648 | 27371382 | 39190528 | 39567360 |
| 1000 | 4921344 | 50905064 | 64913408 | 64913408 |
| 5000 | 19685376 | 230802132 | 268599296 | 271106048 |

The independent live counter finds an increase of one output capacity
on the first refill and no growth on the next 104 exports per size.
In the long 5,000-page run the caller keeps 19,685,376 bytes between
requests. Peak live bytes increased by 1,602,534. Peak RSS fell from
1,135,591,424 to 271,106,048 bytes. Treat these residency figures as a
result for this process and allocator. See [SDK usage](../crates/engine/README.md#exporting-pdf-from-a-retained-revision).

## Linked receiver exclusions after measurement (#2513)

The [paired series](results/composed/receiver-wrap/threadwrap)
replays all 108 cases before timing four of them. Run
`python3 -B migration/composed/paired.py threadwrap migration/results/composed/receiver-wrap/threadwrap`
from `rust` to summarize. For a new run give a fresh destination
and the flags `--hosts`, `--before` and `--after` as above. The
first two columns are end-to-end 1.x builds with the Rust kernel
on Node 24. The Rust columns measure composition of an open book
from the same inputs, before and after the change. Apple M4, host
load 7.2 to 6.8, 101 samples after five warmups. p50/p95/p99 in ms.

| Case | 1.x WASM | 1.x addon | Native before | Native after | Requests before → after | Cumulative bytes before → after |
|---|---|---|---|---|---|---|
| end-second | .7218/1.3113/1.7104 | .7313/1.3148/1.8864 | .3568/.4286/.4627 | .3760/.3856/.4026 | 1894 → 2059 | 439193 → 543463 |
| end-three-both | .7335/.8818/2.1686 | .7221/.8860/2.2633 | .4794/.5359/.5653 | .5225/.5623/.5985 | 2902 → 3127 | 809815 → 879932 |
| repeat-marks | 5.2345/6.4698/7.0060 | 5.1411/6.3726/6.4666 | .5356/.6018/.7005 | .5692/.6074/.6524 | 3094 → 3398 | 829600 → 986313 |
| template-border | 2.0702/2.5851/3.2435 | 1.9734/2.8557/4.3706 | .4287/.4373/.4868 | .4725/.5075/.5408 | 2507 → 2717 | 727784 → 808758 |

The extra measures cost 19–44 µs at p50 on this host. A masked
handoff can restore a uniform paragraph, then wrap it again in the
receiving band. It is worth measuring reuse of those two products
separately. Keep the unmasked window of #2498. The earlier capture
[after the change](results/composed/threadwrap-rust.ndjson) and the
[original series](baseline/composed/threadwrap-rust.ndjson) remain
available independently.

## When a frame receives part of a paragraph (#2514)

Before the repair the [72 split stories](composed/splitwrap.mjs)
produce 121 pages, 331 frames and 1,300 lines on both 1.x hosts.
68/72 match the Rust projection, with 23 differences. The [independent
check](composed/receivers.py) detects 207 line boxes intersecting an
obstacle in 63 stories, 267 counting the configured gap. The
[previous 108 stories](composed/threadwrap.mjs) add 42 and 51 in 18
stories. The [original split](baseline/composed/splitwrap-receivers.zlib)
and [linked](baseline/composed/threadwrap-receivers.zlib) host outputs
are losslessly compressed. The checker verifies each expanded stream
against the original `.sha256` and validates words and source order.
Use the composed recipe with `--splitwrap` or `--threadwrap`, then
`python3 -B migration/composed/receivers.py splitwrap "$dir/wasm"`
from `rust`. Use `--clean` to turn contact with a mask into an error.

Apple M4, five warmups then 101 trials, Node 24 and release Rust.
The host columns include building the document. Native measures
composition of the same opened input. p50/p95/p99 in ms, followed
by median allocation requests and cumulative requested bytes.

| Case | [1.x WASM](baseline/composed/splitwrap-wasm.ndjson) | [1.x N-API](baseline/composed/splitwrap-native.ndjson) | [Native](baseline/composed/splitwrap-rust.ndjson) | Requests | Bytes |
|---|---|---|---|---:|---:|
| end-plain | .6739/1.3260/1.9992 | .7095/1.4905/2.0926 | .3507/.3762/.4171 | 1806 | 493275 |
| end-hard | .6960/.9267/1.1810 | .6690/.7810/.9241 | .3544/.3868/.4458 | 1834 | 431521 |
| repeat-three | 3.8925/5.8601/6.5730 | 3.5161/4.9327/5.7171 | .5880/1.0111/2.7140 | 3587 | 1158771 |
| template-marks | 2.0059/2.9111/3.8904 | 1.9352/2.6651/5.0390 | .4366/.4983/.8275 | 2361 | 711689 |

## Exclusion at an interior paragraph cut (#2514)

[Split paragraphs](results/composed/split-receiver/splitwrap) and
[mixed handoffs](results/composed/split-receiver/threadwrap) include
each sample. Pass either subdirectory and its suite name to `paired.py`
as for #2513. The four split cases require new line breaks. The last
two are controls. Node 24, Apple M4, load 6.02 to 5.94, five warmups
then 101 trials. Both current host columns include the 1.x document
builder. Native columns measure only composition, before and after the
correction, on an already opened document. p50/p95/p99 in ms, followed
by medians for allocations. The before timings include incorrect output.

| Case | 1.x WASM | 1.x addon | Native before | Native after | Requests | Cumulative bytes |
|---|---|---|---|---|---|---|
| end-plain | .6619/1.0657/1.8379 | .6650/1.3362/1.7932 | .3504/.3659/.4219 | .4200/.4338/.5425 | 1806 → 2236 | 493275 → 729076 |
| end-hard | .4429/.5358/.6500 | .6675/.7512/.8274 | .3536/.3593/.3833 | .4130/.4428/.4853 | 1834 → 2292 | 431521 → 621409 |
| repeat-three | 8.0899/9.5392/12.2198 | 7.0206/9.9570/13.0126 | .5845/.6352/.6841 | .7852/.8179/.8778 | 3587 → 5017 | 1158771 → 1622038 |
| template-marks | 2.7900/3.9333/4.6885 | 2.6682/3.5339/5.3563 | .4337/.4431/.4630 | .4994/.5144/.5401 | 2361 → 2857 | 711689 → 977550 |
| end-second | .6971/1.2370/1.7535 | .6895/1.2498/1.6806 | .3779/.4363/.5916 | .3748/.4153/.4756 | 2059 → 2059 | 543463 → 543463 |
| template-border | 2.0390/3.1507/3.3329 | 2.0282/3.0862/4.7318 | .4662/.4762/.4990 | .4688/.4819/.5144 | 2717 → 2717 | 808758 → 808758 |

The repeated triple has the largest additional cost. Each new
receiver may probe its own setting before it knows which word starts
the suffix. 1.x can also probe a forced cut a second time before
applying the mask. Keep an unmasked control and the complete word
check when eliminating redundant work. A build timing here does
not measure local edit latency.

## Local editorial styles and the end of a story before #2515

The [journal](composed/journal.mjs) isolates 38 settings per
language from the English, Spanish and German threaded magazines,
including three distinct uses of the same words. Each 1.x host
receives the original page resolution and an identical face mapping.
59/114 Rust projections match and 146 field checks fail. In the
Spanish quote, four lines replace three. Some headings have the
correct ink yet a different final blank. The [terminal controls](composed/storyend.mjs)
have 60 stories, 86 pages, 198 frames and 396 lines. 26/60 match.
All 34 differences are in the frame's final manuscript position.
Both 1.x hosts agree on each set. None have configuration warnings.

Run the paired recipe using `--journal` or `--storyend` for
`bound.mjs` and `layout.py`. Apple M4 with Node 24, release Rust,
five warmups then 101 trials. The 1.x columns include building
the document and the native column measures composition of an open
document. p50/p95/p99 in ms, followed by median requests and bytes.

| Journal | [1.x WASM](baseline/composed/journal-wasm.ndjson) | [1.x addon](baseline/composed/journal-native.ndjson) | [Rust](baseline/composed/journal-rust.ndjson) | Requests | Bytes |
|---|---|---|---|---:|---:|
| en-title | .5842/1.0598/1.2985 | .3713/1.0444/1.2464 | .0352/.0413/.0640 | 551 | 81381 |
| es-quoted | .6046/.8423/1.1328 | .3526/.4395/.4846 | .1210/.1265/.1295 | 1089 | 180938 |
| es-combined | .6043/.6874/.8130 | .3398/.4670/.6567 | .3870/.4466/.5065 | 2168 | 419831 |
| de-tail | .5495/.6402/.9894 | .3039/.3426/.4064 | .3613/.4123/.4308 | 1965 | 384417 |

| Story end | [1.x WASM](baseline/composed/storyend-wasm.ndjson) | [1.x addon](baseline/composed/storyend-native.ndjson) | [Rust](baseline/composed/storyend-rust.ndjson) | Requests | Bytes |
|---|---|---|---|---:|---:|
| single-one | .4359/1.4680/3.3316 | .5279/1.7267/2.7835 | .0418/.0490/.1012 | 664 | 136341 |
| chain-head | .3767/1.6200/2.4983 | .3748/1.1138/1.8692 | .0373/.0394/.0534 | 571 | 124175 |
| repeat-last | .4841/1.5414/2.2539 | .4280/.9487/1.9131 | .0654/.1848/.2259 | 935 | 182499 |
| template-empty-next | 1.0386/3.5277/3.9898 | .8697/2.9220/3.7530 | .1264/.3440/1.0082 | 807 | 169200 |

## Space below a short column before #2517

[Controls](composed/snakes.mjs) from #2516 include two to four
columns, 1–21 numbered lines, paragraph mixtures, a 59-line article,
a three-page route by attribute, a change of width, padding, markers
and minimums. A chain on a single page keeps its one-column measure.
Both 1.x backends give identical bytes for 111 documents, 186 pages,
189 frames and 2,397 lines. Rust matches 71 documents, 107/189 line
break comparisons and all continuation links. There are 462 individual
differences. The 59-line control reproduces the IDML magazine's
48 + 11 versus 57 + 2. In `4-repeat` all 29 lines are on the second
sheet and the first one is empty in 1.x. Rust places 18 then 11.

Run the paired recipe with `--snakes`. Apple M4 with Node 24, five
warmups and 101 samples. These are **contention measurements**
with other encoders running (load averages around 78–97). Keep the
observations to reproduce the failures. Use a separate quiet pair
for latency conclusions. Times p50/p95/p99 in ms, followed by median
native allocations and requested bytes. The 1.x hosts include
document construction and Rust composes an open document.

| Story | [1.x WASM](baseline/composed/snakes-wasm.ndjson) | [1.x addon](baseline/composed/snakes-native.ndjson) | [Rust](baseline/composed/snakes-rust.ndjson) | Requests | Bytes |
|---|---|---|---|---:|---:|
| 2-middle | 37.1417/104.5009/108.2721 | 43.8164/90.2917/110.0525 | .7245/10.6499/20.0772 | 3308 | 527031 |
| 3-article | 16.0458/72.8051/89.8699 | 24.2339/76.8339/89.1130 | .4822/6.4539/8.9632 | 2451 | 422124 |
| 3-spacing | 10.3003/62.2450/72.6789 | 13.3582/52.5412/84.5711 | .1161/6.3717/17.7666 | 1545 | 267508 |
| 4-series-19 | 3.8442/66.0388/74.1030 | 7.8642/53.7519/71.5891 | .0769/.3420/12.8080 | 1109 | 204139 |

## Aligned fields before #2518

The [field controls](composed/aligned.mjs) use 135 documents, 139
frames and 217 lines. Both existing hosts return identical layouts,
including 227 stop positions with 90 text leaders and ten rules.
There are four vertical directive warnings and no configuration
warnings. Rust at 92eb8fb2e matches 1/135 documents, 109/139
line-break comparisons and 10/139 line rectangles. It emits no
stop geometry. Of 1,587 failed comparisons, 1,366 describe missing
tab information or warnings. Even ignoring those fields, only the
directive without stops matches completely. The imported price
line measures 301.25 px against 713.4615 px.

Use `--aligned` for `bound.mjs` and `layout.py`. Record 101 trials
after five warmups with Node 24 and release Rust on Apple M4.
Times p50/p95/p99 in ms including host document construction and
native composition of an open document, followed by median native
allocation requests and bytes. Other encoders were active (load
73–77). These samples characterize the starting paths under
contention. Use an isolated rerun for latency claims.

| Fields | [1.x WASM](baseline/composed/aligned-wasm.ndjson) | [1.x addon](baseline/composed/aligned-native.ndjson) | [Rust](baseline/composed/aligned-rust.ndjson) | Requests | Bytes |
|---|---|---|---|---:|---:|
| start-tea | 1.1584/18.6737/28.3555 | 1.2356/17.4428/38.7296 | .0747/.1247/.1405 | 498 | 113133 |
| decimal-comma | .8412/9.2756/18.0869 | 1.0795/14.2678/22.7049 | .0304/.0319/.0648 | 484 | 111461 |
| end-narrow | 1.0999/13.6689/18.0125 | .8592/10.7080/34.8122 | .0693/.3432/.4733 | 809 | 153315 |
| mix-price | .9678/19.9293/30.2698 | 1.0272/16.0641/19.9357 | .0345/.2015/1.1151 | 490 | 116743 |
| table-40 | 1.6871/17.4627/37.6426 | 2.5210/22.0081/39.7654 | .3653/2.3331/16.8041 | 2949 | 653722 |

## Magazine, column and tab costs (#2515–#2518)

On the M4 after the competing video encoders finished, the load
readings were 5.87–7.24. Repeat the [paired driver](composed/paired.py)
once per suite with the same input directory. Each row has 101
samples after five warmups. The 1.x times include host construction.
Native times measure composition after opening. Each group links to
all four files. The table shows selected medians in ms. The raw
records retain every measurement and native allocation total.

| Case | 1.x WASM | 1.x addon | Native before | Native after | Requests before → after | Bytes requested before → after |
|---|---:|---:|---:|---:|---:|---:|
| [Spanish pull quote](results/composed/journal-style/journal/) | .5335 | .3422 | .1167 | .2015 | 1,089 → 1,387 | 180,938 → 389,589 |
| [Spanish page](results/composed/journal-style/journal/) | .5768 | .3418 | .3689 | .1799 | 2,168 → 1,137 | 419,831 → 310,903 |
| [German colophon](results/composed/journal-style/journal/) | .5090 | .2957 | .3440 | .1484 | 1,965 → 907 | 384,417 → 261,891 |
| [Empty receiver](results/composed/journal-style/storyend/) | .6358 | .6333 | .0512 | .0509 | 807 → 807 | 169,200 → 169,200 |
| [Two unequal columns](results/composed/uneven-columns/snakes/) | 2.4668 | 2.5249 | .2550 | .2551 | 3,308 → 3,308 | 527,031 → 527,031 |
| [Decimal comma](results/composed/aligned-fields/aligned/) | .3075 | .3000 | .0295 | .0310 | 484 → 493 | 111,461 → 177,452 |
| [Narrow end stop](results/composed/aligned-fields/aligned/) | .2662 | .2703 | .0606 | .0368 | 809 → 566 | 153,315 → 190,515 |
| [Forty rows](results/composed/aligned-fields/aligned/) | .6511 | .6542 | .3372 | .4276 | 2,949 → 4,693 | 653,722 → 3,582,634 |

The first two suites compare `ff43fdbf1` with `92eb8fb2e`.
Magazine matches move from 59/114 to 114/114 and closing ranges
from 26/60 to 60/60. The quote alone is more expensive. The page
combining the corrected local styles is less expensive.

`snakes` uses the **same executable** on both sides. The change to
the group depth is in the host. The extra `wasm-original.ndjson`
and `native-original.ndjson` files in the same folder use the
pre-repair package. Each capture reproduced its unmodified digest.
For `2-middle` those earlier medians were 2.7352 and 2.5248 ms.
Both repeats of the unchanged Rust code match all 111 corrected
cases. The unchanged native allocation counts are a control.

`aligned` compares `92eb8fb2e` with `b1e3b76cb`. The earlier
binary matches only one of 135, with 1,588 differences against
the #2519 capture. The new one matches all 135. The 40-row cost
p50/p95/p99 moves from .3372/.3449/.3471 to .4276/.4330/.4402 ms.
The additional 2,928,912 requested bytes are cumulative. #2521
tracks directional work buffers. Neither a skipped stop nor an
unprinted leader is acceptable as an optimization.

## Middle price edit before #2520

[Raw samples](baseline/composed/price-pages.ndjson) use the aligned
paragraph engine at `b1e3b76cb`, the M4 with 32 GiB and load
8.54–9.64. Run from `rust/`, using the `aligned` input directory
from #2518 and a release example without default features.

```sh
python3 -B migration/composed/initial-cost.py prices.ndjson \
  --prices --input "$aligned/wasm/inputs.ndjson"
python3 -B migration/composed/initial-cost.py prices.ndjson
```

Repeat independent fixed pages. The middle price is `Café :tab 12,50`
and the rest are `83,60`. Replace `12` with `711` and back, then in
another session `50` with `390` and back. Five warmups precede 101
measured preview/commit pairs **per side, per size**. The Rust probe
runs with an empty executable search path. It checks every page,
diagnostic, the middle line's text, source, 359 px decimal position
and a caret against an independent composition outside the timer.
Peak resident bytes include both reference views. Requested bytes
are cumulative allocations per commit.

| Pages | Integer p50 / p95 / p99 ms | Fraction p50 / p95 / p99 ms | Integer requests | Integer bytes | Peak resident bytes |
|---:|---|---|---:|---:|---:|
| 100 | .5857 / .6149 / .6477 | .5774 / .5896 / .6484 | 13,338 | 2,377,600 | 17,137,664 |
| 500 | 3.1271 / 3.4330 / 3.9801 | 3.0717 / 3.1478 / 3.1774 | 66,085 | 11,484,681 | 39,354,368 |
| 1,000 | 6.5362 / 6.8336 / 7.0822 | 6.5961 / 6.7210 / 6.8541 | 132,016 | 22,716,018 | 66,928,640 |
| 5,000 | 38.1430 / 39.0763 / 39.2152 | 38.1846 / 38.7534 / 39.1970 | 659,413 | 115,018,814 | 287,490,048 |

All 808 commits pass. The original issue overstated the work.
The fallback already reuses all but one page. It measures one
paragraph, composes one page and damages one page in every sample.
However, it still rebuilds a plan over the whole document. No
preview returned a paragraph and no edit used paragraph reflow.
The timing of a declined preview measures only refusal.

## Directional work per composer (#2521)

[Four panels](results/composed/directional-reuse/) and a separate
[repeat](results/composed/directional-repeat/aligned/) use the same
two release binaries, starting with `85efe0204`. The 441 before
and after layout objects compare equal, including the controls
with mixed direction, shaped leaders, rotated cells and emergency
cuts. The 327 linked stories still match their pinned digests
(1,429 pages and 11,562 lines). The three book profiles have the
same matches and differences, respectively 25/61 and 2,748,
57/61 and 50, 43/61 and 369. The resolver keeps raw paragraph
levels in the general path. It still applies line-level resets to
CJK lines and generated labels. An integration test alternates
nine inputs in nine different orders and compares each complete
paragraph with a fresh resolution after clearing caches.

| Native composition | Before p50 / p95 / p99 ms | After p50 / p95 / p99 ms | Before → after requested bytes |
|---|---|---|---:|
| 40 rows | .4097 / .4900 / .5576 | .3282 / .3458 / .3539 | 3,582,634 → 1,025,984 |
| 40 rows, repeat | .4025 / .4204 / .4637 | .3265 / .3367 / .3405 | 3,582,634 → 1,025,984 |
| Tea | .0281 / .0324 / .0340 | .0747 / .0910 / .1630 | 176,870 → 177,358 |
| Tea, repeat | .0282 / .0309 / .0338 | .0257 / .0285 / .0347 | 176,870 → 177,358 |
| Mixed fields, repeat | .0304 / .0335 / .0365 | .0332 / .0335 / .0358 | 188,268 → 188,756 |
| Rich beside a mask | .9989 / 1.0151 / 1.0187 | 1.0032 / 1.0269 / 1.1349 | 1,466,640 → 1,466,640 |
| Vertical year | .3175 / .3238 / .3317 | .3145 / .3282 / .3707 | 647,840 → 647,840 |

The M4 load was 4.25–4.15, then 2.94. Keep both trials. The
first short row changed sign on repeat. A new worker pays one
extra 488-byte request for its first general paragraph. The 40-row
worker saves 114 requests and 2,556,650 bytes across those rows.
A worker still owns a 65,536-byte classification table once used.

[Repeating the middle edit](results/composed/directional-reuse/price-pages.ndjson)
still returns 0/808 previews. Integer commits in 5,000 pages take
38.2888 / 39.4609 / 39.8653 ms and request 114,953,258 bytes
(65,556 fewer). The planning cost in #2520 remains visible.

## Middle price edit with a retained paragraph (#2520)

[Results](results/composed/price-pages.ndjson) use the
[original command and comparisons](#middle-price-edit-before-2520)
on the M4, load 3.20–3.11. The script starts the process with
`PATH` empty. Each triplet is p50 / p95 / p99 in ms. The two
operations are timed separately. The commit rechecks the proposed
change. The integer grows from two digits to three and the beginning
of the field moves. The fractional edit extends the end.

| Pages | Integer preview | Integer edit | Fraction edit | Integer requests | Integer bytes | Peak resident bytes |
|---:|---|---|---|---:|---:|---:|
| 100 | .0131 / .0157 / .0172 | .0141 / .0168 / .0171 | .0112 / .0126 / .0127 | 150 | 18,072 | 15,892,480 |
| 500 | .0080 / .0085 / .0092 | .0092 / .0097 / .0100 | .0085 / .0104 / .0109 | 182 | 23,193 | 32,980,992 |
| 1,000 | .0077 / .0106 / .0318 | .0089 / .0104 / .0210 | .0092 / .0095 / .0110 | 187 | 22,689 | 54,853,632 |
| 5,000 | .0103 / .0184 / .0353 | .0092 / .0127 / .0152 | .0089 / .0096 / .0108 | 213 | 24,321 | 230,621,184 |

All 808 speculative paragraphs match the subsequent placement.
All 808 commits used paragraph reflow and match the independent
full composition, including the field, glyphs, source and caret.
In the same 5,000-page case the immediately preceding cache change
alone took 38.2888 / 39.4609 / 39.8653 ms, with 659,410 requests.
Both versions reuse 4,999 pages. Only the new version avoids the
global plan. These are isolated pages and hot sessions. They do
not predict the cost of a new page in the middle of a novel.

### When the label wraps

Pass `--wrap` in place of `--prices` to cycle from `Café` to
`Café con leche, zumo de naranja y una tostada de pan de centeno`
and back. The neighbouring pages use `Té`. The probe checks the
change in line count, the placement of the decimal, the caret,
the paragraph prediction and the full reference. It requires
`Reflow::Region` in both directions. Each of the
[404 measurements](results/composed/wrapped-prices.ndjson)
recomposes and damages a single page. Load was 3.77–4.19.

| Pages | Commit p50 / p95 / p99 ms | Grow median ms | Reduce median ms | Grow / reduce requested bytes |
|---:|---|---:|---:|---:|
| 100 | .0127 / .0201 / .0221 | .0198 | .0091 | 53,690 / 25,291 |
| 500 | .0129 / .0204 / .0223 | .0200 | .0098 | 56,490 / 28,091 |
| 1,000 | .0136 / .0217 / .0294 | .0202 | .0100 | 57,770 / 29,430 |
| 5,000 | .0229 / .0388 / .0463 | .0263 | .0159 | 59,818 / 31,478 |

After five warmups there are 51 reductions at even sample indices
and 50 expansions at odd indices. Split columns use the upper
middle observation. The pooled p50 can mask this asymmetry.
A separate test deliberately changes the number of lines in a
linked receiver. The engine requests publication reflow there
and retains later single-line edits again when they fit.

## Per-worker classifier before #2522

The [six Rust controls and both host captures](baseline/composed/bidi-workers/)
use `ab59752e1` on the M4 with 32 GiB and load 12.50.
The paragraph worker in #2521 now reuses a directional workspace.
Each new workspace still builds a private 65,536-byte classification
table. The single-code-point API separately searches the ranges.
The following commands assume the host packages are built. The
Rust executable runs with `PATH` empty. Only the comparison driver
uses Python and Node.

```sh
cd rust
cargo build --locked --release -p postext-engine --no-default-features \
  --example bidi_cost --example directions
python3 -B migration/composed/bidi-cost.py before --record
python3 -B migration/composed/bidi-cost.py before
```

After five warmups each control records 101 batches, with 256
repetitions per short case and 16 per long one. The caller retains
the input and output buffers. Fresh measurements construct and drop
only the solver workspace each time. Warm measurements use one
already initialized. The scalar column classifies each code unit
individually. The batch API interprets valid surrogate pairs
together. All columns show median **ns per complete input**.
Raw captures include sizes, allocations, times and full outputs.

| Text | UTF-16 | Scalar | Classify fresh | Classify warm | Resolve fresh | Resolve warm |
|---|---:|---:|---:|---:|---:|---:|
| Price | 10 | 51.1 | 2,131.0 | 7.8 | 2,128.7 | 11.2 |
| Isolate, brackets and emoji | 31 | 156.6 | 2,179.7 | 27.3 | 2,786.3 | 351.1 |
| Arabic and Hebrew | 528 | 2,440.1 | 2,500.0 | 283.9 | 8,299.5 | 5,317.8 |
| Vertical manuscript | 600 | 2,976.6 | 2,695.3 | 450.5 | 9,312.5 | 6,218.8 |
| Long Latin | 2,368 | 10,773.4 | 3,348.9 | 1,231.8 | 3,343.8 | 1,255.2 |
| Unpaired and paired surrogates | 12 | 70.8 | 2,149.6 | 12.2 | 2,556.3 | 172.9 |

The 33 direction controls match both original 1.x captures and the
46 shaped words. The public Arabic `resolveParagraph` call takes
916 / 1,791 / 4,250 ns p50/p95/p99 in WASM and 750 / 1,000 /
3,916 ns in the addon. Those calls include the host conversion.
The first host loads its module before timing. The optimized
kernel WASM is 1,315,401 bytes, or 546,343 raw-deflated. The
darwin-arm64 native addon is 2,149,968 bytes. The classification
example is 467,072 bytes. The complete layout probe is 6,989,776.

## Choosing an immutable classifier (#2522)

The [design trial](results/composed/bidi-designs.ndjson) ran three
rounds per candidate in mixed order on the M4, load 5.34–5.15. Each
line stores `[run, method, input, operation, p50, p95, p99, requests,
bytes]`. Times are ns per input. The final two fields are medians
per call. Every candidate's six outputs matched the unmodified
[pre-change capture](baseline/composed/bidi-workers/rust.ndjson).
The following numbers are medians of the three run medians.

| Candidate | Scalar, 2,368 units | Warm classify, 528 Arabic | Warm classify, 2,368 Latin | Resolve new, price | Warm resolve, vertical | Native probe bytes |
|---|---:|---:|---:|---:|---:|---:|
| `orig` private 64 KiB | 10,921.9 | 283.9 | 1,231.8 | 2,096.5 | 6,192.7 | 467,072 |
| `shared` once per process | 1,070.3 | 283.9 | 1,234.4 | 16.1 | 6,164.1 | 468,800 |
| `flat` static 64 KiB | 406.2 | 307.3 | 1,346.3 | 15.5 | 6,164.1 | 533,136 |
| `packed` 16-value blocks | 664.1 | 385.4 | 1,265.6 | 15.5 | 6,231.8 | 467,088 |
| `head` direct through U+08FF | 742.2 | 291.7 | 1,242.2 | 15.6 | 6,237.0 | 467,088 |
| `fast` packed, scan at 16 | 664.1 | 218.8 | 984.4 | 14.8 | 6,239.6 | 467,088 |
| `final` packed, scan at 32 | 666.7 | 218.8 | 979.2 | 16.3 | 6,239.6 | 467,088 |

A fresh workspace here reuses the caller's output vectors. The
`shared` initialization happens before the timer. It retains a
64 KiB heap allocation. Both compact batch candidates improve the
repeated long-text case. At 32 units the 31-unit isolate test
keeps one pass. Its warm classification takes 26.7 ns, equal to
the original, against 31.6 ns at the 16-unit threshold. A single
warm price takes 9.0 ns to classify, up from 7.7 ns. The vertical
case with emoji also grows from 450.5 to 494.8 ns for classification,
6,192.7 to 6,239.6 ns including resolution. Keep both in the gate.
Only the chosen classifier is part of the shipped library.

The [first production replay](results/composed/bidi-workers/)
and the [repeat](results/composed/bidi-repeat/) use the same
Rust source as the rebuilt WASM and native addon. Run the
following after the [original commands](#per-worker-classifier-before-2522).

```sh
python3 -B migration/composed/bidi-cost.py after --record \
  --before migration/baseline/composed/bidi-workers
python3 -B migration/composed/bidi-cost.py migration/results/composed/bidi-repeat \
  --before migration/baseline/composed/bidi-workers
```

On the first run, load 4.13, the short Arabic composition with a
fresh worker rose from 29.375 to 32.625 µs. A Japanese control with
the same allocations on both sides rose from 21.708 to 27.334 µs.
At load 3.64 the independent repeat returned 26.542 and 20.917 µs.
The Arabic request count and bytes fell consistently from 231 and
127,470 to 230 and 61,934. Seven cold controls remove a request.
The repeat `resolveParagraph` p50/p95/p99 in ns is 916/959/4,000 in
WASM, 792/1,000/3,000 through the addon. The raw report includes
every measured host and retained operation.

The [four layout panels](results/composed/bidi-layout/) keep all
441 projected documents identical to the previous native binary.
The 40-row comparison drops one allocation and 65,560 requested
bytes to 4,578 and 960,424. Its median decreases from .3381 to
.3337 ms. The p99 **increases** from .3923 to .4066 ms. In the
[independent field repeat](results/composed/bidi-price-repeat/aligned/)
the decimal-comma row takes .0302 → .0273 ms at p50, following
.0313 → .0483 ms in the first run. Its cumulative requests
fall from 177,940 to 112,380 bytes in both captures.

The production kernel WASM is 1,313,102 bytes, down 2,299.
Raw-deflate size falls 2,663 bytes to 543,680. The darwin-arm64
addon grows by 80 bytes to 2,150,048. The full layout probe grows
by 80 bytes to 6,989,856. These sizes use the repository build
scripts with the pinned compiler and source path remapping.

## Retained field evidence before the session projection (#2518)

At ddc821f9b, both release session modules pass **7 of 135** field
controls. Those seven have no aligned fields. All other failures
are missing field counts. The [pinned projections](baseline/composed/session-aligned.ndjson)
retain 227 alignments, 90 text leaders, ten rules and four warnings.
Extraction requires both 1.x captures and the exact recovery of the
unchanged original digest across the seven corrected ranges in #2519.
The imported example carries just the frame and configuration it uses.
The Japanese control checks field suppression and the warning only.

```sh
# From the repository root. ALIGNED holds the corrected 1.x replay.
python3 -B rust/migration/composed/session-records.py --aligned "$ALIGNED" "$tmp/fields.ndjson"
cmp "$tmp/fields.ndjson" rust/migration/baseline/composed/session-aligned.ndjson
node rust/migration/composed/check-openings.mjs "$wasm" "$addon" --aligned
node rust/migration/composed/field-timing.mjs "$wasm" "$addon" "$tmp/timing.ndjson" --baseline
```

The [timing control](baseline/composed/field-timing.ndjson) measures
101 separate requests after five warmups, including conversion to
host objects. Both hosts must return identical values. On the M4
at load 4.87 the 40-item price list took 0.5688/0.6374/0.6799 ms in
WASM and 0.4245/0.4635/0.4945 ms through Node for the 28,042-byte
page. With glyphs the 128,021-byte page took 2.4175/2.6095/2.7346
and 1.6816/1.9140/2.1122 ms. The compact line in the middle took
0.0068 and 0.0052 ms at p50. None disclosed its two stop positions.
Use the baseline file path as the last argument for the new modules.
The script checks every old response digest after removing only the
new `tabs` arrays and compares the new values across hosts.

## One retained field query (#2518, #2450)

[Release replay](results/composed/field-timing.ndjson) of the
[original work](#retained-field-evidence-before-the-session-projection-2518)
on the same M4 at load 10.36. The middle item of forty has two stops.
Numbers are p50/p95/p99 in ms, including host conversion.

| Query | Encoded bytes | WASM | Node addon |
|---|---:|---|---|
| Page | 28,042 | .6081/.6865/.7149 | .4327/.4687/.5261 |
| With glyphs | 142,443 | 2.9702/3.2319/3.3407 | 2.0491/2.2766/2.4239 |
| Compact line | 348 | .0067/.0085/.0143 | .0052/.0054/.0055 |
| Preview | 328 | .0191/.0222/.0253 | .0117/.0134/.0308 |
| Just the two stops | 352 | .0085/.0099/.0106 | .0065/.0067/.0083 |

Compact page and line byte counts are unchanged. The field array
adds 14,422 bytes to the full glyph page. The opt-in detailed page
and the preview both cost more. The [paired Rust compositions](results/composed/field-projection/aligned/)
retain all 135 prior projections under the field comparator. The
40-item test keeps 4,578 requests and adds 3,840 cumulative bytes
for placement data, with p50/p95/p99 rising from .3351/.3399/.3439
to .3400/.3895/.4733 ms at load 9.69. Avoid turning this sample into
a slowdown ratio across machines. The WASM session module grew by
5,892 bytes, the Node addon by 160 and the arm64 dylib by 16,688.

## Aligned fields in reading editions before #2523

At 9e95cb729 the [Spanish price and theatre proof](fields-book.json)
has 48 words, two live external links, 16 aligned gaps and ten
leaders. [Measurements and file digests](baseline/fields-book/)
include the old WASM and Node hosts and the native writers.
Every family alias uses the same Lora Regular bytes, including
the emphasis variants. Generic serif and monospace environment
probes in 1.x use the built-in estimate. Neither generic family
appears in the content. The positions of all 16 fields agree,
including decimal commas and the forced and automatic breaks.

From `rust` run the following with the built 1.x packages. Browser
and validation programs are test dependencies. Neither writing nor
reading a native document starts them. Use the two original 1.x
builds for the initial comparison.

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/contents-book.mjs \
    "$out/$host" --fields > "$out/$host.json"
done
diff -r "$out/wasm" "$out/native"
cargo build --locked --release -p postext-engine --no-default-features \
  --features pdf --example contents_publication
PATH='' target/release/examples/contents_publication "$out/rust" --fields > "$out/rust.json"
for host in wasm native rust
do
  python3 -B migration/fields-check.py "$out/$host" "$out/wasm"
  node migration/fields-browser.mjs "$out/$host"
  for profile in ua1 2u ua2 4
  do
    case "$profile" in ua1|2u) file=ua1 ;; *) file=ua2 ;; esac
    "$verapdf" --format text --flavour "$profile" "$out/$host/$file-book.pdf"
  done
  java -jar "$epubcheck" "$out/$host/ua1-flow.epub"
  java -jar "$epubcheck" "$out/$host/ua1-fixed.epub"
done
```

On the M4 with five warmups and 101 measured writes per export,
the native p50/p95/p99 in ms are below. The same fixture and harness
as the opening proof check byte equality on every write. Time
excludes layout, file I/O and external validation.

| Output | Rust ms | Requests | Requested bytes | 1.x WASM p50 | 1.x addon p50 |
|---|---|---:|---:|---:|---:|
| Fixed HTML | .4082/.5983/.7204 | 312 | 901,234 | .2229 | .1793 |
| Reflowable HTML | .0079/.0080/.0082 | 87 | 13,892 | — | — |
| Reflowable EPUB | .0754/.0769/.0787 | 340 | 500,210 | .8274 | .7921 |
| Fixed EPUB | 1.8323/1.9758/2.0357 | 769 | 1,440,247 | .8503 | .9585 |
| PDF/UA-1 and A-2u | .2693/.2790/.2850 | 740 | 743,358 | 11.0459 | 11.6520 |
| PDF/UA-2 and A-4 | .2662/.2910/.4117 | 745 | 739,833 | 11.3935 | 13.2671 |

The two 1.x hosts agree byte-for-byte. The native fixed writers
include vector art and selectable text. Both cost more than the
HTML-based 1.x edition. These are separate representations and
the red checks below prevent treating timing alone as parity.

- MuPDF and Poppler extract 48/48 words in both generations.
  All 550 PDF glyphs use the same subset IDs and positions within
  .000321 pt. Both link rectangles and reachable annotation tags
  agree. The en dash occurs only in a leader. Its 26 instances
  lack a Unicode mapping in Rust. veraPDF fails UA-1 clause 7.21.7,
  A-2u clause 6.2.11.7.2 and UA-2 clause 8.4.5.8. A-4 passes. The
  1.x exports pass all four. The two native rules are 1.1 pt too
  high and .05 pt too thin. The complete rasters differ.
- In the fixed HTML and EPUB overlay 0/15 following field starts
  and 1/2 link targets fall within .04 pt in Rust, versus 15/15
  and 2/2 on both older hosts. The worst error is 179.48 pt.
- Both EPUBs pass EPUBCheck on all hosts. The native flow file has
  the correct words and links but 0/12 structured rows. The old
  hosts have 12/12 and overflow on the two three-field prices at
  widths of 200 and 320 CSS pixels. At 720 px all fit. The control
  also measures the two dialogue columns and a hard line break.
  Add `--require` to the two field probes for the corrected editions.

### Right-aligned prices in 1.x reflowable EPUB (#2525)

[Both rebuilt hosts](results/price-epub) produce the same five files.
Against [the original proof](baseline/fields-book), only chapter 1
of the reflowable EPUB changes, on the two price lines. The archive
grows from 6,202 to 6,221 bytes. Each sample still exports the whole
two-page menu. Times below are ms over 101 samples on the M4.

| Host | Original p50/p95/p99 | Corrected p50/p95/p99 |
|---|---|---|
| WASM | .8274/1.8095/2.1656 | .8095/1.2975/1.4846 |
| Native addon | .7921/1.0874/1.1820 | .7443/1.0664/1.2565 |

The change is for fit. The small timing difference is within normal
run variation. The two overflowing fields at both 200 and 320 px
now fit. The 720 px control remains clear.

### Subset mappings for decorative patterns (#2524)

[Adjacent release replays](results/leader-fonts) of the original
two-page proof on the M4, five warmups then 101 writes apiece,
without another benchmark in parallel. Each replay agrees byte for
byte with its own first run. See `before-quiet.json` and `after-quiet.json`.

| PDF | Original p50/p95/p99 ms | Mapped p50/p95/p99 ms | Requests | Requested bytes | File bytes |
|---|---|---|---|---|---|
| UA-1 and A-2u | .2724/.3445/.4160 | .2770/.3844/.4430 | 740 → 700 | 743,358 → 735,307 | 18,331 → 18,299 |
| UA-2 and A-4 | .2702/.3277/.3713 | .2647/.2798/.2809 | 745 → 705 | 739,833 → 731,782 | 17,642 → 17,610 |

The [layout pair](results/composed/leader-map) records the cost
before export. A line holds one optional pointer to stops and the
pattern dictionary. The inline size on arm64 drops from 240 to
232 bytes. Ordinary lines have no dictionary allocation. There is
a tradeoff for aligned text. A forty-row case goes from 4,578 to
4,618 requests (+960 bytes) and .3358 to .3387 ms median. The basic
contents case grows from 1,590 to 1,608 requests (+2,124 bytes)
and .2007 to .2055 ms. All 135 aligned and 67 contents projections
match before and after. Neither the file timings nor these small
layout deltas establish a general speedup.

## Physical type across layout resolutions before #2526

The [specimen](type-size.json) prints the same nine-character sample
at twenty sizes between 5 and 48 pt, with a matching Lora face.
The sixteen layout densities range from 72 to 1,200 dpi. The
verification density is independent. A test-only Python reader
checks the 320 × 700 pt paper, live text, glyph IDs, all origins,
effective sizes and full-page pixels at 72 and 144 dpi.

Run from `rust/`, with the original 1.x packages built and their
native addon available. The [native example](../crates/engine/examples/type_size.rs)
also runs by itself, with no executable search path.

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/type-size.mjs "$out/$host"
done
diff -r "$out/wasm" "$out/native"
cargo build --locked --release -p postext-engine --no-default-features \
  --features pdf --example type_size
PATH='' target/release/examples/type_size "$out/rust"
python3 -B migration/type-size.py "$out/wasm" "$out/native" --physical --exact-pixels
python3 -B migration/type-size.py "$out/wasm" "$out/rust"
```

[The retained reports](baseline/type-size) record the original
two hosts and direct Rust. WASM and the addon agree on all bytes.
Rust has all 2,880 glyphs in order with the same IDs. The largest
origin difference is .00004578 pt. In 84 of 320 combinations
MuPDF reads a different physical em. The maximum absolute error is
.00000382 pt. Sixteen pages together differ in 12,791 pixels at
72 dpi and 23,291 at 144 dpi. Use `--physical` and `--exact-pixels`
to make those independent failures fatal.

The [field timings](results/leader-fonts) and
[large-book benchmark](pdf-streams.py) measure the writer
separately. The specimen isolates precision. Host startup, the disk
writes, font registration and the verifier are outside export timing.

The [PDF drawing comparison](pdf-paint.py) also records the 144 dpi
differences by page. Before the change the 23 standard, 14 extended
and 18 production documents have 35,140, 18,933 and 18,258 changed
pixels respectively. These 55 documents cover 57 pages. No channel
differs by more than 15 levels. The vector suite adds 20 documents
and 27 pages, with 788,704 changed pixels and a maximum difference
of 215 levels. Its largest discrepancy is the SVG filter control.
Keep those illustrations separate when assessing font precision.
The navigation and structural differences are zero across all four
sets. The [reading comparison](CONFORMANCE.md#reading-formats) also preserves
the independent reader discrepancies.

### Native editions with aligned reading layers (#2523)

Run the [same two-page proof](#aligned-fields-in-reading-editions-before-2523)
with `--require` on the geometry and publication checks. The
[retained pair](results/aligned-readers) uses the engine after
#2524 as its input to this step. Both executables ran with an
empty search path, no JS and 101 writes following five warmups.

| Edition | Before requests / bytes | After requests / bytes | Output bytes before → after |
|---|---|---|---|
| Fixed HTML | 312 / 901,234 | 323 / 901,952 | 88,183 → 92,333 |
| Reflowable HTML | 87 / 13,892 | 112 / 29,576 | 2,705 → 5,529 |
| Reflowable EPUB | 340 / 500,210 | 366 / 513,282 | 3,478 → 3,818 |
| Fixed EPUB | 769 / 1,440,247 | 781 / 1,452,583 | 26,694 → 27,375 |
| UA-1 and A-2u | 700 / 735,307 | 700 / 735,307 | 18,299 → 18,308 |
| UA-2 and A-4 | 705 / 731,782 | 705 / 731,782 | 17,610 → 17,619 |

The extra markup keeps text in its correct field. Both debug and
release builds produce identical bytes. The two PDF changes are for
rule geometry. The original p50, p95 and p99 in `before.json` and
`rust.json` are **under contention** on the M4. Other workloads were
encoding video. The fixed EPUB p99 varies from 20.89 to 46.28 ms.
Use those records for byte and allocation accounting only. See
[the reading checks](CONFORMANCE.md#read-aligned-text-in-a-publication-2523-2518)
for the browser and validator results.

## Reading a resolved footnote before #2527

Repeat the [two reader controls](CONFORMANCE.md#reading-formats)
with the pinned inputs, an empty process search path and five
warmup exports followed by 101 measured writes per format. The
[pre-fix native reports](baseline/note-reading) are additional
observations. The [original reports](results/reader) stay intact.
Recreate the native files from fe511a485 for the `before` pair.
Keep the same targets under the prefix `after` in the new checkout.

```sh
# Run from rust/ with <prefix> in $out, e.g. /tmp/before
cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf --example reader_probe
PATH='' target/release/examples/reader_probe "$out-read" --bench > "$out-read.json"
PATH='' target/release/examples/reader_probe "$out-lantern" --lantern --bench > "$out-lantern.json"
# After both pairs exist, use independently exported 1.x editions
python3 -B migration/note-reading.py "$READ_HOST" "$LANTERN_HOST" /tmp/before /tmp/after
```

Read & learn now agrees on 43 of 46 flow checks, down from 45.
The note and its child paragraph both include a duplicated label.
The fixed checks remain 21/25. The Lantern remains at 35/35 and
11/15. The verifier checks the uncompressed chapter and all other
entries separately. It also requires the complete set of previous
reader observations, including the nine unresolved differences.
The additional timings are under concurrent CPU load on the M4.
Use a fresh adjacent run before drawing any speed conclusion.

### Resolved note ownership (#2527)

[Adjacent release samples](results/note-reading) on the M4 after
video encoding ended. Five warmups and 101 writes for each edition.
The before runs use the same binary as the failing sample. The after
runs agree byte for byte with their debug counterparts. Each pair
was collected sequentially. A Rust build was running separately.

| Control and edition | Before p50/p95/p99 ms | After p50/p95/p99 ms |
|---|---|---|
| Read & learn, HTML flow | .00804/.00996/.01008 | .00792/.00808/.00817 |
| Read & learn, EPUB flow | .08396/.08754/.09246 | .08263/.08496/.08621 |
| The Lantern, HTML flow | .04400/.04500/.04946 | .04346/.04442/.04604 |
| The Lantern, EPUB flow | 2.31992/2.44275/2.49600 | 2.36346/2.47179/2.52371 |

The effect is on reading. The variation in throughput is small.
Read & learn loses the duplicate number in the HTML (15 bytes)
and in one chapter of the compressed EPUB (two bytes in the file).
The two fixed artifacts and all four Lantern files are unchanged.

### Reading timing replay after the video workload (#2523)

The [adjacent pair](results/aligned-readers) in `before-idle.json`
and `after-idle.json` uses the exact binaries from the earlier
contended comparison. The output sizes, requested bytes, allocation
counts and output bytes agree across repeats of each version. One
single-core Rust compiler job was still active. The proof uses
extra markup and a small amount of additional work in the flowing
edition. Times are ms. Sample counts and inputs are unchanged.

| Edition | Earlier p50/p95/p99 | With field spans p50/p95/p99 |
|---|---|---|
| Fixed HTML | .2808/.3067/.3183 | .2801/.2910/.3625 |
| Reflowable HTML | .0067/.0069/.0070 | .0086/.0104/.0108 |
| Reflowable EPUB | .0667/.0680/.0693 | .0813/.0836/.0859 |
| Fixed EPUB | 1.8696/2.1659/2.4033 | 1.8918/2.0944/2.2124 |

## Physical points at the PDF boundary (#2526)

[The release samples](results/physical-fields) repeat the same menu
at the same physical size, with a retained snapshot, five warmup
exports and 101 measured writes per generation. The four non-PDF
files stay byte-identical. Both PDFs drop one allocation, 14,619
requested bytes and 184 output bytes. See the [independent pixel
and glyph results](CONFORMANCE.md#physical-pdf-text-and-graphic-origins-2526).

| PDF | Previous p50/p95/p99 ms | Direct points p50/p95/p99 ms | Requests | Requested bytes | File bytes |
|---|---|---|---|---|---|
| UA-1 and A-2u | .2702/.2939/.3038 | .2546/.2921/.3402 | 699 | 720,688 | 18,124 |
| UA-2 and A-4 | .2698/.2834/.3030 | .2547/.2908/.2939 | 704 | 717,163 | 17,435 |

Repeat the [mixed books](#live-memory-before-pdf-output-reuse-2512)
with `--reuse` for each binary. Since physical output operands
change, compare repeated runs of each version with `--before`.
Compare the two versions with `physical-stations.py`. Both inputs
must contain the corresponding `times.ndjson` and the actual
station PDFs. Use a fresh folder for each process.

```sh
# from rust/
cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf,raster \
  --example pdf_stream_cost --example pdf_stream_live
python3 -B migration/pdf-streams.py "$out/cost" --reuse \
  --program target/release/examples/pdf_stream_cost
for n in 1 101
do
  python3 -B migration/pdf-streams.py "$out/live-$n" --reuse --rounds "$n" \
    --before "$out/cost" --program target/release/examples/pdf_stream_live
done
python3 -B migration/physical-stations.py "$previous/cost" "$out/cost"
```

The [earlier writer](results/type-size/before.ndjson) and the
[direct-point build](results/type-size/after.ndjson) ran consecutively
on the same Apple M4 with 32 GiB. One process per size, one retained
buffer, five warmups, 101 observed exports, no external process or
file access in the measured call. Load was 3.40–2.55. The older
binary is the original #2512 release probe, replayed and compared
byte for byte with that series. Other changes landed between the two
builds. Treat this as a writer comparison. It cannot attribute all
timing variation to a particular floating-point operation.

| Pages | Before p50/p95/p99 ms | Direct p50/p95/p99 ms | Requests | Direct requested bytes | Output bytes before → after |
|---:|---|---|---:|---:|---|
| 100 | 9.2422/9.6412/10.2880 | 9.5468/10.3633/10.9490 | 13,848 | 5,821,134 | 298,247 → 289,586 |
| 500 | 44.8140/47.2350/48.5463 | 43.3286/45.9483/48.9653 | 64,331 | 24,475,961 | 1,394,883 → 1,354,413 |
| 1,000 | 88.0480/89.7858/92.2973 | 85.6652/91.3757/94.0170 | 127,394 | 47,840,680 | 2,764,704 → 2,684,555 |
| 5,000 | 440.7501/447.8588/469.4257 | 426.6366/435.0096/451.7126 | 631,894 | 235,562,152 | 13,895,708 → 13,478,567 |

The direct writer has fewer output bytes for all four sizes. At
100 pages it was slower in this replay. The 500 and 1,000 page
runs have higher p99. At 5,000 pages its median was 3.2% lower,
output 417,141 bytes smaller and peak RSS 268,402,688 bytes versus
274,546,688. An [earlier run](results/type-size/buffer.ndjson)
of this build measured 432.0237/440.2056/450.0611 ms. Repeats agree
on all output bytes, allocation counts and requested bytes.
The [short](results/type-size/live1.ndjson) and
[long](results/type-size/live101.ndjson) live-memory checks retain
a 19,685,376 byte output buffer at 5,000 pages. The latter reaches
231,048,890 live bytes versus 230,802,132 for the old writer. Peak
RSS for that separate process drops from 271,106,048 to 268,091,392.
The counted live bytes and process RSS measure different things.

The [independent comparison](results/type-size/stations.ndjson)
verifies text and station number on all 6,600 pages, every page
box, labels, outlines, 1,650 links, all 1,305,018 traced characters
and glyph IDs. The maximum origin delta between the two versions
is .00006104 pt. All 5,012 compressed streams in the largest book
decode completely. These checks complement the separate visual
corpus. The 5,000-page run does not rasterize every page.

## Ruby and explicit orientation before #2528

The [controls](composed/ruby.mjs) cover 57 horizontal and 57
vertical blocks, plus the original spelling of the mixed imported
paragraph in `idml-reference-1`. Each frame has the indicated
inline measure in the 1.x logical frame space. The vertical cases
use right-to-left column progression. Use the existing [named
registration manifest](composed/named-faces.json) and the original
two [host traces](baseline/composed/traces.sha256). The application
supplies all files explicitly. The harness verifies each byte
length and digest before registration. Run from the repository root.

```sh
out=$(mktemp -d)
for be in wasm native
do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node rust/migration/composed/named.mjs \
    "$ORIGINAL/$be" "$FONTS" "$out/$be" --ruby
done
for file in inputs.ndjson expected.ndjson named-faces.json coverage.ndjson annotations.ndjson
do
  cmp "$out/wasm/$file" "$out/native/$file" || exit 1
done
(cd rust && cargo build --offline --locked --release -p postext-engine \
  --no-default-features --example composed_layout)
python3 -B rust/migration/composed/layout.py "$out/wasm" \
  rust/target/release/examples/composed_layout --ruby --face-dir "$FONTS" \
  --measure --capture "$out/detail" --report "$out/report.json"
```

Both 1.x hosts match the [same five hashes](baseline/composed/ruby.sha256).
The complete segment and text display observations include 157
readings, six upright groups and three explicit orientations.
These are 301 lines and 115 documents. No font probe went
unmeasured. No requested base character lacked a glyph in its
face. The [native geometric report](baseline/composed/ruby-layout.json)
is red, 80/115 complete projections, 89/115 line breaks and 81/115
sets of line boxes. It records 102 differences in total, zero
missing native glyphs. This comparison checks the geometry of the
**base**. Rust did not yet draw the readings. Neither an exact line
nor a zero missing-glyph count can certify the added ink.

Apple M4, 32 GiB. One preloaded registry per process, five warmup
compositions and 101 measured runs per selected control. The Rust
sample uses the release probe from dc7ffc852 in the same profile.
Node measures document building. The direct Rust timer measures
composition of an opened document. Time is ms, p50/p95/p99.

| Control | [1.x WASM](baseline/composed/ruby-wasm.ndjson) | [1.x addon](baseline/composed/ruby-native.ndjson) | [Rust](baseline/composed/ruby-rust.ndjson) | Rust requests / bytes |
|---|---|---|---|---|
| Plain | .3493/.8596/.9363 | .3523/.9156/1.0864 | .0460/.0494/.0523 | 621 / 688,437 |
| Group | .3122/.3685/1.2456 | .3178/.3889/1.1153 | .0474/.0479/.0503 | 640 / 692,378 |
| Long justified | .4014/.5901/1.1315 | .3800/.4672/.6019 | .0918/.0935/.0969 | 944 / 815,972 |
| Per-character vertical | .3086/.3855/1.7138 | .3144/.4382/1.7815 | .0478/.0484/.0510 | 642 / 776,013 |
| Explicit vertical group | .2973/.3155/.3693 | .3030/.3601/.4205 | .0534/.0541/.0556 | 673 / 947,144 |

The earlier measurement did less work. The sample is useful for
isolating the extra costs of correctly shaping annotations.

## Reading paint and vertical extraction before #2530

This is a distinct check from VDT geometry. The [edition](reading-book.json)
uses four short paragraphs, six Japanese readings over 30 base characters,
a hyperlink and the repository's 134 KiB vertical JP subset. It produces
one 300 pt square page. Colour separates the 16 reading glyphs from the
base for inspection. The host resolves all font requests from the same
local file. Both sets of five host artifacts agree byte for byte in
each orientation.

Run the following from the root with the usual 1.x packages built,
PyMuPDF, NumPy and Poppler available to the verifier. These tools
are independent checks. The Cargo example writes every publication
with an empty process search path. To time exports, use a release
build and omit `--smoke` on both sides. Smoke mode collects no
timing sample.

```sh
out=$(mktemp -d)
(cd rust && cargo build --locked --offline -p postext-engine \
  --all-features --example contents_publication)
for axis in h v
do
  flag=
  if [ "$axis" = v ]; then flag=--vertical; fi
  for backend in wasm native
  do
    POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 \
      node rust/migration/contents-book.mjs "$out/$backend-$axis" \
      --readings $flag --smoke > "$out/$backend-$axis.json" || exit 1
  done
  PATH="" rust/target/debug/examples/contents_publication "$out/rust-$axis" \
      --readings $flag --smoke > "$out/rust-$axis.json" || exit 1
done
python3 -B rust/migration/reading-proof.py "$out/wasm" "$out/native" \
  "$out/rust" "$out/report.json"
```

The [before report](baseline/reading-book.json) uses the engine at
31ce7b059. In both profiles (UA-1 with A-2u, UA-2 with A-4), all 30
horizontal base glyph positions match within 0.0001 pt. Four vertical
origins differ by 0.018005 pt. Each native PDF is missing 16 reading
glyphs and all six Ruby structures. The single URI and clickable area
agree. At 144 dpi MuPDF reports 1,472 differing pixels horizontally
and 4,239 vertically. Both semantic readers retain six `rt` elements.
The fixed art has no reading colour.

Raw Poppler output matches the original logical text in all eight
files. The native vertical PDF gives columns in reverse order with
default Poppler and interleaved columns in layout mode. MuPDF reads
the native base correctly but repeats two suffixes on the 1.x files.
These observations compare the complete Unicode string after removing
whitespace. A structural tag count, successful validation or a matching
raster cannot replace them. The [verifier](reading-proof.py) reports
mismatches without editing the input files.

## Shaping repeated readings (#2528)

[Two adjacent native runs](results/composed/ruby-before-cache-rust.ndjson)
of the [same five cases](results/composed/ruby-composition-rust.ndjson)
measure two development builds leading to 31ce7b059. Both shape the
readings. The first builds each fragment as needed. The second keeps
short shaped lines by style, form and text. The cache in
[labels.rs](../crates/engine/src/paragraph/ruby/labels.rs) holds one
style at a time, skips strings longer than 128 bytes and limits the
total key charge to 1,024 bytes with an eight-byte minimum. This is a
limit on keys. It does not measure the retained glyph buffers.
Source associations, offsets, available neighbour space and line
breaks are recomputed. The two captures agree exactly on all 115
layouts, face coverage and the 157 placed readings, including all
510 glyphs.

Use the [original experiment](#ruby-and-explicit-orientation-before-2528)
for a current repeat with the cache and add `--corrected-readings`
to `layout.py` for a 1.x build with e7b6e8f28. The first binary was
an intermediate build. Its observations are historical. The comparison
is distinct from the original pre-migration run, which omitted all
reading ink. Same Apple M4 with 32 GiB, release build, five warmups
then 101 samples per case. Times are p50 / p95 / p99 in ms. Allocation
requests and requested bytes are medians, excluding registration.

| Case | Before cache | With cache | Requests | Requested bytes |
|---|---|---|---:|---:|
| Plain | .04879 / .09242 / .14008 | .04637 / .08100 / .14733 | 620 → 621 | 688,173 → 688,453 |
| Group | .06233 / .08750 / .13525 | .06100 / .08433 / .12283 | 833 → 819 | 739,117 → 738,468 |
| Long justified | .18467 / .39804 / .49725 | .12062 / .17121 / .20700 | 2,516 → 1,421 | 996,292 → 900,986 |
| Per-character vertical | .06621 / .09871 / .16050 | .06279 / .06592 / .07121 | 844 → 826 | 790,103 → 789,465 |
| Explicit vertical group | .05442 / .09758 / .23246 | .05171 / .05854 / .08762 | 649 → 650 | 939,220 → 939,500 |

The large change is in the repeated reading case, with 1,095 fewer
requests and 95,306 fewer requested bytes. Plain text and the explicit
vertical group each cost an extra allocation. Plain p99 rose by
0.00725 ms. Differences this small in two process runs do not establish
a speedup or a general tail bound.

## Editing an annotated paragraph before #2531

[Horizontal](baseline/composed/reading-edits-h.ndjson) and
[vertical](baseline/composed/reading-edits-v.ndjson) readings on a
32 GiB Apple M4 with a one-minute load average between 4.05 and
4.59, engine b0755e005. From `rust/`, using new output paths,
reproduce with the [driver](composed/initial-cost.py) and the bundled
vertical JP test face.

```sh
cargo build --locked --offline --release -p postext-engine \
  --no-default-features --example composed_layout
for axis in h v
do
  flag=
  if [ "$axis" = v ]; then flag=--vertical; fi
  python3 -B migration/composed/initial-cost.py "$axis.ndjson" \
    --readings $flag --input migration/reading-book.json || exit 1
done
```

The same fixed sheet is repeated at four scales with an edited
paragraph in the middle. One session alternates 先生 and 先人, the
other alternates the first cell's reading between せん and せ.
Vertical pages run from right to left. The native process has an
empty executable search path. Five warmups precede 101 samples for
each edit at each scale. Preview, commit and allocation deltas are
timed separately. Page, diagnostic, source, hit, glyph and damage
checks run outside the timer. The peak process resident set includes
the previous snapshot and two independently composed controls.

| Axis | Pages | Base edit p50 / p95 / p99 ms | Reading edit p50 / p95 / p99 ms | Reading allocations / bytes | Peak RSS bytes |
|---|---:|---|---|---:|---:|
| Horizontal | 100 | .7904 / 1.1880 / 1.3928 | .7733 / 1.4167 / 1.8392 | 17,896 / 3,342,839 | 19,546,112 |
| Horizontal | 500 | 4.4538 / 5.0895 / 5.6164 | 4.4705 / 6.2480 / 8.2657 | 89,195 / 16,377,810 | 48,201,728 |
| Horizontal | 1,000 | 10.3441 / 12.4596 / 20.2835 | 10.2880 / 12.5614 / 12.8804 | 178,298 / 32,557,933 | 85,327,872 |
| Horizontal | 5,000 | 54.2676 / 56.9338 / 69.2325 | 51.3854 / 54.7465 / 63.5856 | 891,079 / 164,463,697 | 373,620,736 |
| Vertical | 100 | .7514 / .8064 / .8573 | .7411 / .8035 / .8676 | 17,889 / 3,342,620 | 19,202,048 |
| Vertical | 500 | 4.2933 / 4.7624 / 4.9286 | 4.3096 / 4.8225 / 4.9109 | 89,188 / 16,377,591 | 47,988,736 |
| Vertical | 1,000 | 9.7467 / 10.6360 / 12.7951 | 10.4598 / 12.1130 / 12.4980 | 178,291 / 32,557,714 | 84,082,688 |
| Vertical | 5,000 | 53.7659 / 58.7459 / 65.7325 | 52.4455 / 75.0500 / 102.4155 | 891,072 / 164,463,478 | 374,603,776 |

All 1,616 commits agree with a clean composition. Every preview
declines and no commit takes the local paragraph path. Even before
this change, only one paragraph is measured and one sheet recomposed
and damaged. The broader planning work grows with the book and
accounts for the high cumulative requested bytes. The time of a
declined preview measures refusal only.

## Reading projections before #2531

[42 offline controls](baseline/composed/session-readings.ndjson)
use the repository JP subset for all visible characters. The two
1.x hosts agree on all 72 readings, their base strings, allocation,
positions and rendered parts. The inputs include pairs, two links,
an astral character in a URL before a reading, overhang, a forced
wrap, combined numbers, full-size kana and vertical right-to-left
columns. The control file is independent of the session projection.

From the root after the JS package build, use a fresh directory and
the two [session builds](../crates/session/README.md) with IDML support.

```sh
out=$(mktemp -d)
for be in wasm native
do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 \
    node rust/migration/composed/record-readings.mjs "$out/$be.ndjson" || exit 1
done
cmp "$out/wasm.ndjson" "$out/native.ndjson"
cmp "$out/wasm.ndjson" rust/migration/baseline/composed/session-readings.ndjson
node rust/migration/composed/reading-timing.mjs "$WASM" "$ADDON" "$out/times.ndjson" --baseline
node rust/migration/composed/check-openings.mjs "$WASM" "$ADDON" --readings
```

The last command is a failing control at b0755e005. The two plain
documents pass. All 40 annotated documents have the expected base
line count but lack the reading projection in both session hosts.
Neither session returns a preview for a two-character pronunciation
replacement. The [before timings](baseline/composed/reading-timing.ndjson)
include this four-byte `null` refusal. Node 24.22.1, Apple M4 with
32 GiB, precomposed single page, five warmups then 101 measurements
per query. The timer includes the TypeScript wrapper and response
decoding. Bytes describe UTF-8 JSON re-encoded by the caller.

| Query | Horizontal WASM | Horizontal Node addon | Vertical WASM | Vertical Node addon |
|---|---|---|---|---|
| Line without glyphs | .0077 / .0168 / .0657 | .0059 / .0064 / .0105 | .0069 / .0072 / .0141 | .0055 / .0067 / .0128 |
| Line with glyphs | .0418 / .0496 / .0539 | .0297 / .0317 / .0328 | .0415 / .0437 / .0526 | .0296 / .0321 / .0359 |
| Page with glyphs | .2053 / .2728 / .3866 | .1437 / .1589 / .2419 | .1995 / .2305 / .2977 | .1482 / .1535 / .2247 |

Times in ms, p50 / p95 / p99. The first detailed line occupies
3,153 bytes horizontally and 3,015 vertically. The plain line uses
347 / 345 bytes. A new build takes the path to the baseline sample
file instead of `--baseline`. It checks all existing reply digests
after excluding only the new reading fields. Preview is checked
separately because it previously returned no paragraph.

## Retained edits to a Japanese reading (#2531)

Repeat [the control](#editing-an-annotated-paragraph-before-2531).
[Horizontal](results/composed/reading-edits-h.ndjson) and
[vertical](results/composed/reading-edits-v.ndjson) sessions now
preview 1,616/1,616 changes. Every commit uses paragraph reflow
and retains every neighbouring page. All page and diagnostic
comparisons to a full composition pass. Same M4, 32 GiB, load 3.90.
The paragraph is well covered by the registered fonts and the
specified sheet has no external flow dependencies.

| Axis | Pages | Base commit ms | Reading preview ms | Reading commit ms | Reading allocations / bytes | Peak RSS bytes |
|---|---:|---|---|---|---:|---:|
| Horizontal | 100 | .0116 / .0128 / .0187 | .0110 / .0116 / .0135 | .0114 / .0135 / .0144 | 183 / 26,950 | 17,678,336 |
| Horizontal | 500 | .0133 / .0220 / .0421 | .0123 / .0495 / .0920 | .0127 / .0232 / .0548 | 213 / 32,181 | 41,009,152 |
| Horizontal | 1,000 | .0144 / .0202 / .0248 | .0146 / .0367 / .0428 | .0140 / .0197 / .0322 | 224 / 31,979 | 70,287,360 |
| Horizontal | 5,000 | .0149 / .0177 / .0227 | .0190 / .0284 / .0346 | .0147 / .0186 / .0200 | 248 / 33,847 | 305,070,080 |
| Vertical | 100 | .0110 / .0114 / .0117 | .0104 / .0105 / .0108 | .0107 / .0110 / .0139 | 174 / 26,539 | 17,661,952 |
| Vertical | 500 | .0125 / .0140 / .0206 | .0114 / .0129 / .0176 | .0121 / .0127 / .0170 | 204 / 31,770 | 41,172,992 |
| Vertical | 1,000 | .0132 / .0146 / .0212 | .0121 / .0151 / .0270 | .0129 / .0150 / .0198 | 215 / 31,568 | 70,385,664 |
| Vertical | 5,000 | .0144 / .0176 / .0207 | .0200 / .0358 / .1306 | .0146 / .0184 / .0381 | 239 / 33,436 | 304,791,552 |

Times are p50 / p95 / p99. Preview and commit are timed separately
in that order. The latter can reuse measurements warmed by the former.
Both operations include persistent source replacement and a local
parse. At 5,000 pages the median reading commit changes from
51.3854 to .0147 ms horizontally and 52.4455 to .0146 ms vertically.
The extra work at 5,000 pages compared with 100 includes replacing
longer paths in the persistent indexes. The original preview was a
refusal, so a before/after speedup for preview would be misleading.
These are warm, bounded edits on independent sheets. They do not
measure an extended reflow or a renderer.

The [regressions](../crates/engine/tests/readings/edits.rs) cover
both directions of a transition into more complex syntax, missing
ink, a longer reading that changes line fit, both vertical directions,
a change in UTF-8 length, CRLF boundaries and stale-snapshot safety.
The 42-document session corpus retains its two JIS cases with the
uncovered 日 in the base. Both serve as explicit coverage failures
for this font, independently of the 72 pronunciation checks.

## Publication cost of Japanese readings (#2530)

The [single page](reading-book.json) has six readings covering 16
reading glyphs and one link. Use the [publication commands](#reading-paint-and-vertical-extraction-before-2530)
without `--smoke`. For these samples the Cargo options were
`--locked --offline --release -p postext-engine --no-default-features --features pdf,raster --example contents_publication`.
Run the binary from `target/release/examples`. The two native builds
come from separate source trees at c8d8747c4 and b0755e005. The same
[before](baseline/reading-book.json) and [after](results/reading-book.json)
reports are reproducible from the two sets of timed artifacts, with
`--require` on the latter. The 1.x JS publications use Node 24.22.1
and version 1.149.1 of the public interface on both shaping backends.
Both host paths produce identical bytes per product and orientation.

[Six initial captures](baseline/reading-cost) and [two revised captures](results/reading-cost) include output size and profile.
Times in ms are p50 / p95 / p99 for 101 exports of an already
composed page after five warmups. Each repetition checks byte equality
outside the timer. The timer includes writing the in-memory file and
any requests made by the exporter, including the JS PDF font provider.
It excludes saving to disk, opening, composition, verification and
raster comparison. Native timings include allocation instrumentation.
Same Apple M4 with 32 GiB. Values represent each implementation's
own product. Fixed art, font embedding and text extraction differ
between products, as the [corresponding observations](CONFORMANCE.md#annotated-japanese-publications-2530-2528) detail.

| Edition | 1.x WASM | 1.x Node addon | Rust before | Rust with reading ink |
|---|---|---|---|---|
| Horizontal HTML | 0.0795 / 0.2886 / 0.3766 | 0.0723 / 0.1981 / 0.3577 | 0.1074 / 0.1105 / 0.1141 | 0.1421 / 0.2375 / 0.3635 |
| Horizontal Flow HTML | n/a | n/a | 0.0040 / 0.0040 / 0.0041 | 0.0041 / 0.0043 / 0.0123 |
| Horizontal Flow EPUB | 1.2245 / 2.1892 / 5.1200 | 0.7660 / 1.2703 / 2.2822 | 0.0649 / 0.0828 / 0.1232 | 0.0668 / 0.0784 / 0.1086 |
| Horizontal Fixed EPUB | 0.4957 / 0.9381 / 1.1345 | 0.4654 / 0.9045 / 1.0451 | 0.6104 / 0.8017 / 0.8665 | 0.9545 / 1.5271 / 1.9955 |
| Horizontal PDF UA1 | 3.7920 / 5.8273 / 7.2763 | 4.6015 / 7.5515 / 12.7347 | 0.1391 / 0.2172 / 0.2584 | 0.1735 / 0.2547 / 0.2818 |
| Horizontal PDF UA2 | 4.0216 / 6.5073 / 12.9617 | 3.9781 / 5.6637 / 7.0669 | 0.1420 / 0.2303 / 0.3163 | 0.1745 / 0.2915 / 0.3346 |
| Vertical HTML | 0.1062 / 0.2578 / 0.7182 | 0.0734 / 0.1735 / 0.4139 | 0.1089 / 0.1296 / 0.1650 | 0.1735 / 0.1773 / 0.2069 |
| Vertical Flow HTML | n/a | n/a | 0.0040 / 0.0041 / 0.0057 | 0.0043 / 0.0043 / 0.0044 |
| Vertical Flow EPUB | 0.7855 / 1.2326 / 1.3578 | 0.7314 / 1.3753 / 2.1221 | 0.0655 / 0.0677 / 0.0686 | 0.0669 / 0.1021 / 0.2562 |
| Vertical Fixed EPUB | 0.4765 / 0.7575 / 1.0192 | 0.5013 / 1.2271 / 2.0281 | 0.6260 / 0.8238 / 1.1562 | 0.8912 / 1.1384 / 1.3385 |
| Vertical PDF UA1 | 4.4451 / 5.7627 / 6.3209 | 4.5305 / 5.9244 / 7.0122 | 0.1414 / 0.2244 / 0.2810 | 0.1809 / 0.2144 / 0.3205 |
| Vertical PDF UA2 | 5.2260 / 13.0155 / 25.6005 | 4.1191 / 5.5189 / 6.1982 | 0.1412 / 0.1547 / 0.2653 | 0.1761 / 0.3632 / 0.5563 |

The native harness records allocation requests including reallocations
and requested bytes for the middle sample ordered by request count
then bytes. File sizes are the actual encoded lengths. Arrows run
from c8d8747c4 to b0755e005.

| Edition | Requests | Requested bytes | File bytes |
|---|---:|---:|---:|
| Horizontal HTML | 136 → 147 | 300,024 → 423,576 | 25,502 → 32,478 |
| Horizontal Flow HTML | 69 → 69 | 9,399 → 9,399 | 2,536 → 2,536 |
| Horizontal Flow EPUB | 319 → 319 | 497,256 → 497,256 | 3,430 → 3,430 |
| Horizontal Fixed EPUB | 423 → 434 | 780,107 → 894,492 | 13,356 → 15,980 |
| Horizontal PDF UA1 | 467 → 643 | 637,236 → 672,822 | 13,760 → 17,277 |
| Horizontal PDF UA2 | 469 → 645 | 633,285 → 668,839 | 12,977 → 16,684 |
| Vertical HTML | 136 → 147 | 299,650 → 422,469 | 25,665 → 32,546 |
| Vertical Flow HTML | 69 → 69 | 9,393 → 9,393 | 2,534 → 2,534 |
| Vertical Flow EPUB | 319 → 319 | 497,255 → 497,255 | 3,429 → 3,429 |
| Vertical Fixed EPUB | 423 → 434 | 779,488 → 893,287 | 13,351 → 15,945 |
| Vertical PDF UA1 | 468 → 648 | 640,569 → 672,889 | 13,805 → 17,550 |
| Vertical PDF UA2 | 470 → 650 | 636,618 → 668,906 | 13,022 → 16,957 |

For horizontal UA-1, the median export takes 0.0344 ms longer,
uses 176 more allocation requests and writes 3,517 more bytes. The
fixed EPUB adds 2,624 bytes horizontally and 2,594 vertically. Flow
HTML and reflowable EPUB already contained the semantic readings.
Their bytes and allocation counts stay fixed. Comparing the medians
alone would reward the old PDF and fixed page for dropping every
pronunciation. These figures do not predict book throughput or the
time to display a page in a reader.

## Part opening controls before #2533

[Recorded comparison](baseline/composed/part-pages.json) at f320bba85.
The original pair of 1.x builders produces identical geometric traces.
Rust matches six of 69 valid documents, the ordinary page and five
hidden-divider cases. There are 215 sheets, 64 explicit openings,
65 design elements, 290 lines, 99 markers and 286 block ranges. Chapter 10 of
the guide in the composed corpus has a separate 156 mm top
margin and a 66 mm bottom margin on 280 mm paper. Using the book's
32.6 mm margins changes its available height from 685.039370 to
2,537.007874 px. The controls include empty and repeated dividers,
a two-column continuation, both sides of facing sheets, writing
direction, page cuts, inherited titles, palettes and list markers.

One deliberately preserved invalid input uses `layoutType: "triple"`.
1.x treats it as double columns. Rust returns a configuration error.
The supported three-column spelling uses `layoutType: "multiple"` and
`columnCount: 3`. It has a separate digest, leaving every original
control intact. The verifier checks the original UTF-8 bytes except
for timing arrays. The astral-source example has a known missing
glyph in the test font. Its UTF-8 byte and UTF-16 offsets differ.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 \
    node rust/migration/composed/part-pages.mjs --measure > "$out/$backend" || exit 1
done
(cd rust && cargo build --locked --offline --release --no-default-features \
  -p postext-engine --example part_pages)
PATH="" rust/target/release/examples/part_pages --measure \
  < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/part-pages.py "$out/wasm" "$out/native" \
  "$out/rust" --report "$out/differences.json"
```

Omit both `--measure` flags for a geometry replay. JSON is used by
the test driver only. The report compares each field in full to
1e-8 px, recording its first differing coordinate per case. The
native example uses the balanced column's `flow_bounds` and the
public exchange coordinates. Fonts are the nine CLI faces, loaded
before timing. The JS timer includes document construction. The
native capture separates opening, composition, first delivered page
and an alternating edit from Foundations to New shores and back.
Each update is checked against an independent full build of that
revision. Timed runs use five warmups then 101 samples. The native
report includes allocation requests, requested bytes and which
pages were redrawn. In the before-odd control the native title edit
invalidates nothing because the title is absent in both revisions.

On this first run the M4 also encoded video. The one-minute system
load was 86 near the JS run and 33 for Rust. For before-odd the
observed p50 / p95 / p99 in ms were 1.6904 / 23.2648 / 47.5611 for
1.x WASM, 1.7958 / 13.7238 / 25.7596 for 1.x with the Node addon and
0.2298 / 0.7580 / 2.6099 for native composition. Keep this noisy
capture as evidence of the original omissions. Use adjacent quiet
runs of both native binaries for a performance comparison.
## Reading queries and previews in #2531

[Measured replies](results/composed/reading-timing.ndjson) for
560757448 with the preceding inputs, machine, runner and 101-sample
protocol. Use the original reference as the fourth argument.

```sh
node rust/migration/composed/reading-timing.mjs "$WASM" "$ADDON" "$out/after.ndjson" \
  rust/migration/baseline/composed/reading-timing.ndjson
```

| Query | Horizontal WASM | Horizontal Node addon | Vertical WASM | Vertical Node addon |
|---|---|---|---|---|
| Plain line | .0077 / .0097 / .0190 | .0056 / .0058 / .0060 | .0069 / .0073 / .0159 | .0054 / .0056 / .0057 |
| Readings alone | .0380 / .0912 / .1252 | .0277 / .0282 / .0400 | .0376 / .0398 / .0456 | .0320 / .0355 / .0376 |
| Detailed line | .0789 / .0881 / .1402 | .0566 / .0604 / .1191 | .0760 / .0836 / .1477 | .0568 / .0590 / .0649 |
| Detailed page | .3365 / .7797 / .8256 | .2349 / .3518 / .4195 | .3144 / .3604 / .4230 | .2318 / .2617 / .3185 |
| Preview | .0683 / .0767 / .0828 | .0429 / .0492 / .0563 | .0617 / .0724 / .2216 | .0418 / .0477 / .0746 |

Times in ms, p50 / p95 / p99. All 16 original page and line
digests still match with only `readings` and `readingIndex` stripped.
Plain lines retain their byte counts. Detailed lines now include
three readings and grow to 5,827 / 5,637 bytes. Their medians
roughly double. The dedicated query returns 2,611 / 2,559 bytes
and avoids transferring the base glyphs. Detailed pages cost more
as well, reaching 15,390 / 14,956 bytes. The preview now returns
2,630 / 2,565 bytes and a changed pronunciation without committing
the edit. A previous refusal cannot serve as a latency comparison.
These are warm, synchronous session calls. Browser scheduling,
painting and transport between threads are outside this sample.
## Additional opening and manual break controls for #2533

[Independent extension](baseline/composed/part-extended.json) on
the same pre-migration binary. Add `--extended` to the two JS calls
in the part opening recipe. The checker verifies the original 69
rows, the three-column row and the 58 additional traces against
three independent digests. Measurements still use the same six
titles. Across both hosts 127 documents have a layout accepted
by both engines, eight of them matching in full before migration.
The 376 sheets include 105 openings, 106 design blocks, 636 lines,
144 markers and 632 source intervals.

The additional cases separate an authored page break from a break
introduced by the book or a part. In a two-column frame of 210 px
with 16 px leading, one to 25 short paragraphs followed by a manual
break keep the entire height. With an automatic part boundary the
same text balances, reaching 208 px for 25 rows. They also cover
number restarts through parity blanks and empty dividers, first
frames taller than ordinary columns, inherited and hidden marks,
custom lists, an empty title, wrapped text, clipping, palettes,
running text and substitutions in several numeral systems.

The original `trim` input uses bare numbers for bleed and mark offset.
The 1.x builder emits nonfinite positions, serialized as `null`.
The new `crop` input specifies point dimensions and finite marks.
The original `number` input has `start`, which 1.x ignores. The series
cases use `startAt`. Both inputs remain in the comparison. The
`vertical-lr` extension uses the horizontal fallback in 1.x, as in
the earlier frame controls. Report these differences individually.

## Part publication control for #2533 and #2494

[Measured before opening support](baseline/part-publication.json)
using the engine at 0bf28dd49 plus the `--parts` driver and
[book](part-book.json) from this change. Build an archived copy of
that Cargo workspace with the new driver, fixtures and the same
`apps/web/public/fonts/Lora-Regular.ttf`. Run from the repository
root with the three built 1.x packages and both engine backends.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 node rust/migration/contents-book.mjs \
    "$out/$backend" --parts > "$out/$backend.json" || exit 1
done
(cd rust && cargo build --release --locked --offline --no-default-features \
  --features pdf -p postext-engine --example contents_publication)
PATH="" rust/target/release/examples/contents_publication "$out/rust" \
  --parts > "$out/rust.json"
python3 -B rust/migration/part-publication.py "$out/wasm" "$out/native" \
  "$out/rust" --report "$out/report.json"
```

Five warmups and 101 writes per retained document and format on the
32 GiB M4. The comparison pins the input and both sets of five 1.x
files. Decode each PDF in MuPDF, follow its physical and tagged
links, inspect real text, baselines, colors, panels and outline.
Rasterize each page at 72, 144 and 288 dpi. Read the spine in OPF
order, resolve both navigation and in-document links in each EPUB,
check visible text and inspect the fixed HTML. Each host produces
the same five byte strings. The physical book has an index, a
parity blank, two opening pages and two ordinary pages. Its
outline nests chapters under parts while the individual chapter
and part headings remain H1. Preserve these as separate tests.

The original Rust result has one page, omits both titles, routes
all four annotations to the same sheet and exposes two navigation
entries. The UA1 PDF median of 0.1643 ms measures this incomplete
artifact. The matching 1.x builders take 8.0663 ms (WASM) and 7.8674
ms (addon) for the full book. Comparing these numbers as a speedup
would credit Rust for dropping content. The report retains p95, p99,
lengths, native allocation counts and requested bytes as well.

## Measured opening bands and title edits (#2533)

[Original Rust binary](baseline/composed/part-measured.json)
and [opening implementation](results/composed/part-measured.json).
The host traces are common to both runs. Follow the part opening
recipe above with `--extended --measure` for each 1.x build, then
`--measure` for Rust and `--check-reviewed` on the new comparison.
The original comparison must run without that flag. Its eight
matches document what the old binary omitted. A second capture
keeps the first, heavily loaded run separate. This series used the
same 32 GiB M4 with a one-minute system load below four when the
native samples began. Five warmups and 101 measured calls per case.
Times in ms as p50 / p95 / p99.

| Document | Build with WASM | Build with addon | Native composition | Native title edit |
| --- | --- | --- | --- | --- |
| before-odd | 0.4524 / 1.5731 / 2.1029 | 0.4060 / 0.7178 / 1.6486 | 0.2615 / 0.3733 / 0.4973 | 0.0424 / 0.0678 / 0.0945 |
| empty | 0.1840 / 0.3231 / 0.5303 | 0.1737 / 0.2317 / 0.3222 | 0.2064 / 0.4822 / 0.6195 | 0.0313 / 0.1102 / 0.1768 |
| hidden | 0.4121 / 0.7682 / 3.2955 | 0.3372 / 0.4609 / 2.3012 | 0.1851 / 0.3110 / 0.4458 | 0.0072 / 0.0157 / 0.0246 |
| styled | 0.3531 / 0.7027 / 1.2778 | 0.3452 / 0.4938 / 0.6814 | 0.2485 / 0.3297 / 0.4073 | 0.0408 / 0.0514 / 0.0904 |
| long | 0.6018 / 0.7906 / 3.9853 | 0.6010 / 0.9517 / 1.0586 | 0.3033 / 0.3640 / 0.3897 | 0.0442 / 0.0579 / 0.0675 |
| design | 0.2899 / 0.3708 / 0.7000 | 0.3041 / 0.4308 / 0.7212 | 0.2712 / 0.3347 / 0.5235 | 0.0608 / 0.0752 / 0.0896 |

Every measured title edit alternates `Foundations` and `New shores`
and compares pages and diagnostics against an independent fresh
build. All 606 match. These are small, retained, in-process
documents. Opening, first page, allocation calls, requested bytes
and affected pages are separate entries in the reports. The
designed edit uses 1,390 requests for 153,748 bytes, recomposes
three pages and reuses one. The long title edit touches four and
reuses one. No body paragraph needs measuring again. The earlier
implementation reported zero damaged pages and reused one for each
case, including the visible ones it did not draw. That smaller cost
is not a usable edit baseline. The long-book and mixed reference
tests remain necessary.

## Part publication after placing the index and hierarchy (#2494 and #2533)

[First run](results/part-publication-load.json) and
[repeat](results/part-publication.json) on the same book, faces,
retained-document procedure and hardware as the
[original control](baseline/part-publication.json). Append
`--require-pixels` to the part publication checker. It also
requires the structural and physical comparisons to pass. The
first native run had a system load near 7.6. For the repeat it
was close to 3.5. Both use the implementation with placed rows.
The final release build, including explicit leader and forced
break support, produced the same six files byte for byte. The
times below are for the repeat, p50 / p95 / p99 in ms.

| File | 1.x with WASM | 1.x with addon | Direct native |
| --- | --- | --- | --- |
| ua1-book.html | 0.2101 / 0.5801 / 1.1004 | 0.1397 / 0.3951 / 0.7645 | 0.2117 / 0.3880 / 0.4223 |
| ua1-flow.epub | 2.1261 / 3.0307 / 3.1939 | 1.7875 / 2.3504 / 2.4602 | 0.0753 / 0.1405 / 0.1968 |
| ua1-fixed.epub | 0.9496 / 1.2375 / 1.4403 | 0.7929 / 0.9948 / 1.0328 | 1.8710 / 5.2130 / 5.7343 |
| ua1-book.pdf | 9.4536 / 13.4106 / 15.8688 | 10.5780 / 15.3491 / 19.1438 | 0.2398 / 0.3291 / 0.3974 |
| ua2-book.pdf | 9.3367 / 11.7832 / 12.5243 | 9.6605 / 21.0725 / 32.4470 | 0.2334 / 0.3089 / 0.3586 |

The fixed EPUB has a higher median on the native path in both
runs. Its p99 changes from 13.9425 to 5.7343 ms. This result
warrants looking at the cost of the page artwork and compression.
Reflowable delivery and PDF have lower medians here. The HTML
median is close to the WASM-backed writer and higher than the
addon-backed writer. The writers differ in structure, resources
and size. Read the byte and allocation counts alongside the times.

Both native PDFs match all six physical pages at 72, 144 and
288 dpi, with zero differing RGB samples over 36 comparisons.
All eight rectangles and physical destinations match. Each
native link owns marked content and its own annotation. Four
UA2 rows and annotations point to the correct H1 structure elements.
Both outlines follow the level sequence 1, 2, 1, 2. In each EPUB
four navigation entries and four visible links resolve to the right
content. The two fixed part rows expose the folios in the link
text and the fixed HTML has the same targets. Four veraPDF
profiles passed (UA1, A-2u, UA2 and A-4). Both EPUBCheck runs
reported zero warnings or errors. A check with an assistive reader
and books with clipped or rotated artwork remain separate work.

## Inline code before #2535

[Original measurements](baseline/composed/inline-code.json) with
the engine at ba39dcd7f, the bundled CLI fonts and the three
indicated PDF test faces. Both backends of 1.x produce the same
80 observations, including 144 lines and 150 inline boxes. These
are in-memory documents at 72 dpi. Check 75 original controls,
four explicit frame contents and a fifth added case with the
1.x math engine initialized. The earlier formula control retains
the original placeholder, including the warning on stderr.
The 1.x captures use the same order and the same two source hashes.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 \
    node rust/migration/composed/inline-code.mjs --measure > "$out/$backend" || exit 1
done
(cd rust && cargo build --locked --offline --release --no-default-features \
  -p postext-engine --example inline_code)
PATH="" rust/target/release/examples/inline_code --measure \
  < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/inline-code.py "$out/wasm" "$out/native" \
  "$out/rust" --report "$out/differences.json"
```

Omit both `--measure` flags for a geometry replay. Use `--require`
for strict parity. Absolute tolerance is 1e-8 layout pixels. The
script reports the first difference per field in every case. The
line content agrees for 66 controls and the source ranges agree
for 68. Only the two controls without styled examples match in
full. Record both unfilled slots and missing glyphs separately.
The original native path ignores the inline style.

On the M4 with Node 24.22.1 and Rust 1.99.0, use five warmups and
101 samples each for nine documents. The 1.x build clock includes
opening and composition. Rust separates those stages and records
the first page progress event, allocations and work counters.
In a session replace the first `echo` with `print` and back.
All 909 measured updates must match the corresponding fresh
pages and diagnostics. Projection and equality checks are outside
the timed regions. Native composition of 32 occurrences costs
0.2516 / 0.5010 / 0.6479 ms at p50 / p95 / p99. Its first-word
edit costs 0.0648 / 0.1735 / 0.2043 ms with 372 allocation
requests and 175,040 requested bytes at the median. WASM and
Node addon builds have medians of 0.4006 and 0.3913 ms.
The absent native work makes this an incomplete baseline.

## Line positions before #2536

The [position capture](baseline/composed/loose-lines.json) adds
116 controls to the inline-code input, with separate digests and
a separate comparison. It follows the initial integration of
shaped code words in the native engine, before changing whitespace,
callout defaults or loose line placement. Use `--placement` on all
three commands that produce data and on the Python verifier in
[the preceding recipe](#inline-code-before-2535). Each host runs
15 timed cases. Keep `--measure` for timings, or omit it throughout
for a geometry-only check. The first 80 controls retain their
own [initial result](results/composed/inline-first.json).
The 1.x display list provides the origin after space adjustment and
direction. A sum of logical segment widths answers a different
question. Check separately the 439 lines, actual placement of 277
labels or words, tracking, space ratios and 79 loose line warnings.

WASM and the addon agree on all cases. Rust matches every field in
85 of 196 controls. At 60 pt the word “now” starts 15.72 pt too far
along the first line. Both engines have the same 44.28 pt natural
width. Rust applies the 7.55 ratio which 1.x retains for reporting.
Extra justification tracking in a second control reduces that
ratio to 6.5. In both cases the intended position is 41.964 pt.
At 49.07 pt the ratio remains below 3. At 49.09 it exceeds 3.

On the M4, five warmups then 101 samples per operation gave
0.2173 / 0.2229 / 0.2295 ms for native composition of the 60 pt
plain case and 0.0180 / 0.0184 / 0.0218 ms to edit the first word.
The equivalent build medians were 0.1791 ms with WASM and 0.1680
with the Node addon. Native editing requested 31,213 bytes in
250 allocations at p50. All 1,515 edits were checked against fresh
pages and diagnostics. The initial inline implementation reuses
shaped text. Its 32-expression control still requests 456 allocations
and 210,052 bytes per median edit, including duplicated outlines.

### Reuse of identical inline geometry (#2535)

Compare the [previous binary](results/composed/inline-contour-before.json)
at 5711fb469 and [shared contours](results/composed/inline-contour-after.json)
on the unmodified 80-case input in two consecutive release runs.
Each output field, including the floating-point widths, and all
diagnostic codes agree exactly between Rust builds. Recheck with the
same procedure as [the initial capture](#inline-code-before-2535).

A paragraph that prints the same literal 32 times needs 394 allocation
requests for an edit, down from 456. Requested bytes fall from 210,052
to 184,284. Opening, text offsets and glyph positions stay independent
of the contour. The 101 edit times at p50 / p95 / p99 are 0.0604 /
0.0618 / 0.0679 ms before sharing and 0.0603 / 0.0627 / 0.0679 ms
afterwards. This is a measurable allocation reduction. The times
do not establish a latency improvement.

### Natural spaces and inherited callouts (#2535, #2493)

Repeat the [placement run](#line-positions-before-2536) with the
same references after contour reuse, source-aware whitespace folding
and Note inheritance. The [observations](results/composed/inline-note.json)
include both a body and a named frame. For the body, 101 direct edits
of the factory Note take 0.0068 / 0.0082 / 0.0097 ms at p50 / p95 /
p99, with 87 requests for 18,375 bytes at the median. In the frame
the figures are 0.0333 / 0.0530 / 0.0615 ms and 922 requests for
94,040 bytes. In the original capture these requested 143 and 1,131
allocations respectively. Several changes separate these observations.
Use them as reproduction points for placement and edit work.

### Placed warning index before #2536

Use `plain-line-60` from the [placement capture](#line-positions-before-2536).
Repeat its paragraph once per explicit page and alternate `echo` and
`echoing` on the middle page. Six warmups precede 101 edits. Query
the count, last item and entire slice on each new snapshot and
compare all pages and findings to an independent composition outside
the timed calls. Each process also records one initial composition.
The [pre-change result](baseline/composed/line-findings.json) uses the
engine from e9aaee603. Neither edition produced any loose-line
warnings then. Zeroes for empty queries are below clock resolution.
At 5,000 pages edit p50 / p95 / p99 was 0.0262 / 0.0360 / 0.0438 ms,
with 395 requests and 46,548 bytes at p50 on the same M4 machine.

From `rust` set `reference` to the 196-case WASM reference stream.
All times are in milliseconds. Each triple is p50, p95 and p99.
The four work values are damaged regions, measured paragraphs,
recomposed pages and reused pages.

```sh
cargo build --offline --locked --release --no-default-features \
  -p postext-engine --example line_findings
for n in 100 500 1000 5000
do
  grep '"key":"plain-line-60"' "$reference" |
    PATH="" target/release/examples/line_findings "$n" 101
done | python3 -B migration/composed/line-findings.py
```

### Placed warning index after #2536

With the [same procedure](#placed-warning-index-before-2536), all 404
editions match fresh pages and diagnostics. The [four sizes](results/composed/line-findings.json)
alternate one finding per sheet and a single clean sheet in the
middle. Only that page changes. At 5,000 pages edit p50 / p95 /
p99 is 0.0330 / 0.0587 / 0.0744 ms. This includes maintaining the
index. Median allocations are 396 requests and 46,468 bytes. The
previous edition missed all findings and took 0.0262 ms at p50.
The last diagnostic costs 0.0007 / 0.0022 / 0.0030 ms. Requesting
all current diagnostics once after each edit costs 1.0481 / 1.2625 /
1.5497 ms. The latter includes building the English messages and
resolving the current source for each placed line.

In the [same release workload as the original placement capture](results/composed/loose-lines.json),
the 60 pt plain case has a 0.2282 ms median native composition
and a 0.0186 ms median edit. The corresponding 1.x compositions
took 0.1791 ms with WASM and 0.1680 ms with the addon. This is a
cost for this case on a warm font library. It does not include
rendering, bindings to the new engine or publication.

### Overwide words before #2537

The [capture at 5b8651898](baseline/composed/forced-words.json) uses
the same toolchain and fonts as [inline code](#inline-code-before-2535).
From the repository root, with the original TypeScript package and
addon built, write to fresh files in `$d`.

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" POSTEXT_THREADS=1 node \
    rust/migration/composed/inline-code.mjs --forced --measure > "$d/$be"
done
(cd rust && cargo build --offline --locked --release --no-default-features \
   -p postext-engine --example inline_code)
PATH="" rust/target/release/examples/inline_code --forced --measure \
   < "$d/wasm" > "$d/engine"
python3 -B rust/migration/composed/inline-code.py \
   "$d/wasm" "$d/native" "$d/engine" --forced --report "$d/report.json"
```

Both hosts agree on 240 documents, 1,367 lines and 1,633 printed
runs. Their timing-free capture is pinned independently of the
other two corpora. Direct Rust matches all five fields in 118
documents. 167 agree on the words, 167 on source ranges, 130 on
line boxes, 149 on display runs and 205 on justification.
Each of 11 timed cases checks 101 edits against fresh results.
With a 200-letter sequence of alternating A and V in 31 pt, the
host medians are 0.6166 ms (WASM) and 0.5840 ms (addon). Native
composition takes 1.9056 / 1.9510 / 2.0266 ms and an edit takes
1.0695 / 1.1075 / 1.1500 ms with 1,983 allocation requests for
233,433 bytes at p50. This case also has different breakpoints.

### First plain word fitting pass (#2537)

The [first implementation](results/composed/forced-fit.json)
uses the [same test](#overwide-words-before-2537). For 200 alternating
letters, release composition p50 / p95 / p99 falls to 0.3393 / 0.3454 /
0.3511 ms. Edit cost falls to 0.1221 / 0.1248 / 0.1298 ms with
1,710 requests for 112,705 bytes at p50. Both the new breaks and
the removal of repeated whole-suffix shaping affect these figures.

For `ToffeeOffice` repeated eight times, the 96-grapheme ceiling
admits full prefix reshaping. The new native median is 1.2738 ms
for composition and 0.1468 ms for an edit, up from 0.3997 ms and
0.0543 ms. One more letter uses pair context. The 97-grapheme
median is 0.2780 and 0.0490 ms. Both host comparisons reuse warm
measurement caches. Native independent compositions start with
a new worker and repeat the measurements. The edit test reuses
the same worker.

### Reuse existing scalar word measurements (#2537)

The [next capture](results/composed/forced-cached.json) uses the same
inputs and worker lifetime. On the 96-grapheme case, edit p50 / p95 /
p99 is 0.0366 / 0.0389 / 0.0421 ms. The median now costs 460
requests for 49,929 bytes versus 1,034 and 64,055 bytes. Cold
composition still performs all prefix shapes at 1.2487 ms p50.
The 200-letter edit takes 0.0935 / 0.0960 / 0.1068 ms with 912
requests for 99,339 bytes. On the short control the request count
falls from 202 to 180 but median edit time increases from 0.0109
to 0.0162 ms.

All 240 text, source, spacing and printed-run projections and the
native finding codes agree exactly between Rust builds. In 163
box coordinates, scaling the summed design units instead of scaling
each glyph before summing changes rounding by at most 1.14e-13 px.
The cache applies only to covered horizontal ASCII letters with
level zero. Other words keep the general grapheme measurement path.

### Overwide figures before #2538

Use the [overwide word procedure](#overwide-words-before-2537) with
`--numbers` in place of `--forced` in all three commands. The
[pre-change result](baseline/composed/forced-numbers.json) uses the
engine from ffc6c5e7a. The two 1.x hosts agree on 262 documents
including 698 body lines, 60 overflowing body numbers, 72 table cells
and 82 number warnings in total. The direct path lacked numeric
warning fields. Its initial projection represents these as empty
and checks every word, width, source range and cell. Only 149
documents match all fields. A 36 pt measure divides the 19 digits
into four apparent values.

With the plain 19-digit figure, 101 release compositions take
0.2932 / 0.4508 / 0.5579 ms at p50 / p95 / p99. Native median edit
cost is 0.0218 ms and 275 requests for 21,635 bytes. The original
WASM and addon composition medians are 0.2597 and 0.2355 ms. On
the 160 pt table without hyphenation, composition costs 0.3029 /
0.3173 / 0.3395 ms. The timed edit changes the paragraph above
the table. All 1,111 edits compare with independent compositions.

### Placed numerical overflow (#2538)

Repeat the [figure comparison](#overwide-figures-before-2538) with
the new native executable. For the [declared face run](results/composed/numbers-declared.json)
append `--declared` only to the engine executable invocation. Keep
the [default policy run](results/composed/numbers.json) separate.
Both use exactly the same host files. Each verifies 1,111 edits.

At 36 pt the plain 19-digit figure now fits one intact overflowing
run. The default median edit cost falls to 95 requests for 11,469
bytes and 0.0088 ms. The high percentiles rise to 0.0643 / 0.1405
ms. Median independent composition takes 0.2160 ms but the p95 and
p99 are 0.6738 and 0.8575 ms. On the 160 pt nonhyphenating table
the median composition stays close at 0.3041 ms. The evidence
supports a reduction in allocated bytes on the plain case. It does
not establish an across-the-board latency improvement.

### Identifiers and authored spaces before #2539

Run the [overflow procedure](#overwide-words-before-2537) with
`--joints` in place of `--forced` in all three commands. The
[pre-change result](baseline/composed/word-joints.json) uses the
engine from 494991594. The two 1.x hosts agree on 369 documents,
1,173 lines, 2,505 display runs and 95 linked runs. Direct Rust
matches 131 whole documents, 224 sets of words, 230 sets of source
intervals, 228 sets of boxes, 135 sets of runs, 257 sets of spacing
and 347 sets of links. The latter includes 347 documents without
links. Each of the 22 linked documents differs in at least one
run boundary or position.

At 55 pt a URL composition takes 0.3567 / 0.4207 / 0.4772 ms
natively. The 1.x WASM and addon medians are 0.2251 and 0.2347 ms.
Native editing takes 0.0380 / 0.0458 / 0.0597 ms with 545 requests
for 62,128 bytes at p50. The DOI in a link takes 0.1966 ms to
compose and 0.0129 ms to edit at p50. All 1,010 edits are checked
against fresh composition and warnings.

### Native identifier breaks and measured segments (#2537–#2539)

The [identifier pass](results/composed/addresses.json) at
e18771499 matches 268 of 369 documents against both original
hosts. All 143 controls for web addresses, DOI labels and their
lookalikes now agree, including the 22 with destinations. Each
uses nine widths and two frame controls per label. All 95 linked
intervals agree in label, horizontal position, advance, line and
target. The general breaker restores kerning in a chunk spanning
several joints. The plain word walker can fit a word containing
a word joiner when no line can hold the whole word.

Use the same commands again after decision 158. Add `--segments`
to the Rust invocation only, once with `--joints` and once with
`--forced`. Run both again without `--segments` for the separate
glyph-run observation. The source documents, 1.x captures, hash
checks, equality function and tolerances stay the same.

| Input | Whole documents by glyph run | Whole documents by measured segment |
| --- | ---: | ---: |
| Identifiers, spaces and controls | [174 / 369](results/composed/joints-runs.json) | [279 / 369](results/composed/joints-segments.json) |
| Overwide words | [222 / 240](results/composed/forced-runs.json) | [234 / 240](results/composed/forced-segments.json) |

The two views answer different questions. One physical run
can paint an entire address. Its 1.x segments retain separate
intervals at the unused joints. Comparing the physical run
itself to those intervals leaves 18 link projections different.
The measured segments reproduce all 95 intervals. Both views
have the same line text, ranges and boxes. A separate Rust test
checks identical glyph IDs, clusters and origins for `office`
with and without an authored discretionary inside the ligature.
The soft hyphen at 24 pt now leaves room for its own mark.
All 240 overwide documents agree on text, source and spacing.
The six Arabic fallback differences in boxes and paint remain.
The 90 remaining identifier-suite differences involve spaces.

At 55 pt the address case takes 0.3019 / 0.3142 / 0.3170 ms
to compose and 0.0183 / 0.0187 / 0.0224 ms to edit with the
segments retained. Edit requests drop from 545 for 62,128 bytes
to 282 for 27,792 bytes. Median composition still exceeds both
warmed 1.x hosts. For the linked DOI the median edit changes
from 0.0129 ms before the address pass to 0.0091 ms in that
pass and 0.0100 ms with the measured intervals. The latter
costs 170 requests for 17,698 bytes against 162 for 17,339.
Its median independent composition rises from 0.1966 to 0.2183 ms.
Each view compares all 1,010 timed identifier edits and 1,111
overwide edits with fresh native pages and diagnostics.

### Fixed character spaces in unformatted words (#2538–#2540)

Use [the same controls](#identifiers-and-authored-spaces-before-2539)
with `--segments` on the Rust command and `--corrected-spaces`
on the verifier for 1.x after ccd61ad56. The native run matches
[351 / 369](results/composed/spaces-original.json) against the original
capture and [354 / 369](results/composed/spaces.json) against the two
corrected hosts. The difference is exactly six [source intervals](CONFORMANCE.md#printed-spaces-at-a-forced-word-split-2540).
Every remaining difference involves U+3000 (#2541). Keep its
ideographic line-end behavior separate from the word spaces.
All 95 linked intervals agree. The earlier 31 greedy cases,
72 obstructed layouts, 99 ribbon cases, 108 linked frame and
72 split wrap cases still match both 1.x hosts.

The [default number run](results/composed/space-numbers.json)
agrees on all 262 sets of words and source intervals and 254
complete documents. Eight glyph-coverage differences remain.
With [declared faces](results/composed/space-numbers-declared.json)
all 262 documents agree including every preflight finding. As
before this mode deliberately permits a missing glyph in the
declared face. Keep the registered fallback as the default.

For `digit-55` the native edit p50 / p95 / p99 changes from
0.0184 / 0.0208 / 0.0251 to 0.0198 / 0.0203 / 0.0235 ms.
The median allocation count rises from 257 to 270, while the
requested bytes drop from 31,917 to 31,077. Full composition
takes 0.2036 / 0.2075 / 0.2101 ms against warmed host medians
of 0.0818 ms (WASM) and 0.0870 ms (addon). The frame edit
takes 0.0204 / 0.0208 / 0.0220 ms. These are small corrections
to the layout. They do not establish a general speed gain.
All 1,010 timed joint edits and 1,111 timed number edits per
face policy agreed with independent native results.

### Hanging spaces before #2541

Run [the overwide word comparison](#overwide-words-before-2537)
using `--hanging` in place of `--forced` on all three commands.
The Rust probe also queries both caret affinities around each
U+3000, calls hit testing at each returned point and selects
the source interval. The timed loops measure composition and
editing separately from these additional queries.

The [original result](baseline/composed/hanging.json) compares
9d8cb8eac with the WASM and addon hosts. All 176 host documents
agree, including 543 lines, 1,033 runs, 772 stops, 772 hits and
386 selections. Eleven documents have a negative ordinary word
space. Direct Rust matches 16 documents completely, 117 sets of
words, 125 source and box projections, 16 paint projections, 139
spacing projections, 16 sets of stops and selections and 131 sets
of hits. The eight CJK controls already agree.

At 48 pt, `plain-48-justify-best` takes 0.1973 / 0.2207 / 0.2690
ms for native composition and 0.0111 / 0.0126 / 0.0196 ms for
an edit (128 allocation requests for 14,851 bytes at p50).
Warmed 1.x host composition medians are 0.2371 ms and 0.3260
ms. The hosts were sampled under concurrent load. Use these as
a record of this trial. Do not rank implementations from it.

### Native line ends with fallback fonts (#2541 and #2542)

Follow the [original procedure](#hanging-spaces-before-2541) on
both hosts, including `--measure`. Keep the 176 original documents
for input to both Rust programs. Use `--corrected-hanging --require`
in the independent Python comparison on the current hosts.
[All 176 pass](results/composed/hanging.json) including both
positions of each U+3000. That projection verifies lines, runs,
spacing and editing geometry. The Noto Serif JP fixture still
reports missing glyphs on eight Japanese controls. The diagnostic
codes are recorded separately. Matching metrics do not establish
full font coverage.

The first version of the native change reduced the median number
of allocation requests from 128 to 124 but took 0.0116 ms at p50
to edit `plain-48-justify-best` compared with 0.0108 previously.
Measure the hanging advance once on the single-style path. Supply
shaped exceptions on the first optimal trial and avoid a known
impossible fit of a whole word. The [paired result](results/composed/hanging-pairs.json)
uses two optimized binaries on the same Apple M4, five runs
per version in alternating order and 101 measured operations
per run. The old program is from 594d58713. Set `before` and
`after` to the two binary paths and `input` to the WASM capture.

```sh
out=$(mktemp -d)
for i in 1 2 3 4 5
do
  order="before after"
  if [ $((i % 2)) -eq 0 ]; then order="after before"; fi
  for version in $order
  do
    program=$before
    if [ "$version" = after ]; then program=$after; fi
    PATH="" "$program" --hanging --measure < "$input" > "$out/$version-$i" || exit 1
  done
done
python3 -B rust/migration/composed/paired-edits.py --before "$out"/before-* --after "$out"/after-*
```

Nearest-rank p50, p95 and p99 in milliseconds for the 48 pt
plain line, pooled within each binary. Check the individual
edit medians as well as the pooled figures.

| Operation | Earlier | Current |
| --- | --- | --- |
| Optimal composition | 0.18754 / 0.20221 / 0.21208 | 0.18296 / 0.20246 / 0.24179 |
| Optimal edit | 0.01046 / 0.01104 / 0.01396 | 0.01029 / 0.01217 / 0.01542 |
| Greedy edit | 0.01025 / 0.01050 / 0.01288 | 0.00913 / 0.01017 / 0.01771 |

Median edit allocation requests fell from 128 to 121 with the
optimal breaker and to 114 with greedy breaking. Requested bytes
changed from 14,851 to 15,343 and 14,791 respectively. Composition
on the two current 1.x hosts took 0.2408 and 0.2396 ms at p50
for the optimal sample. These short probes show higher tail
latency on several operations and small changes in the median.
They give no general speed guarantee for books or other machines.

### Stand-alone and trimmed spaces before #2543

Repeat the [hanging comparison](#hanging-spaces-before-2541) with
`--hanging --edges` on the Node commands and verifier and just
`--hanging` on Rust. Omit timing flags. Use Rust c0732c7be to
recreate the [baseline](baseline/composed/detached-space.json).
The original 176 controls remain separate. Both 1.x hosts agree
byte for byte across 12 samples, 21 widths, justified and right
alignment and both breakers. The 1,008 documents include 2,890
lines, 5,424 painted intervals, 4,200 caret edges and 2,100
selected gaps. The strict comparison fails on 200 documents.
Rust matches 984 word projections, 956 source projections, 984
sets of boxes, 915 sets of painted advances, 964 spacing sets,
944 stop projections, 923 hit projections and 948 highlight sets.

Keep the differences grouped by the original sample name.
A trimmed final U+3000 accounts for 84 documents. A separate
space immediately following an ASCII space accounts for 48.
Soft hyphens account for 45, a longer word for 12, shorter and
double spaces for four each, a space before a word separator
for two and an 85 pt justified edge for one. The last click is
a few units of floating-point precision past the box in 1.x.
Compare real paint, source and the actual click independently
even when the preceding solved line widths agree.

### End spaces and linked examples in actual books (#2541, #2535, #2544)

Use the [space](word-ends.json) and [inline code](code-labels.json)
books. Ensure the three host packages are built. The first
[space report](baseline/publication-word-ends.json) and
[code report](baseline/publication-code-labels.json) use the
engine from d97bbd89f with these probes, before publication
changes for #2544. They record source fixtures through the
outputs and compare all files with [two-host pins](baseline/word-publication-hosts.json).
The fixed cuts of EB Garamond, Open Sans and Noto Serif JP are
registered directly. Host measurement checks a deliberately
nonexistent test family while detecting face availability.

```sh
out=$(mktemp -d)
(cd rust && cargo build --release --locked --offline --no-default-features \
  --features pdf,raster -p postext-engine --example contents_publication)
for sample in word-ends code-labels
do
  for backend in wasm native
  do
    dir="$out/$sample-$backend"
    POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 node rust/migration/contents-book.mjs \
      "$dir" --"$sample" > "$dir.json" || exit 1
  done
  dir="$out/$sample"
  PATH="" rust/target/release/examples/contents_publication "$dir" \
    --"$sample" > "$dir.json" || exit 1
  links=""
  if [ "$sample" = code-labels ]; then links=--require-links; fi
  python3 -B rust/migration/word-publication.py "$sample" "$dir-wasm" "$dir-native" \
    "$dir" $links --report "$dir-report.json" || exit 1
  verapdf --format text --flavour ua1 "$dir/ua1-book.pdf"
  verapdf --format text --flavour 2u "$dir/ua1-book.pdf"
  verapdf --format text --flavour ua2 "$dir/ua2-book.pdf"
  verapdf --format text --flavour 4 "$dir/ua2-book.pdf"
  epubcheck "$dir/ua1-flow.epub"
  epubcheck "$dir/ua1-fixed.epub"
done
```

The drivers check byte repeatability during 101 measured writes
per format from the retained document. Rust emits SVG and PNG
too. Both hosts produce the same ten files. For the one-page
code book, PDF/UA-1 takes 0.4777 / 1.0424 / 1.1904 ms p50/95/99
in Rust, 15.1195 / 20.9571 / 26.7467 in 1.x WASM and 13.3333 /
16.3538 / 17.3217 with the addon. Fixed EPUB takes 1.5276 /
1.7169 / 1.7901 ms in Rust, slower than 0.9063 / 1.2549 / 1.4395
and 0.6850 / 0.8375 / 0.9594. The writers differ in structure
and emitted art. Compare their actual files before interpreting
cost. These are export times on an Apple M4 with a warm process.

All eight veraPDF checks passed. Both EPUBs of both books passed
EPUBCheck. The 88 visible letters of the margin sample match
within 0.000016 pt. Both PDF profiles match every RGB channel
at 72, 144 and 288 dpi. Rust preserves the ten U+3000 characters
in extracted PDF text. The 1.x PDFs substitute ordinary spaces.
HTML and EPUB preserve the ten authored full-em gaps.

The code control initially loses both linked examples in both
writers, while an ordinary link survives. Only one of the four
expected annotations appears. Both versions print 228 characters
including two continuations of `fi` ligatures. The largest origin
difference is 0.008854 pt. The 14 native backgrounds stop at
the inset stroke path. The earlier backgrounds reach the outer
edge. There are 3,708 / 7,850 / 13,752 different RGB channels
per profile at the three scales. Test links, ink, selection text
and the actual outlines separately.

#### Linked inline code after #2544

The [link report](results/publication-code-labels.json) records
the corrected 1.x and Rust books. For an independent check keep
the original output directories from ec088eec5 in `$old`.
Use separate directories for the corrected build. The following
command checks the original file digests, including Rust, before
measuring any intentional changes.

```sh
python3 -B rust/migration/word-publication.py code-labels \
  "$out/code-labels-wasm" "$out/code-labels-native" "$out/code-labels" \
  --previous-host "$old/code-labels-wasm" "$old/code-labels-native" \
  --previous-rust "$old/code-labels"
```

The two 1.x hosts agree byte for byte. Both writers recover the
link on `echo` and the two areas of the long command. All four
URI, label and rectangle triples match at 0.0001 pt in both
tagged PDF profiles. Each annotation belongs to one Link with
marked text. The Rust writer uses one Link for the two annotations
of the wrapped label. The 1.x PDF writer uses one Link on each
line. Reflowable books have one link around the full command.
Rust retains the semantic code tags. The older writer uses styled
spans. All eight veraPDF checks and four EPUBCheck runs pass.

Against the original files from each writer, the PDF glyph
traces, extracted text, drawings and all twelve raster comparisons
are unchanged. Removing anchor tags restores the original reader
markup byte for byte. All other EPUB members and the native PNG
and SVG are identical. These tests cover the link correction.
The differences in backgrounds and glyph positions between
writers remain visible under `--require-pixels`.

Times below are milliseconds for 101 exports after five warmups
on the same Apple M4. Each cell gives p50, p95 and p99. The
older writer timings precede a follow-up check for boxes taller
than the line. Repeating the fixture with that adjustment yielded
the same files. No speedup is inferred from separate runs.

| One page | Rust | 1.x WASM | 1.x addon |
| --- | --- | --- | --- |
| PDF/UA-1 | 0.4630 / 0.5795 / 0.6399 | 13.0063 / 15.1970 / 17.5604 | 12.7722 / 14.7694 / 17.0385 |
| PDF/UA-2 | 0.4369 / 0.6401 / 0.6642 | 12.5478 / 13.7900 / 15.3159 | 12.4465 / 13.8060 / 15.6534 |
| Fixed EPUB | 1.5618 / 1.6593 / 1.8248 | 0.7259 / 0.9772 / 1.0538 | 0.6905 / 0.8869 / 1.0030 |

The extra link annotations and their owners raise the native
PDF/UA-1 size from 22,743 to 24,017 bytes and allocation requests
from 721 to 802. Fixed EPUB needs 561 requests, up from 555.
The original 80 measurement and 196 placement inputs and results
on each 1.x host remain byte-identical.

#### Inspecting the frame and the text independently (#2535)

Keep `$linked/code-labels` from 2042732c6 and the three current
output directories from the preceding example. Use PyMuPDF
1.27.2.3 (MuPDF 1.27.2), NumPy, Pillow and Poppler 26.10.0 with
`pdftocairo` available on PATH. Only this test process uses the
additional reader. The Rust writer runs with an empty PATH.

```sh
python3 -B rust/migration/word-publication.py code-labels \
  "$out/code-labels-wasm" "$out/code-labels-native" "$out/code-labels" \
  --require-links --frames-before "$linked/code-labels" \
  --report "$out/contours.json"
```

The [frame report](results/contours-code-labels.json) compares
all 1,344 coordinates of 14 fills and strokes in each profile.
The largest difference from 1.x is 0.0000191 pt. Compared with
the linked Rust book, all strokes are identical, every outer
fill changed and every glyph origin and link owner is unchanged.
Both reflowable outputs are byte-identical. Both EPUBs pass
EPUBCheck. The four native veraPDF checks pass.

| Different RGB channels per profile | 72 dpi | 144 dpi | 288 dpi |
| --- | ---: | ---: | ---: |
| MuPDF before | 3,708 | 7,850 | 13,752 |
| MuPDF after | 60 | 284 | 697 |
| Poppler after | 128 | 38 | 6 |
| MuPDF after, width experiment in memory only | 3 | 3 | 32 |

The 1.x Open Sans subset carries fractional CID widths in `/W`.
MuPDF reads [these values](https://github.com/ArtifexSoftware/mupdf/blob/1.27.2/source/pdf/pdf-font.c#L1244-L1260)
through an [integer conversion](https://github.com/ArtifexSoftware/mupdf/blob/1.27.2/source/pdf/pdf-object.c#L341-L350).
The Rust writer stores integer widths and uses `TJ` to preserve
the exact positioned advances. Poppler's SVG output shows the
same 226 glyph placements within 0.000001 pt. MuPDF reports
a maximum horizontal difference of 0.008854 pt.

The [reader experiment](code_contours.py) changes only the
width representation and compensated text commands of this
one 1.x subset on an in-memory copy. The horizontal difference
then vanishes. It leaves all original files intact. The literal
`--require-pixels` check still fails. Interpreter-specific
differences remain in the raster and in coordinate rounding.

A [paired edition run](results/composed/code-frame-pairs.json)
alternates the same two Rust versions over the original 80
inputs. Use `inline_code --measure` five times per version
and pool the five files per side with
[paired-edits.py](composed/paired-edits.py). All observations
remain identical, including the seven original differences
in that comparison. For 32 identical labels, 505 edits went
from 0.06217 / 0.06400 / 0.06838 ms p50/95/99 to 0.06275 /
0.06679 / 0.07625. The median edit requests 185,412 bytes
instead of 184,852. The two ten-element paths share one
allocation, keeping the count at 394. Plain prose remains at
63 requests and 9,615 bytes.

The first post-change timing of 101 PDF/UA-1 writes was
0.7026 / 1.2910 / 1.5554 ms. To check for noise,
[five additional runs](results/composed/code-frame-writes.json)
alternated both release binaries, starting with the older one
on odd trials. Each had five warmups and 101 writes per target.
Every output matched its version byte for byte. The medians of
the five p50/95/99 estimates were 0.4700 / 0.6646 / 0.6950 ms
before and 0.4808 / 0.6333 / 0.7200 after. Fixed EPUB went from
1.6150 / 1.8114 / 1.8723 to 1.7376 / 1.9257 / 2.2953 ms. It
carries 406 more bytes of fixed art and remains slower than
both 1.x exports.

### Paragraph direction and turned inline code (#2545)

The [initial run](baseline/composed/line-directions.json) uses
7707d324e with the new probes. On an Apple M4 with Node 24.22.1,
both 1.x backends give the same 234 records before timing.
Use the same faces and pinned toolchain as the inline code
comparison. The `--measure` flag is optional on all three probes.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 \
    node rust/migration/composed/inline-code.mjs --directions --measure \
    > "$out/$backend" || exit 1
done
(cd rust && cargo build --locked --offline --release --no-default-features \
  -p postext-engine --example inline_code)
PATH="" rust/target/release/examples/inline_code --directions --measure \
  < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/inline-code.py "$out/wasm" "$out/native" \
  "$out/rust" --directions --report "$out/directions.json"
```

The digest covers the input, 258 lines and source ranges, 234
target advances, 174 actual borders, 468 outer and 702 interior
caret centers, 1,170 hits and two sets of 234 selections. Use
`--require` to fail on any difference. Before correction, 52/234
match every field. All 258 line texts and ranges agree. Thirty
target positions differ for the two physical names in a reversed
flow. Twelve more place a Latin label between Arabic or Hebrew
words differently. Each of the 42 vertical labels is 4.56 pt
off across its column, even though its inline position agrees.

On the one-line RTL example with `textAlign` set to `left`,
an edit from `echo` to `print` takes 0.00688 / 0.00888 /
0.01025 ms p50/95/99 in Rust across 101 observations. Initial
composition takes 0.1831 / 0.2099 / 0.2587 ms. Median full
builds on the 1.x WASM and addon hosts take 0.1623 and 0.1598 ms.
The vertical edition takes 0.00633 / 0.00658 / 0.00904 ms per
native edit. See the report for the other 22 timed controls
and allocation and invalidation counts.

With logical edges and the surrounding font's baseline, all
60 unboxed controls pass every check. The label positions and
border projections each agree in 222/234 documents, up from
192 and 158. All 42 turned borders now match, including
centered and wrapped lines. Twelve cases still reverse the
strong neighbours of a Latin code label. All 174 boxed examples
still differ in at least one internal caret, hit or selection.
The separate 196-document placement check improves by one to
191 matches. The 18 book and frame suites retain their prior
counts, including 60/61 with bound fonts and 43/61 with named
fallbacks.

A single directional class per label, shared by rich measurement
and the native fallback, brings both label and border matches to
234/234. In “مرحبا `echo` هنا.” the left edge now stands at
44.544 pt on the LTR sheet, up from 35.304 pt. With Hebrew it
stands at 46.428 pt, up from 37.86 pt. The count across all fields
stays at 60/234 until editing agrees. In another release run the
RTL edit takes 0.00667 / 0.00683 / 0.00808 ms and 95 allocation
requests for 14,752 bytes at the median. The vertical edit takes
0.00625 / 0.00642 / 0.00658 ms with 93 requests for 14,339 bytes.
These are short lines. Keep their timings separate from long
paragraphs and book edits. The regenerated kernel weighs
1,360,480 bytes (562,890 compressed).

The [corrected run](results/composed/line-directions.json) adds
696 round trips from the padding. All 234 records match, up from
52 in the [original](baseline/composed/line-directions.json).
Use the [strict replay](CONFORMANCE.md#shaped-inline-code-and-paragraph-direction-2545)
with `--measure` on each producer for the same 24 timing samples.
The other 210 cases only check geometry and text.

| Left-aligned example | 1.x WASM / addon build p50 ms | Direct build p50 / p95 / p99 ms | Direct edit p50 / p95 / p99 ms | Edit requests / bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| LTR | 0.20733 / 0.20938 | 0.17708 / 0.18258 / 0.18979 | 0.00608 / 0.00625 / 0.00633 | 93 / 14,339 |
| RTL | 0.15733 / 0.15713 | 0.18092 / 0.18754 / 0.19542 | 0.00671 / 0.00688 / 0.00692 | 95 / 14,752 |
| Vertical | 0.09321 / 0.09804 | 0.18338 / 0.19146 / 0.21917 | 0.00638 / 0.00663 / 0.00725 | 93 / 14,339 |

In these short samples 1.x still builds the RTL and vertical
examples faster. The retained operation measures one paragraph
and composes one page. It excludes querying the result.

### Retaining a code label's logical offset (#2535)

[Five alternating trials](results/composed/code-offset-pairs.json)
compare the release `inline_code` probe at 20d36d94e with the new
typed query on the same M4. Use the 80 original inputs with
`--measure`, changing the order each trial. Pass the five outputs
per build to [paired-edits.py](composed/paired-edits.py).
The script pools 505 observations per operation per case.
The only changed observations in these 80 controls are the face
intervals or their origins in the two justified guides, the
RTL line and the Japanese code-face example.

The first version retained an extra eight bytes per allocated
box slot. With 32 examples it requested 185,764 bytes at the
median edit, up from 185,412. Reserving one slot per label that
intersects the line brings this to 184,516 bytes. The median
request count stays at 394. Edit p50/95/99 are 0.06250 /
0.06650 / 0.07279 ms before and 0.06250 / 0.06571 / 0.07354 ms
after the change. A single explicit label goes from 14,339
to 14,059 bytes and 0.00608 to 0.00613 ms median. An unboxed
paragraph still takes 63 requests for 9,615 bytes. This is a
storage improvement. Timing changes are small in both directions.

### Visible and source ends of a paragraph (#2543)

The [baseline](baseline/composed/trimmed-ends.json) at 7caeee258
with the added probes uses ten contexts, eight endings, three
directions and either a following paragraph or end of file.
Use the direction probe commands with `--trimmed` in place of
`--directions`, without `--corrected-labels`. Include `--measure`
on all producers for timings. Both 1.x hosts agree on the same
720 text lines and ranges, 1,440 caret centers and hits, and
960 selections. Every probe inspects the last letter, the end of
the closing marks and the full source endpoint independently.

Before adjusting hit behavior, 174 of 480 records agree in full.
There are 300 records with different hits and 30 with different
strokes. Six list records differ in text and six in source ranges.
A trimmed final U+3000 in `echo red　` puts the caret at x=56.604 pt
in both paths. Clicking the caret returns offset 9 in 1.x and
offset 8 in Rust. Both select no visible text in that suffix.

For the plain LTR example on the M4, native composition takes
0.26771 / 0.33388 / 0.37142 ms and a retained edit takes
0.00513 / 0.00675 / 0.00796 ms across 101 observations. The latter
requests 6,190 bytes in 55 allocations at the median. WASM and
addon 1.x median builds take 0.23779 and 0.20721 ms. These timings
exclude reading the caret back from the VDT.

After separating the printed edge and insertion address, the same
480 records agree on every field. The plain example takes
0.24254 / 0.32796 / 0.33208 ms to compose, and
0.00533 / 0.00733 / 0.01054 ms to edit. The median edit still
requests 6,190 bytes in 55 allocations. This isolated repeat checks
for an unexpected change in composition cost. It does not measure
the extra source lookup during hit testing or establish a speedup.

Run `--trimmed --measure` on both hosts and the native example
as in the [inline comparison](CONFORMANCE.md#inline-text-comparisons-in-ci-2451).
Pass `--trimmed --require` to `inline-code.py`. On the separate
1,008-record detached-space sweep, hit agreement increases to
995, with 876 complete records. Thirteen 1.x hits still fall
one floating-point step outside their frame.

### Leading em cell after a forced split (#2543)

On the M4 the original retained edit on `space-em-plain-28`
at ae038c0ee took 0.01167 ms at p50 and requested 19,983 bytes
in 220 allocations. After removing the unintended separator
classification we repeated five batches of 101 measured edits
each, alternating the order of the two release executables.
[The paired measurements](results/composed/detached-pairs.json)
include both controls and the eight other samples. Compare
them against the [conformance results](CONFORMANCE.md#fixed-cells-after-forced-breaks-2543-2540).

| Edit, ms (p50 / p95 / p99) | Earlier | Fixed |
| --- | --- | --- |
| Em space, optimal | 0.01200 / 0.01242 / 0.01442 | 0.01229 / 0.01375 / 0.02263 |
| Em space, greedy | 0.01138 / 0.01171 / 0.01438 | 0.01171 / 0.01304 / 0.01604 |

Each edit of these two samples saves one allocation and 48
requested bytes. Both medians and the observed tail increased.
An unaffected case, `before-52-justify-best`, also showed a
longer p99 (0.01321 to 0.01658 ms). No latency gain is inferred.

To reproduce, select the keys of the paired results first
from the `--hanging --edges` host stream, then the remaining two
from `--joints` in their original order. Set `measure` to true
only in this timing input. Pipe it to both `inline_code` builds
with `--hanging --edges --measure` and empty `PATH`. Run
`composed/paired-edits.py --before` with the five earlier files
and `--after` with the five later files. Each edit alternates
`echo` and `print`. The probe checks every changed page and
diagnostic against independent full composition. Keep the
unmodified streams for digest verification.

### Paragraph replay before changing the final stretch (#2546, #2547)

The [25-book recordings](CONFORMANCE.md#replaying-actual-paragraph-rules-2547)
pin the choices before #2546. A second full recording reproduced
all 25 input and VDT hashes and all 2,540 calls. The corpus contains
no selected break on the paragraph's final filler. It complements
the shorter adversarial inputs.

On the M4 with Rust 1.99.0 release, native `postext-bench --require
--rounds 20` ran 50,800 searches with no drift. Its **fastest**
round was 185 ms. Across all rounds 8,940 searches tried the
short cut and 1,600 fell back to the full pass. In a separate
two-round run on Node 24.22.1, the warm TypeScript reference took
601 ms, embedded WASM 323 ms and the native addon 190 ms per
2,540 calls. These values include binding work for the latter two
paths. They are individual observations, not percentiles or a
controlled estimate of crossing overhead.

The older single-pass search differed on seven positive looseness
requests, identically in Rust and WASM. In each, the production
two-pass search found a valid additional line that the older
algorithm missed. None of the production searches failed the
comparison. Earlier runs labeled `ts` could select the loaded
kernel. Use the explicit reference introduced with #2547 when
comparing TypeScript speed.

### The final stretch before #2546

The [adversarial baseline](baseline/composed/final-stretch.json)
was measured at 140c3912f on the M4. With `--terminal` the two
1.x paths agree on 420 cases. They set 967 lines. The native
`--trimmed` projection agrees on 312 cases, all 1,260 upstream
strokes and hits and 840 selections. The 108 divergent cases
each have one extra empty 1.x line on the right, left or centered
setting at 23, 26, 32 or 36 pt. In 12 cases that pushes the next
paragraph to a second page. The 42 authored-break cases agree.

At 26 pt, right-aligned `echo red` took 0.25542 and 0.25604 ms
at p50 on the two hosts. Native composition took
0.17467 / 0.19267 / 0.22596 ms and a retained edit took
0.00942 / 0.01075 / 0.01204 ms, 171 requests and 15,860 bytes
at p50. Each measured sample used 101 observations. Add
`--measure` to each producer and pass `--terminal` to
`composed/inline-code.py`. As with the trimmed-end controls,
the timed build excludes the subsequent geometry probe.

### Ending at the forced penalty (#2546)

Run the [same cases](CONFORMANCE.md#the-paragraphs-last-line-2546)
with `--measure` and retain the original hashes. The
[ten samples](results/composed/final-stretch.json) include the
three two-paragraph settings. Under the same conditions, at 26 pt
the host medians for `echo red` were 0.23713 ms with WASM and
0.23200 ms with the addon. Native composition took
0.18633 / 0.19813 / 0.20521 ms at p50 / p95 / p99. Its retained
edit took 0.00975 / 0.01063 / 0.01088 ms, with the same median
171 requests and 15,860 bytes. The two-paragraph case with room
for three lines took 0.00929 / 0.01004 / 0.01208 ms per edit.

A fresh recording of 25 books retained every page and VDT hash
and all 2,540 decisions. Replaying the previous capture in the
TypeScript reference, production WASM and native addon matched all
2,540, the 16 calls with active stack rules and the six synthetic
controls. The experimental single pass still differs on the same
seven requests. Direct Rust took 176.2 ms in the fastest of 20
rounds, with 8,940 shortcut attempts and 1,600 fallbacks. All
50,800 production searches agreed. The WASM artifact grows by
241 compressed bytes to 563,131. These small timing differences
do not establish a general speed improvement.

### Discretionary marks beside full-em spaces before #2543

At 4e7ddf89d the [ten additional sources](composed/word-hangs.mjs)
test a break on either side of U+3000, multiple soft hyphens, U+200B,
emphasis, consecutive cells and emergency division at 12 measures.
Give all three producers `--hanging --divisions --measure` and use
`--hanging --divisions` in `composed/inline-code.py`. The 1.x paths
agree on 480 records, 1,992 lines and 2,968 measured segments. The
[pre-change native report](baseline/composed/space-divisions.json)
agrees on all 1,440 click results but only 238 complete records.
It matches 362 line sequences, 406 sets of source intervals and 444
sets of selection and caret geometry. Keep this separate from the
1,008-case sweep.

On the M4 with Rust 1.99.0 release, the 64 pt justified setting
with two soft hyphens took 0.18579 / 0.19438 / 0.20325 ms for
composition and 0.00933 / 0.00979 / 0.01192 ms for an edit of
`one` to `print` and back (p50 / p95 / p99, 101 trials). The
median edit issued 122 requests for 13,712 bytes. The two 1.x
build medians were 0.17450 ms in WASM and 0.19613 ms with the addon.
This particular baseline can skip optimal breaking. Account for
the resulting line choices before comparing times.

### Restoring the optimal search beside an ideographic space (#2543)

Two interleaved release runs on the same M4 compare five pairs
of 101 edits on each side. Use `composed/paired-edits.py` on
the timed inputs with each build of `inline_code`. The
[extended sweep](results/composed/space-sweep-pairs.json) repeats
the earlier ten selected rows. The
[discretionary inputs](results/composed/space-discretionary-pairs.json)
use the ten `measure` rows of `--hanging --divisions` with
`--measure`. A full composition independently checks each edit.

| Setting at 64 pt | Earlier edit ms, p50 / p95 / p99 | Corrected edit ms | Earlier requests / bytes | Corrected requests / bytes |
| --- | --- | --- | --- | --- |
| `shy` | .00875 / .00946 / .01413 | .02429 / .02671 / .04467 | 115 / 13,408 | 275 / 37,986 |
| `near` | .00888 / .01013 / .01529 | .02329 / .02525 / .03121 | 109 / 13,870 | 233 / 34,959 |
| `twice` | .00929 / .01013 / .01871 | .02654 / .02779 / .02992 | 122 / 13,712 | 297 / 39,481 |
| `wide` | .02475 / .02558 / .02983 | .02075 / .02229 / .02696 | 272 / 32,964 | 248 / 31,876 |

The corrected word solver can now measure a discretionary in the
same word as a fallback face. The earlier solver could silently
take the greedy path. Full composition of `twice` rose from
.18717 / .19646 / .24579 ms to .22479 / .23246 / .27433 ms.
Track the cost of unsuccessful attempts to save a line in #2549.
The generated WASM artifact is 1,362,229 bytes, 563,821 compressed
(+690). The 25 frozen books retain every VDT hash and decision.

### The painted remainder before #2548

At 5df89db90 both 1.x implementations agree on all 480 inputs from
ADR 171. Use `--hanging --divisions --measure --time-cuts` on the
two hosts, `--hanging --divisions --measure` on the standalone
`inline_code` probe, and `--hanging --divisions --time-cuts` on the
checker. The 12 [extra measurements](baseline/composed/space-remainders.json)
use the same input hash as the earlier sweep. The extra sampling
affects only the unpinned time arrays. Each build and retained edit
is verified on every trial.

On the M4, in `twice-18-right-best`, 101 WASM-backed builds
took .17892 / .28221 / .76271 ms at p50 / p95 / p99. The addon
took .17642 / .31654 / .51229 ms. Direct Rust composition took
.20488 / .21263 / .26358 ms. Its retained edit took .02050 /
.02550 / .03642 ms (391 requests and 26,696 bytes at p50).
Keep the [original fields](baseline/composed/space-remainder-fields.ndjson)
to verify both independent widths and the earlier host digests.

Repeat the #2548 run with `--corrected-cuts --require` on the
checker. The [same 12 controls](results/composed/space-remainders.json)
have identical Rust allocation counts and volumes. With the same
Rust executable, `twice-18-right-best` took .20504 / .21754 /
.28588 ms for a full build and .02017 / .02242 / .03675 ms for
a retained edit. The rebuilt 1.x hosts took .17613 / .30850 /
.71842 ms for WASM and .16625 / .28933 / .69246 ms for Node
native. The mixed tail movements in these short runs support
no speed claim. The change removes the measured width errors
while bounding the new shaping work to the first full-em space
or a 32-unit grapheme-safe window.

### The cost of trying to save one line (#2549, #2550)

The [pre-change capture](baseline/composed/tracking-trials.json)
uses the engine at ebbbeddf9, Apple M4 with 32 GiB, Rust 1.99.0,
release without default features. Run from `rust`. Use an absolute
copy of each executable when comparing revisions.

```sh
cargo build --offline --locked --release --no-default-features \
  -p postext-engine --example paragraph_trials
probe="$PWD/target/release/examples/paragraph_trials"
python3 -B migration/composed/tracking-trials.py "$probe"
# With a saved executable from the earlier revision
python3 -B migration/composed/tracking-trials.py "$probe" --before "$old" --pairs 5
```

Each process has an empty `PATH`. The sweep checks 786 settings
against the original fully materialized decision procedure.
418 need no trials, 328 discard all attempts, 14 accept 5 units
and 26 accept 10 units per thousand em. All glyphs are present.
For each of 13 selected widths, alternate full and natural setting
on a warmed composer. Discard five pairs. For each of 101 pairs,
check both complete paragraphs outside the timer. The samples
cover one existing parsed block, including hyphenation, search,
shaping and final line storage. Setup, parsing and pagination are
outside the timer. Counts and bytes include successful reallocation
requests. Times in ms are nearest-rank p50 / p95 / p99.

| Setting | Natural p50 | Automatic adjustment | Requests / bytes at p50 |
| --- | ---: | --- | ---: |
| Short, no trials | .01554 | .01550 / .01575 / .01938 | 232 / 26736 |
| Short, all rejected | .01617 | .09425 / .09604 / .10358 | 1036 / 116296 |
| Mixed script, accepted at 10 | .01638 | .08067 / .08354 / .09083 | 847 / 89731 |
| Variable widths, accepted at 5 | .03188 | .16854 / .17608 / .18050 | 1432 / 158219 |
| Forced break, rejected | .03204 | .30433 / .31625 / .32729 | 3604 / 405709 |
| Forced break, accepted at 10 | .03263 | .30933 / .32175 / .36013 | 3494 / 407062 |
| Reference, 871 units, rejected | .25371 | 20.97354 / 21.71533 / 21.86513 | 8089 / 1018759 |
| Reference, accepted at 10 | .27171 | 21.33650 / 25.70275 / 32.60471 | 8088 / 1018060 |
| Reference, no trials | .25542 | .25563 / .26479 / .27354 | 2003 / 253837 |

At the same revision the 72 obstructed layouts still match.
The styled forced paragraph with the variable measure takes
1.01763 / 1.44763 / 1.60596 ms, 4,968 requests and 1,471,736 bytes.
With shortening disabled, the same page takes .18921 / .19167 /
.19692 ms, 1,312 requests and 400,446 bytes. Disabling the feature
changes the document. Use the adjusted result for comparison.

### The same trials with deferred ink (#2549)

Five pairs with alternating order, 505 measurements per executable
on the same M4. The before executable uses the full compositor from
15044bf6d. The [13 settings](results/composed/tracking-trials.json)
include both automatic and natural runs. The following times cover
the complete automatic decision in ms, at p50 / p95 / p99.

| Paragraph | Full trials | Deferred ink | Requests at p50 | Bytes at p50 |
| --- | --- | --- | ---: | ---: |
| Short, no trials | .01567/.01608/.01979 | .01567/.01596/.01825 | 232 → 232 | 26736 → 26736 |
| Short, rejected | .09217/.09858/.10904 | .04583/.04875/.05308 | 1036 → 387 | 116296 → 27963 |
| Mixed script, accepted at 10 | .08138/.08871/.11725 | .05254/.05413/.05842 | 847 → 428 | 89731 → 44807 |
| Variable widths, accepted at 5 | .17104/.17971/.22096 | .14483/.16479/.20313 | 1432 → 978 | 158219 → 108383 |
| One break, rejected | .30613/.32554/.36358 | .10900/.11475/.12246 | 3604 → 804 | 405709 → 59089 |
| One break, accepted at 10 | .31013/.32658/.48204 | .19696/.20479/.24292 | 3494 → 1269 | 407062 → 179096 |
| Two breaks, rejected | .33033/.34975/.38533 | .10942/.11508/.13058 | 4215 → 940 | 417032 → 62995 |
| Reference, accepted at 10 | 21.05304/21.77408/25.28325 | 20.70688/21.81988/24.92904 | 8088 → 4049 | 1018060 → 508335 |
| Reference, no trials | .25242/.27121/.29629 | .25654/.26675/.28138 | 2003 → 2003 | 253837 → 253837 |

For the [obstructed page](results/composed/tracking-obstructed.json)
alternate `layout.py --obstructed --measure` five times on each
release `composed_layout` executable. Check all 72 projections
before pooling. The styled paragraph took .99025 / 1.07129 /
1.17267 ms before and .86150 / 1.00763 / 1.22042 ms after, with
4,968 → 3,117 requests and 1,471,736 → 860,480 bytes. Its median
improves, but the p99 increases and it remains slower than the
previously recorded 1.x hosts. The disabled control is unchanged
at .18675 ms p50 and 1,312 requests.

Repeat the #2543 retained-edit pairs on the same inputs with the
two release `inline_code` probes. In the [divided-word set](results/composed/tracking-divisions.json)
`twice-64-justify-best` improves from .02571/.02700/.03067 to
.01313/.01408/.01654 ms for a retained edit, 297 → 109 requests
and 39,481 → 12,356 bytes. In the [detached-space set](results/composed/tracking-edges.json)
`shy-64-justify-best` improves from .02367/.06004/.07796 to
.01125/.01233/.01500 ms, 275 → 100 requests and 37,986 → 11,780
bytes. The two 28 pt em controls take slightly longer at p50 with
unchanged allocations. No extrapolation to a whole book is implied.

### Searching for a shorter setting before #2550

The first four calls in the [25-call control](baseline/composed/shorter-breaks.json)
come from a 1.x build of the 871-unit reference paragraph. It
offers 481 breaker items at 732.480315 px on the first line and
782.480315 px thereafter. The generator observes actual calls,
checks each against TypeScript, and adds repeated words, obstacles,
fixed breaks, tracking, stack policy and a paragraph where no word
fits. The verifier checks the digest including every item, option
and break and launches the probes with an empty `PATH`.

```sh
out=$(mktemp -d)
bun=packages/postext-cli/node_modules/.bin/bun
POSTEXT_ENGINE=wasm POSTEXT_THREADS=1 "$bun" rust/bench/shorter.mjs \
  > "$out/shorter.jsonl" 2> "$out/labels"
"$bun" rust/bench/replay.mjs --require --embedded --addon "$out/shorter.jsonl"
(cd rust && cargo build --locked --offline --release -p postext-bench --example shorter)
probe="$PWD/rust/target/release/examples/shorter"
python3 -B rust/migration/composed/shorter-breaks.py "$out/shorter.jsonl" "$probe"
# With a saved copy of the previous release executable
python3 -B rust/migration/composed/shorter-breaks.py "$out/shorter.jsonl" \
  "$probe" --before "$old" --pairs 5
```

On the same M4 at b00c81447 the first call uses a fresh breaker.
After five warmups each subsequent set of 101 searches uses its
retained buffers, with zero new allocation requests throughout.
The timer covers the solver alone. The memory column counts the
total bytes requested on the fresh call, including buffer growth.

| Search | Lines | Warm ms at p50 / p95 / p99 | Cold bytes |
| --- | ---: | --- | ---: |
| Reference, natural | 16 | .18688/.25558/.26242 | 126896 |
| Request one fewer, zero tracking | 16 | 6.64504/6.76246/6.86121 | 15009792 |
| Same, −5 thousandths | 15 | 6.87296/6.94129/6.96013 | 15009792 |
| Same, −10 thousandths | 15 | 6.36863/6.60675/7.00425 | 15009792 |
| 64 repeated words | 10 | .18929/.19221/.20142 | 963840 |
| 128 repeated words | 19 | .85425/.86525/.88417 | 3763584 |
| 256 repeated words | 37 | 3.52846/3.59183/3.62138 | 14868096 |
| 512 repeated words | 74 | 14.50038/15.15417/15.95013 | 59097216 |

A returned 15-line chain still has to meet the paragraph quality
gate. Only the final tracking value passes in the reference example.
The three negative searches alone take about 19.89 ms in total
when adding their medians. These calls explain most of the cost
seen in #2549 without relying on glyph timings.

### Searching for a shorter setting with a checked limit (#2550)

Use the preceding commands on the same M4. Keep a copy of the
511921b4f binaries and alternate the order for five pairs. The
[isolated replay](results/composed/shorter-breaks.json) and
[complete paragraphs](results/composed/shorter-paragraphs.json)
each report 505 samples per setting and build. Times in this
section are ms at p50 / p95 / p99. All selected breaks, paragraph
runs and geometry match.

| Isolated search | Earlier executable | Checked limit | Cold bytes before → after |
| --- | --- | --- | ---: |
| Natural setting | .06863/.07129/.07396 | .06925/.07417/.08179 | 126896 → 126896 |
| Request one fewer, zero tracking | 6.68267/6.85196/6.93408 | .37667/.38825/.40996 | 15009792 → 942720 |
| Same, −5 thousandths | 6.94421/7.13200/7.26371 | .39329/.40233/.41688 | 15009792 → 942720 |
| Same, −10 thousandths | 6.37258/6.58608/7.06275 | .36050/.36879/.37813 | 15009792 → 483968 |
| Changing widths | .30242/.32504/.82604 | .05442/.05754/.06096 | 1882624 → 240768 |
| 64 repeated words | .19229/.20008/.21046 | .04271/.05029/.05454 | 963840 → 238976 |
| 128 repeated words | .86992/.89300/.92417 | .08621/.09088/.10238 | 3763584 → 474112 |
| 256 repeated words | 3.59992/3.76046/4.21183 | .17354/.18883/.20279 | 14868096 → 944384 |
| 512 repeated words | 14.53621/15.02242/15.54558 | .33950/.34988/.36788 | 59097216 → 1884928 |
| Stack policy | .75083/.77633/.81313 | .75317/.80854/1.71913 | 1914964 → 1914964 |

Run `cargo test --locked --release -p postext-linebreak shorter_tests -- --nocapture`
from `rust` to count search states with the test-only counters.
For 32, 64, 128, 256 and 512 repeated words the full search
reaches 337, 776, 1,653, 3,409 and 6,920 live nodes. The bounded
search peaks at 79 throughout. At 512 words the arena holds
4,989 nodes instead of 222,156. A stack policy still uses the
complete search. Its p99 is higher in this sample. The no-fit
control also rises slightly from .00104 to .00121 ms at p50.

For the whole 871-unit paragraph, selecting the first valid
15-line setting took 20.70838/21.91450/27.96842 ms before and
1.60167/1.65850/1.70633 ms after. At six units less width all
three candidates are rejected. Time falls from 20.64763/22.20029/
31.95971 to 1.47146/1.54075/1.64896 ms. With no trials it is
.25642/.26983/.29104 and .25513/.26542/.29267 ms. These are warm
paragraphs without repagination. They support the 4 ms hypothesis
for this operation only.

#### A sweep of the 415 shorter settings in 25 books

Record the [original calls](CONFORMANCE.md#replaying-actual-paragraph-rules-2547)
with `line-break-books.py`. Compile the [unbundled TypeScript reference](../README.md#strict-paragraph-replay)
and set `POSTEXT_NATIVE_PATH` to the tested Node addon. From the
root, use the same release `shorter` probe as above.

```sh
python3 -B rust/migration/composed/line-break-books.py "$out/books"
PATH="" "$probe" "$out/books/calls.ndjson" --shorter > "$out/rust-sweep.json"
node rust/bench/replay.mjs --shorter --embedded --addon \
  "$out/books/calls.ndjson" > "$out/node-sweep.json"
```

The [101 complete sweeps](results/composed/shorter-books.json)
follow five warmups. Each one selects the 415 negative calls
from the 2,540 recorded in the 25 books, in recording order.
Rust alternates which strategy starts. Node 24.22.1 rotates the
first host. Each path includes checking every returned index.
Only Node includes host marshalling. Neither includes shaping,
loading, text preparation or pagination.

| Implementation | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| Rust full search | 121.595 | 128.901 | 146.752 |
| Rust checked limit | 24.756 | 25.600 | 26.368 |
| TypeScript reference | 393.362 | 420.928 | 434.670 |
| WASM full search | 227.096 | 244.152 | 267.015 |
| WASM checked limit | 40.396 | 43.015 | 44.416 |
| Node native | 26.313 | 27.317 | 28.798 |

Every warm Rust sweep used zero new allocation requests. No JS
allocation count was measured here. Rebuilding the embedded
module with Binaryen 133 takes it from 1,362,229 to 1,363,969
bytes and from 563,821 to 564,818 bytes after raw deflate.
### Pictures requested by neighbouring frames and labels before #2551 and #2552

[Peer samples](results/composed/peers) and [label samples](results/composed/labels)
use 89943d287 on the reference M4. Five warmups then 101 complete
rebuilds per timed case. Host calls include `buildDocument` in Node
24.22.1, with the embedded WASM kernel or native addon. Rust 1.99
release times start with an open document and registered faces. The
last column gives allocator requests and requested bytes in Rust.
These are three separate boundaries. The native baseline has
known layout errors in both series.

| Controls | 1.x WASM ms p50/95/99 | 1.x addon ms p50/95/99 | Direct Rust ms p50/95/99 | Requests / bytes |
|---|---|---|---|---|
| Ample | .37088/.76796/.98417 | .40925/1.00571/1.83967 | .04350/.04708/.04842 | 706 / 168208 |
| Sibling | .31567/.36292/1.13512 | .32342/.48712/1.57692 | .05208/.06642/.10375 | 800 / 180068 |
| Two pictures | .33879/.55633/.61004 | .34308/.41083/.51383 | .05171/.06696/.08125 | 862 / 188695 |
| Spread | 1.27854/3.34992/6.64942 | 1.02113/1.50242/2.57317 | .08662/.08900/.09312 | 1364 / 263952 |
| Shortage | .32412/.69354/.97042 | .31612/.38104/.68483 | .04971/.05496/.05625 | 800 / 180068 |
| Plate | .51008/1.14442/1.37825 | .56237/1.27575/2.19238 | .08383/.08787/.09000 | 955 / 279212 |
| Unknown type | .40887/.54854/1.76137 | .43250/.64071/1.65888 | .09517/.10617/.14979 | 1045 / 292627 |
| Empty prefix | .36208/.58300/1.73446 | .35700/.59275/1.49333 | .08033/.08471/.08662 | 952 / 277793 |
| Punctuation | .36633/.80108/1.89633 | .35563/.57421/1.69092 | .07867/.07929/.08388 | 991 / 281062 |
| No counter | .39358/1.58808/2.69550 | .37354/.85267/1.70746 | .08058/.08679/.08829 | 952 / 276197 |

Reproduce the controls in [CONFORMANCE](CONFORMANCE.md#picture-neighbours-and-caption-labels-2551-2552).
Save the previous binary before rebuilding. To compare two releases,
run `python3 -B paired.py peers "$NEW" --hosts "$HOSTS" --before "$OLD" --after "$BIN"`
from `rust/migration/composed` and repeat with `labels` and a fresh
destination. The comparison rejects an incorrect candidate layout.
Check `objects.py` separately for the actual picture and caption.
### Resolving partial resource types and caption labels (#2552)

The [label samples](results/composed/labels/paired) and
[catalog samples](results/composed/catalog/paired) retain all four
paths. Same hardware, release settings and input boundaries as above.
The control executable comes from 89943d287. An initial sequential
run measured 0.0860 to 0.1648 ms for the plate median. Check this
with alternating order. Run `paired.py` as above with `--rounds 6`,
or check the saved samples with the following commands.

```sh
cd rust/migration/composed
for s in labels catalog; do
  python3 -B paired.py "$s" "../results/composed/$s/paired" --rounds 6
done
```

The reported Rust distributions pool six sets of 101 samples per
version, A/B then B/A three times. Each process warms up separately.
Every trial checks the pinned layout and verifies the previous
layout for its own version. The candidate must also match inner
resources. The verifier rejects a missing trial, an order reversal
or a negative allocation count. Host numbers below use 101 samples.

| Operation | WASM ms p50/95/99 | Node addon ms p50/95/99 | Direct Rust before | Direct Rust after | Requests / bytes before → after |
|---|---|---|---|---|---|
| Plate | .5187/1.2422/1.4093 | .5423/1.2348/2.4943 | .08358/.09129/.12354 | .08433/.09117/.13896 | 955 / 279212 → 955 / 279564 |
| Unknown type | .4164/.6721/1.8515 | .4193/.5954/1.2920 | .09483/.10267/.14004 | .06463/.06771/.07662 | 1045 / 292627 → 897 / 259324 |
| Partial figure | .4283/.5788/1.3173 | .4402/.5224/1.3942 | .09546/.10054/.10304 | .08662/.08954/.09454 | 1045 / 292627 → 958 / 279062 |
| Custom unnumbered override | .3759/.6522/1.6551 | .3572/.4515/1.4267 | .07683/.08092/.08388 | .08396/.08892/.09425 | 931 / 275679 → 955 / 279577 |
| English example | .3115/.4680/1.7957 | .3066/.4170/1.3347 | .08542/.09592/.10742 | .08692/.09054/.09496 | 955 / 300410 → 962 / 289248 |
| Spanish figure | .3427/.4547/1.0868 | .3508/.5573/1.0445 | .09388/.09763/.10192 | .08558/.09071/.10192 | 1045 / 292633 → 958 / 279068 |

The large plate slowdown did not repeat. Keeping heading context
per resource type costs another 352 requested bytes in that case.
The custom override now prints a real label and is slower. These
are measurements of a correctness change, including the cost of
printing different text. They do not measure asset decoding or cold
catalog initialization.

### Fit requests and page limits (#2551)

Use the [previous protocol](#resolving-partial-resource-types-and-caption-labels-2552)
with `peers` and `tall`. Compare the release executable from f6e54014d
with the same release profile after fitting, on the same Apple M4.
[Peer timings](results/composed/peers/paired) and
[page-limit timings](results/composed/tall/paired) include one
101-sample run for each host and native version as well as the six
alternating rounds per native version reported here. All values
are warm, in ms at p50/p95/p99. Counts cover one direct composition.

| Case | 1.x WASM | 1.x addon | Native before | Native after | Requests / bytes before → after |
|---|---|---|---|---|---|
| Ample | .3736/.8414/1.3576 | .5153/1.2882/3.2541 | .04275/.05296/.08063 | .04288/.05813/.15217 | 706 / 168560 → 708 / 169384 |
| Sibling | .3487/.8815/1.7982 | .3532/.7719/1.7097 | .04888/.06237/.08363 | .04900/.06367/.11829 | 800 / 180420 → 741 / 173736 |
| Two pictures | .4195/.9245/1.1500 | .3583/.8131/2.2105 | .05371/.06492/.08983 | .05212/.06575/.09892 | 862 / 189047 → 810 / 183955 |
| Spread | 1.1381/2.2660/3.7515 | 1.0823/1.6145/2.6002 | .08621/.10292/.16083 | .06042/.06513/.07425 | 1364 / 264304 → 901 / 190626 |
| Shortage | .3015/.5080/.7680 | .3210/.5825/.7414 | .05046/.05517/.06800 | .05196/.05683/.06342 | 800 / 180420 → 813 / 182884 |
| Caption and note | .3260/.4926/.5977 | .3463/.5425/.7194 | .05875/.07129/.11017 | .05917/.07292/.10938 | 789 / 157007 → 791 / 157831 |
| Both limits | .2856/.4289/.5621 | .3002/.4974/1.9205 | .05275/.12892/.22400 | .05004/.06838/.11854 | 800 / 180420 → 741 / 173736 |
| Continuation at 284 px | 1.3043/2.9497/4.2329 | 1.2490/2.2095/2.8777 | .05862/.06613/.12046 | .06054/.07337/.12658 | 889 / 197329 → 910 / 200105 |

The spread avoids costly text trials. Ample space still costs two
more requests and 824 bytes, and its p99 rises by 0.072 ms. A
failed attempt before continuing also adds work. The previous
layout was wrong in 75/96 cases. These timings include changed
placement and overflow choices. They exclude rasterization, font
registration, page queries and interactive edits.

### Arabic paragraphs before #2553 and #2554

Use the [paragraph replay](CONFORMANCE.md#arabic-elongation-and-word-edges-2553-2554).
Omit `--require` to inspect a known failing build. Add `--cold
"$OUT/cold.json" --program "$BIN" --cache "$CACHE"` to collect
101 first calls per backend. [Cold data](results/composed/arabic/before-cold.json)
and [warm data](results/composed/arabic/before-warm.json) use the
9ecc5e5ff engine on the Apple M4 with the same compiler, platform,
Node and addon as the preceding tests. Times are ms p50/p95/p99.

The first `named-first` paragraph in each process uses Noto Naskh
Arabic. Alternate invocation order. The setup timer in Node includes
importing the package, installing the measurer and registering the
faces. The direct Rust timer starts in main and includes font setup.
The face sets include different supporting styles. Exclude process
launch, reference parsing, projection and comparison from both
timers. The first call opens and composes. Check every process's
result against its own warm output.

| Runtime | Setup | First call |
|---|---|---|
| 1.x WASM | 116.10217/121.96179/125.64504 | 33.89763/35.89963/36.89854 |
| 1.x addon | 92.05608/96.95583/99.82571 | 25.79721/27.40642/28.29450 |
| Native Rust | .53754/.63158/.65704 | .84096/.92208/1.03446 |

With a warm engine, take 101 measurements after five warmups. The
1.x call builds a document. Rust times the open and complete compose
separately. For retained edits, replace the first word with الشمال
and undo, checking each update against independent full composition.
Time a batch of clicks at both edges of all 13 words, including
result collection, outside those operations.

| Warm operation | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Named first, build | .16796/.33271/.74229 | .16571/.28762/.71629 | open .00771/.00867/.01096, compose .23062/.24763/.29279 |
| Named first, edit | — | — | .01308/.01521/.02275 |
| Named first, 26 hits | .06758/.08508/.11346 | .06392/.07771/.11608 | .04167/.04554/.04729 |
| Plex first, build | .07042/.13121/.30725 | .07683/.14337/.23000 | open .00771/.00779/.00983, compose .27917/.28792/.29437 |
| Plex first, 26 hits | .01675/.02146/.02654 | .01417/.01554/.02387 | .03842/.03908/.04633 |

The native median full composition is slower than either warm host
in both rows. The warm query comparison changes direction with the
face. Do not extrapolate cold setup ratios to steady state or infer
correctness from speed.

[After the style correction](results/composed/arabic/policy-warm.json)
the same named first paragraph composes in .24538/.36550/.41067
ms, edits in .01400/.01904/.02454 and answers all 26 hits in
.04271/.04354/.05504. Plex first composes in .30788/.48383/.88925.
The substitute first now has a correct width but a .38746 ms
median and a 1.70583 ms p99. All three sequential compose medians
are higher. The warm replay verifies every measured edit against
fresh composition and every measured click against the untimed
answer, including known wrong clicks. Keep this timing separate
from the following correction to physical queries.

### Bidirectional editing after #2554

Repeat the preceding experiment with `--require`. Here all 305
documents pass the full differential before using their timings.
[Warm samples](results/composed/arabic/after-warm.json) are ms
p50/p95/p99 on the same M4. For this test `compose` includes VDT
creation. Query time includes the collection of 26 offsets.

| Warm operation | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Named first, build | .15992/.18854/.65150 | .15596/.18717/.66850 | open .00779/.00788/.00796, compose .22925/.23592/.23904 |
| Named first, edit | — | — | .01275/.01325/.01342 |
| Named first, 26 hits | .06292/.07775/.08229 | .06492/.07775/.08633 | .03700/.03737/.03975 |
| Plex first, build | .06737/.09729/.25258 | .06679/.09133/.15996 | open .00775/.00788/.00800, compose .27850/.28487/.28687 |
| Plex first, 26 hits | .01438/.01796/.02054 | .01396/.01525/.01938 | .03404/.03446/.03879 |

Selecting directly among the two edges of each cell avoids a
second vector per click. For the named batch this reduces median
allocation requests from 79 to 53 and bytes requested from 167,632
to 113,872. For Plex the counts go from 79 to 53 and the bytes
from 146,272 to 97,312. The native time for the named batch drops
from .04271 to .03700 ms. For Plex the 1.x hosts are still faster.
Warm full composition costs more in native Rust on both examples.
This measures one RTL paragraph, without viewer or input latency.

[Cold calls](results/composed/arabic/after-cold.json) alternate
invocation order for 101 fresh processes per host. Use the same
setup boundaries as above. The bindings include the cost of
preparing a host with a different set of supporting styles.

| Named first | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Setup | 115.76171/119.48738/123.31092 | 91.12254/94.38704/96.74471 | .50483/.56429/.58008 |
| Open and compose | 34.11563/35.00775/40.72592 | 25.93088/26.74879/27.24129 | .83292/.88896/.94646 |

### Closed dashes and Arabic justification before #2553's fallback correction

[Replay and controls](CONFORMANCE.md#elongation-and-breaks-in-the-rivers-paragraph-2553)
and [raw samples](results/composed/arabic/divisions-before.json)
on e4eb5d655. Use the same M4, five warm loads and 101 repetitions
as the preceding query test. Values are ms p50/p95/p99. The first
paragraph under test has five lines and 43 words. Verify each
retained edit against complete composition and each batch of 86
hits against the untimed result even for failing controls.

| Operation | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Naskh, build | .32454/1.20158/1.68971 | .33546/1.23263/1.68179 | open .00896/.01017/.01154, compose .37383/.38867/.49946 |
| Naskh, edit | — | — | .06875/.07125/.08208 |
| Naskh, 86 hits | .14067/.24471/.30288 | .14887/.39562/.49737 | .15008/.15221/.15367 |
| Naskh, build without elongation | .23117/.32467/.85454 | .23638/.35754/.82683 | compose .35717/.37238/.40329 |
| Plex, build | .23942/.35792/.50800 | .23429/.38458/.76333 | compose .35113/.35733/.36029 |
| Plex, edit | — | — | .06533/.06617/.06838 |

The original direct setting omits work on the justified lines.
Use this trace to quantify its cost, never as a correctness target.

### Closed dashes with the shared justification routine (#2553)

Repeat the preceding run with `--require`. [All 101 samples per
operation](results/composed/arabic/divisions-after.json) use the
same text, output checks, hardware and measurement boundaries.
Times are ms p50/p95/p99.

| Operation | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Naskh, build | .30392/1.19183/1.31504 | .30437/1.04375/1.47233 | open .00838/.00983/.01042, compose .45983/.48067/.48425 |
| Naskh, edit | — | — | .07358/.07504/.07654 |
| Naskh, 86 hits | .13971/.17450/.21350 | .14092/.24700/.37325 | .14763/.15142/.15325 |
| Naskh, build without elongation | .23167/.29592/.79942 | .22638/.26225/.57192 | compose .37900/.38583/.39433 |
| Plex, build | .24288/.41346/.84829 | .22300/.28821/.34617 | compose .44679/.46346/.47096 |
| Plex, edit | — | — | .07075/.07629/.07858 |

Full native Naskh composition increases from .37383 to .45983 ms
at the median. Median allocation requests go from 9,523 to 9,774
and bytes from 1,075,166 to 1,189,123. The corresponding retained
edit increases from 513 to 596 requests and from 154,976 to
157,208 bytes. With elongation disabled these counts stay at 9,524
and 1,075,160 for composition, 513 and 154,976 for the edit. The
higher cost with elongation includes choosing, measuring and
shaping the inserted characters that were missing before. Both
warm reference builds remain faster at the median. The experiment
covers one paragraph on one page.

### Automatic frame height before #2556

Use the [controls and commands](CONFORMANCE.md#automatic-frame-height-after-a-scale-change-2556)
with the probe in the baseline commit. Add `--measure` to
`layout.py`. The original host and Rust projection samples are in
[the autosize directory](results/composed/autosize). Times in
this section use the same M4, five warmups and 101 repetitions.
The Rust timer covers composition of an open document, the host
timers their respective build calls. Figures are ms p50/p95/p99.

| Configuration | 1.x WASM | 1.x addon | Native Rust | Native requests / bytes p50 |
|---|---|---|---|---|
| One frame | .38375/.50233/1.10604 | .38496/.47854/1.15408 | .21046/.28113/.28517 | 1,062 / 312,003 |
| Frame below | .35829/.39271/.44429 | .35279/.42454/1.20150 | .14904/.15746/.16258 | 1,181 / 330,991 |
| RTL beside stack | .33842/.37921/.42854 | .33008/.36883/.41542 | .14279/.14929/.15142 | 1,248 / 306,908 |

In the [edit samples](results/composed/autosize/edit-before.ndjson),
one page is composed per operation. The initial Rust result is
incorrect in all four cases. Times include neither serialization
nor checking against the fresh reference.

| Configuration | Retained edit | Caret | Hit |
|---|---|---|---|
| One frame | .058541/.065833/.066625 | .000792/.000917/.000959 | .001291/.001500/.001500 |
| Bottom anchor | .063417/.064416/.064667 | .000791/.000917/.000959 | .001375/.001500/.001541 |
| Frame below | .069542/.070250/.079750 | .000833/.000958/.001000 | .001458/.001542/.001542 |
| RTL beside stack | .080459/.083166/.083459 | .000833/.000958/.000959 | .001375/.001500/.001542 |

### Automatic frame height after #2556

From `rust/migration/composed` use
`python3 -B paired.py autosize ../results/composed/autosize --rounds 3`
to verify the [stored samples](results/composed/autosize).
For a new run replace the results directory with a fresh path,
add `--hosts "$BASE" --before "$OLD" --after "$BIN"` and use the
same environment as the [projection check](CONFORMANCE.md#automatic-frame-height-after-a-scale-change-2556).
Build `OLD` at 4d68d2638 and `BIN` with the solver change. The
alternating sweep changes which binary runs first on each of
three trials. It has 303 samples per case and binary. The original
host and edit baselines above are retained separately. Times in
ms p50/p95/p99, requests and bytes at p50.

| Case | Before | After | Additional requests / bytes |
|---|---|---|---|
| One frame | .12400/.13325/.14317 | .12400/.27671/.33617 | 2 / 72 |
| Frame below | .13487/.14329/.15821 | .13571/.15700/.16333 | 2 / 144 |
| RTL beside stack | .14367/.15133/.16500 | .14413/.14971/.15429 | 7 / 792 |

The extra resolution runs once for the winning height in the
independent case. The one-frame tail is slower in this sample.
Recomputing a stack still requires the dependent rectangles.
The retained path only recomposes the sheet under test. These
measurements do not cover a continuation onto another sheet.

| Case | Retained edit | Caret | Hit |
|---|---|---|---|
| One frame | .058042/.065083/.066458 | .000791/.000917/.000958 | .001291/.001500/.001500 |
| Bottom anchor | .057125/.064458/.069625 | .000791/.000917/.000917 | .001291/.001500/.001500 |
| Frame below | .064875/.070292/.075625 | .000791/.000917/.000917 | .001333/.001542/.001542 |
| RTL beside stack | .077250/.081542/.082000 | .000792/.000917/.000958 | .001291/.001500/.001500 |

### Punctuation context before #2557

Use the [colophon inputs](CONFORMANCE.md#contextual-punctuation-in-an-arabic-colophon-2557)
and the same M4 and sample counts as the preceding Arabic tests.
The [warm samples](results/composed/arabic/contexts-before.json)
contain 101 repetitions after five warmups. The hit batch makes
42 physical queries. Edit replaces the first word and checks the
retained result against full composition. Times in ms p50/p95/p99.

| Operation | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Naskh, build | .24433/.77975/.96412 | .23108/.74175/1.17767 | open .00917/.01029/.01158, compose .30771/.31621/.37175 |
| Naskh, edit | — | — | .02067/.02429/.02671 |
| Naskh, 42 hits | .07900/.19950/.22083 | .07788/.17437/.22779 | .09638/.10063/.10404 |
| Naskh, build with context off | .19721/.23258/.24292 | .20062/.23287/.27608 | compose .28292/.29008/.29554 |
| Plex, build | .20204/.30208/.45617 | .16962/.19662/.33654 | compose .28433/.29958/.33217 |
| Garamond, build | .09238/.12258/.22883 | .08808/.12171/.19588 | compose .23463/.24125/.24388 |

Native Naskh with context enabled requests a median 949,976 bytes
in 8,974 requests per composition and 64,674 bytes in 113 requests
per edit. Both Naskh configurations produce the isolated width
on the original engine. In 1.x only the disabled case should.

For [first use](results/composed/arabic/contexts-cold-before.json)
add `--cold "$OUT/cold.json" --cache "$CACHE" --program "$BIN"` to
the Python command. Each of the 101 processes per backend must
match its own untimed colophon. Exclude process startup and JSON
projection. The host setup includes module and input loading and
font registration. Native setup includes font loading and engine
creation. First use includes document opening and composition.

| Phase | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Setup | 115.581/120.656/123.191 | 91.200/95.663/103.997 | .51975/.59554/.65296 |
| First build | 33.636/34.729/35.168 | 26.180/27.032/27.495 | .90129/.96537/1.12275 |

### Punctuation context with the native face probe (#2557)

Repeat the preceding experiment adding `--check-scripts --require`.
The [warm](results/composed/arabic/contexts-after.json) and
[first-use](results/composed/arabic/contexts-cold-after.json)
samples include the change of glyphs and positions. Times in
ms p50/p95/p99.

| Operation | 1.x WASM | 1.x addon | Native Rust |
|---|---|---|---|
| Setup | 116.350/120.854/124.769 | 91.594/94.802/96.322 | .50717/.56792/.58533 |
| First build | 33.928/35.161/39.228 | 26.219/26.991/29.741 | .96687/1.03733/1.04417 |
| Naskh, warm build | .24400/.75533/1.18358 | .22700/.73517/1.19262 | open .00921/.00962/.01146, compose .33371/.34279/.34692 |
| Naskh, edit | — | — | .02108/.02150/.02196 |
| Naskh, 42 hits | .07746/.17425/.21788 | .07867/.16075/.17829 | .09567/.09942/.10304 |
| Naskh, context off | .19283/.22546/.32850 | .19375/.24183/.27079 | compose .28525/.29450/.29667 |
| Plex, warm build | .18025/.21400/.28796 | .17025/.22254/.34337 | compose .33208/.34350/.34550 |
| Garamond, warm build | .09621/.13092/.28479 | .09446/.15217/.22688 | compose .28983/.29492/.29854 |

At p50 the native Naskh composition requests 970,122 bytes in
9,056 requests. A retained edit requests 65,346 bytes in 113
requests. The one-paragraph host builds remain faster at p50.
The fresh native session also has to test the cascade. An edit
on the same worker can reuse that result. The distributed 1.x
kernel grew from 1,364,110 to 1,365,593 bytes and from 564,771
to 565,676 bytes deflated. The package graph gains one direct
edge to the same locked Unicode script tables.

### Searching from each neutral word before #2558

Run the release `arabic_lines` probe above with the verified Naskh
face as the first argument and `--punctuation` as the second.
Use empty `PATH`. It composes 128, 512 and 2,048 copies of
`4.0` with `CC` at the front or end of the paragraph, at 642 px
measure. The controls disable context or use `Book` in place of
the number. Only the two enabled numeric cases must report one
`Latn` hint per number. The retained `Composer` repeats each
paragraph after five warmups. All lines and positioned glyphs
must be equal on every pass. [101 observations per case](results/composed/arabic/neutral-before.ndjson),
in ms p50/p95/p99 on the same M4.

| Words | Latin prefix | Latin suffix | Context off | Ordinary words |
|---|---|---|---|---|
| 128 | .10000/.11263/.11558 | .10562/.11258/.11596 | .04562/.04879/.05087 | .05183/.05517/.05675 |
| 512 | .85754/.96025/.97654 | 1.12033/1.25250/1.30217 | .18171/.18708/.18942 | .20717/.21475/.21863 |
| 2,048 | 10.54792/11.49617/11.91892 | 14.93721/16.23167/16.71912 | .72188/.73513/.73721 | .83175/.84337/.84637 |

Each numeric variant with 2,048 words produces 129 lines and
requests 2,567,342 bytes in 5,535 requests. The extra cost is
the repeated scan to a distant letter. These times measure a
complete paragraph, including shaping and breaking.

### Reusing the nearest eligible script (#2558)

Use 6e8b9493e for the earlier binary and both earlier hosts. Save
the resulting files outside the checkout. Repeat on this revision
with `after` in place of `before`. Use an addon and a built
`postext` distribution from the same revision. Run from the
repository root with the pinned Naskh file in the named face cache.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked --no-default-features -p postext-engine --example arabic_lines
cp rust/target/release/examples/arabic_lines "$dir/before"
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_NATIVE_PATH="$addon" POSTEXT_ENGINE="$host" \
    node rust/migration/composed/arabic-lines.mjs "$cache" --punctuation > "$dir/before-$host"
done
```

Run the pair on the same host. The last command also works on the
[recorded samples](results/composed/arabic/neutral-sweep.ndjson).

```sh
python3 -B rust/migration/composed/neutral-series.py "$dir/results" \
  --cache "$cache" --before "$dir/before" --after "$dir/after" \
  --hosts "$dir/before-wasm" "$dir/before-native" "$dir/after-wasm" "$dir/after-native"
python3 -B rust/migration/composed/neutral-series.py "$dir/results"
```

On the same M4 each native binary runs three times with five
warmups and 101 measured calls per case. The order is old, new,
new, old, old, new. The table pools all 303 observations. Hosts
use a separate single run of 101 calls per revision. Native times
measure `Composer::plain` in a warm composer. 1.x times measure
`buildDocument` for a single sheet, with its own caches. None
of the timed intervals includes the observation or comparison.

| Native composition, ms p50/p95/p99 | 6e8b9493e | With reuse |
|---|---|---|
| Prefix, 128 | .08300/.09846/.10225 | .04717/.04946/.05212 |
| Prefix, 512 | .75392/.85746/.89287 | .18425/.19192/.19725 |
| Prefix, 2,048 | 10.41175/11.63046/12.19229 | .73154/.75742/.76475 |
| Suffix, 128 | .10846/.11950/.12362 | .04675/.04863/.05050 |
| Suffix, 512 | 1.06971/1.27021/1.32517 | .18354/.19083/.19533 |
| Suffix, 2,048 | 14.37725/16.02650/16.57908 | .72546/.75338/.76100 |
| Context off, 2,048 | .68092/.69908/.70629 | .69188/.71388/.71796 |
| Ordinary, 2,048 | .78833/.80363/.81371 | .79917/.83958/.89942 |

| 1.x build, 2,048 words, ms p50/p95/p99 | 6e8b9493e | With reuse |
|---|---|---|
| WASM, prefix | 20.81713/23.58908/24.43829 | .67021/.81121/1.01871 |
| WASM, suffix | 38.03363/43.82658/49.61629 | .62825/.73154/.87387 |
| Addon, prefix | 11.22408/12.28850/14.95267 | .60025/.65304/.78275 |
| Addon, suffix | 15.81029/16.72338/17.50354 | .49329/.53483/.65046 |
| WASM, ordinary | .54167/.58796/.68825 | .54346/.59242/5.51292 |
| Addon, ordinary | .46829/.51200/.78667 | .48375/.56100/.80604 |

Both 2,048-number variants retain 5,535 requests and 2,567,342
requested bytes at p50. Across the fourfold increase from 512 to
2,048, the new native medians grow about fourfold. The native
controls for ordinary words and disabled context cost about 1–2%
more at p50. The 1.x WASM ordinary case has a slower p99 in this
run. The [atlas repeat](results/composed/arabic/contexts-reuse.json)
takes .33933/.35350/.36542 ms to compose with Naskh in native Rust,
.02121/.02312/.02671 ms for the edit. The new WASM artifact is
1,365,847 bytes, 565,860 deflated (+254 and +184). The local
arm64 addon with session IDML grew from 12,331,984 to 12,348,832
bytes.

### Baseline for CJK cell spacing and word fragments (#2485, #2559)

[Commands and starting counts](CONFORMANCE.md#cell-spacing-and-broken-words-2485-2559).
The [cells](results/composed/arabic/cells-before.json) and
[pieces](results/composed/arabic/pieces-before.json) captures
use 101 warm samples after five warmups on the same M4 at
6a8a115a0. Times are ms p50/p95/p99. The first two columns
measure a document build on 1.x. Direct Rust opens the source
separately. The edit alternates the initial word with `25`
for cells and `ED` for pieces. The files include all timings,
placement queries and native request counts and sizes.

| Paragraph | WASM | Addon | Native composition | Native edit |
|---|---|---|---|---|
| Han price, RTL | .15017/.18604/.25479 | .14863/.21054/.26475 | .20863/.21554/.22671 | .00367/.00383/.00400 |
| Repeated Han price, RTL | .12883/.17250/.53321 | .13142/.15779/.63338 | .21329/.21942/.22204 | .00750/.00767/.00896 |
| Naskh price, RTL | .05192/.06717/.07742 | .05233/.06396/.07096 | .22617/.23550/.27300 | .00646/.00713/.00983 |
| Naskh compound, LTR | .16821/.21250/.28192 | .16413/.19479/1.14937 | .21358/.21887/.22371 | .00404/.00417/.00450 |
| Naskh mixed word, LTR | .18808/.24017/.30838 | .18437/.23562/.28192 | .24896/.25517/.25729 | .01217/.01238/.01413 |

### Cell spacing with a right-to-left base (#2485)

The [new run](results/composed/arabic/cells-spacing.json) uses the
[same settings](#baseline-for-cjk-cell-spacing-and-word-fragments-2485-2559).
The three rows are native p50/p95/p99 in ms, with 101 samples.

| Operation | Han price | Repeated Han price | Naskh price |
|---|---|---|---|
| Compose | .18271/.18817/.19050 | .18975/.19362/.19517 | .18033/.18704/.19004 |
| Edit | .00413/.00429/.00438 | .00667/.00683/.00688 | .00679/.00708/.00713 |
| Hit batch | .00075/.00079/.00079 | .00733/.00746/.00754 | .00075/.00096/.00096 |

On the Han price the median allocation count drops from 8,721
to 8,647 in a fresh composition and 61 to 58 on an edit. Requested
bytes fall from 811,229 to 790,935 and from 6,217 to 5,999. Both
single-price edits took slightly longer at p50. At 12 hits the
median also rose from .00704 to .00733 ms. The two 1.x hosts are
still faster at building these small documents.

### Baseline for dash policy and optimal breaking (#2559)

[Reproduction](CONFORMANCE.md#break-switches-language-and-optimal-lines-2559)
and [raw samples](results/composed/arabic/piece-rules-before.json).
Use the same M4 and protocol as `pieces`, with 101 samples after
five warmups. The 1.x columns include opening the document and
the direct Rust columns use the opened document at 60392a2f5.
Each row sets `CC Book–4.0 BY Novum` in Naskh at 124 px.
Values are ms p50/p95/p99. The edit changes `CC` to `ED`.

| Policy | WASM | Node addon | Rust composition | Rust edit |
|---|---|---|---|---|
| Break switches off | .22575/.87150/1.34417 | .23287/.59296/1.67725 | .19637/.22017/.26629 | .00621/.00721/.01463 |
| Host language | .17225/.23246/1.23925 | .19433/.51267/1.71867 | .23904/.27192/.30383 | .00613/.00713/.00908 |
| Optimal | .22504/.29829/.52000 | .26992/1.04021/2.08000 | .24458/.26138/.30488 | .00900/.00933/.01200 |

### Resolving the script at the selected cut (#2559)

[Original](results/composed/arabic/pieces-before.json) and
[replay](results/composed/arabic/pieces-after.json), same M4,
101 samples and [inputs](CONFORMANCE.md#cell-spacing-and-broken-words-2485-2559).
Times are warm native ms p50/p95/p99.

| Paragraph | Composition | Edit | Eight hits |
|---|---|---|---|
| Price | .22417/.24204/.27646 | .00413/.00537/.00733 | .00196/.00225/.00229 |
| Hyphen | .18821/.22121/.26442 | .00379/.00625/.01112 | .00158/.00221/.00229 |
| Long mixed word | .24475/.27000/.32442 | .01058/.01217/.01588 | .00150/.00154/.00158 |

All three edits have lower medians and higher p99. The long
word edit now uses 226 allocation requests and 18,920 bytes,
down from 268 and 20,066. Its full composition uses 8,899
requests and 872,763 bytes, down 90 requests but up 24,410
bytes. The two shorter cases have unchanged counts and volumes.
Composition includes changed line choices. The direct full
composition median for the long word remains above the 1.x
document builds (.18358 on WASM, .18883 on the addon).

### Native word pieces under four break policies (#2559)

[Before](results/composed/arabic/piece-rules-before.json) and
[after](results/composed/arabic/piece-rules-after.json) on the
same M4 at 124 px. Use the [same commands](CONFORMANCE.md#break-switches-language-and-optimal-lines-2559).
Values are ms p50/p95/p99 of 101 samples after five warmups.

| Policy | WASM build | Addon build | Direct composition | Direct edit |
|---|---|---|---|---|
| Break switches off | .22221/.36967/1.41463 | .21354/.26467/1.20858 | .22796/.23517/.23750 | .00604/.00617/.00621 |
| Host language | .17975/.22529/1.11808 | .18250/.22429/1.31704 | .22717/.23412/.23625 | .00646/.00667/.00671 |
| Justified optimal | .23012/.28721/.38608 | .23433/.34912/.38900 | .23483/.23779/.24192 | .00925/.00937/.00958 |
| Ragged optimal | .17908/.23404/.27150 | .18125/.23121/.36729 | .23508/.24142/.24704 | .00929/.00950/.00967 |

The disabled case grew from .19637 to .22796 ms at the median,
with a different break and 88 more allocation requests for
31,990 extra bytes per composition. The other three medians
fell. Both optimal compositions use five more requests for 56
extra bytes. Editing uses the same allocations except for host
language (+4 and +925 bytes). The edit is `CC` to `ED`, separate
from the [edits inside the word](CONFORMANCE.md#break-policy-and-per-piece-measurement-2559).
The WASM build is 1,367,488 bytes before compression and
566,456 after deflate, increases of 1,641 and 596 bytes.

### Baseline for ordinary and emergency slashes (#2561)

[Commands](CONFORMANCE.md#slash-opportunities-and-emergency-cuts-2561)
and [complete differences with timing summaries](results/composed/slashes-before.json)
on the M4 with the b37eabe11 release executable and both 1.x hosts.
The new controls use EB Garamond at 12 pt in a 40 pt measure.
Five warmups precede 101 samples. The table gives host document
build medians, direct native composition and edit p50/p95/p99 in
ms and the request count and byte volume for an edit of `echo`
to `print`. The edition opens separately in Rust. These costs
exclude collecting the comparison fields.

| Case | WASM | Node addon | Native composition | Native edit | Requests and bytes |
|---|---|---|---|---|---|
| PDF/UA | .24533 | .23104 | .32162/.39887/.42283 | .00692/.01075/.01842 | 101 and 11,585 |
| PDF/UA in a frame | .27650 | .29175 | .31896/.36883/.39350 | .00717/.01017/.01267 | 110 and 12,223 |
| ACC/AHA/AAPA | .19775 | .21108 | .30571/.31317/.33467 | .00758/.00817/.00954 | 129 and 13,592 |
| 2020/2021 | .15421 | .15613 | .30671/.33967/.35413 | .01092/.01383/.01787 | 197 and 17,486 |
| entrada/salida | .09683 | .08767 | .30842/.32333/.34429 | .01242/.01300/.01696 | 234 and 20,012 |
| entrada/salida, ragged hyphenation | .07746 | .08925 | .32600/.33637/.35913 | .01150/.01213/.01354 | 175 and 15,689 |

### Ragged zone baseline (#2562)

[Procedure](CONFORMANCE.md#ragged-hyphenation-zones-2562) and
[all differences and timings](results/composed/ragged-zones-before.json).
Use the same hardware, release build, five warmups, 101 samples
and definitions as the slash baseline, with a 60 pt measure.
Values in ms give 1.x document medians and native p50/p95/p99.

| Greedy case | WASM | Node addon | Native composition | Native edit | Edit requests and bytes |
|---|---|---|---|---|---|
| Simple | .24642 | .22554 | .27750/.52996/1.43450 | .01254/.03517/.06975 | 183 and 17,953 |
| Repeated | .15108 | .15058 | .33208/.34679/.39725 | .02517/.02633/.03058 | 381 and 35,088 |

### Word joints after classification (#2561, #2562)

[Rerun the five sweeps](CONFORMANCE.md#slash-tracking-and-zone-replay-2561-2562).
The raw results cover [slashes](results/composed/slashes-after.json),
[zones](results/composed/ragged-zones-after.json) and
[thresholds](results/composed/slash-thresholds-after.json).
Before grouping by measured segments the glyph-run projection
matches 543/572, 348/352 and 352/352 respectively for the three
slash modes. A consumer requiring the 1.x segment boundaries
should iterate `Line::segments()`.

Same M4, 101 samples after five warmups, release mode and
`echo` to `print` edit as [before](#baseline-for-ordinary-and-emergency-slashes-2561).
The first two columns are 1.x build medians. Direct native values
are p50/p95/p99 in ms. The two zone controls use 60 pt with
greedy lines. The others have 40 pt available.

| Case | WASM | Node addon | Native composition | Native edit | Edit requests and bytes |
|---|---|---|---|---|---|
| PDF/UA | .22937 | .23058 | .25104/.27925/.28925 | .01013/.01150/.01500 | 171 and 16,898 |
| PDF/UA in a frame | .29021 | .28821 | .25033/.26004/.27054 | .01450/.01642/.02083 | 256 and 29,533 |
| ACC/AHA/AAPA | .20621 | .20883 | .31092/.32658/.34246 | .00821/.00896/.01133 | 133 and 13,672 |
| 2020/2021 | .15408 | .15392 | .24229/.25067/.26325 | .01025/.01046/.01225 | 183 and 17,255 |
| entrada/salida | .09212 | .09042 | .31521/.33175/.36017 | .01321/.01567/.02075 | 236 and 20,056 |
| entrada/salida, ragged hyphenation | .07433 | .08017 | .31746/.33442/.37471 | .01133/.01200/.01471 | 185 and 14,627 |
| Simple zone | .24175 | .23400 | .28983/.32008/.36317 | .01388/.01592/.01838 | 199 and 18,260 |
| Repeated zone | .15550 | .15263 | .33708/.35738/.38288 | .02658/.02929/.03692 | 384 and 31,597 |

These are short paragraphs. Respecting the whole word costs
more in several edits. For instance, framed PDF/UA goes from
110 to 256 requests and .00717 to .01450 ms at p50. The date
drops from 197 to 183 requests. The repeated zone uses 3,491
fewer requested bytes with three more requests. Neither those
differences nor cold composition results establish a general
speedup. The compressed kernel increased from 566,456 to
566,608 bytes, with 1,367,671 bytes before compression.

### Emergency word division baseline (#2563)

[Commands and scope](CONFORMANCE.md#emergency-word-divisions-and-warnings-2563).
Same M4, five warmups, 101 samples and change to `echo` as the
[zone controls](#ragged-zone-baseline-2562). The native release
engine is 2f8eceabf. Project a 25 pt measure and one bold word
or number inside the default text style. The 1.x columns are
median builds, the native columns p50/p95/p99 in ms. The
[report](results/composed/word-cuts-before.json) includes open,
first page, edit and allocation data. The diagnostic projection
runs outside the measured operation.

| Case | WASM | Node addon | Native composition | Native edit | Edit requests and bytes |
|---|---|---|---|---|---|
| internationalization | .07992 | .08263 | .22704/.23633/.24642 | .02421/.02513/.02954 | 457 and 30,192 |
| CLIMATE | .05650 | .05721 | .18900/.19542/.20363 | .01208/.01279/.01521 | 239 and 19,331 |
| PDF/UA | .06450 | .06579 | .25171/.26100/.28492 | .01204/.01371/.01804 | 226 and 18,913 |
| Fifteen digits | .05558 | .05563 | .24354/.25767/.27096 | .00758/.00783/.00933 | 99 and 11,810 |
| Plex Arabic | .07588 | .07792 | .26625/.27529/.29704 | .01271/.01350/.01617 | 202 and 17,734 |

### Indexed word findings (#2563)

Use the [original procedure](#emergency-word-division-baseline-2563).
The [second run](results/composed/word-cuts-after.json) checks
the actual word division and the text resolved by diagnostic
line ID. Timings use 101 samples after five warmups.

| Case | WASM | Node addon | Native composition | Native edit | Edit requests and bytes |
|---|---|---|---|---|---|
| internationalization | .08175 | .08092 | .22979/.24817/.27642 | .02488/.02754/.03696 | 458 and 30,240 |
| CLIMATE | .05800 | .05875 | .18892/.19538/.20200 | .01225/.01250/.01283 | 240 and 19,379 |
| PDF/UA | .06442 | .06342 | .25008/.25863/.27179 | .01225/.01708/.02029 | 227 and 18,961 |
| Fifteen digits | .05454 | .05750 | .24313/.25163/.26592 | .00758/.00783/.00867 | 99 and 11,810 |
| Plex Arabic | .08471 | .08604 | .26821/.27792/.30888 | .01325/.01500/.01992 | 203 and 17,782 |

The four newly affected samples each request one more allocation
of 48 bytes during composition and edit. The number already had
a placement finding. Its allocation count and volume do not
change. The original paragraph warning still contributes to
these measurements. Checking whether that cost can be removed
safely is part of #2564.

### Editing a word with a line finding (#2564)

[Raw observations before the change](results/composed/word-edits-before.ndjson)
use engine `4b76b73e7` on the M4 host. Run from the repository root
with the probe in this revision.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked --offline --no-default-features \
  -p postext-engine --example composed_layout
python3 -B rust/migration/composed/initial-cost.py /tmp/word-edits.ndjson --divisions \
  --program rust/target/release/examples/composed_layout --input rust/migration/composed/word-cost.json
```

Every page has a short paragraph between explicit page breaks
except at the ends. A 25 pt measure, EB Garamond and a bold
inline word exercise emergency divisions. The middle page
alternates `PDF/UA` with `CLIMATE` (five lines either way, one
extra finding) or `PDF/X` (one fewer line). Five warmups precede
101 samples per direction pair. Each sample times prediction
and then the commit in a warm session. The harness compares
all pages and diagnostics against independent compositions of
both states outside the timer. A final `PDF/X` on the last page
must resolve its warning against each new source. Peak RSS is
for the child with these controls alive. The cost of the checks
and releasing the previous snapshot is outside commit latency.

The columns give commit p50/p95/p99 in ms, followed by median
allocation requests and requested bytes for the five-line case.

| Pages | Five lines | Four or five lines | Requests | Bytes |
|---:|---|---|---:|---:|
| 100 | .19867/.30800/.33017 | .13425/.15071/.15783 | 3,059 | 396,811 |
| 500 | .53042/.58671/.65650 | .51612/.55542/.62438 | 14,280 | 1,871,275 |
| 1,000 | 1.09017/1.18717/1.30150 | 1.06958/1.11462/1.17675 | 28,292 | 3,718,109 |
| 5,000 | 6.36500/7.31879/7.63575 | 6.80108/9.63337/14.07967 | 140,321 | 18,896,258 |

Every commit reports one measurement, one composed page, one
damage record and all other pages reused. No prediction promised
a stable edit. The longest book required 108,642,304 bytes of
peak resident memory including the references. The page counts
alone miss the cost of rebuilding the publication indices.

#### Reusing the line and page indices

[The same 808 commits](results/composed/word-edits-after.ndjson)
now use the paragraph proof on all 404 five-line changes. All
404 changes in line count take the separate isolated page route.
Predictions promise paragraph reuse only in the first case.
The work counters and the comparisons against fresh composition
remain identical. Each row gives p50/p95/p99 in ms, followed
by median requests and bytes for the five-line change.

| Pages | Five lines | Four or five lines | Requests | Bytes |
|---:|---|---|---:|---:|
| 100 | .02354/.02467/.02558 | .01717/.01858/.01871 | 227 | 23,875 |
| 500 | .01304/.01408/.01575 | .01087/.01158/.01554 | 259 | 24,955 |
| 1,000 | .01188/.01429/.01754 | .01071/.01342/.02187 | 274 | 25,120 |
| 5,000 | .01162/.01663/.02237 | .01162/.01638/.01967 | 304 | 30,301 |

For the longest book, the prediction alone took
.01358/.02521/.05050 ms for five lines and .01283/.02058/.03592
ms when the number changed. The single-page reflow requested
31,569 bytes in 312 calls. Peak RSS was 98,353,152 bytes for
the process, including both references. The 100-page trial
ran first in a separate process and was slower per operation.
These are warm, isolated edits to short paragraphs. No general
latency claim follows for a change that propagates across pages
or alters font resolution or a cross-reference.

[The small controls](results/composed/word-cuts-indexed.json)
also retain the per-stage costs. The median edit for the styled
`PDF/UA` at 25 pt went from .01225 to .00942 ms and from
227 requests for 18,961 bytes to 159 for 13,308. The number
control still needs 99 requests for 11,810 bytes.

### The cost of returning a count from a session (#2564)

[Before changing the summary](results/composed/session-divisions-before.ndjson),
the retained protocol in `92efd8371` called `diagnostics().len()`
after each edit. This experiment puts a finding on **every**
page of the previous control and alternates the same five-line
paragraph. It includes the consumer, protocol, revision change,
response decoding and release of the older result inside the
session. It excludes opening and the explicit full-list checks.
Both builds use the release profile with IDML import, without
a WASM postprocessor. Run the existing session client build
first. Use Node 24.22.1 and change the library suffix on other
systems.

```sh
(cd rust && cargo build --locked --offline --release -p postext-session --features idml-import \
  --target wasm32-unknown-unknown && cargo build --locked --offline --release -p postext-native --features session-idml)
cp rust/target/release/libpostext_native.dylib /tmp/word-session.node
node rust/migration/composed/session-divisions.mjs \
  rust/target/wasm32-unknown-unknown/release/postext_session.wasm \
  /tmp/word-session.node /tmp/word-session-before.ndjson --baseline
```

After five warmups each row records 101 commits in milliseconds.
The sizes are UTF-8 bytes after JavaScript serialization of the
last decoded result. The control checks the total, affected page,
kind of finding and current position of the final warning.

| Pages | WASM p50/p95/p99 | Addon p50/p95/p99 | Edit bytes | All findings |
|---:|---|---|---:|---:|
| 100 | .16562/.41325/.53262 | .03463/.04308/.05687 | 495 | 21,759 |
| 500 | .48383/1.65713/2.05375 | .08946/.10050/.11704 | 498 | 110,615 |
| 1,000 | .50912/.55033/.59804 | .16971/.19271/.20696 | 511 | 222,615 |
| 5,000 | 2.90717/3.83671/4.12667 | .94913/1.01200/1.22967 | 514 | 1,131,187 |

The edit response contains only the count. The time grows
because the Rust side resolves all the source positions to
produce that count, even when the caller never requests them.

### Cursor placement beside a receiver exclusion (#2565)

[The native click baseline](results/composed/line-clicks-before.ndjson)
uses the [receiver inputs](CONFORMANCE.md#cursor-placement-at-the-ragged-edge-of-a-receiver-2565).
Measure an already composed snapshot for five warmups and 101
queries each at (770, 70) and (774, 70) on the M4 host. The
first point is on an ordinary LTR line. The second is inside
a mirrored paragraph beside a short line. Times are in ms.

| Point | Operation | p50/p95/p99 | Median requests and bytes |
|---|---|---|---|
| Ordinary | Insertion | .001542/.001625/.001667 | 2 and 1,528 |
| Ordinary | Exact hit | .002041/.002125/.002125 | 2 and 1,528 |
| Ordinary | Nearest | .001583/.001625/.001625 | 2 and 1,528 |
| Mirrored | Insertion, wrong line | .001791/.001834/.001875 | 4 and 5,664 |
| Mirrored | Exact hit | .000125/.000167/.000167 | 0 and 0 |
| Mirrored | Nearest | .001750/.001833/.001834 | 4 and 5,664 |

[After choosing the line by its local block axis](results/composed/line-clicks-after.ndjson),
insertion at the ordinary point takes .000709/.000750/.000792 ms.
The mirrored point takes .000709/.000792/.000792 ms and now
selects position 171. The latter uses two requests for 1,528
bytes instead of four for 5,664 by resolving the intended line.
Both runs use 101 samples after five warmups. The unchanged hit
and drag queries were also faster on the second run. Host speed
varies at this scale. The reliable observations are the change
of line and the reduction in requested memory for this point.

#### Indexed session counts and lookups (#2563, #2564)

[The indexed run](results/composed/session-divisions-after.ndjson)
uses the same command without `--baseline` and a fresh output path.
After each edit it also reads the last finding separately, using
the current revision, before checking the whole list on selected
iterations. The extra lookup is outside edit timing. The table
gives p50/p95/p99 in ms on the same host.

| Pages | WASM edit | Addon edit | WASM last item | Addon last item |
|---:|---|---|---|---|
| 100 | .05154/.07271/.21683 | .01983/.02254/.02650 | .01233/.01625/.03171 | .00542/.00717/.01167 |
| 500 | .05175/.06404/.16463 | .02125/.05683/.08996 | .01192/.01462/.02200 | .00571/.01533/.02267 |
| 1,000 | .05283/.10658/.25642 | .01950/.02304/.03067 | .01117/.01779/.04179 | .00458/.00492/.00583 |
| 5,000 | .03021/.03946/.15300 | .02200/.03012/.15871 | .00629/.00762/.01196 | .00500/.00658/.01358 |

The largest edit response still occupies 514 bytes, the last
item now takes 271 bytes and its full list occupies 1,131,187.
An explicitly requested full list still resolves and serializes
all items. These numbers include the library call, binding and
decoding on Node 24.22.1. They exclude UI, worker messaging and
rasterization. The inputs intentionally have very short paragraphs.

The timing build with the diagnostic queries increased the raw
WASM from 12,831,323 to 12,842,930 bytes and the arm64 addon from
12,352,000 to 12,370,512. With the additional `caretAt` query
and corrected insertion semantics for #2565, the transport check
used 12,843,565 and 12,370,624 bytes respectively. These are
local release libraries built with IDML support. The separately
distributed 1.x kernel has a different feature set.

### Configuration admission and key review (#2566)

Use the [same authored configurations and commands](CONFORMANCE.md#original-configuration-keys-and-strict-checking-2560-2566)
on the M4 host. [Initial observations](results/config/keys-before.ndjson)
use `--warm-only`. A previously resolved document shares styles.
[The separate fresh run](results/config/keys-fresh-before.ndjson)
also creates a new document and session for every sample. Five
warmups precede 101 measurements in ms. The command-line captures
time single invocations and carry no percentile claims.

The host measurements invoke all configuration checks, then
select unknown keys. The native cold session resolves styles
and resources and currently misses every expected unknown key.
Its separate edit measurement uses a warm document. Never
interpret a missing check as a speed advantage.

| Input | Host check p50 WASM / addon | Fresh session p50/p95/p99 | Median requests and bytes | Edit p50/p95/p99 |
|---|---|---|---|---|
| Defaults | .012000 / .014291 | .163375/.168541/.192959 | 7,488 and 695,879 | .011792/.012542/.014958 |
| Correct spelling | .013375 / .013042 | .160083/.166250/.169083 | 7,502 and 696,646 | .011709/.012167/.015125 |
| Two typos | .053667 / .054084 | .163500/.201209/.204125 | 7,502 and 696,645 | .012041/.015583/.022000 |
| Plus a frame | .070625 / .071834 | .162125/.173917/.203125 | 7,515 and 697,534 | .011708/.012791/.015458 |
| Diagram layers | .084667 / .081541 | .157916/.176000/.180042 | 7,595 and 707,139 | .011459/.012250/.013125 |
| Layers and viewer | .138041 / .135167 | .147834/.150917/.157500 | 7,628 and 709,736 | .011666/.011833/.014084 |

The [native key review run](results/config/keys-after.ndjson) uses
the same sample count and host. `review` measures the standalone
key check, excluding message formatting. `cold` includes checking
the selected settings, resolving styles and building the diagnostics.
The 1.x host measurements still include the larger set of value and
content checks. The two check timers cover different work.

| Input | Review p50/p95/p99 | Fresh session p50/p95/p99 | Median requests and bytes | Edit p50/p95/p99 |
|---|---|---|---|---|
| Defaults | .000084/.000125/.000209 | .163917/.181542/.191000 | 7,489 and 695,895 | .011916/.014167/.019292 |
| Correct spelling | .000292/.000375/.000584 | .142667/.170500/.177125 | 7,505 and 696,678 | .011792/.012209/.014792 |
| Two typos | .001917/.001959/.002167 | .161250/.164542/.166709 | 7,534 and 698,615 | .011709/.012000/.012708 |
| Plus a frame | .004041/.004125/.004167 | .165125/.166208/.170000 | 7,587 and 702,104 | .011750/.011875/.011959 |
| Diagram layers | .008917/.009292/.010208 | .166250/.178000/.183916 | 7,922 and 729,044 | .011750/.012458/.015708 |
| Layers and viewer | .011666/.014459/.020500 | .179292/.215625/.229542 | 7,988 and 733,551 | .012000/.015583/.019459 |

All 606 measured replacements retained paragraph layout. The most
complex settings now cost 360 extra allocation requests and 23,815
extra requested bytes per fresh session. The largest measured warm
session median was .004083 ms. The raw session module with the
query and IDML support occupied 12,891,325 bytes and the arm64
addon 12,407,088. These are local release artifacts. This sample
measures small text replacements without pagination changes.

### Style key controls before extending review (#2566)

Add `--styles` to the two `keys.mjs` invocations and the
`verify-keys.py` comparison. Keep the same Rust probe, host and
sample protocol. The [eleven controls](baseline/config/styles.ndjson)
cover the two additional omissions, the order across sections, styles
in HTML overrides, tab stops, initial letters, code listings, comics,
the canvas viewer and editorial checks. The [starting measurements](results/config/styles-before.ndjson)
match two of eleven configurations and omit part or all of the other
nine. The original hosts agree on 167 spelling warnings. The cost
of the incomplete review is recorded to measure additional work.

| Input | Host checks p50 WASM / addon | Review p50/p95/p99 | Fresh session p50 | Median requests and bytes | Edit p50/p95/p99 |
|---|---|---|---|---|---|
| Style names | .189083 / .196334 | .000250/.000334/.000667 | .157250 | 7,838 and 738,216 | .011666/.015875/.055125 |
| Warning order | .484166 / .546833 | .003459/.011792/.012875 | .195167 | 8,024 and 752,500 | .013125/.053708/.088875 |
| Code | .057959 / .058625 | .000125/.000208/.000291 | .166333 | 7,532 and 700,652 | .012125/.014041/.017417 |
| Mixed | .420917 / .422000 | .004333/.005542/.007166 | .170167 | 8,043 and 755,537 | .012333/.016042/.017625 |
| Correct spelling | .016416 / .015917 | .000375/.001292/.002209 | .151667 | 7,563 and 705,989 | .011833/.034584/.043708 |

The [second capture](results/config/styles-after.ndjson) now
checks every section in these 11 controls. All 505 measured
edits stayed local and match clean composition. The complete
standalone check and cold session use the same Rust build.

| Input | Review p50/p95/p99 | Fresh session p50/p95/p99 | Median requests and bytes | Edit p50/p95/p99 |
|---|---|---|---|---|
| Style names | .010667/.011250/.015625 | .177958/.203833/.228916 | 8,110 and 757,459 | .011666/.013541/.018458 |
| Warning order | .026292/.030083/.032416 | .220916/.232792/.291042 | 8,606 and 796,637 | .011833/.014625/.020417 |
| Code | .004042/.004166/.005000 | .169625/.176833/.178959 | 7,643 and 708,525 | .011709/.012000/.012584 |
| Mixed | .025250/.030958/.038167 | .210291/.253250/.255750 | 8,627 and 795,286 | .012125/.014958/.017959 |
| Correct spelling | .001458/.001750/.003083 | .161041/.184833/.192500 | 7,574 and 706,230 | .011667/.014459/.018583 |

### Running headers, footers and glyph coverage before #2534

[Use the same inputs](CONFORMANCE.md#running-text-and-actual-pdf-glyphs-2534).
The CLI records one layout timing per command. The direct host
timings use five warmups then 101 builds with fonts already loaded.
The public hosts call `buildDocument`. Rust composes in a new
session with shared styles and then edits the final paragraph.
Every edit is checked against full layout. The [raw observations](results/config/running-before.json)
also include separate public glyph scans, allocation counts and bytes.

| Input | Public WASM p50/p95/p99 | Public addon p50/p95/p99 | Rust p50/p95/p99 | Rust edit p50/p95/p99 |
|---|---|---|---|---|
| Korean | .398375/1.115833/1.353875 | .424583/1.061292/1.786208 | .082333/.091042/.093084 | .006458/.007583/.009625 |
| Mixed | .318250/.849000/1.367125 | .306584/.431375/1.163250 | .075167/.078916/.079167 | .005833/.006167/.006167 |
| Latin | .248334/.732625/1.847167 | .280292/.485334/1.738500 | .042917/.043250/.043417 | .004625/.004709/.004750 |
| Authored header | .151625/.240500/.639708 | .159458/.262583/1.054708 | .049000/.051333/.053292 | .005250/.005375/.006417 |
| 100 repetitions | 2.258042/7.268458/11.740000 | 2.003125/4.962625/6.209542 | .632417/.775500/.895625 | .007375/.019708/.023833 |

### Running text coverage after #2534

The [same protocol](#running-headers-footers-and-glyph-coverage-before-2534)
and [raw samples](results/config/running-after.json) give these
times in milliseconds on the same M4. The 1.x columns include the
TypeScript publication pipeline. Rust uses the native public API.

| Input | Public WASM p50/p95/p99 | Public addon p50/p95/p99 | Rust p50/p95/p99 | Rust edit p50/p95/p99 |
|---|---|---|---|---|
| Korean | .419666/.959084/1.410292 | .406875/1.037250/1.515875 | .091834/.103166/.108459 | .007500/.008625/.009167 |
| Mixed | .321875/.500709/1.667667 | .310250/.443834/1.240833 | .082500/.088166/.088834 | .006416/.006875/.006916 |
| Latin | .248000/.313416/2.072916 | .252791/.307583/.337208 | .047708/.048292/.048375 | .005125/.005291/.005334 |
| Authored header | .169041/.297625/.425416 | .158291/.208583/.262625 | .054750/.056250/.056458 | .005500/.005750/.005792 |
| 100 repetitions | 2.109083/4.195583/6.640792 | 1.968875/4.139291/5.744333 | .673916/.743666/.842667 | .006750/.011625/.015500 |

Complete native composition gained work. The two-page Korean median
rose by 9.5 microseconds and the 100-page median by 41.5 microseconds.
Median allocation requests for the latter rose from 9,823 to 9,850
and requested bytes from 2,525,082 to 2,534,334. The 100 instances
share the shaped title and the font issue, with a single publication
warning. An edit to the final plain paragraph needed no running text
change. The latency figures exclude PDF generation and transport.

### Static family selection before #2567

The [weight matrix](CONFORMANCE.md#static-publication-weights-before-2567)
uses five warmups and 101 measured sweeps. Each sweep writes the
24,000 answers to a preallocated buffer. Registration, shaping,
verification and protocol I/O are outside the timed interval. The
public callers use the same JavaScript helper to rank the weights
of a preselected slant pool. Native lookups also resolve family and
slant. This measures the cost paid in each API. The WASM and addon
columns identify the loaded host, with no kernel calls in the timed
helper. [Raw samples and face ordinals](results/config/weights-before.json)
are from the same M4 reference machine.

| API | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| Public helper, WASM host | 5.473209 | 6.180500 | 7.390083 |
| Public helper, addon host | 5.325333 | 5.655708 | 6.043084 |
| Rust nearest | .368583 | .396583 | .398042 |

The native timed lookup loops issued zero allocator requests.

### Static family selection with publication matching (#2567)

Same machine, sweep, sample count and timing boundaries as the
[initial measurement](#static-family-selection-before-2567).
[Samples and chosen faces](results/config/weights-after.json)
include both Rust policies. Each native sweep still made zero
allocator requests.

| API | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| Public helper, WASM host | 5.487459 | 6.413542 | 6.914250 |
| Public helper, addon host | 5.305208 | 5.583375 | 6.043958 |
| Rust nearest | .381833 | .418291 | .425458 |
| Rust publication | .409542 | .432417 | .446292 |

The publication median is 27.709 µs higher per 24,000 lookups
than nearest in this run. The two host loops are JavaScript. These
numbers do not estimate shaping or end-to-end binding latency.

### Header PDF export before #2568

Same M4 reference host and offline fonts as #2534. [Samples](results/config/spaces-before.json)
cover a one-page Korean document, one running title and one brief
paragraph, using the [display-list controls](CONFORMANCE.md#running-text-from-vdt-to-pdf-before-2568).
Measure only in-memory PDF export after composition. The original
hosts request a fresh copy of the face from their in-memory PDF
provider. The native view already owns shared font bytes. Each series
uses five warmups then 101 measured writes. The output must match
the first PDF byte for byte within a series. These are elapsed times
for the two publication APIs, with different font acquisition costs.

| Configuration | Host | p50 ms | p95 ms | p99 ms | PDF bytes |
|---|---|---:|---:|---:|---:|
| Legacy | WASM | 24.313042 | 28.240084 | 32.182375 | 4,731 |
| Legacy | Addon | 24.184792 | 27.388625 | 31.761625 | 4,731 |
| Legacy | Native Rust | .144959 | .173666 | .221625 | 7,349 |
| Document | WASM | 23.705917 | 26.209375 | 28.858541 | 4,729 |
| Document | Addon | 24.316084 | 31.765291 | 36.053167 | 4,729 |
| Document | Native Rust | .118042 | .130292 | .203792 | 7,349 |

Each native export requested 571,648 bytes across 474 allocations.
The smaller original files include the measured differences. Compare
correctness and profile features independently of byte counts.

### Fitted running spaces (#2568)

Repeat the [header export](#header-pdf-export-before-2568) on the
same machine. [All samples](results/config/spaces-fitted.json) retain
the five warmups, byte checks and 101-write timing boundary.

| Configuration | Host | p50 ms | p95 ms | p99 ms | PDF bytes |
|---|---|---:|---:|---:|---:|
| Legacy | WASM | 23.229750 | 26.504042 | 38.176666 | 4,743 |
| Legacy | Addon | 26.993083 | 29.788500 | 32.622917 | 4,743 |
| Legacy | Native Rust | .087083 | .091375 | .095208 | 7,349 |
| Document | WASM | 22.120500 | 24.670500 | 24.987584 | 4,729 |
| Document | Addon | 25.432917 | 27.361042 | 27.784000 | 4,729 |
| Document | Native Rust | .082083 | .096834 | .122250 | 7,349 |

The legacy addon median rose by 2.81 ms and the WASM p99 rose by
5.99 ms. The two hosts use the same PDF writer. Results also vary
on the document control. The native executable is unchanged in this
experiment, with the same 474 allocations and 571,648 requested bytes.
The new legacy subset includes both measured forms of the space.
Treat the 12-byte increase and the corrected advances as observed
changes. These runs do not establish a speedup.

### Edition metadata before #2569

The [12-edition test](CONFORMANCE.md#edition-metadata-before-2569)
times one tagged, current Korean export in each host using the same
in-memory providers, M4, five warmups and 101 samples as #2568.
Layout, worker comparison and reading the output are outside the timed
interval. [Samples](results/config/editions-before.json) also record
native allocator requests, page content hashes and metadata.

| Host | p50 ms | p95 ms | p99 ms | PDF bytes |
|---|---:|---:|---:|---:|
| WASM | 25.485166 | 28.805542 | 32.821250 | 4,732 |
| Addon | 24.873917 | 28.613167 | 31.469250 | 4,732 |
| Native Rust | .088625 | .092459 | .094500 | 7,349 |

### Edition metadata after #2569

Same M4, five warmups, 101 samples and one in-memory Korean PDF per
sample as [before](#edition-metadata-before-2569).
[Recorded exports](results/config/editions-accessible.json) use the
served edition for the publication language.

| Host | p50 ms | p95 ms | p99 ms | PDF bytes |
|---|---:|---:|---:|---:|
| WASM | 25.411833 | 28.924375 | 29.943916 | 4,729 |
| Addon | 25.457416 | 28.969917 | 35.889208 | 4,729 |
| Native Rust | .087667 | .146125 | .263709 | 7,349 |

Median native allocator requests fell from 474 to 470 and requested
bytes from 571,648 to 571,452. The addon and Rust p99 increased in
this run. The measurement supports the correctness comparison only.

### Edition layout before #2570

[Reproduce](CONFORMANCE.md#edition-selection-and-opentype-before-2570)
the [32 cases](results/config/edition-ink-before.json) on the M4 with
the two static Korean faces. For the implicit one-line case, time a
full composition of the open project after five warmups, 101 samples.
Use the original bundle builder with a fresh measurement cache and
the direct engine with its retained document and registered faces.
Other host caches can stay warm. Instrumentation of HarfBuzz is removed
during the timed loop. Exclude file access, PDF generation and checks.

| Host | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| WASM | .296750 | .974542 | 1.646042 |
| Addon | .308208 | .924083 | 1.975042 |
| Native Rust | .023083 | .027000 | .029209 |

The Rust allocator records 210 requests for 682,130 bytes per sample.
This is allocation traffic. It does not measure live memory or the
cost of editing a retained paragraph.

### Edition layout after #2570

The [same three hosts](#edition-layout-before-2570) now agree on the
line and the period. [Records](results/config/edition-ink-native.json)
include both original face hashes and the exact samples.

| Host | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| WASM | .305000 | .959500 | 1.527583 |
| Addon | .279000 | .802167 | 1.422541 |
| Native Rust | .026792 | .066458 | .081833 |

The newly breakable line is more expensive. Rust allocates 247 times
for 683,722 bytes (37 requests and 1,592 bytes more). Median time
increased by 0.003709 ms. Upper percentiles also increased. The
machine was shared with the test suite. These short measurements
do not establish a general latency bound. The shared WASM artifact
changed from 1,367,671 to 1,368,879 bytes before compression and
from 566,608 to 567,047 bytes with raw DEFLATE.

## Named sections and suppressed headings (#2571)

Use the [section comparison](CONFORMANCE.md#structural-headings-and-running-designs-2571).
The inputs are in memory with faces loaded and five warmups discarded.
The old path builds the edition with a fresh measurement cache. The
direct path composes a loaded project. Both verify the projected result
after each timed operation. Paint, projection, font registration, warning
collection by the 1.x host and file I/O are outside the timer. Measure
101 compositions of `our-world-before.postext` on the M4, 32 GiB,
Apple Silicon, Node 24.22.1 and Rust 1.99 release. Record nearest-rank
p50/p95/p99 in milliseconds with allocation calls and requested bytes
for the native path.

[Before](results/sections/before.json), 1.x WASM took 0.8072/3.2650/5.3717
and the 1.x add-on 0.7427/1.5097/1.7689. Direct Rust returned the wrong
page count and omitted the designs. Its first median of 0.0240 ms
repeated at 0.0402/0.0440/0.0542 ms with the diagnostic projection
split out, 315 allocations and 45,857 bytes. Both observations measure
the cost of publishing incomplete output and cannot establish a speedup.

[After source and slot ownership](results/sections/designs-before.json),
the same command at `981901ca8` measured 0.4356/0.6515/0.6625 ms,
1,878 allocations and 465,861 bytes. This is the intermediate cost of
three pages and 540 glyphs, still missing the images and wrapped ink.
For the extended 64 cases point `--baseline` at
`rust/migration/results/sections/designs-before.json`. All 29 original
signatures were rechecked on this run. The two fixed pages also compare
the text inside each frame. All 64 body, heading and footer projections
matched, along with 50 header content and 30 complete header projections.

[After design placement](results/sections/paint.json), the full 704
painted glyphs, three images and six panels take 0.3674/0.4120/0.4615 ms
to compose, 2,441 allocation calls and 562,769 bytes. Warnings are still
incomplete in this run. [First output costs](results/sections/publication-before.json)
use the same 101-sample protocol, with the `pdf,raster` features, one
retained snapshot and a byte comparison outside the timer on every
iteration. Direct PDF takes 3.0509/3.5394/4.1998 ms, fixed HTML
0.3028/0.3149/0.3218 and fixed EPUB 2.5669/2.6828/2.7340.
Those outputs have complete page ink but incomplete accessibility
information. The 0.0043 and 0.0632 ms medians for flow HTML and EPUB
measure only the opening headings. Treat them as incomplete controls.

### Design text kept in configuration (#2571, #849)

At `2a65e59df` the Rust SDK and command paint the three lesson pages
of *Our World* but omit all three configuration findings. Preserve
[the original results](results/sections/content-before.json) separately
from page and print checks. From the repository root with the usual
1.x builds, the native addon path exported and `POSTEXT_THREADS=1`,
use the following in a fresh scratch directory. Pass the original
`inputs.ndjson` paths after `--flows` in the order used by the
[configuration key review](CONFORMANCE.md). Omit that option for the
standalone and project checks. The object suite has no input file.

```sh
python3 rust/migration/project-cases.py > "$work/editions"
for mode in wasm native; do
  export POSTEXT_ENGINE="$mode"
  node rust/migration/project-host.mjs < "$work/editions" > "$work/books-$mode"
  node rust/migration/config/content.mjs --measure --editions "$work/books-$mode" \
    > "$work/content-$mode"
done
python3 rust/migration/config/verify-content.py "$work/content-wasm" "$work/content-native" \
  --baseline rust/migration/results/sections/content-before.json
```

Both 1.x hosts agree on 440 verdicts and 32 owner warnings in 11
focused configurations. Reviewing the resolved settings alone, without
front matter, yields 19 warnings for 35 texts across 15 of 2,445
editions and zero for 2,824 layout inputs. The hashes include inputs,
order, all warning fields and messages. The timed unit builds the
public rule with metadata and classifies 40 strings. After ten warmups,
301 samples on the same M4 and Node 24.22.1 took 0.16354 / 0.21263 /
0.25692 ms with the WebAssembly kernel and 0.16454 / 0.21971 / 0.28571
ms with the addon (p50 / p95 / p99). Both still execute this rule in
TypeScript. Parsing, other checks, comparison and serialization are
outside the timer.

The [direct review](results/sections/content.json) uses the identical
301 batches of 40 from `design/metadata` with an empty executable search
path. It took 0.04313 / 0.04821 / 0.04921 ms with 666 allocation requests
and 15,934 requested bytes per batch. For the [complete lesson book](results/sections/review.json),
including the three messages, the existing warm document takes
0.36813 / 0.37950 / 0.38129 ms and 2,462 requests for 565,747 bytes
over 101 compositions. The earlier median without the warnings was
0.36738 ms, with 21 fewer requests and 2,978 fewer bytes. Repeated
composition reuses the typed review. No document opening, font discovery,
rasterization or output time is included in that layout sample.

```sh
(cd rust && cargo build --offline --locked --release --no-default-features -p postext-engine --example design_review)
PATH="" rust/target/release/examples/design_review < "$work/content-wasm" > "$work/content-rust"
python3 rust/migration/config/verify-content.py "$work/content-wasm" "$work/content-native" \
  --rust "$work/content-rust" --baseline rust/migration/results/sections/content-before.json
```

### Standalone lesson reading order (#2571, ADR 201)

The [pre-change reading check](results/sections/reading-before.json)
at `6603c258b` uses the section publication commands, both original
hosts, the native CLI, `--require-warnings` and the unchanged original
hashes. The direct release build at 101 samples on the M4 wrote
PDF in 3.12025 / 3.49883 / 3.88421 ms, fixed HTML in 0.30608 /
0.31471 / 0.32200 ms and fixed EPUB in 2.63950 / 2.72667 / 2.75212
ms (p50 / p95 / p99). Flow HTML and EPUB took 0.00446 / 0.00450 /
0.00454 and 0.06346 / 0.06588 / 0.06942 ms, respectively. Neither flow
file contained any of the nine lesson paragraphs. They provide a cost
baseline for restoring the material. They are incomplete publications.

The [complete reading run](results/sections/reading.json) took
3.10842 / 3.36271 / 3.87971 ms to generate a tagged 24,996-byte PDF.
Fixed HTML took 0.31942 / 0.32987 / 0.34100 ms, reflowing HTML
0.00658 / 0.00667 / 0.00667 ms, fixed EPUB 2.69558 / 2.81467 /
2.89213 ms and reflowable EPUB 0.07308 / 0.07517 / 0.07904 ms.
Each of 101 measured outputs per format was byte-identical to its
first export. The profile, command, SVG and pixel checks ran separately.

[Standalone composition](results/sections/sequence.json) still matches
all 64 projections with `--require all --require-reading`. Retaining
the semantic sequence initially required 2,677 allocations and 582,719
requested bytes for the three lessons. Comparing heading words as
iterators and checking literal text without allocating a placeholder
buffer for plain strings brought this to 2,536 and 572,763 bytes.
The final warm run measured 0.38783 / 0.50558 / 0.65442 ms, with a
parallel binding build. Use a quiet host for comparing tail latency.
The export timings above predate that allocation change. The 16 labels,
decoration ranges and role assignments match in both runs.

### Optional session design details (#2450, #2494, #2533, #2571)

The [pre-extension transcript](results/sections/binding-before.json)
at `f8fd21ff4` pins both page responses, the summaries and input
hashes for 317 cases. The WebAssembly and Node addon sessions agree
on 896 pages and the one rejection of the invalid triple layout.
These are the existing 128 part cases (`--extended`), 125 contents
cases (`--contents`) and 64 section cases. The baseline uses the
standard release session modules with IDML import enabled, the public
`postext/session` adapter, Node 24.22.1 and the same M4. Use the exact
JSONL controls generated by the commands in the corresponding sections.

```sh
node rust/migration/sections/session-design.mjs "$wasm" "$addon" "$fonts" \
  "$parts" "$rows" "$sections" "$work/bindings.json" \
  rust/migration/results/sections/binding-before.json
```

Ten warmups precede 201 measured calls per operation. The timer
includes the adapter, ABI call, serialization and decoding of a result.
The UTF-8 size is measured after JSON decoding and re-encoding. For
the first lesson page the default reply was 5,059 bytes and took
0.06412 / 0.07133 / 0.09221 ms with WebAssembly or 0.04833 / 0.05042 /
0.05467 ms with the addon. Including all glyphs yielded 50,542 bytes
and 0.70604 / 0.72788 / 0.78612 ms or 0.49750 / 0.51708 / 0.56437 ms
respectively (p50 / p95 / p99). Neither projection identified the
design owner or the reading roles of the decorated page.

The [opt-in run](results/sections/binding.json) repeats 201 calls per
operation. For the first lesson, page design alone took 0.05983 /
0.06208 / 0.07375 ms in WASM and 0.04600 / 0.04667 / 0.05138 ms in
the addon. The 3,902-byte record is unchanged by the glyph switch
because its text already lives in page decorations. The combined
reply took 8,971 bytes without glyphs. Reading the three typed
content findings took 977 bytes and 0.00704 / 0.00879 / 0.01496 ms
or 0.00550 / 0.00583 / 0.00608 ms respectively. The two designed
contents rows require 2,298 bytes or 7,770 with their own printed
glyphs. A part opener needs 535 bytes in either mode.
The same unstripped release build with IDML import grew from
13,020,192 to 13,056,897 bytes for the standalone WASM module,
12,534,096 to 12,568,160 bytes for the Node addon and 12,095,248 to
12,112,800 bytes for the shared library on macOS arm64.

### Vertical alphabetic axis (#2572)

[Baseline](results/composed/vertical-axis-before.json) on the M4
with 13 pre-registered faces, 27 timed cases and 101 warm repetitions
per case after five warmups. [Procedure](CONFORMANCE.md#alphabetic-baselines-and-rotated-letters-2572).
Host build uses 1.x `buildDocument`. Native compose uses the already
opened document. Retained edit alternates ABC and ADC, checking each
snapshot against an independent composition outside the timer. File
output and validation are separate. Times are p50 / p95 / p99 in ms.

| 12 pt on 16 pt, vertical | 1.x WASM | 1.x addon | Native compose | Native edit |
| --- | --- | --- | --- | --- |
| EB Garamond ABC | .2002 / .3159 / .4093 | .1737 / .2522 / .3688 | .1616 / .1655 / .1942 | .00367 / .00388 / .00413 |
| Klee One after code | .0863 / .1575 / .1947 | .0719 / .0917 / .1036 | .1897 / .1956 / .1980 | .00729 / .00750 / .00871 |
| Zen Maru Gothic after bold 中 | .0539 / .0912 / .1262 | .0514 / .0831 / .1281 | .1940 / .1994 / .2031 | .00604 / .00617 / .00625 |

For the last row, full composition initially requests 1,135,160 bytes
in 8,703 allocations. The retained operation requests 6,529 in 64.
The initial run measures an incorrectly upright ABC on this line.

The [corrected run](results/composed/vertical-axis-after.json) repeats
the same native operations. The 1.x observations above are reused.

| 12 pt on 16 pt, vertical | Native compose | Native edit | Compose allocations and bytes |
| --- | --- | --- | --- |
| EB Garamond ABC | .1605 / .1720 / .1905 | .00371 / .00400 / .00471 | 7,831 and 732,988 |
| Klee One after code | .1919 / .2012 / .2220 | .00746 / .00779 / .00821 | 8,726 and 810,874 |
| Zen Maru Gothic after bold 中 | .1943 / .2023 / .2107 | .00608 / .00638 / .00717 | 8,690 and 1,131,838 |

The family offset costs eight bytes per materialized line, including
the extra line inside a code label. The Zen Maru Gothic edit requests
6,537 bytes in 64 allocations. This fixes placement without a measured
speed gain. These one-line edits do not exercise downstream page flow.

### Joined strokes in Japanese and Chinese paragraphs (#2573)

[Baseline](results/composed/dash-rules-before.json) on the M4 with
18 registered faces. [Procedure](CONFORMANCE.md#the-position-of-cjk-dash-rules-2573).
The 48 timed cases include 101 warm repetitions after five warmups.
The native edit toggles two dashes and one, checking each result
against a fresh composition. Opening, parsing, composition, first
page, allocations and damage are recorded separately where available.
PDF output, disk I/O and checks are outside the timer.

| 12 pt Noto Serif JP, mainland, em dash pair | 1.x WASM build | 1.x addon build | Native compose | Native edit |
| --- | --- | --- | --- | --- |
| Horizontal | .0907 / .1016 / .1208 | .0533 / .0797 / .1244 | .2016 / .2304 / .3439 | .00604 / .00808 / .01208 |
| Vertical | .2263 / .3707 / .4736 | .2173 / .2914 / .3622 | .1992 / .2063 / .2175 | .00583 / .00625 / .00688 |

Values are p50 / p95 / p99 in ms. Both native edits request 8,884
bytes in 66 allocations. Initial full composition uses 894,260 and
896,849 bytes respectively. Both native results misplace the rule.

The [corrected run](results/composed/dash-rules-after.json) repeats
the same control and hosts. Native p50 / p95 / p99 in ms follow.

| Direction | Compose | Edit | Compose requests / bytes | Edit requests / bytes |
| --- | --- | --- | ---: | ---: |
| Horizontal | .19354 / .20729 / .21746 | .00563 / .00583 / .00592 | 8,682 / 894,260 | 66 / 8,884 |
| Vertical | .19154 / .20138 / .20588 | .00554 / .00588 / .00725 | 8,696 / 897,305 | 66 / 8,884 |

Vertical composition requests 456 additional bytes and one more
allocation. The retained edits use the same space. The horizontal
1.x full build is still faster. The two corrected runs match across
416 PDF byte streams. Timings vary between runs. This one-line
measurement isolates placement and a retained change to the text.
It does not measure continuous typing or repagination.

### Upright glyphs and punctuation (#2574)

[Before changing placement](results/composed/upright-before.json),
same M4, binaries, registered fonts and 101 samples after five warmups
as the preceding run. Each edit changes の to と and back. The
driver verifies pages and diagnostics against an independent full
composition after each step, outside the timer. Times are p50 / p95 /
p99 in ms. Both 1.x columns measure a warm build.

| Row | 1.x WASM | 1.x addon | Native compose | Native edit |
| --- | --- | --- | --- | --- |
| Horizontal Noto Serif JP, kana | .1299 / .1541 / .1701 | .1375 / .1933 / .2751 | .1970 / .2030 / .2155 | .00571 / .00592 / .00604 |
| Vertical Noto Serif JP, kana | .1945 / .2203 / .2537 | .1285 / .1885 / .2609 | .2078 / .2150 / .2324 | .00579 / .00621 / .00763 |
| Vertical Klee One, 17.5 pt | .1982 / .2477 / .3023 | .1376 / .2140 / .2358 | .1958 / .2024 / .2050 | .00529 / .00542 / .00671 |
| Vertical Noto Serif SC, explicit upright | .1178 / .1374 / .1432 | .1033 / .1241 / .1357 | .2064 / .2243 / .2360 | .00863 / .01004 / .01213 |

Native vertical kana takes 8,816 requests for 1,570,913 bytes, an
edit 63 for 10,707. Explicit upright takes 8,818 for 1,816,432 bytes
and 136 for 16,880 respectively. All 24 timed rows and the separate
source and printed results use the same inputs.

The [companion runs](results/composed/upright-companions-before.json)
add 16 measured rows under the same protocol at `bfcbf2ef6`. The
Japanese Noto Serif JP fullwidth pair takes .22354 / .35692 / .50063 ms
to build in 1.x WASM, .22392 / .35971 / .66996 in the 1.x addon and
.21004 / .31217 / .55250 to compose in Rust. Native edits take
.00596 / .01242 / .01521 ms and 64 requests for 10,487 bytes.
These samples include substantial tail variation.

The [upright replay](results/composed/upright-after.json) and
[companion replay](results/composed/upright-companions-after.json)
repeat the same inputs after positioning. Native p50 / p95 / p99
in ms follow.

| Row | Compose | Edit | Compose requests / bytes | Edit requests / bytes |
| --- | --- | --- | ---: | ---: |
| Horizontal Noto Serif JP, kana | .20446 / .21121 / .21683 | .00600 / .00621 / .00646 | 8,805 / 912,618 | 63 / 10,707 |
| Vertical Noto Serif JP, kana | .20504 / .21663 / .25950 | .00596 / .00617 / .00704 | 8,815 / 915,553 | 63 / 10,707 |
| Vertical Klee One, 17.5 pt | .20004 / .21217 / .22438 | .00538 / .00554 / .00575 | 8,799 / 914,234 | 61 / 8,008 |
| Vertical Noto Serif SC, explicit upright | .20425 / .21000 / .21525 | .00875 / .00900 / .01075 | 8,815 / 1,158,576 | 138 / 17,002 |
| Vertical Noto Serif JP, fullwidth pair | .20275 / .22617 / .24513 | .00654 / .00763 / .01221 | 8,805 / 1,075,502 | 64 / 10,487 |

Vertical Noto Serif JP kana requests 655,360 fewer bytes during full
composition. The explicit upright edit needs two extra allocations
and 122 more bytes. The median for composing vertical kana is close
to its earlier value and p99 rose from .23242 to .25950 ms. The
test measures one small document at a time. Allocation volume and
resident memory are different metrics. This measurement does not
establish a latency improvement.

### Positioned edit predictions (#2575)

Use a release session WASM module and native Node addon from the same
revision. Run from the repository root with the workspace TypeScript
client built. The [before packet](results/composed/preview-before.json)
uses b5dafbe9d, Node 24.22.1 and the M4 host above.

```sh
node rust/migration/composed/preview-timing.mjs "$wasm" "$addon" "$new" --before
```

Run the new version with `rust/migration/results/composed/preview-before.json`
in place of `--before`. The tool creates a new file exclusively. It
compares both engines and the default prediction hashes. The 13 edits
include a detached initial and hanging quote, Arabic, a tab leader,
wrapped inline code, a formula and punctuation and ruby in each
vertical direction. The interactive field needs a document pass and
has a null prediction. Keep that control distinct from a measured
paragraph. Each timing includes the public JS call and decoding,
with 10 warmups and 301 forward observations. Reverse the committed
edit outside the timer. Read the first placed line separately.
Response sizes are bytes of compact UTF-8 JSON after decoding.

Before adding glyphs, the vertical-rl punctuation prediction takes
.015708 / .018083 / .025167 ms at p50 / p95 / p99 through WASM and
.010125 / .01150 / .012292 ms through the addon. The prediction is
184 bytes and the committed detailed line is 2,229 bytes. There is
no typed indication that the two pairs are combined.

The [positioned replay](results/composed/preview-after.json)
verifies the original 13 digests. The unoptimized release WASM file
grows by 3,780 bytes and the Node addon grows by 17,280 bytes. Values
in ms below include receiving all lines. The last column gives the
metrics-only and positioned JSON response sizes.

| Edit | WASM p50 / p95 / p99 | Native Node p50 / p95 / p99 | Bytes |
| --- | ---: | ---: | ---: |
| Vertical punctuation, metrics only | .01608 / .01750 / .02504 | .00921 / .01017 / .01029 | 184 |
| Vertical punctuation | .04883 / .05188 / .07871 | .03463 / .03538 / .04383 | 184 / 2,177 |
| Vertical reading | .10071 / .10779 / .11733 | .07446 / .07667 / .08488 | 2,452 / 5,152 |
| Two code frames | .10850 / .11983 / .18863 | .07667 / .08142 / .11108 | 223 / 6,829 |
| Four parts of a code example | .15496 / .16442 / .17996 | .10675 / .11596 / .13763 | 706 / 9,242 |

These are isolated edit and transfer costs. The opening example
predicts a possible line but reports that its neighbours may move.
The interactive field still returns the four bytes of JSON null.
The test records both the commit and the first line read even when
that line is a separate hanging quote. Do not use the latter as a
measure of the entire paragraph.

### Isolated fields, colours and link targets before #2576

The [native packet](results/composed/inline-edits-before.json) and
[session packet](results/composed/inline-session-before.json) use
f812c02dd on the same M4. One chapter repeats a row with an explicit
page break between copies. Alternate the middle row's price 52,5 and
107,50, an eight-point colour sample or the destination of the
Café link in [the tabbed menu](fields-book.json). Use that book's
Lora Regular as in the aligned-field comparison. Each change alters
the length of the source. Each edition has 2n − 1 blocks. Keep both
originals and fresh compositions alive for comparisons. Five warmups
precede 101 alternating measurements, including the retained edit
but excluding the checks and the separate preview. The returned
counters distinguish parsing a whole chapter from measuring a
paragraph and replacing a physical page.

Use a new empty directory `out`. From `rust` run the native example.
On macOS the optional `/usr/bin/time -l` log reports peak resident
bytes of the entire comparison process, including controls and the
font bytes. On another platform omit that prefix. Allocation counts
and cumulative requested bytes are specific to each operation.
For the new implementation append `--require` to the example and
remove `--before` from the report command.

```sh
cargo build --offline --locked --release --no-default-features \
  -p postext-engine --example inline_edits
for n in 100 500 1000 5000
do
  for k in field swatch link
  do
    /usr/bin/time -l env PATH="" target/release/examples/inline_edits "$k" "$n" 101 \
      >"$out/$k-$n.json" 2>"$out/$k-$n.log"
  done
done
python3 -B migration/composed/inline-edits.py "$out" --before
```

From the repository root run the original public builder with its
actual cache and layout tapes on each host. Supply `POSTEXT_NATIVE_PATH`
for the 1.x native kernel. The other script uses the two release
session artifacts. Use the recorded session packet as the final
argument in place of `--before` for a new run.

```sh
for backend in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$backend" \
    node rust/migration/composed/inline-builder.mjs "$out/builder-$backend.json"
done
node rust/migration/composed/inline-timing.mjs "$wasm" "$addon" "$out/session.json" --before
node rust/migration/composed/inline-check.mjs "$wasm" "$addon" \
  "$out/builder-wasm.json" "$out/builder-native.json" "$out/check.json" --before
```

Every native baseline change preserves the other n − 1 physical pages
and measures one paragraph, yet all 2n − 1 blocks are parsed. The
fast null return on preview means the operation is unavailable.
The 5,000-page case gives the following edit p50 / p95 / p99 in ms.

| Row | Direct Rust | Session WASM | Session Node | Native median requests / bytes |
| --- | ---: | ---: | ---: | ---: |
| Field | 14.846 / 15.264 / 15.357 | 20.025 / 20.759 / 20.870 | 16.735 / 19.030 / 20.738 | 320,213 / 38,180,559 |
| Swatch | 13.287 / 14.181 / 14.564 | 17.935 / 22.411 / 24.494 | 15.333 / 17.074 / 18.030 | 320,187 / 37,793,406 |
| Link | 12.113 / 12.508 / 12.838 | 17.100 / 17.899 / 18.024 | 13.629 / 14.196 / 14.616 | 245,245 / 31,109,518 |

Each session edit receives only the replacement plus offsets. The
1.x builder is given an already assembled string for the changed
chapter. Check every row outside the timer. The comparison reads
text, source offsets, placement, field paint and link destinations.
The baseline session has no link destination field. Preserve this
difference in the report.

### Isolated fields, colours and link targets after #2576

Repeat the [baseline](#isolated-fields-colours-and-link-targets-before-2576)
with the switches described there. Omit `--before` from
`inline-check.mjs` to require every destination. Both public 1.x
builder runs supply preassembled Markdown and use their real
measurement cache and layout tapes. Direct Rust, session WASM and
native Node use range edits on an existing session. These measure
different public operations. A caller constructing a new Markdown
string also pays that cost. Timings are local observations on M4,
with other verification jobs running during parts of the capture.
Use each before/after pair and its work counters to assess reuse.

The [direct Rust run](results/composed/inline-edits-after.json)
performs 1,212 measured edits. Each checks against a fresh composition.
In all twelve size and input combinations one paragraph is parsed
and measured. The engine damages and replaces one page. Every other
page keeps its allocation. These are 101 observations per cell at
p50 / p95 / p99, in ms. The byte column counts allocation requests,
including temporary buffers.

| Field pages | Before | After | Median requested bytes before / after |
| ---: | ---: | ---: | ---: |
| 100 | .27525 / .30013 / .31275 | .00963 / .00996 / .01121 | 775,897 / 23,439 |
| 500 | 1.32421 / 1.50558 / 1.78879 | .01196 / .01446 / .02221 | 3,794,315 / 25,793 |
| 1,000 | 2.91183 / 3.34292 / 5.35154 | .01096 / .01921 / .03733 | 7,569,794 / 26,001 |
| 5,000 | 14.84596 / 15.26358 / 15.35717 | .01808 / .04483 / .05171 | 38,180,559 / 31,958 |

At 5,000 pages the field median falls from 320,213 to 263 allocation
requests. The elapsed time for a useful speculative paragraph is
.03942 / .08742 / .10392 ms. Whole-process peak resident bytes move
from 179,601,408 to 155,385,856, including two independent controls.
Changing a colour takes .01033 / .01375 / .01821 ms and a link
.01988 / .02617 / .04625 ms. All these cases meet the 4 ms
hypothesis even at p99. They have a stable flow and one changed
row. No such claim follows for a link label that grows by a page.

| 5,000 pages | Public 1.x WASM | Public 1.x addon | Session WASM | Session addon |
| --- | ---: | ---: | ---: | ---: |
| Field | 1155.26 / 1323.91 / 1411.95 | 1177.07 / 1233.56 / 1246.43 | .07688 / .11858 / .15075 | .02775 / .07138 / .10750 |
| Swatch | 1153.43 / 1273.91 / 1332.66 | 1145.66 / 1220.97 / 1343.74 | .02721 / .03317 / .06771 | .02079 / .02371 / .05667 |
| Link | 1171.09 / 1315.35 / 1412.97 | 1228.63 / 1348.70 / 1381.78 | .03800 / .04388 / .05813 | .02871 / .03042 / .03896 |

[1.x WASM](results/composed/inline-builder-wasm.json) ·
[1.x addon](results/composed/inline-builder-native.json) ·
[retained hosts](results/composed/inline-session-after.json) ·
[short predictions](results/composed/preview-fields.json).
The isolated price case that returned null in #2575 now returns
195 bytes of metrics or 3,025 bytes of positioned data.
The earlier null is verified separately. The other twelve default
hashes remain unchanged.

### Reading editions with typed inline objects (#2577 and #2578)

The [before capture](results/composed/inline-reader-before.json)
uses fcf710a6e and the unchanged laboratory session binaries from
7e274c319. Run on the same M4 and Node 24.22.1 as the preceding
experiment. Both public 1.149.1 kernels must be available. Set
`POSTEXT_NATIVE_PATH` to the corresponding 1.x addon and `session`
to the directory of the session release artifacts. Use a new folder
for every run.

```sh
set -eC
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$backend" \
    node rust/migration/composed/inline-reader.mjs "$out/$backend" \
    > "$out/$backend.json"
done
(cd rust && cargo build --release --locked --offline \
  --features pdf,raster -p postext-engine --example contents_publication)
PATH="" rust/target/release/examples/contents_publication "$out/rust" \
  --inline-reader > "$out/rust.json"
node rust/migration/composed/reader-objects.mjs \
  "$session/postext_session.wasm" "$session/postext-session.node" \
  "$out/sessions" > "$out/sessions.json"
python3 -B rust/migration/composed/reader-objects.py \
  "$out/wasm" "$out/native" "$out/rust" "$out/sessions" > "$out/check.json"
```

Pass `--before` after the session output directory only for the old
revision. Every timed export uses a retained three-page view with the
same five warm-ups, 101 samples and a repeatability check outside the
timer. Adaptive and fixed reading editions omit font files. PDF embeds
them. The Rust executable records the requested allocation counts
and bytes. The two session clocks include the call and result copy.
Their additional opening measurement uses a new session and excludes
font registration. The legacy package has no matching public adaptive
HTML operation in this control.

Both original engines write identical packages, including the 6,648
byte reflowable EPUB with 12 swatches and 24 labels. The initial Rust
HTML takes 0.00846 / 0.00854 / 0.00858 ms, the EPUB 0.07242 / 0.07496 /
0.11425 ms at p50 / p95 / p99. They contain 12 invisible markers,
one private-use marker and no typed label or swatch elements. The
session captures agree byte for byte with this incomplete output.
Across SVG and XHTML the fixed EPUB has 24 and 26 leaked markers
respectively by character type. Keep this archive record unchanged.

### Retained colour keys and labels after the writer change

Repeat the [same commands](#reading-editions-with-typed-inline-objects-2577-and-2578).
The [second capture](results/composed/inline-reader-after.json)
includes both the literal empty spelling and the reading elements.
It precedes changes to the fixed projection. The three current
engines return identical files. Times are milliseconds. The session
measurements include a copy to a Node buffer.

| Engine and format | Bytes | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: |
| Rust HTML | 8,053 | 0.02583 | 0.05663 | 0.07346 |
| WASM HTML | 8,053 | 0.13563 | 0.20263 | 0.33717 |
| Native addon HTML | 8,053 | 0.03163 | 0.03367 | 0.04750 |
| Rust EPUB | 4,445 | 0.11250 | 0.11754 | 0.18154 |
| WASM EPUB | 4,445 | 0.16388 | 0.49288 | 0.61096 |
| Native addon EPUB | 4,445 | 0.11850 | 0.33188 | 0.41017 |

After the parser correction alone Rust used 106 allocations and
21,108 requested bytes for HTML, 361 and 503,498 for EPUB. With
styled elements and accessible labels these become 324 and 49,174,
581 and 541,093. Additional work includes parsing formatted label
words, formatting shape properties, style names and compressing
more markup. Under `/usr/bin/time -l` one `--smoke` pass across
all formats has a maximum resident set of 13,549,568, 13,402,112
and 13,418,496 bytes for the initial, parsing and writer builds.
The corresponding peak memory footprints are 8,438,144, 8,257,944
and 8,208,768 bytes. These small differences and timings taken
during concurrent compilation are descriptive. A single run does
not isolate the cost of the transport.

### Fixed objects and annotations (#2578)

Use the [same three-page publication](#reading-editions-with-typed-inline-objects-2577-and-2578).
Pass `--fixed` as the last argument to `reader-objects.mjs`
with the new binaries. Match the opened document title as well
as the export metadata because the embedded SVG reads the title
of the snapshot. Retain the previous files from 17f7a7787 in
`$old`. Use a fresh output directory for the new measurements.

```sh
python3 -B rust/migration/composed/fixed-objects-check.py \
  "$out/wasm" "$out/native" "$old" "$out/rust"
```

The [previous files](results/composed/inline-reader-after.json)
already include the empty-bracket correction. Both passes time 101
exports with five warm-ups. The medians for allocations and requested
bytes are measured inside Rust. Each row uses the same fixed edition.

| Format | p50 before in ms | p50 now | p95 | p99 | Output bytes | Allocations | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fixed HTML | 0.43175 | 0.44742 | 0.48446 | 0.52500 | 129,181 | 630 | 1,386,009 |
| Fixed EPUB | 2.85913 | 3.09725 | 3.47954 | 3.60658 | 38,034 | 1,159 | 1,861,256 |
| PDF/UA-1 and A-2u | 6.05400 | 6.38821 | 7.39058 | 8.59963 | 108,548 | 2,524 | 1,624,611 |

The fixed copies include physical offsets on lines that contain
objects. PDF adds 4,249 bytes for structure, accessible names,
logical words and the link annotations. These are measurements of
publication from retained geometry. They exclude shaping and input
resolution.

The [reproduction record](results/composed/inline-reader-fixed.json)
includes direct Rust, both session hosts and 1.149.1 controls.
Run [preview-timing.mjs](composed/preview-timing.mjs) with the
same 301 measured edits as #2575. All 13 metric-only replies retain
their hashes. The detailed label prediction grows from 3,025 to
3,080 bytes and the committed line from 3,225 to 3,280. The formula
prediction grows from 4,353 to 4,396 and the line from 4,633 to
4,676. The remaining eleven pairs retain their sizes.

### Code inside multilingual and transformed text (#2579)

Use the [inline code probe](composed/inline-code.mjs) with the
existing native addon and the workspace's pinned JS packages. Set
`POSTEXT_NATIVE_PATH` to the 1.149.1 addon. Build the release
example with `cargo build --locked --release --no-default-features
-p postext-engine --example inline_code` in `rust/`, then run from
the repository root. Keep the two host captures for both passes.

```sh
out=$(mktemp -d)
scripts=rust/migration/composed
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$scripts/inline-code.mjs" \
    --neighbours --measure > "$out/$host"
done
python3 -B "$scripts/replay-code.py" rust/target/release/examples/inline_code \
  "$out/wasm" --measure > "$out/rust"
python3 -B "$scripts/inline-code.py" "$out/wasm" "$out/native" \
  "$out/rust" --neighbours --report "$out/report.json"
```

The replay helper starts a separate process only to recover
remaining rows from a historical build that exits at a rejected
document. Each engine invocation has an empty `PATH`. Four explicit
errors in the [a0442b118 baseline](results/composed/code-neighbours-before.json)
remain in the comparison. The strict gate `--require` rejects them.
Use `--fallback` on the replay helper to also allow fonts registered
for other families. Keep the comparison policies separate.

Ten small documents use 101 samples after five warm-ups. Each
native sample opens a new document with the same font registry,
reports the first page, completes layout, then alternates the
word `echo` and `print` in an independent retained session. The
checks compare every page and diagnostic with fresh builds after
timing. Medians in milliseconds on the M4 are shown below. The full
report includes p95 and p99, allocated bytes and calls, page reuse
and the two 1.x build distributions.

| Width in pt and content | Open | First page | Compose | Edit | Edit bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 59, short Japanese quotation | 0.01075 | 0.19462 | 0.19679 | 0.02608 | 41,407 |
| 59, mixed code word | 0.01054 | 0.20037 | 0.20246 | 0.03583 | 58,660 |
| 59, CJK body | 0.01033 | 0.16512 | 0.16675 | 0.00875 | 17,826 |
| 97, uppercase title | 0.00996 | 0.14729 | 0.14875 | 0.00842 | 21,069 |
| 97, small-cap paragraph | 0.01121 | 0.19950 | 0.20125 | 0.00662 | 19,197 |

### Labels and code inside cell composition (#2579)

Use the [neighbour replay](#code-inside-multilingual-and-transformed-text-2579)
and a new directory. Replace `--neighbours` with `--object-cells`
on both the JS producer and the Python comparator. Also pass
`--object-cells` to `replay-code.py`. Both JS hosts use their
original 1.149.1 layout. Six 59 pt witnesses include 101 edits.
The [pre-change report](results/composed/code-cells-before.json)
comes from the same a0442b118 executable and keeps the failed
dotless-i edit in the results.

| Example | Compose p50 in ms | p95 | p99 | Edit p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| One code word | 0.169917 | 0.218000 | 0.490666 | 0.008583 | 0.012208 | 0.027750 |
| Two code words | 0.167541 | 0.213208 | 0.392417 | 0.010791 | 0.014666 | 0.022916 |
| Latin label | 0.170042 | 0.183541 | 0.207792 | 0.010250 | 0.011500 | 0.013458 |
| Mixed label | 0.176459 | 0.290292 | 0.383917 | 0.011666 | 0.018125 | 0.021334 |

Pass `--code-breaks` after the before file when running the #2575
prediction comparison on a build that includes this correction.
This checks both digests and the exact nine strings in the revised
narrow example. The historical control remains unchanged.

### Interior code spaces and hyphens in CJK (#2579)

The two captures use identical inputs at eleven measures from 25 to
326 pt in horizontal and vertical text. As for `--object-cells`,
run `inline-code.mjs --cell-joins --measure` on each engine. Pipe
the WASM JSONL to `inline_code --declared --placement --measure`
with an empty PATH. Use `inline-code.py --cell-joins` on the three
captures. To inspect the runs, use `--cell-runs` on JS and Python,
omit `--placement` on Rust and omit `--measure` throughout. Keep
the outputs in separate files. The [position report](results/composed/code-joins-before.json)
and [source and run report](results/composed/code-runs-before.json)
compare the two 1.149.1 hosts against the a0442b118 executable.
Both projections cover 264 cases, 1,002 lines and 414 frames.
Only 12 cases matched all physical positions. Six matched the
full inner run and source projection. Eight position witnesses have
101 samples each. For `echo-test` at 59 pt horizontally the native
compose p50, p95 and p99 were 0.199959, 0.215417 and 0.222667 ms.
The edit took 0.009875, 0.010750 and 0.012542 ms. These measurements
include an incorrect line choice and cannot demonstrate a speedup.

### Measured code and label joins after #2579

Use the same commands and the three original timed control pairs
from [the multilingual input](#code-inside-multilingual-and-transformed-text-2579),
[the cell placements](#labels-and-code-inside-cell-composition-2579)
and [the two word views](#interior-code-spaces-and-hyphens-in-cjk-2579).
Require equality with `--require`. The [neighbour](results/composed/code-neighbours-after.json),
[object](results/composed/code-cells-after.json) and
[join](results/composed/code-joins-after.json) reports contain all
24 witnesses with 101 samples per timing, including the original
two host builds, initial opening, first page, composition, edits
and allocation counts. The table uses elapsed milliseconds and
median requested bytes per edit. Same Apple M4 with 32 GiB.
Captured after the workspace tests completed.

| Example | Compose p50 | p95 | p99 | Edit p50 | p95 | p99 | Bytes before → now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 59 pt quotation with a two-word example | 0.251791 | 0.256917 | 0.270917 | 0.043791 | 0.044542 | 0.048459 | 58,660 → 64,257 |
| 97 pt small capitals | 0.244167 | 0.283958 | 0.318125 | 0.007416 | 0.009291 | 0.012750 | 19,197 → 19,261 |
| 59 pt single word | 0.226667 | 0.266375 | 0.535833 | 0.009917 | 0.016666 | 0.045583 | 17,826 → 18,700 |
| 59 pt two words | 0.228625 | 0.287583 | 0.607959 | 0.012500 | 0.017250 | 0.029125 | 23,876 → 27,273 |
| 59 pt hyphen | 0.239583 | 0.261583 | 0.285917 | 0.011250 | 0.014125 | 0.023000 | 22,082 → 23,007 |
| 59 pt vertical, three words | 0.226583 | 0.251417 | 0.304167 | 0.014750 | 0.015625 | 0.018959 | 30,695 → 34,262 |
| 59 pt vertical, mixed | 0.233250 | 0.272542 | 0.455375 | 0.015708 | 0.019667 | 0.025209 | 29,226 → 32,612 |

These results show the cost of retaining the additional boundaries.
The two-word composition previously took 0.167541 ms at the median
and placed the wrong box. It now takes 0.228625 ms. The edit requests
3,397 more bytes. All 24 native edit p99s remain below 0.102 ms for
these small inputs. None exercises long reflow.

For [session previews](results/composed/preview-code-joins.json)
pass `--code-breaks` after the before file to `preview-timing.mjs`.
The code-wrap response grows from 473 to 1,182 bytes with all nine
lines. Its median WASM request takes 0.058375 ms and the native Node
call takes 0.040542 ms. The positioned response uses 9,868 bytes.
The other twelve metric-only digests match the earlier packet.

## Height changes in ordinary flow before #2580

See [ADR 213](DECISIONS.md#213--rejoin-body-text-at-a-verified-paragraph-boundary).
Use [the same words and dimensions](composed/reflow.json) in each
process. On a continuous text stream a 144 by 80 pt frame holds
five 16 pt lines. At the middle replace `El café está listo.` with
`Vuelve el último tren por la vía cercana.` and reverse the edit.
Widow and orphan constraints leave one spare line in alternating
frames. The four controls absorb the change on one page, transfer
a paragraph to the next page, cross a column on a two-column sheet
or force an extra page. There are no explicit breaks. The double
column case has seven paragraphs per sheet.

Use the [native probe](../crates/engine/examples/flow_edits.rs)
and a new directory. Build the [session artifacts](../crates/session/README.md)
and the existing JS package with the pinned kernels. Supply paths
to the standalone WASM module and Node addon from the same commit.
For the builder use the regular native kernel as `POSTEXT_NATIVE_PATH`.
All commands run at the repository root.

~~~sh
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example flow_edits)
mkdir "$out/native"
for n in 100 500 1000 5000
do
  for k in one two columns tail
  do
    /usr/bin/time -l env PATH="" rust/target/release/examples/flow_edits "$k" "$n" 101 \
      > "$out/native/$k-$n.json" 2> "$out/native/$k-$n.log"
  done
done
c=rust/migration/composed
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$c/reflow-builder.mjs" "$out/$host.json"
done
node "$c/reflow-sessions.mjs" "$wasm" "$addon" "$out/session.json" --before
python3 -B "$c/reflow-report.py" "$out/native" "$out/session.json" "$out/rust.json" \
  --hosts "$out/wasm.json" "$out/native.json"
~~~

The macOS `time -l` log includes peak resident memory for the entire
process, including the two fresh controls. Omit the timing wrapper
on platforms without that option. The probe counts allocator requests
inside each operation. The first changed page means the first
provisional page callback at the edit's page index, in the same
sample as the edit. The check for equal pages runs afterwards.
The original builder receives a preassembled string and uses cache
and tapes. Only the session operations accept a source range.
The session projection includes every line's page, column, text,
UTF-16 interval, rectangle and baseline in 0.00001 pt increments.
The JS caller checks the full projection in both directions, then
the entire middle page and final line on every timed iteration.
The Rust probe compares every page on every edit. Work at the
binding boundary includes argument and reply conversion.

The [Rust](results/composed/reflow-native-before.json) and
[WASM and Node session](results/composed/reflow-session-before.json)
controls use 03d82958c with these probes, five warmups and 101
samples per cell on an Apple M4 with 32 GiB. Node 24.22.1 on
macOS arm64. Host captures ran concurrently, so compare work as
well as wall times. Times are milliseconds. Peak memory, first
composition, p50, p95 and p99 and preview timings are in the files.

| 5,000 pages | First changed p50 | Commit p50 | p95 | p99 | Requested bytes p50 | Revisited paragraphs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| One page | 14.916417 | 31.458041 | 44.497750 | 61.376666 | 29,743,120 | 15,000 |
| Two pages | 11.844917 | 23.220625 | 26.456792 | 31.483875 | 34,558,962 | 17,500 |
| Two columns | 23.515208 | 43.262625 | 59.929750 | 65.556375 | 70,355,890 | 35,000 |
| Changing page count | 13.303291 | 22.067167 | 23.497041 | 25.746833 | 37,801,250 | 20,000 |

All four cases parse one paragraph and measure it once. Each emits
5,000 provisional pages on the reverse edit. The first three retain
4,999, 4,998 and 4,999 old pages respectively. None meets a 16 ms
median for this size. In the first case retained WASM takes
27.567208 / 30.728792 / 35.132916 ms and Node takes
22.072167 / 32.022333 / 40.847709 ms.

The [1.x WASM builder](results/composed/reflow-builder-wasm.json) and
[1.x Node native builder](results/composed/reflow-builder-native.json)
completed the same 16 cells at 1.149.1. The two directions of every
cell match the retained sessions on the projected fields. For example
the 5,000-page case with one changed sheet takes 867.265 /
1,213.158 / 1,855.958 ms with the WASM kernel and 834.108 /
1,074.123 / 1,672.692 ms with the native kernel. Moving a paragraph to
the second page takes 2,812.947 / 3,510.531 / 5,711.615 ms and
2,621.700 / 3,334.068 / 3,867.096 ms respectively. These include the
1.x full document return and exclude construction of the input string.
The host ran both builders concurrently. These observations cannot
isolate the cost of crossing a binding or rank the two kernels.

## Height changes in ordinary flow after #2580

Repeat the [baseline protocol](#height-changes-in-ordinary-flow-before-2580)
at 8b25d17f1 with `--require` after `101` in the native loop. The
baseline can be built at 708ed483e. Use a fresh output directory,
the same pinned 1.x captures and the new session binaries. Replace
the last two commands with the following.

~~~sh
prior=rust/migration/results/composed/reflow-session-before.json
pinned=rust/migration/results/composed/reflow-builder
node "$c/reflow-sessions.mjs" "$wasm" "$addon" "$out/session.json" "$prior"
python3 -B "$c/reflow-report.py" "$out/native" "$out/session.json" "$out/rust.json" \
  --prior "$prior" --hosts "$pinned-wasm.json" "$pinned-native.json"
~~~

The [in-process recording](results/composed/reflow-native-after.json)
and [session recording](results/composed/reflow-session-after.json)
include 100, 500, 1,000 and 5,000 pages. Times below are milliseconds
at 5,000 pages on the same Apple M4. The three timed paths ran in
separate intervals. All use five warmups and 101 timed changes per
case and size. Times exclude the independent snapshot comparison.
Requested memory counts allocation and reallocation requests during
the operation. It is separate from the process peak resident set.

| Ordinary Rust edit | First changed p50 | Commit p50 | p95 | p99 | Requests p50 | Bytes p50 | Revisited paragraphs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| One page | 0.020542 | 0.021792 | 0.031000 | 0.036000 | 240 | 34,457 | 3 |
| Two pages | 0.027750 | 0.029708 | 0.041709 | 0.084625 | 436 | 52,775 | 7 |
| Two columns | 0.022833 | 0.024000 | 0.030667 | 0.038625 | 272 | 43,059 | 7 |
| Changing page count | 11.484250 | 19.149875 | 20.950583 | 22.053292 | 225,487 | 37,875,906 | 20,000 |

| Session edit | WASM p50 / p95 / p99 | Node native p50 / p95 / p99 |
| --- | ---: | ---: |
| One page | 0.035250 / 0.038875 / 0.052459 | 0.027125 / 0.030750 / 0.041958 |
| Two pages | 0.042750 / 0.046167 / 0.050000 | 0.033791 / 0.036208 / 0.050083 |
| Two columns | 0.035083 / 0.037875 / 0.041875 | 0.027167 / 0.029292 / 0.030750 |
| Changing page count | 30.164875 / 31.186916 / 31.610667 | 22.941417 / 23.951958 / 24.882917 |

The three bounded changes met the 4 ms hypothesis through p99
on these short paragraphs. Each replaces exactly the damaged pages,
reports only those pages and updates the reverse fragment addresses.
All 1,616 timed operations per implementation use the expected path.
Both directions in every cell preserve the original projected
lines, geometry, baselines and source intervals on both 1.x hosts.
The native probe also compares complete pages to a clean build.

The fourth case moves text through the second half of the book.
An extra page appears or disappears, so there is no unchanged
successor. This case still visits the whole flow and exceeds the
16 ms hypothesis at the median. The failed local attempt adds 74,656
requested bytes at 5,000 pages. Variation in full pass time does
not establish an improvement on this path. These figures are for
the engine and retained session calls. Resource IO, UI paint and
unrelated background tasks fall outside the timed interval.

## Figure slots before #2581

The [native probe](../crates/engine/examples/float_anchors.rs)
generates 66 documents using the same Lora files and 16 pt
grid as [the text reflow control](#height-changes-in-ordinary-flow-before-2580).
A second composition changes a short paragraph. Compare 132
states including the 100 by 14 SVG metadata in `resource.svg`.
The SVG body occupies 20.16 pt at a width of 144 pt and the
caption brings the figure to 44.41 pt. Both 1.x kernels agree on
all recorded fields. Each measurement uses five warmups then
101 samples on the 32 GiB Apple M4 with Node 24.22.1. The native
recording uses 553db7f55 plus the probe. Each host invokes
`buildDocument` with the original text. The Rust probe measures
composition of an adopted document, then records retained edits
separately. Verify every timed result outside its clock.

~~~sh
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example float_anchors)
bin=rust/target/release/examples/float_anchors
scripts=rust/migration/composed
env PATH="" "$bin" --inputs > "$out/inputs"
env PATH="" "$bin" > "$out/native-rust"
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$scripts/float-anchors.mjs" < "$out/inputs" > "$out/$host"
done
python3 -B "$scripts/float-anchors.py" "$out/inputs" "$out/wasm" "$out/native" \
  "$out/native-rust" "$out/summary.json"
~~~

Set `POSTEXT_NATIVE_PATH` to the 1.x addon for the native builder.
[Original controls](results/composed/float-anchors-before.json)
contain the input and result digests, exact differences, projected
figures, diagnostics and individual time and allocation percentiles.
Coordinates use 0.00001 pt increments. Figure records include
physical page, column, identifier, floating state, rectangle and
caption lines. Body records include the same page and column,
text, UTF-16 range, rectangle and baseline. Note text, titles and
caption glyphs are outside this projection.

The 132 states have 85 matching sets of figures, 104 matching
body streams and 120 matching page counts. All three projections
match on 81 states. The native solver reports 42 reservation cycles even
though the independent reference pass stabilizes. In five of
these cases the figure coordinates alone already agree. At
one column and eight groups, the top case takes 0.415875 ms p50,
3,008 requests and 788,450 requested bytes. The stable seven-group
control takes 0.347708 ms, 2,487 requests and 626,772 bytes.
The initial controls include 12 uses of a resource page number
where the host prints an abbreviated label, and 12 note cases.

## Reserving figure space after the anchor (#2581)

Run the [same commands](#figure-slots-before-2581) and append
`--before rust/migration/results/composed/float-anchors-before.json`
to the report command. The checker freezes both input and 1.x
digests, including old discrepancies. All timing samples use the
same protocol. [Results with ADR 214](results/composed/float-anchors-after.json)
are in milliseconds, with allocator requests counted separately.

| Control | Fresh p50 / p95 / p99 | Edit p50 / p95 / p99 | Fresh requests p50 | Fresh bytes p50 |
| --- | ---: | ---: | ---: | ---: |
| 1-top-steady | 0.345000 / 0.363458 / 0.373834 | 0.037042 / 0.039250 / 0.041250 | 2,487 | 626,596 |
| 1-top-edge | 0.388625 / 0.427250 / 0.454167 | 0.039792 / 0.043750 / 0.045792 | 2,746 | 691,281 |
| 1-bottom-note | 0.486000 / 0.518542 / 0.533292 | 0.046709 / 0.049917 / 0.071666 | 3,013 | 752,983 |
| 2-top-pair | 0.395209 / 0.404334 / 0.414792 | 0.042708 / 0.043292 / 0.048917 | 2,792 | 699,882 |

At the single-column threshold, edit p50 fell from 0.065500 to
0.039792 ms. The fresh p99 rose from 0.439000 to 0.454167 ms.
The main result is correct termination. Every case now settles
without exhausting the reservation loop and the 132 placements
have no overlapping figure rectangles. All 132 page counts
and figure sets match both 1.x hosts. Body projections agree
in 120 states. In each remaining state a resource reference
prints a folio in Rust and an abbreviated figure label in 1.x.
Track the distinction in #2582.

## Resource labels and destinations before #2582

Repeat [the figure commands](#figure-slots-before-2581) at
5a0607641 with the new probes, adding `--references` to both
invocations of the Rust example and to `float-anchors.py`.
Keep the same hardware, fonts, build profiles, five warmups and
101 samples. [Full baseline](results/composed/resource-refs-before.json)
includes 96 cases in two states apiece. Both 1.x builders agree.
All 192 page counts and figure sets agree with Rust, 140 body
projections match and 72 targets lead to the intended fragment
using the first location for their block. A citation takes over a
declared target in 96 states and a paragraph precedes its own
implicit figure in 24. There are 48 resource controls with a
folio feedback pass.

| Control | Fresh p50 / p95 / p99 ms | Edit p50 / p95 / p99 ms | Fresh bytes p50 |
| --- | ---: | ---: | ---: |
| after-page | 0.109584 / 0.118708 / 0.134375 | 0.007000 / 0.007959 / 0.009500 | 160,659 |
| before-page | 0.108167 / 0.110958 / 0.112125 | 0.005791 / 0.007875 / 0.007917 | 144,705 |
| implicit-page | 0.097709 / 0.103084 / 0.105416 | 0.006375 / 0.007375 / 0.008167 | 126,404 |
| anchor-folio | 0.086667 / 0.100834 / 0.122875 | 0.006667 / 0.007541 / 0.010000 | 132,941 |

Use the release WASM and Node session artifacts with raster and
IDML enabled, the built TypeScript session package and PyMuPDF.
Run in fresh output locations. Both files supplied to the session
runner are the original JSON Lines from the Rust example.

~~~sh
node "$scripts/resource-sessions.mjs" "$wasm" "$addon" "$out/inputs" "$out/native-rust" "$out/sessions" --before
python3 -B "$scripts/resource-exports.py" "$out/sessions" "$out/wasm" "$out/exports.json"
~~~

The [export baseline](results/composed/resource-exports-before.json)
checks 192 session states and 90 serialized outputs per host.
All byte pairs agree. The prefixed reference points back to its
paragraph in HTML and EPUB and its own page in PDF. Both Braille
encodings lose the label. None of the nine IDML files carries a
page link for these references. Both Word variants lack bookmarks
for the cited objects and the inline anchor. A page-form citation
leaves a question mark in the text. Keep the independent archive,
XML and PDF inspections alongside byte comparisons.

## Named fragment lookup and label feedback (#2582)

Repeat [the original case matrix](#resource-labels-and-destinations-before-2582)
with `--before rust/migration/results/composed/resource-refs-before.json`
on the Python layout comparison. This locks the inputs and both 1.x
projections and retains the original Rust projections for anchors.
Use the same 101-sample protocol in a separate run with no concurrent
builds. [Recorded results](results/composed/resource-refs-after.json)
include both 1.x hosts, native allocation counts, requested bytes,
pass counts, diagnostics and the actual destination of every case.

| Control | Fresh p50 / p95 / p99 ms | Edit p50 / p95 / p99 ms | Fresh bytes p50 |
| --- | ---: | ---: | ---: |
| after-page | 0.094125 / 0.095166 / 0.096667 | 0.006791 / 0.007917 / 0.008542 | 133,978 |
| before-page | 0.092792 / 0.096250 / 0.099792 | 0.005750 / 0.007875 / 0.007917 | 118,006 |
| implicit-page | 0.083833 / 0.087583 / 0.090875 | 0.005250 / 0.007334 / 0.008167 | 102,850 |
| anchor-folio | 0.088542 / 0.097958 / 0.117167 | 0.007500 / 0.007958 / 0.010416 | 133,037 |

For the 24 resource cases with an extra pass in the original build
(`page`, `folio`, `upper`, `policy`), the median of case p50s for a
fresh composition fell from 0.109375 to 0.092646 ms. Summed median
requested bytes fell from 3,793,006 to 3,110,182. Both states of
all 24 now resolve without folio feedback. The text anchor retains
its second pass and its fresh median increased from 0.086667 to
0.088542 ms, with 96 more requested bytes. The pending lookup for
a forward name has a cost. Keep these short, warm controls separate
from book and cold start measurements.

Repeat [the float matrix](#figure-slots-before-2581) without
`--references` and with
`--before rust/migration/results/composed/float-anchors-after.json`.
[All 132 states](results/composed/float-anchors-references.json)
now match, including the 12 earlier label differences.

## Growing and shrinking the end of a book before #2583

At 632b8d75e with the expanded probes, repeat the
[ordinary flow measurements](#height-changes-in-ordinary-flow-before-2580)
on the 32 GiB M4. Replace the four case names by
`tail-front tail tail-back tail-columns`. Add `--tails` at the
end of the builder, session and report commands. Use the same
Rust and Node 24.22.1 releases, with IDML and raster capabilities
in both session modules. Allow the JS builder 12,288 MiB of old
space for the 40,000-paragraph case. A smoke run uses eight pages
and three samples. Specify `--smoke` before `--tails` on both
Node commands for that run.

The [Rust probe](results/composed/tail-native-before.json)
and [sessions](results/composed/tail-session-before.json) each
take 101 samples after five warmups at 100, 500, 1,000 and 5,000
pages. The initial text fills every column. Replace a single line
with two, then undo the replacement. Half the book moves when the
edit is in the middle. The 1.x tape control uses full Markdown
strings. The session and Rust probes send only a range and its
replacement. The report checks all projection digests from the
original middle case against #2580.

| At 5,000 pages | First affected page p50 ms | Full edit p50 / p95 / p99 ms | Requested bytes p50 | WASM p50 ms | Node addon p50 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| First | 9.883708 | 15.799042 / 16.132500 / 16.276334 | 38,398,220 | 29.502750 | 21.158084 |
| Middle | 11.639875 | 18.963417 / 19.818167 / 20.179750 | 37,875,906 | 30.036417 | 22.852417 |
| Last | 13.154375 | 21.886500 / 23.952167 / 24.767084 | 37,280,806 | 30.682334 | 26.618042 |
| Middle, two columns | 22.807000 | 35.636917 / 36.535875 / 37.397042 | 76,468,323 | 57.901417 | 41.706583 |

Each edit already measures one paragraph. It still visits 20,000
paragraph records in one column and 40,000 in two. All 5,000 or
5,001 provisional pages are delivered even when 4,999 sheets
survive. The last-page test spends more time reaching its first
changed sheet than the corresponding middle edit. Peak resident
memory includes the two independent full layouts used as controls.

### A spare line after twelve pages (#2583)

Repeat the four sizes with the single case `settle` and replace
`--tails` by `--settle`. Its smoke run uses 32 pages. This control
removes the last short paragraph from the twelfth affected page of
the original `tail` input. A line can travel beyond the eight-page
window of ADR 213 before that space absorbs it. All subsequent page
objects must survive. Both directions change precisely 12 pages and
keep the total unchanged.

The [native baseline](results/composed/settle-native-before.json)
uses a source archive of bea43e9bf with the extended example. The
[session baseline](results/composed/settle-session-before.json)
uses the same kernels as the four page-count cases. At 5,000 pages,
the original native operation reads 19,999 stored paragraphs,
requests 37,352,586 bytes at p50 and delivers all 5,000 pages.
The first changed sheet arrives at 12.084083 ms p50 and the full
update takes 22.872083 / 24.576292 / 28.828500 ms p50 / p95 / p99.
A separate diagnostic build that continued all the way to the end
still read 9,998 paragraphs beyond the prefix. Use the work counts
for this control. Some measurements overlapped the 1.x runs.

## Growing and shrinking the end of a book after #2583

At d5adaabaa, use the [before cases](#growing-and-shrinking-the-end-of-a-book-before-2583)
and [the same compiler, font and adapters](#height-changes-in-ordinary-flow-before-2580).
Add `--require` after `101` in the Rust loop. For each of `tail`
and `settle` use a fresh output directory with the matching native
files. The Rust executable ran with an empty `PATH` on an Apple M4
with 32 GiB. Keep the 1.x captures unchanged when using this recipe.

~~~sh
c=rust/migration/composed
r=rust/migration/results/composed
name=tail
flag=--tails
# For the delayed return, use name=settle and flag=--settle.
pair="$r/$name-builder"
prior="$r/$name-session-before.json"
node "$c/reflow-sessions.mjs" "$wasm" "$addon" "$out/session.json" "$prior" "$flag"
python3 -B "$c/reflow-report.py" "$out/native" "$out/session.json" "$out/rust.json" \
  --prior "$prior" --hosts "$pair-wasm.json" "$pair-native.json" "$flag"
~~~

The [Rust](results/composed/tail-native-after.json) and
[session](results/composed/tail-session-after.json) captures
use 101 timed changes per input after five warmups. The [delayed
return](results/composed/settle-native-after.json) adds four more
sizes in [both adapters](results/composed/settle-session-after.json).
Each implementation made 2,020 timed edits. The Rust and session
series ran separately, after the 1.x captures. The older four-case
matrix also passed with `--resume` on the report command, using
`reflow-session-after.json` as the prior result. That flag asks for
the shorter walk in the original `tail` case without changing the
expectations for either earlier commit.

| At 5,000 pages | First affected page p50 ms | Full edit p50 / p95 / p99 ms | Requested bytes p50 | WASM p50 ms | Node addon p50 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| First | 0.057208 | 6.603709 / 6.858750 / 7.754917 | 29,289,045 | 14.874333 | 10.662167 |
| Middle | 0.060250 | 3.306083 / 3.690833 / 3.949667 | 14,709,347 | 6.636709 | 4.858500 |
| Last | 0.023667 | 0.027000 / 0.037083 / 0.040792 | 32,183 | 0.033625 | 0.027083 |
| Middle, two columns | 0.079250 | 6.038375 / 6.202791 / 6.276542 | 30,093,540 | 12.325208 | 8.203500 |
| Twelve pages | 0.056458 | 0.067792 / 0.085834 / 0.105084 | 200,115 | 0.108625 | 0.077291 |

These are separate paths through the same pagination code. A final
edit visits three neighbours of the edited paragraph, down from
20,000 stored records. Allocator requests fell from 225,276 to 212
at p50. The 12-page case visits 63 retained paragraphs and measures
one. It shares 4,988 pages in both directions. Its p50 request count
fell from 225,472 to 854. The middle change that reaches the end
visits 9,999 stored paragraphs and delivers 2,500 or 2,501 changed
sheets. No initial page callbacks are needed for its 2,500-page
prefix. Count the cost of the reply in host measurements. For the
forward edit, the UTF-8 reply grew from 566 bytes at the back to
249,380 bytes at the front. Both adapters passed the same work and
size checks.

A moving suffix still needs new pages, fragment addresses and damage
rectangles. The first-page change increased peak RSS from 405,520,384
to 413,564,928 bytes. The last-page change lowered peak RSS from
405,438,464 to 388,431,872 bytes. These include clean control books.
The two-column interval reached 781,778,944 bytes. The WASM artifact
grew from 15,441,416 to 15,458,207 bytes and the Node binary from
14,743,264 to 14,762,944 bytes with the same optional features.
The 4, 8 and 16 ms questions remain workload specific. For example,
the full 5,001-page WASM update exceeds 16 ms at p95 (17.187750 ms).
The native first-page time is a provisional callback. The synchronous
adapters return after the complete edit.

The 1.x builder with [WASM](results/composed/tail-builder-wasm.json)
and [native kernels](results/composed/tail-builder-native.json)
produced the same projected body lines in every case. The middle
edit took 1,331.758 and 1,474.351 ms at p50 on those paths. The
[WASM](results/composed/settle-builder-wasm.json) and
[native](results/composed/settle-builder-native.json) builder runs
for the delayed return took 3,241.684 and 4,122.811 ms at p50.
These runs overlapped builds and each other. Peak RSS was
7,485,702,144 and 6,496,075,776 bytes for the four-case 1.x runs.
Their inputs and results span the full chapter. Use the retained
before and after series to isolate the effect of this change.

### Cost of the initial layout (#2583)

Build the `flow_edits` example from d5adaabaa against both the
bea43e9bf library source and d5adaabaa. The earlier checkout needs
only the new example file to add `--prepare`. Give their absolute
executable paths to the [paired probe](composed/reflow-prepare.py).

~~~sh
python3 -B rust/migration/composed/reflow-prepare.py "$before" "$after" "$out/open.json"
~~~

The [initial layouts](results/composed/tail-opening.json) start
from an empty engine and a supplied string each time. Each process
warms up five times. Four groups of 25, 26, 25 and 25 timed runs
alternate which binary goes first. The timer for opening includes
creating the document and its session. Composition includes parsing
and layout. First-page time runs from the start of composition.
The comparison with a separate full layout follows all three clocks.
The process peak includes the control. These are warm programs with
fresh engines. Filesystem startup is outside the clocks.

| 5,000 pages, p50 ms | Engine and fonts | Open | First page | Compose | Compose p95 / p99 | Requested bytes, compose |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| One column, before | 0.022166 | 0.638333 | 203.961583 | 209.320041 | 217.886916 / 220.831041 | 385,044,228 |
| One column, after | 0.023875 | 0.653792 | 205.173083 | 210.177292 | 212.437834 / 213.741917 | 385,044,460 |
| Two columns, before | 0.033708 | 0.958125 | 408.787458 | 418.000709 | 425.496667 / 467.814417 | 771,174,372 |
| Two columns, after | 0.032833 | 0.958167 | 410.665250 | 419.754459 | 440.903875 / 451.350042 | 771,174,604 |

Both initial medians increased by about 0.4%. Initial composition
requested four more allocations and 232 more bytes in each case.
The extra pass through the eligible suffix runs in reverse order
and stops at the first unsupported block. A fresh continuous book
still takes almost the full composition interval to its first
page. Only a retained change can use the earlier boundary proof.

## Running matter during a height change before #2584

Repeat [the growing-page protocol](#growing-and-shrinking-the-end-of-a-book-before-2583)
with `folio folio-back folio-columns folio-total` and `--folios`
on the three scripts. At e1dd9634c with the extended probes, the
[Rust executable](results/composed/folio-edits-native-before.json)
and [paired session modules](results/composed/folio-edits-session-before.json)
ran separately on the same M4. Both used five warmups and 101
measured edits at 100, 500, 1,000 and 5,000 pages. Build the
executable with `--no-default-features` and the session modules
with raster and IDML. The source is unchanged from #2583. The
[running elements](composed/reflow-folios.json) alternate the head
on recto and verso. Every page displays its folio. The two-column
case adds a rule. The last case prints the total beside the number.
The tool checks the original body digests, the new side, printed
number and label, and the rule count independently of the body.

| At 5,000 pages | First affected page p50 ms | Full edit p50 / p95 / p99 ms | Requested bytes p50 | WASM p50 ms | Node addon p50 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Middle | 19.555750 | 35.866125 / 36.590375 / 41.986667 | 62,552,151 | 54.939542 | 40.307000 |
| Last | 28.669500 | 40.262917 / 42.894167 / 51.450166 | 61,957,051 | 53.969084 | 42.478250 |
| Middle, two columns | 31.602292 | 54.015125 / 57.429583 / 60.065958 | 102,024,568 | 82.769958 | 59.964583 |
| Last, printed total | 10.256959 | 41.189792 / 43.474875 / 45.066417 | 66,103,704 | 67.245625 | 47.718583 |

The last two single-column edits change the same source range.
The plain folio permits 4,999 unchanged sheets. The field containing
the total changes the first page too, so its first affected page
arrives earlier. Each operation still reads 20,000 stored paragraphs
and issues a callback for every page. The two-column case reads
40,000 records.

## Selecting running elements by page role before #2585

Use b463dc836 with [the input builder](composed/role-slots.mjs)
and [Rust probe](../crates/engine/examples/role_slots.rs). Supply
the usual 1.x addon through `POSTEXT_NATIVE_PATH`. Use an empty
directory for `out`. The probes use Open Sans 400, 600 and 700
for both configured names. All 39 inputs are deterministic and
exercise role selection separately from text measurement. Each
case gets two warmups and eleven measurements. The report retains
the input and host digests, exact differences and p50, p95 and p99
for each case. With eleven observations the upper percentiles are
the maximum. Repeat larger measurements for a latency budget.

~~~sh
c=rust/migration/composed
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$c/role-slots.mjs" \
    "$out/$host.json" "$out/input-$host.json"
done
cmp "$out/input-wasm.json" "$out/input-native.json"
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example role_slots)
/usr/bin/time -l env PATH="" rust/target/release/examples/role_slots \
  < "$out/input-wasm.json" > "$out/rust.json" 2> "$out/rust.log"
python3 -B "$c/role-slots.py" "$out/input-wasm.json" "$out/wasm.json" \
  "$out/native.json" "$out/rust.json" "$out/report.json"
~~~

The [baseline](results/composed/role-slots-before.json) is on
the 32 GiB M4 with Node 24.22.1. Both 1.x builders produced the
same ordered groups. The earlier Rust VDT only has its structural
role in the probe. It matches 43 of the 80 design roles and all
80 folios. One header group and eight footer groups match. All
80 pages have at least one difference. Native paint contains
1,483 running lines, compared with 506 in the two 1.x results.
Across inputs the median of the composition medians is 0.164 ms
in Rust, 0.539584 ms on 1.x WASM and 0.698208 ms on 1.x native.
The Rust composition requested 259,643 bytes by that measure.
The display walk and ordered text check took 0.006458 ms and
151,072 bytes. Background work overlapped some of these short
runs. Use the paired text and flag results to judge correctness.

## Running matter during a height change after #2584

With b463dc836, use [the same four cases](#running-matter-during-a-height-change-before-2584)
and [the same report command](#growing-and-shrinking-the-end-of-a-book-after-2583)
with `name=folio-edits` and `flag=--folios`. The paired
[WASM kernel](results/composed/folio-edits-builder-wasm.json) and
[Node kernel](results/composed/folio-edits-builder-native.json)
captures use the original 1.x builder with one thread, the same
measurement cache and layout tapes between edits and a 12 GiB JS
heap limit. The caller passes a whole Markdown string. Each
[direct Rust](results/composed/folio-edits-native-after.json)
or [retained session](results/composed/folio-edits-session-after.json)
operation accepts a range replacement. The protocols measure
different public operations. A ratio between them cannot isolate
binding overhead. Each implementation made 1,616 timed edits.
The direct and session runs followed the builders and ran
separately. Some compilation overlapped the long 1.x runs.

| 5,000 pages | First changed page p50 ms | Full Rust edit p50 / p95 / p99 ms | Requests p50 | Requested bytes p50 | WASM session p50 ms | Node session p50 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Middle | 0.056459 | 3.440000 / 3.597833 / 3.609333 | 90,416 | 14,709,347 | 6.923042 | 4.881167 |
| Last | 0.018459 | 0.026584 / 0.040083 / 0.053042 | 212 | 32,183 | 0.041708 | 0.032583 |
| Middle, two columns | 0.077791 | 6.130250 / 6.650417 / 6.836916 | 157,962 | 30,093,540 | 13.323000 | 8.993000 |
| Last, printed total | 9.702750 | 40.269500 / 40.979375 / 41.141333 | 385,662 | 66,103,704 | 66.896334 | 47.498541 |

| Same cases | 1.x WASM p50 / p95 / p99 ms | 1.x Node native p50 / p95 / p99 ms | Rust peak RSS bytes |
| --- | ---: | ---: | ---: |
| Middle | 1356.98 / 1513.69 / 1739.30 | 1389.52 / 1595.79 / 1909.77 | 430,964,736 |
| Last | 371.40 / 472.94 / 504.88 | 360.11 / 427.46 / 476.28 | 416,776,192 |
| Middle, two columns | 3135.56 / 4559.69 / 6023.80 | 2536.84 / 2929.74 / 3660.57 | 806,797,312 |
| Last, printed total | 484.02 / 837.16 / 1327.28 | 367.02 / 432.15 / 541.67 | 452,116,480 |

Peak RSS covers the process, including controls and both revisions.
The two builder processes peaked at 7,820,247,040 and 8,050,196,480
bytes over the entire matrix. Each Rust process handles a single
input. The last-page edit now visits three stored paragraphs and
shares 4,999 sheets, down from reading 20,000 paragraphs and
requesting 61,957,051 bytes. The two middle edits share 2,500
sheets. In the printed-total case every sheet changes and all
20,000 paragraphs still go through placement. Its WASM p95 of
72.445 ms exceeds the interactive target. The synchronous session
API returns a completed revision. First affected page latency here
uses only the direct Rust progress callback.

### Fresh layouts with folios (#2584)

Repeat [the paired opening protocol](#cost-of-the-initial-layout-2583)
with `--folios` appended to the Python command and the release
executables from 8b8b53891 and b463dc836. Both start with an
empty `PATH` on the same M4. The [full report](results/composed/folio-edits-opening.json)
includes 101 observations per input per revision. The two
single-column positions share the same initial input.

| At 5,000 pages | Engine and fonts p50 ms | Open p50 ms | First page p50 ms | Compose p50 / p95 / p99 ms | Compose bytes p50 |
| --- | ---: | ---: | ---: | ---: | ---: |
| One column, before | 0.022834 | 0.668416 | 205.258250 | 233.893541 / 249.908791 / 255.492791 | 411,592,640 |
| One column, after | 0.024209 | 0.657292 | 204.509666 | 233.335833 / 244.065334 / 248.734708 | 411,592,960 |
| Two columns, before | 0.028542 | 1.051708 | 405.359000 | 438.758916 / 468.415625 / 504.947041 | 798,602,784 |
| Two columns, after | 0.031292 | 0.961250 | 410.371083 | 443.515625 / 462.468417 / 498.206375 | 798,603,104 |
| Total on every page, before | 0.022209 | 0.650667 | 201.156125 | 238.614125 / 257.892417 / 262.869542 | 415,942,310 |
| Total on every page, after | 0.023791 | 0.650958 | 203.800208 | 241.270125 / 256.156209 / 288.853834 | 415,942,310 |

The eligible cases requested five more allocations and 320
additional bytes. The two-column median increased by 1.08%.
The printed-total p99 increased by 25.98 ms even though the
allocation counts and volume were unchanged. The retained edit
savings do not establish an improvement on first composition.

## Selecting running elements by page role after #2585

Keep both 1.x captures from [the original protocol](#selecting-running-elements-by-page-role-before-2585)
in `original`. Use a fresh directory for `out`. Rebuild the
package and repeat that protocol through the launch of the
Rust executable. Run the following comparison.

~~~sh
r=rust/migration/results/composed
cmp "$out/input-wasm.json" "$original/input-wasm.json"
python3 -B "$c/role-slots.py" "$out/input-wasm.json" "$out/wasm.json" \
  "$out/native.json" "$out/rust.json" "$out/result.json" \
  --original "$original/wasm.json" "$original/native.json" \
  --prior "$r/role-slots-before.json" --require
~~~

[The first correction](results/composed/role-slots-original-hosts.json)
reaches 79/80 pages with the original 1.x input and controls.
The remaining difference is exactly one header, covered by
[ADR 219](DECISIONS.md#219--read-the-existing-native-first-page-option-in-older-adapters).
[The second comparison](results/composed/role-slots-after.json)
verifies both original control hashes, then checks that the only
change in the two current builders is the removal of `R 1` on
the first page of `legacy-key`. It requires the same 80 roles,
80 labels, 80 headers, 80 footers and 505 printed lines in Rust
and the two builders. Changing a footer in both new captures
fails the comparison even if the captures agree with each other.

| Median across case medians | Before | After |
| --- | ---: | ---: |
| Rust composition, ms | 0.164000 | 0.081167 |
| Rust composition requests | 1,838 | 916 |
| Rust composition bytes | 259,643 | 127,773 |
| Display and ordered text check, ms | 0.006458 | 0.002375 |
| Display and ordered text check, bytes | 151,072 | 36,640 |
| 1.x WASM builder, ms | 0.539584 | 0.670417 |
| 1.x native addon builder, ms | 0.698208 | 0.657917 |

The direct process reached 14,729,216 bytes peak RSS with an
empty `PATH` on the M4. Some builds and tests overlapped these
short measurements. The composition does less work on purpose.
Before filtering, Rust measured and painted 1,483 lines.
The small timing samples do not establish a general speedup
or a regression in the host adapters.

## Dedicated picture sheets before #2586

On the same M4, use the direct release library at f2da83df0
with the added [probe](../crates/engine/examples/support/plates.rs).
Run the original 1.x builder with each kernel registered as in
the earlier float comparisons. These commands start in `rust/`.
Use a fresh output directory for each capture.

~~~sh
out=$(mktemp -d)
cargo build --offline --locked --release --no-default-features \
  -p postext-engine --example float_anchors
bin=target/release/examples/float_anchors
env PATH="" "$bin" --plates --inputs > "$out/inputs"
for kernel in wasm native; do
  POSTEXT_ENGINE="$kernel" POSTEXT_THREADS=1 \
    node migration/composed/float-anchors.mjs < "$out/inputs" > "$out/$kernel"
done
env PATH="" "$bin" --plates > "$out/rust"
python3 -B migration/composed/plates.py "$out/inputs" "$out/wasm" \
  "$out/native" "$out/rust" --output "$out/report.json"
~~~

The [baseline](results/composed/plates-before.json) retains
differences as 1.x and Rust values by zero-based index. It checks
204 inputs in two states each, with 384 plate placements, 256
of them at an edge. Both 1.x builders agree throughout. Rust
matches 207 page counts, 282 body line sequences including UTF-16
ranges and coordinates, 93 complete sheet sequences and 12 sets
of picture frames, crops, scales, captions, notes, backgrounds,
alternatives and projected bitmap resolution. Only the 12
disabled controls match across all fields. Twelve native layouts
report frame overflow. Record resource warnings separately.

| Median across 204 per-case percentiles | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| 1.x WASM builder | 0.177500 | 0.320478 | 0.659271 |
| 1.x native addon builder | 0.160396 | 0.266458 | 0.488104 |
| Direct Rust composition | 0.177333 | 0.211250 | 0.299625 |
| Direct Rust alternating edit | 0.028042 | 0.031500 | 0.042188 |

Five warmups precede 101 samples per case. The direct median
of medians is 1,303 requests and 280,627 bytes to compose, 394
and 58,101.5 bytes to edit. Every edit checks pages and layout
diagnostics against a fresh composition. The direct path starts
with opened documents. The 1.x path includes `buildDocument`.
The measurements use dimensions and metadata and exclude image
decoding, print preflight, projection and export. A separate
Word corpus run shared this machine during sampling.

### Native edge placement (#2586)

After adding the direct plate route run the same comparison
with `--before migration/results/composed/plates-before.json`.
Keep the [intermediate report](results/composed/plates-horizontal.json).
All 408 page counts, complete body line sequences and sheet
descriptions agree. Of the 408 complete picture projections,
396 agree, including every plate. `--require` still rejects the
12 upright pictures placed on vertical pages. See #2588.

| Median across the original 204 cases | p50 ms | p95 ms | p99 ms | Requests p50 | Bytes p50 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Composition | 0.179375 | 0.251000 | 0.393687 | 1,310 | 281,528 |
| Alternating edit | 0.029312 | 0.040459 | 0.078480 | 397 | 58,957 |

Seven additional requests and 901 bytes at the median
accompany the new page geometry on composition. The corresponding
edit deltas are three requests and 855.5 bytes. The two 1.x rows
are the original measurements. A Word corpus pass and other
compilation shared this M4. Do not infer a production latency
distribution from these small illustrations.

## Upright and quarter-turned figures before #2588

Use the [dedicated sheet protocol](#dedicated-picture-sheets-before-2586)
at 3ee08c2da with the new
[case generator](../crates/engine/examples/support/across.rs).
Replace both `--plates` arguments with `--across` and append
`--across` to the Python comparison. The JS builder detects
the original projection in the input. Its physical boxes
and the native boxes already include each frame's transform.

The [126 pairs](results/composed/across-before.json) cover 21
variants in one and two columns, on vertical sheets and with
both quarter turns. Both 1.x hosts agree across all 252 states.
Direct Rust agrees on 244 page counts, 246 complete prose line
sequences and only 8 sets of picture geometry. The figures
include author crops, a 56 pt width, legends, notes, a short
tier and an explicitly inline picture. No state places a plate.

| Median across case percentiles | p50 ms | p95 ms | p99 ms | Requests p50 | Bytes p50 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.x WASM | 0.199333 | 0.300459 | 0.520104 | | |
| 1.x native addon | 0.182667 | 0.265479 | 0.455334 | | |
| Direct compose | 0.175083 | 0.181584 | 0.200396 | 1,303 | 280,627 |
| Alternating edit | 0.029062 | 0.032771 | 0.036875 | 397 | 58,918 |

The 101-sample release run used the same M4 during the separate
Word corpus pass. Reuse both host files for the comparison.

### Upright and turned figure results (#2588)

Use [the original protocol](#upright-and-quarter-turned-figures-before-2588)
and the two recorded builder outputs. Compare against
`--before migration/results/composed/across-before.json --across --require-geometry`.
For the dedicated sheet run use
`--before migration/results/composed/plates-before.json --require`.
Strict `--require` still rejects any remaining layout diagnostic.
The six diagnostics in the turned and upright matrix are reported
separately in [conformance](CONFORMANCE.md#upright-pictures-and-both-quarter-turns-2588).

| Median across case percentiles | p50 ms | p95 ms | p99 ms | Requests p50 | Bytes p50 |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Across](results/composed/across-compact.json) composition | 0.177500 | 0.190521 | 0.267000 | 1,316 | 283,166 |
| Across edit | 0.031563 | 0.037604 | 0.046062 | 413 | 60,999 |
| [Dedicated sheets](results/composed/plates-compact.json) composition | 0.185354 | 0.363437 | 0.487833 | 1,310 | 281,528 |
| Dedicated sheets edit | 0.029958 | 0.059771 | 0.119000 | 398 | 58,965 |

The first working [across](results/composed/across-after.json)
and [plate](results/composed/plates-after.json) measurements
shared the machine with compilation, tests and a Word corpus.
The final two runs still shared it with Word. The smaller
frame representation removes 208 requested bytes at the median
on all four rows. It retains the original addition order for
note placement. The bounded caption fit adds 13 requests and
2,539 bytes to the first composition median relative to the
pre-migration across controls. These are small, text-heavy inputs.
Rasterization and file writing remain outside the samples.

## Registration on archival and ordinary sheets before #2590

At d1fc8f3e1 run [registration.mjs](registration.mjs) from the
project root after building the 1.x packages and the release
sessions with PDF and raster support. Use the same Node version,
font, date and FOGRA39 input for all four paths. Set
`POSTEXT_NATIVE_PATH` to the compiled addon used by the original
builder. The probes only write new directories. Set `out` to a
fresh directory and `wasm` and `addon` to the session binaries.

~~~bash
mkdir -p "$out/validation"
for engine in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$engine" node rust/migration/registration.mjs "$out/$engine"
done
node rust/migration/registration.mjs "$out/rust-wasm" "$wasm"
node rust/migration/registration.mjs "$out/rust-native" "$addon"
for flavour in 1b 2u 3u 4; do
  files=("$out"/*/*-"$flavour".pdf)
  if [[ "$flavour" == 2u ]]; then files+=("$out"/*/*-no-marks.pdf); fi
  verapdf --format xml --flavour "$flavour" "${files[@]}" > "$out/validation/$flavour.xml"
done
python3 -B rust/migration/registration.py "$out"/{validation,wasm,native,rust-wasm,rust-native}
~~~

The [first report](results/registration-before.json) holds 80
PDF inspections, digests and 64 archive checks. Each writer and
kernel fails eight of its 16 archive checks. Parts 2, 3 and 4
report 6.2.4.3 test 3. Part 1 reports 6.2.3.3 test 2. Every
failure has registration marks and an RGB archive intent.
All 32 other archive checks pass. The independent Python reader
checks the eight registration strokes per marked file, each
0.25 pt wide and 5 mm long. It reads both profile digests in
the combined PDF/X-4 and PDF/A-2u file. A PDF/A pass checks
only the archival profile.

Timing covers a PDF export from a composed page with 101 samples
after five warmups. Each `ms` array is p50, p95 and p99 by
nearest rank. For RGB with PDF/A-2u the first Rust session
medians were 1.283 ms in WASM and 0.512 ms in the native addon.
Concurrent jobs on this M4 raised even the native p99 to
94.947 ms. Retain the results to reproduce the failures. Repeat
both writers under comparable load before comparing latencies.

## Picture packages before #2591

The original controls use the Rust sessions at d1fc8f3e1 with
the raster and IDML features. Run from the repository root with
the built TypeScript session package. The harness requires an
unused destination for each set. PyMuPDF and Pillow are readers
used by the checks. Neither is needed by the Rust publications.

~~~sh
node rust/migration/composed/plate-sessions.mjs "$wasm" "$addon" "$out/prints"
python3 -B rust/migration/composed/plate-exports.py "$out/prints"
node rust/migration/composed/plate-sessions.mjs "$wasm" "$addon" "$out/bands" --bands
python3 -B rust/migration/composed/plate-exports.py "$out/bands" --bands
~~~

The [six pictures](results/composed/picture-prints-before.json)
produce 60 export pairs. Each pair is byte-identical across
bindings. The [nine band controls](results/composed/picture-bands-before.json)
produce 18 initial and edited states. Both fixed Word and IDML
omit all 14 required rectangles. They agree with the VDT only
on the four controls without backgrounds. On [replay](results/composed/picture-bands-replay.json)
every document, geometry response and edit was byte-identical.

The separate `--bands` timings start with a composed session.
Each of 101 samples after five warmups writes a complete package
to memory, checked for determinism after the clock stops. The
first bleed sheet took 1.003083 ms at the median in the Node
session for fixed Word and 1.363208 ms for IDML. The corresponding
WASM medians were 1.215459 and 2.241375 ms. Other jobs on the M4
lifted some tails above 100 ms. Keep both runs to show the
variation. The JSON arrays give nearest-rank p50, p95 and p99.

## Registration on archival and ordinary sheets after #2590

Repeat the [initial recipe](#registration-on-archival-and-ordinary-sheets-before-2590)
in a fresh directory. To compare page operators, set `old` to
the saved output directory of that run. Use the same host order
for each group and the report matching those original files.

~~~bash
python3 -B rust/migration/registration.py "$out"/{validation,wasm,native,rust-wasm,rust-native} \
  --before rust/migration/results/registration-before.json --require \
  --compare-content "$old"/{wasm,native,rust-wasm,rust-native}
~~~

The [second original run](results/registration-replay.json) and
[first corrected run](results/registration-after.json) retained
the same input, warnings and profile digests. In a separate
[original](results/registration-pair0.json) and
[corrected](results/registration-pair1.json) pair we alternated
the two revisions for each host on the same Apple M4 with 32 GiB
and Node 24.22.1. The table gives one-page RGB PDF/A-2u export
times in ms, excluding initial composition. Each triple gives
p50, p95 and p99 over 101 samples.

| Writer and kernel | Original | Corrected |
| --- | --- | --- |
| 1.x WASM | 9.939 / 19.607 / 24.078 | 6.100 / 12.837 / 16.892 |
| 1.x Node native | 6.377 / 8.991 / 11.294 | 8.682 / 14.229 / 17.282 |
| Rust session WASM | 0.164 / 0.377 / 0.501 | 0.303 / 1.280 / 1.953 |
| Rust session Node native | 0.116 / 0.576 / 0.844 | 0.173 / 0.541 / 0.950 |

Both Rust medians rose in this pair. Unmodified CMYK paths also
show substantial timing variation during concurrent builds.
The corrected session writes the same operator stream and a
different colour space dictionary. These runs establish archive
compliance on the controls. They cannot isolate the time cost
of the change from other work on this host.

## Source and placement findings before #2589

At 932c682e7 use the new [review inputs](../crates/engine/examples/support/review.rs)
and [reader](composed/resource-review.py) with the release
engine and 1.x build. Run in `rust/`, using the original Node
addon in `POSTEXT_NATIVE_PATH` and the same Lora outlines.
The review inputs include the earlier 330 pairs unchanged.

~~~sh
out=$(mktemp -d)
cargo build --offline --locked --release -p postext-engine --example float_anchors
bin=target/release/examples/float_anchors
env PATH="" "$bin" --review --inputs > "$out/inputs"
for kernel in wasm native; do
  POSTEXT_ENGINE="$kernel" POSTEXT_THREADS=1 \
    node migration/composed/float-anchors.mjs --review < "$out/inputs" > "$out/$kernel"
done
env PATH="" "$bin" --review > "$out/rust"
python3 -B migration/composed/resource-review.py "$out"/inputs "$out"/wasm \
  "$out"/native "$out"/rust --output "$out/report.json"
~~~

The [first report](results/composed/resource-review-before.json)
retains 424 pairs and the input, geometry and original host
digests. Both original builds produce the same ordered findings
and geometry. Native findings agree in 696 of 848 states.
All 548 empty captions match. Of 100 moves, the Rust diagnostic
list has two. Both lack identity and the remaining space and use
the destination page. Sixteen ignored turns have incomplete
locations or identity. The 24 missing posters, 44 missing URLs
and 12 invalid service links have no equivalent in this channel.
The 40 video URL states also show different line flow (#2593).
The 660 previously checked states retain every geometry field
and every unrelated diagnostic.

The M4 run uses 101 samples after five warmups for each input.
The host time includes a full build and its content warnings.
The release timings separate composition, a single reversible
edit and a query after the edit. The original query measures
`Snapshot::content_notices`. The missing checks have no cost in
that measurement. Validation and conversion to JSON run outside
the sampled intervals. Arrays store p50, p95 and p99. For
`review-1-heading` the host medians were 0.802125 ms with WASM
and 0.570375 ms with the native addon. Direct medians were
0.141833 ms for composition, 0.065875 ms for an edit and
0.000250 ms for the incomplete inspection, with two allocation
requests totalling 56 bytes for that inspection. Concurrent
builds affected the tails.

## Picture packages with caption backgrounds (#2591)

Use the [original procedure](#picture-packages-before-2591) and
add the following comparison to the band run, from the project root.

~~~sh
python3 -B rust/migration/composed/plate-exports.py "$out/bands" --bands \
  --before rust/migration/results/composed/picture-bands-before.json --require
~~~

Both fixed Word and IDML match [18 of 18 states](results/composed/picture-bands-after.json)
after the change, up from four each. The 14 visible backgrounds
have the expected fill, order, size and origin. Each of the four
cases without a band retains its earlier ZIP digest. The VDT
and text origins are unchanged. The two session bindings agree
byte for byte across all pictures, sheets and package copies.
The first bleed picture took the following times in ms for 101
exports per host, excluding initial composition and validation.

| Binding and package | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| Node native fixed DOCX | 0.262125 | 0.674000 | 0.790292 |
| Node native IDML | 0.396750 | 0.921041 | 1.108042 |
| WASM fixed DOCX | 0.624125 | 1.126250 | 1.239250 |
| WASM IDML | 0.949541 | 1.590208 | 1.999375 |

Machine load differed from the first measurement. The shorter
tails alone are insufficient evidence of an improvement.

## Video placement before #2593

At f9a3acd60 use the release example with these [additional
inputs](../crates/engine/examples/support/video.rs). From
`rust/` repeat the [resource review recipe](#source-and-placement-findings-before-2589)
in a fresh directory, replacing `--review` with `--media` in
the two direct commands and the Node command. Use this reader.

~~~sh
python3 -B migration/composed/resource-video.py "$out"/inputs "$out"/wasm \
  "$out"/native "$out"/rust --output "$out/report.json"
~~~

The [original projection](results/composed/resource-video-before.json)
covers 347 pairs, including the 27 first-use and URL pairs from
#2589. The added picture projection is outside the earlier
digests. The reader verifies both those original digests and
the separately composed native geometry. For compact cases the host resolves `postext/bundle`
metadata before the timed build. Rust expands the metadata
during composition using the same resolver as `Resource::editorial`. There are 192 plate states, 128 at the physical edge.
Ordinary, proportional and fixed widths, top floats, upright
and both turns are represented in one and two columns.

Both original kernels agree in all 694 states. Direct Rust
agrees in 614 page counts, 562 line sequences and 330 complete
placements. All 40 URL states occupy one page in Rust and three
in the original. The 12 used source states without a poster also
differ in their physical placement. Eight bitmap controls match
on the picture and caption but disagree on the width of the
outer inline reservation. The unused resource places no picture
on either side. Both missing-glyph notices are recorded.

On this M4, `media-1-here-poster` took a median of 0.159458 ms
with the 1.x WASM kernel and 0.339375 ms with the native kernel.
Direct release composition took 0.104792 / 0.184416 / 0.300625 ms
and the reversible edit took 0.051917 / 0.093666 / 0.150375 ms
(p50 / p95 / p99, 101 samples after five warmups). The median
edit requested 32,954 bytes across 258 allocations. These
timings describe a shorter, incorrect layout.

## Poster geometry and closing reservations after #2593

Repeat the [video procedure](#video-placement-before-2593) in
`rust/`, using `media` for the new directory and `review` for a
fresh [source review](#source-and-placement-findings-before-2589).
Both readers enforce the original inputs and original builder
digests. The extra arguments compare the two revisions.

~~~bash
python3 -B migration/composed/resource-video.py "$media"/{inputs,wasm,native,rust} \
  --before migration/results/composed/resource-video-before.json --require \
  --output "$media/checked.json"
python3 -B migration/composed/resource-review.py "$review"/{inputs,wasm,native,rust} \
  --before migration/results/composed/resource-review-before.json \
  --video-projection migration/results/composed/resource-video-before.json "$media/checked.json"
~~~

The [first corrected run](results/composed/resource-video-after.json)
matched all 694 states. Holding a reference to the final slice
in each chapter map increased the requested memory by 96 bytes
on 160 of the 165 unchanged pairs. Looking up the final slice
within the offering page removed that increase. The [repeat
run](results/composed/resource-video-retained.json) has identical
geometry and diagnostics. Of those 165 pairs, 111 retain their
original request counts and sizes at the median. On the other
54, classifying compact movie suffixes without allocating a
lowercase string saved one request of three bytes. This holds
for both fresh and retained operations.

Across the 347 pairs, the median of the composition medians was
0.042959 ms before and 0.042625 ms after. For the edit it was
0.026417 and 0.025958 ms. The distributions include changed
layouts and concurrent jobs. No consistent speedup follows.
For `media-1-here-poster` the final three-page result takes
0.049209 / 0.206375 / 0.267208 ms for composition and
0.030375 / 0.119833 / 0.177792 ms for the edit. The median edit
requests 47,626 bytes in 372 calls, up from 32,954 in 258
for the earlier one-page result. Samples and hardware match
the original procedure.

The [intermediate](results/composed/resource-review-video.json)
and [final source check](results/composed/resource-review-retained.json)
retain the same 848 finding lists. For the affected 27 pairs
the comparison requires exact geometry digests against both
video runs. All other controls must match their original
geometry directly. The original 696 matching lists are still
696. Resolving geometry alone cannot restore the missing notices.

## IDML picture descriptions before #2592

From the repository root build the two TypeScript packages
`postext` and `postext-idml`. Use the two 1.x engines and the
Rust session pair with IDML and raster support from [the
picture package comparison](#picture-packages-before-2591).
Set `wasm` and `addon` to absolute session binary paths.
`POSTEXT_NATIVE_PATH` selects the separate 1.x addon and
`directory` is an empty directory. Use a new directory for
each run.

~~~sh
(cd rust && cargo build --locked --release -p postext-engine --example idml_replay)
reader="${CARGO_TARGET_DIR:-$PWD/rust/target}/release/examples/idml_replay"
export POSTEXT_THREADS=1
for mode in wasm native rust-wasm rust-native
do
  case "$mode" in
    rust-wasm) binary="$wasm" ;;
    rust-native) binary="$addon" ;;
    *) binary=original ;;
  esac
  POSTEXT_ENGINE="${mode#rust-}" node rust/migration/idml/alternatives.mjs \
    "$directory/$mode" "$binary" || exit 1
done
python3 -B rust/migration/idml/alternatives.py "$directory" "$reader" \
  --output "$directory/results.json"
~~~

The [first run](results/idml-alternatives-before.json) and
[repeat](results/idml-alternatives-replay.json) use the Rust
session from f9a3acd60. Each yields 108 identical packages
between repetitions and four explicit errors for missing bytes.
The [capture after #2593](results/idml-alternatives-video.json)
keeps the same 108 archives and 4 errors. Its two poster cases
in each Rust host have a different view digest as recorded in
[the placement comparison](CONFORMANCE.md#poster-geometry-and-float-release-2593).
Use that capture for the next comparison.

The clock covers one memory export from a composed document,
including the return across the session boundary for Rust.
There are five warmups and 101 samples. The runner compares
every export with the first outside the timer. The table shows
`named-embed` after #2593 on the M4 with concurrent work.

| Writer | Package bytes | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| 1.x with WASM | 9,835 | 1.135584 | 2.866125 | 3.455916 |
| 1.x with addon | 9,835 | 1.121042 | 2.625083 | 3.119250 |
| Rust via WASM | 9,747 | 0.421708 | 1.855166 | 3.391000 |
| Rust via addon | 9,747 | 0.230917 | 0.367042 | 0.645375 |

Each original host produces 28 archives with 18 expected
descriptions including two placeholders. The Rust hosts
produce 26 each, with 16 descriptions expected. The direct
[book reader](../crates/engine/examples/idml_replay.rs)
uses an empty `PATH`. It agrees with the 1.x reader on zero
descriptions in the 64 eligible delivered images. Only
`named-embed` and `named-link` differ in picture transforms
across the two implementations. The [separate
check](https://github.com/drnachio/postext/issues/2595)
tracks their height.

## IDML picture descriptions after #2592

Repeat the [earlier procedure](#idml-picture-descriptions-before-2592)
in a clean directory, using the following comparison for the
last command. For the independent print comparison retain the
two original directories from #2591 in `older`. Produce both
sets in `out` with the [existing print
procedure](#picture-packages-before-2591).

~~~sh
m=rust/migration
python3 -B "$m/idml/alternatives.py" "$directory" "$reader" --require \
  --before "$m/results/idml-alternatives-video.json" --output "$directory/results.json"
python3 -B "$m/composed/plate-exports.py" "$out/prints" --pre-alternatives "$older/prints"
python3 -B "$m/composed/plate-exports.py" "$out/bands" --bands --require \
  --before "$m/results/composed/picture-bands-after.json" --pre-alternatives "$older/bands"
~~~

The [new packages](results/idml-alternatives-after.json) and
the [repetition](results/idml-alternatives-retained.json)
agree on every digest. For the latter, pass the former as
`--before`. The next table uses the repeated `named-embed` case
and the same M4 and sample counts as before.

| Writer | Package bytes | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| 1.x with WASM | 9,873 | 1.019583 | 1.780833 | 2.169542 |
| 1.x with addon | 9,873 | 0.818833 | 1.130000 | 1.197125 |
| Rust via WASM | 9,789 | 0.345083 | 0.911375 | 0.988834 |
| Rust via addon | 9,789 | 0.225583 | 0.289375 | 0.374750 |

The extra option costs 38 or 42 compressed bytes here. Timing
variance between runs is larger than the difference in the
native median. No speed claim follows. Every placement, unrelated
member, warning and saved image is unchanged. For the [six
printed editions](results/composed/picture-prints-descriptions.json)
and [eighteen caption states](results/composed/picture-bands-descriptions.json),
the new check requires exactly one insertion in a single spread
and identical bytes in every other expanded member. Every other
file in these editions stays byte-identical across the change
and both Rust bindings. The image check still samples 1,954
points over three densities. Both writers retain all 14
requested bands and the four unpainted controls.

The WASM session with raster and import features grows by
1,495 bytes to 15,511,411. All 14,417 earlier replies retain
their bytes and values in the Node comparison. Both WASM hosts,
a browser worker and Python agree with the new Node session.
The standalone Python suite passes 62 tests.

## Reading media findings without publication (#2589)

Repeat the [source review](#source-and-placement-findings-before-2589)
against the 1.x captures and add
`--before migration/results/composed/resource-review-retained.json`.
The timed call now asks for all six kinds via `media_notices`. The
older timing requested only `content_notices`. The [first typed
run](results/composed/resource-review-typed.json) reports
846 of 848 lists in the correct order, up from 696. There are
no duplicates and no geometry or diagnostic changes. Every
fresh composition and retained edit has the same median requested
bytes and allocation count as before. On the M4 the median of
the review medians changes from 0.000209 to 0.000417 ms. This
is a separate full review of small documents, outside the edit.

| Review | p50 ms | p95 ms | p99 ms | Median calls | Median bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Repeated reference | 0.000500 | 0.000667 | 0.000834 | 7 | 728 |
| Six paragraphs and two columns | 0.000292 | 0.000334 | 0.000375 | 6 | 536 |
| Short YouTube id | 0.000500 | 0.000542 | 0.001125 | 8 | 768 |

The two remaining cases are the edited `review-1-heading` and
`review-2-heading`. In both, 1.x reports 112 px of unused
space. Rust places the heading alongside the picture in the
next frame. The first line following the image starts at 192
in Rust and 144 in 1.x. [#2596](https://github.com/drnachio/postext/issues/2596)
tracks the physical decision. Two final-break cases in vertical
writing have the expected findings but a preceding body line
starts at 96 in Rust and 16 in 1.x in flow coordinates. [#2597](https://github.com/drnachio/postext/issues/2597)
tracks both states of those cases. The original measurements
remain available to test the corrections.

## Atomic resources and manual separators before #2596 and #2597

Use the [source review procedure](#source-and-placement-findings-before-2589)
in `rust/`, replacing `--review` with `--transitions` for each
builder and replacing the Python check with this one.

~~~sh
python3 -B migration/composed/resource-transitions.py \
  "$out"/inputs "$out"/wasm "$out"/native "$out"/rust --output "$out/report.json"
~~~

The [original result](results/composed/resource-transitions-before.json)
includes 460 pairs. The four cases from #2589 must retain their
inputs, original findings and original geometry before this
comparison can add the heading and picture positions. The
[replay](results/composed/resource-transitions-replay.json)
uses the same host builds and an independent Rust run with
`--before migration/results/composed/resource-transitions-before.json`.
The 1.x builders agree on all 920 states. All direct and retained
results agree with a separate native composition. Each state
converges on its first pass and has no overlapping frame.

| Matched fields | Heading cases | Break cases |
| --- | ---: | ---: |
| All checked fields | 268 / 404 | 348 / 516 |
| Page count | 374 | 496 |
| Body lines | 272 | 428 |
| Physical sheets | 374 | 444 |
| Pictures and captions | 272 | 356 |
| Heading lines | 268 | 516 |
| Media findings | 284 | 516 |

On the M4 the original single-column heading case needs
0.051917 / 0.074417 / 0.104833 ms for a full native solve and
0.025292 / 0.029958 / 0.040250 ms for an edit. The isolated
vertical embed needs 0.038916 / 0.044792 / 0.070041 ms and
0.027917 / 0.044166 / 0.049209 ms respectively. The reports
include all three percentiles over 101 samples after five
warmups, allocation counts, requested bytes and both 1.x
builders. The host samples include concurrent work.

### Heading and picture placement (#2596)

Repeat the transition command above with
`--before migration/results/composed/resource-transitions-before.json --require heading`.
The [result](results/composed/resource-transitions-heading.json)
pins every previously matching state and all independent break
states. For the 84 affected heading pairs the median of
per-pair p50 costs was 0.062834 to 0.064667 ms for composition
and 0.027083 to 0.028188 ms for edits. The other 118 heading
pairs took 0.069875 to 0.072771 and 0.027479 to 0.028979 ms
with identical allocation counts and volumes. All 258 break
pairs retain their original allocation profiles. Media review
adds one 384-byte allocation on 60 heading pairs with new
findings. Concurrent work affects these short runs.

For the original 424 pairs, repeat the review command with
`--before migration/results/composed/resource-review-typed.json --require`
and `--transition-projection` followed by the before and
heading transition reports in order. All 424 retain their
original allocation counts and bytes in each operation.
Median p50 review time stays at 0.000417 ms in the
[second comparison](results/composed/resource-review-heading.json).

### First citations and manual separators (#2597)

Use the transition command above with
`--before migration/results/composed/resource-transitions-heading.json --require break`.
The [after report](results/composed/resource-transitions-after.json)
requires all previously matching projections, unchanged heading
states and exact break results. For [media review](results/composed/resource-review-after.json)
use the heading review as `--before` and the heading and after
transition reports for `--transition-projection` with `--require`.

On the M4, median per-input p50 times for the 84 affected
pairs changed from 0.060709 to 0.064355 ms for composition and
0.040167 to 0.040375 ms for an edit. For the other 174 break
pairs they changed from 0.047855 to 0.050458 ms and 0.032250
to 0.033334 ms. The original upright embed takes 0.022000 /
0.026500 / 0.033000 ms to edit. The version with an earlier
citation takes 0.033541 / 0.391875 / 0.678417 ms. Builds ran
concurrently and affect these tails.

The sparse citation and reservation indexes cost memory. In
47 of the 174 already matching break pairs an edit adds four
allocation requests. In 24 it removes two. All 202 heading
pairs retain their allocation profiles. The separate 424-pair
review retains every query allocation count and byte volume.
An edit saves two requests and 80 bytes on 253 of those pairs.

### Media review in retained sessions and command reports (#2589)

The [initial run](results/composed/media-adapters-before.json)
uses the 424 unmodified request pairs and both 1.x captures
from the resource review above. The original bindings were
built at 221d03111 and used the public diagnostics query. The
direct Rust command was built at cf7292ab7, after the heading
and float corrections. From the repository root, with the
original addon in `POSTEXT_NATIVE_PATH`, run the following
commands. Use fresh output names throughout.

~~~sh
m=rust/migration/composed
for mode in wasm node
do
  session="$lib/postext_session.wasm"
  if test "$mode" = node
  then session="$lib/postext-session.node"
  fi
  node "$m/media-sessions.mjs" "$out/inputs" "$out/wasm" "$out/native" \
    "$session" "$out/read-$mode" --legacy
done
for mode in wasm native rust
do
  python3 -B "$m/media-commands.py" "$mode" "$out/inputs" "$out/check-$mode" --binary "$cli"
done
python3 -B "$m/media-adapters.py" "$out/inputs" \
  --sessions "$out/read-wasm" "$out/read-node" \
  --commands "$out/check-wasm" "$out/check-native" "$out/check-rust" \
  --output "$out/adapter-report.json"
~~~

The session query has 101 samples after five warmups for
each revision. The old diagnostic slice exposes 18 of 744
expected media findings. Median per-state p50 is 0.000875 ms
in WASM and 0.000833 ms through the addon. JSON lengths count
the UTF-8 bytes of the projected values. Input creation, reading
the original text back, validation and encoding the length
sample happen outside the timer.

The separate command run uses the compact declarations from
[BundleResourceSpec](../../packages/postext/src/bundle/types.ts),
the Lora file and actual PNG and MP4 assets. Every check starts
a new process. Timings include startup and exit. The original
clients agree on all 30 cases. Rust matches every page count
and six ordered media lists. It reports 22 findings against 40.
Medians across these jobs are 287.636 ms for 1.x with WASM,
263.884 ms for 1.x with the addon and 5.705 ms for the incomplete
native command. The reader retains the extra four native overflows
and two different missing glyph reports.

Passing `--editor-shape` to the command probe deliberately
puts expanded editor entries into an archive without the
declared files. The original loader discards nested video
poster identifiers, while the native reader preserves them.
This changes four page counts. Omitting the named PNG from a
standard declaration also reveals different missing-file
handling. See [#2598](https://github.com/drnachio/postext/issues/2598).

### Located media queries and complete command output (#2589)

Repeat the media session commands above with the new session
libraries and omit `--legacy`. Rebuild the native executable,
retain the two original command runs and pass the additional
options below to `media-adapters.py` with a fresh output name.

~~~sh
--before rust/migration/results/composed/media-adapters-before.json --require
~~~

The [new report](results/composed/media-adapters-after.json)
checks 744 findings at 848 retained states. It compares all
source and page fields on both bindings and rejects a stale
query after every edit. Across these states, the returned lists
encode to 119,290 UTF-8 bytes against 13,296 bytes for the old
diagnostics query, which exposed only 18 of the 744 findings.

| Query on M4 | Median p50 in ms | Median p95 in ms | Median p99 in ms |
| --- | ---: | ---: | ---: |
| Earlier session diagnostics, WASM | 0.000875 | 0.001041 | 0.001959 |
| Media notices, WASM | 0.004271 | 0.004625 | 0.006917 |
| Earlier session diagnostics, Node | 0.000833 | 0.001500 | 0.002625 |
| Media notices, Node | 0.003833 | 0.004334 | 0.007354 |

The session numbers include transferring and decoding the
reply. [Direct Rust](results/composed/resource-review-located.json)
keeps the previous median p50 inspection time of 0.000500 ms
and the same allocation profile for all 424 inputs. Repeat the
review command with `--before migration/results/composed/resource-review-after.json --require`.
Static location correction preserves the composition allocation
profile on 415 cases and edit profile on 416. Full composition
of the other nine cases requests 1,104 to 1,328 additional bytes.
Across the 30 separate process runs median Rust command time
moves from 5.705 to 6.174 ms. The command now emits all 40 media
records in order. Other tasks were active during these runs.

## Literal directive baseline (#2599)

[Before](results/composed/literal-source-before.json) uses the
same M4, inline test face, release profile, original builders and
single-thread settings as the float suite. Five warmups precede
101 samples. The original builders include composition and their
warning scan. Native timings separate composition, a retained edit
and reading the old stored diagnostics. The latter misses all 85
unknown directives and 59 malformed embeds. Only the 78 clean
states out of 196 match. Page counts, body lines, figure placement
and single-pass convergence agree in all 196. Keep the 59 separate
missing glyphs in the report.

| Unclosed embed, ms | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| 1.x WASM builder | 0.104083 | 1.910834 | 5.343750 |
| 1.x Node builder | 0.089000 | 1.051416 | 1.509208 |
| Native composition | 0.031875 | 0.038209 | 0.085667 |
| Native edit | 0.009792 | 0.011083 | 0.017458 |
| Read stored diagnostics | 0 | 0.000042 | 0.000042 |

Zero is below the clock resolution. To reproduce from `rust/`,
build the reference package and set `POSTEXT_NATIVE_PATH` to the
reference addon as in the float suite. Use a fresh directory.

```sh
out=$(mktemp -d)
cargo build --offline --locked --example float_anchors -p postext-engine --release
cli=${CARGO_TARGET_DIR:-target}/release/examples/float_anchors
env PATH="" "$cli" --literal --inputs > "$out/inputs"
env PATH="" "$cli" --literal > "$out/rust"
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/composed/float-anchors.mjs \
    --literal < "$out/inputs" > "$out/$host"
done
python3 -B migration/composed/literal-source.py "$out/inputs" "$out/wasm" \
  "$out/native" "$out/rust" --output "$out/report.json"
```

Use `--before migration/results/composed/literal-source-before.json --require`
on the reader after implementing [ADR 230](DECISIONS.md#230--review-literal-directive-lines-in-retained-source).

### Literal command and session controls

[Before](results/composed/literal-adapters-before.json) uses the
same 98 pairs for two further consumers. Both 1.x commands produce
144 warnings. The native command and both old session clients find
none. The command matches only on 78 clean states. All 196 page
counts agree. Run from the repository root with `out` from the
previous section, `cli` set to the absolute native command path and
`lib` the directory of the retained WASM and Node binaries.

```sh
suite=rust/migration/composed
for host in wasm native rust
do
  python3 -B "$suite/media-commands.py" "$host" "$out/inputs" "$out/c-$host" \
    --binary "$cli" --literal
done
for bin in postext_session.wasm postext-session.node
do
  node "$suite/media-sessions.mjs" "$out/inputs" "$out/wasm" "$out/native" \
    "$lib/$bin" "$out/s-$bin" --literal --legacy
done
python3 -B "$suite/media-adapters.py" "$out/inputs" --literal \
  --commands "$out/c-wasm" "$out/c-native" "$out/c-rust" \
  --sessions "$out/s-postext_session.wasm" "$out/s-postext-session.node" \
  --output "$out/clients.json"
```

The legacy query reads stored diagnostics. To check a build with
`markupNotices`, omit `--legacy` and pass
`--before rust/migration/results/composed/literal-adapters-before.json --require`
to the final reader. Use fresh output names on each run.

### Located literal warnings

[Direct results](results/composed/literal-source-after.json) leave
request counts and requested bytes unchanged for all 98 compositions
and edits. Across cases, the median p50 moves from 0.034583 to
0.034084 ms for full composition and from 0.010000 to 0.009541 ms
for the retained edit. These small shifts can reflect timing noise.
The new on-demand inspection has a median p50 of 0.000250 ms and
costs 88 to 464 requested bytes here. It walks the chapter sources
at query time. Do not extrapolate these short inputs to a large
book or run a full review on each keystroke.

| Review, ms | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| Direct Rust, unclosed embed | 0.000291 | 0.000333 | 0.000334 |
| Direct Rust, split paragraph with 27 repetitions | 0.001209 | 0.003167 | 0.004666 |
| WASM client, median across states | 0.004000 | 0.004208 | 0.004542 |
| Node client, median across states | 0.003583 | 0.003709 | 0.003875 |

[Both clients](results/composed/literal-adapters-after.json)
transfer 19,797 bytes each over 196 responses. The previous
diagnostic projection was 10,505 bytes and missed every literal
warning. The command median moved from 5.507 to 6.535 ms over
196 separate launches. Other builds ran at the same time. The
command result includes opening, font setup, composition,
inspection, JSON output and process startup.

## Bundle media opening (#2598)

[Baseline](results/composed/bundle-media-before.json) on the
same M4 uses the original 1.x WASM and native clients and the
native command from #2599's input path. Each command runs once
per input, with an empty executable search path for native Rust.
The clocks include startup. All 58 host pairs agree. Only 22
Rust reports agree. Fourteen required-file failures are missing.
Four video cases take three pages instead of one. Ordered warnings
differ in 24 reports. The counts overlap.

The direct release probe uses five warmups and 101 measurements
per method. A ZIP contains the selected chapter and distinct
uncompressed entries. The provider has the same file names and
shares the picture bytes. The two provider opens per iteration
read the manifest and chapter twice, making four reads in total.
The in-memory parts path includes cloning the manifest. Each size
also runs with its first poster omitted.

| Declared posters, all present | Archive p50 / p95 / p99 ms | Provider p50 / p95 / p99 ms |
| ---: | --- | --- |
| 1 | 0.004667 / 0.005834 / 0.006458 | 0.004084 / 0.004250 / 0.004292 |
| 100 | 0.138083 / 0.141834 / 0.160416 | 0.118083 / 0.120792 / 0.123167 |
| 1,000 | 1.352042 / 1.406708 / 1.438917 | 1.156333 / 1.250375 / 1.340709 |
| 5,000 | 7.264708 / 7.580834 / 7.662458 | 6.078167 / 6.319125 / 6.372667 |

Run from the root with the reference package built,
`POSTEXT_NATIVE_PATH` set to the reference addon and `cli`
the absolute path to the release `postext-native`.

```sh
out=$(mktemp -d)
suite=rust/migration/composed
for host in wasm native rust
do
  python3 -B "$suite/bundle-media.py" "$host" "$out/$host" --binary "$cli"
done
(
  cd rust
  cargo build --locked --offline --release -p postext-engine --example bundle_media
  env PATH="" "${CARGO_TARGET_DIR:-target}/release/examples/bundle_media" > "$out/open"
)
python3 -B "$suite/bundle-checks.py" "$out/wasm" "$out/native" "$out/rust" \
  "$out/open" --output "$out/report.json"
```

Pass `--before rust/migration/results/composed/bundle-media-before.json --require`
to the reader to check [ADR 231](DECISIONS.md#231--resolve-compact-bundle-media-without-loading-every-picture).

### Indexed resolution

The [initial checked implementation](results/composed/bundle-media-indexed.json)
verifies 5,000 posters in 8.280625 / 8.510958 / 8.593250 ms for the
archive and 6.999584 / 7.194417 / 7.431500 ms for the provider
(p50 / p95 / p99). The deferred provider takes 6.093333 ms p50.
Both virtual openings together read 1,465,852 bytes of chapter
and preset data, with four reads and 5,000 metadata lookups.
No image bytes cross the provider boundary. The 5,002 extra
requests and 15,096 additional bytes are separate from the
payload. The ZIP values include parsing the directory.

### Allocation cost of file checks

Compare the [deferred baseline](results/composed/bundle-media-before.json)
in `e3784c72b`, [indexed version](results/composed/bundle-media-indexed.json)
in `79cab0196` and [allocation pass](results/composed/bundle-media-after.json).
Use the same probe and CLI commands above. Keep the three executables and
run them in the orders A-B-C, C-B-A, B-A-C, always with an empty executable
search path. Each cell below is the median of three p50s for 5,000
available posters. The groups used the same M4 during concurrent builds.

| Probe | A · deferred baseline | B · indexed | C · borrowed extension |
| --- | ---: | ---: | ---: |
| ZIP, ms | 7.766542 | 8.851250 | 8.651458 |
| Virtual provider, ms | 6.356375 | 7.331250 | 7.256458 |
| Deferred virtual control, ms | 6.408125 | 6.374542 | 6.356209 |
| ZIP allocation requests | 232,682 | 237,684 | 232,683 |
| ZIP bytes requested | 20,674,688 | 20,689,784 | 20,674,712 |
| Provider allocation requests | 216,837 | 221,839 | 216,838 |
| Provider bytes requested | 17,994,113 | 18,009,209 | 17,994,137 |

The last pass avoids a lowercase string per name and keeps an
uninitialized glossary cache. Its measured allocation cost over
A is one request for 24 bytes. Payload reads stay unchanged.
In the single captures B and C have ZIP p50s of 8.280625 and
8.550083 ms respectively. The changes in elapsed time from B
to C are within the observed variation. File name validation
still costs time relative to A.

## Video artwork and byte-mode symbols (#2594)

[Before](results/composed/video-art-before.json) measures both
original public builders and page display lists, the retained
Rust display and clip, and twelve in-memory publication formats
on five cases. All 51 placements and poster identities already
match. No native video control or complete drawing matches.
The host records 49 play marks, 40 symbols and 11,178 horizontal
dark runs. The native publication probe observes 24 failures
and ten attempts to read playback data. This includes successful
IDML and Word facsimile exports. Success alone cannot establish
that the correct file was attached.

| Operation | Median p50 ms | Median p95 ms | Median p99 ms |
| --- | ---: | ---: | ---: |
| 1.x WASM composition | 0.123542 | 0.654542 | 1.227750 |
| 1.x Node composition | 0.101875 | 0.583084 | 0.960167 |
| Direct Rust composition | 0.031125 | 0.032291 | 0.036333 |
| 1.x WASM display | 0.018959 | 0.079833 | 0.119167 |
| 1.x Node display | 0.017083 | 0.069583 | 0.101791 |
| Direct Rust display | 0.000417 | 0.000459 | 0.000500 |
| Direct Rust clip | 0.000166 | 0.000167 | 0.000208 |

[Independent QR controls](results/composed/qr-symbols-before.json)
contain 344 inputs, 340 matrices and 3,832,596 modules. Both
hosts use the public 1.x encoder. A first call per input has
a median of 6.377 ms in the WASM client and 6.690 ms in Node
over this deliberately large distribution of symbols. The
warm cache p50 is 0.000771 ms on both clients. These figures
separate encoding from retrieving a cached matrix.

Use the same M4 setup and reference addon as the float suite.
Each repeated operation uses 101 runs after five warmups. The
native command reads JSON lines only at the measurement boundary.
For every export format it opens a separate recording provider
before the first export. Run from the repository root.

```sh
out=$(mktemp -d)
suite=rust/migration/composed
for case in qr-symbols video-art
do
  node "$suite/$case.mjs" --inputs > "$out/$case-inputs"
  for host in wasm native
  do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$suite/$case.mjs" > "$out/$case-$host"
  done
done
python3 -B "$suite/qr-checks.py" "$out/qr-symbols-inputs" "$out/qr-symbols-wasm" \
  "$out/qr-symbols-native" --output "$out/qr.json"
(
  cd rust
  cargo build --offline --locked -p postext-engine --example video_art \
    --features pdf,raster,course --release
  env PATH="" "${CARGO_TARGET_DIR:-target}/release/examples/video_art" --publish \
    < "$out/video-art-inputs" > "$out/video-art-rust"
)
python3 -B "$suite/video-checks.py" "$out/video-art-inputs" "$out/video-art-wasm" \
  "$out/video-art-native" "$out/video-art-rust" --output "$out/video.json"
```

The [decision](DECISIONS.md#232--retain-print-artwork-and-playback-metadata-separately)
requires target, module, play control and physical drawing checks
in addition to keeping sizes and placement stable.

### Native QR symbols at byte-mode boundaries (#2594)

Run the three QR input and host captures above, then

```sh
(
  cd rust
  cargo build --offline --locked --release -p postext-engine --example qr_symbols
  env PATH="" "${CARGO_TARGET_DIR:-target}/release/examples/qr_symbols" \
    < "$out/qr-symbols-inputs" > "$out/qr-symbols-rust"
)
python3 -B "$suite/qr-checks.py" "$out/qr-symbols-inputs" "$out/qr-symbols-wasm" \
  "$out/qr-symbols-native" --rust "$out/qr-symbols-rust" \
  --before rust/migration/results/composed/qr-symbols-before.json \
  --output "$out/qr-checked.json"
```

The [native run](results/composed/qr-symbols-after.json) reproduced
3,832,596 modules across 340 symbols plus the four overflow responses.
Each size, UTF-8 payload and row digest matched the locked run. Five
warmups and 101 independent encodes per request on the same M4.
Measurements exclude comparison, row strings, JSON and output.

Across all 344 inputs, medians of the individual native p50, p95 and
p99 times were 0.196792, 0.214625 and 0.231208 ms. First calls to
the JavaScript encoder under the two 1.x hosts took median 6.376833
and 6.690125 ms. Their repeated p50 of 0.000771 ms includes a cache
hit and shallow row copy. Native measurements include a complete
encode on every iteration. Across valid symbols alone the median p50
was 0.199980 ms, with 0.008438 ms at version 1 and 0.708646 ms at
version 40. Each valid call made four allocation requests, up to
41,908 bytes together. The largest completed matrix retains 3,917
bytes of packed modules. Measure reuse at the document level separately.

### Cost of the full poster drawing (#2594)

The [first paired run](results/composed/video-art-after.json) uses the
same `video_art` protocol as [before](results/composed/video-art-before.json).
Use `--before rust/migration/results/composed/video-art-before.json --require`
in the checker. The repeated compose includes cached symbol lookup.
Across 51 cases, the medians of per-case p50, p95 and p99 (ms) were

| Operation | Original native p50 / p95 / p99 | With controls p50 / p95 / p99 | Median requested bytes before / after |
| --- | --- | --- | --- |
| Compose | 0.031125 / 0.032291 / 0.036333 | 0.035500 / 0.052750 / 0.082417 | 78,945 / 81,187 |
| Collect sheet | 0.000417 / 0.000459 / 0.000500 | 0.002375 / 0.003000 / 0.005375 | 8,640 / 73,152 |
| Collect body region | 0.000166 / 0.000167 / 0.000208 | 0.002083 / 0.002333 / 0.003167 | 1,728 / 73,152 |

The old run omitted controls and failed on 24 of 60 publication
cases. Under the expanded command representation a long URL costs
1,179,072 requested bytes for either list. The code itself retains
only a packed matrix. Inspect the complete records for each writer.
For example, the expanded watch link with a poster costs 7.913 ms
for a flowing Word package and 26.895 ms for a fixed one at p50.
Both now include a raster preview as well as a vector illustration.
The [artifact checks](CONFORMANCE.md#placed-video-artwork-and-static-publication-2594)
remain required alongside timings.

### Retained video queries and publications (#2594)

Use the same inputs and captured host files as the poster run above.
Build `postext-session` for wasm32 with `idml-import,raster` and
`postext-native` with `session-idml,postext-session/raster`. Use the
session binaries from `b9164a984` for the older fragment projection.
Set `old` and `current` to the respective binary directories and use
the current TypeScript wrapper for both.

```sh
for host in node wasm
do
  case "$host" in node) binary=postext-session.node ;; wasm) binary=postext_session.wasm ;; esac
  for build in old current
  do
    case "$build" in old) lib=$old; mode=--legacy ;; current) lib=$current; mode= ;; esac
    node "$suite/video-sessions.mjs" "$out/video-art-inputs" \
      "$out/video-art-wasm" "$out/video-art-native" "$lib/$binary" \
      "$out/$host-$build" $mode
  done
done
python3 -B "$suite/video_protocol.py" "$out/video-art-inputs" "$out/art" \
  "$out/node-old" "$out/wasm-old" "$out/node-current" "$out/wasm-current"
```

Both changed and original revisions retain the old fragment lengths
and positions across [204 observations](results/composed/video-sessions.json).
A caller requesting video data pays for just that object. The
101-call medians of per-case p50, p95 and p99 including decoding
were 0.010916, 0.011709 and 0.013042 ms on Node and 0.013292,
0.014729 and 0.016396 ms on WASM. The median payload was 1,723 bytes.
Each host produced 55 files identical to direct Rust, 1,291,972 bytes
per host. The SCORM writer was measured directly in the course build.
The broader session transcript agrees across 1,579 sessions and
14,457 replies on the native addon, WASM, Python, Chromium and a
worker. Over the previous suite, 22 capability replies gained
`videoArtwork` and no other reply changed.

### Borrowed video code and vector replay (#2594)

The [expanded](results/composed/video-art-expanded.json) and
[compact](results/composed/video-art-compact.json) runs use 101 samples
after five warmups. The expanded run instruments `e8eeb35b6` by using
the current `video_art` example and `support/video_ink.rs`, replacing
`replay_expanded` with the former `replay`. The latter already iterated
over individual rectangles. The compact run visits every fill via
`replay_expanded`. The visitor consumes each command without rendering
its pixels. See [ADR 233](DECISIONS.md#233--retain-scaled-qr-modules-without-expanding-a-page-of-rectangles).

| Operation | Expanded p50 / p95 / p99 (ms) | Compact p50 / p95 / p99 (ms) | Median requests before / after | Median bytes before / after |
| --- | --- | --- | --- | --- |
| Compose | 0.033583 / 0.035167 / 0.039333 | 0.033917 / 0.036834 / 0.040958 | 382 / 382 | 81,187 / 81,187 |
| Collect sheet | 0.002292 / 0.002417 / 0.002792 | 0.000500 / 0.000542 / 0.000625 | 7 / 4 | 73,152 / 8,640 |
| Collect body region | 0.001958 / 0.002042 / 0.002292 | 0.000208 / 0.000250 / 0.000291 | 7 / 3 | 73,152 / 4,032 |
| Visit sheet vectors | 0.000417 / 0.000458 / 0.000459 | 0.000916 / 0.000958 / 0.001167 | 0 / 0 | 0 / 0 |

Each column reports the median of 51 per-case measurements. In this
sample the largest sheet list dropped from 1,179,072 requested bytes
to 8,640. The largest region list dropped from 1,179,072 to 4,032.
Repeated vector replay now walks the borrowed bits each time. The
median sum of the two per-case p50 costs for sheet collection and one
replay fell from 0.002709 to 0.001416 ms. A backend can keep a texture
for subsequent draws. This measurement excludes backend caches.

Repeat the full poster draw protocol with the following checker
arguments. It compares all 60 export records with the expanded run,
including byte counts, warnings and resolver traces. It also checks
the model, physical commands, allocation limits and zero-allocation
replay. Re-run the artifact checks for file contents. All 70 captured
files including PDF profile variants matched the expanded build
byte for byte on this host.

```sh
p=rust/migration/results/composed/video-art
python3 -B "$suite/video-checks.py" "$out/video-art-inputs" \
  "$out/video-art-wasm" "$out/video-art-native" "$out/video-art-rust" \
  --before "$p-before.json" --expanded "$p-expanded.json" --require
```

### Ordinary picture sizing baseline (#2595)

Use a fresh directory, both 1.x build targets and the same Lora bytes
as the preceding plate tests. Set `POSTEXT_NATIVE_PATH` to the absolute
1.x addon path. To reproduce the original Rust measurement use the
commit introducing [the locked run](results/composed/stills-before.json).

```sh
out=$(mktemp -d)
suite=rust/migration/composed
(
  cd rust
  cargo build --offline --locked --release -p postext-engine --example float_anchors
  bin=$(cd "${CARGO_TARGET_DIR:-target}/release/examples" && pwd)
  env PATH="" "$bin/float_anchors" --stills --inputs > "$out/stills"
  env PATH="" "$bin/float_anchors" --stills > "$out/rust"
)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$suite/float-anchors.mjs" \
    --review < "$out/stills" > "$out/$host"
done
python3 -B "$suite/stills.py" "$out/stills" "$out/wasm" "$out/native" \
  "$out/rust" --before rust/migration/results/composed/stills-before.json
```

There are 450 requests, each with two revisions. Twenty-five picture
and legend variations cross nine positions with the full-page fit off
and on. The examples include two-column, page-wide, narrow, inline,
forced break, top and bottom placements. They exercise explicit, file,
numeric and placeholder resolution, crops within safe regions, caption
backgrounds and notes. Both 1.x builders agree on 900 states. Before the
change, 340 Rust projections agree, 742 have the right page count and
774 agree on ordered media warnings. Native reports also include 76
float iteration limits and 28 block overflows. Keep the 112 original
frames outside the text area visible to the comparison. The checker
compares physical layout and ordered notices independently.

Same Apple M4 host, release builds, five warmups then 101 calls.
1.x includes its public builder. Rust reuses the loaded document and
times a fresh composition, alternates the paragraph edit and its
inverse, then queries media warnings. Every edit is compared to a
fresh solve, including the placed objects, diagnostics and warning
data. Medians of the per-request percentiles, in ms, are shown below.
Allocation counters belong to the timed Rust operations. The two
1.x captures ran concurrently with development builds and the smoke
check. Treat their tail timings as indicative only.

| Operation | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.x WASM | 0.090042 | 0.566937 | 0.870875 | — | — |
| 1.x native addon | 0.092521 | 0.588605 | 0.859938 | — | — |
| Rust compose | 0.037021 | 0.043625 | 0.052729 | 478 | 94,076 |
| Rust edit | 0.023375 | 0.025813 | 0.031063 | 305 | 36,608 |
| Rust review | 0.000375 | 0.000417 | 0.000500 | 11 | 1,593 |

A [second capture](results/composed/stills-serial.json) ran one
original host at a time without competing builds. The locked inputs,
host observations, Rust samples and identified differences all agree.
Use these 1.x timings for comparison. Median p50, p95 and p99 were
0.071021, 0.155355 and 0.356459 ms on WASM and 0.071792, 0.155334 and
0.351354 ms on the addon. The smaller file records only the two new
timing triples by request key.

### Retained picture and command baseline (#2595)

Use the ordinary picture inputs and original builder captures above.
The [original adapter observations](results/composed/stills-adapters-before.json)
used the retained session from `f267dcffd` and native command from
the preceding bundle-media run (`b9164a984`). Both precede the
ordinary picture changes. The editor sends resolved entries in memory.
The command receives the equivalent compact declarations and archived
artwork. It uses the project loader, its own configuration pass, a local
font directory, an empty cache and the offline option.

Set `lib` to the two session binaries and `command` to the native
executable as in the retained video test. Run the following from the
repository root.

```sh
for host in wasm node
do
  case "$host" in node) file=postext-session.node ;; wasm) file=postext_session.wasm ;; esac
  node "$suite/media-sessions.mjs" "$out/stills" "$out/wasm" "$out/native" \
    "$lib/$file" "$out/retained-$host" --stills --baseline
done
for host in wasm native rust
do
  python3 -B "$suite/media-commands.py" "$host" "$out/stills" \
    "$out/command-$host" --binary "$command" --stills
done
python3 -B "$suite/media-adapters.py" "$out/stills" --stills \
  --sessions "$out/retained-wasm" "$out/retained-node" \
  --commands "$out/command-wasm" "$out/command-native" "$out/command-rust" \
  --output "$out/checked.json"
```

Both retained hosts agree. 340 of 900 placements and 774 ordered
warning lists match the original builders. The 832 findings include
extra moves and omit two print-width warnings. Median per-case p50,
p95 and p99 media query times were 0.003625, 0.003792 and 0.003917 ms
on Node and 0.004125, 0.004250 and 0.004375 ms on WASM. The fragment,
page and source checks run outside that timer. Across 40 separate
command invocations the original native command matches 23 page counts
and 25 ordered warning lists. Median wall times including startup,
archive read and checking were 249.441 ms for 1.x WASM, 222.966 ms
for 1.x native and 4.100 ms for the Rust command.

## IDML editable poster baseline (#2600)

The [combined picture capture](results/idml-alternatives-combined.json)
uses the binaries at `0291788df`. Repeat the [description
procedure](#idml-picture-descriptions-before-2592) with that
revision's binaries, the current capture scripts and
`--combined-poster` on both the JavaScript and Python commands.
Use `--require` on Python. This negative control requires the
specific SVG digest, the embedded PNG at its expected crop, an
SVG warning and exactly two changed transforms. The default
procedure requires the PNG itself. No other case can opt out.

101 exports after five warmups on the same Apple M4. Each entry
contains p50, p95 and p99 milliseconds including transfer of the
archive. Timers exclude reopening, link queries and checksums.
The original builder cost includes composition. Rust exports
one retained composition.

| Writer | Embedded | Linked | Archive bytes, embedded / linked |
| --- | --- | --- | ---: |
| 1.x WASM | 2.559334 / 2.988792 / 3.409417 | 2.443208 / 2.762916 / 2.926708 | 16,339 / 15,464 |
| 1.x Node | 2.590166 / 3.049791 / 3.361166 | 2.397834 / 2.715459 / 2.908750 | 16,339 / 15,464 |
| Rust WASM, image only | 0.248875 / 0.288875 / 0.384625 | 0.251416 / 0.320084 / 0.440666 | 8,148 / 7,430 |
| Rust Node, image only | 0.191708 / 0.227583 / 0.289875 | 0.185416 / 0.195250 / 0.199417 | 8,148 / 7,430 |
| Rust WASM, combined | 0.783292 / 0.986834 / 1.073417 | 0.599958 / 0.641416 / 0.696291 | 11,780 / 7,615 |
| Rust Node, combined | 0.607792 / 0.697625 / 0.732042 | 0.433458 / 0.470458 / 0.549541 | 11,780 / 7,615 |

The earlier image-only measurements come from the [retained
capture](results/idml-alternatives-retained.json). See [the
static publication run](results/composed/video-art-compact.json)
for direct Rust time and allocations in the five artwork cases.
Archive sizes omit companion bytes. The two writers agree on
the poster frame (`1 0 0 1 88 -10`). The intermediate Rust writer
changes the graphic from `0.9 0 0 0.9 -90 -97.2` to
`1.3333 0 0 1.3333 -72 -54`. The authors' still data and the
Unicode description survive inside the SVG. The linked asset
name and editable transform do not.

## Comic source and grid baseline (#2587)

The [first capture](results/comics-before.json) uses the source tree
after `6fe83ac00`. The [collector](comics/corpus.mjs) reads 116 original
scripts from twelve cookbook entries and twelve translations of
episode 8 from the bundled preset. Seventeen focused inputs cover
literal fences, missing art, malformed sizes, continuations, comments,
index marks, right-to-left speakers, supplementary characters and text
panels. No images are decoded for this parsing benchmark. Both 1.x
hosts return the same 251 pages, 24 strips, 12 spread declarations,
1,085 panels, four text panels and 1,805 script items. The Rust scanner
returns 251 page and 24 strip directives and warns once for an unclosed
container. It has no corresponding typed panel data in this capture.

The grid controls include every distinct authored split and additional
edge cases. They pin 63 parses with 16 issues, 230 leaves, 1,202 edits,
252 layouts in both directions, 920 polygons and 3,680 hit results.
The host invokes the same TypeScript comic routines in both kernel
modes. These times describe the public entry and its JavaScript
orchestration. They do not measure Rust lettering or publication.

From the repository root, build the original packages and set
`POSTEXT_NATIVE_PATH` to the compiled addon as in the composition
benchmarks above. Use an empty directory per run. The scripts reject
existing captures. The first run below uses the chapter probe from
the commit adding this baseline.

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/original.mjs "$out/$host"
done
(
  cd rust
  cargo build --locked --offline --release --no-default-features -p postext-engine --example comic_source
  bin=$(cd "${CARGO_TARGET_DIR:-target}/release/examples" && pwd)
  env PATH="" "$bin/comic_source" < "$out/wasm/scripts-inputs.jsonl" > "$out/chapters"
)
python3 -B rust/migration/comics/audit.py "$out" --scripts "$out/chapters" \
  --before rust/migration/results/comics-before.json --output "$out/checked.json"
```

Apple M4, five warmups and 101 observations per case. The entries are
medians of per-case p50, p95 and p99 milliseconds. A release build ran
concurrently, so repeat the timings on an idle host before drawing
conclusions about small differences. The fence operation reads the
fences of one chapter at known offsets. The chapter operation includes
ordinary Markdown. The grid operation lays out four views of one parsed
tree. Moving the first divider includes a fresh parse.

| Operation | 1.x WASM | 1.x Node |
| --- | --- | --- |
| Chapter | 0.065875 / 0.165250 / 0.289875 | 0.062416 / 0.121208 / 0.239833 |
| Fences | 0.043876 / 0.086667 / 0.181750 | 0.041917 / 0.074438 / 0.133479 |
| Parse one split | 0.000792 / 0.001041 / 0.001667 | 0.000791 / 0.001042 / 0.001459 |
| Move a divider | 0.002313 / 0.003584 / 0.009084 | 0.002646 / 0.003563 / 0.007459 |
| Four views | 0.012334 / 0.021375 / 0.040750 | 0.012875 / 0.023916 / 0.046625 |

The generic Rust parse takes 0.008917 / 0.015125 / 0.031792 ms and
requests 23,718 bytes in 85 calls at the median. It omits script
interpretation, so it cannot establish a speedup. Input and output
digests exclude timings. NDJSON, projection and comparisons are
outside all timers. Raw dialogue and artwork remain in their original
locations.

## Picture fitting across revisions (#2595)

Repeat the [ordinary picture](#ordinary-picture-sizing-baseline-2595)
and [session](#retained-picture-and-command-baseline-2595) procedures
without `--baseline`. Use the same input directory for the two 1.x
controls and fresh destinations for all new outputs. The two final
checks should read as follows.

```sh
results=rust/migration/results/composed
python3 -B "$suite/stills.py" "$out/stills" "$out/wasm" "$out/native" "$out/rust" \
  --before "$results/stills-before.json" --require --output "$out/checked-stills.json"
python3 -B "$suite/media-adapters.py" "$out/stills" --stills \
  --sessions "$out/retained-wasm" "$out/retained-node" \
  --commands "$out/command-wasm" "$out/command-native" "$out/command-rust" \
  --before "$results/stills-adapters-before.json" --require --output "$out/checked-apps.json"
```

The [direct run](results/composed/stills-after.json) uses the release
build from `6fe83ac00` without default features. All 450 input hashes
match the previous default-feature run. So do the physical projections
and ordered findings in all 900 states. The [adapter run](results/composed/stills-adapters-after.json)
uses the same session features as the original capture. The 900
queries return 116,444 bytes in each host. Each case has five warmups
and 101 measured calls. Entries below are medians of the per-case
percentiles in milliseconds. Rust request and byte counts are
cumulative allocator traffic for the measured call.

| Operation | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct compose | 0.037667 | 0.048521 | 0.070229 | 470 | 91,088 |
| Direct edit | 0.023771 | 0.028855 | 0.038000 | 272 | 33,776 |
| Direct review | 0.000459 | 0.000583 | 0.000750 | 12 | 1,689 |
| Review via Node | 0.003750 | 0.004416 | 0.005750 | — | — |
| Review via WASM | 0.004375 | 0.005209 | 0.008250 | — | — |

The edit median rose by 0.000396 ms against the original sample.
It requests 2,832 fewer bytes. Review adds one request and 96 bytes
for the print-size check. The measurements do not separate the effect
of feature selection from the change to layout. Forty independent
native commands give the same page counts and all 42 findings as the
original commands. Their median wall time including startup was
6.053 ms, previously 4.100 ms. Treat the command sample as a timing
of the whole process under the recorded load.

An independent release replay of `flow_edits` checks that enabling the
new fit path leaves the size of the rescanned region bounded in a
text-only book. Run `flow_edits tail-back 5000 101 --require` and
`flow_edits folio-back 5000 101 --require`, also using 100, 500 and
1,000 as the page count. Across 808 timed operations, both measured
edit directions need three paragraphs and retain all but one page. No benchmark or compilation
ran in parallel with these samples.

| Pages | Continuous text p50 / p95 / p99 ms | With running folios p50 / p95 / p99 ms | Requests | Bytes |
| ---: | --- | --- | ---: | ---: |
| 100 | 0.014250 / 0.030042 / 0.086292 | 0.019667 / 0.024709 / 0.031833 | 169 | 28,551 |
| 500 | 0.027084 / 0.090625 / 0.108458 | 0.050750 / 0.132375 / 0.161500 | 187 | 25,127 |
| 1,000 | 0.039250 / 0.105000 / 0.128125 | 0.052208 / 0.112708 / 0.144167 | 194 | 27,991 |
| 5,000 | 0.046209 / 0.111208 / 0.149500 | 0.050708 / 0.108083 / 0.120416 | 212 | 32,247 |

The 5,000-page case adds 64 bytes to the earlier 32,183. The results
cover a final paragraph with unchanged preceding flow. They do not
predict the cost of changing page totals, moving an early float or
renumbering cross-references throughout a publication.

## Editable poster costs (#2600)

Each run exports the same 28 documents in memory. All timers start
after composition. Five warmups precede 101 exports per poster. The
original JavaScript builders supply the bitmap from a callback. Native
Rust and the retained adapters export the same typed layout with
font embedding requested. The binding samples include moving the
returned bytes across the boundary. Reopening, comparing hashes and
checking individual paths are outside the timed operations.

The [first editable capture](results/idml-posters-placed.json) used
`ed754c2b5`. The [sequential replay](results/idml-posters-serial.json)
and [optimized run](results/idml-posters-compact.json) run the two
direct binaries consecutively on the same Apple M4 with no builds in
progress. All rows use the same fixed 1.x control results. The earlier
adapter times were captured under a different load. Report each
independently. The table shows medians of per-case percentiles in ms.

| Export | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.x WASM | 2.873062 | 3.504438 | 4.280854 | — | — |
| 1.x Node | 2.602563 | 3.117937 | 3.894250 | — | — |
| Direct Rust, before | 1.711708 | 2.186687 | 2.462458 | 1,175 | 2,065,882 |
| Direct Rust, after | 1.502896 | 1.887209 | 2.132917 | 1,159 | 962,915 |
| Retained Rust, Node | 1.522813 | 1.957917 | 2.449521 | — | — |
| Retained Rust, WASM | 1.889584 | 2.535542 | 3.100042 | — | — |

The 177 by 177 symbol has 7,890 dark runs. The spread contains
4,137,705 uncompressed bytes and the archive stays at 312,108 bytes.
For this case the direct p50 / p95 / p99 change from 54.608333 /
59.917417 / 65.040166 to 47.210708 / 50.183708 / 58.870250 ms.
Cumulative requested bytes fall from 45,750,365 to 8,716,308, with
3,141 requests instead of 3,162. These counters do not measure peak
resident memory. Straight corners reuse their formatted anchors,
images write directly into the page, the first linked frame updates
its label in place, and the spread consumes its first page buffer.
The XML and compressed package digests remain fixed.

Use the same compiled session libraries and 1.x addon as above. Build
`video_art`, `idml_replay` and `idml_write_probe` in release mode with
`--features pdf,raster,course`. Set `bin` to the absolute directory
containing the built examples. Use the JS and Rust readers and the Python
checker. The writer under test runs with an empty executable path.

```sh
suite=rust/migration/composed
idml=rust/migration/idml
out=$(mktemp -d)
node "$suite/video-art.mjs" --inputs --posters > "$out/inputs"
mkdir "$out/original" "$out/sessions" "$out/direct"
for host in wasm native
do
  case "$host" in native) file=postext-session.node ;; wasm) file=postext_session.wasm ;; esac
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$suite/video-art.mjs" --posters \
    < "$out/inputs" > "$out/$host"
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$idml/posters.mjs" "$out/inputs" \
    original "$out/original/$host"
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$idml/posters.mjs" "$out/inputs" \
    "$lib/$file" "$out/sessions/rust-$host"
done
env PATH="" POSTEXT_VIDEO_CAPTURE="$out/direct" "$bin/video_art" --idml-only \
  < "$out/inputs" > "$out/results"
python3 -B "$idml/posters.py" "$out/inputs" "$out/wasm" "$out/native" \
  "$out/original" "$out/direct" "$out/results" "$bin/idml_replay" \
  --sessions "$out/sessions" --before rust/migration/results/idml-posters-placed.json \
  --output "$out/summary.json"
```

### Native comic grid replay (#2587)

Repeat the [source baseline](#comic-source-and-grid-baseline-2587).
The [native report](results/comics-grids.json) pins the same input
and 1.x output digests and checks all control fields without rounding.
The timings cover the public Rust operations. File reads, exchange
serialization and equivalence assertions are outside the timers.

```sh
(
  cd rust
  cargo build --locked --offline --release --no-default-features -p postext-engine --example comic_grid
  bin=$(cd "${CARGO_TARGET_DIR:-target}/release/examples" && pwd)
  env PATH="" "$bin/comic_grid" < "$out/wasm/grids-inputs.jsonl" > "$out/grids"
)
python3 -B rust/migration/comics/audit.py "$out" --grids "$out/grids" \
  --before rust/migration/results/comics-before.json --require --output "$out/checked-grids.json"
```

Same Apple M4 and sampling protocol, with no concurrent build during
the direct measurement. These operations are short enough that timer
resolution matters. Data below are medians, in ms, of the per-case
percentiles and of the allocation counts and volumes.

| Operation | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Parse one split | 0.000208 | 0.000250 | 0.000292 | 3 | 736 |
| Move a divider | 0.000583 | 0.000625 | 0.000708 | 7 | 815.5 |
| Four views | 0.002375 | 0.002792 | 0.002917 | 58 | 7,072 |

These numbers exclude the art, speaker and text stages. A JS consumer
paying for a complete JSON projection would have a different cost.

### Native comic chapter and fence replay (#2587)

The [chapter report](results/comics-scripts.json) uses the unchanged
[1.x source and grid controls](results/comics-before.json). Each cell
is the median over chapters of the indicated percentile, in ms. The
fence rows include all scripts for each of the 144 chapters with at
least one, starting from known offsets. Rust allocation columns count
allocation and reallocation requests and requested bytes at p50.

| Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Chapter, Rust | 0.022250 | 0.027792 | 0.037000 | 332 | 60,507 |
| Chapter, 1.x WASM | 0.065875 | 0.165250 | 0.289875 | | |
| Chapter, 1.x Node | 0.062416 | 0.121208 | 0.239833 | | |
| Fences, Rust | 0.011396 | 0.014730 | 0.019834 | 224 | 35,646.5 |
| Fences, 1.x WASM | 0.043876 | 0.086667 | 0.181750 | | |
| Fences, 1.x Node | 0.041917 | 0.074438 | 0.133479 | | |

Rust now reads the script in addition to the generic directive.
The extra data cost 247 requests and 36,789 requested bytes at the
chapter median compared with the earlier incomplete Rust parser.
The host paths both run TypeScript comic code and can reuse cached
snippets. These numbers include neither lettering layout nor
rasterization. The JSON projection, file access, source starting
offsets for standalone fences and integrity checks are outside the
timers. The native entry runs with an empty `PATH`.

After building both 1.x hosts as above, run from the repository root.
This also checks the [separate boundary set](results/comics-boundaries.json)
without including those cases in the source medians.

```sh
set -eu
(
  cd rust
  cargo build --locked --offline --release --no-default-features -p postext-engine \
    --example comic_source --example comic_grid
)
bin=$(cd rust && cd "${CARGO_TARGET_DIR:-target}/release/examples" && pwd)
for mode in scripts boundaries
do
  out=$(mktemp -d)
  set --
  if test "$mode" = boundaries
  then
    set -- --edges
  fi
  for host in wasm native
  do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/original.mjs "$out/$host" "$@"
  done
  env PATH="" "$bin/comic_source" < "$out/wasm/scripts-inputs.jsonl" > "$out/chapters"
  env PATH="" "$bin/comic_grid" < "$out/wasm/grids-inputs.jsonl" > "$out/grids"
  python3 -B rust/migration/comics/audit.py "$out" --grids "$out/grids" --scripts "$out/chapters" \
    --require --before "rust/migration/results/comics-$mode.json" --output "$out/checked.json"
done
```

### Original comic artwork and physical frame baseline (#2587)

The [original report](results/comics-art-before.json) precedes the
native frame builder. [Materials](comics/materials.mjs) reads the
repository's own trusted recipe constants and bundled preset, with 974
resource records over 145 chapters. It opens local bitmap headers to
obtain missing dimensions. It runs only the design and art constants,
through the declarations of `ART` and `ALT`, never remote imports or
the font and canvas drivers. Keep this helper confined to trusted test
code. It is not part of the engine or a document loader.

[Six additional drawings](comics/art.mjs) cover missing art, SVG with
and without dimensions, cropped rasters, mirroring, overlaid foregrounds,
insets, duplicate identifiers and overrides. Two physical views use a
fixed content box and a fitted viewer leaf. Strips use the supplied
measure and height limit. The spread flag is retained. The test removes
the lettering instructions after reading the scripts to isolate physical
frame costs. Both 1.x hosts match on all 562 views, 2,210 frames,
2,128 art placements, 28 foreground overlays, 2,114 alternatives and
234 protected-area warnings.

Use the same host builds as the [script baseline](#comic-source-and-grid-baseline-2587).
From the repository root, with `POSTEXT_NATIVE_PATH` set, run the
following commands once per fresh capture.

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/panels.mjs "$out/$host"
done
python3 -B rust/migration/comics/audit.py "$out" --art \
  --before rust/migration/results/comics-art-before.json --output "$out/art.json"
```

The same M4 host, five warmups and 101 samples per case yield these
medians over the per-case p50, p95 and p99 in ms. Both paths use the
same TypeScript functions. Sub-microsecond figures are sensitive to
timer granularity. The size operation covers four views. The frame
operation covers both views of every script in one chapter, including
empty chapters. It excludes materials, parsing, style setup, exchange
serialization and reading the associated warning records.

| Operation | 1.x WASM | 1.x Node |
| --- | --- | --- |
| Crop, 720 inputs | 0.000166 / 0.000209 / 0.000375 | 0.000167 / 0.000209 / 0.000416 |
| Strip measures, 16 inputs | 0.004417 / 0.007646 / 0.013084 | 0.004584 / 0.007084 / 0.011688 |
| Frames, 151 inputs | 0.039917 / 0.086292 / 0.176583 | 0.041500 / 0.083292 / 0.171083 |

### Native comic artwork and frames (#2587)

Repeat the [physical frame baseline](#original-comic-artwork-and-physical-frame-baseline-2587)
and use the same `out`. [The release replay](results/comics-art.json)
uses a direct native metadata callback. Both hosts and Rust prepare
the resource index and settings before measuring. Rust stores extra
source associations and retains a single geometry for each panel
and its frame. The exchange adapter expands these outside the timer.

```sh
(
  cd rust
  cargo build --locked --offline --release --no-default-features -p postext-engine --example comic_art
  bin=$(cd "${CARGO_TARGET_DIR:-target}/release/examples" && pwd)
  for suite in crops sizes plates
  do
    env PATH="" "$bin/comic_art" < "$out/wasm/$suite-inputs.jsonl" > "$out/$suite"
  done
)
python3 -B rust/migration/comics/audit.py "$out" --art --require \
  --crops "$out/crops" --sizes "$out/sizes" --plates "$out/plates" \
  --before rust/migration/results/comics-art-before.json --output "$out/verified-art.json"
```

The Rust figures below use the same per-case percentile aggregation
in ms. Requested bytes include storage for the returned geometry.
One crop is close to the granularity of the timer. The frame timer
processes two views of a whole chapter, without any dialogue layout.
Neither benchmark includes reading image bytes or generating glyphs.

| Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Crop | 0.000042 | 0.000083 | 0.000084 | 0 | 0 |
| Four sets of strip measurements | 0.000563 | 0.000605 | 0.000625 | 1 | 256 |
| Frames in two views | 0.005208 | 0.005333 | 0.005500 | 117 | 20,992 |

## Spread, strip placement and panel drawing baseline (#2587)

[Two original hosts](results/comics-sheets-before.json) run the
[public comic API](comics/sheets.mjs) on the M4 with the builds and
aggregation from the [script baseline](#comic-source-and-grid-baseline-2587).
From the repository root with `POSTEXT_NATIVE_PATH` set, run

```sh
out=$(mktemp -d)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/sheets.mjs "$out/$host"
done
python3 -B rust/migration/comics/audit.py "$out" --sheets \
  --before rust/migration/results/comics-sheets-before.json --output "$out/before.json"
```

The two hosts agree on 34 spread pairs including viewer leaves and
asymmetric pages, 175 physical pieces, 22 warnings, 50 continuations,
75 placements in three flow contexts, 2,210 outlines with borders,
6,630 SVG strings (4,492,521 UTF-8 bytes) and 29,561 rough vertices
across 238 borders. Each SVG is parsed as XML. The fixed digests cover
the captured inputs and the full results, including the partial
legacy frame list in [decision 238](DECISIONS.md#238--compose-a-spread-once-and-project-its-physical-sheets-2587).

Median per-chapter p50 / p95 / p99 in ms, five warmups then 101
samples per operation. The original host performs these operations
in JavaScript even when the native addon is selected. Spread time
includes both views and physical clipping. Other operations receive
the preceding pass's prepared geometry. All exclude lettering.

| Operation | WASM host | Node addon host |
| --- | --- | --- |
| Spread | 0.036042 / 0.044250 / 0.065792 | 0.035708 / 0.042167 / 0.059542 |
| Join | 0.004917 / 0.005542 / 0.010666 | 0.004833 / 0.005708 / 0.009208 |
| Transfer | 0.008041 / 0.009083 / 0.012500 | 0.007917 / 0.009000 / 0.012041 |
| Outlines | 0.004083 / 0.004583 / 0.004917 | 0.004125 / 0.004667 / 0.005375 |
| SVG | 0.043834 / 0.046000 / 0.051042 | 0.042833 / 0.047333 / 0.051458 |
| Rough strokes | 0.011417 / 0.014542 / 0.016959 | 0.011666 / 0.012584 / 0.016875 |

### Native two-sheet projection and panel pictures

Use the same fresh `out` directory as the spread baseline above.
The [Rust transcript](../crates/engine/examples/comic_art.rs) preloads
the scripts, resource metadata and page styles. Each timer excludes
JSON, interchange frame projection, printing, comparison and input
processing. The SVG timer includes link resolution and string creation.
Transfer includes cloning the local strip, as required to retain it
for another view. Run from the repository root.

```sh
(
  cd rust
  cargo build --locked --release --no-default-features -p postext-engine --example comic_art
  bin=$(cd "${CARGO_TARGET_DIR:-target}/release/examples" && pwd)
  for suite in spreads transfers outlines strokes
  do
    env PATH="" "$bin/comic_art" --"$suite" < "$out/wasm/$suite-inputs.jsonl" > "$out/$suite"
  done
)
python3 -B rust/migration/comics/audit.py "$out" --sheets --require \
  --spreads "$out/spreads" --transfers "$out/transfers" \
  --outlines "$out/outlines" --strokes "$out/strokes" \
  --before rust/migration/results/comics-sheets-before.json --output "$out/rust.json"
```

The [initial Rust run](results/comics-sheets-direct.json) agrees on
all four suites. Median per-case percentiles in ms and median allocator
requests and requested bytes include storage for the returned values.

| Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Spread | 0.005958 | 0.006083 | 0.006167 | 111 | 32,272 |
| Join | 0.000958 | 0.001000 | 0.001042 | 28 | 9,352 |
| Transfer | 0.001042 | 0.001084 | 0.001084 | 43 | 21,144 |
| Outlines | 0.007750 | 0.008375 | 0.008584 | 25 | 2,774 |
| SVG | 0.047250 | 0.047875 | 0.050750 | 123 | 38,874 |
| Rough strokes | 0.001916 | 0.002041 | 0.002084 | 13 | 21,264 |

In this first pass the two string operations are slower than on both
original hosts. SVG coordinates are rounded to the nearest thousandth
and then converted back to floating point for general decimal formatting.

### Emit rounded SVG coordinates once (#2587)

[Direct decimal output](results/comics-sheets.json) emits the digits of
the rounded thousandths using a small stack buffer. Use the same command
as above with fresh paths. Check out `b3ead7d5a` for the initial version.
Every reference comparison still passes and the allocator counts are
unchanged. The formatting test also covers 10,000 signed positions
and a large value outside the integer fast path.

| Operation | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| Outlines | 0.003333 | 0.003375 | 0.003417 |
| SVG | 0.026709 | 0.026875 | 0.030041 |

Two more trials, with the second pair in reverse order, gave outline
p50 values of 0.007916 and 0.007708 before, 0.003292 and 0.003250
after. SVG p50 was 0.046834 and 0.046666 before, 0.026750 and
0.026541 after. All six full runs matched all captured fields.
The untouched spread operation moved from 0.005958 to 0.007875 in
the first pair and ranged from 0.004583 to 0.004791 in the repeats.
Use repeated comparisons at this scale. The numbers are isolated
operation timings and cannot predict whole-book latency.

## Comic dialogue preparation and word baseline (#2601, #2587)

The [stage captures](results/comics-dialogue-before.json) use the
original 1.x public parser and its private lettering modules compiled
with the package build configuration, before bundling. Both hosts
run on the M4, Node 24.22.1, ICU 78.3 and Unicode 17.0. Use the same
built package and addon as the other comic controls. The throwaway
TypeScript output makes the internal functions accessible without
patching the published entry. The numbered capture predates #2602.
Use `--separator-fix` below on current builds to verify those three
source arrays and reconstruct the frozen digest. Omit this flag when
checking historical files and the separate `--inline` run.

```sh
out=$(mktemp -d)
export POSTEXT_LETTER_DIST="$out/dist"
cp packages/postext/package.json "$out/"
ln -s "$PWD/packages/postext/node_modules" "$out/node_modules"
packages/postext/node_modules/.bin/tsc -p packages/postext/tsconfig.build.json --outDir "$POSTEXT_LETTER_DIST"
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/dialogue.mjs "$out/$host"
done
python3 -B rust/migration/comics/audit.py "$out" --letters \
  --separator-fix --before rust/migration/results/comics-dialogue-before.json --output "$out/letters.json"
```

Both hosts agree on 1,825 instructions, 3,650 variants with 89,457
prepared UTF-16 units, 22,072 candidate line ends and 1,206 in-word
flags. This includes scripts without words. The 323 distinct inputs
to the word segmenter contain 2,445 segments, 1,889 word-like. The
test selects the built-in ellipsis fallback without a registered
font, varies orientation and casing, and runs all candidates again
with the optional host word interface temporarily absent. This is
a preparation test, before measuring any fitted text.

Median of per-case p50 / p95 / p99 in ms, five warmups then 101
samples. The segment timer processes one string and includes
segmenter construction. Other operations take one chapter each.
Both hosts use the same JavaScript rules for these stages.

| Operation | WASM host | Node addon host |
| --- | --- | --- |
| Read | 0.004959 / 0.005417 / 0.006083 | 0.004875 / 0.005458 / 0.006209 |
| Prepare two variants | 0.096625 / 0.103708 / 0.111250 | 0.097792 / 0.105542 / 0.110666 |
| Breaks | 0.058416 / 0.060292 / 0.068458 | 0.056750 / 0.062542 / 0.072917 |
| Without word hints | 0.050917 / 0.054084 / 0.059500 | 0.050000 / 0.053875 / 0.058375 |
| Markup | 0.003042 / 0.003208 / 0.003459 | 0.003250 / 0.003416 / 0.003625 |
| Segment | 0.008958 / 0.010166 / 0.011709 | 0.009334 / 0.012334 / 0.020375 |

### Alternative dictionary experiment

A standalone [ICU4X 2.4.0](https://docs.rs/icu_segmenter/2.4.0/icu_segmenter/struct.WordSegmenter.html)
trial records [all 70 differences](results/comics-icu4x.json) over
the frozen inputs, including 46 using Japanese and 24 using Chinese
segmentation. The 3,423,488-byte stripped arm64 trial executable
includes JSON and the Rust standard library. That is a complete
test binary, so it cannot be subtracted directly from SDK sizes.

```sh
testdir=$(mktemp -d)
mkdir "$testdir/src"
cp rust/migration/comics/icu_trial.rs "$testdir/src/main.rs"
cat > "$testdir/Cargo.toml" <<'TOML'
[package]
name = "segment-trial"
version = "0.0.1"
edition = "2024"
publish = false
[dependencies]
icu_segmenter = { version = "=2.4.0", default-features = false, features = ["compiled_data"] }
serde_json = "=1.0.157"
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
panic = "abort"
strip = true
TOML
cargo build --manifest-path "$testdir/Cargo.toml" --target-dir "$testdir/target" --release
python3 -B rust/migration/comics/compare_icu.py "$out/wasm" \
  "$testdir/target/release/segment-trial" --output "$out/alternative.json"
```

### Pinned lexical costs in Rust (#2601)

The independent lexical [transcript](results/comics-words.json)
contains 323 native word probes and the two host references for the
following dialogue stage. With the original `out` from the dialogue
baseline, prepare an additional fresh directory. The test binary
provides the same comparison on a bare WASM target. Its three test
exports transfer fixtures in a Rust-owned buffer. The runner rejects
any module import. The graphics or measurement interfaces do not
participate.

```sh
mkdir "$out/stress"
node rust/migration/comics/word-cases.mjs "$out/stress"
(
  cd rust
  cargo build --locked --release --no-default-features -p postext-engine --example comic_dialogue
  cargo build --locked --release --target wasm32-unknown-unknown \
    --no-default-features -p postext-engine --example comic_dialogue
  root=$(cd "${CARGO_TARGET_DIR:-target}" && pwd)
  bin="$root/release/examples/comic_dialogue"
  module="$root/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
  env PATH="" "$bin" --segments < "$out/wasm/segments-inputs.jsonl" > "$out/direct"
  node migration/comics/wasm.mjs "$module" < "$out/wasm/segments-inputs.jsonl" > "$out/bare"
  env PATH="" "$bin" --smoke --segments < "$out/stress/words-inputs.jsonl" > "$out/stress/direct"
  node migration/comics/wasm.mjs "$module" < "$out/stress/words-inputs.jsonl" > "$out/stress/bare"
  python3 -B migration/comics/word_cases.py "$out/stress" "$out/stress/direct" "$out/stress/bare" \
    --binary "$bin" --before migration/results/comics-words-extra.json --output "$out/checked.json"
  for host in direct bare
  do
    python3 -B migration/comics/audit.py "$out" --letters --segments "$out/$host" \
      --smoke --require --separator-fix --before migration/results/comics-dialogue-before.json
  done
  python3 -B migration/comics/audit.py "$out" --letters --segments "$out/direct" \
    --require --separator-fix --before migration/results/comics-dialogue-before.json --output "$out/words.json"
)
```

Per-input median p50 / p95 / p99 in ms, M4, 101 samples after
five warmups. The lexical time covers one complete request and borrowed
result. A new workspace starts without reusable vectors. Times exclude
JSON, the benchmark allocator's readout and output comparison.

| Strategy | p50 | p95 | p99 | p50 requests | p50 bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| New workspace | 0.000625 | 0.000667 | 0.000750 | 5 | 768 |
| Retained workspace | 0.000500 | 0.000542 | 0.000584 | 0 | 0 |

For [101 first calls](results/comics-words-extra.json) in separate
processes on the longest extra string (38 scalars), the internal
p50 / p95 / p99 are 0.033584 / 0.043000 / 0.047083 ms with 10 requests
and 3,736 requested bytes. The entire process including startup,
reading a fixture, smoke replays and output costs 2.394458 / 2.942542 /
3.361334 ms. The OS file cache was not flushed. The release word
example weighed 2,378,720 bytes on arm64 and 1,998,926 bytes as raw
WASM, including the 1,586,759 bytes of immutable word data. Neither
size describes an application that omits word hinting.

To reproduce the table independently, fetch the two pinned inputs.
The [packer](comics/pack-words.py) verifies both digests before parsing.
With no output path it compares every byte of the table and notices.

```sh
source_dir=$(mktemp -d)
ref=https://raw.githubusercontent.com/unicode-org/icu/release-78.3
curl -fsSL "$ref/LICENSE" -o "$source_dir/LICENSE"
curl -fsSL "$ref/icu4c/source/data/brkitr/dictionaries/cjdict.txt" -o "$source_dir/cjdict.txt"
python3 -B rust/migration/comics/pack-words.py "$source_dir"
```

### Inline lettering cases (#2587, #2601)

The [supplemental baseline](results/comics-dialogue-inline-before.json)
adds 30 small chapters with nested direction isolates, superscript
and subscript, explicitly oriented text, adjacent tate-chu-yoko,
chips, swatches, references, equations, hard breaks, ruby and locale
transformations. The two hosts agree on 60 preparations, 1,232
styled positions, 323 candidate line ends and 132 segments. Eight
preparations change when removing lexical hints. Reuse the fresh
TypeScript build above and write new captures to a separate directory.

```sh
more=$(mktemp -d)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/dialogue.mjs "$more/$host" --inline
done
python3 -B rust/migration/comics/audit.py "$more" --letters \
  --before rust/migration/results/comics-dialogue-inline-before.json --output "$more/before.json"
```

The same 101-sample aggregation gives p50 preparation times of
0.010584 ms with WASM and 0.010979 ms with the addon. Break selection
with word hints takes 0.008605 and 0.009292 ms respectively.

### Emphasized line separators in explicit spans (#2603)

The original 1.149.1 run scan did not advance at a bold or italic
newline. A two-second isolated check read `Wind\n雨` and then timed out
on both hosts. There is no finite 1.149.1 preparation time for this
case. The regression test supplies adjacent bold and italic breaks
and checks both LF and U+2028, original positions and preserve mode.
A newline keeps its own marks, ends the preceding emphasis run and
starts a fresh script decision on the next line.

The separate [explicit-span reference](results/comics-dialogue-styled-before.json)
is a post-fix host capture for native migration. With a fresh
`POSTEXT_LETTER_DIST` built as above, collect only these additional
cases in a bounded process. The ordinary and `--inline` captures still
use their original inputs and proofs.

```sh
styled=$(mktemp -d)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" python3 -B -c \
    'import subprocess,sys; subprocess.run(["node", *sys.argv[1:]], check=True, timeout=60)' \
    rust/migration/comics/dialogue.mjs "$styled/$host" --styled
done
python3 -B rust/migration/comics/audit.py "$styled" --letters \
  --before rust/migration/results/comics-dialogue-styled-before.json --output "$styled/before.json"
```

Both hosts agree on 32 explicit input maps and 64 treatments with
901 UTF-16 units, 290 break candidates and 19 segmentation controls.
Median per-input p50 for preparation of both treatments on the M4
is 0.010834 ms on the WASM host and 0.010584 ms on the addon host.

### Native lettering replay (#2587, #2601, #2603)

Use the original, inline and explicit-span host captures above in
`$out`, `$more` and `$styled`. Build the `comic_dialogue` example in
release mode for the normal target and `wasm32-unknown-unknown` with
`--locked --no-default-features` as in the word benchmark. The binary
takes JSONL only for measurement. The measured operations use typed
Rust references and ordinary return values. Input decoding, Markdown
parsing, projecting a style per UTF-16 unit, serializing and asserting
the results are outside the corresponding times. The explicit input
case includes the public `append` length checks. A preparer and a
breaker are shared across utterances in each trial and discarded
between trials. Word hints are enabled in `breaks` and disabled in
`simple`. Both use the same paragraph legality rules.

```sh
(
  cd rust
  root=${CARGO_TARGET_DIR:-"$PWD/target"}
  bin="$root/release/examples/comic_dialogue"
  module="$root/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
  for dir in "$out" "$more" "$styled"
  do
    set -- --separator-fix
    suffix=
    if test "$dir" = "$more"
    then
      set --
      suffix=-inline
    elif test "$dir" = "$styled"
    then
      set --
      suffix=-styled
    fi
    for kind in segments dialogue
    do
      input="$dir/wasm/$kind-inputs.jsonl"
      env PATH="" "$bin" "--$kind" < "$input" > "$dir/$kind-direct"
      node migration/comics/wasm.mjs "$module" < "$input" > "$dir/$kind-module"
    done
    proof="migration/results/comics-dialogue$suffix-before.json"
    python3 -B migration/comics/audit.py "$dir" --letters --before "$proof" "$@" --require \
      --segments "$dir/segments-module" --dialogue "$dir/dialogue-module" --smoke
    python3 -B migration/comics/audit.py "$dir" --letters --before "$proof" "$@" --require \
      --segments "$dir/segments-direct" --dialogue "$dir/dialogue-direct" --output "$dir/summary.json"
  done
)
```

The bare module has zero imports. Only LF separates its JSONL records.
A reader that split at U+2028 truncated `letter/18` and `styled/1`
inside a string, triggering a parse error in the harness. Replaying
the unchanged records with the LF reader fixes that transport error.
The bare run is a correctness check. The two JavaScript timing
columns below run 1.x lettering with the selected paragraph engine.

Median per-chapter sample percentiles in ms for the [171 original
chapters](results/comics-dialogue.json) on the M4, five warmups then
101 samples per chapter. The two host columns show p50. Each host's
p95, p99 and the allocator deltas for each Rust operation are in the
report. [Thirty inline](results/comics-dialogue-inline.json) and
[32 explicit](results/comics-dialogue-styled.json) cases remain
separate. Requested bytes include reallocations and output ownership.

| Stage | 1.x WASM | 1.x addon | Native p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Read | 0.004875 | 0.004875 | 0.002334 | 0.002500 | 0.002625 | 33 | 8,057 |
| Prepare both treatments | 0.098416 | 0.098791 | 0.007292 | 0.007375 | 0.007875 | 64 | 16,406 |
| Breaks with hints | 0.056666 | 0.055334 | 0.006250 | 0.006875 | 0.007791 | 38 | 7,856 |
| Breaks without hints | 0.050084 | 0.049709 | 0.005333 | 0.005542 | 0.006625 | 38 | 7,856 |
| Reconstruct markup | 0.003208 | 0.003000 | 0.001583 | 0.001667 | 0.001709 | 45 | 2,700 |

The release transcript drivers were 3,226,688 native bytes and
2,981,262 WASM bytes including the parser, lexicon, JSON projection and
test transport. These figures do not represent the installed size of
a consumer, page layout latency, glyph shaping or the cost of painting.

### Original balloon geometry and numeric baseline (#2605)

Generate [the original report](results/comics-contours-before.json)
with the unbundled output and **built public package** from the
[lettering baseline](#comic-dialogue-preparation-and-word-baseline-2601-2587).
Set `POSTEXT_NATIVE_PATH` to the built addon. Time the geometric
operations in isolation using explicit ink rectangles. The emitter
covers all eight body kinds using the same preset data on both hosts.
A case retains both unrounded commands and the final two-decimal
SVG strings. Timing excludes encoding and comparison.

```sh
forms=$(mktemp -d)
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/balloons.mjs "$forms/$host"
done
python3 -B rust/migration/comics/audit.py "$forms" --contours \
  --before rust/migration/results/comics-contours-before.json --output "$forms/reference.json"
```

Both 1.x hosts agree across 108 styles in 12 locales, 96 bodies,
3,690 hull points, 5,616 core points, 768 targets, 480 emitted tails,
36 substituted spikes, 96 necks, 53 dashed outlines, 1,248 path
strings, 18,188 commands and 41,080 command points. Median per-case
p50 in ms on the M4, five warmups and 101 samples per case. Full p95
and p99 are included in the report.

| Operation | 1.x WASM | 1.x Node addon |
| --- | ---: | ---: |
| Nine presets | 0.000583 | 0.000625 |
| Body | 0.056021 | 0.054834 |
| Translation | 0.001375 | 0.001375 |
| Eight tail attempts | 0.014083 | 0.013875 |
| Neck | 0.002792 | 0.002708 |
| SVG path strings | 0.033063 | 0.032104 |

Before introducing any dependency into the engine, run the
[arithmetic comparison](results/comics-precision.json) in a temporary
Cargo package. Rust 1.99.0, Node 24.22.1 and `wasm32-unknown-unknown`
are the same as the earlier runs. Compile on the intended reference
host. Standard library deltas are platform observations. The driver
requires the four selected implementations in ADR 240 to agree across
the two Rust targets.

```sh
(
  source_dir=$PWD/rust/migration/comics
  d=$(mktemp -d)
  cd "$d"
  mkdir src
  cp "$source_dir/precision.rs" src/main.rs
  cat > Cargo.toml <<'TOML'
[package]
name = "math"
version = "0.0.0"
edition = "2024"
[features]
contours = []
[dependencies]
libm = { version = "=0.2.16", default-features = false }
TOML
  export CARGO_TARGET_DIR="$PWD/target"
  node "$source_dir/precision.mjs" prepare
  cargo build --release
  cargo build --release --locked --target wasm32-unknown-unknown
  env PATH="" target/release/math < input > output
  node "$source_dir/precision.mjs"
)
```
### Check contour math after the first shape replay (#2605)

[ADR 241](DECISIONS.md#241--preserve-side-selection-at-a-sampled-vertex-2605-2587)
records the four failing SVG paths that required a change of policy.
Run from the root with the pinned Rust compiler in the path. The earlier
command remains available to reproduce the unextended comparison.
Here the separate test crate retains `libm` as a control and imports
the implemented angle routines directly. Rust and bare WASM must agree.
Python checks every recorded difference from Node against two independent
precision settings. Neither command modifies a reference.

```sh
(
  source_dir=$PWD/rust/migration/comics
  d=$(mktemp -d)
  cd "$d"
  mkdir src
  cp "$source_dir/precision.rs" src/main.rs
  cp "$source_dir/../../crates/engine/src/comics/lettering/angle.rs" src/
  cat > Cargo.toml <<'TOML'
[package]
name = "math"
version = "0.0.0"
edition = "2024"
[features]
contours = ["dep:pxfm"]
[dependencies]
libm = { version = "=0.2.16", default-features = false }
pxfm = { version = "=0.2.2", default-features = false, optional = true }
TOML
  export CARGO_TARGET_DIR="$PWD/target"
  node "$source_dir/precision.mjs" prepare
  cargo build --release --features contours
  cargo build --release --features contours --locked --target wasm32-unknown-unknown
  env PATH="" target/release/math < input > output
  node "$source_dir/precision.mjs" --contours > report.json
  python3 -B "$source_dir/powers.py" report.json
  cat report.json
)
```
### Direct body and connector replay (#2605)

Keep `$forms` from the [original balloon baseline](#original-balloon-geometry-and-numeric-baseline-2605).
Use the same pinned compiler for native and bare module builds. The
example reads one input per line. Each invocation of the operation gets
typed data. Input decoding, constructing the list of speaker targets
and mapping the native output back to the control fields are excluded.
The `move` operation includes a clone to retain both positions.
`retained` reuses the clearance and scallop buffers. Timings for the
two original hosts include the same 1.x JS geometry on each kernel.
The import-free bare WASM run checks correctness only.

```sh
(
  cd rust
  for arch in native wasm32-unknown-unknown; do
    if [ "$arch" = native ]; then set --; else set -- --target "$arch"; fi
    cargo build --locked --release --no-default-features -p postext-engine \
      --example comic_dialogue "$@"
  done
  root=${CARGO_TARGET_DIR:-target}
  native="$root/release/examples/comic_dialogue"
  module="$root/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
  for suite in presets balloons; do
    inputs="$forms/wasm/$suite-inputs.jsonl"
    env PATH="" "$native" "--$suite" < "$inputs" > "$forms/$suite-direct"
    node migration/comics/wasm.mjs "$module" < "$inputs" > "$forms/$suite-module"
  done
  proof=migration/results/comics-contours-before.json
  python3 -B migration/comics/audit.py "$forms" --contours --before "$proof" --require \
    --presets "$forms/presets-module" --balloons "$forms/balloons-module" --smoke
  python3 -B migration/comics/audit.py "$forms" --contours --before "$proof" --require \
    --presets "$forms/presets-direct" --balloons "$forms/balloons-direct" --output "$forms/direct.json"
)
```

[First exact direct replay](results/comics-contours-first.json) on
the M4, five warmups then 101 trials. Medians of the per-case p50,
p95 and p99 in ms. Allocation calls and requested bytes refer to the
median trial in each case, then the median over cases. The native
measurement example is 3,427,712 bytes and the bare module 3,164,367
bytes, including text and dictionary support.

| Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nine styles | 0.000292 | 0.000334 | 0.000334 | 17 | 416 |
| Body, separate scratch | 0.062854 | 0.064146 | 0.067626 | 3.5 | 4,568 |
| Body, retained scratch | 0.062772 | 0.064938 | 0.066959 | 2.5 | 3,056 |
| Clone and move | 0.000167 | 0.000209 | 0.000209 | 2.5 | 3,056 |
| Eight tail proposals | 0.002376 | 0.002459 | 0.002459 | 7 | 6,560 |
| Neck | 0.000583 | 0.000605 | 0.000625 | 1 | 616 |
| Thirteen path strings | 0.008750 | 0.008875 | 0.009125 | 17.5 | 10,888 |

The first correct full search still costs more than either original
median (0.056021 and 0.054834 ms for the body). Preserve this result
as the starting point for the search optimization. The package lock
adds one direct edge to `pxfm`. Two clean builds produced the original
1,368,433-byte optimized legacy WASM module with SHA-256
`7b17c9ff55cfe48c726737b8662a9e72d844920423386ab33a7db53e06058851`.
The generated package changed only its aggregate source stamp.
### Prune balloon clearance constraints (#2605)

[Optimized replay](results/comics-contours-direct.json) with the same
inputs, original host timings, runs and procedure as the first direct
search. The two Rust targets agreed with all original numbers and strings.
The table reports microseconds, taking the median of each percentile
over the twelve cases for that kind. Timings use a fresh builder per
call. The final two columns show median allocation requests and requested
bytes after reusing only the builder's scratch space.

| Body | 1.x WASM p50 | 1.x addon p50 | First Rust p50 | Rust p50 | Rust p95 | Rust p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Oval | 100.104 | 98.458 | 132.772 | 4.146 | 4.229 | 4.271 | 2 | 5,296 |
| Rectangle | 0.583 | 0.562 | 0.042 | 0.042 | 0.042 | 0.063 | 2 | 344 |
| Rounded | 0.562 | 0.542 | 0.042 | 0.042 | 0.083 | 0.084 | 2 | 624 |
| Unpainted | 0.417 | 0.438 | 0.041 | 0.041 | 0.042 | 0.042 | 1 | 64 |
| Cloud | 102.896 | 101.938 | 135.729 | 4.188 | 4.229 | 4.708 | 3 | 2,924 |
| Burst | 126.688 | 125.708 | 165.229 | 5.229 | 5.313 | 6.396 | 3 | 3,464 |
| Wavy | 109.688 | 108.604 | 136.438 | 5.729 | 5.792 | 5.813 | 3 | 10,864 |
| Electric | 127.396 | 126.937 | 164.855 | 5.667 | 5.730 | 5.771 | 3 | 5,840 |

The overall per-case median for the body went from 0.062854 to
0.003022 ms. Five warmups exclude the first initialization of a bounded
set of height, direction, standard exponent and taper samples. These
tables store no user text or seeds. Project clearance samples to a
single quadrant. A point dominated along both axes cannot increase
the required width. The furthest horizontal distance is also a lower
bound on that width for every later trial. Terminate on an area tie to
retain the first winner. The unit test `pruning_preserves_the_exact_exhaustive_minimum`
compares 128 generated cases to the unpruned search over all heights.

SVG allocation is now estimated per command point. For one projection
of all 96 rows, summing per-case median requests for 1,248 strings and
their vectors gives 1,759 → 876 allocation calls and 1,441,408 → 688,204
requested bytes. The median wall time per group of thirteen strings went
from 0.008750 to 0.008459 ms. The combined dialogue probe grew by
8,288 bytes natively to 3,436,000 and by 11,788 bytes in WASM to
3,176,155. This experiment starts with measured ink and excludes
line choice, speaker placement and whole-page output.
### Dialogue line ranking and setting baseline (#2606)

Use the verified unbundled output and original addon from the
[dialogue procedure](#comic-dialogue-preparation-and-word-baseline-2601-2587).
Set `POSTEXT_LETTER_DIST` and `POSTEXT_NATIVE_PATH` as there. Use
[15 pinned fonts](comics/rank-faces.json) from the episode preset and
the bundled Open Sans files. The driver checks their SHA-256 digests
before registering face data. An unregistered font request fails the
capture. The six families are Comic Neue, Bangers, Noto Sans JP, Noto
Sans SC, Playpen Sans Arabic and Open Sans. No system font is requested.
The cases deliberately vary size, tracking, aspect, emphasis, locale,
writing mode and length. They include the 180 nonempty utterances in
the twelve translations of episode 8. Their controlled styles exercise
the line algorithm separately from project-level style resolution.

```sh
lines=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/rank.mjs "$lines/$host" --episode
done
python3 -B rust/migration/comics/audit.py "$lines" --lines \
  --before rust/migration/results/comics-lines-before.json --output "$lines/report.json"
```

Both original hosts agree on all 227 inputs, 9,037 distinct width
queries within items, 1,681 boundaries, 57 internal forced breaks,
28 vertical items, 18 horizontal RTL items, 23 rich items, 681
requests, 5,837 ranked candidates, 33,107 candidate lines and 781
word cuts. The separate setting pass compares up to three candidates
per input and records 628 alternatives, 2,066 lines, 30 readings and
2,096 ink rectangles. Check [the original per-input report](results/comics-lines-before.json)
before examining a direct result.

Five warmups then 101 trials on the same M4. Median of each input's
p50, p95 and p99 in milliseconds. Each host runs the original JS
ranking on its selected paragraph kernel. `search` starts with
measured widths and a new line cache. `aspect` and `narrow` reuse
the search and their own warm alternatives. `full` clears the
prepared object's break cache before the measurement, line ranking
and final text layout. `reuse` retains that cache and still typesets
the selected lines. Neither includes font loading or JSON encoding.

| Operation | 1.x WASM p50 / p95 / p99 | 1.x Node addon p50 / p95 / p99 |
| --- | --- | --- |
| First search | 0.061917 / 0.066875 / 0.078583 | 0.059833 / 0.065209 / 0.069375 |
| Other aspect | 0.005000 / 0.005333 / 0.005541 | 0.005083 / 0.005250 / 0.005541 |
| Narrow | 0.004459 / 0.004583 / 0.004833 | 0.004584 / 0.004792 / 0.005125 |
| Full | 0.108084 / 0.112834 / 0.123958 | 0.107375 / 0.112750 / 0.118250 |
| Reuse | 0.020458 / 0.022167 / 0.028625 | 0.020750 / 0.022458 / 0.027625 |

### Direct dialogue line selection (#2606)

Keep `$lines` from the [original line measurements](#dialogue-line-ranking-and-setting-baseline-2606).
This replay supplies the frozen widths from each prepared item through
a Rust range lookup. It includes all classification, width queries,
dynamic programming, deduplication and scoring. Constructing the lookup,
parsing JSON and projecting the result for comparison are outside the
timer. First search takes the result by value. For each of the two warm
requests the example copies the result descriptors, sharing line arrays.
Callers that borrow the returned slice can omit that copy.

```sh
(
  cd rust
  for arch in native wasm32-unknown-unknown; do
    if [ "$arch" = native ]; then set --; else set -- --target "$arch"; fi
    cargo build --locked --release --no-default-features -p postext-engine \
      --example comic_dialogue "$@"
  done
  root=${CARGO_TARGET_DIR:-target}
  inputs="$lines/wasm/ranking-inputs.jsonl"
  module="$root/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
  env PATH="" "$root/release/examples/comic_dialogue" < "$inputs" > "$lines/direct"
  node migration/comics/wasm.mjs "$module" < "$inputs" > "$lines/module"
  proof=migration/results/comics-lines-before.json
  python3 -B migration/comics/audit.py "$lines" --lines --before "$proof" \
    --ranking "$lines/module" --smoke --require
  python3 -B migration/comics/audit.py "$lines" --lines --before "$proof" \
    --ranking "$lines/direct" --require --output "$lines/search.json"
)
```

[Native replay](results/comics-ranking-direct.json) on the same M4,
five warmups then 101 trials. Medians of per-input milliseconds and
allocation counts. 227 inputs per operation. The release executable
was 3,494,880 bytes and the bare correctness module 3,239,735 bytes.
Both contain the preparation, word data and balloon example.

| Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| First search | 0.004000 | 0.004417 | 0.004542 | 27 | 4,856 |
| Other aspect | 0.000125 | 0.000166 | 0.000167 | 1 | 336 |
| Narrow | 0.000125 | 0.000125 | 0.000125 | 1 | 288 |

These timings isolate ranking. The warm values are a few clock ticks.
No conclusion about end-to-end editing latency or face measurement
follows from them.

### Registered dialogue advances (#2606)

Use the original `$lines` directory and the two example builds
from [line selection](#direct-dialogue-line-selection-2606). Run in
the repository root. Native code gets the repository directory to
load the 15 named font files. The bare module receives each descriptor
and byte buffer once. The measurement operation has no file or host
callback. The runner constructs all legal intervals again from Rust
breaks, including the total across hard breaks.

```sh
root=${CARGO_TARGET_DIR:-rust/target}
inputs="$lines/wasm/ranking-inputs.jsonl"
module="$root/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
env PATH="" "$root/release/examples/comic_dialogue" --widths "$PWD" \
  < "$inputs" > "$lines/widths-direct"
node rust/migration/comics/wasm.mjs "$module" --widths < "$inputs" > "$lines/widths-module"
proof=rust/migration/results/comics-lines-before.json
python3 -B rust/migration/comics/audit.py "$lines" --lines --before "$proof" \
  --widths "$lines/widths-module" --smoke --require
python3 -B rust/migration/comics/audit.py "$lines" --lines --before "$proof" \
  --widths "$lines/widths-direct" --require --output "$lines/widths.json"
```

The [native measurement](results/comics-widths-direct.json) includes
all requested advances of one prepared item and the returned width
vector. Font registration, preparation, boundary enumeration and
exchange are outside the timer. Five warmups and 101 repetitions per
item on the same M4. The medians of the item percentiles are
0.003167 / 0.003250 / 0.003292 ms. Median four allocation requests,
480 bytes. The release executable is 4,465,456 bytes and the bare
module 4,270,007 bytes, with font decoding and CJK composition. The
original `full` measurement also includes selection and setting.
There is no isolated reference timer for these width vectors.

### Typeset dialogue alternatives (#2606)

Run after [the measured-width check](#registered-dialogue-advances-2606)
with the same `inputs`, `lines`, `root`, `proof` and `module`. Use a
fresh directory for each capture. No binaries or project files are
needed at runtime after registering the faces.

```sh
env PATH="" "$root/release/examples/comic_dialogue" --typeset "$PWD" \
  < "$inputs" > "$lines/typeset-direct"
node rust/migration/comics/wasm.mjs "$module" --typeset < "$inputs" > "$lines/typeset-module"
python3 -B rust/migration/comics/audit.py "$lines" --lines --before "$proof" \
  --typeset "$lines/typeset-module" --smoke --require
python3 -B rust/migration/comics/audit.py "$lines" --lines --before "$proof" \
  --typeset "$lines/typeset-direct" --require --output "$lines/typeset.json"
```

The input is one prepared utterance. `full` rediscovers the breaks,
measures, ranks and sets up to three choices. `reuse` repeats the
request on an existing search, including rebuilding the resulting
blocks. The font library and word cache stay warm in both tests.
No registration, source preparation, projection, JSON, or painting
inside the timers. Five warmups and 101 samples for each of 227
utterances on the M4. Medians of the per-utterance percentiles, in ms.
Counts and bytes refer to requested allocations per operation.

| Path | Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1.x WASM | full | 0.108084 | 0.112834 | 0.123958 | — | — |
| 1.x Node | full | 0.107375 | 0.112750 | 0.118250 | — | — |
| Rust initial | full | 0.012000 | 0.012625 | 0.013458 | 89 | 17,124 |
| Rust compact | full | 0.012000 | 0.012167 | 0.012375 | 63 | 11,512 |
| 1.x WASM | reuse | 0.020458 | 0.022167 | 0.028625 | — | — |
| 1.x Node | reuse | 0.020750 | 0.022458 | 0.027625 | — | — |
| Rust initial | reuse | 0.003291 | 0.003375 | 0.003417 | 57 | 10,395 |
| Rust compact | reuse | 0.002458 | 0.002500 | 0.002500 | 29 | 4,360 |

[Initial](results/comics-typeset-direct.json) and
[compact](results/comics-typeset-compact.json) share the same 1.x
controls. In the compact run, allocate one run up front, copy
contiguous visible text directly into shared storage and classify
the spans once per measure. Keep the filtering path for isolates.
The release replay executable changed from 4,541,568 to 4,541,456
bytes and the bare module from 4,363,702 to 4,364,119. The bare module
is a correctness replay. Do not assign the native times to WASM.

### Dialogue drawing baseline (#2606)

Use the verified `$lines` directory and environment from the
[1.x line run](#dialogue-line-ranking-and-setting-baseline-2606).
Run from the repository root. The [driver](comics/glyphs.mjs) installs
the same measured faces in the same order. It feeds the original
Canvas backend the exact blocks retained for all choices. Use an
in-memory recording context with exact signed quarter turns. Capture
style and transform at each text call, including calls with no text.
The second timer also resolves the face and asks the original shaper
for the glyphs in the submitted text.

```sh
drawing=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/glyphs.mjs \
    "$drawing/$host" "$lines/$host"
done
python3 -B rust/migration/comics/audit.py "$drawing" --painting \
  --before rust/migration/results/comics-glyphs-before.json \
  --output "$drawing/report.json"
```

[Original result](results/comics-glyphs-before.json), same M4,
five warmups then 101 samples per input. The medians of the item
p50 / p95 / p99 in ms are 0.004292 / 0.004667 / 0.004917 (WASM)
and 0.004292 / 0.004792 / 0.004958 (Node) to record the commands.
Including the shape probes, 0.027042 / 0.029041 / 0.031584 (WASM)
and 0.022417 / 0.023709 / 0.026417 (Node). These timings include
the recorder and JS objects. They exclude the input block layout,
JSON, outline extraction, browser fallback and rasterization.

Both hosts agree on 658 blocks and 3,296 calls, including two empty,
166 RTL, 476 tracked, 114 turned and six scaled. Of 18,559 glyphs,
237 have nonzero OpenType positioning offsets. There are 342 missing
glyph occurrences in 22 synthetic Japanese and Chinese cases using
episode subsets. No glyph is missing in the 180 actual translated
utterances. The checker verifies the previous block digests and fails
if a missing glyph appears in the translated episode. See [ADR 243](DECISIONS.md#243--preserve-the-drawing-request-and-its-source-when-shaping-lettering-2606-2587).

### Native lettering draw replay (#2606)

Use the verified `$drawing` folder from the
[original request probes](#dialogue-drawing-baseline-2606) and
the two [dialogue builds](#direct-dialogue-line-selection-2606).
First check the `$lines` inputs against `comics-lines-before.json`.
The direct examples take those original utterances and settings.
Each sets the requested alternatives directly from the face files
before measuring paint. No 1.x blocks, choices, widths or commands
are supplied to the engine.

```sh
root=${CARGO_TARGET_DIR:-rust/target}
inputs="$lines/wasm/ranking-inputs.jsonl"
module="$root/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
env PATH="" "$root/release/examples/comic_dialogue" --glyphs "$PWD" \
  < "$inputs" > "$drawing/native-run"
node rust/migration/comics/wasm.mjs "$module" --glyphs < "$inputs" > "$drawing/module-run"
proof=rust/migration/results/comics-glyphs-before.json
python3 -B rust/migration/comics/audit.py "$drawing" --painting --before "$proof" \
  --glyphs "$drawing/module-run" --smoke --require
python3 -B rust/migration/comics/audit.py "$drawing" --painting --before "$proof" \
  --glyphs "$drawing/native-run" --require --output "$drawing/direct.json"
for run in native-run module-run; do
  node rust/migration/comics/positions.mjs "$lines" "$drawing" "$drawing/$run"
done
```

[Native replay](results/comics-glyphs-direct.json) on the same M4,
five warmups then 101 calls per utterance. Median p50 / p95 / p99
across the 227 inputs is 0.013875 / 0.014042 / 0.015458 ms. Median
seven allocation requests totalling 10,824 bytes. This includes
all selected choices, script maps, real ink bounds and placed glyphs.
It excludes line setting, the observation callback used for projection,
exchange and outline extraction. Compare the 1.x `shaped` path only
as a reference for the work of producing the requests and resolving
their glyphs. It includes a JS recorder and omits the native ink
and original-source data. The release executable is 4,699,520 bytes
and the import-free WASM replay 4,527,587 bytes. The latter was
checked for correctness without a wall-time claim.

### Panel placement probes (#2607)

Use the build and environment from the
[dialogue baseline](#dialogue-line-ranking-and-setting-baseline-2606)
with Node 24.22.1 and the same machine. The test only loads the
repository's own compiled modules. [The observer](comics/observe-placement.mjs)
intercepts one known local file in memory and checks the expected
call sites before measuring. It unregisters the hook before running
layout. It compares the result before and after recording the
intermediate geometry on each original host. Never run this fixture
loader on downloaded code. Use the original 15 SHA-256 verified
faces plus [six additional files](comics/panel-faces.json) for the
actual episode styles. An unmeasured face fails the run.

```sh
probes=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/placement.mjs \
    "$probes/$host" --probes
done
python3 -B rust/migration/comics/audit.py "$probes" --probes \
  --before rust/migration/results/comics-placement-before.json \
  --output "$probes/report.json"
```

There are 132 populated panel inputs from the twelve translations
and [20 focused controls](comics/placement-cases.mjs), including an
empty result, a hand-set point equal to the speaker's head, a borrowed
head, a pinned balloon, contacts, occlusion, turns, skew, multilingual
lettering, strict placement and deferred shapes. The input to these
probes includes the original shape alternatives. The observer retains
the original count before extension and the anchor identity. The
driver checks that a replay from these values recovers the original
decisions. Fonts, panel parsing, shaping and input reconstruction
are outside these three timers.

[Baseline](results/comics-placement-before.json). Median per-panel
percentiles in ms, five warmups then 101 samples. Scene construction
includes clipping and soft-zone contacts. Origin enumeration uses
a new unit identity so the original WeakMap cannot answer a previous
call. Scores use the winning placement and three probes per variant
(first, middle and last at successively less restrictive levels).
Named terms are collected for all probes. Exact edge position checks
are outside the timers.

| Stage | Host | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: |
| Scene | WASM | 0.001292 | 0.0014165 | 0.001625 |
| Scene | Node | 0.0012295 | 0.001334 | 0.001583 |
| Origins | WASM | 0.024500 | 0.0265415 | 0.032083 |
| Origins | Node | 0.0248125 | 0.026021 | 0.030604 |
| Scores | WASM | 0.0667285 | 0.0718545 | 0.083250 |
| Scores | Node | 0.0669995 | 0.071146 | 0.076125 |

The two original hosts agree on 205 placement units with 764
alternatives, 68 deferred alternatives, 45,408 interior samples,
62,578 origins, 9,168 edge anchors, 2,497 evaluations, 17,525 named
terms and 36 overflow diagnostics. See [ADR 244](DECISIONS.md#244--keep-the-panel-shape-choices-and-search-separate-2607-2587).
### Native panel geometry and origins (#2607)

Run from the root with `probes` from the preceding section. The
comparator verifies both original transcripts against the same
frozen pre-port digests before selecting the scene, all origins and
each edge probe.

```sh
(cd rust && for arch in native wasm32-unknown-unknown; do
  if test "$arch" = native; then set --; else set -- --target "$arch"; fi
  cargo build --locked --release --no-default-features -p postext-engine \
    --example comic_dialogue "$@"
done)
dir=${CARGO_TARGET_DIR:-rust/target}
env PATH="" "$dir/release/examples/comic_dialogue" --origins \
  < "$probes/wasm/placement-inputs.jsonl" > "$probes/direct.jsonl"
node rust/migration/comics/wasm.mjs \
  "$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" \
  < "$probes/wasm/placement-inputs.jsonl" > "$probes/bare.jsonl"
for host in direct bare; do
  set -- --smoke
  if test "$host" = direct; then set -- --output "$probes/origins.json"; fi
  python3 -B rust/migration/comics/audit.py "$probes" --probes \
    --before rust/migration/results/comics-placement-before.json \
    --origins "$probes/$host.jsonl" --require "$@"
done
```

[Native measurements](results/comics-origins-direct.json). Same M4,
one unrelated single-threaded original panel run in progress, five
warmups and 101 samples per panel. Median per-panel percentiles
in ms. Counts include the returned origin vectors and exclude the
reused scratch buffer's initial growth. Scene construction borrows
the input panel. Both operations exclude interchange, fixed-edge
probes and font work.

| Stage | p50 | p95 | p99 | Median requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scene | 0.000208 | 0.000250 | 0.000250 | 6 | 241 |
| Origins | 0.0049795 | 0.005042 | 0.005125 | 6 | 5,720 |

The combined dialogue fixture executables are 4,779,136 bytes
native and 4,591,077 bytes bare WASM. These include previous
probes and the test exchange code. The bare check has no imports
and contributes correctness evidence only.
### Native scoring against an existing layout (#2607)

Use the build, `probes` and `dir` from the native panel geometry
check. [The isolated scorer](comics/score-inputs.py) adds only the
original winners' pose data to each input. A native candidate list
supplies the other probes. The full search must consume the original
inputs without any winners.

```sh
python3 -B rust/migration/comics/score-inputs.py "$probes/wasm" \
  > "$probes/scoring-inputs.jsonl"
env PATH="" "$dir/release/examples/comic_dialogue" --scoring \
  < "$probes/scoring-inputs.jsonl" > "$probes/scores-direct.jsonl"
node rust/migration/comics/wasm.mjs \
  "$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" \
  < "$probes/scoring-inputs.jsonl" > "$probes/scores-bare.jsonl"
for host in direct bare; do
  set -- --smoke
  if test "$host" = direct; then set -- --output "$probes/scores.json"; fi
  python3 -B rust/migration/comics/audit.py "$probes" --probes \
    --before rust/migration/results/comics-placement-before.json \
    --scoring "$probes/scores-$host.jsonl" --require "$@"
done
```

[Native measurements](results/comics-scoring-direct.json) use the
same M4 during the single-threaded original panel run. Median of
per-panel p50, p95 and p99 for 101 timed batches after five warmups
is 0.0108545, 0.0113955 and 0.011625 ms. One batch includes the
chosen position and three free positions per alternative, using the
same other placements for all four kinds of check. The timer includes
index validation, scoring and returning all the breakdowns. It excludes
preparing shapes and origins, creating the contest and serializing
results. Median three allocation requests for 8,960 bytes for the
result batch. The direct evaluator walks translated segments and
samples in place. The earlier host medians were 0.0667285 ms with
WASM and 0.0669995 ms with the Node addon. The 1.x placement code
runs in JavaScript in both hosts.
### Crossing repair baseline (#2607)

The original engine can reroute an existing set of balloons separately
from page placement. [These controls](comics/crossings.mjs) reproduce
the original `polish.test.ts` pair, reverse the supplied order, and
exercise already settled tails, a pin, a caption, a shared target,
unequal shapes, groups of three and four, and both reading directions.
The original host prepares the bodies. The timer wraps only
`uncrossTails`, including scene construction. The original implementation
can reuse unit-identity caches across repetitions. Only the first call
sees a cold cache.

Use the same compiled source and environment as the panel probes.
The driver imports the original placement function directly.

```sh
routed=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/crossings.mjs \
    "$routed/$host"
done
python3 -B rust/migration/comics/audit.py "$routed" --routing \
  --before rust/migration/results/comics-crossings-before.json \
  --output "$routed/report.json"
```

[Original 1.x controls](results/comics-crossings-before.json). Of
42 positions across 18 panels, 24 change in ten panels. Preserve
the order of the input even when it differs from reading order.
Rerouting the repaired first pair is idempotent. Median per-panel
percentiles for 101 measured runs after five warmups on the M4
during another single-threaded original panel run, in ms.

| Host | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| WASM | 5.5001875 | 5.620604 | 6.032417 |
| Node | 5.517521 | 5.739500 | 6.3167085 |
### Native position search and repairs (#2607)

Use the dialogue build, environment, `routed` and `dir` from above.
Use a fresh output directory for each host. The original host run
captures two stages. The first takes previously measured alternatives
and performs the search and any retries. The second runs the complete
panel from text. The following comparison reads only the first stage.
The first-stage inputs equal those of the earlier independent probe.
The original winners, retries and diagnostics agree with that capture.
Only the unit data and counts of primary variants go to the solver.

```sh
solved=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/placement.mjs \
    "$solved/$host" --solved
done
for name in crossings solve; do
  path=$solved
  set -- --solved --stage solve
  if test "$name" = crossings; then path=$routed; set -- --routing; fi
  input="$path/wasm/$name-inputs.jsonl"
  env PATH="" "$dir/release/examples/comic_dialogue" "--$name" \
    < "$input" > "$path/$name-direct.jsonl"
  node rust/migration/comics/wasm.mjs \
    "$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" "--$name" \
    < "$input" > "$path/$name-bare.jsonl"
  for host in direct bare; do
    if test "$host" = direct; then
      extra="--output=$path/$name-report.json"
    else
      extra=--smoke
    fi
    python3 -B rust/migration/comics/audit.py "$path" "$@" \
      --before "rust/migration/results/comics-$name-before.json" \
      "--$name" "$path/$name-$host.jsonl" --require "$extra"
  done
done
```

[Original 1.x search](results/comics-solve-before.json) and
[first native search](results/comics-solve-direct.json) on the same
M4. Separate single-threaded jobs and compilation overlap some of
these runs. The JavaScript timer includes restoring the anchor links
and primary array slices. The native timer includes the scene,
validation, search scratch space and typed result. Exclude font work,
JSON and final drawing in both cases. Both measurements use five
warmups and 101 timed repeats per scene. Bare WASM checks exact
results only. The combined fixture is 4,909,136 bytes native and
4,709,415 bytes WASM. See also the separate
[direct crossing repair](results/comics-crossings-direct.json).

| Operation | Host | Median p50 ms | Median p95 ms | Median p99 ms | Requests | Requested bytes |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Search | 1.x WASM | 9.255729 | 9.701500 | 9.9670625 | | |
| Search | 1.x Node | 9.3927705 | 9.9842705 | 10.9323545 | | |
| Search | Rust | 1.7244585 | 1.783625 | 1.810229 | 35 | 32,509 |
| Uncross | Rust | 2.1467085 | 2.2271875 | 2.256354 | 33 | 43,476 |

The three percentiles summarize repeatability of a typical panel.
The spread between panels is much wider. The slowest native
medians were 177.567625 ms on `control/foreign` (1.x 598.712 and
614.137917 ms), and 115.361500 ms on `episode/ja/1/0` (1.x
336.103292 and 335.965375 ms). The latter is a production episode
fixture. These times motivate separate checks for repeated
evaluations and work on nearly constrained scenes.
### Sharing height trials within the search (#2607)

Repeat the preceding search and crossing recipe with the same
inputs and the later binary. The [search results](results/comics-solve-shared.json)
and [repairs](results/comics-crossings-shared.json) retain exact
agreement on both Rust targets. The M4 still had another original
panel run in progress. Median per-panel p50, p95 and p99 in ms.

| Stage | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Search | 0.5446045 | 0.5629995 | 0.6074585 | 38 | 34,265.5 |
| Repair | 1.9823755 | 2.3242085 | 2.443417 | 42 | 45,616 |

The same art, border and interaction costs feed three separately
rounded endings for the three height biases. A job retains at most
256 ordered candidate scan results for layouts with at most 16 units.
A hit requires the same unit, exact variant range, level and ordered
other poses. No cache entry crosses a panel job. Keep the comparison
threshold across each complete range. Independent per-variant minima
can change the winner when costs differ by less than the tolerance.
The repair-only branch pays for the same bookkeeping. Its p95
increased and its memory use rose. The slowest search medians fell
to 55.009875 ms and 37.822 ms. Neither meets the 16 ms hypothesis.
The native and WASM probes were 4,909,424 and 4,715,193 bytes.

### Full panel baseline from registered fonts (#2607)

Use the `solved` directory from the position search. The
[pre-port hosts](results/comics-panels-before.json) agree for all
152 calls, including the empty result. Start with a panel, the
resolved item styles, text, source ranges, speaker information and
policy. The 21 font files must already be registered. Do not supply
measured unit geometry or expected placements.

```sh
python3 -B rust/migration/comics/audit.py "$solved" --solved --stage lettered \
  --before rust/migration/results/comics-panels-before.json \
  --output "$solved/panels-report.json"
```

The original fresh call clears the panel cache for each repetition.
Font and text measurement caches survive. The next call is an exact
panel cache hit and includes restoring source positions and cloning
the public result. Five warmups, 101 samples, M4, Node 24.22.1.
Other single-threaded test work and builds overlapped parts of the
run. Median of per-panel percentiles in ms.

| 1.x host | Call | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: |
| WASM | Fresh | 11.7130625 | 12.2100415 | 14.784938 |
| Node | Fresh | 11.1728125 | 11.8402915 | 12.4962915 |
| WASM | Cached | 0.0172715 | 0.017875 | 0.019667 |
| Node | Cached | 0.0175625 | 0.0178745 | 0.019812 |

The 222 source items yield 221 output items in 205 groups with
142 tails, 172 shapes, 570 text lines, 5,753 mapped units and 36
diagnostics. These controls cover panel lettering. Project-level
style resolution and painting the panel on a finished page need
further comparisons.
### Pruning the remaining candidate comparisons (#2607)

Run the same [solver recipe](#native-position-search-and-repairs-2607).
After checking art and panel edges, every remaining pair or tail
penalty is nonnegative. Include the potentially negative final height
and leading-edge adjustments in order when testing a lower bound.
Skip the later tests only if **every** bias is already unable to
improve its current winner. Retain all avoid reasons for deciding
whether to open the next level. Standalone scores and final layout
checks still execute all terms.

[Search](results/comics-solve-pruned.json) and
[repair](results/comics-crossings-pruned.json) on the same machine
with overlapping test and build jobs. Median per-panel percentiles
in ms. The two test executables are 4,909,424 and 4,716,418 bytes.
Both targets retain the 152 original choices and 18 routing cases.

| Stage | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Search | 0.474813 | 0.485250 | 0.4964165 | 38 | 34,265.5 |
| Repair | 1.6435625 | 1.6877295 | 1.720646 | 42 | 45,616 |

Two cases still exceeded a 16 ms median. The foreign-art control
took 35.963417 ms and the first speech panel of the second Japanese
page took 24.3186 ms. These are isolated solver times. No complete
page latency follows from the per-panel medians.

### Direct panel composition and drawing (#2607)

Use the `solved` and `dir` directories above. The system, font files,
source data and repeat counts are unchanged. Start in the repository
root. The replay has a JSON-lines adapter outside the measured region.
It builds the scene and typed inputs before timing. Each fresh sample
clears the final panel cache, retains the registered fonts and
measurement worker, then returns the selected immutable result.
The next series checks exact hits. Output projection, reading the fonts
and selecting document styles occur outside both series. The 1.x
hit includes a cloned public result. A direct hit returns a shared
result, with no serialization and no reference to a temporary buffer.
A separate call verifies shared storage.

```sh
bin="$dir/release/examples/comic_dialogue"
module="$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
src=rust/migration/comics
proof=rust/migration/results
draw=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/glyphs.mjs" \
    "$draw/$host" "$solved/$host" --panels
done
for name in lettered alternatives panel-paint; do
  input="$solved/wasm/lettered-inputs.jsonl"
  set --
  if test "$name" = alternatives; then set -- --smoke; fi
  env PATH="" "$bin" "--$name" "$PWD" "$@" < "$input" > "$draw/$name-direct.jsonl"
  node "$src/wasm.mjs" "$module" "--$name" < "$input" > "$draw/$name-bare.jsonl"
done
for host in direct bare; do
  set -- --smoke
  if test "$host" = direct; then set -- --output "$draw/panels.json"; fi
  python3 -B "$src/audit.py" "$solved" --solved --stage lettered \
    --before "$proof/comics-panels-before.json" \
    --lettered "$draw/lettered-$host.jsonl" --require "$@"
  python3 -B "$src/audit.py" "$solved" --solved --stage solve \
    --before "$proof/comics-solve-before.json" \
    --alternatives "$draw/alternatives-$host.jsonl" --require --smoke
  if test "$host" = direct; then set -- --output "$draw/paint.json"; fi
  python3 -B "$src/audit.py" "$draw" --panel-paint \
    --before "$proof/comics-panel-glyphs-before.json" \
    --glyphs "$draw/panel-paint-$host.jsonl" --require "$@"
  node "$src/positions.mjs" "$solved" "$draw" "$draw/panel-paint-$host.jsonl" --panels
done
```

Median of the per-panel percentiles, in ms. Native allocation
columns give medians of the per-panel medians. A half-request
reflects an even sample of 152 panels. The first implementation
retained the original utterances only in its private cache.
The public result now owns them and the cache compares against
that copy. It also checks caller budgets and unique input IDs.

| Panel call | p50 | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| [First Rust result](results/comics-panels-direct.json) | 0.6290835 | 0.6385625 | 0.653208 | 266.5 | 125,239.5 |
| [Retained inputs](results/comics-panels-retained.json) | 0.618833 | 0.638688 | 0.646875 | 266.5 | 125,303.5 |
| Retained panel hit | 0.000125 | 0.000166 | 0.000167 | 0 | 0 |

All 15,352 retained hits used zero allocation requests. At these
durations compare timer granularity and counts before attributing
small changes to code. Of 152 fresh medians, 132 were below 4 ms,
137 below 8 ms and 150 below 16 ms. `control/foreign` reached
34.761958 ms and `episode/ja/1/0` reached 25.138667 ms. The two
runs used 5,041,968 and 5,059,168 bytes for the respective release
probes, with 4,904,304 and 4,908,407 bytes for their bare counterparts.
These are multi-mode probes with JSON adapters. The second benchmark
overlapped some test activity. Keep the 64-byte increase and both
long cases visible. This does not measure document editing latency.

The [selected-block probe](results/comics-panel-glyphs-before.json)
starts from 1.x text blocks, captures `fillText` operations and
requests raw glyphs for each submitted string. The [native
job](results/comics-panel-glyphs-direct.json) starts after panel
selection and materializes drawing commands and positioned glyphs.
It used a median of 3.5 requests and 4,296 bytes. The sample
overlapped the module build. The callback projection for checking
raw glyphs is outside the measurement.

| Drawing operation | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| 1.x JS + WASM requests | 0.0112915 | 0.012000 | 0.0137705 |
| 1.x JS + Node addon requests | 0.0089375 | 0.009750 | 0.011625 |
| Rust positioned commands | 0.005521 | 0.005729 | 0.005979 |

The release probes with this mode were 5,060,400 and 4,873,133 bytes.
The bare module is checked for results and zero imports. No WASM
time or browser rasterization time is inferred from this run.

### Project lettering and complete sheet baseline (#2608)

[ADR 247](DECISIONS.md#247--resolve-project-lettering-once-per-effective-page-density-2608-2587)
separates document styles from standalone preset lettering. Use
the 1.x build with the same `POSTEXT_NATIVE_PATH` and unbundled
`POSTEXT_LETTER_DIST` as the [placement probes](#panel-placement-probes-2607).
Run from the root with Node 24.22.1. Capture the [style
reference](results/comics-catalogue-before.json) once in a new directory.

```sh
src=rust/migration/comics
proof=rust/migration/results
catalogue=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/catalogue.mjs" "$catalogue/$host"
done
python3 -B "$src/audit.py" "$catalogue" --catalogues \
  --before "$proof/comics-catalogue-before.json" --output "$catalogue/report.json"
```

There are 151 existing project and control inputs plus 85 variations
across 17 locales. Median of per-catalogue percentiles in ms, after
five warmups and 101 samples on M4. The first call resolves the 1.x
comic defaults, including frame and panel settings. The second call
also converts every balloon style into a pixel style and applies
five test overrides per cast identity. Style resolution happens in
JS on both original hosts. The run overlapped two sheet measurements.

| 1.x host | Operation | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: |
| WASM | Defaults | 0.003834 | 0.004958 | 0.006750 |
| Native addon | Defaults | 0.003708 | 0.004083 | 0.0046875 |
| WASM | All styles and choices | 0.0388335 | 0.046917 | 0.0579165 |
| Native addon | All styles and choices | 0.036229 | 0.039250 | 0.0576255 |

For the illustrated sheets use the [pinned
files](comics/sheet-faces.json) obtained through the
[Google Fonts CSS API](https://developers.google.com/fonts/docs/css2).
These 29 faces total 52,951,104 bytes for 16 families. Keep them
outside the checkout. Only the test loader needs network access
to populate an empty directory. It verifies all downloaded bytes
before writing. The second command reads an existing directory
without network access.

```sh
export POSTEXT_SHEET_FONTS=$(mktemp -d)
node "$src/prepare-illustrated.mjs" "$POSTEXT_SHEET_FONTS"
node "$src/prepare-illustrated.mjs" "$POSTEXT_SHEET_FONTS" --verify-only
broad=$(mktemp -d)
books=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/illustrated.mjs" "$broad/$host" --illustrated --smoke
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/illustrated.mjs" "$books/$host" --illustrated
done
python3 -B "$src/audit.py" "$broad" --books --smoke
python3 -B "$src/audit.py" "$books" --books --output "$books/report.json"
```

The broad pass covers every page and strip at both frame sizes.
The timed subset takes the first script from each English recipe and
each episode translation at the first size. Load the fonts, resolve the
host configuration, parse the entire source and prepare the resource
map before measuring. Each fresh sample clears the panel cache.
Both include physical frame construction, panel resolution, placement,
selected block generation and any spread projection. Capture the
effective inputs separately, outside the two timing series.

### Direct project lettering (#2608)

With `catalogue` from the preceding section, build `comic_dialogue`
without default features as above for both release targets.
Set `dir` to the Cargo target directory.

```sh
bin="$dir/release/examples/comic_dialogue"
module="$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
input="$catalogue/wasm/catalogue-inputs.jsonl"
env PATH="" "$bin" --catalogue < "$input" > "$catalogue/direct.jsonl"
node "$src/wasm.mjs" "$module" < "$input" > "$catalogue/bare.jsonl"
for host in direct bare; do
  set -- --smoke
  if test "$host" = direct; then set -- --output "$catalogue/direct.json"; fi
  python3 -B "$src/audit.py" "$catalogue" --catalogues \
    --before "$proof/comics-catalogue-before.json" \
    --catalogue "$catalogue/$host.jsonl" --require "$@"
done
```

[Direct results](results/comics-catalogue-direct.json), M4, milliseconds,
median of per-configuration percentiles over 101 samples. The full
operation creates all resolved styles and returns five choices per
unique cast member, including the case of an empty cast. Requests
and bytes apply to the native operation with the input already in
memory. The 1.x WASM row measures the JS host. The bare module is checked separately for correctness.

| Operation | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.x + WASM full | 0.0388335 | 0.046917 | 0.0579165 | — | — |
| 1.x + Node addon full | 0.036229 | 0.03925 | 0.0576255 | — | — |
| Direct full | 0.004250 | 0.004396 | 0.0044375 | 72 | 19291.5 |
| Direct catalogue alone | 0.003750 | 0.003875 | 0.0039795 | 66 | 15051.5 |

The partial `default` timer has different boundaries. JS resolves
project defaults including panel configuration. Rust builds a typed
catalogue at one density, with the panel configuration resolved by
`FrameLayout` separately. The test executables including all earlier
dialogue probes occupy 5,136,848 bytes native and 4,989,947 bytes
bare WebAssembly.

### Fitted font size regression (#2609)

Use the [sheet setup](#project-lettering-and-complete-sheet-baseline-2608)
and a `POSTEXT_LETTER_DIST` compiled from d3a783b94. The fixtures
use the same 29 files. The original smoke run on each host writes the
whole trace before its final missing-font assertion. A failure at that
assertion is expected with this old build. The check below independently
verifies the input and full original shape, warning and solver-request
digest. Set `broad` to that run's parent directory.

```sh
legacy=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/font-precision.mjs" \
    "$legacy/$host" --illustrated --legacy
done
python3 -B "$src/font-precision.py" "$legacy" "$broad/wasm" \
  --before "$proof/comics-precision-before.json"
```

The [before report](results/comics-precision-before.json) includes
twelve fractional cases, twelve integer controls, the file identities
and expected widths from the raw HarfBuzz advance and units per em.
The old hosts miss all twelve fractional cases and match all controls.
Compute the median of per-case p50, p95 and p99 for 101 width reads
after five warmups. The erroneous fallback skips shaping. Its elapsed
time cannot indicate the cost of a correct answer.

### Original styled plates before native sheet lettering (#2608)

The [timed reference](results/comics-illustrated-before.json) is
from d3a783b94's pre-fix JS sources, with the [preparation and
commands](#project-lettering-and-complete-sheet-baseline-2608)
above. Neither host reported an unmeasured face on this first-size
subset. Use `--before "$proof/comics-illustrated-before.json"` when
replaying the timed subset. The separate second-size regression
retains its own original [plate digest](results/comics-precision-before.json).

| 1.x on M4, milliseconds | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| JS + WASM fresh | 28.477230 | 29.712666 | 30.047834 |
| JS + WASM retained | 0.051855 | 0.059271 | 0.074084 |
| JS + Node addon fresh | 34.186126 | 43.417854 | 47.180709 |
| JS + Node addon retained | 0.074292 | 0.089667 | 0.121876 |

These are medians of the 24 per-script percentiles. The hosts ran
in turn, concurrently with other corpus work. Compare absolute times
with that load in mind. The run covers 25 physical sheets, 106 panels,
69 calls into the letterer, 127 balloons, 344 lines and 78 warnings.
The effective panel inputs include 118 anchors, 167 protected regions,
117 soft regions, three spine constraints, 75 neighbouring balloons,
47 tails and 231 neighbouring art regions. The replay counts
`softAvoid` by its actual field name.

### Corrected fitted CSS measurement (#2609)

Repeat the [precision setup](#fitted-font-size-regression-2609) with
a current `POSTEXT_LETTER_DIST` and the same files. Set `broad` to the
original run. Each host's folder must contain the inputs and results
from its own run of `illustrated.mjs`.

```sh
fixed=$(mktemp -d)
sheets=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/font-precision.mjs" \
    "$fixed/$host" --illustrated
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/illustrated.mjs" \
    "$sheets/$host" --illustrated --smoke
done
python3 -B "$src/font-precision.py" "$legacy" "$broad/wasm" \
  --before "$proof/comics-precision-before.json" --fixed "$fixed" --output "$fixed/report.json"
python3 -B "$src/font-layout.py" "$broad" "$sheets" \
  --before "$proof/comics-precision-before.json" --output "$sheets/delta.json"
```

[Corrected measurements](results/comics-precision-fixed.json) on M4,
101 samples and five warmups. Each read now shapes a real glyph.
The median fractional width p50/p95/p99 in milliseconds was
0.002250/0.003667/0.008750 with JS + WASM and
0.001562/0.002188/0.003583 with JS + Node. The 12 ordinary integer
controls kept their widths. Other sheet tests ran concurrently.
The 24-script timed baseline and the small 48-job replay have
identical results before and after the correction.

### Native illustrated sheets (#2608)

Use the [project setup](#project-lettering-and-complete-sheet-baseline-2608)
including the manifest and original host selections. Compile the
current unbundled output after #2609. The original timed inputs,
styles, solver requests and results on the 24 scripts are identical
on both sides of that fix. The remaining 562-view comparison uses
the [corrected second size](#corrected-fitted-css-measurement-2609).
Build `comic_dialogue` as in the direct catalogue check.

```sh
src=rust/migration/comics
proof=rust/migration/results
bin="$dir/release/examples/comic_dialogue"
module="$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
work=$(mktemp -d)
for mode in timed broad axes examples; do
  d="$work/$mode"
  mkdir "$d"
  set -- --smoke
  case "$mode" in
    timed) set -- ;;
    axes|examples) set -- --smoke "--$mode" ;;
  esac
  for host in wasm native; do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/illustrated.mjs" \
      "$d/$host" --illustrated "$@"
  done
  input="$d/wasm/illustrated-inputs.jsonl"
  env PATH="" "$bin" --illustrated "$POSTEXT_SHEET_FONTS" "$@" \
    < "$input" > "$d/direct.jsonl"
  node "$src/wasm.mjs" "$module" --illustrated < "$input" > "$d/bare.jsonl"
  if test "$mode" != broad; then
    for target in direct bare; do
      set -- --smoke
      if test "$mode" = timed; then
        if test "$target" = direct; then set -- --output "$d/result.json"; fi
        set -- "$@" --before "$proof/comics-illustrated-before.json"
      fi
      python3 -B "$src/audit.py" "$d" --books --require \
        --illustrated "$d/$target.jsonl" "$@"
    done
  fi
done
```

The strict field comparison of the broad set reports two differences.
Use the separate [power investigation](CONFORMANCE.md#complete-illustrated-sheets-2608-2587)
below to check all original and direct values including those
differences. This also fails when a difference disappears.

[Direct results](results/comics-illustrated-direct.json) against the
[original timing](results/comics-illustrated-before.json). Each target
receives the original source, configuration, file bytes and resource
descriptors. Parse, load the files, prepare typed metadata and the
style catalogue before timing. Each fresh sample lays out the physical
frame and any spread projections, fits the artwork, builds the
effective inputs and performs lettering with the final panel cache
cleared. The retained operation repeats these steps with that cache
intact. The observer, transport, compatibility projection and deep
equality assertions are outside the measured region. Rust and JS use
their own internal cache policies. The bare module is checked for
correctness. The 1.x times include JavaScript and the indicated kernel.

M4, 101 samples after five warmups. Numbers are medians of the 24
per-script statistics in milliseconds, allocation calls and requested
bytes. The runs shared the machine with other verification work.

| Job | p50 | p95 | p99 | Requests | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.x + WASM fresh | 28.477230 | 29.712666 | 30.047834 | — | — |
| 1.x + Node fresh | 34.186126 | 43.417854 | 47.180709 | — | — |
| Rust fresh | 1.689333 | 1.723667 | 1.753583 | 1024.5 | 410228.5 |
| 1.x + WASM retained | 0.051855 | 0.059271 | 0.074084 | — | — |
| 1.x + Node retained | 0.074292 | 0.089667 | 0.121876 | — | — |
| Rust retained | 0.003292 | 0.003833 | 0.004375 | 64 | 13038 |

The fully retained operation is a repeat with unchanged inputs.
Four fresh scripts exceed 16 ms at p50. The slowest are balloon
kinds at 323.570250, tebeo at 65.766667, right-to-left manga at
32.522750 and yonkoma at 22.802333. Test local edits and those long
searches separately before drawing conclusions about interactive
latency. With the earlier dialogue probes included, test executables
are 5,341,472 bytes native and 5,262,906 bytes bare WebAssembly.

### Changing one utterance (#2610)

Use the [complete sheet setup](#native-illustrated-sheets-2608).
Start from dca919c19 with the edit probes added in this section's
commit. The script chooses the first panel with the most lettering
items and inserts a single exclamation point at the end of its first
utterance, using its absolute UTF-16 source map. The original source,
settings, requests and output have to match the first 24 timed scripts.
The auditor verifies the inserted unit, the edited map and both sides
of the comparison. It rejects a no-op.

```sh
src=rust/migration/comics
work=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/illustrated.mjs" \
    "$work/$host" --illustrated --edits
done
infile="$work/wasm/illustrated-inputs.jsonl"
env PATH="" "$dir/release/examples/comic_dialogue" --illustrated "$POSTEXT_SHEET_FONTS" \
  < "$infile" > "$work/direct.jsonl"
node "$src/wasm.mjs" "$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" \
  --illustrated < "$infile" > "$work/bare.jsonl"
python3 -B "$src/audit.py" "$work" --books --require \
  --illustrated "$work/direct.jsonl" --output "$work/timed.json"
python3 -B "$src/audit.py" "$work" --books --require --smoke \
  --illustrated "$work/bare.jsonl" --before "$work/timed.json"
```

Measure the source splice and full chapter parse, composition after
a change, undo and encoding of the projected page array to JSON
separately. The native source probe includes conversion to a UTF-8
boundary, a new document and lookup of the changed fence. Both
composers start each timed edit with only the original sheet in the
panel cache. The test restores the JS map or recomposes that original
in Rust outside the interval. Each trial composes the changed script
against the original state. Undo starts from the edited sheet with
the old entries still retained. Neither edit nor undo includes source
preparation, loading resources, projection to JSON, verification or
the surrounding book. The two encoding measurements use UTF-8 bytes
in Rust and a JS string in the original. This is diagnostic work
outside the native API.

Before changing search, the native M4 run measured 101 samples after
five warmups on each of 24 scripts. Median per-script p50/p95/p99 in
ms were 1.438854/1.464521/1.560854 for the change and
0.003437/0.003521/0.004063 for undo. The edit requested 792 allocations
and 300,211.5 bytes at the median. Three p50s exceeded 16 ms, with
288.240792 for balloon kinds, 22.660250 for tebeo and 21.378000 for
right-to-left manga. Source p50 was 0.061042 ms. JSON encoding alone
cost 0.008521 ms. Verification includes both original and both Rust
targets. The [decision](DECISIONS.md#250--bound-repeated-geometry-tests-within-a-panel-search-2610)
records a separate sampling profile of the unedited page.

The [pre-optimization comparison](results/comics-edits-before.json)
includes 101 samples per script on the three measured paths. The
five warmups precede each series. The fourth implementation checks
the identical direct operations in a bare module without a timer.
All four match for each original and each edited page, including
the pre-solve requests. Use
§--before rust/migration/results/comics-edits-before.json§ in the
timed and bare checks to reject a changed source or original result.

| Host and operation | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| 1.x JS + WASM edit | 24.519708 | 25.3548335 | 26.9005835 |
| 1.x JS + Node edit | 24.430146 | 25.282292 | 27.726292 |
| 1.x JS + WASM undo | 0.048604 | 0.060458 | 0.089104 |
| 1.x JS + Node undo | 0.048646 | 0.0591665 | 0.072667 |
| Rust edit | 1.438854 | 1.464521 | 1.560854 |
| Rust undo | 0.003437 | 0.003521 | 0.004063 |

### Original book flow around comic pages (#2611)

Follow the [sheet setup](#native-illustrated-sheets-2608) through
#2609. Use the same 29 physical faces and the unbundled index for
both file measurement and the public `buildDocument` entry. Require
the engine kind to agree and fail on an unregistered face. Build the
entire book with the original Markdown, config and resource metadata.
The new [driver](comics/book.mjs) obtains the physical page stream,
dimensions, parity blanks, content rectangles, column counts, folios,
presence of running content and the original full comic VDT on each
sheet. It neither supplies a page number nor calls the sheet solver
directly. The checker verifies the fence starts against the original
UTF-16 text and checks physical sides independently of script order.

```sh
src=rust/migration/comics
work=$(mktemp -d)
for suite in flow chapters; do
  set --
  if test "$suite" = chapters; then set -- --chapters; fi
  d="$work/$suite"
  mkdir "$d"
  for host in wasm native; do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/book.mjs" \
      "$d/$host" --illustrated "$@"
  done
  python3 -B "$src/audit.py" "$d" --volumes \
    --before "$src/../results/comics-book-$suite-before.json"
done
```

At 93f5166fd the original hosts agree across the [24 focused books](results/comics-book-flow-before.json)
and [23 chapters](results/comics-book-chapters-before.json). This
includes 172 physical pages, 135 illustrated pages, 22 spread sides,
six parity blanks, 402 physical panels, 372 pictures, 267 dividers
and 373 balloons. Sixty-six comic pages have an active footer. The
five two-column body pages and the one-column illustrated pages share
the same physical folio stream. The collection includes 11 English
cookbook chapters and 12 localized editions of the episode. The
controls use a preamble, a supplementary character, consecutive
fences, explicit breaks, missing art, malformed splits, asymmetric
margins, a text insertion and both bindings.

M4, 101 samples after five warmups. Each call rebuilds a book with
the file inventory loaded and the original global lettering cache
warm. Comparison and projection are outside the interval. Report
the median of each book's percentiles in milliseconds. These costs
exclude image decoding, output, rasterization, process startup and cold
lettering. The [fresh and retained sheet data](#native-illustrated-sheets-2608)
measure the latter separately.

| Series | Host | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: |
| Focused | JS + WASM | 0.2319375 | 0.416291 | 0.7694795 |
| Focused | JS + Node | 0.2326045 | 0.382042 | 0.562021 |
| Chapters | JS + WASM | 0.597083 | 0.769792 | 1.615666 |
| Chapters | JS + Node | 0.593917 | 0.980208 | 1.753291 |

### Reuse during a search (#2610)

Replay [one utterance](#changing-one-utterance-2610) and [the full
sheet](#native-illustrated-sheets-2608) using the published before
records. Use separate output paths. The original measurements are at
f1edf787e and dca919c19, respectively. The [edited](results/comics-edits-search.json)
and [fresh](results/comics-illustrated-search.json) comparisons use
the same JS results. The table shows the median of each of the 24
scripts' percentiles after five warmups and 101 measured runs on the
M4. Other checks were running on the computer.

| Direct operation | p50 ms | p95 ms | p99 ms | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh before | 1.689333 | 1.723667 | 1.753583 | 1024.5 | 410228.5 |
| Fresh after | 1.382125 | 1.405979 | 1.493354 | 1024.5 | 410228.5 |
| Edit before | 1.438854 | 1.464521 | 1.560854 | 792 | 300211.5 |
| Edit after | 1.195375 | 1.245354 | 1.3411875 | 792 | 341612.5 |
| Undo before | 0.003437 | 0.003521 | 0.004063 | 64 | 13038 |
| Undo after | 0.0034375 | 0.003542 | 0.0045 | 64 | 13038 |

The fresh balloon-kinds p50 falls from 323.570250 to 32.320458 ms.
Tebeo takes 20.885791 ms. Other fresh p50s are below 8 ms. For a
change to a single utterance, the balloon-kinds p50 goes from
288.240792 to 22.595625 ms and p99 from 308.182334 to 30.531083 ms.
Tebeo and right-to-left manga move from 22.660250 and 21.378000 to
9.394375 and 5.446833 ms. At p99 the counts below 4/8/16 ms move
from 18/20/21 to 21/22/23. One script still exceeds the 16 ms target.
These are per-script thresholds on standalone lettering after parsing.

The additional storage is temporary. For the slowest edit the requested
bytes increase from 812,954 to 1,500,153. Across the 24 edits the sum
of per-script median allocation requests moves from 20,809 to 21,188
and requested bytes from 8,680,137 to 10,606,133. Three short process
runs per revision, using the edits input and the command below, give
median maximum resident sizes of 82,526,208 and 83,066,880 bytes.
Median Apple peak footprints were 78,807,496 and 79,446,496 bytes.
These are process figures including the test adapter, 29 fonts, JSON
and all 24 jobs. Scratch allocations expire with the panel search.
Test executables including the edit harness change from 5,399,072
to 5,399,904 bytes native and 5,303,535 to 5,317,579 bytes as a
standalone WebAssembly module.

```sh
/usr/bin/time -l env PATH="" "$dir/release/examples/comic_dialogue" \
  --illustrated "$POSTEXT_SHEET_FONTS" --smoke < "$infile" > /dev/null
```

The [geometry checks](CONFORMANCE.md#repeated-candidates-in-a-lettering-search-2610)
also cover the full comparison corpus and directed repair cases.
### Native book flow around comic pages (#2611)

Keep `work` from the [two original captures](#original-book-flow-around-comic-pages-2611).
Build the native and bare `comic_dialogue` probes as for the
[standalone sheets](#native-illustrated-sheets-2608). No WASI or
JavaScript imports are permitted in the module. Both probes receive
the same 29 font files and the original source/config/resource rows.

```sh
src=rust/migration/comics
bin="$dir/release/examples/comic_dialogue"
module="$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm"
for suite in flow chapters; do
  d="$work/$suite"
  input="$d/wasm/book-inputs.jsonl"
  /usr/bin/time -l env PATH="" "$bin" --illustrated "$POSTEXT_SHEET_FONTS" \
    < "$input" > "$d/direct.jsonl"
  node "$src/wasm.mjs" "$module" --illustrated < "$input" > "$d/bare.jsonl"
  for target in direct bare; do
    set --
    if test "$target" = bare; then set -- --smoke; fi
    python3 -B "$src/audit.py" "$d" --volumes --require "$@" \
      --before "$src/../results/comics-book-$suite-before.json" \
      --book "$d/$target.jsonl"
  done
done
```

M4, first of three consecutive invocations, 101 samples per book
after warmup. The figures are the medians of the per-book percentiles.
The [controls](results/comics-book-flow-direct.json) and
[chapters](results/comics-book-chapters-direct.json) match in all
three runs and in the untimed bare module. Requested storage counts
allocations and reallocation requests during the Rust call. File
loading, adapter projection and rasterization are outside the call.

| Series | Direct Rust p50 ms | p95 | p99 | Requests | Requested bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 24 focused | 0.0276255 | 0.028750 | 0.0299795 | 477 | 73,117 |
| 23 chapters | 0.249917 | 0.256291 | 0.262625 | 2,341 | 410,559 |

The two other chapter p50s were 0.247458 and 0.244458 ms. The highest
individual p99 in the first run was 1.704166 ms for the Arabic episode.
Median process peak RSS across the three runs, including the adapter,
was 79,380,480 bytes for the focused suite and 85,426,176 for chapters.
The multipurpose probe now links the book engine and weighs 10,158,064
bytes native and 10,824,342 in WASM.

Each call to `Session::compose` runs the full book parser and pagination
with a warm worker and existing resolved styles. The original host
`buildDocument` also receives its config each time and uses a warm
global panel cache. Its chapter p50s were 0.597083 and 0.593917 ms.
The native book additionally retains positioned glyphs. Account for
these differences in setup and work before comparing durations.
Measuring a change to an actual utterance is a [separate workload](#reuse-during-a-search-2610)
that misses the affected panel's cache.
### Original graphic commands for comic books (#2612)

Use the [original book inputs](#original-book-flow-around-comic-pages-2611).
For every host, pass the two input lists only. The driver rebuilds
the original book in that host. One additional script combines a
mirrored picture with an overlay, a sloping split, a seeded rough
border, a double outline and joined dialogue.

```sh
src=rust/migration/comics
d="$work/drawing"
mkdir "$d"
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/drawing.mjs" \
    "$d/$host" --illustrated "$work/flow/wasm/book-inputs.jsonl" \
    "$work/chapters/wasm/book-inputs.jsonl"
done
python3 -B "$src/audit.py" "$d" --drawings \
  --before "$src/../results/comics-drawing-before.json"
```

The [before data](results/comics-drawing-before.json) at b96b18a32
use 101 samples after five warmups. Each timing measures the two
1.x functions `comicPanelItems` and `comicLetteringItems` together
across a book's comic pages with that VDT available. The median of
the 48 p50/p95/p99 series was 0.020750/0.0319165/0.041542 ms with
WASM and 0.021062/0.027791/0.0329795 ms with the native Node addon
on the M4. These functions run in JS on both hosts. They emit crops
for the illustrated panels and carry sound-effect rotation.

The independent conformance capture uses the original Canvas painter.
It has polygon clips and also applies the lean to the lettering.
Both hosts gave identical submissions for 136 pages, 3,344 operations,
404 clips (32 rounded), 404 backgrounds, 376 image submissions (two
mirrored), 534 path strokes (four dashed), 302 path fills, 1,226 text
fills and 98 text strokes. 199 text fills have a nonidentity outer
transform. This also pins the absolute UTF-16 seed for a rough border.
The recorder observes path construction, drawing state, image handles
and text calls using the registered file faces. No browser raster
output, fallback glyph stream or image decoding is inferred.

### Native command lists for illustrated books (#2612)

Use the [original commands](#original-graphic-commands-for-comic-books-2612)
and the same native and bare example builds and fonts as in the
[book replay](#native-book-flow-around-comic-pages-2611). To check
the stored results without writing or updating a reference, run

```sh
src=rust/migration/comics
d="$work/drawing"
input="$d/wasm/drawing-inputs.jsonl"
/usr/bin/time -l env PATH="" "$bin" --drawing --illustrated "$POSTEXT_SHEET_FONTS" \
  < "$input" > "$d/direct.jsonl"
node "$src/wasm.mjs" "$module" --illustrated --drawing --bench-display \
  < "$input" > "$d/bare.jsonl"
python3 -B "$src/audit.py" "$d" --drawings --drawing "$d/direct.jsonl" \
  --drawing-peer "$d/bare.jsonl" --before rust/migration/results/comics-drawing-direct.json
```

On the M4, five warm-ups then 101 trials per book. Numbers below
are medians of the 48 per-book percentiles in milliseconds. One
operation builds lists for all illustrated pages of a book on a
retained snapshot. Image bytes, composition, rasterization, JSON,
result traversal for verification and initialization are outside
the timed region. Bare WASM includes one JS call to a fixture export
that returns the command count. It has no imports. The 1.x timing
covers its panel and lettering display items. That list omits some
effects and clipping from the more detailed original Canvas replay.
See [what the projection measures](CONFORMANCE.md#physical-paint-and-reading-order-for-comic-pages-2612).

| [Command generation](results/comics-drawing-direct.json) | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| 1.x with WASM | 0.020750 | 0.0319165 | 0.041542 |
| 1.x with Node add-on | 0.021062 | 0.027791 | 0.0329795 |
| Direct Rust | 0.0008125 | 0.0008545 | 0.0008545 |
| Bare Wasm | 0.0022915 | 0.002417 | 0.0031665 |

These tiny intervals are sensitive to timer quantization. Two more
native processes gave p50 of 0.0007915 and 0.0008125 ms. The largest
individual book p99 over all three processes was 0.014459 ms. Median
peak RSS was 95,420,416 bytes and peak footprint 88,965,600 bytes for
the entire fixture process including fonts and verification. The
first implementation stored a redundant reference in each balloon
group, moving every command on this 64-bit target from 144 to 160
bytes. Keeping the original panel and ordinal restores 144 bytes.
Storing the observed full-page command count as a reservation hint
avoids growing the buffer on repeat visits. Region requests do not
reserve a full page. Compared with the initial probe without either
change, median allocations fell from 9 requests and 34,336 requested
bytes to 3 and 12,440, with identical projected and uncut controls.
The native and bare release replay executables were 10,215,488 and
10,923,544 bytes respectively. Both include the other lettering
experiments. Neither is the distributed line-breaker module.

### Original in-flow strip books (#2613)

Use the verified `sheet-faces.json` and `POSTEXT_LETTER_DIST` setup
from the [illustrated sheet capture](#project-lettering-and-complete-sheet-baseline-2608).
The [driver](comics/strips.mjs) measures the original `buildDocument`
with the real script, prose, font files, art metadata and caption
settings. It saves the local comic with the block and its absolute
frame, slot, caption metadata, lines, adjacent body lines, float
status, column, source positions and letterbox notices. It also
checks convergence, an empty unmeasured family set and agreement with
the initial projection on repeat composition.

```sh
src=rust/migration/comics
for suite in flow newspapers; do
  d="$work/strip-$suite"
  mkdir "$d"
  mode=""
  if [ "$suite" = newspapers ]; then mode=--chapters; fi
  for host in wasm native; do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/strips.mjs" \
      "$d/$host" --illustrated $mode
  done
  python3 -B "$src/audit.py" "$d" --strips \
    --before "rust/migration/results/comics-strip-$suite-before.json"
done
```

Both 1.x hosts agree across two captures. The M4 figures below are
medians of per-book percentiles in ms, from a dedicated sequential
repeat with five warm-ups and 101 samples per input. The first run
overlapped the workspace test suite. Its controls matched the isolated
repeat and its timings are excluded.

| Original operation | JS with WASM p50 / p95 / p99 | JS with Node add-on p50 / p95 / p99 |
| --- | --- | --- |
| [42 flow controls](results/comics-strip-flow-before.json) | 0.2163545 / 0.2610415 / 0.4049795 | 0.2119585 / 0.244979 / 0.351063 |
| [10 newspaper pairs](results/comics-strip-newspapers-before.json) | 2.805687 / 3.752167 / 4.0467505 | 2.8425205 / 3.8236875 / 4.082125 |

The 42 controls include 54 pages, 47 strips, 11 floats, 15 captions,
five numbered captions, 109 panels, 12 balloons, 303 body or heading
fragments, two vertical books and one letterboxed panel. The separate
series retains both newspaper strips in source order for each of ten
locales with a controlled two-column measure, 20 sheets, 70 panels
and 140 balloons. It isolates the authored fences from the surrounding
newspaper articles. Across the two series eight strips resolve RTL.

### Native in-flow strip books (#2613)

Use both [original captures](#original-in-flow-strip-books-2613)
above. Build the `comic_dialogue` release example without default
features as for the [book drivers](comics/book.mjs). Feed its
`--illustrated` mode each unchanged script. Only the diagnostic
driver serializes the result. The public path is
[an in-process VDT query](../crates/engine/README.md#find-a-strip-in-running-text).

```sh
src=rust/migration/comics
for suite in flow newspapers; do
  d="$work/strip-$suite"
  for i in 1 2 3; do
    /usr/bin/time -l env PATH="" "$native" --illustrated "$POSTEXT_SHEET_FONTS" \
      < "$d/wasm/strip-inputs.jsonl" > "$d/direct-$i.jsonl"
    python3 -B "$src/audit.py" "$d" --strips --require --strip "$d/direct-$i.jsonl" \
      --before "rust/migration/results/comics-strip-$suite-before.json"
  done
  node "$src/wasm.mjs" "$bare" --illustrated < "$d/wasm/strip-inputs.jsonl" > "$d/bare.jsonl"
  python3 -B "$src/audit.py" "$d" --strips --smoke --require --strip "$d/bare.jsonl" \
    --before "rust/migration/results/comics-strip-$suite-before.json"
done
```

On the same M4 the first of three sequential native runs gave these
medians of per-book percentiles (ms) and per-operation medians. These
are repeat compositions of a loaded document. They include pagination
and lettering. The native session can reuse parsed blocks and warm
lettering caches. The 1.x public entry builds its document again.
These operations have different cache lifetimes. Neither describes a
cold start, keystroke or full newspaper article.

| Series | Native p50 / p95 / p99 | Allocation requests | Requested bytes | JS via WASM p50 | JS via Node add-on p50 |
| --- | --- | --- | --- | --- | --- |
| [Flow](results/comics-strip-flow-direct.json) | 0.023979 / 0.0243335 / 0.0255005 | 425 | 62,796 | 0.2163545 | 0.2119585 |
| [Newspapers](results/comics-strip-newspapers-direct.json) | 0.1091045 / 0.1118955 / 0.117708 | 1,040.5 | 188,985.5 | 2.805687 | 2.8425205 |

All three runs matched the original controls. The other native p50
pairs were 0.023958 / 0.109875 and 0.0241455 / 0.1099585 ms. The
largest individual p99 across all repeats reached 2.865958 and
0.70625 ms respectively. Median process maximum RSS was 83,329,024
and 82,264,064 bytes, with peak memory footprint of 78,168,520 and
76,497,328 bytes including all registered fonts and the test harness.
The standalone release probe weighed 10,267,040 bytes and its bare
WASM build 10,977,563 bytes. The latter checks correctness with zero
imports. The JS timing column uses the 1.x embedded kernels.

### Column capacities around strips (#2613, #2615)

A matching placement does not establish that the column containing it
has the correct area. Repeat the [strip capture](#original-in-flow-strip-books-2613)
with `--columns --boundaries` on both hosts. This runs the same 42,
10 and 102 controls, adding each column's physical frame, index, band,
spanning flag and occupied depth calculated from available height.
Pass these inputs to the two `comic_dialogue` probes as for the
[native strip run](#native-in-flow-strip-books-2613).

```sh
src=rust/migration/comics
d="$work/strip-columns"
mkdir "$d"
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/strips.mjs" "$d/$host" \
    --illustrated --columns --boundaries
done
env PATH="" "$native" --illustrated "$POSTEXT_SHEET_FONTS" \
  < "$d/wasm/strip-inputs.jsonl" > "$d/direct.jsonl"
node "$src/wasm.mjs" "$bare" --illustrated \
  < "$d/wasm/strip-inputs.jsonl" > "$d/bare.jsonl"
for probe in direct bare; do
  smoke=""
  if [ "$probe" = bare ]; then smoke=--smoke; fi
  python3 -B "$src/audit.py" "$d" --strips $smoke --strip "$d/$probe.jsonl" \
    --before rust/migration/results/comics-strip-columns-before.json
done
```

[Before adjusting the column projection](results/comics-strip-columns-before.json),
the two 1.x hosts agree, the two Rust targets agree and 96 of 154
books match across all four. There are 214 differing fields across
122 of the 362 columns on 213 pages. Every previously captured
non-column field still agrees. In `strip/here` a cap on the band
above the wide strip leaked to the band under it. A column with
504 px of text reported a depth of zero. The same probe separately
exposes a protected image whose host height grows in whole rows
([#2615](https://github.com/drnachio/postext/issues/2615)).

The M4 p50 / p95 / p99 medians in ms for 101 repeat compositions
per book were 0.113604 / 0.140896 / 0.268208 for JS via WASM,
0.1153755 / 0.13775 / 0.26225 for JS via the native add-on and
0.0243545 / 0.0246665 / 0.0263335 for native Rust, with 412.5
allocation requests and 61,811.5 bytes at the median. The timed
operation excludes the extra geometry projection in the driver.

The [first corrected run](results/comics-strip-columns-direct.json)
matches 153 of the 154 original projections, with one remaining
[protected picture](CONFORMANCE.md#column-geometry-around-atomic-strips-2613-2615).
The direct native and bare outputs agree field for field. On the
same M4 the native p50 / p95 / p99 medians in ms for three runs
of 101 repeat compositions per book were 0.024042 / 0.0245005 /
0.025937, 0.024313 / 0.0247295 / 0.027646 and 0.024334 / 0.024667 /
0.026896. The new band and spacing records add 208 requested bytes
at the median, to 62,019.5 bytes, with the same 412.5 requests.
Process maximum RSS was 86,409,216 bytes and peak memory footprint
80,019,888 bytes at the median of the three runs, including fonts
and driver. Treat the small timing movement as run variation.

The standalone driver weighed 10,284,208 bytes, the zero-import
module 11,001,282 bytes. Two clean builds of the embedded 1.x
kernel each emitted 1,368,417 bytes (567,023 deflated) with SHA-256
`22aefbfc6d1dcb2cee6470ac15600dad54c347d7f2189ad4a9bbfc1701331bec`.
The packed pagination test exercises both heading rewind paths with
and without capture. The 1.x suite passed 12,220 checks with 12
skips on each of the embedded and Node backends.

### Protected floats before growth (#2615)

[The controls](composed/float-growth.mjs) use the same pinned
[faces and book binaries](#native-book-flow-around-comic-pages-2611).
For each input, compose the original book, add nine short phrases
before the citation, and compare the retained result with a fresh
composition. Time a new native composition with an initialized
engine and, separately, replay the insertion on an existing session
after undoing it outside the timer. The 1.x `changed` timing rebuilds
the changed input. The bare module runs both states without imports. Its timer
surrounds one synchronous export, after the complete input has
been registered, including the boundary call and excluding
projection. Every iteration checks the page count. Both direct
probes also check the retained VDT and diagnostics against a fresh
composition before timing.
No line or coordinate is rounded for comparison.

```sh
src=rust/migration
d="$work/float-growth"
mkdir "$d"
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/composed/float-growth.mjs" \
    "$d/$host" --illustrated
done
env PATH="" "$native" --illustrated "$POSTEXT_SHEET_FONTS" \
  < "$d/wasm/growth-inputs.jsonl" > "$d/direct.jsonl"
node "$src/comics/wasm.mjs" "$bare" --illustrated --bench-growth \
  < "$d/wasm/growth-inputs.jsonl" > "$d/bare.jsonl"
python3 -B "$src/composed/float-growth.py" "$d" "$d/direct.jsonl" "$d/bare.jsonl" \
  --before "$src/results/composed/float-growth-before.json"
```

Add `--require` to fail on any recorded difference. The audit
always checks the equality of the two 1.x hosts, the equality of
the two direct targets, and the complete 91-input matrix. The
optional `--output` argument takes a new file, never an existing
reference. Supply `--smoke` on the two hosted runs, the native
executable and the audit, and omit `--bench-growth`, to check
geometry without reporting latency.

Repeat with a new directory and `--chapters` on both hosted calls
and on the audit. Use `float-growth-sections-before.json` as the
reference. This takes the Spanish eight-section pattern and disabled
spacing adjustments from [safeArea.test.ts](../../packages/postext/src/__tests__/pipeline/resources/safeArea.test.ts),
uses the same registered Comic Neue face as the smaller controls
and covers plain and protected images, each at the top, at the
bottom, automatic and inline. The edit inserts two sentences before
figure four. The request keeps the JS insertion point and the UTF-8
byte offset checked against each other.

[The original short controls](results/composed/float-growth-before.json)
contain 182 states on 342 pages with 184 placed pictures. The hosted
builds agree on every field. Native Rust and the direct module also
agree, but only two states match the hosts in every field. The
picture frame and fractional source each match in 102 states. In the
other 80 states the 1.x body grows by between one and sixteen
whole 24 px lines. All 386 text records still agree. There are also
caption baseline and column differences. In `multi-close/bottom`
and `multi-close/auto` before the edit both 1.x drivers report an
unsettled layout after five passes. Retain the convergence bit.

M4 medians of the per-input p50 / p95 / p99, 101 samples each, in ms

| Driver | Compose | Rebuild changed input or apply edit |
| --- | --- | --- |
| 1.x JS with WASM | 0.173416 / 0.202708 / 0.470584 | 0.263542 / 0.296542 / 0.568625 |
| 1.x JS with native add-on | 0.164875 / 0.191667 / 0.409292 | 0.255459 / 0.313959 / 2.434042 |
| Rust in process | 0.09575 / 0.098958 / 0.102958 | 0.059583 / 0.060709 / 0.065291 |
| Same direct API in bare WASM | 0.121375 / 0.128833 / 0.133083 | 0.084875 / 0.088708 / 0.092791 |

Native composition requested 205,490 bytes in 993 allocations at
the median. An edit requested 177,372 bytes in 703 allocations.
With `/usr/bin/time -l` around the complete probe, native maximum
RSS and peak memory footprint were 80,887,808 and 76,333,512 bytes.
The module runner, including Node, used 325,566,464 and 281,955,232
bytes respectively. The executable weighed 10,440,192 bytes and the
module 11,190,146 bytes. These include the diagnostic projections.

The [section series](results/composed/float-growth-sections-before.json)
adds 16 converged states, 100 pages and 128 figures. All 16 states
differ. The page assignments match on 12 and columns on eight.
For the first plain top run, zero-based pages are 0, 1, 2, 3,
3, 4, 5, 5 on both hosts and 0, 1, 1, 2, 3, 4, 4, 5 on both direct
targets. This case has no safe area. Track placement in [#2616](https://github.com/drnachio/postext/issues/2616)
independently of the height change. The 1.x protected inline
control grows figures two, four, six and eight by three lines each.
The bottom and automatic cases grow figures five and six by two
and five lines respectively.

| Section driver | Compose | Rebuild changed input or apply edit |
| --- | --- | --- |
| 1.x JS with WASM | 18.93175 / 20.1652085 / 21.2046665 | 15.986604 / 17.389333 / 17.800292 |
| 1.x JS with native add-on | 15.185417 / 17.0405835 / 20.0655625 | 12.5930625 / 14.4500005 / 16.148979 |
| Rust in process | 6.4518125 / 6.534292 / 6.6045625 | 3.6899585 / 3.744604 / 3.891792 |
| Same direct API in bare WASM | 8.5022495 / 8.6913755 / 8.801708 | 4.919437 / 4.9851875 / 5.0597295 |

The native section edit requests 4,178,811 bytes at the median.
It inserts a paragraph and can change the remaining page flow.
These numbers measure the cost before restoring placement. They
are unsuitable for claiming an equivalent faster implementation.

### Protected picture and release costs (#2615, #2616)

Same M4, binaries built with the pinned Rust compiler, fonts, inputs
and 101 samples per case as in [the baseline](#protected-floats-before-growth-2615).
The two original host measurements are unchanged. Compare the
hashes with `--before`. Include `--explain-legends` on the short run
to check the two orders of baseline addition separately. The [short
results](results/composed/float-growth-direct.json) and [eight-section
results](results/composed/float-growth-sections-direct.json) keep
the raw differences. The numbers below are medians of individual
p50 / p95 / p99 values in ms. Inputs and fonts are resident.
The edit inserts text through a retained session. The 1.x changed
book is a fresh build of the resulting Markdown.

| Workload and direct target | Compose | Edit |
| --- | --- | --- |
| 91 short, Rust | 0.095625 / 0.098417 / 0.102083 | 0.059416 / 0.060292 / 0.064875 |
| 91 short, bare WASM | 0.121708 / 0.128750 / 0.132750 | 0.085166 / 0.089166 / 0.092542 |
| Eight sections, Rust | 6.491771 / 6.632792 / 6.699167 | 3.724979 / 3.7996455 / 3.881479 |
| Eight sections, bare WASM | 8.5970205 / 8.810333 / 8.8909375 | 4.950521 / 5.067604 / 5.2254795 |

An isolated footer within a settled, uncapped column updates its own
reservation when the new edge stays clear of every line. A column with
another float, a note or an inline resize can still require trial
pagination. The placement pass searches the ordered body slices at
the first or last edge of the anchor instead of allocating two
pointers per input item on every float pass.

Short native composition requests 206,034 bytes in 993 allocations.
The edit requests 178,010 in 705, up 638 bytes and two requests from
the pre-growth result. The eight-section edit requests 4,228,679
bytes in 33,407.5 calls at the median, up 49,868 bytes. This is a
larger flow change. Its native median p99 is below 4 ms and the
module's is above it. A median of case percentiles does not bound
each case. The [independent strip run](results/comics-strip-columns-grown.json)
now agrees for every book with 0.0239375 / 0.0242705 / 0.0258545 ms,
411 requests and 62,003.5 bytes at the median. Small timing changes
relative to the old incorrect result are within ordinary run variation.

Process maximum RSS / peak memory footprint from `/usr/bin/time -l`
in bytes, with fonts and driver, were 80,936,960 / 76,300,720
for native short cases and 90,537,984 / 86,049,224 for the sections.
The bare runner with Node reached 353,288,192 / 309,611,328 and
333,594,624 / 292,752,144 respectively. The short runner RSS is
27,721,728 bytes above the earlier observation. It includes the
host heap. The driver binaries measure 10,458,560 bytes native and
11,212,483 bytes for the uncompressed module. No runtime, ABI or
codec dependency changed.

A separate [retained tail check](#running-matter-during-a-height-change-after-2584)
shares every earlier page, including 4,999 pages in the largest case.
These controls have ordinary paragraphs, with or without a running
folio. They measure a different edit from the illustrated eight-section
test. Reported values are native p50 / p95 / p99 in ms, 101 edits.

| Pages | Plain | Running folio | Requests | Requested bytes |
| --- | --- | --- | ---: | ---: |
| 100 | 0.018250 / 0.021959 / 0.026708 | 0.013208 / 0.020541 / 0.022334 | 169 | 28,591 |
| 500 | 0.012666 / 0.014791 / 0.020125 | 0.015084 / 0.021667 / 0.025458 | 187 | 25,167 |
| 1,000 | 0.013375 / 0.015917 / 0.018875 | 0.020875 / 0.026959 / 0.035333 | 194 | 28,031 |
| 5,000 | 0.020625 / 0.031500 / 0.040375 | 0.031208 / 0.039375 / 0.049250 | 212 | 32,287 |

### Mixed sheets, recovery and designed headings before native changes (#2614, #2617, #2618)

The [capture](openers/mixed.mjs) measures the original public
`buildDocument` entry with both kernel hosts. The unchanged and
changed inputs have separate full builds. The [native probe](../crates/engine/examples/support/mixed.rs)
reads typed snapshots. Before measuring, it checks that applying
a byte-indexed insertion in a retained session matches composing
the edited document from scratch, including page contents and
diagnostics. The measured transition restores the previous text
outside each sample. The [WASM driver](comics/wasm.mjs) invokes
the same Rust operations in the zero-import module and reads only
the returned page count in each timed iteration. It also checks
the entire recorded result against native through the independent
[checker](openers/mixed.py).

Use the same M4, compiler and Node 24.22.1 as the
[protected picture controls](#protected-picture-and-release-costs-2615-2616).
Five warmups and 101 samples per case. The entries below are
medians across cases of the individual p50 / p95 / p99 in ms.
Setup, file I/O, font registration, projection and result transport
stay outside timing. The direct full operation starts with a loaded
document. The JS operation starts with Markdown. Compare equivalent
operations before and after the migration on a given path.

| Input and operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Guide chapter, original | 16.434 / 19.142 / 22.763 | 15.680 / 18.970 / 20.756 | 12.907 / 13.398 / 13.971 | 17.105 / 17.799 / 17.972 |
| Guide chapter, changed | 14.732 / 17.076 / 17.718 | 13.808 / 16.538 / 17.157 | 1.383 / 1.410 / 1.479 | 1.777 / 1.814 / 1.831 |
| Headings, original | .1013 / .1261 / .1971 | .0996 / .1228 / .2306 | .0807 / .0822 / .0870 | .1038 / .1091 / .1127 |
| Headings, changed | .0994 / .1213 / .2098 | .1017 / .1262 / .2270 | .0167 / .0171 / .0181 | .0230 / .0250 / .0282 |
| Recovery, original | .1253 / .1598 / .3460 | .1237 / .1611 / .3121 | .0753 / .0780 / .0863 | .1073 / .1132 / .1201 |
| Recovery, changed | .1220 / .1568 / .3344 | .1195 / .1577 / .2947 | .0070 / .0072 / .0085 | .0096 / .0100 / .0124 |

At p50 the native guide edit requested 1,935,121 bytes in 13,308
requests. The heading and recovery edits requested 36,981 bytes
in 231 requests and 25,069 in 81 respectively. Peak process RSS
from `/usr/bin/time -l` in bytes follows in the same four-target
order. It includes the 132 fonts, harness, warmups and captures.
The WASM runners include Node.

- [Mixed](results/heading-mixed-before.json) 893,861,888 / 936,689,664 / 214,040,576 / 515,489,792.
- [Design](results/heading-design-before.json) 716,980,224 / 698,826,752 / 182,026,240 / 455,131,136.
- [Recovery](results/heading-recover-before.json) 830,210,048 / 733,298,688 / 183,009,280 / 493,420,544.

The direct probes were 10,493,328 bytes native and 11,231,993
bytes as WASM. This is the complete test executable with all
dialogue and drawing controls. An edit that omits an entire band
does less work than the original. The pre-change measurements
establish costs at the [recorded coverage](CONFORMANCE.md#ordinary-pages-and-design-reservations-before-migration-2614-2617-2618).

Use the original `ORIGINAL/{wasm,native}/inputs.ndjson` captures from
[the named-face comparison](#direct-composition-with-named-faces-2482).
Set `POSTEXT_NAMED_FONTS`, `POSTEXT_LETTER_DIST` and
`POSTEXT_NATIVE_PATH` as for the [archive survey](CONFORMANCE.md#advanced-heading-use-in-projects-2617).
From the repository root, use a fresh output directory and set
`target` to the Cargo target directory. The baseline uses the
engine from c79fd4841 with these test adapters.

```sh
out=$(mktemp -d)
target=${CARGO_TARGET_DIR:-"$PWD/rust/target"}
(
  cd rust
  cargo build --locked --release --no-default-features -p postext-engine --example comic_dialogue
  cargo build --locked --release --no-default-features -p postext-engine --example comic_dialogue --target wasm32-unknown-unknown
)
for group in mixed design recover
do
  d="$out/$group"
  mkdir "$d"
  case "$group" in mixed) opt='' ;; *) opt="--$group" ;; esac
  for host in wasm native
  do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/openers/mixed.mjs \
      "$d/$host" "$ORIGINAL/$host" --modules $opt
  done
  input="$d/wasm/mixed-inputs.jsonl"
  env PATH="" "$target/release/examples/comic_dialogue" --named "$POSTEXT_NAMED_FONTS" \
    < "$input" > "$d/rust.jsonl"
  node rust/migration/comics/wasm.mjs "$target/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" \
    --named --bench-book < "$input" > "$d/bare.jsonl"
  python3 -B rust/migration/openers/mixed.py "$d" "$d/rust.jsonl" "$d/bare.jsonl" \
    $opt --before "rust/migration/results/heading-$group-before.json"
done
```

Add `--smoke` to the host, native and checker commands and omit
`--bench-book` for a correctness replay. `--before` enforces the
frozen original input and control digests. `--check` also enforces
the recorded native digests and all per-case differences, excluding
timings. `--require` fails for any remaining raw difference.

### Cost of separating unassigned prose (#2618)

Same 56 books, M4 and unchanged hosted samples as the
[recovery baseline](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618).
[The new measurements](results/heading-recover-direct.json) include
the extra physical pages and their furniture. Medians of each
case's p50 / p95 / p99, in ms, using 101 samples after five warmups.

| Operation | Original native | Native with boundaries | Original bare WASM | Bare WASM with boundaries |
| --- | ---: | ---: | ---: | ---: |
| Full composition | .075250 / .078000 / .086333 | .086417 / .092230 / .096500 | .107292 / .113188 / .120063 | .113792 / .123458 / .130333 |
| Retained edit | .007000 / .007188 / .008480 | .007125 / .007333 / .008812 | .009605 / .010000 / .012396 | .009896 / .011312 / .014062 |

The native full operation requests 209,029.5 bytes versus 204,148.5.
For the edit the medians are 24,845.5 versus 25,069. Fractional
medians arise from the two middle cases. Process peak RSS was
183,255,040 bytes native and 491,192,320 with the Node WASM driver.
Test executables were 10,510,320 and 11,252,235 bytes. Correctness
tests were also running on the machine. Do not interpret small
timing changes here as a speedup or a stable regression budget.

Use `--recover --check rust/migration/results/heading-recover-direct.json`
with the comparator. All 112 states have the original page sequence
and columns, up from 49 and six respectively. The full comparison
moves from three to 48 exact states. The [child and diagnostic
audit](CONFORMANCE.md#recovered-prose-keeps-its-own-pages-2618)
retains the remaining strict differences and checks the origins and
source intervals independently.

### Standalone heading chapters before native placement (#2617)

Repeat [the mixed-sheet commands](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in projects`. The JS driver reads the archives
directly in this mode. The [baseline](results/heading-projects-before.json)
uses the release probe with the recovery fix at 4cc2eb03e, before
the engine placed any authored heading elements. The [71 chapters](CONFORMANCE.md#standalone-chapters-with-designed-headings-2617)
each contribute one p50 / p95 / p99 triplet per operation. Medians
across chapters are in ms, using five warmups and 101 samples.

| Operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Original | 3.884 / 7.382 / 9.275 | 2.222 / 3.282 / 4.764 | 2.191 / 5.525 / 6.608 | 2.821 / 5.098 / 5.822 |
| Changed | 3.877 / 7.369 / 8.568 | 2.180 / 3.284 / 4.543 | .270 / .756 / .973 | .336 / .371 / .435 |

Peak RSS was 1,014,415,360 / 1,109,344,256 / 208,683,008 /
480,526,336 bytes in the same order. Rust requested 2,609,929 bytes
in 10,452 calls for a full composition and 487,615 bytes in 3,102
calls for the retained edit at the median. The test applications
weighed 10,510,320 bytes native and 11,252,235 as bare WASM. The
original hosts fully rebuild the changed document. Treat these
results as costs at the measured coverage, with the missing
artwork and flow differences explicitly counted.

### Physical trims and heading claims before placement (#2620, #2617)

Run [the four paths](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in trims limits`. Neither group reads `ORIGINAL`.
The M4, five warmups and 101 samples per input are unchanged.
Both baseline probes are the release build at 4cc2eb03e used for
the [standalone chapters](#standalone-heading-chapters-before-native-placement-2617).
The table gives medians of per-case p50 / p95 / p99 in ms.
The two original hosts rebuild the changed document. The last two
columns measure its retained edit.

| Group and operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Presets, original | .0604 / .0711 / .1231 | .0600 / .0683 / .0965 | .1017 / .1082 / .1166 | .1315 / .1403 / .1495 |
| Presets, changed | .0599 / .0707 / .1015 | .0590 / .0704 / .1270 | .0186 / .0195 / .0229 | .0252 / .0272 / .0299 |
| Claims, original | .1029 / .2254 / .5152 | .1031 / .2064 / .5095 | .0851 / .2682 / .3567 | .1077 / .1838 / .4225 |
| Claims, changed | .1087 / .2602 / .5633 | .1145 / .2412 / .5591 | .0183 / .0441 / .0544 | .0241 / .0261 / .0382 |

The [preset run](results/heading-trims-before.json) used peak RSS
of 728,465,408 / 701,513,728 / 181,125,120 / 459,472,896 bytes.
The Rust edit requested 59,512 bytes in 134 calls. The
[claims run](results/heading-limits-before.json) used 711,671,808 /
678,772,736 / 181,862,400 / 477,986,816 bytes. The Rust edit
requested 36,981 bytes in 234 calls. Concurrent builds and the
small workloads make these timings particularly sensitive to noise.

### Named trims at physical placement (#2620)

Repeat [the trim baseline](#physical-trims-and-heading-claims-before-placement-2620-2617)
with `--trims --check rust/migration/results/heading-trims-preset.json`
on the checker. The [isolated result](results/heading-trims-preset.json)
uses the same host observations as the baseline. This run measures
flow with the resolved styles. Archive selection, loading and font
setup are outside those timings.

| Operation | Native p50 / p95 / p99 ms | Bare WASM p50 / p95 / p99 ms |
| --- | ---: | ---: |
| Full | .099292 / .101167 / .104167 | .128833 / .132250 / .136916 |
| Edit | .018333 / .018542 / .018833 | .025166 / .025500 / .027250 |

The median native allocation counts and volumes were unchanged at
912 requests for 218,585 bytes per composition and 134 requests
for 59,512 bytes per edit. Peak RSS was 181,682,176 / 474,267,648
bytes. The release probes were 10,510,336 / 11,258,056 bytes.
These costs are comparable with the baseline. See [the corpus
comparison](CONFORMANCE.md#preset-resolution-through-opening-and-export-2620)
for the scope of the geometry change.

### Heading labels before substitution (#2617)

Use [the four paths](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in labels`. The [capture](results/heading-labels-before.json)
uses the engine at 706616c27 and the same release probes as the
[named trim run](#named-trims-at-physical-placement-2620). Five
warmups and 101 samples per chapter. Medians of the individual
p50 / p95 / p99 in ms on M4 follow. Only the two direct targets
use retained editing.

| Operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .0895 / .2490 / .4911 | .0854 / .2871 / .4522 | .0837 / .1926 / .2406 | .1062 / .1833 / .2851 |
| Changed | .0921 / .2119 / .4873 | .0934 / .2771 / .4969 | .0172 / .0226 / .0314 | .0236 / .0284 / .0412 |

Peak RSS was 742,834,176 / 709,574,656 / 182,042,624 / 458,424,320
bytes. At p50 a direct build requested 197,840 bytes in 845 calls
and the retained edit 36,981 bytes in 231. The [missing labels](CONFORMANCE.md#placed-heading-labels-before-substitution-2617)
make this an incomplete editorial workload.

### Physical column debits (#2621)

Rebuild the direct targets for [the mixed harness](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618).
Use `--trims --require --before rust/migration/results/heading-trims-before.json --check rust/migration/results/heading-trims-direct.json`
on its checker. Repeat [the figure controls](#protected-floats-before-growth-2615)
with `--chapters` and `--require` on the checker and the original
`float-growth-sections-before.json` as the reference. Reuse the
same font files. See [the trim run](results/heading-trims-direct.json)
and [the section run](results/composed/float-growth-sections-placed.json).

M4, five warmups, 101 samples per input. Each cell reports the
median across inputs of p50 / p95 / p99 in ms. The two 1.x paths
rebuild the changed book. The two direct paths apply an edit
to a retained session and check the result against a fresh build.

| Change | 1.x WASM | 1.x Node addon | Native Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| 75 trims | .0599 / .0707 / .1015 | .0590 / .0704 / .1270 | .0181 / .0183 / .0192 | .0247 / .0251 / .0282 |
| Eight sections | 15.987 / 17.389 / 17.800 | 12.593 / 14.450 / 16.149 | 3.707 / 3.756 / 3.784 | 4.962 / 5.030 / 5.164 |

The native section edit previously measured 3.725 / 3.800 / 3.881.
The median allocation cost grew from 33,407.5 requests and 4,228,679
bytes to 33,448.5 and 4,252,563. The bare p50 moved from 4.951
to 4.962 ms. Peak RSS of the two direct processes was 90,734,592
and 313,081,856 bytes. These small timing differences on one machine
do not establish a speedup.

To [compare the last page](results/composed/column-debits.json),
build the same release example in two clean directories, once at
`df8bca706` and once with the column changes. Set `before` and
`after` to the absolute paths of those two executables. Use
separate Cargo targets. Both editions use in-memory source and
the bundled Lora. Run these commands on macOS from the repository root.

```sh
(cd rust && cargo build --offline --locked --release --no-default-features \
  -p postext-engine --example flow_edits)
d=$(mktemp -d)
for version in before after; do
  mkdir "$d/$version"
  bin="$before"
  if [ "$version" = after ]; then bin="$after"; fi
  for pages in 100 500 1000 5000; do
    for case_name in tail-back folio-back; do
      root="$d/$version/$case_name-$pages"
      /usr/bin/time -l env PATH= "$bin" "$case_name" "$pages" 101 --require \
        > "$root.json" 2> "$root.log" || exit 1
    done
  done
done
python3 -B rust/migration/composed/column-debits.py "$d/before" "$d/after" "$d/report.json"
```

The [checker](composed/column-debits.py) reuses the work and timing
checks from the earlier series, including page reuse in both
directions and a comparison with the published work counters.
It reports initial composition, first changed page, paragraph
preview and retained edit timings, allocation calls and bytes,
and peak process RSS where available.

| Initial pages | Native final edit p50 / p95 / p99 ms | With running matter | Allocation requests | Bytes |
| ---: | ---: | ---: | ---: | ---: |
| 100 | .01608 / .01854 / .01946 | .01417 / .02079 / .02296 | 169 | 28,847 |
| 500 | .01208 / .01329 / .01421 | .01921 / .02313 / .02542 | 187 | 25,423 |
| 1,000 | .01492 / .01946 / .02392 | .02200 / .03050 / .03942 | 194 | 28,287 |
| 5,000 | .02233 / .03342 / .04158 | .03113 / .03921 / .04667 | 212 | 32,543 |

At 5,000 pages the earlier p95 was .02788 ms for plain pages
and .04550 ms with running matter. Each sample kept the same
request count and added 256 bytes to the median edit allocation.
Initial composition requested an additional 1,484,256 and 1,524,272
bytes respectively. Every edit retained 4,999 pages at that size.
The test moves a line onto a new sheet or removes that sheet.
Edits near the beginning, global totals and interactive display
latency have different costs.

### Heading text and manual breaks before placement (#2617)

Repeat [the original four builds](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in titles` at d349caafd and this commit's
[inputs](openers/cases.mjs). The [record](results/heading-titles-before.json)
covers 88 chapters on M4, five warmups then 101 measurements of each
operation. Entries give the median of chapter p50 / p95 / p99 in ms.
The two original hosts rebuild the changed input. The direct engines
reuse a session. [Missing artwork](CONFORMANCE.md#authored-text-in-heading-slots-before-placement-2617)
means the direct measurements exclude material editorial work.

| Operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .0916 / .1082 / .1747 | .0970 / .1217 / .2018 | .0824 / .0853 / .0897 | .1061 / .1079 / .1115 |
| Changed | .1082 / .1280 / .2018 | .1106 / .1459 / .2573 | .0184 / .0188 / .0194 | .0245 / .0252 / .0269 |

Peak RSS in bytes was 777,601,024 / 763,691,008 / 182,091,776 /
480,804,864. The native medians are 869.5 allocation requests and
198,932.5 bytes initially, then 241 requests and 38,066 bytes.

### Adjacent title separators before source repair (#2623)

Use [the heading comparison](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in breaks`. This [control](results/heading-breaks-before.json)
uses d349caafd and 80 short chapters, 5 warmups and 101 samples
per chapter on M4. Medians of chapter p50 / p95 / p99 are in ms.
The original hosts fully rebuild changes. Native and bare WASM
retain a session but still lack the designed headings.

| Operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .0886 / .1020 / .1784 | .0891 / .1011 / .1770 | .0848 / .0870 / .0905 | .1114 / .1140 / .1180 |
| Changed | .1012 / .1195 / .2045 | .1038 / .1179 / .1815 | .0202 / .0209 / .0218 | .0277 / .0294 / .0310 |

Peak RSS in bytes was 750,829,568 / 720,846,848 / 181,583,872 /
462,241,792. Native p50 requests and bytes were 906 and 200,823.5
initially and 269.5 and 41,462 on edit. The [source check](CONFORMANCE.md#consecutive-title-breaks-before-mapping-2623)
compares both original results to the authored boundary independently.

### Repeated separators with complete source coverage (#2623)

Repeat the [adjacent break controls](#adjacent-title-separators-before-source-repair-2623)
after the 1.x source change, with the direct probes still at d349caafd.
The [new capture](results/heading-breaks-sources.json) and
[untouched starting point](results/heading-breaks-before.json)
use the same inputs and M4. The table gives the median of chapter
p50 / p95 / p99 in ms, with 5 warmups and 101 samples. The original
hosts rebuild after a change. The direct engines still omit the
designed elements in this specific experiment.

| Operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .0878 / .1045 / .1476 | .0860 / .1019 / .1434 | .0851 / .0861 / .0899 | .1092 / .1115 / .1160 |
| Changed | .1018 / .1189 / .1735 | .1018 / .1184 / .1630 | .0200 / .0205 / .0218 | .0270 / .0282 / .0301 |

Peak RSS was 743,620,608 / 717,586,432 / 181,551,104 / 456,867,840
bytes. Native allocation counts and volumes remain unchanged.
The [companion run](results/heading-titles-sources.json) covers the
88 original title chapters. [The independent comparison](CONFORMANCE.md#the-final-letter-after-a-collapsed-break-2623)
identifies every corrected source and printing difference.

### The paragraph below a page-wide title before placement (#2625)

[Run both original hosts and both direct binaries](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in short`. The [starting point](results/heading-short-before.json)
uses the two original hosts from fb06c2f36 and d349caafd on the
direct targets. The latter still omit the designed slot. The M4
measurements use 5 warmups and 101 samples per input. Values are
medians of chapter p50 / p95 / p99 in ms. Both original hosts rebuild
the changed text. Both direct engines retain a session.

| Operation | 1.x WASM | 1.x Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .0880 / .1029 / .1960 | .0886 / .1065 / .1709 | .0824 / .0843 / .0934 | .1063 / .1204 / .1247 |
| Changed | .0933 / .1138 / .1759 | .0930 / .1083 / .1787 | .0171 / .0173 / .0176 | .0233 / .0241 / .0257 |

Peak RSS in bytes was 743,391,232 / 727,302,144 / 181,878,784 /
460,832,768. Direct native p50 requests and bytes were 865 and
198,227 on full composition, then 230.5 and 40,969 on edit.

### Placing the title and preserving its editable rows (#2617)

[Repeat the short-column replay](#short-columns-under-a-page-wide-title-before-placement-2625)
with `--check rust/migration/results/heading-short-placed.json` on
the checker. This is the intermediate point before changing how
protected lines enter a shortened column. The original measurements
come from the identical captured inputs above. The
[direct measurements](results/heading-short-placed.json) include
slot measurement, placement and the published band with its
visible lines and the ordinary heading.

| Operation | Rust p50 / p95 / p99 ms | Bare WASM p50 / p95 / p99 ms | Rust p50 allocation requests / bytes |
| --- | ---: | ---: | ---: |
| Full | .1066 / .1083 / .1132 | .1378 / .1414 / .1451 | 1,109 / 234,330 |
| Retained title edit | .0515 / .0520 / .0550 | .0678 / .0696 / .0726 | 537.5 / 107,507 |

Peak RSS was 182,091,776 and 467,861,504 bytes respectively.
The title edit costs another 307 requests and 66,538 allocated
bytes at the median relative to omitting the design. These are
small chapters with one changed heading. Production figures still
need long chapters, chapter interdependencies and visible page
delivery. The original runtime performs a full rebuild for the edit.

### The four-move limit below an opener (#2625)

Repeat [the original driver](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in short limits`. Append `--require --check
"rust/migration/results/heading-$group-direct.json"` to the Python
command. The two original runs are unchanged. The retained edit on
these M4 samples changes the title, including one case with an
explicit page break below it. Each row gives the median of the
individual p50, p95 and p99 results in ms, after five warmups
and 101 timed iterations.

| Group and operation | Native Rust | Bare WASM | Native requests / bytes at p50 |
| --- | ---: | ---: | ---: |
| [Short](results/heading-short-direct.json) full | .10679 / .10881 / .11298 | .13746 / .14196 / .14625 | 1,109 / 234,698 |
| Short edit | .05169 / .05271 / .05606 | .06804 / .06996 / .07377 | 533.5 / 107,507 |
| [Limits](results/heading-limits-direct.json) full | .11038 / .11227 / .11613 | .14519 / .14860 / .15331 | 1,137 / 241,668 |
| Limits edit | .08104 / .08179 / .08419 | .11054 / .11367 / .11644 | 839.5 / 176,332 |

Native and bare process peak RSS were 182,173,696 and 457,900,032
bytes on short, then 181,747,712 and 453,967,872 bytes on limits.
Relative to [the placed design](results/heading-short-placed.json),
median short edit requests fell by four, requested bytes stayed the
same and median edit time rose by about 0.00021 ms. These figures
do not establish a speed change. The purpose is to keep protected
lines together.

Two independent source builds of the shared JS kernel produced
the same optimized WASM SHA-256
`8e4380bebf93a0598f90ece220491c05b9f93d3ebe935af6177b1a162f6f1816`.
The module measures 1,368,456 bytes and 567,033 with raw DEFLATE
(+39 and +10 bytes). The macOS arm64 Node addon measures 2,220,544
bytes. The direct no-default-features measurement examples on this
machine are 10,632,480 and 11,410,776 bytes including their harness.

### Mid-page opening baseline (#2626)

Run the [ordinary page driver](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in middle`. Add `--check rust/migration/results/heading-middle-before.json`
to the checker to verify the initial direct state at 836274f2d.
All hosts use the 192 [examples](openers/cases.mjs), five warmups
and 101 timed iterations per operation on the M4. The table gives
the median of the individual p50 / p95 / p99 samples in ms. The
first two columns rebuild after inserting text in the title.
The last two edit the retained chapter.

| Operation | Packaged 1.x WASM | 1.x Node native | Direct Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .11652 / .13161 / .22496 | .11602 / .13121 / .25279 | .14021 / .14165 / .14708 | .18183 / .18598 / .19319 |
| Changed | .12173 / .13821 / .26865 | .12344 / .13767 / .24121 | .05673 / .05731 / .06133 | .07517 / .07792 / .08179 |

In column order, peak process RSS in bytes was 753,041,408 /
1,174,241,280 / 184,107,008 / 461,471,744. Native request counts and
bytes at p50 were 1,388.5 and 325,275 on full composition, then
648 and 122,483 on the edit. The [result](results/heading-middle-before.json)
preserves every observed difference, including subsequent flow.

### Placing the next title under the preceding columns (#2626)

Repeat [the baseline](#mid-page-opening-baseline-2626), retaining
`--before`. Use `--require --check rust/migration/results/heading-middle-direct.json`
on the checker. The [first run](results/heading-middle-direct.json)
overlapped the workspace build. It shows a much higher p99 for both
direct targets. To test repeatability, run the archived 836274f2d
binaries and the changed binaries in sequence against the same
host input. Validate each direct digest and every recorded difference
against the corresponding report. The [paired run](results/heading-middle-paired.json)
keeps the digests, RSS, allocations and latency for each binary.

| Direct execution | Full p50 / p95 / p99 ms | Edit p50 / p95 / p99 ms | Peak RSS bytes |
| --- | ---: | ---: | ---: |
| Rust first run | .14540 / .23167 / .35310 | .05954 / .07633 / .11079 | 184,188,928 |
| Bare WASM first run | .18850 / .29810 / .58398 | .07919 / .10150 / .15650 | 464,420,864 |
| Rust paired before | .14190 / .14829 / .15290 | .05785 / .06119 / .06481 | 184,107,008 |
| Rust paired after | .14317 / .14829 / .15575 | .05925 / .06250 / .06571 | 184,401,920 |
| Bare WASM paired before | .18354 / .19254 / .19948 | .07683 / .08198 / .08748 | 472,694,784 |
| Bare WASM paired after | .18481 / .19181 / .20277 | .07700 / .08148 / .08652 | 474,365,952 |

The M4 repeat has the same 76 and 384 exact states as the
original pair. Both runs of the new code use 1,390.5 native
allocation requests and 325,843 bytes for full composition and
651.5 requests and 122,871 bytes for a retained edit at the median.
That is an increase of 568 and 388 bytes respectively. The high
p99 values did not recur in the paired run. Host activity was
uncontrolled in both runs. Keep the two measurements separate.

### The paragraph or box kept below a later title (#2626)

Run the [ordinary page driver](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in keepers`. Use the source and direct control
digests in [the baseline](results/heading-keepers-before.json)
to check a repeat at 240e7b399. These M4 timings include five
warmups and 101 samples per input. The table shows medians of p50,
p95 and p99 in ms. The two original hosts rebuild the changed
chapter. Direct composition edits a retained session.

| Operation | Packaged 1.x WASM | 1.x Node native | Direct Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Full | .24850 / .73992 / 3.18973 | .21990 / .26013 / .49231 | .17060 / .17588 / .18090 | .22373 / .24904 / .28081 |
| Changed | .24835 / .78767 / 2.71319 | .21646 / .27958 / .58879 | .07456 / .07773 / .08063 | .08588 / .10221 / .10550 |

Peak RSS in bytes was 779,763,712 / 759,316,480 / 183,091,200 /
481,984,512 respectively. Native median allocation requests and
bytes were 1,625.5 and 412,426 for a full build, then 785.5 and
154,302 for an edit. The packaged WASM run overlapped a Rust
build. Do not attribute its tail latency to the host alone.

## Publishing a retained designed title (#2627, #2628)

[Before changing title ownership](results/heading-publication-before.json)
on an Apple M4 with 32 GiB, Node 24.22.1 and release Rust 1.99.
[Reproduction and limitations](CONFORMANCE.md#check-the-contents-of-a-published-title-2627-2628).
Five warmups then 101 exports per cell. Time covers publication from
the retained composition through creation of bytes. Excludes artifact
I/O, verification, WASM readback and the two reads of the allocation
counters. The counting allocator runs inside the native measurement.
The record has both spans, byte digests, median allocation requests
and bytes, and all additional Rust formats. Page-wide p50 / p95 / p99 in ms

| Output | 1.x WASM | 1.x addon | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| PDF/UA-1 and A-2u | 9.311 / 11.888 / 13.160 | 9.142 / 11.377 / 12.342 | 1.062 / 1.665 / 2.062 | 1.184 / 1.287 / 1.407 |
| PDF/UA-2 and A-4 | 9.120 / 10.582 / 11.041 | 8.829 / 9.789 / 10.921 | 1.023 / 1.039 / 1.073 | 1.147 / 1.163 / 1.182 |
| Reflow EPUB | .804 / .972 / 2.014 | .830 / .943 / 2.053 | .063 / .064 / .065 | .080 / .084 / .088 |
| Fixed EPUB | .439 / .783 / 2.149 | .421 / 1.113 / 2.292 | 1.238 / 1.277 / 1.315 | 1.714 / 1.812 / 1.852 |
| Fixed HTML | .050 / .063 / .073 | .050 / .064 / .076 | .174 / .179 / .181 | .371 / .383 / .387 |

Maximum process RSS for the four jobs was 502,005,760 / 473,858,048 /
16,564,224 / 185,794,560 bytes. JS timing includes the wrapper and
the host-specific exporter. The retained Rust snapshots omit some
published semantics in this baseline. In particular, fixed output is
slower on this fixture even before adding accessible actions. Do not
generalize throughput from these two pages. The test binary including
fixture data is 14,948,320 bytes on arm64 and 16,756,543 bytes for the
import-free module. Linear memory at the end is 10,813,440 bytes.

### Placed links and content figures (#2627)

[After restoring navigation and reading structure](results/heading-publication-direct.json)
on the same two-page input. Reference timings above are reused. The
new page-wide samples below use the same warmups and percentiles.
Maximum process RSS was 15,040,512 bytes for Rust and 186,302,464 bytes
for the Node host of bare WASM. The executable and module including
fixtures measure 14,983,264 and 16,789,745 bytes. The module ends with
10,747,904 bytes of linear memory.

| Output | Rust p50 / p95 / p99 ms | WASM p50 / p95 / p99 ms | Rust requests / bytes p50 |
| --- | ---: | ---: | ---: |
| PDF/UA-1 and A-2u | 1.062 / 1.103 / 1.164 | 1.217 / 1.294 / 1.343 | 789 / 1,815,323 |
| PDF/UA-2 and A-4 | 1.005 / 1.071 / 1.128 | 1.168 / 1.210 / 1.236 | 789 / 1,812,192 |
| Reflow EPUB | .065 / .068 / .071 | .085 / .088 / .093 | 366 / 497,022 |
| Fixed EPUB | 1.211 / 1.285 / 1.309 | 1.670 / 1.903 / 2.043 | 651 / 1,022,984 |
| Fixed HTML | .175 / .186 / .188 | .388 / .405 / .414 | 248 / 422,422 |

The UA-1 median changed by less than .001 ms while gaining 62 allocation
requests and 6,334 bytes. The fixed reading outputs remain slower than
the reference on this case. Publication timings exclude composition and
do not establish an interactive edit bound.

## Review an old designed facsimile (#2629)

[Before protection](results/heading-review-before.json) on the same
M4. One case per span, writer and edit. With fixed input bytes in memory,
time Word parse and apply to the retained original chapter, including the
review result. Verification, file I/O, fixture setup and WASM transfer
are outside the timer. Five warmups and 101 samples per case. The 1.x
Word code is JS under both kernel choices. The two Rust targets execute
the same Word reader. The old native file is identical for both spans.

| Page-wide edit | 1.x WASM | 1.x addon | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Preview mark | .358 / .407 / .419 | .344 / .402 / .439 | .131 / .135 / .137 | .228 / .240 / .250 |
| Original lead | .414 / .538 / .570 | .394 / .490 / .510 | .149 / .152 / .156 | .263 / .274 / .278 |

Cells are p50 / p95 / p99 ms. Peak process RSS for all 28 cases per host
was 137,216,000 / 130,842,624 / 4,947,968 / 113,672,192 bytes. The Rust
mark edit had median 717 allocation requests for 363,687 bytes. Binaries
including the fixture were 1,357,232 and 1,178,624 bytes. Both readers
changed the wrong source for this particular edit.
[After protection](results/heading-review-protected.json), with the
same files, controls and sample sizes

| Page-wide edit | 1.x WASM | 1.x addon | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| Preview mark | .352 / .403 / .441 | .339 / .406 / .498 | .129 / .135 / .139 | .226 / .233 / .236 |
| Original lead | .421 / .508 / .533 | .404 / .514 / .549 | .150 / .155 / .159 | .267 / .275 / .282 |

Peak RSS was 139,378,688 / 130,301,952 / 4,898,816 / 114,950,144 bytes.
The mark now costs 659 requests for 356,534 bytes in Rust. This path
stops before editing the suspect heading. The valid lead took 704
requests for 444,600 bytes. The two test executables now occupy
1,375,232 and 1,198,390 bytes. This is a safety change. These small
timing differences do not establish an improvement.
## Editable headings before field separation (#2628)

[Original measurements](results/heading-exchange-before.json) on the
reference M4, five warmups and 101 samples per file and host. Cells
show p50 / p95 / p99 ms on the page-wide input. The report also
covers column layout. The JS commands use the original writers in
both kernel modes. Native and import-free WASM call the Rust writers
directly. The two flow writers take source and configuration. IDML and
facsimile take a composed book. Time includes ZIP serialization in
memory and excludes file I/O, inspection and host transfer. See the
heading publication controls above for environment and timing scope.

| File | 1.x WASM | 1.x addon | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| IDML | 1.037 / 1.462 / 2.021 | .918 / 1.294 / 1.938 | .209 / .215 / .216 | .324 / .896 / 1.030 |
| Styled DOCX | 1.045 / 1.453 / 1.589 | .911 / 1.249 / 1.363 | .445 / .474 / .593 | .556 / 1.230 / 1.289 |
| Manuscript DOCX | .922 / 1.238 / 1.340 | .860 / 1.179 / 1.272 | .406 / .426 / .472 | .468 / .533 / .651 |
| Facsimile DOCX | .419 / .579 / .841 | .383 / .503 / .620 | .243 / .249 / .251 | .322 / .780 / .836 |

In row order Rust requested 1,375 / 5,050 / 4,948 / 1,183 allocations
for 728,986 / 1,544,379 / 1,493,085 / 1,221,884 bytes. Peak process RSS
was 274,202,624 / 249,495,552 / 16,269,312 / 183,779,328 bytes. Rust
processes also ran the nine other outputs per span. Executables include
the fixture and all writers and weigh 14,983,264 / 16,789,801 bytes.
The Rust files lack editable fields and artwork so these timings cannot
establish a speedup at parity. [Review measurements](results/heading-review-exchange-before.json)
use the reader method in #2629, with 62 available inputs per host.
## Edit a lead at the seam between two boxes (#2630)

[Original 78 inputs](results/heading-field-review-before.json) using
the same read and apply protocol as #2629. For the page-wide facsimile
prefix insertion, p50 / p95 / p99 ms were .452 / .643 / .887 in JS on
WASM, .431 / .580 / .604 in JS on the addon, .152 / .158 / .163 in
Rust and .265 / .276 / .286 in bare WASM. Rust requested 694 allocations
for 443,877 bytes. Peak RSS across all cases in the same order was
179,847,168 / 172,277,760 / 5,308,416 / 122,126,336 bytes. All four
paths changed the wrong field for this insertion.
[After field separation](results/heading-field-review-protected.json)
the same prefix edit took 1.299 / 4.050 / 5.729 in JS on WASM,
.532 / 1.500 / 2.621 in JS on the addon, .154 / .382 / .848 in
Rust and .482 / .776 / .888 in bare WASM. Rust requested 696
allocations for 444,526 bytes. Peak RSS was 160,579,584 / 161,497,088 /
5,406,720 / 122,552,320 bytes. The native and WASM probes were
1,394,864 and 1,225,109 bytes. The complete package and large book
suites were active during this run. The higher tails are recorded
without attributing them to the code change. These measurements do
not establish a latency budget for Word reviews.

### Fixed Word fields and the cost of an embedded face (#2628, #2631)

The [first separated run](results/heading-exchange-separated.json)
has the original four outputs per span. The page-wide native facsimile
now takes .291 / .631 / .726 ms for 9,521 bytes, including art. The
concurrent corpus run affects scheduling. The [extended measurement](results/heading-exchange-plates.json)
repeats all four and adds a fifth file for a separate experiment with
the actual registered regular face. It reproduces the same bytes on
the original cases. On the same M4, five warmups, 101 samples and
p50 / p95 / p99 ms, excluding initial JS face planning, file I/O and
host transfer, before adjusting the free space in a title box

| Page-wide facsimile | JS with WASM | JS with addon | Direct Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| No font payload | .511 / .813 / .971 | .394 / .533 / .781 | .265 / .274 / .279 | .343 / .491 / .886 |
| EB Garamond regular | 14.647 / 20.512 / 22.203 | 12.236 / 12.638 / 12.849 | 10.618 / 10.955 / 11.154 | 13.010 / 14.440 / 15.988 |

Rust requested 1,218 allocations and 1,269,900 bytes without the
font, 1,693 and 2,687,272 with it. The latter file occupies 191,404
bytes. Peak RSS over the full runs was 287,555,584 / 273,022,976 /
16,236,544 / 183,058,432 bytes. The two Rust probes weigh 14,984,288
and 16,798,422 bytes. The bare module ended at 10,747,904 bytes of
linear memory. Rust writes nine additional controls per span.
[Editing the first word](results/heading-field-review-plates.json)
of the embedded native lead took 2.838 / 4.267 / 4.921 ms in JS with
WASM, 2.117 / 3.700 / 3.959 with the addon, .162 / .163 / .171 in
Rust and .285 / .291 / .294 in bare WASM. The native reader requested
701 allocations and 466,170 bytes. Only the book and its actual review
are timed. No external office process or rasterization is timed.

### The free right edge of a designed Word heading (#2631)

[New first run](results/heading-exchange-fitted.json) on the same M4,
with corpus work, builds and the full package suite running. The
page-wide unembedded facsimile took .577 / 1.875 / 3.944 ms in JS
on WASM, .914 / 2.897 / 4.754 with the addon, .338 / .815 / .890 in
Rust and .331 / .963 / 1.137 in bare WASM. The embedded Rust file
took 14.275 / 24.076 / 34.071 ms. The two native cases took the same
1,218 and 1,693 allocations as before for 1,269,956 and 2,687,191
bytes. Files now weigh 9,526 and 191,387 bytes in Rust, 9,401 and
191,243 in JS. Peak RSS was 261,341,184 / 241,025,024 / 17,235,968 /
173,768,704 bytes. The native binary weighs 14,984,288 bytes and the
bare module 16,799,157. [Return measurements](results/heading-field-review-fitted.json)
retain the same 156 outcomes per host.

[A second pass](results/heading-word-width-repeat.json) ran the
original and corrected executables in sequence after the builds and
package suites completed. Two corpus jobs were active. The native
unembedded case went from .264 / .274 / .360 to .269 / .549 / .639 ms,
the embedded case from 10.876 / 11.449 / 12.711 to 11.550 / 14.459 /
15.155. Bare WASM went from .339 / .557 / .942 to .326 / .926 / 1.054
and from 12.986 / 14.971 / 17.531 to 12.812 / 13.649 / 14.080.
Reuse the `--plates` run and keep the four fixed Word rows, with
`--check` on each writer's record. Same scope, p50 / p95 / p99 and
sampling as before. The larger tails also affected unchanged formats.
These runs demonstrate the cost of the new files, with no claim of
an export speedup.

## Complete heading review corpus (#2629, #2630)

[Reproduction and scope](CONFORMANCE.md#whole-book-review-after-protecting-heading-fields-2629-2630)
and [raw report](results/heading-word-corpus-protected.json). On the
32 GiB M4, each sample times the release Rust reader opening a package
already in memory and applying its changes, once per return. Excludes
file input, JS generation, oracle creation and result verification.
The two kernel names identify the JS writers that supplied the bytes.
All six rows use the same direct Rust binary (1,378,288 bytes).
Concurrent jobs varied across runs.

| Input | Returns | Archive bytes | p50 ms | p95 ms | p99 ms | max ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Formatted, JS/WASM | 1,578 | 2,705,912,015 | 6.084 | 2454.092 | 3975.903 | 5054.288 |
| Formatted, JS/Node addon | 1,578 | 2,705,912,015 | 5.642 | 1683.082 | 2559.309 | 3045.238 |
| Formatted, historical | 1,578 | 2,705,902,383 | 6.462 | 1721.020 | 3732.662 | 4974.601 |
| Semantic, JS/WASM | 1,586 | 1,553,961,815 | 0.641 | 164.115 | 306.761 | 378.702 |
| Semantic, JS/Node addon | 1,586 | 1,553,961,815 | 0.581 | 95.042 | 201.680 | 207.643 |
| Semantic, historical | 1,586 | 1,553,966,591 | 0.602 | 94.139 | 205.264 | 230.987 |

The report selects the rounded zero-based percentile index in the
sorted population. Short recipes dominate the median. Large facsimiles
can take several seconds and require a larger resource budget. An
Alf Layla group reached 734,085,120 bytes maximum RSS. The combined
historical process took 420.29 s wall time and reached 679,772,160
bytes maximum RSS. Use retained editing tests for keystroke latency.

## Duplicate Word attributes before arbitration (#2632)

[Corpus and controls](CONFORMANCE.md#competing-word-heading-copies-2632).
Release, M4, five warm-ups, 101 samples per DOCX. Median of each input's
p50/p95/p99 in ms across 42 inputs including no-ops, local revisions and
invalid edits. This times opening and applying a review with the current
chapter ready, excluding setup and output inspection.

| Reader | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| JS with WASM | 0.335333 | 0.412417 | 0.450605 |
| JS with Node addon | 0.312646 | 0.379625 | 0.423375 |
| Native Rust | 0.123438 | 0.130021 | 0.142937 |
| Bare WASM | 0.220875 | 0.230354 | 0.253396 |

Median of native per-input medians was 726.5 allocation requests and
279,014 requested bytes. The two Rust probes were 1,376,880 and
1,224,976 bytes respectively. [Individual observations and incorrect
results](results/heading-copies-before.json) remain the baseline.

### Competing Word copies after arbitration (#2632)

[Same 42 inputs and timing protocol](results/heading-copies-protected.json).
These samples were taken with other CPU-intensive tasks running.
Latency rose in this run, especially at the tail. Isolate the workload
before attributing any change to the guard.

| Reader | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| JS with WASM | 0.376104 | 0.869624 | 1.025646 |
| JS with Node addon | 0.363834 | 0.910480 | 1.016188 |
| Native Rust | 0.141853 | 0.303729 | 0.354521 |
| Bare WASM | 0.251896 | 0.598709 | 0.716541 |

Native median requests went from 726.5 to 722, median bytes from 279,014
to 279,765.5. The native and bare probes were 1,377,520 and 1,237,711
bytes. The Rust probes in this run also include the evolving story
writer in the build tree. No writer executes in the timed loop.

## Word visibility and revisions before #2633

[Reader baseline](results/heading-hidden-before.json) for the [346
reviews per host](CONFORMANCE.md#keep-mapped-hidden-text-during-word-review-2633)
on Apple M4 with 32 GiB. Inputs and current chapters are available
before timing. This includes parsing the package and applying its
review. Each entry is the median across files of a within-file
percentile in milliseconds, after five calls and 101 measured calls
per file. Both JS backends use the same JS reader. Other build and
corpus jobs were active. The rejection paths do less work and remain
in the recording.

| Reader | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| JS with WASM | 0.702354 | 1.206250 | 1.462875 |
| JS with Node addon | 0.726021 | 1.586104 | 2.456730 |
| Native Rust | 0.193833 | 0.443146 | 0.739146 |
| Bare WASM | 0.441396 | 1.145667 | 2.228313 |

The Rust executable was 1,377,712 bytes and its WASM counterpart was
1,238,405 bytes. The median of direct per-file medians was 639
allocation requests and 243,638 requested bytes. Preserve the incorrect
results when comparing a later implementation.

## Reading full books after #2631 and #2632

[Procedure and scope](CONFORMANCE.md#facsimile-extents-and-duplicate-fields-across-books-2631-2632).
Wall time in ms for one direct Rust open and review per file, across
all files in a recording, on Apple M4 with 32 GiB. The producer
column identifies which JS backend made the package. Runs include
concurrent jobs on this computer. The tails can vary significantly
between two sets with identical expanded contents.

| Reader | Input | Producer | p50 | p95 | p99 | Maximum |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| a844ddd00 | [Formatted](results/heading-word-corpus-fitted.json) | WASM | 6.477 | 1667.637 | 2640.042 | 3121.550 |
| a844ddd00 | Formatted | Node addon | 5.823 | 1698.880 | 5063.384 | 6635.502 |
| 559cf88b9 | [Formatted](results/heading-word-corpus-copies-fitted.json) | WASM | 5.400 | 1652.498 | 3209.193 | 5222.744 |
| 559cf88b9 | Formatted | Node addon | 5.462 | 1683.740 | 4844.498 | 6206.642 |
| 559cf88b9 | [Semantic](results/heading-word-corpus-copies-semantic.json) | WASM | 0.664 | 120.791 | 239.549 | 271.152 |
| 559cf88b9 | Semantic | Node addon | 0.684 | 119.549 | 237.264 | 267.150 |

The formatted input accounts for 2,705,910,399 bytes per producer
including 914 review copies. The semantic packages have 1,553,961,815
bytes including 922 review copies. The reader probes were 1,378,288
and 1,379,216 bytes respectively in commit order.

### Reader with hidden text support (#2633)

[Same 346 requests](results/heading-hidden-direct.json), identical
packages including office saves, machine, sampling and units as the
[initial comparison](#word-visibility-and-revisions-before-2633). This
run overlapped compilation, the test suite and three large-book jobs.
All changed medians include the cost of completing the previously
refused inputs. Do not infer the cost of the new branch from these
two runs.

| Reader | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| JS with WASM | 0.967896 | 3.659584 | 8.086334 |
| JS with Node addon | 0.900313 | 3.535959 | 8.247084 |
| Native Rust | 0.254042 | 0.857833 | 2.928458 |
| Bare WASM | 0.493729 | 1.261917 | 2.406958 |

The direct probe was 1,378,368 bytes and the bare module 1,240,760
bytes. The median of direct file medians was 647 allocation requests
and 245,264.5 bytes. See the [outcome comparison](CONFORMANCE.md#return-hidden-text-without-printing-it-2633)
for visibility and diagnostic differences.

## Two-page Word stories and IDML control (#2628)

[Reproduction](CONFORMANCE.md#expanded-styled-and-neutral-word-stories-2628)
and [raw package measurements](results/heading-exchange-flow.json).
For the page-wide design the following p50 / p95 / p99 values are in
ms for 101 exports after five warmups. The four writers reuse the same
source or retained layout as appropriate. Apple M4 with 32 GiB and
Node 24.22.1 for the JS callers. The WASM example handles publication
inside the module. Formatting an IDML file here still omits artwork.
These figures precede that change. Build and corpus activity can affect
the tails.

| Format | JS with WASM | JS with Node addon | Native Rust | Bare WASM |
| --- | --- | --- | --- | --- |
| Styled DOCX | 2.904 / 7.986 / 9.133 | 1.907 / 4.930 / 6.464 | 0.700 / 1.420 / 1.744 | 0.764 / 1.747 / 3.021 |
| Neutral DOCX | 1.533 / 3.658 / 4.263 | 1.290 / 4.522 / 6.975 | 1.563 / 3.598 / 5.307 | 0.621 / 1.456 / 1.675 |
| Fixed DOCX | 0.577 / 1.875 / 3.944 | 0.914 / 2.897 / 4.754 | 0.361 / 0.778 / 0.851 | 0.371 / 0.995 / 2.231 |
| Fixed with fonts | 23.798 / 39.296 / 81.297 | 20.871 / 32.295 / 46.104 | 16.709 / 32.011 / 41.043 | 14.126 / 22.485 / 29.734 |
| IDML control | 2.371 / 8.343 / 30.810 | 1.217 / 5.935 / 9.124 | 0.285 / 0.730 / 0.804 | 0.724 / 1.214 / 1.469 |

The styled package took 5,245 allocation requests and 1,603,062 bytes
in the native export process. The neutral export took 5,044 and
1,506,070. The IDML control used 1,375 requests and 728,986 bytes.
The neutral direct median exceeded both JS medians in this run.

### Paired cost of unchanged reviews (#2633)

[Paired results](results/heading-hidden-paired.json) limit the
experiment to the 234 returns that already passed on all four hosts.
Use the same [input packages](CONFORMANCE.md#keep-mapped-hidden-text-during-word-review-2633)
for both builds. Set `before` to the absolute path of the optimized
Rust example at a9fd59611 and `after` to the matching binary at
f1006e6bc. Both include the same measurement code. From `rust/` run

~~~sh
c=migration/openers/hidden-cost.py
python3 -B "$c" "$d/paired" --prepare "$d/edits"
for job in before1 after1 after2 before2
do
  case "$job" in before*) exe=$before ;; *) exe=$after ;; esac
  env PATH="" "$exe" "$d/paired" > "$d/paired/$job.jsonl"
done
python3 -B "$c" "$d/paired"
~~~

The checker verifies every complete result against the original
recording, averages the two observations of each per-file percentile,
then takes the median across files. The order reverses in the second
pair. The machine was shared with a build and historical book replay.
Each process used five warmups and 101 samples per file.

| Native reader | p50 ms | p95 ms | p99 ms | Median requests | Median bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| a9fd59611 | 0.158209 | 0.298240 | 0.351573 | 647 | 239,112 |
| f1006e6bc | 0.160781 | 0.311031 | 0.364354 | 647 | 239,112 |

Each file had the same median allocation counts and volumes across
all four processes. The individual process medians in order were
0.187604, 0.199896, 0.131479 and 0.122208 ms. Load variation exceeds
the difference between the two reader medians.

The [separate book replay](CONFORMANCE.md#reader-replay-after-the-hidden-title-fix-2633)
used a 1,379,888-byte native executable. Time for one open and review
per package is in ms. [Raw percentiles](results/heading-word-corpus-hidden.json)
include both JS producers' archives and the historical data. These
runs overlapped one another, compilation and the full test suite.

| Variant | Producer | p50 | p95 | p99 | Maximum |
| --- | --- | ---: | ---: | ---: | ---: |
| Styled facsimile | WASM | 9.432 | 3622.909 | 5693.863 | 7203.310 |
| Styled facsimile | Node addon | 9.657 | 3655.330 | 5773.475 | 7143.254 |
| Styled facsimile | Historical | 10.316 | 2930.884 | 7636.104 | 9357.074 |
| Semantic | WASM | 1.554 | 333.163 | 496.489 | 721.928 |
| Semantic | Node addon | 1.550 | 332.778 | 510.205 | 815.779 |
| Semantic | Historical | 0.766 | 128.979 | 224.122 | 252.188 |

The combined historical job took 705.30 seconds and reached
931,053,568 bytes maximum RSS. Reading the largest editable archives
remains a background operation.

## Retained InDesign heading output before #2634

[Measured files](results/heading-exchange-idml.json) and [inspection
commands](CONFORMANCE.md#editable-indesign-heading-artwork-2628).
These are the same JS controls as the earlier two-page export.
Each native writer now includes the three label stories and the plate,
its alternative, the vector rule and link destinations. Median, p95
and p99 are in ms, with 101 exports after five warmups on an Apple
M4 with 32 GiB.

| Position | JS with WASM | JS with Node addon | Native Rust | Bare WASM |
| --- | --- | --- | --- | --- |
| Page | 2.371 / 8.343 / 30.810 | 1.217 / 5.935 / 9.124 | 0.346 / 0.943 / 1.014 | 0.544 / 1.193 / 1.328 |
| Column | 1.185 / 4.376 / 6.381 | 1.341 / 5.923 / 8.121 | 0.376 / 0.867 / 0.989 | 0.442 / 1.094 / 1.285 |

The page-wide case increased from 1,375 requests and 728,986 bytes to
1,791 and 871,643. The earlier smaller file omitted the illustration.
The column case took 1,799 requests and 871,956 bytes. The two
10,805- and 10,820-byte outputs agree between native and bare Rust.
The combined publication probes used 15,073,568 bytes for native
code and 16,901,545 for WASM. The module ended with 10,747,904 bytes
of linear memory. This is the baseline for the [indent
comparison](CONFORMANCE.md#line-measure-and-paragraph-indents-2634).

### The cost of editable paragraph measures (#2634)

The [first capture](results/heading-exchange-measure.json) overlapped
compilation. The page-wide and column IDML p50 / p95 / p99 in ms were
0.650667 / 1.271083 / 1.673416 and 0.548666 / 1.439583 / 2.507292
in native Rust, 0.892291 / 1.495208 / 1.586250 and 0.495083 /
0.874875 / 1.049625 in bare WASM. The original host results in the
[previous table](#retained-indesign-heading-output-before-2634) are
unchanged.

[Paired measurements](results/heading-idml-measure-paired.json)
on the same M4 without concurrent builds use two fresh processes per
version and target. Each does five warmups and 101 samples per file.
A is `55a762448`, B includes the measure fix. Values are medians
of the two corresponding percentiles of export time in ms.

| Target and span | A p50 / p95 / p99 | B p50 / p95 / p99 |
| --- | --- | --- |
| Rust page | 0.297208 / 0.466041 / 0.498542 | 0.304667 / 0.531500 / 0.579063 |
| Rust column | 0.300521 / 0.452750 / 0.557875 | 0.305375 / 0.495708 / 0.595500 |
| WASM page | 0.590000 / 1.258292 / 1.374854 | 0.590313 / 1.192271 / 1.342603 |
| WASM column | 0.447375 / 0.826729 / 1.036333 | 0.443334 / 0.729209 / 0.887771 |

The native tails increased. The change fixes editing fidelity. It
does not establish a speedup. Request counts stay at 1,791 and 1,799.
Requested bytes are 871,323 and 871,691, and file sizes are 10,760
and 10,776 bytes. The native executable is still 15,073,568 bytes.
The module is 16,900,970 bytes and ends at 10,747,904 bytes of
linear memory.

From `rust/`, build the release example with `pdf,raster` and separate
target directories for both revisions. Set `A` and `B` to absolute
paths to the native `title_publication` executables. Place each
corresponding wasm32-unknown-unknown output at the same path with a
`.wasm` suffix.

~~~sh
d=$(mktemp -d)
mkdir "$d/rust" "$d/bare"
for target in rust bare
do
  for run in A1 B1 B2 A2
  do
    case "$run" in A*) bin="$A" ;; B*) bin="$B" ;; esac
    if [ "$target" = rust ]
    then env PATH="" "$bin" "$d/$target/$run"
    else node migration/openers/publication-wasm.mjs "$bin.wasm" "$d/$target/$run"
    fi
  done
done
p=migration/results/heading-idml-measure
python3 -B migration/openers/paired-idml.py "$d" "$p-before.json" "$p-direct.json"
~~~

The checker requires identical output across repetitions and both
targets. Only the two IDML archives may change among the 28 files.
[All changed members](CONFORMANCE.md#the-paragraph-frame-keeps-its-measure-2634)
are checked separately.

### Placing explicit body space before #2635

[Raw timings](results/heading-space-before.json) for the [space
controls](CONFORMANCE.md#explicit-body-space-before-physical-placement-2635)
on the M4 with 32 GiB. Median of per-case p50, p95 and p99 in ms.
The first two hosts build a second document. The last two apply a
retained edit. A release build ran concurrently.

| Host | Compose | Insert |
| --- | --- | --- |
| 1.x WASM | 0.069271 / 0.417104 / 0.627709 | 0.070792 / 0.390729 / 0.648917 |
| 1.x Node | 0.063000 / 0.238000 / 0.430292 | 0.062770 / 0.211875 / 0.479479 |
| Direct | 0.042000 / 0.136771 / 0.199438 | 0.004042 / 0.004313 / 0.006730 |
| Bare WASM | 0.054062 / 0.213770 / 0.292834 | 0.005146 / 0.017522 / 0.032375 |

The direct allocation medians were 572 requests and 98,626.5 bytes
for placement, 56 requests and 7,654 bytes for the edit. The valid
and draft configurations have separate results. A fast edit with
an incorrect following row is a failed case.

### Heading sequences and inset continuations (#2493, #2626, #2637)

Run the [ordinary page driver](#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in runs panels`. The [checks](CONFORMANCE.md#children-and-heading-sequences-after-an-opener-2493-2626-2637)
identify the earlier engine and projection. M4, five warmups,
101 samples per input. Values are the medians across 192 documents
of each p50 / p95 / p99 in ms. Both 1.x hosts rebuild the edited
chapter. Direct runs apply one retained insertion. Some samples
overlapped debug builds and verification. Use fresh runs of both
versions on an idle machine to attribute small changes.

| Group and operation | Packaged WASM | Node native | Rust | Bare WASM |
| --- | ---: | ---: | ---: | ---: |
| [Runs](results/heading-runs-before.json), initial | .38690 / 1.36202 / 3.03919 | .25321 / .90906 / 1.34394 | .11556 / .32115 / .40879 | .14744 / .65246 / .89827 |
| Runs, changed | .40702 / 1.41458 / 3.42673 | .27602 / 1.00794 / 1.41135 | .06350 / .17940 / .24644 | .08533 / .33713 / .55198 |
| [Panels](results/heading-panels-before.json), initial | .44694 / 1.47577 / 3.21919 | .79183 / 1.80735 / 4.14273 | .14125 / .22060 / .29423 | .17342 / .26558 / .32000 |
| Panels, changed | .47908 / 1.52385 / 2.35644 | .71300 / 1.87273 / 4.00946 | .07840 / .12369 / .17654 | .10396 / .15458 / .20442 |

The native allocator recorded median requests and requested bytes
of 1,208 / 217,435.5 then 722 / 131,333 for runs and 1,905.5 /
340,295.5 then 1,145.5 / 177,035 for panels. Peak RSS in the
column order above was 685,867,008 / 813,907,968 / 182,566,912 /
472,891,392 bytes and 768,688,128 / 687,046,656 / 183,025,664 /
486,440,960 bytes. The earlier native and bare test executables
were 10,632,624 and 11,415,996 bytes.

### Placement with child minima and earlier cuts (#2493, #2626, #2637)

Repeat [the inset run](#heading-sequences-and-inset-continuations-2493-2626-2637)
at de77d1142 with the same 1.x measurements and `--before`. The
[direct results](results/heading-panels-direct.json) give these
medians of per-document p50 / p95 / p99 in ms on the M4.

| Operation | Direct Rust | Bare WASM |
| --- | ---: | ---: |
| Full | .134896 / .149645 / .164770 | .174938 / .234333 / .285792 |
| Edit | .075958 / .084875 / .093188 | .104854 / .137292 / .186834 |

Median native allocation requests increased from 1,905.5 to 1,916
for a full build and from 1,145.5 to 1,155.5 for the edit. The
corresponding byte counts increased by 780 and 1,545. Peak RSS was
183,582,720 / 482,541,568 bytes. The two test executables grew to
10,650,464 and 11,439,952 bytes. The earlier series ran under
more load. The meaningful change here is zero to 384 complete
agreements, with extra storage and no demonstrated speedup.

### Inner leading and the extent of a callout (#2635)

The [inset control](CONFORMANCE.md#explicit-space-inside-a-callout-2635)
uses the same procedure as [body space](#placing-explicit-body-space-before-2635).
The two original paths rebuild after each edit. The two engine builds
apply the edit to an existing session. [Measurements](results/heading-inside-before.json)
are per-document p50 / p95 / p99 in ms, summarized by their medians
on the M4 with 32 GiB.

| Host | Compose | Insert | Process peak RSS (bytes) |
| --- | --- | --- | ---: |
| 1.x WASM | .062959 / .085896 / .154209 | .062687 / .088521 / .184291 | 735854592 |
| 1.x Node | .063125 / .103749 / .194292 | .062521 / .099125 / .179250 | 877723648 |
| Direct | .064854 / .070042 / .080500 | .003875 / .004000 / .004167 | 181780480 |
| Bare WASM | .081292 / .092458 / .121145 | .004791 / .005000 / .005792 | 478691328 |

Median direct allocation traffic was 1,157 requests for 165,518
bytes on a full build and 64 requests for 8,810 bytes per edit.
Process peaks include the driver. This baseline retains the placement
differences described in the conformance inventory.

### Explicit breaks in reading editions before #2636

Follow [the package control](CONFORMANCE.md#a-physical-page-anchor-and-an-authored-break-2636)
without `--smoke`. Substitute `--output` and a fresh path for `--check`
when making a new report. The [earlier results](results/heading-directives-before.json)
use the M4 with 32 GiB and Node 24.22.1. Each writer first produces a
checked artifact, repeats it four times, then times 101 exports from
a composed document. Compare every byte after stopping the clock.
The native columns use the Node session addon and raw session WASM.
This includes the cost of returning the bytes to the caller. Times
are medians of the per-state p50 / p95 / p99 in milliseconds.

| Host | Reflowable EPUB | Reflowable HTML | Fixed HTML | Peak process RSS (bytes) |
| --- | --- | --- | --- | ---: |
| 1.x WASM | .570438 / 1.500208 / 3.094521 | — | .020583 / .035812 / .080980 | 416006144 |
| 1.x Node | .534917 / 1.365000 / 2.794396 | — | .020042 / .036396 / .062813 | 400687104 |
| Session addon | .064000 / .094188 / .127521 | .006917 / .008604 / .010688 | .055438 / .093750 / .133667 | 383041536 |
| Session WASM | .078291 / .099146 / .135958 | .008646 / .009563 / .014042 | .105188 / .146979 / .207104 | 434520064 |

The drivers include the host, resources and all publications.
The original constructs a fresh document for a revision and the
native session edits the prior document. Neither cost is inside the
writer interval. Different ZIP storage, fixed representations, style
coverage and the known lost directives prevent a speedup claim.

### Placing heading runs at a break (#2626, #2637)

The [same controls](#heading-sequences-and-inset-continuations-2493-2626-2637)
at f52190bcb use the original reference measurements. [Direct
results](results/heading-runs-direct.json) give these medians of
the per-document p50 / p95 / p99, in ms on the M4.

| Host | Compose | Edit | Peak process RSS (bytes) |
| --- | --- | --- | ---: |
| Direct | .109063 / .258501 / .346604 | .066271 / .151562 / .212813 | 182288384 |
| Bare WASM | .138979 / .328187 / .479875 | .085084 / .166063 / .278562 | 488587264 |

Direct full-build median requests changed from 1,208 to 1,184.5,
bytes from 217,435.5 to 217,704. The edit changed from 722 to
722.5 requests and from 131,333 to 132,323 bytes. Its median rose
from .063500 to .066271 ms. Tests were running concurrently. This
is a correctness change. The optimized runners were 10,669,616 and
11,459,335 bytes. The two isolated packaged WASM builds both gave
SHA-256 `99fa9e8aea9405871757a46d46efdb71140bdce28c693af2eacc8d1a05cc028c`,
1,368,420 raw and 567,013 compressed bytes. The native compute
addon was 2,220,544 bytes. No existing packed stride or exported
binding signature changed.

### Independent heading grid rules before #2638

[Full report](results/heading-grids-before.json) from the
[per-style grid matrix](CONFORMANCE.md#the-heading-and-the-two-edges-of-the-grid-2635-2638).
Median of per-document p50 / p95 / p99 in ms on the M4 with 32 GiB.
The original hosts build a separate document for the edit. The
session edits only the existing word. JS tests ran concurrently.

| Host | Compose | Insert | Process peak RSS (bytes) |
| --- | --- | --- | ---: |
| 1.x WASM | .063666 / .272771 / .535667 | .063645 / .293208 / .579937 | 772620288 |
| 1.x Node | .061833 / .233270 / .466229 | .061541 / .229500 / .464875 | 827146240 |
| Direct | .050687 / .075354 / .160750 | .004125 / .004291 / .004417 | 181485568 |
| Bare WASM | .060187 / .086020 / .170187 | .004834 / .005125 / .005333 | 476446720 |

The direct medians were 681 requests for 121,773 bytes and 60 for
8,328 bytes, respectively. Timing excludes font installation.

### Authored gaps and independent heading grids (#2635, #2638)

Follow [the conformance procedure](CONFORMANCE.md#placing-authored-gaps-on-the-active-grid-2635-2638).
Remove `--smoke` and replace `--check` with `--output` and a fresh
destination to repeat timings. Input and original host projections
are checked separately from timing. The table shows medians of
per-document p50 / p95 / p99 in milliseconds on the M4 with 32 GiB.
A test build ran concurrently. The historical host entries remain in
each report. All pairs below use an edit on an existing session.

| Run | Compose | Insert | Process peak RSS (bytes) |
| --- | --- | --- | ---: |
| [Body, direct](results/heading-space-direct.json) | .041105 / .049709 / .087229 | .004000 / .004167 / .004292 | 181485568 |
| Body, bare WASM | .049375 / .069938 / .112813 | .004979 / .005208 / .005604 | 457687040 |
| [Box, direct](results/heading-inside-direct.json) | .068084 / .084770 / .137167 | .003959 / .004084 / .004209 | 181714944 |
| Box, bare WASM | .081959 / .115396 / .169979 | .004792 / .005083 / .005688 | 502202368 |
| [Grid, direct](results/heading-grids-direct.json) | .051187 / .077292 / .139521 | .004084 / .004291 / .004729 | 181485568 |
| Grid, bare WASM | .061562 / .105354 / .206375 | .004875 / .005250 / .006959 | 504496128 |
| [Keepers, direct](results/heading-keepers-direct.json) | .180583 / .337042 / .483229 | .074980 / .141438 / .193041 | 183582720 |
| Keepers, bare WASM | .244729 / .528375 / .753084 | .103062 / .188354 / .313041 | 485998592 |

Median direct requests and bytes on the three spacing edits are
unchanged at 56 / 7,654, 64 / 8,810 and 60 / 8,328. Their initial
compositions now take 573 / 98,970, 1,157.5 / 165,562 and
684 / 122,409. The wider keeper run still has 16 failures. Its
direct median changed from .074562 to .074980 ms per edit and
its p95 rose from .077730 to .141438 ms. The run includes all
the changes from the earlier keeper control. It cannot isolate
a timing effect for any one of them. The direct and WASM probes
were 10,653,360 and 11,443,834 bytes. These small edited paragraphs
do not represent full book or interactive end-to-end latency.
The separate [invalid body keys](results/heading-space-unknown.json)
control for #2566 runs the same paragraph shapes with the extra
settings still present. Direct compose and insert take
.044312 / .114896 / .167333 and .004042 / .004208 / .004334 ms
respectively (p50 / p95 / p99). Median direct requests and bytes
are 581 / 100,426 and 57 / 7,702. Bare WASM takes
.076874 / .312333 / .574708 and .005541 / .016105 / .038604 ms.
Peak RSS is 181,911,552 and 448,905,216 bytes including each host.
The extra warning and the eight shifted layouts count as differences.
### Pictures beside spanning titles before #2640

Use the [named face pins](CONFORMANCE.md#advanced-heading-use-in-projects-2617),
the original 1.x build used by the keeper comparison and both release
`comic_dialogue` probes as for [the earlier title measurements](#direct-composition-with-named-faces-2482).
Set `target` to the Rust target directory. The [checker](composed/float-growth.py)
verifies both pairs of hosts, inputs, and the original projection. A
correctness run adds `--smoke` to capture, direct and checker, omits
`--bench-book` and replaces `--before` with `--check` at the measured revision.

```sh
d=$(mktemp -d)
src=rust/migration
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/composed/float-growth.mjs" \
    "$d/$host" --modules --openers
done
input="$d/wasm/growth-inputs.jsonl"
env PATH="" "$target/release/examples/comic_dialogue" --named "$POSTEXT_NAMED_FONTS" \
  < "$input" > "$d/direct.jsonl"
node "$src/comics/wasm.mjs" "$target/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" \
  --named --bench-book < "$input" > "$d/bare.jsonl"
python3 -B "$src/composed/float-growth.py" "$d" "$d/direct.jsonl" "$d/bare.jsonl" \
  --openers --before "$src/results/composed/float-growth-openers-before.json"
```

[The 180 documents](results/composed/float-growth-openers-before.json)
use the M4, 32 GiB and Node 24.22.1. The entries are medians of
each input's p50 / p95 / p99 in ms, 101 samples. The original builders
recompose the new source. The direct engines time an insertion in
a retained session and undo it outside the timer.

| Build | Compose | Changed | Process peak RSS (bytes) |
| --- | --- | --- | ---: |
| Original WASM | .203292 / .594417 / 1.099292 | .215958 / .611042 / 1.260563 | 743227392 |
| Original Node | .192917 / .463958 / .956729 | .210292 / .456542 / .771167 | 742031360 |
| Rust | .243479 / .664584 / .824105 | .093417 / .305562 / .412021 | 182812672 |
| Bare WASM | .293771 / .947146 / 1.155583 | .109917 / .440688 / .599104 | 480149504 |

The native executable occupies 10,670,640 bytes, the module
11,465,862 bytes. Median native requests / bytes are 1,550 / 370,185
for composition and 774 / 150,147 for insertion. These are exploratory
runs on a shared machine during other builds. Tail latency is sensitive
to contention. [Most states differ](CONFORMANCE.md#picture-ownership-beside-a-spanning-title-2626-2640).
Compare performance again after the missing placements are restored.
### Recording the boundary sources (#2566, #2636)

Use the [same four-build procedure](CONFORMANCE.md#checking-directive-ownership-without-moving-a-line-2566-2636).
The first measurements with 64b280d87 overlap a workspace build.
The links retain these runs including the unusually high tail.

| Input | Rust compose p50 / p95 / p99 ms | Rust edit p50 / p95 / p99 ms | Bare edit p50 / p95 / p99 ms |
| --- | --- | --- | --- |
| [Body](results/heading-space-boundaries.json) | .042583 / .137875 / .219459 | .004083 / .004375 / .007437 | .004958 / .005709 / .015021 |
| [Box](results/heading-inside-boundaries.json) | .072250 / .261771 / .350333 | .004083 / .007812 / .013833 | .004959 / .015959 / .041833 |
| [Grid](results/heading-grids-boundaries.json) | .054333 / .229542 / .308021 | .004250 / .010625 / .022146 | .005000 / .014875 / .025813 |
| [Invalid keys](results/heading-space-unknown-direct.json) | .056604 / .229083 / .351979 | .004291 / .011250 / .029687 | .005208 / .016604 / .044375 |

A paragraph edit keeps the prior index by reference. The median
requested size rises 16 bytes, with no change in call count. Initial
composition allocates the list of effective boundaries and matching
source IDs. The direct and bare examples are 10,670,640 and 11,465,862
bytes including unrelated controls.
### Direct reading exports and heading levels (#2636, #2639)

Use the [two replay groups](CONFORMANCE.md#comparing-authored-and-exported-heading-levels-2639)
without `--smoke`. Use `--before` with the respective original control
and `--output` with a fresh file. The M4 with 32 GiB ran one driver
at a time with no concurrent build. Each row gives the medians of
the per-state p50 / p95 / p99 in ms, using 101 exports after a
checked result and four warm-ups. These measure exporting a retained
layout. Direct Rust counts the requests and cumulative requested bytes
within that interval. Both session hosts also include their call and
result copy. The process RSS includes setup and the corpus. The JS
multi-chapter fixed probe serializes the chapters sequentially.

| Group and build | Reflowable EPUB | Reflowable HTML | Fixed HTML | Peak RSS (bytes) |
| --- | --- | --- | --- | ---: |
| [Spacing](results/heading-directives-direct.json), original WASM | .482000 / .856458 / 1.933333 | — | .019895 / .025645 / .033042 | 400719872 |
| Spacing, original Node | .467625 / .786417 / 1.879771 | — | .019875 / .026042 / .034541 | 389414912 |
| Spacing, Cargo | .059125 / .061750 / .064729 | .003417 / .003521 / .003625 | .048979 / .052812 / .054480 | 19120128 |
| Spacing, addon | .061458 / .065125 / .067917 | .006666 / .007709 / .008083 | .053854 / .057354 / .062166 | 370376704 |
| Spacing, session WASM | .076480 / .080667 / .084250 | .008542 / .008999 / .010375 | .098625 / .106355 / .120854 | 440991744 |
| [Outline](results/heading-outline-before.json), original WASM | .605917 / .724792 / 1.612167 | — | .085479 / .093187 / .102833 | 401162240 |
| Outline, original Node | .562917 / .677875 / 1.578645 | — | .085167 / .092083 / .103458 | 383483904 |
| Outline, Cargo | .072980 / .076021 / .079354 | .007709 / .007854 / .008104 | .124312 / .129167 / .133312 | 15187968 |
| Outline, addon | .074958 / .078375 / .081250 | .011520 / .012187 / .013521 | .131708 / .138125 / .141333 | 330612736 |
| Outline, session WASM | .095354 / .099062 / .109604 | .015333 / .016062 / .018916 | .235479 / .249542 / .262625 | 412319744 |

Median requests / bytes for spacing are 322 / 492,017.5, 71 / 9,494.5
and 148 / 146,094 respectively. For the outline they are
422 / 507,039.5, 134 / 19,783 and 349 / 392,802. The executable,
addon and session module weigh 14,914,048, 17,589,104 and 18,438,220
bytes. Styling and navigation coverage still differ and the original
fixed HTML has a different representation. The fixed HTML results
favor the original on both inputs.
