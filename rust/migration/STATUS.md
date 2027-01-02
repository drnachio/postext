# Native engine verification

[2.0 release steps](RELEASE.md) · [Programme and exit criteria](README.md) · [Tracker](https://github.com/drnachio/postext/issues/2441) · [Decisions](DECISIONS.md) · [Conformance](CONFORMANCE.md) · [Review against 1.x](REVIEW.md) · [Composition](COMPOSITION.md) · [Measurements](BENCHMARKS.md) · [Initial audit of 1.149.1](AUDIT.md)

The 2.0.0 candidate uses the Rust engine. The
[release review](EXIT.md) maps the original inventory to the current
code, explains the reviewed differences and lists the remaining limits.
The [standalone paragraph comparison](PARAGRAPHS.md) includes the fixes
for inline objects and unplaced annotations. All 1,704 original controls
agree with the published 1.149.1. In a larger replay, 62 of 45,792
source cases have different cuts. The report keeps the original answers
separate from the extra calls used to investigate each difference.
The [table of formats and features](../../packages/postext-rust/README.md#formats-and-features)
records what each engine writes and who checked it. Rust runs as a
[library](../crates/engine/README.md), through the [SDK](../../packages/postext-rust/README.md),
in the native command and in [sessions](../crates/session/README.md) for
Node, Python, C and WebAssembly.

For pre-release comparisons a checkout on 1.x still builds the reference
engine by default. `pnpm --filter postext run build:reference` builds it
explicitly. A reference build cannot be packed. The 2.x build and
`pnpm --filter postext run build:native` use the same Rust module for the
API and worker. The [distribution policy](DECISIONS.md#484-keep-the-1x-engine-in-a-source-checkout-only)
also applies to site assets and installed commands. The
[Sandbox checks](sandbox/README.md#installed-modes-in-200) distinguish the historical 1.x
comparison from the later tests of each installed writer. The UI,
preview surfaces and compatibility APIs that accept edited page trees
still contain TypeScript. Only a source checkout builds the reference
compositor.

To test the payload, from the repository root with the workspace
dependencies, the Rust toolchain with `wasm32-unknown-unknown` and
Binaryen 133 (`wasm-opt` and `wasm-split`) installed:

```sh
node rust/scripts/session-wasm.mjs rust/target/web.wasm --web
export POSTEXT_WEB_WASM="$PWD/rust/target/web.wasm"
export POSTEXT_WEB_SHA256="$(shasum -a 256 "$POSTEXT_WEB_WASM" | cut -d' ' -f1)"
export POSTEXT_WRITERS_SHA256="$(shasum -a 256 "$POSTEXT_WEB_WASM.writers.wasm" | cut -d' ' -f1)"
pnpm turbo run build --filter='!web'
pnpm --filter postext run test:packaged
node rust/migration/package-check.mjs --all
node .github/scripts/jsr-publish.mjs --dry-run
pnpm turbo run build --filter=web
node rust/migration/site-check.mjs
```

The [site check](site-check.mjs) verifies the package receipt, the native
build ID and the browser URLs. It requires exactly one copy of each
shipped WASM file, including the optional writers and HarfBuzz subsetter.
It also checks for inline copies of the 1.x kernel and sample language
tables. It ignores local development and build caches.

On 31 December the production build stopped tracing 27,976,174 bytes of
WASM from five Markdown and `llms.txt` route handlers. They only need the
guide URL. All 10,991 prerendered `.body` files matched the preceding
build byte for byte. This removes server assets, with no change in browser
transfer. In a production preview, `?engine=typescript` still opened the
native 56-page Spanish *Señales*. Folio advanced from pages 2–3 to 4–5,
and the cover PDF matched the installed package's 1,359,980 bytes.

The [package check](package-check.mjs) unpacks the real tarballs into a
temporary consumer with no workspace imports and checks the shipped file
hashes, API and worker. Run the downstream suites with the same build before
considering a release. On 30 December those suites caught regressions in
editing, page selection and export that did not prevent previews from
opening. A successful package check alone cannot clear the release.

The installed [PDF worker](sandbox/README.md#pdf-publication-in-the-layout-worker)
composes and exports a chapter or a source project in Rust. The Sandbox
uses it for the PDF tab, the Books panel and the PDF inside a PMC package.
The [cover sheet PDF](sandbox/README.md#cover-sheets-in-the-layout-worker)
also comes from Rust, including the corresponding WebMCP download.
The worker returns [print findings](sandbox/README.md#checking-the-printed-revision) for the printed
project, chapter or sheet directly from Rust. The panel, placed PDF master
inspection, sheet design inputs, picture proofs and `postext-pdf` for
supplied page trees still use TypeScript.
On 31 December the installed worker agreed on all 10,380 pages of the
67 Sandbox editions when printing the project and when following the
chapter planner. The comparison covers text, line boxes, widths and page
links. Six editions initially reported missing glyphs. [Fresh recordings
with the corrected faces](CONFORMANCE.md#printed-symbols-in-six-public-editions-2818)
had none in office, press or CMYK output. The comparison against the 1.x
requests retains the old chapter inputs.

The [EPUB worker](sandbox/README.md#epub-publication-in-the-layout-worker)
writes both fixed and reflowable books in Rust, in the preview and in
the Books panel. TypeScript supplies media, prepares covers and draws
the reader. The public `postext-epub` writer for supplied VDTs still
runs in TypeScript. On 31 December the Sandbox reader opened 134 files
from 67 editions. EPUBCheck reported no findings in those archives.

The [SCORM tab and WebMCP](sandbox/README.md#scorm-publication-in-the-layout-worker)
publish 1.2 and 2004 courses through the Rust worker in both layouts.
All 268 complete and 24 partial packages passed the offline checks on
31 December. The browser checks covered grading, resuming a unit and
[separate attempts in Moodle](sandbox/README.md#checking-attempts-in-moodle-2823). The public `postext-scorm` adapter for
supplied page trees still writes its own packages.

The [Books HTML download](sandbox/README.md#html-publication-in-the-layout-worker)
uses the Rust reader writer for a single edition or for a file with a
version selector. The interactive HTML preview still draws the supplied
page trees in TypeScript. On 31 December all 67 fixed and 67 reflowable
files passed the offline page, link and image checks.

The [Manuscript IDML dialog and WebMCP](sandbox/README.md#idml-publication-in-the-layout-worker)
publish the source through Rust. The host chooses the fonts it may
send and packages companion files. On 31 December the public reader
reopened 201 files from 67 editions. An independent XML check verified
the parts, stories, pictures and condition references. The [desktop checks](desktop/README.md#adobe-indesign)
cover InDesign 2025 on Windows and 2026 and 2027 on macOS. A Mac can
report a missing face even when the exported PDF contains the right
outlines. Compatible fixed classroom masters switch answer marks and
edition labels. Other layouts report the limitations of a switch. Use
an active-only student export to keep hidden answers out of a handout.
The `postext-idml` API for supplied pages is still in TypeScript.

The installed [editable Word APIs](sandbox/README.md#editable-word-files-from-installed-packages)
use Rust to write book and plain copies, identify returned reviews,
recover missing maps and merge edits. The host adapts the results to
the existing editor types. The generic reader and converter for arbitrary
Word documents, embedding plans and the facsimile writer for supplied
pages in `postext/word` are still in TypeScript. Direct Rust and session
exports can produce all three variants. [Word on Windows](desktop/README.md#microsoft-word-for-windows)
retained the content of all five desktop inputs. The native CLI applied
a tracked change and located its comment against the original source.
The [returned-book checks](WORD-REVIEW.md) include the complete
facsimiles of Alf Layla, Hongloumeng and Paradise Lost.

The public `jatsDocument` and `bitsDocument` calls use the Rust
manuscript in the installed package. The [scholarly comparison](sandbox/README.md#scholarly-downloads-from-installed-packages)
checks XML, assets, warnings and metadata. The synchronous package and
Crossref functions on edited records still run in TypeScript.

The [embosser comparison](sandbox/README.md#braille-downloads-from-installed-packages)
also runs outside the checkout. The installed `postext/braille` uses the
Rust manuscript for both downloads and the same [literary translator](CONFORMANCE.md#literary-braille-in-20)
for short runs, custom tables and wrapping. The browser subpath shares
the layout module. For example, a consumer that needs
only a PEF file can skip the editable rows.

```ts
import { renderToPef } from 'postext/braille';

const edition = await renderToPef(
  { chapters: [{ id: 'one', markdown: '# Lanterns\n\nThe first light.' }], lang: 'en' },
  { identifier: 'lanterns-1', duplex: true },
);
console.log(edition.pageCount, edition.warnings);
const file = new TextEncoder().encode(edition.pef);
```

A check below speaks for its inputs, versions and fields, and for no others.

## The criterion

[Decision 433](DECISIONS.md#433-the-criterion-for-differences-with-1x)
sets the comparison with 1.x. A difference needs a cause and a check of
the result. On 31 December 2026 the owner confirmed Rust as the only
distributed engine and accepted differences after review. Keep the 1.x
results unchanged. Record a repair, a retained behaviour or a limitation
in the [release review](EXIT.md). A missing passage or an unexamined
difference still requires investigation.

## Try it without a JavaScript installation

From a source checkout with Cargo and the pinned Rust toolchain, run
the [SDK example](../../packages/postext-rust/examples/native.rs).

```sh
cd packages/postext-rust
cargo run --locked --no-default-features --features publication,bundled-fonts,pdf --example native
```

Cargo needs its packages on disk or the package registry at build time. The
checkout pins the example dependencies in `packages/postext-rust/Cargo.lock`. The example opens Markdown and a project in memory, places a
caret, previews and commits an edit, reads selections, paints, checks and
exports. It starts no other program. The `download` feature, which it leaves
out, adds the download of fonts and of a separately installed command.

## Phases

| Phase | Verified | Pending |
| --- | --- | --- |
| 0 · Inventory ([#2442](https://github.com/drnachio/postext/issues/2442), closed) | [Ledger of the running paths](AUDIT.md#kernel-ledger) and [baselines](BENCHMARKS.md) of 1.149.1 | [Reviewed execution paths and host responsibilities](EXIT.md#where-the-old-host-dependencies-ended-up) |
| 1 · Input ([#2443](https://github.com/drnachio/postext/issues/2443), closed) | [602 archives and 11 folders](CONFORMANCE.md#project-and-language-selection), [compact media](CONFORMANCE.md#compact-project-media-2598) and [books that continue a longer one](DECISIONS.md#389-a-book-may-go-on-from-a-longer-one). On 27 December 2026 the [parser](CONFORMANCE.md#structured-markdown) gave the blocks of 1.x in 3,479 chapters. [Text with faults](CONFORMANCE.md#text-wrapped-by-its-author-and-text-with-faults), [untidy manuscripts](CONFORMANCE.md#untidy-manuscripts-and-mathml) and [projects of older versions](CONFORMANCE.md#projects-saved-by-older-versions) were compared too | [Input and recovery review](EXIT.md#visible-text-order-and-supplied-positions) for decisions 446, 449 and 450 |
| 2 · Layout ([#2444](https://github.com/drnachio/postext/issues/2444), closed) | [Document trees](CONFORMANCE.md#the-document-trees-of-the-public-chapters-2702) equal to those of 1.x in 2,136 of 2,209 stored cases (in 12 more 1.x prints text over a hole), 392 of 431 public chapters, 194 of 222 Spanish ones and 172 of 252 chapters of the guide in twelve languages, with the [cause of each chapter that differs](CONFORMANCE.md#the-chapters-that-still-differ-one-by-one) and the [places of the painted letters](CONFORMANCE.md#the-letters-that-are-painted). The same in 109 of 147 chapters of [whole books](CONFORMANCE.md#whole-books-with-their-own-faces) and in 12,364 of 12,811 cases of [one setting](CONFORMANCE.md#one-setting-at-a-time-2727). [Variable fonts](CONFORMANCE.md#variable-fonts-2726) have the lines of 1.x in 35 cases. [Sections that start in the middle of a page](DECISIONS.md#440-a-section-that-starts-below-the-head-of-a-page-changes-the-sheets-on-the-next-page) change the sheets as in 1.x, and the [reduced cases](openers/chapter-rules.json) keep its places. The table of the first comparison gives the cause of each public chapter that differs | The [frame review](COMPOSITION.md#frame-results-after-the-book-corrections-2474) covers the 414 revised trees in 22,397 cases and 4,293 edit histories. The [chapter review](REVIEW.md#changes-since-the-first-review) and [full-book comparison](REVIEW.md#installed-sandbox-and-full-books) keep the differences from 1.x visible for #2451 |
| 3 · Page tree ([#2445](https://github.com/drnachio/postext/issues/2445), closed) | [8,626 geometry checks](CONFORMANCE.md#interactive-geometry), the [PVDT v1 codec](CONFORMANCE.md#rust-pvdt-v1-interchange) in both directions, and new compositions written as the 1.x tree ([ADR 366](DECISIONS.md#366-a-composed-book-as-the-document-tree-of-1x), 408, 409). [Annotated ranges](CONFORMANCE.md#annotations-sequences-of-edits-and-damaged-inputs) agree within 0.011 px | Done. Anchors and annotations of a host stay in TypeScript: the engine gives it ranges, ink and the spans of each edit |
| 4 · Edits ([#2446](https://github.com/drnachio/postext/issues/2446), closed) | An edit composes [its chapter](DECISIONS.md#363-an-edit-composes-its-chapter-not-the-book) or [the chapters it reaches](DECISIONS.md#365-a-structural-edit-composes-the-chapters-that-it-reaches), and gives the pages of a new composition. Books of 100 to 5,000 pages were timed, and [14,840 edits](CONFORMANCE.md#annotations-sequences-of-edits-and-damaged-inputs) of the public books were replayed | An edit in one long balanced chapter is over 16 ms at p95 ([ADR 427](DECISIONS.md#427-balancing-goes-on-reading-its-whole-chapter)), and so is a title in a book of 200 chapters |
| 5 · Drawing ([#2447](https://github.com/drnachio/postext/issues/2447), closed) | [Display list](CONFORMANCE.md#display-lists), [images without a GPU](CONFORMANCE.md#physical-image-output) and [3,144 printed pages](CONFORMANCE.md#printed-pages-of-the-public-books-2764) of 591 books compared as pictures: 406 books are the same, and each of the other titles has its cause. Tests cover clips, turned frames, markers and colour. [A window that goes through 5,000 pages](BENCHMARKS.md#a-window-on-a-book-of-5000-pages-2447) lists what it shows in 0.1 ms and draws it in 11 ms at the median | Done. The job `engine` of `rust.yml` runs the tests that need the `raster` feature |
| 6 · Publication ([#2448](https://github.com/drnachio/postext/issues/2448)) | [PDF](CONFORMANCE.md#rust-pdf-writer), with [vector figures that agree with librsvg](CONFORMANCE.md#vector-plates-against-librsvg-2454), at most 0.72 % of the pixels apart, and [print plates](CONFORMANCE.md#pictures-plates-and-special-inks-of-a-print-pdf-2729). [HTML and EPUB](CONFORMANCE.md#reading-formats), [Word](CONFORMANCE.md#paragraphs-changed-in-word-2719), [IDML](CONFORMANCE.md#native-idml-production), [courses](CONFORMANCE.md#course-packages), [JATS and BITS](CONFORMANCE.md#native-jats-bits-and-delivery-packages), and [Nemeth braille](DECISIONS.md#431-nemeth-braille-follows-the-code-and-not-the-speech-engine-of-1x) with a rule for each difference. [All 591 public books](CONFORMANCE.md#validators-on-the-native-outputs-2448) passed the six veraPDF and EPUBCheck runs. See the [desktop reports](desktop/README.md) and [Moodle attempts](sandbox/README.md#checking-attempts-in-moodle-2823) | [Orca and Evince](desktop/README.md#orca-with-evince-on-linux) exposed speech and table navigation limits on Linux ([#2832](https://github.com/drnachio/postext/issues/2832)). The certified braille review ([#2773](https://github.com/drnachio/postext/issues/2773)) is deferred until after 2.0. InDesign font activation and audience changes have [documented limits](desktop/README.md#adobe-indesign). [PEF validation](CONFORMANCE.md#pef-schema-and-page-limits) covers structure and page limits for 591 books. The content review ([#2791](https://github.com/drnachio/postext/issues/2791)) closed with [documented differences](DECISIONS.md#459-jats-and-bits-have-the-bytes-of-1x-unless-1x-loses-content) |
| 7 · Cargo and command ([#2449](https://github.com/drnachio/postext/issues/2449), closed) | The [test suite of the 1.x command](command-suite.sh) runs on the native one, and its 120 tests pass on macOS ARM64 and x86-64 (Rosetta, 2 January) | On 2 January the staged package with the engine at `3a1e6ccb1a` passed its tests, its examples and its documentation, and [another project](sdk-check.py) got the same bytes from the workspace, the checkout and the package. The archive measured 10,254,205 bytes against the 10 MiB limit. The [Rust workflow](https://github.com/drnachio/postext/actions/workflows/rust.yml?query=branch%3Adevelop) tests the workspace on Linux (x64 and ARM), macOS, Windows and Rust 1.88. The [first manual upload](RELEASE.md) is `postext-verovio`. The `postext` name already has releases |
| 8 · Hosts ([#2450](https://github.com/drnachio/postext/issues/2450), closed) | [1,737 sessions and 15,951 replies](CONFORMANCE.md#checking-the-same-session-calls-on-a-second-machine-2451) agree in Rust and Python on macOS, Linux and Windows, and in Node, WASM, a browser and its worker on the Mac. In the [layout worker](CONFORMANCE.md#the-native-engine-in-the-layout-worker-2725), 423 of 423 public chapters keep the pages of a new layout after edits | See the [worker limits](#in-the-layout-worker). The `sessions` job in `rust.yml` compares hosts |
| 9 · Adoption ([#2451](https://github.com/drnachio/postext/issues/2451)) | [Recorded differences](REVIEW.md), [installed modes](sandbox/README.md#installed-modes-in-200), [desktop checks](desktop/README.md) and [candidate measurements](BENCHMARKS.md#release-candidate-on-2-january-2027) | The [offline rollback](RELEASE.md#rehearse-a-return-to-the-last-published-version) restored 1.149.1. Check [CI](../../.github/workflows/rust.yml) on the reviewed source and follow the [release steps](RELEASE.md) |

## Limits of the native engine

### In the layout worker

A reference checkout can send a whole document to TypeScript on a refusal.
The statistics give the reason in `engineReason`. The distribution contains
no reference entry point. Its worker uses the same engine as the direct API.

| Case on 30 December | Installed engine |
| --- | --- |
| Outline, citations, numbering, glossary and whole books with chapter styles | Composed in Rust. See [the chapter checks](sandbox/README.md). |
| Editing layout (`editing`) | Rust keeps typed spaces, blank lines, forced breaks and the source of shuffled exercise answers. The editing and print views use separate document revisions. |
| Standalone diagram preview | The [installed reader and renderer](sandbox/README.md#installed-diagram-apis-on-31-december-2026) use Rust for parsing, layout, drawing and geometry. A host can supply label widths. The older readers and painters stay in the checkout. |
| Stories passed between separately composed chapters | Rust queues the remainder in a named frame. Keep the same fonts and resources across sessions. [Decision 490](DECISIONS.md#490-a-host-can-place-a-story-across-sessions). |
| Scores | The worker starts the music engine. Use `initMusicEngine()` for notation in a direct build. Without it the synchronous API can compose the chapter with blank space for the score. |
| Family without a font file | May substitute a bundled font. Provide the original file to reproduce the book. |
| Unrecoverable session failure | The build rejects with the reason. |

### Errors: nothing is written

The engine returns an `Error`, and the command prints its text and ends with status 1. A wrong option ends with
status 2. The words before the colon name the kind, for example `unsupported operation`, `invalid setting`,
`limit exceeded`, `layout failed` or `export failed`.

| Where | Case | Message |
| --- | --- | --- |
| Project | A `preset.json` that cannot be read, lacks a field or has a `version` other than 1 and 2 | `invalid preset.json: …`, `unsupported version: manifest …` |
| | A file that `preset.json` names and is not there, in the command | `Missing file "…" (named in preset.json)`, or `Missing bundle file "…"`. The library goes on, with the warning `missingImage` |
| Settings | A page without width or height, or without room for its columns | `invalid setting: page margins, columns and gutter leave no usable frame` |
| | A resolution under 1 or over 96,000 dpi | `invalid setting: invalid page resolution` |
| | Body text without size or line height ([460](DECISIONS.md#460-a-setting-changes-the-page-as-in-1x-unless-1x-breaks-its-own-rule)) | `invalid setting: the body text has no size` |
| | An index without line height | `layout failed: invalid font size or line height` |
| | A measure that is no number, or an unknown unit, writing mode or page layout | `invalid setting: dimension needs a number`, `unknown dimension unit …`, `unknown writing mode …`, `unknown page layout …` |
| | A citation style that the engine does not have, in a book with citations | `unsupported operation: unknown CSL style …` |
| Layout | A note so tall that its first line does not fit on a page | `layout failed: note separator and one line exceed a full frame` |
| | A Markdown construct that no reader takes, in a chapter or in the text panel of a comic | `unsupported operation: unresolved Markdown construct in chapter …`, `unresolved Markdown in a text panel`. It is a guard: no text is known that reaches it, and none of [5,000 damaged manuscripts](CONFORMANCE.md#untidy-manuscripts-and-mathml) did |
| Pictures | An SVG that shows a picture of another file | `image inside an SVG picture` in PDF, PNG, JPEG and WebP |
| | An SVG that runs a script or asks for a file outside | `active or externally linked SVG` in EPUB, courses and IDML. IDML and the cover of an EPUB also refuse animation. PDF, images and HTML with fixed pages draw it, and run nothing |
| | A picture file of an unknown type | `image type for …` |
| | A film that uses its own file, or an SVG, as its poster | `video … uses the playback file as a poster`, `expected a video poster bitmap` |
| | A cover of an EPUB that is no picture | `EPUB cover image` |
| Fonts | A font file that cannot be read | `invalid font: …` |
| | A family or a sign that no face has, with `strict_fonts` (Rust API) | `missing font family: …` |
| | A font that forbids embedding | `embedding forbidden by …` in PDF, `outline embedding restricted for …` in SVG and in the halo of a PDF |
| PDF | A print standard other than PDF/X-1a and PDF/X-4 | An unknown `print.standard` counts as none, with a warning. An unknown value of `--pdfx` ends with status 2 |
| | `pdfGeneration.colorSpace` other than `rgb`, `cmyk` and `grayscale`, when it is forced | `invalid setting: PDF colour space …` |
| | A form field without a name, with an empty part in it, or with the name of a group of fields | `empty form field name`, `empty component in field …`, `… used as both field and group` |
| | Fields that calculate each other in a loop | `cyclic form calculation` |
| | Embedding turned off, or whole faces asked for with a CFF, collection or variable font (Rust API) | `PDF requires embedded fonts`, `full embedding for this font format` |
| | An unknown profile in the settings, or two that exclude each other, with `onConflict: "error"` | `invalid setting: PDF conformance: …`. Without it, the unknown one is left out or the nearest one is written, with the warning `pdfConformanceConflict` |
| | Transparency in PDF/A-1 or PDF/X-1a, in the same strict mode | `transparency in an opaque PDF target` |
| PDF, SVG | A group with the blend `destination-in` | `PDF destination-in group`, `SVG destination-in group`. The engine never makes one from a book |
| | An INDD file in `import-idml` | `export the InDesign document as IDML before opening it` |
| | A cover without a print version | `the book has no print version, …` |
| Rust API | A proof tree given to `braille::nemeth` | `proof tree in Nemeth`. In a book its TeX is written, with the warning `braille.mathFallback` |
| | A language without hyphenation patterns given to `Dictionary` | `no dictionary for …`. In a book the English patterns are used, with the warning `hyphenationFallback` |

A build of the crate without one of its features says so: `enable the pdf feature to publish PDF`, `enable the course
feature to publish SCORM`, `enable the raster feature to encode images`, `enable raster to include images in PDF` and
`enable pdf-variations to instantiate this face`. The command has them all.

### Limits

`Error::Limit` names the limit. These are the ones that a book could meet. The others bound damaged or hostile files.

| Message | Limit |
| --- | --- |
| `pages`, `float pages` | `EngineOptions::max_pages`, 100,000 |
| `callout nesting` | 64 boxes or groups of columns, one inside another |
| `table cells` | 1,024 columns, or 1,000,000 cells |
| `page grid items`, `page grid expansion`, `page module expansion` | What one [composed page](COMPOSITION.md#refused-or-left-as-text) repeats |
| `archive size`, `file size`, `project size`, `manifest size`, `file count` | 512 MiB for a bundle, 256 MiB for a file, 1 GiB in all, 16 MiB for `preset.json` and 65,535 files (`project::Limits`) |
| `font size` | 128 MiB for a face |
| `publication bytes`, `raster pixels` | `ExportOptions`: 512 MiB for a file and 64 million pixels for an image |
| `plate projection (64 inks)` | 64 inks in a print job |
| `formula length`, `formula complexity`, `formula nesting` | 65,536 bytes, or a tree too deep. Not an error of the book: the source is printed, with the warning `math-error` |

### Warnings: something is left out or changed

| Where | Case | Code | What happens |
| --- | --- | --- | --- |
| Text | An unknown directive (`:::banana`) | `unknownDirective` | Its line is set as text, as in 1.x |
| | A sign that no face has | `glyphFallback`, `glyphFallbackAt` | An empty box in the PDF |
| | A cited key, a note or a target that does not exist | `unknownCitationKey`, `undefinedFootnote`, `unknownResourceId` | The mark is printed without what it calls. A reference prints `?` |
| | `:::references` and `:::bibliography` in a build of the engine or the SDK without the feature `csl` | `unsupported-directive`, and `specialized-source` for the citations | The list is left out. See below |
| | A diagram of a type that is not drawn | `diagram` | An empty box, as in 1.x |
| | A score that nothing engraves | `score-engraving` | Empty room. The command and the feature `music` of the SDK engrave it |
| | A part design with an element of an unknown kind | `part-element` | The element is left out |
| | A [composed page](COMPOSITION.md#refused-or-left-as-text) without a template, or a story after its 16th page | `templateUnknown`, `frameContinuationLimit` | Text in the flow, or past the edge of its frame and off the paper |
| Formulas | More than about 18 inferences one above another in a proof tree (21 without labels) | `math-error` | The source is printed ([ADR 442](DECISIONS.md#442-proof-trees-are-balanced-with-measured-widths-as-in-mathjax)) |
| | A mark that MathJax does not have, or a formula that it refuses | `math-error`, `math` | The source is printed, as in 1.x |
| Pictures | An SVG with a filter, a tile pattern, a drawing inside it, a clip of several shapes or clipped mitres, in a PDF | `pdfRasterizedSvg` | The picture is drawn as pixels |
| | A print master that is encrypted or cannot be read | `printMasterUnreadable` | The PDF prints the preview |
| | A picture whose file is missing, in the library | `missingImage`; `image.missing` in IDML, `pictureMissing` in Word | A grey area, an empty frame in IDML and nothing in Word ([ADR 420](DECISIONS.md#420-a-missing-picture-leaves-a-grey-area-and-the-export-goes-on)) |
| | A Markdown image that names no picture of the book | `gfmImageUnresolved` | Left out |
| | A film or a poster of a bundle that is missing | `bundle-video`, `bundle-poster` | Ignored |
| PDF | Marks of a white or a varnish that the print job does not have | `finishInkDropped` | Left out |
| | A second form field with the name of another and other settings | `pdfFieldConflict` | The first definition is kept |
| | A form field whose font cannot go whole into the file | `pdfReadOnlyFont` | It cannot be filled in |
| HTML, EPUB | A font without a licence to go with the file | `font-withheld` | The reader uses another face |
| Word | A page wider or taller than 22 inches, in the facsimile | `docx.page-too-large` | The file is written, as in 1.x. Word makes the page smaller and loses drawings near its far edges |
| | A font with PostScript outlines, a variable font without static files, or one that may not be edited | `docx.font.cff`, `docx.font.variable`, `docx.font.restricted` | The font stays out of the file |
| | A formula that Office Math cannot hold, as one with several labels | `docxTexSource` | Its TeX stays as text |
| | An SVG with scripts or links to other files | `picture-format`, `pictureFormat` | The picture is left out |
| | A block without a form in Word | `docxSource` | Its Markdown stays as text |
| JATS, BITS | A score in the text, or a comic | `jats.blockUnsupported`, `bits.blockUnsupported` | Left out |
| | A resource without a form in the tag set | `jats.resourceUnsupported`, `bits.resourceUnsupported` | Left out, or its source as text |
| | An index mark in a caption or in the heading of a box | `bits.indexMarkUnplaced` | The entry of the index has no pointer to it |
| Braille | A character without a sign in the code of the book | `braille.untranslated` | Left out |
| | An accented letter, or a sign, that the code lacks | `braille.accentDropped`, `braille.borrowedSign` | Written without the accent, or with the sign of UEB |
| | A score, or a block such as a comic | `braille.skipped` | Left out |
| | A picture without a caption or a description, the labels on a picture, the pictures in the cells of a table, the title of a `:::frame`, the pictures in the design of a heading, a part or a page, or the words that a page takes from its attributes | `braille.skipped` | Left out |
| | A formula without signs in Nemeth, a proof tree among them | `braille.mathFallback` | Its TeX in literary braille |
| | Grade 2 in a language other than English | `braille.gradeUnavailable` | Grade 1 |
| IDML | Reflow of Arabic paragraphs through the 1.x writer for supplied pages | `text.rtl` | The native writer preserves direction in both line modes ([#2816](https://github.com/drnachio/postext/issues/2816)) |
| | A switchable classroom master | `exercise.hiddenAnswers` | Changing audience can reveal solutions. For learners deliver only the active student variant ([desktop checks](desktop/README.md#switching-classroom-editions-2831-2843-2844)) |
| | Exercise markings or axis variables that cannot switch with the text | `exercise.byAudience`, `variable.byAxis` | Fixed at the active value. Export the active editions separately, especially with reflow, individual frames or incompatible layouts |
| | Inline objects in stories that InDesign breaks, and kanbun marks | `text.inline`, `text.vertical.kunten` | Left out |
| | A rounded table, a form field in turned text, or a table set vertically | `table.radius`, `field.rotated`, `text.vertical.table` | Square corners, a field that is not turned, and a turned table with horizontal cells |
| Course | An exercise laid over a page, in a reflowable course | None ([ADR 373](DECISIONS.md#373-findings-about-comics-exercises-marks-and-the-places-of-a-page)) | Left out. The fixed course has it |

**Can a documented directive reach `unsupported-directive`?** Not with the command, or with the SDK and its feature
`publication`, which includes `csl` and is on by default.
On 27 December the command read 1,164 small chapters, each with one documented directive: as written in the
documentation, empty or never closed, and in the text, boxes, exercises, solutions, columns, parts, frames, page fences,
modules, lists and quotations. None gave the warning.
A build of `postext-engine` or of the SDK with `default-features = false` and without `csl` does give it, for
`:::references` and `:::bibliography`.

## Differences with 1.x that are kept

This historical list records the reasons for the original differences.
The [review by subject](EXIT.md#reading-the-earlier-decisions) includes
related decisions and identifies the corrections and limits that now apply.

| Subject | Decisions |
| --- | --- |
| The document tree and the public chapters | [391](DECISIONS.md#391-the-tree-of-a-composed-page-describes-its-frames-in-their-own-coordinates), [406](DECISIONS.md#406-repeated-hyphens-whole-labels-and-named-places), [408](DECISIONS.md#408-where-the-document-tree-differs-from-that-of-1x), [409](DECISIONS.md#409-the-document-trees-of-the-public-chapters) |
| Whole books, and one setting at a time | [413](DECISIONS.md#413-the-pages-of-whole-books), [415](DECISIONS.md#415-settings-are-compared-one-at-a-time) |
| Closing bands, parts and vertical pages in small documents: a closing cut is raised again, no title is cut from its text, and a box does not run off a vertical page | [452](DECISIONS.md#452-closing-bands-parts-hidden-titles-and-vertical-pages-follow-the-page-rules-of-1x) |
| Whole books: no column left empty when a figure moves after a page-wide box | [453](DECISIONS.md#453-whole-books-follow-1x-in-the-limits-of-their-trials-and-in-what-crosses-the-side-column) |
| Content in frames: right-to-left and vertical frames, code that keeps its words, overflowing text that is printed | [454](DECISIONS.md#454-a-frame-of-a-composed-page-treats-each-kind-of-content-as-a-box-does) |
| Frames that end, are sized and tell what they hold as in 1.x | [479](DECISIONS.md#479-frames-end-and-tell-what-they-hold-as-in-1x) |
| Holes: text keeps clear of them on mirrored, right-to-left and vertical pages | [455](DECISIONS.md#455-text-keeps-clear-of-holes-in-every-direction-and-wrap-gives-the-notices-of-1x) |
| Public chapters: the closing cut that 1.x loses, round dots, measured bold words, breaks in Thai and edges of highlights | [456](DECISIONS.md#456-closing-pages-and-what-the-trees-of-the-public-chapters-record) |
| Frames that end after a group of columns, and notes on the page of a part | [457](DECISIONS.md#457-empty-chapters-parts-listings-tables-and-groups-of-columns-are-divided-as-in-1x) |
| Text: dates that do not exist, the replacement text of vertical lines read from the right, and links on part of an Arabic word | [458](DECISIONS.md#458-small-rules-of-the-text-follow-1x) |
| JATS and BITS: diagrams, Markdown tables, alternate texts, macros, start numbers and versions, which 1.x loses | [459](DECISIONS.md#459-jats-and-bits-have-the-bytes-of-1x-unless-1x-loses-content) |
| One setting: upright Arabic titles, the last band of columns made even, and balancing kept before a page-wide box | [460](DECISIONS.md#460-a-setting-changes-the-page-as-in-1x-unless-1x-breaks-its-own-rule) |
| InDesign files and courses | [462](DECISIONS.md#462-indesign-files-and-courses-follow-the-content-of-1x) |
| HTML and EPUB: words, metadata and structure | [463](DECISIONS.md#463-html-and-epub-files-say-what-those-of-1x-say) |
| Word files and braille | [464](DECISIONS.md#464-word-files-and-braille-follow-the-content-of-1x) |
| Files that would break their own standard: an unknown print standard, outside pictures, and signs without a glyph | [465](DECISIONS.md#465-a-publication-that-breaks-its-own-standard-says-so) |
| Boxes and figures beside text, holes, notes, parts and frames in random chapters, with the faults still open | [467](DECISIONS.md#467-random-chapters-with-wraps-holes-parts-notes-and-frames) |
| Findings: what 1.x tells twice, in another place or not at all | [468](DECISIONS.md#468-every-difference-in-the-findings-of-a-book-has-a-cause) |
| Lines of Chinese, Japanese and Korean: marks that hang and words that stay whole | [469](DECISIONS.md#469-characters-measured-one-by-one-are-painted-one-by-one-and-a-mark-that-hangs-is-outside-the-line) |
| Painted letters, vertical text, designs in several scripts and citation styles | [470](DECISIONS.md#470-every-public-chapter-that-differs-has-its-cause-and-painted-letters-are-compared-too) |
| Holes that keep boxes, titles and tables away, and stories that jump with templates, spreads and modules | [471](DECISIONS.md#471-blocks-keep-clear-of-holes-and-jumps-templates-spreads-and-modules-go-on-together) |
| Lines that a paragraph gives with `{breaks="…"}` | [472](DECISIONS.md#472-a-paragraph-keeps-the-lines-that-it-gives) |
| Edits that give the pages of a new composition | [473](DECISIONS.md#473-an-edit-knows-what-the-composition-before-tried-and-what-each-chapter-asked-for) |
| Citations and works in braille | [474](DECISIONS.md#474-braille-has-the-citations-and-the-list-of-works-of-the-printed-book) |
| Citations and works in every bundled style | [475](DECISIONS.md#475-citations-and-works-are-written-as-citeproc-js-writes-them-except-for-its-faults) |
| Words of chips, notes of verse and notes of figures in braille | [476](DECISIONS.md#476-braille-has-the-words-of-chips-the-notes-of-verse-and-the-notes-of-figures) |
| Figures and tables that the text refers to in braille, and chips and notes in a reading | [477](DECISIONS.md#477-braille-has-the-figures-and-tables-that-the-text-refers-to-and-a-reading-keeps-its-chips-and-notes) |
| Figures named only in the last notes, the own words of a figure, marks in a reading, and parts in braille | [478](DECISIONS.md#478-the-print-has-the-figures-that-only-the-last-notes-name-and-braille-has-the-title-of-a-part) |
| Random books: spaces, titles, boxes, figures, closing cuts and the words of the tree, with the faults of 1.x that are not followed | [480](DECISIONS.md#480-spaces-titles-boxes-and-words-of-random-books-are-set-as-in-1x) |
| Books of several chapters: the counts of pages, running heads, marks and breaks | [481](DECISIONS.md#481-the-chapters-of-a-book-are-joined-and-each-counts-its-own-pages) |
| Text, marks and sections | 327, 328, 337, 345, 346, 347, 349, [407](DECISIONS.md#407-justified-texts-of-a-design) |
| Notes, indexes, tables and boxes | 330, 331, 338, 340, 342 |
| Figures, holes in the leaves and columns | 336, 341, 343, 344, [348](DECISIONS.md#348--holes-through-the-leaves-2688), [404](DECISIONS.md#404-give-a-figure-the-place-its-author-asks-for), [405](DECISIONS.md#405-figures-around-openers-page-wide-boxes-and-closing-columns) |
| Labels, diagrams, exercises and comics | [375](DECISIONS.md#375-one-diagram-is-drawn-by-composing-a-page-of-its-own), [387](DECISIONS.md#387-the-labels-of-a-figure-on-its-picture), [421](DECISIONS.md#421-exercises-wider-than-their-box-and-typed-spaces-between-words), [428](DECISIONS.md#428-a-slip-in-a-comic-script-does-not-stop-the-book), [429](DECISIONS.md#429-links-and-steps-of-a-diagram-on-a-screen) |
| Findings and frames of composed pages | [360](DECISIONS.md#360-overlaps-on-composed-pages-are-read-from-the-pages), [370](DECISIONS.md#370-one-list-of-findings-in-the-words-of-1x), [373](DECISIONS.md#373-findings-about-comics-exercises-marks-and-the-places-of-a-page), [390](DECISIONS.md#390-what-a-composed-page-changed-and-what-a-frame-still-needs), [392](DECISIONS.md#392-a-story-of-a-frame-can-hold-pictures-and-boxes-and-still-be-fitted), 454, 455 and 457. [One list](COMPOSITION.md#composed-pages-beside-1x) has them all |
| PDF, plates and pictures | [417](DECISIONS.md#417-print-pictures-keep-the-values-of-their-file), [420](DECISIONS.md#420-a-missing-picture-leaves-a-grey-area-and-the-export-goes-on), [424](DECISIONS.md#424-printed-pages-are-compared-as-pictures). The colours of vector figures in 1.x are a fault ([#2768](https://github.com/drnachio/postext/issues/2768)) |
| Covers and command | [368](DECISIONS.md#368-the-native-command-works-on-several-books-versions-and-files-at-once), [369](DECISIONS.md#369-a-print-cover-is-a-document-that-the-engine-composes-as-any-other), [388](DECISIONS.md#388-the-tests-of-the-1x-command-run-on-the-native-one) (its note on the network is replaced by [423](DECISIONS.md#423-the-native-command-downloads-the-fonts-of-a-book)) |
| HTML and EPUB that reflow | [354](DECISIONS.md#354-the-icon-of-a-label-tab-is-a-drawing-of-its-box-and-a-tint-is-a-color-of-the-picture), [355](DECISIONS.md#355-a-reflowable-publication-writes-the-rules-of-the-boxes-that-it-uses), [356](DECISIONS.md#356-rules-of-the-text-tables-captions-and-code-in-reflowable-publications), [357](DECISIONS.md#357-notes-generated-lists-and-marks-in-the-text-keep-their-structure-in-reflowable-books), [422](DECISIONS.md#422-words-of-svg-figures-as-outlines-in-html-and-epub), [430](DECISIONS.md#430-marks-of-the-text-in-reflowable-books-and-in-word) |
| Facsimile Word and InDesign | [353](DECISIONS.md#353--boxes-drawn-with-their-own-shape-2692-2689), [358](DECISIONS.md#358-word-and-idml-place-a-composed-frame-as-its-page-does), [385](DECISIONS.md#385-comics-in-html-epub-word-and-indesign), [389](DECISIONS.md#389-a-book-may-go-on-from-a-longer-one) |
| Word | 394 to 402, listed in [Conformance](CONFORMANCE.md#designed-chapters-of-the-public-books-2679), and [403](DECISIONS.md#403-the-import-of-a-word-file-changes-whole-paragraphs-of-the-source) for the import |
| Nemeth braille | [431](DECISIONS.md#431-nemeth-braille-follows-the-code-and-not-the-speech-engine-of-1x) |


## Read a latency result

p50 / p95 / p99 in ms on an Apple M4 with 32 GiB. Each row links its method.
A result is for that kind of edit only, and for the engine of its day.

| Edit | Day | Time |
| --- | --- | --- |
| [One sheet that stands alone](BENCHMARKS.md#edits-of-composed-pages-again), 5,000 pages | 28 December | 0.044 / 0.046 / 0.052 |
| [The same, with a labelled picture](BENCHMARKS.md#edits-of-composed-pages-again) | 28 December | 0.044 / 0.045 / 0.048 |
| [A word in balanced columns](BENCHMARKS.md#letters-in-balanced-columns-2701), 320 pages in one chapter | 25 December | 0.15 / 21.42 / 21.94 |
| [A sentence, the same book](BENCHMARKS.md#a-sentence-in-a-long-chapter-2026-12-26-2701) | 26 December | 15.74 / 21.90 / 22.64 |
| [A clause](BENCHMARKS.md#sentences-in-books-of-many-chapters-2701), 2,399 pages in 200 chapters | 25 December | 0.76 / 2.51 / 4.93 |
| [A title](BENCHMARKS.md#edits-that-change-blocks-titles-or-sheets-2701), 2,443 pages in 200 chapters with contents | 25 December | 19.93 / 21.65 / 21.80 |

[Whole books by step, and each format](BENCHMARKS.md#the-engine-of-28-december-2026-2444-2448-2474),
were timed on 28 December.

In the [layout worker](BENCHMARKS.md#both-engines-in-the-layout-worker-of-a-browser-2725)
of a browser, the median letter took 2.5 to 6.5 ms with the native engine and
12.3 to 44.5 ms with the TypeScript one, in five chapters. 4, 8 and 16 ms are
goals and not promises.

## Before publishing 2.0

- Run the [workflows](../../.github/workflows/rust.yml) and get them green.
- Compare with the font files of the book. With other faces the lines are others.
- Keep reports that failed or are missing in sight. Valid XML does not
  prove that [InDesign opens a file](CONFORMANCE.md#optional-indesign-round-trip),
  and a valid PDF does not prove how a screen reader reads it. The
  [reader tests](desktop/README.md#orca-with-evince-on-linux) cover
  both engines and an independent file. Keep the limits of each viewer
  visible when recommending an accessible edition.
- Look at Word files on paper or in the target program. With other fonts, a
  page can hide [the end of a paragraph](CONFORMANCE.md#fixed-body-warning-after-2668).
- Keep the manuscript and the catalog of resources from before a Word review.
  Older readers of these files could write a correction
  [in another field](CONFORMANCE.md#edit-independent-word-heading-fields-2630),
  [in another source](CONFORMANCE.md#review-a-figure-in-its-original-chapter-2643)
  or [with other emphasis](CONFORMANCE.md#direct-and-inherited-italic-in-a-word-return-2663).
- Regenerate PDFs of older 1.x versions with long notes in groups of columns:
  a definition could be printed [outside the page](CONFORMANCE.md#long-definitions-before-2674).
- Keep 1.x executable only in a checkout, alongside its test fixtures. To
  compare, rebuild the reference there and open a saved document in a
  separate session. To roll back a deployment, restore the previous release.
  Never carry a handle, revision or cache across engines.
