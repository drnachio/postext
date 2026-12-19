# What ran in Rust at 1.149.1

Audited 2026-12-19 for [#2441](https://github.com/drnachio/postext/issues/2441). The reference is
[`658012a7a`](https://github.com/drnachio/postext/tree/658012a7a423353615d81f85bc2402f41813c4cf).
This is a historical record. See [the programme](README.md) for subsequent changes.

## Reproducing the inventory

[The machine-readable inventory](baseline/inventory.json) covers the manifests, declared
dependencies, source modules, test files and first candidate host API site per source file
for each package, kernel, binding and benchmark. Run from the repository root with Python
3.11 or later. Compare the output, keeping the checked-in reference unchanged.

```sh
python3 rust/migration/inventory.py 658012a7a | diff -u rust/migration/baseline/inventory.json -
(cd rust && cargo tree --locked -p postext-wasm --edges normal)
(cd rust && cargo tree --locked -p postext-native --edges normal)
(cd rust && cargo test --workspace --locked)
(cd packages/postext-rust && cargo tree --no-default-features --edges normal)
```

Source counts include blank lines, comments, data tables, colocated Rust tests and types.
The script separates named tests, declarations, generated TS and WASM binaries.
Candidate counts are lexical, including comments and type names. They help locate
a boundary. The call paths and the probe below establish what actually runs.
At the reference revision the engine package alone contained 1,552 source files
(300,426 lines by this definition). The pass pipeline accounted for 60,273 lines.
All 95 workspace Rust tests passed locally. No workspace library exported an operation
from a project or Markdown to a finished book. No native book timing existed.

## End-to-end checks

1. **Public Cargo path.** `packages/postext-rust/src/lib.rs` creates command builders.
   `command.rs` stages byte inputs and outputs, `client.rs` spawns a process,
   `binary.rs` resolves or fetches a release executable. Disabling `download`
   still needs an executable. The package has no workspace engine dependency. An offline, independent
   Cargo consumer of the reference crate with default features disabled called
   `postext::check("chapter.md").offline(true).run()` with an empty PATH and cache.
   It returned `Error::BinaryNotFound` before it could inspect the chapter.
2. **Python.** `packages/postext-python/src/postext/_runner.py` calls
   `subprocess.run` after `_binary.py` finds or downloads the executable.
   The client is portable, the composition happens in another process.
3. **CLI.** `packages/postext-cli/src/{main,session,input,fonts,layout}.ts`
   implement I/O, options, variants, face registration and book jobs.
   `env.ts` installs the Skia canvas and font-file measurement, `layoutPool.ts`
   dispatches workers. Bun compiles the host into a release executable.
   `POSTEXT_ENGINE=native` selects kernels through N-API. It leaves this host in place.
4. **JS package.** `packages/postext/src/knuthPlass/wasm/{engine,nativeLoader}.ts`
   choose an optional local addon or the embedded module, with fallback on load failure.
   `shaping/measuringCanvas.ts` can stand in for the canvas in Node or a worker.
   An absent face there can produce half-em approximations. The baseline requires real
   content faces. `dependencies: {}` says nothing about runtime independence.
5. **Book.** `bundle/book.ts` plans chapter jobs from flags, shared citations, outlines,
   page hints and continuation keys. It accepts a speculative job only when the incoming
   state agrees. `pipeline/build/drivers.ts` and `pipeline/build/pass.ts` own pass
   iteration, setup, placement and finalization. `build/pass/flowBatch.ts` explicitly
   excludes host-only blocks. `worker/layout.worker.ts` and `worker/docPatch.ts`
   deliver the tree or patches. No Rust entry point owns this chain.
6. **Exports.** `postext-cli/src/outputs/` delegates to JS publishers. No output
   writer is in the workspace at this revision. ZIP, outlines or color conversion
   alone cannot deliver a publication.

## Direct parser probe

Run the following on the reference sources with the probe scripts from this directory.
The binary reads length-prefixed UTF-8. Python opens public archives for this
measurement only. The binary never calls a host parser.

```sh
(cd rust && cargo build --locked -p postext-parse && rustc --edition 2024 migration/parser-probe.rs \
    --extern postext_parse=target/debug/libpostext_parse.rlib -o target/parser-probe)
python3 rust/migration/parser-probe.py rust/target/parser-probe --detail 2> /tmp/postext-parser-paths.txt | diff -u rust/migration/baseline/parser.json -
```

The [results by book](baseline/parser.json) cover 589 preset chapters, 264 Markdown
members of the public guide and 2,410 Markdown members of 588 Cookbook archives,
counting each occurrence and language. This is a fixed-options admission test
(fences, GFM, diagrams and scores enabled). It does not infer a production hit rate
from these numbers. No front matter, smart quote, editorial or project preprocessing
runs before this test.

| Result of ChapterParser::parse | Files | What remains |
| --- | ---: | --- |
| false | 1,818 | Whole chapter delegated to the TS block parser |
| true with ts_inline_blocks | 1,250 | One or more inline blocks require TypeScript |
| true without that flag | 195 | Arena admitted, still requires decoding, enrichment and layout |

This explains how a zero-diff JS parse in #2407 can coexist with large gaps in a
standalone Rust parser. A host-completed result and an arena have different contracts.

## Kernel ledger

Paths in this table are under `rust/crates/`. Complete means callable with the
stated inputs for that operation. Partial means an essential host decision remains.

| Crate | Native operation and evidence | Remaining work or constraint |
| --- | --- | --- |
| core_maths | Local std math shim via workspace patch | Build reproducibility, no editorial API. A downstream Cargo root selects its own patches. |
| compress | Complete raw DEFLATE, zlib, ZIP and checksums in `src/{inflate,deflate,zip,checksum}.rs` | Apply total limits, check paths, duplicate names, project root and manifest. Zero denotes unbounded output. |
| parse | Partial block arena, inline flags, attrs, pool, issues and UTF-16 maps in `src/{blocks,arena,inline,utf16}.rs` | Whole-chapter rejection, BFLAG_TS_INLINE, pooled and generated spans. TS front matter, conditions and semantic enrichment. |
| shaping | Native font registry, variations, OpenType plans, glyph metrics, outlines and paint in `src/{lib,paint}.rs`, rustybuzz 0.20.1 with ttf-parser 0.25.1 | Choose CSS faces, ranges, fallback and language. Rc-backed self-borrow in FontEntry requires a local registry per worker. WOFF2 decoding lives in bindings. Subsetting/instancing has an additional host module. |
| bidi | Native paragraph levels, brackets, mirroring and line levels in `src/lib.rs` | Supply paragraph direction, language, isolates and logical-to-visual mapping per line. |
| hyphen | Native Liang trie and padded word matching in `src/lib.rs` | Host supplies dictionaries, selection, minima, exceptions, capitalization and penalties. |
| wordseg | Native packed trie and dynamic programming in `src/lib.rs` | TS selects runs and supplies SEA dictionaries. Other segmentation uses host Unicode facilities. |
| kashida | Native Arabic insertion candidates and patterns in `src/{lib,patterns}.rs` | Combine with typeface coverage, shaping, limits and generated-character maps. |
| linebreak | Native KP search, two passes, stacks, penalties and adjustment in `src/{dp,looseness,adjust}.rs` | Requires items and options. TS item building, fallback and reconstruction still run. |
| measure | Partial rich/RTL, Arabic marks, fallback, word cache, CJK horizontal and vertical in `src/{rich,cjk,word_measure.rs,arabic_marks.rs,glyph_fallback.rs}` | RichParagraphMeasurer::measure may return 0 for host fallback. Plain layout, resolving inputs and special runs remain in TS. |
| layout | Partial ordinary flow, splits, balancing, mirroring, positions, delta codec and frame verification in `src/{paginate,finish,vdt}.rs` | BLK_FLAG_HOST_FALLBACK stops a run. No book driver, complete VDT type, tree encoder or editor here. |
| colorlut | Native RGB lookup interpolation for separation and proofing | No ICC profile policy, plate rules, PDF output intents or preflight. |
| wasm | C-style staged buffers and exports over kernels plus wuff | JS selects and sequences calls, decodes buffers and manages growth. |
| native | N-API addon and linear heap over the same kernels plus wuff and Rayon | `src/parallel.rs` batches parsing, measurements, coverage, marks and LUTs. No native book scheduler. |
| ../bench | Replays recorded item lists in Rust | A line-break experiment excludes parse, font selection, pages, storage and output. |

## Ownership outside Rust

Paths without a package prefix below are relative to `packages/postext/src/`.
The inventory lists candidate host sites even for components whose pure lower
layers do not require a DOM.

| Subsystem | Reference and runtime boundary | Migration treatment |
| --- | --- | --- |
| Configuration, styles, designs, model | `types/`, `schema/`, `defaults/`, `designs/`, `migrate/`, `units.ts`, `pipeline/{config,styles}.ts` are TS. | Preserve explicit overrides, unit order, language, palette and font inheritance. Separate file schema from resolved state. |
| Bundle | `bundle/{zip,codec/read,codec/plan,manifest/locale,manifest/validation,configVersion/migrate,join}`. V1 markdown maps, v2 chapter lists and maps, localized overrides, design files and rule pins up to 29. | Use the ZIP kernel behind a bounded, root-relative byte provider. Preserve unknown metadata. Match layout with old pins before enabling old book versions by default. |
| Enriched input | `parse/blockParser.ts`, `parse/wasm/{index,decode}.ts`, `parse/{yaml,gfm,inlineFormatting,frontmatter,editing}`, `conditions/`, `article/` and `citations/` finish parsing. | Reuse arenas, keep original bytes and report the exact unsupported construct. Cover escaping, CRLF, editing mode, smart quotes, references, GFM, code and spans. |
| Font and type | `fonts/`, `shaping/`, `measure/{plain,canvas,cjk,rich,rtl,wordLists}`, `knuthPlass/`, `hyphenation/`, `marks/`, `writing/`. JS adapters cache widths, pass options, reconstruct rich segments and remeasure. | Supply bytes, language, features and dictionaries, share the kernel arithmetic. Inventory duplicated TS search, bidi, hyphenation, CJK, measuring and adjustment branches before removing them. |
| Composition | `pipeline/{blocks,build,columns,pages,sections,contents,references,resources,floats,callouts,text,code,composedPages}`, `table/`, `composed/`, `comics/`. | Port each pass state and its convergence test. Keep side columns, grids, floats, wrapping, notes, anchors, numbering, running furniture, TOC, glossary, index, exercises, frames, covers, folds and die cuts in the acceptance corpus. |
| Specialized content | `math/`, `music/`, `diagrams/`, `code/`, `exercises/`, `video/` and `postext-citeproc` (citeproc, fflate). Includes bundled MathJax, speech-rule-engine and optional Verovio. | Use explicit adapters and accessible source alternatives until native equivalents exist. A picture alone loses scientific semantics. |
| Incremental state | `bundle/layoutCache.ts`, `pipeline/build/{passTape,passResume,passRejoin,passReuse}.ts`, `ahead/`, `worker/{cacheKey,docPatch,protocol}.ts`. | Reuse the continuation signature and refusal tests. Track materialized blocks and changed pages. Avoid shipping full snapshots on every edit. |
| Tree, selection and paint | `vdt/`, `geometry/`, `annotate/`, `review/`, `paint/displayList/`. `vdt/compact.ts` owns the PVDT v1 object encoding, including typed arrays and undefined. Geometry can call back into text measurement. | Keep UTF-16 exchange offsets, font metrics and physical top-left sheet coordinates. Add cluster geometry and immutable shared page views. Keep protocol versions distinct. |
| Quality and print | `checks/`, `production/`, `conformance/`, `color/`, `dieCut/`, `contour/`, `pipeline/contentWarnings/`. | Compare warnings, severities, source ranges, color conversions, ink limits, image resolution, bleed, fold and finishing rules. |
| Browser renderers and UI | `html-backend/`, `canvas-backend/`, `svg/`, `raster/`, `react/`, `worker/`, `postext-viewer`, `postext-folio`, `postext-sandbox`. Browser APIs, React, Three, media and editor integration. | Keep host interaction, playback, windowing and WebGL here. Move page geometry, selection, font decisions, semantic order and reusable paint commands into Rust. |
| PDF | `postext-pdf/src/{pdf-backend,archive,print,fontCache,worker}`, pdf-lib, fontkit, jpeg-js, fflate and shared shaping. | Preserve glyph positions, searchable text, tagging, outlines, spot inks, overprint, profiles, marks, PDF/A, X and UA targets. Track #2417 separately. |
| EPUB and SCORM | `postext-epub/src/{fixed,reflowable,package,check}`, `postext-scorm/src/{manifest,player,fragments}.ts` use TS and fflate. | Split reflowable semantics from page geometry. Keep navigation, reading order, interactions, answer policy, media and packaging tests. A JS player in an output is distinct from requiring JS to create it. |
| Editorial interchange | `word/` (formatted and editable, OOXML change import), `postext-idml/src/{model,read,resolve,export,import,package}` and `writer/`. | Preserve styles, anchors, round trips, tracked edits and conflicts. A plain ZIP of text is insufficient. |
| Other publication | `jats/` (JATS and BITS), `braille/` (BRF, PEF, literary tables, Nemeth via speech), `html-backend/`, `postext-cli/src/{outputs,diagram}` (SVG, images, covers and variants). | Separate semantics, accessible metadata, image codecs and document display commands. Keep external validators optional. |

## Reference gates

- [#779](https://github.com/drnachio/postext/issues/779) measured real workloads and corrected
  an apparently faster but incorrect line-break result. [#1602](https://github.com/drnachio/postext/issues/1602)
  and [#1612](https://github.com/drnachio/postext/issues/1612) separated placement from measurement
  and paused a partial port. Later edit tapes supersede that historical snapshot.
- [#2403](https://github.com/drnachio/postext/issues/2403) added acceleration,
  [#1595](https://github.com/drnachio/postext/issues/1595) packaged a process client.
  At audit time only [#43](https://github.com/drnachio/postext/issues/43) (translations) and
  [#2417](https://github.com/drnachio/postext/issues/2417) (RTL screen readers) were open.
- `packages/postext-cli/scripts/{bench-layout,bench-typing,bench-edit,bench-watch,pass-trace,check-edits,check-resume}.ts`,
  `packages/postext/src/__bench__/`, `rust/bench/`, `.github/workflows/{layout-timing,measure-parity,ci,rust,python}.yml`.
  Run current parser/resume checks, Cookbook, guide and presets in addition to focused fixtures.
  The CLI's `vdtHash.ts` uses rounded positions, text and breaks. It omits glyph IDs, source maps,
  accessibility structure, references and warnings. Pair it with typed comparisons.
- CI also rebuilds the embedded WASM bytes with Rust 1.99.0 and binaryen 133, checks
  the source hash, runs EPUBCheck, veraPDF and JATS validation. The SDK job historically
  sparse-checks out just its own folder and downloads an executable. Native tests must run
  with no executable, an isolated cache and no host-generated layout or font measurements.
