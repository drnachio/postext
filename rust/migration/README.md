# Native Postext programme

[Tracker #2441](https://github.com/drnachio/postext/issues/2441) · [Verification by phase](STATUS.md) · [2.0 review](EXIT.md) · [Initial audit](AUDIT.md) · [Decisions](DECISIONS.md) · [Composition](COMPOSITION.md) · [Measurements](BENCHMARKS.md) · [Conformance](CONFORMANCE.md) · [Native SDK](../crates/engine/README.md) · [Session adapters](../crates/session/README.md)

The goal is an in-process publication engine shared by native, WASM and language
adapters. A phase exits when each listed task has regression and benchmark evidence,
its documentation is published, and every remaining exception is explicitly approved.
Dependencies describe completion order. SDK and differential tests run from the
first usable operation. Creating an API or opening an issue does not complete a phase.

## 0 — [Audit the existing paths and establish baselines](https://github.com/drnachio/postext/issues/2442)

Start at 1.149.1. Inventory source, dependencies and actual call paths, run native probes
and compare host backends. Preserve current reference results. Track previous experiments
and open accessibility issues. Record design decisions before changing source ownership
or distribution.

- Reproduce the inventory, 95 original workspace tests and public parser admission counts.
- Exercise the CLI benchmark, representative publications and fixed-size editing inputs.
  Pin fonts and assert backend identity. Report sample sizes and unmeasured stages.
- Document the reference hardware, revision, invocation, memory, allocations, output
  sizes and comparability limits. A host layout with a native accelerator can otherwise
  be mistaken for an independent Rust book.

## 1 — [load projects, editorial settings and resources from memory](https://github.com/drnachio/postext/issues/2443)

Completion depends on phase 0. Own the source model, effective configuration and resource resolution in the Rust workspace. Reuse parse and compress. Follow packages/postext/src/{bundle,defaults,parse,schema,migrate}.

- Read and write Markdown, version 1 and 2 manifests and .postext bytes, including wrapped folders, locale and script selection, shared designs, start state, resources and font variants.
- Preserve source maps, unknown metadata and explicit settings. Resolve unit, style, design and configuration migrations including old rule pins. Supply bounded caller-owned providers without implicit I/O.
- Exercise the entire public input corpus against TS and reject truncated, ambiguous or escaping input. Include non-BMP and CRLF cases and round-trip properties.

**Benchmark** — Cold open, parsing, resource reads, allocation counts and peak memory by corpus and archive size.

**Risk** — Silent defaults, parser fallback and old version pins can change pagination.

**Documentation** — Describe the native data model, byte limits, manifest versions, resolution order, errors and round trips.

## 2 — [compose typography, complex content and complete books](https://github.com/drnachio/postext/issues/2444)

Completion depends on phase 1. Connect shaping, measure, bidi, hyphen, wordseg, kashida, linebreak and layout to a native pass and chapter driver. Use the existing pipeline, bundle/book.ts and specialist modules as references.

- Resolve face stacks, language, features, ligatures, kerning, variation, segmentation and hyphenation dictionaries. Preserve RTL, kashida, ruby and both CJK directions.
- Compose paragraphs, lists, headings, keeps, grids, columns and balance. Place tables, wraps, figures, floats, notes, callouts, master and composed pages, frames, running matter and conditional content.
- Resolve numbering, TOC, references, citations, index and continuation to convergence. Cover equations, notation, exercises, articles, diagrams, comics and production rules. Report any refused capability explicitly.
- Compare pass traces, glyph positions, line and page breaks, carried state and warnings on the guide, presets, Cookbook and regression specimens.

**Benchmark** — Time to first page, cold and warm book, per-stage CPU, memory, shaping and placement. Measure mixed 100 to 5,000 page titles.

**Risk** — A kernel fallback, host width, rounding change or false convergence can move an entire book.

**Documentation** — Map pass inputs, convergence conditions, specialized coverage and any open divergences.

## 3 — [expose a typed VDT and interactive geometry](https://github.com/drnachio/postext/issues/2445)

Completion depends on phases 1, 2. Make the immutable Rust tree a first-class API over composed data. Preserve vdt/, geometry/, annotate/, review/ and paint/displayList source semantics.

- Borrow pages, spreads, frames, columns, blocks, lines, runs, glyphs, images and tables. Expose dimensions, transforms, metrics, semantic roles, logical and visual order.
- Implement bidirectional coordinate lookup, hit tests, carets and affinity, visual navigation, discontinuous selections, annotations and paragraph preview across pages and columns.
- Test UTF-8/16 and source round trips, marked and generated spans, mixed bidi, vertical flow and rotated frames. Conform to PVDT v1 with JS encode/decode fixtures.

**Benchmark** — VDT construction, read latency, allocation-free borrow, caret/selection/hit p50/p95/p99, transfer bytes and codec costs.

**Risk** — One character can span multiple code units or glyphs. Paint order can differ from speech and caret order.

**Documentation** — Document lifetimes, positions, units, stability and versioned interchange.

## 4 — [recompose only affected text and pages](https://github.com/drnachio/postext/issues/2446)

Completion depends on phases 2, 3. Replace whole-book work on the edit path with persistent state and verified rejoin. Reference passTapes, passRejoin, layoutCache, ahead and worker/docPatch.

- Track dependencies, edit source safely, reuse shaping and page geometry, invalidate only dependent results, and report changed block and page ranges. Preserve older snapshots.
- Support cancellation, progress, immediate paragraph composition, deterministic parallel preparation and bounded caches. Rejoin only on equivalent incoming state.
- Property-test edit sequences against clean builds including long reflow, changed anchors, floats, notes, resources, stale cancellation and one versus many workers.

**Benchmark** — 100/500/1,000/5,000 pages. Measure retained bytes, allocations and p50/p95/p99 for local, ordinary, moderate and long edits. Test the 4, 8 and 16 ms hypotheses.

**Risk** — An unchanged line count can conceal stale offsets or downstream references.

**Documentation** — Explain invalidation, prioritization, work counters and latency distributions.

## 5 — [provide page drawing primitives independent of the renderer](https://github.com/drnachio/postext/issues/2447)

Completion depends on phases 3, 4. Provide a native display list and borrowed page/region visitor. Keep Canvas, viewer, Folio, CPU and GPU consumers outside layout.

- Position glyphs, pictures, paths, decorations, clips, layers and affine transforms in paint order. Retain the source map independently.
- Support visible bounds, page virtualization and damage tracking. Keep caches for scaled glyphs, images and GPU resources in the consumer.
- Compare complete-page and tiled output at several scales, including vertical, transformed and overlapping elements. Exercise a headless CPU consumer.

**Benchmark** — List generation, visible-region visits, cache reuse, damage size and memory for a viewport traversing 5,000 pages.

**Risk** — Clipping by advance alone loses overhanging glyphs or decorations.

**Documentation** — Describe command lifetimes, cache keys, device scaling, reading order and renderer integration.

## 6 — [publish accessible, print and interchange outputs without JS](https://github.com/drnachio/postext/issues/2448)

Completion depends on phases 1, 2, 3, 5. Migrate the TS publication families to reusable Rust writers. Split semantic, physical and production responsibilities and document optional codecs and external validation tools.

- Produce HTML, SVG, images and covers from the same semantic model and positioned drawing operations.
- Implement PDF font embedding, source text, tagging, outlines, print marks, ink separations, ICC and preflight. Cover PDF/A, PDF/X, PDF/UA and real reader tests including #2417.
- Provide fixed and reflowable EPUB, DOCX and IDML with editable round trips, JATS and BITS, SCORM, BRF and PEF. Retain variants, metadata, accessibility, forms and learning interactions.
- Run existing fixtures, EPUBCheck, veraPDF, schema and import round trips. Fail explicitly where the requested publication profile cannot be honored.

**Benchmark** — Per-format time, output bytes, peak memory, resident font and resource caches, cold and repeat exports.

**Risk** — A syntactically valid publication may silently lose links, profiles, reading order or editable structure.

**Documentation** — Publish a format and feature support matrix and evidence from validators and consumers.

## 7 — [ship an in-process Cargo API and native command line](https://github.com/drnachio/postext/issues/2449)

Completion depends on phases 1, 2, 3, 4, 5, 6. Evolve packages/postext-rust alongside the Cargo workspace and add a CLI over the library. Keep existing process-based users working until command equivalence is proven.

- Expose engine, document, session and immutable result APIs, font and data providers, diagnostics, preflight, edit, export, progress, cancellation and typed errors.
- Verify an independent Cargo consumer, packaged source and examples with no process helpers, temporary inputs, JS install or network. Run native CLI commands against the same examples.
- Keep the current client and release workflow publishable. Test release artifacts, features, docs, minimum Rust version and platform matrix.

**Benchmark** — Cold startup, binary and crate bytes, API overhead versus CLI and time to the first result.

**Risk** — Unpublished path dependencies, accidental downloads or a changed builder contract break downstream users.

**Documentation** — Provide complete Cargo examples, CLI usage and client migration and compatibility notes.

## 8 — [share the engine across WASM, Node, Worker and Python](https://github.com/drnachio/postext/issues/2450)

Completion depends on phases 3, 4, 6, 7. Keep bindings thin over the same Rust engine. Preserve the current TS API, embedded WASM build, optional N-API acceleration and Python package.

- Expose explicitly versioned handles and bounded buffers, errors, cancellation, patches and page-level queries. Keep pointer and ownership rules confined to the adapters.
- Exercise the same document calls in native Rust, WASM, Node, worker and Python. Assert the requested backend actually ran. Preserve CLI and JS contracts during rollout.
- Test multiple sessions, disposal, invalid handles, memory growth, reentrancy, old payloads and fallback behaviour. Rebuild the module deterministically with the pinned toolchain.

**Benchmark** — Separate call overhead, copies and bytes from kernel time. Track module size, cold startup, edits, worker transfer and sustained memory.

**Risk** — An accidental fallback can make a parity check pass without testing the new engine.

**Documentation** — Document ABI versions, feature discovery, ownership, runtime selection and packaging.

## 9 — [gate cross-platform parity and retire duplicate rules](https://github.com/drnachio/postext/issues/2451)

Completion depends on phases 0, 1, 2, 3, 4, 5, 6, 7, 8. Verify the user-visible contracts of every host and publisher before switching defaults or deleting superseded rules.

- Diff exact source maps, glyphs, lines, page locations, numbering, links, warnings, preflight, order and semantics across public and regression inputs. Preserve fixtures and report the first difference.
- Run Linux, macOS, Windows, browser, worker, Node, CLI, Python, packaging, property tests, fuzz smoke tests and validators. Review all exceptions explicitly with maintainers.
- Publish reproducible performance data and hardware. Remove confirmed duplicates only after the parity gates and compatibility suites pass. Close #2441 only with evidence for every criterion.

**Benchmark** — Run the baseline protocol with fixed input and font identities, latency distributions, memory, allocation and artifact limits.

**Risk** — Updating a golden, rounding the wrong metric or measuring only successful cases can conceal regressions.

**Documentation** — List the exact gates, archived differences, approved exceptions, upgrade instructions and rollback procedure.
