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
