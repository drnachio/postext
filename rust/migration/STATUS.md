# Native engine verification

[Programme and exit criteria](README.md) · [Tracker](https://github.com/drnachio/postext/issues/2441) · [Current design](DECISIONS.md) · [Initial audit of 1.149.1](AUDIT.md)

Use the Rust API directly in an application today for a workload you
can validate. Existing hosts still have independent code paths. The
checks below describe particular inputs, versions and fields. They do
not authorize a host switch or certify a publication.

## Try it without a JavaScript installation

From a source checkout with Cargo and the pinned Rust toolchain, run
the [SDK example](../../packages/postext-rust/examples/native.rs).

```sh
cd packages/postext-rust
cargo run --locked --no-default-features --features publication,bundled-fonts,pdf --example native
```

Cargo needs its packages on disk or access to the package registry at
build time. Add `--offline` once the dependencies are cached. The
binary itself accepts no path to a CLI. It opens Markdown and an
in-memory project, reports page progress, places a caret, previews and
commits an edit, reads selections in both revisions, paints, checks
the result and exports in memory. See the [engine guide](../crates/engine/README.md)
for a consumer that registers its own faces, supplies resources and
inspects glyphs and page damage. The `download` feature belongs to the
older command client. An application can omit it.

With the bundled faces the sample reports `smallProcessText` on the
first page. The blue page number uses three inks at 8 pt. Inspect
`issue.check` for the text, color, size and ink count. The print
report and the PDF writer's diagnostics cover different checks.

## Read the evidence by phase

| Phase | Verified path | Evidence still needed for replacement |
| --- | --- | --- |
| [0 · Inventory](https://github.com/drnachio/postext/issues/2442) | The [dependency ledger](AUDIT.md#kernel-ledger) separates native entry points from host orchestration. [Baselines](BENCHMARKS.md) record the exercised hosts and inputs. | Refresh the ledger at cutover. Compare the same operation on each host, including resource and binding costs. |
| [1 · Input](https://github.com/drnachio/postext/issues/2443) | [Typed comic scripts](CONFORMANCE.md#comic-source-binding-and-inline-correspondence-2587), [compact media checks](CONFORMANCE.md#compact-project-media-2598), [602 archives and 11 folders](CONFORMANCE.md#project-and-language-selection), 2,445 editions and 3,479 chapters. The [parser](CONFORMANCE.md#structured-markdown) matches the selected structural and source fields. | The archive corpus has no parser issues. Check malformed input, recovery, diagnostics, uncommon directives and migration behavior separately. |
| [2 · Layout](https://github.com/drnachio/postext/issues/2444) | [Flow](CONFORMANCE.md#composed-publication), [books](CONFORMANCE.md#multi-chapter-layout-and-illustration-slots), [notes](CONFORMANCE.md#footnotes-endnotes-and-scripts), [mixed CJK and RTL](CONFORMANCE.md#mixed-cjk-and-rtl-lines), [folios](CONFORMANCE.md#folio-and-page-identity), [design roles and ordered running elements](CONFORMANCE.md#selecting-and-exposing-page-design-roles-2585), [resource labels](CONFORMANCE.md#resource-catalog-resolution-2552), [placed reference targets and exported links](CONFORMANCE.md#named-resource-destinations-in-the-vdt-and-publications-2582), [running picture size and local fitting](CONFORMANCE.md#ordinary-picture-fitting-in-running-flow-2595), [stacks and spreads](CONFORMANCE.md#pictures-in-a-stack-or-on-a-spread-2551), [dedicated sheets](CONFORMANCE.md#page-wide-illustrations-and-physical-media-edges-2586), [upright and turned pictures](CONFORMANCE.md#upright-pictures-and-both-quarter-turns-2588), [posters and release](CONFORMANCE.md#poster-geometry-and-float-release-2593), [video controls and artwork](CONFORMANCE.md#placed-video-artwork-and-static-publication-2594), [chapter separators](CONFORMANCE.md#chapter-separators-and-running-titles), [equations](CONFORMANCE.md#equation-placement-and-paint-adr-056), [named pages](CONFORMANCE.md#placed-frame-regression-set), [modules and grids](CONFORMANCE.md#repeated-captions-and-row-fit-2489), [inherited boxes](CONFORMANCE.md#inherited-box-declarations-and-publication-defaults-2493), [paragraph initials](CONFORMANCE.md#font-declarations-and-paragraph-initials-2507-2504), [fitted titles and tabs](CONFORMANCE.md#fitted-tabs-titles-and-directional-insets-2503), [float placement across breaks](CONFORMANCE.md#a-float-before-or-after-a-manual-break-2597), [headings above pictures](CONFORMANCE.md#keeping-a-heading-above-an-illustration-2596), [pictures and exclusions](CONFORMANCE.md#picture-destinations-and-story-exclusions-2500-2502-2479), [split paragraphs](CONFORMANCE.md#resuming-inside-a-paragraph-beside-an-obstacle-2514), [threaded magazines](CONFORMANCE.md#threaded-magazine-editions-2515), [short final columns](CONFORMANCE.md#short-final-columns-and-continuation-space-2516-2517), [continuations](CONFORMANCE.md#sending-a-story-to-another-template-2477), [printed notices](CONFORMANCE.md#printed-continuation-labels-2490), [generated contents and linked measures](CONFORMANCE.md#contents-rows-and-linked-measures-2494-2495), [aligned fields](CONFORMANCE.md#native-aligned-fields-and-tab-stops-2518), [reading layers](CONFORMANCE.md#read-aligned-text-in-a-publication-2523-2518) and [terminal overset](CONFORMANCE.md#terminal-continuation-checks-2491) run in Rust. | See the [680 vertical and horizontal controls](CONFORMANCE.md#original-upright-forms-combined-numbers-and-vertical-alternates-2574) and the remaining Unicode and origin differences. Compare every frame and its resources with actual fonts. Keep writing directions, book convergence, missing faces and unsupported layouts visible. |
| [3 · Editing](https://github.com/drnachio/postext/issues/2445) | [8,626 geometry checks](CONFORMANCE.md#interactive-geometry), [comic panel grids](CONFORMANCE.md#comic-split-expressions-and-physical-panels-2587), [panel artwork](CONFORMANCE.md#comic-frame-and-artwork-controls-2587), [page identity](../crates/engine/README.md#read-a-folio) and [bidirectional PVDT v1 archive tests](CONFORMANCE.md#rust-pvdt-v1-interchange). Native page and glyph queries borrow snapshots. | An archive round trip tests the codec. A fresh composition must also match positions, links, sources and reading order across scripts. |
| [4 · Updates](https://github.com/drnachio/postext/issues/2446) | [In-flow revision](BENCHMARKS.md#native-revision-66a8dfb21), [isolated school sheet](BENCHMARKS.md#isolated-frame-edits-in-a-long-textbook-2446-2474) and [linked frame](BENCHMARKS.md#retained-edits-in-both-linked-frames-2499) tests cover 100, 500, 1,000 and 5,000 pages. [Natural reflow across columns and pages](CONFORMANCE.md#editing-ordinary-paragraphs-across-columns-and-pages-2580) checks split paragraphs, rollback and reverse locations. [Resumed pagination](CONFORMANCE.md#resuming-a-change-of-page-count-2583) handles growth, shrinkage and a delayed return to stable flow. [Alternating heads and folios](CONFORMANCE.md#retaining-headers-folios-and-column-rules-2584) reuse the unchanged prefix. [Field and link edits](BENCHMARKS.md#isolated-fields-colours-and-link-targets-after-2576) verify every other page remains shared. [Chapter edits](BENCHMARKS.md#chapter-separators-and-local-changes) also check damage and page removal in a 299-page book. The [shorter-line comparison](BENCHMARKS.md#a-sweep-of-the-415-shorter-settings-in-25-books) times 415 searches with actual book inputs on Rust, TypeScript, WASM and Node native. | Measure edits that change later notes, section references, running designs inherited across chapters and numbering. Report provisional and converged results separately. |
| [5 · Drawing](https://github.com/drnachio/postext/issues/2447) | [382 shaped lines and 30 rules](CONFORMANCE.md#display-lists) agree at 0.01 px with real font measurement. [Physical images](CONFORMANCE.md#physical-image-output) and region queries exercise rendering without a GPU. | Check clipping, rotations, custom markers, vector and raster pixels, color and accessibility. An estimated marker width still differs from shaped ink. |
| [6 · Publication](https://github.com/drnachio/postext/issues/2448) | See [PDF](CONFORMANCE.md#rust-pdf-writer), [registration](CONFORMANCE.md#registration-and-archival-output-2590), [EPUB and HTML](CONFORMANCE.md#reading-formats), [labels and colour keys](CONFORMANCE.md#reflowable-labels-and-colour-keys-2577), [fixed names and links](CONFORMANCE.md#fixed-names-and-activation-areas-2578), [first-word extraction](CONFORMANCE.md#reading-detached-initials-in-publications-2509), [Word](CONFORMANCE.md#named-word-imports-and-returned-reviews), [IDML](CONFORMANCE.md#native-idml-production), [picture descriptions](CONFORMANCE.md#picture-names-and-custom-descriptions-in-idml-2592), [editable IDML posters](CONFORMANCE.md#editable-poster-geometry-in-idml-2600), [course](CONFORMANCE.md#course-packages), [scholarly](CONFORMANCE.md#native-jats-bits-and-delivery-packages) and [Braille](CONFORMANCE.md#nemeth-structural-controls-after-formula-geometry) evidence. | Keep validation, text, semantics, print reproduction and accessibility as separate gates. See the review list below. |
| [7 · Integration](https://github.com/drnachio/postext/issues/2449) | The [SDK checkout and extracted package](CONFORMANCE.md#package-check-after-inline-predictions) have run with an empty executable search path. The [native command](../../packages/postext-rust/README.md) calls the same engine. | Verify each command, flag and error contract before changing defaults. Recheck the staged Cargo archive after any change to the crate graph. |
| [8 · Bindings](https://github.com/drnachio/postext/issues/2450) | [Media notices](CONFORMANCE.md#media-notices-across-revisions-and-clients-2589) locate a reference, a label or the space left by an object. [Retained sessions](../crates/session/README.md) use the Rust engine in WASM, a browser, a worker, a Node native addon and Python. [Raw IDML admission](CONFORMANCE.md#direct-idml-opening-in-retained-sessions) is opt-in. The [cross-host replay](CONFORMANCE.md#ordinary-picture-fitting-in-running-flow-2595) includes 1,579 sessions and 14,457 replies with compact media and video checks. Positioned predictions, page designs and content findings are available on request. | A passing protocol transcript covers those operations only. The original TypeScript document builder, Python command wrappers and public CLI still require independent checks. |
| [9 · Adoption](https://github.com/drnachio/postext/issues/2451) | [CI configuration](../../.github/workflows/rust.yml) declares the SDK and cross-runtime jobs. [Reproduction commands](CONFORMANCE.md) preserve failures. | Require actual green builds on the target systems, versioned consumer tests, exception review and a tested rollback before retiring any path. |

## Read a latency result

For an isolated change in the middle of the [5,000-page school fixture](BENCHMARKS.md#isolated-frame-edits-in-a-long-textbook-2446-2474),
p50 / p95 / p99 fell from 689.7659 / 720.7166 / 794.6239 ms to
0.0343 / 0.0373 / 0.0391 ms. The latter case parses and replaces
one sheet while retaining its neighbours. Even the test that changes
the number of lines stays on that sheet. These results validate local
work for this workload on an Apple M4 with 32 GiB. Keep 4, 8 and
16 ms as hypotheses for other edit classes. Include affected pages,
allocations and time to convergence alongside wall time.

A [complete 871-unit paragraph](BENCHMARKS.md#searching-for-a-shorter-setting-with-a-checked-limit-2550)
with three attempts to remove a short final line takes 1.6017 /
1.6585 / 1.7063 ms after the change, down from 20.7084 / 21.9145 /
27.9684 ms. This case measures only the paragraph decision and
final ink. The [interactive controls](CONFORMANCE.md#inline-text-comparisons-in-ci-2451)
independently compare sources, stops, selections and paint.

On [continuously flowing text](BENCHMARKS.md#height-changes-in-ordinary-flow-after-2580)
at 5,000 pages the native median for a change that moves text
to the next sheet fell from 23.2206 to 0.0297 ms. The same change
takes 0.0428 ms in a retained WASM session and 0.0338 ms via Node.
After [resuming from the prefix](BENCHMARKS.md#growing-and-shrinking-the-end-of-a-book-after-2583),
a new line moving the last 2,500 sheets takes 3.3061 ms in Rust,
down from 18.9634 ms. Its first changed sheet arrives at 0.0603 ms.
A change at the very end takes 0.0270 ms. One that settles after
12 pages takes 0.0678 ms. This case uses ordinary text with no
running matter. With [alternating heads and folios](BENCHMARKS.md#running-matter-during-a-height-change-after-2584),
the last-page change takes 0.0266 ms and retains 4,999 sheets.
Printing the total on every page raises the time to 40.270 ms.
A middle edit with two columns takes 6.130 ms in Rust and
13.323 ms through WASM.

## Review before changing a default

- Use the original font registrations before an explicitly substituted
  run. Keep both reports. A second run helps distinguish changes in
  shaping from changes in position.
- [Recovered page fences](CONFORMANCE.md#recovered-prose-keeps-its-own-pages-2618)
  keep unassigned text separate from the next paragraph and respect
  the page limit at the last delimiter. All 112 sequences and 266
  column records match. A [separate ordinary-text comparison](CONFORMANCE.md#ordinary-pages-and-design-reservations-before-migration-2614-2617-2618)
  found four guide states with outstanding heading and body differences.
  [The archive survey](CONFORMANCE.md#advanced-heading-use-in-projects-2617)
  counts 1,521 advanced heading placements. The [native heading
  API](../crates/engine/README.md#query-and-edit-a-designed-heading)
  exposes slot geometry and editable text. [Short columns](CONFORMANCE.md#short-column-recovery-below-designed-titles-2625)
  agree in 264 states. The [full archive projection](CONFORMANCE.md#placed-heading-bands-and-source-ownership-2617-2623)
  still differs in 86 of 142 states. [Mid-page bands](CONFORMANCE.md#two-sides-of-a-mid-page-cut-2626)
  match in 384 states. The [separate keep tests](CONFORMANCE.md#title-keeps-inset-children-and-pending-figures-2626)
  exercise subheadings, insets and nearby figures. Continue to verify
  the guide, variable styles and chapters with the actual font set.
- The [designed title publication](CONFORMANCE.md#resolved-destinations-and-reading-order-2627)
  covers PDF, HTML and EPUB. [Word stories](CONFORMANCE.md#expanded-styled-and-neutral-word-stories-2628)
  keep generated numbering separate from manuscript edits. The
  [IDML test](CONFORMANCE.md#the-paragraph-frame-keeps-its-measure-2634)
  compares paragraph properties and local overrides inside the frames.
  Run all three checks when changing layout or source ownership.
- When recovering earlier Word submissions, keep the original manuscript
  and compare the changed fields before saving. Older readers could
  [write across fields](CONFORMANCE.md#edit-independent-word-heading-fields-2630)
  or [merge conflicting edits](CONFORMANCE.md#resolve-repeated-prints-as-one-source-field-2632).
  An early Rust preview also lost text under some hidden bookmarks.
  [The replay after the fix](CONFORMANCE.md#reader-replay-after-the-hidden-title-fix-2633)
  covers 9,492 submissions. It does not repair previously saved edits.
- Keep both the manuscript and the resource catalog from before a Word
  review. Older facsimiles could route a local caption change to a
  [different source](CONFORMANCE.md#review-a-figure-in-its-original-chapter-2643).
  Verify [punctuation in listings](CONFORMANCE.md#return-a-literal-word-listing-2648)
  and the [first line after a callout title](CONFORMANCE.md#return-a-callout-property-to-its-owner-2646)
  in prior imports. Older readers could also replace the first or last
  character of a [run-in statement or proof](CONFORMANCE.md#statement-corrections-after-2650)
  when only a generated label changed. Check both ends of those
  paragraphs and adjacent list markers in saved returns. Check
  [mixed-case titles](CONFORMANCE.md#word-corrections-in-capitals-2651)
  for unintended capitals around a corrected letter too.
  Check the [italic markup](CONFORMANCE.md#direct-and-inherited-italic-in-a-word-return-2663)
  of links, lists, quotes and words in slanted paragraphs. Applying
  even an untouched old facsimile could remove stars or add new
  ones. If an editor removed only the italic tag in a legacy file,
  confirm that removal against the original before publishing.
  Native [editable callouts](CONFORMANCE.md#editable-word-callouts-2644)
  have separate evidence from the positioned page writer.
  [Editable section checks](CONFORMANCE.md#editable-word-sections-after-92c69bad0-2649)
  cover 66 printed pairs in LibreOffice. A styled heading
  inside a box still loses its artwork on fixed Word pages.
  [Closing signs](CONFORMANCE.md#a-proof-mark-alone-on-its-line-in-word-2664)
  retain their measured edge in horizontal text. Inspect the printed
  output when fonts are substituted. A re-saved DOCX can preserve
  all the text while a page hides the end of a paragraph.
  Check the first and last words of each [continued Word
  paragraph](CONFORMANCE.md#protecting-a-continued-word-paragraph-2667)
  in earlier imports. Saving alone could remove the space between
  pages. Use Markdown to request a join across text boxes.
  Treat [`unfitted-line-prefix`](CONFORMANCE.md#callout-titles-and-prefix-fit-on-paper-2665)
  as a reason to check generated prefixes and hyphenated lines.
  [`unfitted-body-lines`](CONFORMANCE.md#fixed-body-warning-after-2668)
  flags possible reflow in a multi-line text box.
  Supply true bold metrics and embed the fonts where licensed.
  [Mirrored body frames](CONFORMANCE.md#right-to-left-measures-on-paper-after-2666)
  now honor the right inset. Eleven of 33 controls print fewer
  characters with substituted fonts even when the review file
  imports cleanly. Check the target application's print output
  before publication ([#2668](https://github.com/drnachio/postext/issues/2668)).
- [Local columns](CONFORMANCE.md#read-and-edit-an-authored-column-group-2622)
  carry their own ranges, rules and child geometry. The
  [closing sheet](CONFORMANCE.md#fit-consecutive-groups-on-the-closing-sheet-2622-2637)
  compares 768 states with one or more groups. The separate
  local-column set counts four note rows differently. The
  independent note projection agrees on all four. Preserve each
  [first caller](CONFORMANCE.md#first-visible-caller-on-each-reserved-note-2671)
  when an inset splits. Older 1.x output could use the next
  paragraph's index, overlap notes with the last group or
  [place a long definition above the PDF page](CONFORMANCE.md#long-definitions-before-2674).
  Check the first printed words of each note and follow the
  actual links in previously produced files. Both PDF profiles
  accepted the clipped examples. [Continuation checks](CONFORMANCE.md#continuing-oversized-notes-2674)
  compare every note line before and after splitting. Regenerate
  affected PDFs and review any change in pagination or numbering.
- Recheck [reading order](CONFORMANCE.md#reading-formats) and labels,
  including nine recorded reader differences after [the note fix](CONFORMANCE.md#reading-a-note-exactly-once-2527).
  [Physical PDF checks](CONFORMANCE.md#physical-pdf-text-and-graphic-origins-2526)
  now match 57 full pages at three densities. Twelve vector pages
  and one opening page still differ in their respective controls.
  Track [PDF paint](https://github.com/drnachio/postext/issues/2454)
  and [screen reader tests](https://github.com/drnachio/postext/issues/2417)
  independently of PDF file validation.
- [Package and XML checks](CONFORMANCE.md#native-idml-production)
  do not prove [InDesign reopening](CONFORMANCE.md#optional-indesign-round-trip).
  Keep a failed or missing external report visible.
- Keep the existing host, its fixture digests and its dependencies
  available until consumers pass in both modes. During the opt-in
  period, fall back by selecting the existing public entry point and
  opening the last saved document in a fresh session. Never carry a
  session handle, revision token or mutable cache across backends.
  Request approval for any proposed exception before counting it as
  a pass.

* #2587 now projects the uncut art onto both physical sheets, reconstructs
  the compatibility join, transfers a local strip into physical page
  coordinates, and exposes native clip and border paths and standalone
  or inline SVG. The [spread and drawing checks](results/comics-sheets-direct.json)
  cover 34 pairs, 75 strip placements and 6,630 SVG pictures against
  both existing hosts. Native callers can query all frames even when the
  joined interchange view omits right-only descriptors. The
  [lettering controls](CONFORMANCE.md#dialogue-and-lettering-parity-2587-2601-2603-2604)
  now compare 6,108 spoken and display items through candidate
  generation in native Rust and bare WASM. The same targets agree on
  [108 styles and 96 fitted contours](CONFORMANCE.md#balloon-bodies-and-connectors-2587-2605)
  from measured ink, including 480 tails and 96 joins. For #2606 the
  [native and bare module searches](CONFORMANCE.md#dialogue-ranking-and-arithmetic-2587-2606)
  reproduce every score, line and ordering for 5,837 alternatives
  using the original advances. [Font-backed replays](CONFORMANCE.md#registered-dialogue-advances-2587-2606)
  independently reproduce all 9,037 of those advances. Both targets
  [set 628 alternatives](CONFORMANCE.md#typeset-dialogue-alternatives-2587-2606)
  with the expected visual runs, 30 readings and 2,096 ink rectangles.
  [Native and WASM paint](CONFORMANCE.md#drawing-from-selected-lettering-2587-2606)
  agree on 3,296 requests and 18,559 shaped glyphs, including 342
  missing characters from deliberately limited test faces. For #2607
  [native panels and selected glyphs](CONFORMANCE.md#panels-from-logical-text-and-registered-faces-2607-2587)
  match all 152 original outputs, 205 placement decisions and
  5,884 positioned glyphs starting at styled text. One unused
  alternative differs in its last digits from the original hosts.
  [Direct integration](../crates/engine/README.md#compose-and-retain-a-complete-panel)
  retains the logical input, selected paths and text. For #2608
  [complete illustrated sheets](CONFORMANCE.md#complete-illustrated-sheets-2608-2587)
  match between direct Rust and bare WebAssembly for 562 jobs, 586
  sheets and 3,610 balloons. The original hosts match completely
  for 560 jobs. Two original power evaluations account for twelve
  different coordinates. The [fitted size correction](CONFORMANCE.md#decimal-sizes-on-fitted-sheets-2609)
  separately preserves the original and corrected JS measurement
  results. [Sheet composition](../crates/engine/README.md#compose-all-lettering-on-a-page)
  handles the cast, obstacles and physical projection of spreads.
  [Native book flow](CONFORMANCE.md#authored-comic-pages-in-a-book-2611)
  places single pages and facing spreads. The two original book hosts
  and both Rust targets agree on all 47 book projections. The
  [book example](../crates/engine/README.md#read-comic-pages-from-a-book)
  edits a script and locates individual glyphs. The [drawing checks](CONFORMANCE.md#physical-paint-and-reading-order-for-comic-pages-2612)
  cover the native display list, clipping, reading order, visible
  regions, SVG, CPU pixels and tagged PDF. The single observed
  right-leaf rounding difference stays in the strict comparison.
  [In-flow strips](CONFORMANCE.md#strips-inside-ordinary-text-2613)
  now share figure numbering, captions, columns, float reservations,
  retained edits and the native paint and tagged PDF paths. All
  172 strip projections agree between the direct Rust and bare
  module. The 1.x hosts match 154, with six missing-face cases and
  twelve vertical-extension cases kept separate. The [SDK example](../crates/engine/README.md#find-a-strip-in-running-text)
  distinguishes local, flow and physical coordinates. A [column
  check](CONFORMANCE.md#column-geometry-around-atomic-strips-2613-2615)
  now matches all 362 physical slots, including the space released
  under a span. [Protected pictures](CONFORMANCE.md#protected-picture-and-column-flow-2615-2616)
  use available whole rows and keep the authored safe area. Across
  198 states the visible source and figure assignments agree. Caption
  and body arithmetic and two host convergence flags remain visible
  in the strict comparisons. The [text panels of comics](DECISIONS.md#386-the-markdown-of-the-text-panels-of-comics)
  are set as in 1.x. Interactive integration and complete publication and preflight support remain open.
