# Review of the Rust engine for 2.0

This is the follow-up to the [initial inventory](AUDIT.md) and
[decision 433](DECISIONS.md#433-the-criterion-for-differences-with-1x).
On 31 December the owner confirmed Rust as the only engine in
distributions and accepted differences **after review**. The
review still looks for lost text, unsupported behaviour, changed
order, bad geometry, unsafe output and incorrect diagnostics. A
matching page count or a well-formed file alone cannot clear those
checks. For differences that remain, the record distinguishes a
repair to 1.x, a documented layout choice and a limitation. The
original comparison files remain available.

For an upgrade, keep the old manuscript and assets and reproduce
the book with its exact font files. Check the [chapter and complete
book comparisons](REVIEW.md), [paragraph results](PARAGRAPHS.md)
and [desktop checks](desktop/README.md) before approving new
proofs. Identical pagination for every possible 1.x publication
is outside the verified scope.

On 2 January 2027 the installed Rust packages handled all **3,765**
Sandbox builds without using the 1.x engine. Repeating all 67 editions
after the [printed link change](CONFORMANCE.md#links-on-printed-qr-codes-2878)
gave the same 696,029,371 compressed bytes. Excluding only the cache
version, **1,850** matched 1.x, **1,528** fell into listed categories
and **387** still differed. The [full comparison](REVIEW.md#installed-sandbox-and-full-books)
explains the 19 body text cases. The last two checks cover
[line breaks in two guides](REVIEW.md#line-breaks-in-the-japanese-and-chinese-guides)
and [paired punctuation](PARAGRAPHS.md#paired-punctuation-and-saved-breaks).
Separately, [1,737 sessions](CONFORMANCE.md#candidate-of-2-january-2027)
gave **15,951 identical replies** across the tested 2.0 hosts.

## Where the old host dependencies ended up

The original [kernel ledger](AUDIT.md#kernel-ledger) describes the
starting point. In this table, engine paths are relative to
[the Rust engine](../crates/engine/src). The native entry points are
in [runtime.rs](../crates/engine/src/runtime.rs). A caller that
supplies bytes in memory does not need the browser application,
the command or an intermediate VDT file.

| Original boundary | Current execution path | Independent check |
| --- | --- | --- |
| `core_maths` and `../bench` | Workspace math support and measurements. The published SDK has its own dependency resolution. | [Consumer outside the workspace](sdk-check.py), [benchmarks](BENCHMARKS.md) |
| `compress` and `parse` | `project/` handles bundle, directory, locale, media and version migration. `markup/` and `source.rs` project the enriched text. `config/`, `style/` and `designs/` resolve settings in Rust. | [Project tests](../crates/engine/tests/project.rs) and [input verification](STATUS.md#phases) |
| `shaping`, `bidi`, `hyphen`, `wordseg` and `kashida` | `font/`, `shaping.rs`, `language/` and `paragraph/` select faces, language, dictionaries, fallback, runs, direction, justification and spacing. A host supplies font and resource access. | [Unplaced and annotated text](PARAGRAPHS.md), [line and column checks](random/README.md) |
| `linebreak`, `measure` and `layout` | `paragraph/` and `layout/` own the items, fitting, page decisions, references and book passes. `composed/`, `comics/`, `citations/`, `math/` and `diagrams.rs` handle their own inputs. The optional score engine has a separate build. | [Frames and stories](COMPOSITION.md), [formulas](FORMULAS.md) and [published chapters](REVIEW.md#published-chapters) |
| Tree, selection and updates | `vdt/`, `tree/`, `interactive/` and `layout/edit/` expose retained pages, coordinates, source ranges, edits and the interchange view. A caller can keep typed snapshots. | [Native edits](../crates/engine/tests/edits.rs) and [tree tests](../crates/engine/tests/document_tree.rs) |
| `colorlut`, graphics, quality and export | `color/`, `paint/`, `quality/`, `preflight/` and `publication/` build display operations, proofs and publication files. CPU output requires no GPU. | [Paint tests](../crates/engine/tests/paint.rs), [preflight](../crates/engine/tests/preflight.rs) and [format matrix](../../packages/postext-rust/README.md#formats-and-features) |
| `wasm` and `native` | [Session](../crates/session/README.md) connects Rust to WASM, the worker, Node and the C ABI used by Python. The command uses the native SDK. The browser requests the additional writer module on demand. | [Installed-package checks](package-check.mjs), [site assets](site-check.mjs) and [host parity](CONFORMANCE.md#checking-the-same-session-calls-on-a-second-machine-2451) |

### What still runs in the host

- TypeScript retains the public interfaces, editor and reader controls,
  resource access, preview rendering and adapters that accept a page
  tree supplied or changed by the caller. The [mode inventory](sandbox/README.md#installed-modes-in-200)
  identifies the writer in each tab. The SCORM player still needs
  JavaScript in the learner's browser.
- Direct conversion helpers, edited XML, custom math trees and returned
  Word documents can enter through compatibility APIs. Test those paths
  separately from a full book. See [math adapters](FORMULAS.md) and
  [Word review](WORD-REVIEW.md).
- A checkout can build the 1.x reference explicitly. The [package
  builder](../../packages/postext/scripts/engine-package.mjs) rejects a
  reference receipt for distribution. A consumer cannot turn on the
  archived compositor with a runtime flag. A missing installed capability
  must be surfaced to the caller.

## Reading the earlier decisions

The numbers refer to the [decision record](DECISIONS.md).
This groups the earlier comparisons by the observable behaviour that
decides the result. Follow-up fixes take precedence over a historical
description of a missing renderer or an unexplained cut.

| Subject | Decisions | Review and limits |
| --- | --- | --- |
| Input, repair and projection | 39, 446, 449, 450 | Keep a literal call in a cell, caption or figure label. This prevents a private character from reaching the page. Body calls resolve as notes. A presentation MathML expression projects back to its entire source element. Content MathML has a diagnostic. Check odd spaces and unclosed delimiters as typed. The limits on large archive members and XML nodes still apply. |
| Names, references and reading order | 327, 330, 347, 402, 458, 461, 475, 481 | Follow the text of the chosen edition, list and chapter. Arabic styling and links can split the runs without reversing the logical word. Keep the chapter-local number and target of a reference. Compare the printed label and the bibliography for the bundled styles. See also 597, 600 and 608 for notes and hidden divisions. |
| Marks and text in designs | 328, 337, 345, 349, 407, 414, 430, 470 | The earlier lack of paint for reading marks is superseded. Inspect the glyph positions and decorations in [painted letters](../crates/engine/tests/painted_letters.rs) and [reader output](../crates/engine/tests/reader_apparatus.rs). Keep measured bold faces, actual outlines and decoration that follows the type through a move. Coordinates and rough edges may differ. |
| Word and paragraph breaks | 342, 406, 469, 472 | Respect authored UTF-16 breaks until the first invalid point or stale line hash. A forced measure can still overrun its box. Do not treat a hyphen inserted for display as source. Recheck compound labels, Korean particles and CJK punctuation at multiple measures as described below. |
| Notes, tables, boxes and spreads | 331, 338, 340, 341, 344, 346, 452, 453, 457, 460, 478 | Use the receiving column and actual row heights. Move a continuation to preserve text, space for notes and the next heading. A closing cut or bottom rule can change a page. Keep generated content, including a figure cited only by an endnote. Compare the follow-ups 571 and 593–607. |
| Floats, holes and running matter | 336, 343, 348, 404, 405, 455, 467, 471, 480 | Preserve the directive location, span and wrap on both faces, including vertical and right-to-left flow. A clean break can take another line or page where 1.x overprints a hole, a figure or a note. Review genuine overflows separately from that change. |
| Frames, advice and geometry | 358, 360, 370, 373, 390, 391, 392, 454, 468, 479 | Follow the page that owns the frame and the text it actually holds. Inspect its continuation, overset, source interval and painting. Use the measured height to check a proposed repair by applying it. A duplicate finding in 1.x is counted once. See [composed pages](COMPOSITION.md) and [repairs](REVIEW.md#anchored-pictures-and-height-suggestions). |
| Book and chapter comparisons | 408, 409, 413, 415, 456 | Compare the same faces and settings, account for differing metadata and source maps and inspect every affected public chapter. Preserve the earlier reference files. The [chapter and book review](REVIEW.md) supersedes preliminary counts. |
| Comics, diagrams and covers | 245, 369, 375, 385, 387, 421, 428, 429 | Compare the actual labels, panel order, links, alt text and view geometry. Keep a recoverable diagnostic for a damaged script. Reserve real space for diagrams and exercise content. Exported reader controls and panel selection remain host functions. |
| PDF, images and print | 417, 420, 424, 465 | Keep source colour values, requested print constraints and visible picture diagnostics. The missing-image proof uses the plain grey area. Respect SVG tracking and joins. Stop on a prohibited profile conflict when configured to do so. Inspect the independent [desktop results](desktop/README.md) as well as schema and raster checks. |
| HTML, EPUB, XML and courses | 353, 354, 355, 356, 357, 422, 444, 459, 462, 463 | Keep links, captions, notes, text alternatives, metadata, numbering and the selected version. Reflowable editions expose the structure in reading order. Retain the corrections for duplicated links and omitted content. Use a reader and an LMS to check interactions. |
| Word, import and InDesign | 389, 394, 395, 396, 397, 398, 399, 400, 401, 403, 464 | Keep real containers, fields, section styles and source ownership on review. Fixed output and editable text have different line guarantees. Check [returned manuscripts](WORD-REVIEW.md) and [InDesign reopening](desktop/README.md). Never distribute a paired answer master as the pupil copy. |
| Formulas and tactile output | 431, 438, 451, 474, 476, 477 | Review both the spoken expression and the [drawn formula](FORMULAS.md). Use the mathematical notation, citations, chip text and notes in tactile output. Structural and independent checks leave certified Nemeth transcription open in [#2773](https://github.com/drnachio/postext/issues/2773). |
| Commands, bindings and distribution | 368, 388, 423, 433, 466, 473, 482, 483, 484 | Exercise the native command under the existing name and the installed modules in each host. Downloads belong to explicit resource acquisition. Keep parallel and incremental layout reproducible. The release choice supersedes opt-in and automatic reference fallback in installed builds. See [packaging](RELEASE.md) and [host checks](STATUS.md). |

## Checks that changed the review

### Visible text, order and supplied positions

For decisions 446, 449 and 450 check a literal note call in a
caption, an embedded MathML element and a delimiter that has no
match against their source. Keep the affected text, source range
and any diagnostic together. See the [limits on input and recovery](STATUS.md#limits-of-the-native-engine)
for unrecoverable input.

Recheck the caption `codes: Cα caption 0 300` in
[chapter rules](openers/chapter-rules.json) with integer widths
from 160 to 440 px. The 281 trees for the label `SK-C-251` match
the reference. That closes the three earlier widths in decision
342. The compound, repeated hyphen and discretionary hyphen have
separate break and copy rules (406). The tests for
[standalone paragraphs](PARAGRAPHS.md) keep both the original
comparison and replays of a caller's old positions.

For the East Asian samples in decision 469 the seven remaining
layout differences in the first seed and four in the second were
resolved by checking hanging stops, spacing in the balance pass
and the context of a shared quote (609 and 610). All the nonblank
lines in those samples have the same columns and pages. This does
not extend to every width. In the 660 additional quotation tests
two widths keep a full stop with the preceding letter where the
reference leaves it behind. The 770 controls also cover faces with
missing glyphs. [The width replay](random/quotes.py) names those
results. Decision 612 checks the addresses of a protected pair
of marks in a Korean word, including reuse of positions from 1.x.

### Frames, wrapped figures and repairs

The case `auv/6` of decision 479 is covered by the correction in
544. The [frame review](COMPOSITION.md#frame-results-after-the-book-corrections-2474)
tracks each changed tree and history. Instructions for an overset
frame have to work when applied to that frame. The
[height review](REVIEW.md#anchored-pictures-and-height-suggestions)
checks the proposed sizes on 274 examples after text has moved.
Previously a suggested increase could leave the last part of the
story outside the frame.

For the findings in decision 468 check whether the final picture
and the proposed frame actually fit (593 and 594). For a box with
floats, check the last occupied line, closing rule and notes before
placing the next block. The 432 cases behind decision 607 retain
1,248,656 letters. The comparison with fresh composition includes
5,184 edits. Replacement of a box or a continuation must not leave
a stale source interval.

### Generated books

Use the sixteen kinds, seeds 61–64 and indices 0–199 in decision
596 with the [generator](random/README.md). Compare with 1.149.1
using `run.trees` and a four-second bound on the wait for each result.
Count each side with [the same checks](random/faults.py). Keep the
[78 cases without a reference](random/stalled.py) separate.

| Measurement on the 12,722 completed comparisons | 1.149.1 | Rust |
| --- | ---: | ---: |
| Pages | 51,150 | 51,500 |
| Printed letters counted by the line check | 16,848,024 | 16,846,109 |
| Overlapping pairs above the test threshold | 779 | 0 |
| Objects or lines flagged outside the sheet | 3,856 | 85 |
| Titles alone at a column end | 1,958 | 1,936 |

The [shorter text check](random/shorter.py) accounts for all 17
decreases in printed letters. Eight extra copies of a callout in
the reference contributed 1,800 letters. Nine books had 115 extra
letters from citations to hidden material. Check the original
numbering as well as the body of the first visible note (600 and
613). These counts do not measure ink, digits or punctuation.

379 books gained pages and 97 lost pages. The title count decreased
in 49 books and increased in 29. This is a review signal. For
example, `grid-keep 62/130` and `64/96` turn keeping off,
`settings 62/128` permits the next page of the spread, and
`grid-across 62/17` has a recto start after a closing box and
explicit space. `mixed 62/153` used to leave a title above a
wrapped box. It now moves with its paragraph. The reference can
also place running text underneath a figure.

Rust completed all 12,800 books, with 51,924 pages. The remaining
outside-sheet findings include explicitly oversized figures,
fixed boxes and lines that cannot wrap. Respect authored dimensions
and inspect the actual overflow diagnostic. For instance, the
bottom figure in `grid-sections 61/181` fits with picture fitting
enabled. Decision 605 records the 424 pages with no historical
verdict and the comparisons against source passages and equations.

## Using the release

- See [build and rollback](RELEASE.md), [host checks](STATUS.md)
  and [performance](BENCHMARKS.md). A local edit that changes a
  distant reference, a chapter balance or a title can exceed the
  interactive target.
- Check the [reader, classroom, Office and Adobe results](desktop/README.md)
  with the fonts of the intended workstation. Keep an editable master
  private. Issue a student edition with only the active conditions.
- The owner deferred the certified Braille check
  [#2773](https://github.com/drnachio/postext/issues/2773) beyond 2.0.
  Do not represent the technical checks as transcription approval.
- The maintainer publishes from the reviewed commit. Engine tests,
  package rehearsals and a push to `develop` do not publish a release.
