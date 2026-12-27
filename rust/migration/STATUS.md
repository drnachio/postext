# Native engine verification

[Programme and exit criteria](README.md) · [Tracker](https://github.com/drnachio/postext/issues/2441) · [Decisions](DECISIONS.md) · [Conformance](CONFORMANCE.md) · [Composition](COMPOSITION.md) · [Measurements](BENCHMARKS.md) · [Initial audit of 1.149.1](AUDIT.md)

State of `develop` on 27 December 2026. 1.x is still the default in every
package. The native engine runs where a program asks for it:

- in Rust, with the [engine](../crates/engine/README.md) or the [SDK](../../packages/postext-rust/README.md);
- as the command `postext-native`;
- in Node, Python, C and WebAssembly, with a [session](../crates/session/README.md);
- in the layout worker of `postext`, with `engine: 'native'`
  ([ADR 410](DECISIONS.md#410-the-native-engine-in-the-layout-worker)).

A check below speaks for its inputs, versions and fields, and for no others.

## The criterion

Set by the owner on 26 December 2026: **the native engine must behave as
1.x, except where the old behaviour is a fault that the new one
corrects.** A difference that corrects a fault stays, with a decision that
explains it. Any other difference is work to do. A stored result of 1.x is
never edited to hide one.

## Try it without a JavaScript installation

From a source checkout with Cargo and the pinned Rust toolchain, run
the [SDK example](../../packages/postext-rust/examples/native.rs).

```sh
cd packages/postext-rust
cargo run --no-default-features --features publication,bundled-fonts,pdf --example native
```

Cargo needs its packages on disk or the package registry at build time. The
`Cargo.lock` of this package is not in the repository, so the first build
writes one. The example opens Markdown and a project in memory, places a
caret, previews and commits an edit, reads selections, paints, checks and
exports. It starts no other program. The `download` feature, which it leaves
out, adds the download of fonts and of the 1.x executable.

## Phases

| Phase | Verified | Pending |
| --- | --- | --- |
| 0 · Inventory ([#2442](https://github.com/drnachio/postext/issues/2442), closed) | [Ledger of the running paths](AUDIT.md#kernel-ledger) and [baselines](BENCHMARKS.md) of 1.149.1 | The review of the ledger at the change of default belongs to #2451 |
| 1 · Input ([#2443](https://github.com/drnachio/postext/issues/2443)) | [602 archives and 11 folders](CONFORMANCE.md#project-and-language-selection), [compact media](CONFORMANCE.md#compact-project-media-2598) and [books that continue a longer one](DECISIONS.md#389-a-book-may-go-on-from-a-longer-one). On 19 December 2026 the [parser](CONFORMANCE.md#structured-markdown) gave the blocks of 1.x in 3,479 chapters | That parser comparison has to run again: later decisions fill fields and fix spaces as the text is read (ADR 327 and 334). Malformed input, uncommon directives and old rule versions need their own checks |
| 2 · Layout ([#2444](https://github.com/drnachio/postext/issues/2444)) | [Document trees](CONFORMANCE.md#the-document-trees-of-the-public-chapters-2702) equal to those of 1.x in 2,144 of 2,209 stored cases, 373 of 431 public chapters and 185 of 222 Spanish ones. The same in 104 of 147 chapters of [whole books](CONFORMANCE.md#whole-books-with-their-own-faces) and in 12,012 of 12,811 cases of [one setting](CONFORMANCE.md#one-setting-at-a-time-2727). [Variable fonts](CONFORMANCE.md#variable-fonts-2726) have the lines of 1.x in 35 cases. [Sections that start in the middle of a page](DECISIONS.md#440-a-section-that-starts-below-the-head-of-a-page-changes-the-sheets-on-the-next-page) change the sheets as in 1.x, and 3,129 [reduced cases](openers/chapter-rules.json) keep its places. The table of the first comparison gives the cause of each public chapter that differs | The last differences of small documents ([#2785](https://github.com/drnachio/postext/issues/2785), [#2790](https://github.com/drnachio/postext/issues/2790)). The checklists of [#2474](https://github.com/drnachio/postext/issues/2474) (composed pages) and [#2680](https://github.com/drnachio/postext/issues/2680) (public books) |
| 3 · Page tree ([#2445](https://github.com/drnachio/postext/issues/2445)) | [8,626 geometry checks](CONFORMANCE.md#interactive-geometry), the [PVDT v1 codec](CONFORMANCE.md#rust-pvdt-v1-interchange) in both directions, and new compositions written as the 1.x tree ([ADR 366](DECISIONS.md#366-a-composed-book-as-the-document-tree-of-1x), 408, 409). [Annotated ranges](CONFORMANCE.md#annotations-sequences-of-edits-and-damaged-inputs) agree within 0.011 px | Done. Anchors and annotations of a host stay in TypeScript: the engine gives it ranges, ink and the spans of each edit |
| 4 · Edits ([#2446](https://github.com/drnachio/postext/issues/2446)) | An edit composes [its chapter](DECISIONS.md#363-an-edit-composes-its-chapter-not-the-book) or [the chapters it reaches](DECISIONS.md#365-a-structural-edit-composes-the-chapters-that-it-reaches), and gives the pages of a new composition. Books of 100 to 5,000 pages were timed, and [14,840 edits](CONFORMANCE.md#annotations-sequences-of-edits-and-damaged-inputs) of the public books were replayed | An edit in one long balanced chapter is over 16 ms at p95 ([ADR 427](DECISIONS.md#427-balancing-goes-on-reading-its-whole-chapter)), and so is a title in a book of 200 chapters |
| 5 · Drawing ([#2447](https://github.com/drnachio/postext/issues/2447)) | [Display list](CONFORMANCE.md#display-lists), [images without a GPU](CONFORMANCE.md#physical-image-output) and [3,144 printed pages](CONFORMANCE.md#printed-pages-of-the-public-books-2764) of 591 books compared as pictures: 406 books are the same, and each of the other titles has its cause. Tests cover clips, turned frames, markers and colour. [A window that goes through 5,000 pages](BENCHMARKS.md#a-window-on-a-book-of-5000-pages-2447) lists what it shows in 0.1 ms and draws it in 11 ms at the median | Done. The job `engine` of `rust.yml` runs the tests that need the `raster` feature |
| 6 · Publication ([#2448](https://github.com/drnachio/postext/issues/2448)) | [PDF](CONFORMANCE.md#rust-pdf-writer), with [vector figures that agree with librsvg](CONFORMANCE.md#vector-plates-against-librsvg-2454), at most 0.72 % of the pixels apart, and [print plates](CONFORMANCE.md#pictures-plates-and-special-inks-of-a-print-pdf-2729). [HTML and EPUB](CONFORMANCE.md#reading-formats), [Word](CONFORMANCE.md#paragraphs-changed-in-word-2719), [IDML](CONFORMANCE.md#native-idml-production), [courses](CONFORMANCE.md#course-packages), [JATS and BITS](CONFORMANCE.md#native-jats-bits-and-delivery-packages), and [Nemeth braille](DECISIONS.md#431-nemeth-braille-follows-the-code-and-not-the-speech-engine-of-1x) with a rule for each difference. veraPDF and EPUBCheck accept [590 of the 591 public books](CONFORMANCE.md#validators-on-the-native-outputs-2448) in six checks | **Two checks need a person:** a certified braille transcriber ([#2773](https://github.com/drnachio/postext/issues/2773)) and InDesign ([#2774](https://github.com/drnachio/postext/issues/2774)). Native files have not been opened in Microsoft Word. The content of the exports is not always that of 1.x ([#2791](https://github.com/drnachio/postext/issues/2791)) |
| 7 · Cargo and command ([#2449](https://github.com/drnachio/postext/issues/2449)) | The [test suite of the 1.x command](command-suite.sh) runs on the native one, and its 116 tests pass | On 27 December the staged package passed its tests, its examples and its documentation, and [another project](sdk-check.py) got the same bytes from the workspace, the checkout and the package. The archive has 10.24 MB of the 10.49 MB that crates.io allows. The [workflow of GitHub](https://github.com/drnachio/postext/actions/workflows/rust.yml) passes on Linux (x64 and ARM), Windows and Rust 1.88, and it passed on macOS one commit before. The crate has to be published by a person the first time |
| 8 · Hosts ([#2450](https://github.com/drnachio/postext/issues/2450)) | [1,726 sessions and 15,837 replies](CONFORMANCE.md#trees-and-closed-documents-on-every-host-2450) are the same in Node, WebAssembly, Chrome, a worker and Python. In the [layout worker](CONFORMANCE.md#the-native-engine-in-the-layout-worker-2725), 423 of 423 public chapters keep the pages of a new layout after edits | The documents that the worker still gives to 1.x (next table). The comparison of sessions runs on GitHub in the job `sessions` of `rust.yml` |
| 9 · Adoption ([#2451](https://github.com/drnachio/postext/issues/2451)) | [Workflows](../../.github/workflows/rust.yml) for four systems and for the sessions are written | They pass on GitHub since 27 December. Left: the review of the kept differences, the tests of consumers and a rehearsed way back |

## What the native engine refuses or leaves to 1.x

Checked in the code on 27 December 2026. In the worker, the whole document
goes to the TypeScript engine, and `engineReason` in the statistics says why.
Two engines never share one document.

| Where | Case | What happens |
| --- | --- | --- |
| Layout worker, `nativeObstacle` | A chapter that takes something from the rest of its book: `continuation`, `outline`, `citations`, `laterPageIds` or `chapters` | 1.x lays it out. A whole book opened as a project does not need this, and `start` in its manifest works |
| | The editing layout (`editing`) | 1.x lays it out |
| | Scores without the music engine | 1.x lays it out. The worker starts that engine by itself, and a `NativeLayout` needs `initMusicEngine()` first |
| Layout worker, `nativeBuild` | A family without a font file | 1.x lays it out, because the canvas can measure it |
| | Any error of the session | 1.x lays it out, and the message is the reason |
| Command | `--validate` in `pdf`, `cover` and `build` | Unknown option, exit status 2. The native program starts no other one: run veraPDF on the file |
| Formulas | More than about 18 inferences one above another in a proof tree (21 without labels) | The source is printed, with a warning ([ADR 442](DECISIONS.md#442-proof-trees-are-balanced-with-measured-widths-as-in-mathjax)) |
| | A mark that MathJax does not have, or a formula that it refuses | The source is printed, with a warning, as in 1.x |
| Pictures | An SVG with scripts or with links to other files | PDF, EPUB and HTML stop with an error. Word leaves the picture out, with a warning |
| | An SVG with a filter, a tile pattern, a drawing inside it, a clip of several shapes or clipped mitres, in a PDF | The picture is drawn as pixels |
| Word | A page wider or taller than 22 inches, in the facsimile | The export stops. It is the limit of Word |
| | A font with PostScript outlines, a variable font without static files, or one that may not be edited | The font stays out of the file, with a warning |
| | A formula that Office Math cannot hold, as one with several labels | Its TeX stays as text, with a warning |

## Differences with 1.x that are kept

Each decision has its own list and the reasons. Earlier decisions that only
mention a difference in passing may be missing here. Before the default changes,
#2451 has to read them against the criterion above.

| Subject | Decisions |
| --- | --- |
| The document tree and the public chapters | [391](DECISIONS.md#391-the-tree-of-a-composed-page-describes-its-frames-in-their-own-coordinates), [406](DECISIONS.md#406-repeated-hyphens-whole-labels-and-named-places), [408](DECISIONS.md#408-where-the-document-tree-differs-from-that-of-1x), [409](DECISIONS.md#409-the-document-trees-of-the-public-chapters) |
| Whole books, and one setting at a time | [413](DECISIONS.md#413-the-pages-of-whole-books), [415](DECISIONS.md#415-settings-are-compared-one-at-a-time) |
| Text, marks and sections | 327, 328, 337, 345, 346, 347, 349, [407](DECISIONS.md#407-justified-texts-of-a-design) |
| Notes, indexes, tables and boxes | 330, 331, 338, 340, 342 |
| Figures, holes in the leaves and columns | 336, 341, 343, 344, [348](DECISIONS.md#348--holes-through-the-leaves-2688), [404](DECISIONS.md#404-give-a-figure-the-place-its-author-asks-for), [405](DECISIONS.md#405-figures-around-openers-page-wide-boxes-and-closing-columns) |
| Labels, diagrams, exercises and comics | [375](DECISIONS.md#375-one-diagram-is-drawn-by-composing-a-page-of-its-own), [387](DECISIONS.md#387-the-labels-of-a-figure-on-its-picture), [421](DECISIONS.md#421-exercises-wider-than-their-box-and-typed-spaces-between-words), [428](DECISIONS.md#428-a-slip-in-a-comic-script-does-not-stop-the-book), [429](DECISIONS.md#429-links-and-steps-of-a-diagram-on-a-screen) |
| Findings and frames of composed pages | [360](DECISIONS.md#360-overlaps-on-composed-pages-are-read-from-the-pages), [370](DECISIONS.md#370-one-list-of-findings-in-the-words-of-1x), [373](DECISIONS.md#373-findings-about-comics-exercises-marks-and-the-places-of-a-page), [390](DECISIONS.md#390-what-a-composed-page-changed-and-what-a-frame-still-needs), [392](DECISIONS.md#392-a-story-of-a-frame-can-hold-pictures-and-boxes-and-still-be-fitted) |
| PDF, plates and pictures | [417](DECISIONS.md#417-print-pictures-keep-the-values-of-their-file), [420](DECISIONS.md#420-a-missing-picture-leaves-a-grey-area-and-the-export-goes-on), [424](DECISIONS.md#424-printed-pages-are-compared-as-pictures). The colours of vector figures in 1.x are a fault ([#2768](https://github.com/drnachio/postext/issues/2768)) |
| Covers and command | [368](DECISIONS.md#368-the-native-command-works-on-several-books-versions-and-files-at-once), [369](DECISIONS.md#369-a-print-cover-is-a-document-that-the-engine-composes-as-any-other), [388](DECISIONS.md#388-the-tests-of-the-1x-command-run-on-the-native-one) (its note on the network is replaced by [423](DECISIONS.md#423-the-native-command-downloads-the-fonts-of-a-book)) |
| HTML and EPUB that reflow | [354](DECISIONS.md#354-the-icon-of-a-label-tab-is-a-drawing-of-its-box-and-a-tint-is-a-color-of-the-picture), [355](DECISIONS.md#355-a-reflowable-publication-writes-the-rules-of-the-boxes-that-it-uses), [356](DECISIONS.md#356-rules-of-the-text-tables-captions-and-code-in-reflowable-publications), [357](DECISIONS.md#357-notes-generated-lists-and-marks-in-the-text-keep-their-structure-in-reflowable-books), [422](DECISIONS.md#422-words-of-svg-figures-as-outlines-in-html-and-epub), [430](DECISIONS.md#430-marks-of-the-text-in-reflowable-books-and-in-word) |
| Facsimile Word and InDesign | [353](DECISIONS.md#353--boxes-drawn-with-their-own-shape-2692-2689), [358](DECISIONS.md#358-word-and-idml-place-a-composed-frame-as-its-page-does), [385](DECISIONS.md#385-comics-in-html-epub-word-and-indesign), [389](DECISIONS.md#389-a-book-may-go-on-from-a-longer-one) |
| Word | 394 to 402, listed in [Conformance](CONFORMANCE.md#designed-chapters-of-the-public-books-2679), and [403](DECISIONS.md#403-the-import-of-a-word-file-changes-whole-paragraphs-of-the-source) for the import |
| Nemeth braille | [431](DECISIONS.md#431-nemeth-braille-follows-the-code-and-not-the-speech-engine-of-1x) |


## Read a latency result

p50 / p95 / p99 in ms on an Apple M4 with 32 GiB. Each row links its method.
A result is for that kind of edit only.

| Edit | Time |
| --- | --- |
| [One sheet that stands alone](BENCHMARKS.md#isolated-frame-edits-in-a-long-textbook-2446-2474), 5,000 pages | 0.0343 / 0.0373 / 0.0391 |
| [A word in balanced columns](BENCHMARKS.md#letters-in-balanced-columns-2701), 320 pages in one chapter | 0.15 / 21.42 / 21.94 |
| [A sentence, the same book](BENCHMARKS.md#a-sentence-in-a-long-chapter-2026-12-26-2701) | 15.74 / 21.90 / 22.64 |
| [A clause](BENCHMARKS.md#sentences-in-books-of-many-chapters-2701), 2,399 pages in 200 chapters | 0.76 / 2.51 / 4.93 |
| [A title](BENCHMARKS.md#edits-that-change-blocks-titles-or-sheets-2701), 2,443 pages in 200 chapters with contents | 19.93 / 21.65 / 21.80 |

In the [layout worker](BENCHMARKS.md#both-engines-in-the-layout-worker-of-a-browser-2725)
of a browser, the median letter took 2.5 to 6.5 ms with the native engine and
12.3 to 44.5 ms with the TypeScript one, in five chapters. 4, 8 and 16 ms are
goals and not promises.

## Before changing a default

- Run the [workflows](../../.github/workflows/rust.yml) and get them green.
- Compare with the font files of the book. With other faces the lines are others.
- Keep reports that failed or are missing in sight. Valid XML does not
  prove that [InDesign opens a file](CONFORMANCE.md#optional-indesign-round-trip),
  and a valid PDF does not prove how a screen reader reads it. The readers
  were tried with files of 1.x ([#2417](https://github.com/drnachio/postext/issues/2417),
  closed as a limit of the readers).
- Look at Word files on paper or in the target program. With other fonts, a
  page can hide [the end of a paragraph](CONFORMANCE.md#fixed-body-warning-after-2668).
- Keep the manuscript and the catalog of resources from before a Word review.
  Older readers of these files could write a correction
  [in another field](CONFORMANCE.md#edit-independent-word-heading-fields-2630),
  [in another source](CONFORMANCE.md#review-a-figure-in-its-original-chapter-2643)
  or [with other emphasis](CONFORMANCE.md#direct-and-inherited-italic-in-a-word-return-2663).
- Regenerate PDFs of older 1.x versions with long notes in groups of columns:
  a definition could be printed [outside the page](CONFORMANCE.md#long-definitions-before-2674).
- Keep the 1.x engine, its stored results and its dependencies until the
  consumers pass with both. To go back, choose the 1.x entry point and open the
  last saved document in a new session. A handle, a revision or a cache never
  goes from one engine to the other.
