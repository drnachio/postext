# The Sandbox with the native engine

## Installed modes in 2.0.0

The [decision for 2.x](../DECISIONS.md#484-keep-the-1x-engine-in-a-source-checkout-only)
supersedes the initial opt-in plan in #2805. The installed Sandbox
uses the Rust layout worker. The [checkout browser comparison](#browser-checks-in-the-checkout)
below preserves the earlier results with both engines, including the
differences from 1.x. A source build can still run that comparison.

The seven tabs correspond to [ViewportTabs](../../../packages/postext-sandbox/src/viewport/ViewportTabs.tsx)
and the [saved view](../../../packages/postext-sandbox/src/storage/viewHash.ts).
The other rows cover editor surfaces or choices within those tabs.
The [variant switcher](../../../packages/postext-sandbox/src/viewport/VariantSwitcher.tsx)
uses the book's own axes. All rows were exercised in the browser.
The right column distinguishes the installed writers from the TypeScript
UI and adapters for externally supplied pages.

| Mode | Checked in the Sandbox | Installed path |
| --- | --- | --- |
| Canvas | Chapter and book, editing and undo, single and facing pages, Design and Content | Rust pages and geometry. TypeScript draws on Canvas and manages interaction. |
| Folio | Turned spreads 2–3 to 4–5 with *Señales* | Same Rust pages. The viewer controls the surfaces, WebGL and page turn. The tab still depends on browser support. |
| PDF | Chapter, book, cover sheet and print checks | [Rust worker](#pdf-publication-in-the-layout-worker) for layout, writing and preflight. The viewer, file inspector and image proofs remain in the host. |
| HTML | Paged and scrolling, chapter and book, version selector | Rust pages. TypeScript renders the interactive preview. Both [Books downloads](#html-publication-in-the-layout-worker) come from Rust. |
| EPUB 3 | Fixed and reflowable, reader navigation and downloads | [Rust](#epub-publication-in-the-layout-worker) produces both files. The host chooses the cover and supplies the reader. |
| SCORM | 1.2 and 2004, fixed and reflowable, unit selection, grading and resume | [Rust](#scorm-publication-in-the-layout-worker) packages the course. JavaScript runs the player and LMS communication. |
| JATS and BITS | Article and book, XML and reading views, missing journal diagnostics | [Rust](#scholarly-downloads-from-installed-packages) writes both records. The host displays XML, checks edited records, prepares Crossref and assembles submission packages. |
| Comics | Japanese *Pepper & Carrot*, moving a gutter and undoing the edit | Rust pages. TypeScript provides panel handles and edits source. |
| Composed pages | Timeline, facing pages, Design and Content | Rust geometry. TypeScript provides editing controls and selection. |
| Diagrams | Six-page manual and navigation | [Rust](#installed-diagram-apis-on-31-december-2026) parses and draws the supported diagrams. The host displays the result and manages editing. |
| Conditions | Student, teacher, default, custom audience and review of three versions | Rust composes each requested version. TypeScript selects the conditions and displays the review. |

On 2 January 2027 a fresh production build opened Spanish *Señales*.
Canvas composed 56 pages. PDF opened and Folio moved from the cover to
spreads 2–3 and 4–5. HTML displayed the text in one and several columns.
EPUB opened document 1 of 15 in reflowable mode and page 1 in fixed
mode. SCORM listed 14 units in both layouts for 1.2 and 2004. JATS
showed the Spanish article and its missing-journal warning. Switching
to BITS produced a book. Returning to Canvas and PDF reused the
[two WASM downloads](../BENCHMARKS.md#installed-files-and-bytes-fetched-by-the-browser).
The [editor test](../BENCHMARKS.md#typing-and-partial-repaints-in-chrome-2880)
also checks the worker layout and screen pixels after real keystrokes.
The local server lacked Vercel's analytics script. The earlier browser
runs below exercised the other variants. The [recorded review](../REVIEW.md)
documents layout changes independently of these UI checks. The
[recording comparisons](../REVIEW.md#note-areas-and-qr-codes) check
all 3,765 builds, including the Japanese index widths, formula drawings,
the 18 QR codes that crossed a note boundary and the [line breaks in two
guides](../REVIEW.md#line-breaks-in-the-japanese-and-chinese-guides).

The editable [Word](#editable-word-files-from-installed-packages),
[InDesign](#idml-publication-in-the-layout-worker) and
[Braille](#braille-downloads-from-installed-packages) flows have their
own checks. The [host inventory](../STATUS.md) also lists the retained
TypeScript APIs for callers supplying their own trees. The reference
compositor is absent from the installation.

## Reproduce the checkout comparison

`run.mjs` asks what the Sandbox asks for a book, build by build, and compares the native engine with 1.x (#2805). It
runs the layout worker, its client and the layout service of the Sandbox in Node, from the sources of the working tree.

```sh
pnpm install && pnpm build                                  # once: dist/ has files that src/ does not
node rust/scripts/session-wasm.mjs FILE.wasm --layout       # worker ABI without export backends

# from the root
pnpm sandbox:engine --wasm FILE.wasm                        # every edition
pnpm sandbox:engine kokoro.ja 'made-*' --out mine           # some of them
pnpm sandbox:engine --out new --before old                  # fails only for what became worse than in the report `old`
pnpm sandbox:engine 'made-*' --check                        # alters recorded documents: each change has to be found
node rust/migration/sandbox/edits.mjs --wasm FILE.wasm      # edits of the recorded chapters, once they are recorded
```

The comment at the head of `run.mjs` has the other options. A run exits with 1 when a build falls back, stops or
differs. The books are 30 editions of the public presets, the 12 of the guide that the Sandbox opens first, and the
made ones of `made/books.mjs`, which are for what no public book has.

## Edits in the npm installation

Build the web distribution first. Run these commands from the root with the
same `POSTEXT_SANDBOX_WORK`, if set.

```sh
node rust/migration/sandbox/run.mjs --only-record --jobs 2
node rust/migration/package-check.mjs --all --edits
```

The checkout prepares the same documents, edits and font payloads as the
Sandbox. The second command unpacks the nine tarballs outside the checkout.
A separate thread imports the worker entry of the installed `postext`, with
the WebAssembly module supplied by that package. Each edited document must
agree with a fresh native build of that state. Cancellation and a foreground
edit after another chapter are covered where applicable. Requesting the
1.x engine must leave the worker on Rust. Skipping an edition fails the run.

To repeat an edit comparison after changing the implementation, keep that
corpus and run `node rust/migration/package-check.mjs --all --edits --replay`.
As for a full replay, all selected recordings must come from the same
source revision. The check reads the hashes of the recorded inputs and
the reference results before running edits. Both paths check each recorded
font against its file name before handing the bytes to the worker. A
normal run without `--replay` still rejects a different source revision.

The initial consumer has no optional peers. The edit test then copies the
installed Verovio peer beside the tarballs. Its notation fixture must have
an engraved system on opening and after undo. Matching empty placeholders
would make a fresh build and a broken edit look identical.

Pass `--books` last to compare every recorded build with the installed
worker. Options after it go to `run.mjs`. For example, use
`node rust/migration/package-check.mjs --all --books --replay --out packed --before previous --keep`.
Run `--only-record` first. The replay verifies the inputs and expected
trees of every selected edition and requires one source revision across
all of them. It never refreshes the 1.x results. The reference host loads
its citation provider from the same source snapshot as the compositor.
The package has no access to the checkout's fallback engine, so a refused
or stopped layout fails even if the source comparison allows a fallback.
Use `run.mjs --installed /path/to/node_modules/postext` to test a specific
installation directly.

To rerun one edition against an existing installation use
`node rust/migration/sandbox/edits.mjs made-jump.en --installed /path/to/node_modules/postext`.
The source run with `--wasm` also instruments composition calls inside the
worker. That instrumentation is unavailable through the public package.

## PDF publication in the layout worker

Use the built web package and a recording as above. The first command checks
the installed worker during an edit. The second runs the current Sandbox
planner and checks every chapter of its print pass against a complete
project. The third replays individual 1.x requests with their original
continuations. Use `--installed PATH` to change the worker package, or
`--save DIR` to inspect the PDFs and diagnostics. The planner is the
one built in the checkout. In PDF comparisons, `--strict` fails on
changed pagination, a missing image or a missing glyph. Record a fresh
case after a change to the book's fonts. Keep the old recording in its
own work directory for the comparison.

```sh
node rust/migration/package-check.mjs --all
node rust/migration/sandbox/print.mjs --live --inspect /tmp/postext-live --strict
node rust/migration/sandbox/print.mjs --inspect /tmp/postext-recorded
node --expose-gc rust/migration/sandbox/print.mjs --measure file alf-layla.ar
```

For a single edition, `--measure file` returns just the publication result,
`--measure deferred` also sends the compact page tree and `--measure eager`
decodes it on the caller's thread. Use a new Node process for each sample.
The clock starts after preparing the input and registering fonts. The
worker loads the writers during the measurement. The process high-water
mark includes the recorder, worker and any decoded pages. Check the file
digest across all three runs.

On 2 January 2027 the installed worker at `3a1e6ccb1a` and the macOS
ARM64 command produced identical PDFs for the two *Señales* editions.
Chrome in a fresh profile showed the same bytes in the PDF viewer.
For Spanish, the print inspector read eight embedded fonts, 56 pages
and DeviceRGB. It warned that the preview was a screen edition.
The [English view](../../../packages/postext-sandbox/src/storage/viewHash.ts)
opened directly with `#preset=senales&lang=en&view=pdf` and showed 52 pages.
The [link check](../CONFORMANCE.md#links-on-printed-qr-codes-2878)
covers 30 clickable codes and their accessible descriptions across
the 108 pages. Use the same recordings as above, an unpacked npm
package at `$PKG` and the matching native command at `$POSTEXT_BIN`.

```sh
out=$(mktemp -d)
node rust/migration/sandbox/print.mjs --strict --installed "$PKG" \
  --save "$out/worker" senales.es senales.en
for lang in es en; do
  "$POSTEXT_BIN" pdf apps/web/public/presets/senales --offline \
    --locale "$lang" -o "$out/$lang.pdf"
  cmp "$out/$lang.pdf" "$out/worker/senales.$lang.pdf" || exit 1
done
```

To compare the displayed file, open the PDF tab, wait for the viewer
and compute SHA-256 on the bytes of its local blob URL. For this build
the results in the browser, worker and command were
`db38b859dfa6865f115f72407ac2efd3685b9bb1652f37c92a7c4e055b1551a4`
in Spanish and
`5f5a639d268fc1a5610cdbdd1bbfc3632b2cf4f5291b968159693fd1da35ca21`
in English.

On 31 December 2026 the web worker printed 67 editions, 10,380 pages,
without a missing picture. Every page count matched. The comparison checks
labels, sizes, main columns, floats and margin notes, the boxes, text and
baselines of lines, segment widths and page links. It does not compare
pixels or prove the reading order. At the first check 15 pages in nine
editions differed and the strict comparison failed.

- The three citation books repeated their references in the chapter path.
  One also numbered notes differently. The exercise chapter had no answers
  in that path. The whole book had one bibliography and included the answers.
- Both glossary tests differed in the links of the glossary.
- The English, French and Italian guides broke lines differently on seven
  pages between them.

After decision 525 all 12 guides agreed. Eight pages in the other six
examples still differed. In a two-column regression a rejected page
break in the first chapter shortened a later paragraph from 13 lines
to 12. The test compares that second chapter with a control whose first
chapter fits without a retry. The comparison above still uses the
original recorded inputs for each individual chapter.

With the packaged build at `64057124a8`, `--live --strict` passed for
all 67 editions and 10,380 pages. Each of the six examples below is
included. No recorded input, expected tree or list of accepted differences
changed. The six remaining missing-glyph warnings are independent of this
test. A book and its chapters can both lack the same character.

- The planner reads a bibliography even when its chapter cites nothing.
  The compositor also honours an explicit directive with an older context
  ([#2811](https://github.com/drnachio/postext/issues/2811)).
- Calls generated by CSL continue across chapters, including through a
  chapter with no notes ([#2812](https://github.com/drnachio/postext/issues/2812)).
  The public counter helper accepts the finished document in
  `continuationAfter(content, config, before, doc)`.
- A separate answer key gets the book's exercises, and its cache key
  changes when an answer changes ([#2813](https://github.com/drnachio/postext/issues/2813)).
- The two glossary chapters link their page labels to earlier occurrences
  ([#2814](https://github.com/drnachio/postext/issues/2814)).

On replay of the **frozen** requests for those six editions, the old planner's
continuations in `made-cite-notes.en` still start two chapters at the
wrong note, affecting pages 3 and 5. The old request for page 9 of
`made-exercises.en` contains an empty outline. These differences remain
observable without `--live`. The current planner supplies the necessary
counts and exercise records.

The installed replay at `64057124a8` took all 3,765 builds through
Rust. Of these, 1,884 matched exactly, 1,591 had only listed differences
and 290 differed. Comparing all results with `f0bf9284ba` gives 31
changed trees in five synthetic editions and zero changed public books.

- Twelve builds (the final chapter of three citation styles in four
  modes) now show one heading and three entries under *Works*. The 1.x
  request placed the same bibliography twice. All twelve are still
  counted as different.
- Thirteen more builds of `made-cite-notes.en` differ only by the
  additional `citationFootnotes` count on the tree or its copy in
  the chapter record. All thirteen also count as different.
- Six already differing glossary builds (two examples in three modes)
  now link page numbers across chapters. There were no further changes
  in the saved results. The two page-count differences remain confined
  to paged HTML of the Spanish *Señales*.

The Spanish browser test opened the regular PDF tab with the packaged
engine. The 56-page *Señales* download, the export of a copy in Books and
the worker replay were identical (8,859,139 bytes). The current chapter
was a one-page index (18,179 bytes). The print check read eight distinct embedded
fonts. For the Spanish guide it read 114 pages, 210 × 280 mm and 22 embedded
fonts. All nine level signs and the Chinese grid were visible. Changing
from Folio to PDF retained page 63. Both chapter downloads matched the
preview bytes. The browser test used the first implementation with a
deferred tree. The worker now returns findings directly for whole books.
A chapter still updates the editor's page index.

In a second browser run, PDF/X-4 for *Señales* produced 112,408,739 bytes,
20 placements of 18 distinct CMYK images and a 122,152-byte output profile identical to the supplied
FOGRA39 file. Selecting an ordinary PDF again reproduced the initial PDF
byte for byte. This checks embedding and the return to RGB. It is not a
certification of PDF/X compliance.

After the change to lossless image compression (decision 527), the
installed worker wrote 93,817,558 bytes. Fourteen images use the
predictor. MuPDF gave the same 267,561,600 decoded CMYK bytes as before
and both MuPDF and Poppler gave identical renderings on every page at
72 dpi. The comparison also checks every non-image object, including
the supplied ICC profile, soft masks, text and navigation.

To repeat, use `--installed PATH` for each build, pointing at the
unpacked `postext` directory with its dependencies. The reference build
is `9746ca541c` or `6add188d54`. Use the same checkout of this script
for both runs. The last step takes PyMuPDF and Poppler's `pdftoppm`.

```sh
for version in before after; do
  node --expose-gc rust/migration/sandbox/print.mjs --measure file \
    --fogra39 --installed "$version/package" --save "$version/output" senales.es
done
python3 rust/migration/sandbox/press.py before/output/senales.es.pdf after/output/senales.es.pdf
```

A print job uses a separate native session with the worker's registered
fonts. It reads a project or a chapter with its continuation. The same
revision supplies its diagnostics, optional pages and PDF. For PDF/A-3
and PDF/A-4f the editor can supply the original sources independently of
the print version. The worker keeps host file IDs out of project paths
and restores them in the returned tree and diagnostics. See decisions
[523 and 524](../DECISIONS.md#523-publish-a-source-project-from-the-layout-worker).
The TypeScript PDF writer still handles an arbitrary supplied page tree.
The file inspector and Checks panel still use TypeScript.

## Checking the printed revision

With `capabilities().printChecks`, a composed session supports
`printChecks(scope, profileFile?)`. The worker's `printPdf` accepts
`checks` independently of `document`. Choose `office` for the desktop
printer's margins, `press` for a print job with crop marks or `cmyk`
for a job with colour separations. Reports contain `issues`, the
zero-based `pageIndexOffset` and `pageNumbers` in page order. Subtract
the offset from the issue's `pageIndex` to index this array. File keys
are the original IDs in `resourceBytes`.

The SDK's `preflight_with` returns physical bounds and source ranges.
For the panel `tree_preflight` applies the same checks to one page of
interchange geometry at a time in Rust. This preserves the panel's
visible excerpts, office margins, numbering and UTF-16 selections.
The UI merges these with placed PDF master reports and the writer's
font diagnostics. It can still inspect an independently supplied tree.

```sh
for scope in office press cmyk; do
  node rust/migration/sandbox/print.mjs --installed "$PKG" --checks "$scope" --strict || exit
done
for mode in deferred checks checks deferred deferred checks; do
  node --expose-gc --max-old-space-size=8000 rust/migration/sandbox/print.mjs \
    --installed "$PKG" --measure "$mode" --fogra39 alf-layla.ar || exit
done
```

On 31 December 2026 each comparison used the same worker job to obtain
both its report and the page tree for the TypeScript checks. The test
compared order, keys, sources and measurements to five decimal places
with the same picture files and profile. Each scope covered 67 editions
and 10,380 pages. All 14,655 office findings (20 mm), 15,580 press
findings (crop marks) and 16,513 CMYK findings (PDF/X-4 and FOGRA39)
agreed. A separate comparison covered 119 sheets in 43 editions with
their own settings (287 findings) and again with FOGRA39 (440). All
238 PDF files were byte-identical to those before the check moved
into the worker. A crossing fold must be
measured from the trim, even when the press sheet includes crop marks.

On an M4 Mac with 32 GiB and Node 24.22.1, the medians of the three runs
per mode above were 14,398 ms and 1,880 MiB peak process RSS for the
deferred tree, 12,945 ms and 1,866 MiB for the report. The deferred
measurement stops before expanding the tree or running checks on it.
The report included 49 findings and 2,700 page numbers (23,589 bytes
as JSON). All six PDF files had 173,717,800 bytes and SHA-256
`e56a4b79358337a9948de2e7a1f0e041c890cd1f0f01f1ebf00dc29d2441d940`.

In a production browser build the PDF check of a PDF/X-4 copy of
*Señales* showed 154 small text warnings, 18 distinct RGB pictures and
a 268 ppi cover photograph. The 93,817,558-byte download matched the
installed package. Checking the index alone showed its 8.5 pt warning
on printed page 3. This exercises the chapter offset and the report
links. It does not certify the file.

## Cover sheets in the layout worker

The panel and WebMCP use the same Rust publication job, including
the sheet's generated artwork, the book's print files and output ICC
profile. The Rust session checks the printed sheet before closing. WebMCP
can print a sheet without building a preview. The current Sandbox still
prepares the sheet design in TypeScript. Front cover JPEGs, proofs with
guides and the other image downloads use Canvas.

Run the paired deliveries with the same recordings as the PDF check.
Use new output directories. The independent verification uses PyMuPDF
and Poppler's `pdfinfo`. It checks geometry, text, image dimensions,
color spaces and the exact embedded profile bytes. It does not certify
full PDF/X conformance.

```sh
node rust/migration/sandbox/covers.mjs --installed "$PKG" --save /tmp/postext-sheets
node rust/migration/sandbox/covers.mjs --installed "$PKG" --save /tmp/postext-press --fogra39
python3 -B rust/migration/sandbox/covers.py /tmp/postext-sheets /tmp/postext-press
```

On 31 December 2026 the 43 editions with print versions yielded 56
covers, three jackets and 60 endpapers. All 119 sheets matched the
complete preview page in the ordinary run and again in PDF/X-4. The
238 files reopened with the expected media, bleed and trim boxes.
Every painted character retained its position and direction between
profiles. Each FOGRA39 delivery contained the requested four-channel
profile. The 53 RGB images became CMYK and the two gray ones stayed gray.

For each request, the check compares the installed package's
`postext/production` builder with the Sandbox source before handing
the result to the installed worker. A stale package failed this
comparison for both affected books on their first endpaper.

The live sheet run also checks the inherited designs of *Pepper & Carrot*
and *One Thousand and One Nights* (#2840). The 13 cases keep their
lettering. All 26 endpapers keep their ground and marks without the
overprinted cover text, in both profiles. Compared with the preceding
Rust PDF/X-4 run, only those 26 sheets changed. The other 93 files
matched byte for byte. The independent builder check in `../covers`
matched all 2,433 sheets. It compares current source on both sides.
The 21 stored drawings in `../covers/covers.json` and the Sandbox
recordings retain the earlier behavior. A recording starts after
the builder has selected the frames, so replay alone cannot detect
an incorrectly inherited frame.

The Spanish browser downloaded the same *Señales* sheet as the installed
worker (1,359,980 bytes, SHA-256
`d41a41956edcdec19757a0b65d80c75866678cb30a13fec27a0e3e17bd826268`).
The earlier TypeScript export was 1,352,595 bytes. It used the same
boxes and painted characters with two additional trailing spaces at
line ends. The rasterizations are close but not identical. MuPDF at
72 dpi found 0.067% of RGB samples differing by more than 20 levels.
The panel also produced a 1,701 × 2,400 JPEG and a 4,093 × 2,870 PNG
with the guides.

## EPUB publication in the layout worker

The packaged worker's `publish` method accepts `epub` and `epub-fixed`.
Both the tab and the Books panel supply source chapters, continuation,
metadata, the book's screen media and font permissions. Rust lays out
the book, writes the EPUB and reports actual ZIP weights, image changes
and the delivery estimate. The host chooses the cover, inlines SVG
fonts and displays the reader. A publication cannot replace the editor
session or widen its font permissions. The reference build and
`postext-epub` for externally supplied page trees retain their TypeScript
writers. An error in the Rust writer is reported to the caller.

Use the same recording and installed package as for PDF above.

```sh
node rust/migration/sandbox/epub.mjs --installed "$PKG" --save /tmp/postext-epub
node rust/migration/sandbox/epub.mjs --installed "$PKG" --cover preview
node rust/migration/sandbox/epub.mjs --installed "$PKG" --cover first --layout fixed senales.es
```

The offline check registers the recorded faces in a fresh worker per
edition and uses the Sandbox's `openViewerBook` on every file. It checks
metadata, the cover, spine, page viewport where applicable, each reader
document and the writer's total byte count. It uses a small known SVG
for the cover. `--cover supplied` gives the image in advance. With
`--cover preview` the host receives the page count, reads one page and
supplies that same image after layout. With `--cover first` the host
marks the image as a rendering of page one, so only the fixed edition
omits the extra cover document. `--cover chapters` reproduces the earlier
extra chapter layouts from the recorded requests. It excludes planning,
cover painting and UI time. Run one edition and layout per fresh process
for time and peak RSS. `publishKiB` is the process peak before opening
the viewer and `peakKiB` includes the reader.

On 31 December, 67 editions yielded 134 EPUBs with supplied covers.
The reader resolved 10,447 fixed and 990 reflowable spine documents.
Each set had 10,380 page-list entries. EPUBCheck found a single NAV-011
in the first run. A heading jumped across another chapter in the fixed
edition of `made-jump.en`. After ordering fixed links by actual page
([decision 530](../DECISIONS.md#530-order-an-epub-outline-by-its-actual-reading-units)),
only that file's navigation XHTML and NCX changed. All 134 files passed
EPUBCheck. Missing alternative text, withheld fonts and other host
warnings are separate from archive validation.

The worker at `a5382b6631` repeated all 134 files byte for byte with
`--cover preview`. A further four publications of `senales.es` and
`made-jump.en` with `--cover first` passed EPUBCheck. The 56 physical
pages of the first book then give 56 fixed reading documents, or 57
with a separate jacket. Both versions retain a cover image.

In the packaged Sandbox the fixed and flowing downloads of *Señales*
were 9,736,935 and 8,915,143 bytes before and after the change. In the
fixed book the images on pages 2–3 loaded and the second contents link
went to 10–11. The flowing reader advanced to its second of 15 documents.
Downloads from an editable copy in Books passed EPUBCheck and now have
the same cover, chapters and resources as the preview. Only the project
UUID in the OPF and NCX differed between the two fixed downloads.

The following checks ran with Node 24.22.1 and the unpacked web package
on the same 10-core M4 with 32 GiB. Three fresh processes per case,
alternating order, fixed layout, median wall time from the first request
until publication and median peak resident size before opening the
viewer. The process also holds the recorded fonts and project. The
first page is decoded in the preview case, including on the long book.
Each pair used one identical cover and all six files per book had the
same SHA-256 digest.

| Edition | With chapter layouts | One-page preview | With chapter layouts, MiB | One-page preview, MiB | EPUB bytes |
|---|---:|---:|---:|---:|---:|
| `alf-layla.ar` | 12,997.5 ms | 7,227.2 ms | 1,794.2 | 1,481.2 | 32,444,896 |
| `senales.es` | 587.5 ms | 426.0 ms | 563.0 | 546.7 | 9,363,571 |

```sh
for edition in alf-layla.ar senales.es
do
  for mode in chapters preview preview chapters chapters preview
  do
    node --max-old-space-size=8000 rust/migration/sandbox/epub.mjs \
      --installed "$PKG" --layout fixed --cover "$mode" "$edition"
  done
done
```

## SCORM publication in the layout worker

The course tab and WebMCP send the same ordered organization and the
whole source to `publish`. The original chapters supply numbering and
link targets. Only the selected learning units appear in the menu.
For reflowable content the selected text ranges also limit missing
picture warnings. In fixed layout a shared page can show a neighboring
picture, so the warning follows the pages delivered to the student.

Use the same installed package directory and recordings as for EPUB.
Keep the full and partial results in separate, empty directories.

```sh
node rust/migration/sandbox/course.mjs --installed "$PKG" --save /tmp/postext-course
python3 -B rust/migration/course-verify.py /tmp/postext-course
node rust/migration/sandbox/course.mjs --installed "$PKG" --save /tmp/postext-part \
  --partial senales.es made-exercises.en made-conditions.en kokoro.ja postext-guide.es hongloumeng.en
python3 -B rust/migration/course-verify.py /tmp/postext-part
```

On 31 December 2026 both layouts in both SCORM versions passed for all
67 editions. The 268 archives contained 3,692 units, 22,610 document
references and 160 exercises. A second run selecting alternate leaves
checked 24 archives, 740 units, 2,200 document references and eight
exercises. The verifier checks ZIP integrity and inventory, validates
the manifest offline, follows every unit to its launch data, compares
the requested titles, parses the content and checks internal targets
and exercise keys. The 1.2 schema itself emits the existing namespace
warning described in [Conformance](../CONFORMANCE.md). A failed
validation returns a nonzero status. The publication diagnostics for
the full run include unavailable SVG faces in 20 archives, missing
descriptions in 12 and withheld faces in four.

In the 1.2 English Hongloumeng packages the original menu exceeded
the schema's limit in twelve places. After [#2815](https://github.com/drnachio/postext/issues/2815)
only the two manifests changed. The other 266 archives were byte
identical. The full titles stay in the launch documents.

In the Spanish Sandbox all four downloads of Señales had 14 launchable
units. Clearing Agricultura intensiva in the 2004 reflowable tree
replaced a chapter with the five remaining sections. The manifest had
18 units and the removed section was absent from the course text.
All five downloaded manifests validated. In a separate local browser
run against scorm-again 3.9.4, all four exercise packages restored the
chosen answer, both written answers and the score after termination
and relaunch. Visiting the second page completed the two-page fixed
unit. The LMS recorded no invalid calls. This tests that adapter only.

### Checking attempts in Moodle (#2823)

On 31 December 2026 a browser learner used a fresh local Moodle 4.5.17+
course. To repeat the check, generate the four `made-exercises.en` ZIPs
above and add each as its own SCORM activity. Use the same learner,
origin and browser profile for all launches. Check the activity reports
after exiting as well as the visible answers.

1. Complete Planets in 1.2 fixed. Pick Mercury, enter `keeper` and
   `storm` and check the answers. The raw score is 100. The status
   remains incomplete until page two is visited.
2. Enter Planets in 2004 fixed. All three choices and both blanks must
   be empty, with no score or interactions. Complete the same steps.
   The raw score is three and the scaled score is one.
3. Enter 2004 reflowable, choose Venus, check, then leave with a score
   of zero. Complete 1.2 reflowable correctly. Return to 2004 reflowable.
   Only Venus should be selected, with the original zero. Try again
   and check all three correct responses.

The 1.x player could start a different activity with full marks. After
[decision 547](../DECISIONS.md#547-keep-exercise-answers-with-the-lms-attempt)
each launch started empty. The LMS retained the wrong answer across the
intervening activity and recorded both correct interactions after the
retry. Its completion and grade records for the four activities matched
the raw scores above. Moodle exposed the 2004 content as `SCORM_1.3`.
This tests that particular player and LMS combination. Full 2004
sequencing and assistive technology coverage remain separate checks.

## HTML publication in the layout worker

Books uses the native worker for both HTML menu entries. The fixed
reader places pages in one column. The variants entry requests the
active variant first and passes the other declared names in order.
Rust composes each version with its own scores, shares fonts and
images across the HTML file and writes the selector. The worker
returns the initial page count and deduplicated diagnostics. A failed
writer does not trigger a second layout. The interactive HTML tab
still renders the current Rust page tree in TypeScript, as does the
public API for externally composed pages.

Run with the installed package and the same recordings as for EPUB.
Use a fresh output directory for each run. These checks use the
recorded font files and original screen media. They do not execute
the downloaded scripts.

```sh
node rust/migration/sandbox/html.mjs --installed "$PKG" --save /tmp/postext-html
python3 -B rust/migration/html-verify.py /tmp/postext-html
node rust/migration/sandbox/html.mjs --installed "$PKG" --save /tmp/postext-flow --flow
python3 -B rust/migration/html-verify.py /tmp/postext-flow
```

On 31 December 2026 the 67 fixed readers had 10,376 pages, 20,375
internal links and 742 images. The 67 fluid readers had 19,145 links
and 1,359 images. The page count differs from print by four. Both
conditional output examples substitute four paragraphs for nine in
the first chapter. The fixed reader uses a global fragment identifier
and a chapter-local `data-page` value. The check verifies both.
The original recordings include warnings for unavailable SVG fonts
and missing image descriptions. Two fluid readers also withheld faces.

In the Spanish Sandbox the downloaded Señales reader had 56 pages in
14 chapters. The teacher and student cookbook download opened on the
teacher edition. Switching to the student hid Pacing and let the reader
reveal both correct answers in the second exercise. Switching back
restored Pacing. The Spanish switcher showed both translated labels
and all five student navigation targets resolved. A single Spanish
edition had two pages and no selector. Tests in an isolated npm
installation also exported fixed and fluid switchers between edits
and checked that the optional deferred tree was the opening edition.

## IDML publication in the layout worker

The Manuscript dialog and WebMCP send the same job. The Sandbox chooses
the source, version policy, permitted font families and original or
preview images. Rust composes the book and writes the IDML and companion
files. The host transfers the buffers, presents any warnings, and wraps
a delivery with companions in a ZIP. A job that fails in Rust fails
the download. The checkout comparison can still supply its own page
trees. The public `postext-idml` writer for supplied trees remains in
TypeScript.

Run with the same recordings as for EPUB and a fresh directory per job.

```sh
node rust/migration/sandbox/idml.mjs --installed "$PKG" --save /tmp/postext-links --linked --reopen
node rust/migration/sandbox/idml.mjs --installed "$PKG" --save /tmp/postext-embedded --reopen
node rust/migration/sandbox/idml.mjs --installed "$PKG" --save /tmp/postext-frames --active --frames --reopen
for name in links embedded frames; do
  python3 -B rust/migration/idml-verify.py "/tmp/postext-$name" || exit 1
done
```

On 31 December 2026 all 67 editions in each run reopened through
`readIdml` with the requested page count and no reader warnings. The
independent XML check verifies the ZIP members, design map, story and
image references, embedded data, companion files and condition visibility.

| Delivery | Pages | Stories | Embedded pictures | Linked files | Font files |
| --- | ---: | ---: | ---: | ---: | ---: |
| All versions, linked, threaded, measured lines | 10,382 | 38,766 | 1,292 | 1,565 | 481 |
| All versions, embedded, threaded, measured lines | 10,382 | 38,766 | 4,732 | 0 | 0 |
| Active version, embedded, separate frames, reflow | 10,380 | 85,487 | 4,749 | 0 | 0 |

On 1 January 2027 the installed packages before and after
[#2843](https://github.com/drnachio/postext/issues/2843) each reopened
all 201 deliveries. The independent check counted the same pages and
pictures as above, with 38,763 stories per threaded run and 85,483
stories in separate frames. Compared with 31 December, *Kokoro* drops
three decorative runs of thirty ellipses from the contents (decision
572). In the French guide, the frame export restores two backticks of a
code example and the page 48 running head moves in the story sequence.
After accounting for these changes, the non-whitespace text of the
affected books matches the earlier export.

To isolate the inset fix, keep each installation's three deliveries
in separate directories. Repeat for linked, embedded and frame output.

```sh
python3 -B rust/migration/idml-insets.py "$BEFORE" "$AFTER"
```

All 67 separate-frame files, 50 of each threaded set and all 2,046
companions were byte-identical across the fix. In each threaded set
the other 17 books added 71 styles and 725 assignments. For every
assignment the checker compares the style with that exact frame's text
preferences. Removing only those styles and restoring the previous
assignments in memory recovers every original ZIP member. Report
fields other than elapsed time and archive length must match too.
See the [desktop proofs](../desktop/README.md) for what InDesign
actually preserves after reopening the file.

On 2 January 2027 the independent reader reopened all 201 deliveries
after [#2861](https://github.com/drnachio/postext/issues/2861). Each
threaded set had 10,382 pages and 38,760 stories. Separate frames had
10,380 pages and 85,480 stories. To check the change, use each of the
three matching pairs of output directories from after #2843, with
`BEFORE` taken before the note fix and `AFTER` from the candidate.

```sh
python3 -B rust/migration/idml-notes.py "$BEFORE" "$AFTER"
```

Of the 201 archives, 195 matched byte for byte, as did all 2,046
companion files. In each set, the two *Señales* editions lost only
three empty stories. All 30 QR patterns and destinations survived.
Two English codes and one Spanish code previously extended past their
frames. Each now fits its own note. The check compares the vertices
after translation, the remaining story XML with object numbers
normalized, note order and spreads, other frames, masters, pictures,
resources and URLs. One English group moves up 13.2 pt, another shares
the adjacent group's separator and the threaded frame on spread 20
gains 13.2 pt at the foot without moving its top or changing its links.
The [InDesign checks](../desktop/README.md) cover a separate sample.

After [#2816](https://github.com/drnachio/postext/issues/2816), reflow
wrote explicit direction and a World-Ready composer for 15,511 Arabic
paragraphs across three books. The text of every story stayed in the
same order. The other 64 files remained byte-identical.

A repeated link needs only one file. Inline artwork can remain embedded
in a linked delivery. Writer warnings cover SVG, inline objects in
vertical text, variable values that depend on the active version,
restricted faces, and InDesign's vertical composition rules. The two
extra pages come from composing alternate text. The installed-package
test also grants and revokes a registered face's permission across
three jobs and checks the actual bytes of every delivered copy.

In the Spanish Sandbox both the bare IDML and ZIP for *Señales* matched
all 220 inner files from the corresponding installed job after accounting
for the book title in `designmap.xml`. All 18 links and eight font files
matched byte for byte. The teacher recipe produced three pages with 35
conditional ranges for two audiences. Selecting only the version on
screen produced two pages with no conditional ranges. On a
[separate desktop run](../desktop/README.md#adobe-indesign) both InDesign
versions retained the teacher notes as switchable text. The exercise
marks and edition label follow the version selected at export. Use the
student version alone when distributing the learner file.

## Editable Word files from installed packages

The installed `postext/word` writes a plain copy for review (`semantic`)
and a flowing book (`formatted`) through the same Rust writer. The
`facsimile` control uses the TypeScript writer for supplied pages.
In each case `word-host.mjs` writes the same document twice, compares
the bytes, reads the file and applies it to the original chapters. Run
from the repository root with a built distribution. Set `WORD_CONSUMER`
to an absolute consumer `package.json` path to use a separate installation.

```sh
out=$(mktemp -d)
export POSTEXT_ENGINE=wasm
node rust/migration/word-host.mjs "$out/book" >"$out/book.json"
for group in media tables equations pipe rules cells placement turns spans
do
  node rust/migration/word-host.mjs "$out/$group" "--$group" >"$out/$group.json"
done
python3 rust/migration/word-edits.py "$out/book" "$out/book" "$out/revised"
node rust/migration/word-review.mjs "$out/revised/candidate"
# Set POSTEXT to the absolute path of the native executable.
python3 -B rust/migration/word-passages.py "$POSTEXT" "$out/passages"
node rust/migration/word-review.mjs "$out/passages"
```

To check a transition from 1.x, use a 1.x run of `word-host.mjs` as
the first directory argument to `word-edits.py`, then give
`word-review.mjs` both `"$out/revised/host"` and `"$out/revised/candidate"`.
The script changes the text of one visible Word run at a time, keeping
the original map. The review check repeats the merge after removing
the custom XML parts and their package relationships. It requires the
expected Markdown in every chapter and checks the status of each edit.
The broader [reader comparison](../word-read.mjs) also compares styles,
including differences that do not affect editing.

On 31 December the package made 333 files of each kind, all deterministic.
Reading them back introduced no changes in 999 manuscripts. Compared with
the checkout writer, the two editable variants each reported five extra
warnings (two TeX expressions and two pipe tables preserved as source
and one missing resource). Their combined archive sizes grew by 30,589
and 41,083 bytes respectively. The 21 independent corrections in each
editable design returned to the right chapters with the old and new
files, both with and without the map (168 merges).

On 1 January the installed `postext/word` used the Rust reader for
`isExportedDocx`, `exportMapLost`, `rebuildExportMap` and `applyDocxEdits`.
The package repeated all 999 unchanged returns and 168 merges above.
[The passage cases](../word-passages.py) change only the main story.
They remove adjacent paragraphs, headings, verse lines, whole stanzas,
boxed text and words across formatting boundaries, or insert a paragraph
after a box. Both editable designs returned the expected source in the
CLI (24 checks), the installed package and Chrome (24 checks with the
map and 24 after removing it on each host). No test changed a reference
manuscript in the checkout.

Chrome also refused to apply a deletion when the map and the document
property named different exports. It accepted a matching reconstruction
and refused a stale one. On an M4, identifying a mapped DOCX containing
an unreferenced 22,020,150-byte bitmap took a median 0.1 ms in Chrome
across eleven warm calls, close to the browser timer resolution.
The previous package reader took 14.9 ms. This measures the synchronous
identity check alone. The Rust reader can skip the image and main story
when the map and property survive.

For [#2842](https://github.com/drnachio/postext/issues/2842), remove
the custom XML and all bookmarks from the main story but leave the
export properties. Pair the same 24 edited files with eight unrelated
manuscripts under two chapter names. Both the installed 1.149.1 reader
and the earlier 2.0 build reconstructed 64 maps in 384 attempts. Neither
applied a change. With the text check in decision 583 the count is zero.
An unchanged source still permits reconstruction after a rename.

In the production Sandbox open *Fuego desde abajo* from the chapter
opener with a full-width band. The unrelated file above now offers
only dismissal and directions to open the original book. A formatted
copy of this chapter returned without its map but with its bookmarks
offered one correction, from 1350 to 1352. After applying it and using
Undo the complete 989-character Markdown matched the initial buffer.
The four combinations of plain and formatted with and without a map
also passed the earlier apply and undo check on this chapter.

In an earlier browser run, the Spanish Sandbox offered its two editable designs for
the current chapter and whole book. From *Señales* all four downloads
carried the Rust writer id. The formatted chapter had eleven embedded
font files and the plain one had none. The complete files measured
8,781,574 and 3,711,372 bytes. The browser fetched the additional
3,686,446-byte writer module on the first download and reused it.
Changing `Índice` to `Prueba Índice` in each chapter file, then removing
the custom XML from the formatted copy, yielded one proposed insertion
in chapter 2 on each import. The second showed the recovery notice.
Applying and undoing restored the original Markdown both times.

For a separate visual check, open the Japanese plate from
[round 4b](../../../packages/postext/src/word/semantic/design/round4b.test.ts)
in LibreOffice. The illustration fills a 127 × 188 mm page (4,572,000 ×
6,768,000 EMU). On macOS with LibreOffice 26.8.2.2, convert this same
DOCX twice, with a fresh profile for each driver.

```sh
for driver in aqua svp
do
  mkdir "$out/$driver"
  SAL_USE_VCLPLUGIN=$driver soffice "-env:UserInstallation=file://$out/profile-$driver" \
    --headless --norestore --convert-to pdf --outdir "$out/$driver" "$docx"
  pdftotext -raw "$out/$driver/"*.pdf - | tr -d '[:space:]'
done
```

The `aqua` PDF retained `1こころ本文。`. With `svp` the PDF contained only
`1`. The second result persisted when the image was removed. Horizontal
Japanese text survived both conversions. A headless conversion with
`svp` alone cannot establish that vertical CJK text is missing in Word.

## Scholarly downloads from installed packages

After recording the cases and building the native package, run either
the isolated npm check or a direct comparison using the current build.

```sh
node rust/migration/package-check.mjs --all --scholarly-report
node rust/migration/sandbox/scholarly.mjs --report senales.es
```

Omit `--report` from the direct comparison to fail on any difference.
Both commands check the public fields, including file names, media types,
resource ids, order, byte counts and SHA-256 digests.

On 30 December, the 67 editions produced 134 records. 80 matched
1.149.1 in all fields. All 1,708 assets matched, along with metadata,
references and abstracts. XML matched in 106 records. The 24 guide
exports retain formatting and table content, two glossary articles
retain the display forms of terms, and two conditional editions expand
variables. 50 warning arrays changed. Rust also reports omitted comics
and music and unresolved references. See [459](../DECISIONS.md#459-jats-and-bits-have-the-bytes-of-1x-unless-1x-loses-content)
and #2808. The separate 242-case article and book comparison matched in
full, including 12 ZIP, PMC or MECA archives and two Crossref deposits.

In the browser the 56-page Spanish *Signals* loaded just the initial
module. Opening JATS fetched the writers once for both the article and
the BITS book. The XML and reading views shared the instance. The
Spanish Archiving 1.4 file and the Spanish and English BITS 2.2 files
downloaded from the diagram manual passed local DTD validation.
The first download passed the DTD with four references written as
literal ids. The resource lookup now includes targets declared by a
Markdown block (#2793). After rebuilding, both Spanish downloads passed
the DTD, contained exactly the five figure ids in source order and linked
the four authored cross-references to `fig-lend`, `fig-renew`,
`fig-share` and `fig-month`. The fifth diagram, `fig-states`, has no
reference in the source. The notices about including Mermaid as source
text remain. The regression tests cover forward and backward references,
authored labels, citation syntax, tables and a missing picture.

The nine Cookbook examples in [#2793](https://github.com/drnachio/postext/issues/2793)
can also be checked against the installed package and the native executable.
Point `DTDS` at the local copies of JATS 1.4 (both tag sets with MathML 3)
and BITS 2.2. The CLI runs with an empty executable search path. The
comparison uses `xmllint --nonet` and resolves the worker from `INSTALLED`.

```sh
python3 -B rust/migration/scholarly-recipes.py "$POSTEXT_BIN" "$DTDS" \
  --installed "$INSTALLED"
```

All 93 XML bodies matched across 31 language and audience combinations
and three schemas. The checks include figure targets, alt text, tables,
MathML, conditional text, first-use italics and escaped source listings.
The 31 originals lack journal metadata. Each Publishing article raised
`jats.missingIssn` with that single schema failure. Supplying the test
journal in temporary copies made all 31 validate with unchanged bodies.
An additional caption in a copy of the atlas passed in each format.

For the browser check, open *Chapter opener on a full-bleed band*.
Its two level-one headings share one file, with two prior chapters.
The Chapter and Book (BITS) views show figures 3.1 and 4.1. Split a copy
before the second level-one heading in each language and select the new
file in the Chapters panel. Both English and Spanish show sections 4.1
through 4.4 and keep the reference to figure 3.1. Switching to Book shows
both chapter titles again. The English JATS and Spanish BITS downloads
from the Books menu each held an XML file and both SVGs, with all three
references resolved. The Spanish file passed the BITS DTD. The English
article produced the same single Publishing failure described above.

## Braille downloads from installed packages

After recording the cases and building the native package, compare BRF,
PEF, editable rows, warnings, language, title, settings and page count.

```sh
node rust/migration/package-check.mjs --all --braille-report
node rust/migration/sandbox/braille.mjs 'made-*'
```

The first command reports the differences for all books in an isolated
installation. The second uses the local distribution and exits with an
error on any difference. Both reject stale inputs, missing books, a
non-native package and any difference between a direct PEF download and
the PEF assembled from the same editable cells. No reference is written.
Set `PEF` to the [external schema folder](../CONFORMANCE.md#pef-schema-and-page-limits)
to validate every direct PEF with `xmllint --nonet`. Validation failures
also fail the report-only run.

On 30 December 2026 all 67 editions agreed on count, language, title and
settings. All 67 direct PEF files matched their editable counterparts.
Against the checkout comparison writer, 47 matched all rows and both BRF
and PEF bytes. Warnings matched in 61 editions. Two Spanish textbooks differed in warnings alone. Twenty
editions differed in their rows:

- Twelve guides and the English biochemistry and physics textbooks
  include mathematical transcription differences. Decision 431 explains
  the Nemeth changes. The guide also contains resolved references.
- The six constructed books cover article figure numbering, terms in a
  later chapter and heading references. See #2808 and the assertions in
  `package-consumer.mjs`. Print gives the article figures 1 and 2, the
  same numbers Rust uses in Braille.
- Four guides differ in warnings as well. Keep the report for the first
  changed page. A match with 1.x does not establish that a transcriber
  would accept the file. Omitted symbols and unsupported text codes
  still need review (#2773).

On 1 January 2027 we repeated the comparison with 2.0.0 against two
distinct controls. The published `postext@1.149.1` package predates
four fixes to the checkout TypeScript writer. A local build carrying
the same version number can include these fixes. Use `npm pack
--ignore-scripts postext@1.149.1` and its unpacked package directory
with its dependencies for `OLD`. Set `NEW` to the unpacked candidate,
`PEF` to the schema folder and `POSTEXT_SANDBOX_WORK` to the original
recording (`db48fb593b187601`). For the historical check the checkout
needs the five Git revisions listed in [braille-history.mjs](braille-history.mjs).

```sh
node rust/migration/sandbox/braille.mjs --replay --reference "$OLD" \
  --installed "$NEW" --report --history \
  --against rust/migration/results/validators/braille-history.json
node rust/migration/sandbox/braille.mjs --replay --installed "$NEW" --report --details
```

Replay checks the digest of each input and the original response stream.
The history check builds only the writer from each revision in a fresh
temporary folder. It holds the host, citation provider, chapters,
resources and settings constant. It checks the tag against the npm
package and the last TypeScript revision against the checkout for each
edition. The [report](../results/validators/braille-history.json) pins
the combined digest, changed fields and page counts. `--report` permits
differences from 1.x. A changed history or a different result between
direct PEF and the editable cells still fails the check.

| Control compared with Rust | Equal rows and both encodings | Equal warnings | Equal page counts | All fields equal |
| --- | ---: | ---: | ---: | ---: |
| npm 1.149.1 | 26 | 17 | 43 | 12 |
| Corrected checkout | 45 | 60 | 67 | 43 |

All 67 books kept their settings, title and language. The 67 direct
PEF files passed RELAX NG and matched the editable cells. Against npm,
14 books differed only in warnings. Against the corrected checkout, two
Spanish textbooks differed only in warnings. In addition to the 20
books above, French *Pepper & Carrot* now uses the French slash and
Spanish *Señales* keeps the number sign in mixed identifiers.

The 24 books gaining pages account for the entire increase from 9,621
to 10,221 pages. No book lost pages. Each row below compares consecutive
revisions, so one book can appear in several rows.

| Step | Books with changed BRF | Changed warnings | Changed counts | Added pages |
| --- | ---: | ---: | ---: | ---: |
| `d8b3db6a22` citations and works (474) | 4 | 16 | 0 | 0 |
| `9870346a50` chips, verse and figure notes (476) | 19 | 12 | 3 | 7 |
| `76c286503c` referenced figures and tables (477) | 22 | 42 | 22 | 577 |
| `f179bc6273` endnote references and part titles (478) | 25 | 5 | 13 | 16 |
| Rust 2.0.0 | 22 | 7 | 0 | 0 |

Against the Rust build immediately before [decision 586](../DECISIONS.md#586-preserve-french-and-spanish-literary-braille-in-mixed-words-2845-2846),
only four editions changed. The first changed row is one-based.
Changes to a wrapped line can move later rows on the same page.

| Edition | First page | First row | Changed rows |
| --- | ---: | ---: | ---: |
| `pepper-carrot.fr` | 3 | 11 | 11 |
| `senales.es` | 35 | 20 | 6 |
| `postext-guide.es` | 105 | 3 | 185 |
| `postext-guide.fr` | 4 | 15 | 2,588 |

The two French books no longer report 12 and 153 borrowed slashes
respectively. The French guide also retains one `æ` previously
reported as untranslated. Other unsupported symbols remain visible
in the warnings. The [archive comparison](../CONFORMANCE.md#literary-braille-in-20)
uses a different corpus of 591 projects.

The Sandbox PEF download uses `renderToPef`. Its BRF download uses
`renderToBrf`. Both read the logical book through the Rust session.
The synchronous `translateText`, `translatePieces`, `normalizeForBraille`
and `wrapCells` operations now use the same Rust engine. They need no
document and the browser subpath loads the primary module on import.
The [installed comparison](../CONFORMANCE.md#literary-braille-in-20)
covers 125 document cases and 3,240 runs. Both paths agree with Rust.
It preserves the 1.x inputs and itemizes the six books and 36 runs that
differ after the Spanish and French corrections. The binding still
encodes pages supplied or edited by a caller and exposes cell tables,
ASCII conversion and number formatting.

## What is recorded

1.x is recorded at run time in `rust/target/sandbox-engine` (`POSTEXT_SANDBOX_WORK` names another folder) and nothing of
it is committed. It is recorded again when a source of `postext`, of `postext-sandbox` or of the recorder changes. The
fonts of the guide and of the scores come from the network the first time and stay in `net/`. A preset has to give the
pages of the records that it ships, and a made book the same documents twice, or the recording fails.

A build is named `EDITION/CHAPTER/MODE`, with the chapter from 0 or `book` for one document of the whole book, and with
`~2` for a second build of the same name. What two modes ask alike is one build, with the name of the first:

| Mode | What it is |
| --- | --- |
| `paginate` | The pages in the background, chapter by chapter |
| `book` | The whole book of the Canvas and Folio |
| `unpaginated` | A chapter opened before the ones that come before it have pages |
| `pdf`, `epub` | The book under the condition of that output |
| `pdf-chapter` | One chapter as the PDF tab asks it |
| `html-paged`, `html-scroll` | The HTML viewer in a window of 1280 by 900: each chapter, and the whole book as one document |
| `cover-VERSION-SHEET` | The cover, jacket and endpapers of each printed version |

Not here: a browser, the exported files, and text measured by the canvas (`?measure=canvas`).

The host paints the words with vowel marks on the canvas of `@napi-rs/canvas`, because 1.x compares their pixels. A
browser draws other edges, and so can tell a few more or a few less of them.

## What is compared

The [2.0 review](../REVIEW.md#installed-sandbox-and-full-books)
preserves both reports, including the version change in each cache
record. It checks every edition against a digest and lists the first
level at which the text of each component agrees. The
[measurement supplement](../REVIEW.md#recorded-endpapers-after-the-measurement-correction)
checks the 26 recorded endpapers separately from the fresh designs
made by the cover builder.

The pages, with the rules of `../tree/compare.py` and `../random/run.py`, and then what those rules leave out: the
settings of the document, `blocks`, the three lists of warnings, what the paginator would keep, and the members that
`diff.py` names. The footnotes come last in `blocks` for the comparison: 1.x puts them there or after their page, as its
earlier passes were. Each build of a report (`out/NAME/EDITION.json`) has a verdict, the aspects that differ (`bad`) and each
field with its first case.

- `equal`, or `listed` when all its differences are in `known.json`.
- `fallback`: 1.x laid it out, for a reason of `known.json`.
- `refused`, `stopped`, `different`: they fail.

`known.json` only takes widths, heights and places of boxes and `iterationCount`, with their cause, in builds with the
same pages and the same lines. It takes no page, line, setting, warning or record. An entry that nothing needs fails
the run, so the list only gets shorter.

## Edits

`edits.mjs` edits the longest recorded chapter of each edition in the way that the editor does: letters, sentences,
paragraphs, a heading, a caption, the size of the text, another language, and other pages and chapters before it. After
each edit the chapter has to be the one that a new engine lays out. It also looks at a chapter laid out in the background
between two edits, at builds that others take the place of, and at an engine that stops. It prints the times of both
engines. An engine of today that stops lays the next build out again, and one that stops with its first document leaves
that document to 1.x.

## Where it stands

### Installed diagram APIs on 31 December 2026

The public `parseDiagram` and `renderDiagram` calls use the same Rust
readers and painters as the book. In a browser, await `initLineBreaker()`
once before synchronous queries. The Sandbox does this at startup.
A custom measure callback supplies widths for the requested runs. The
session still draws the picture and returns its editable items, line
widths, steps and diagnostics. Ordinary book composition skips item
capture. See [518](../DECISIONS.md#518-give-the-public-diagram-renderer-the-same-painters-as-a-book)
and [520](../DECISIONS.md#520-make-parsed-diagrams-available-without-a-second-set-of-readers).

Keep a 1.x build in a separate directory before building 2.x. Both
arguments below name directories containing `index.js`. Use a new output
directory for generated cases.

```sh
POSTEXT_DIST="$REFERENCE" node rust/migration/diagrams/cases.mjs "$CASES" 3
node rust/migration/diagrams/installed.mjs "$REFERENCE" "$CASES" packages/postext/dist
```

All 5,440 parser results matched, including 5,021 damaged inputs to
the Mermaid, PlantUML, DOT and D2 readers. Of 2,903 renderings, 2,897
matched in full. Five journey labels fit on a single line where rounding
in 1.x caused a wrap. One malformed flowchart reopens its own group.
The [comparison](../diagrams/installed.mjs) checks the remaining fields
in those six cases as well. The package check rejects both sets of
reference modules. In the same build environment, the main npm archive
went from 16,599,360 to 16,565,887 bytes after the two changes. The 67
recorded edition results were byte-identical across the reader switch.

### Index links and inline fonts on 31 December 2026

The corrected guide uses a symbol font for its three difficulty marks.
A fresh checkout recording of all twelve translations (input
`32618d128f1d94a3`) exercises that setting. Keep it separate from the
3,765-build comparison below. A family selected explicitly for inline
code or a chip owns that run. The body still has its symbol fallback.
In the same record, the printed page number in an index could be right
while its link went to the following page. A caption shared its source
block with the calling paragraph. In Spanish, the entry “CSS y
maquetación editorial” printed 7 and opened 8.

The [font](../DECISIONS.md#519-keep-the-explicit-font-of-a-code-run-or-chip-in-the-page-exchange)
and [destination](../DECISIONS.md#521-keep-a-paragraphs-index-marks-off-its-floating-illustrations)
changes brought all 287 affected links and their marks back to the
recorded pages. A separate figure link still goes to its illustration.
Of 1,048 builds, 356 matched, 585 had only listed differences and 107
still differed. Against the same input before those changes, 172 builds
regained an exact match and 543 regained a match apart from listed
fields. No build lost either status. Neither recording nor exception
list changed during this comparison.

### Following a generated list across a page-wide heading on 31 December 2026

[Decision 517](../DECISIONS.md#517-look-through-a-run-boundary-when-a-generated-list-separates-titles)
keeps the first row of an index at the same grid position when a heading
is added after the list. In the small test the first row returned from
79 to 91 points. Empty lists still let two headings meet. In the Spanish
guide, the paginated and scrolling HTML books both regained the recorded
lines, columns and positions. The paginated book still linked 24 marks to
the page of a float called by the paragraph.

On the same fixed input as the score check below, the two corrections
together moved another 23 builds out of the unclassified group relative
to the first score run, with no losses. Of 3,765 builds, 1,891 matched,
1,608 had only previously listed differences and 266 still differed.
The input predates the guide's new symbol faces. A separate replay of
the updated guide is needed to exercise a nonempty `symbolFont`.

### Fitting score labels on 31 December 2026

[Decision 516](../DECISIONS.md#516-measure-the-words-of-a-score-with-the-documents-own-fonts)
shares the SDK renderer with the worker and Word adapter. Against the
fixed 1.x recordings (stamp `6620b87d14c0a3f0`), all 77 comparisons
of the guide that differed in a score system now agree on those fields.
47 builds that had outstanding differences now match or differ only in
the listed fields. The 12 editions and `made-scores.en` account for
1,057 builds. The installed package produced 359 equal, 581 listed
and 117 different, all with the expected number of pages.

Three of the differences are new. The 1.x recorder reported
`italic 100px Times New Roman` as unmeasured for `made-scores.en`.
Its placeholder width of two half-em digits left the italic bar label
`11` at 15.303 px on the two HTML chapters and their book. The native
width includes the kern pair, giving 14.76 px. To check the advances
on macOS with HarfBuzz and the fonts already present:

```sh
hb-shape "/System/Library/Fonts/Supplemental/Times New Roman Italic.ttf" 11
hb-shape packages/postext-cli/fonts/EBGaramond-400i.ttf 11
```

The advances are (872 + 1024) / 2048 and (480 + 480) / 1000 em.
An independent 1.x control with the Times italic face registered
before the first build matched all nine comparisons (three equal,
six listed). The original recordings and `known.json` remain unchanged.
The comparison with the previous Rust build therefore still flags
the three differences. The regression test in `protocol/scores.rs`
also checks the pair without requiring a system font.

### Opening a stored chapter on 31 December 2026

The installed editor reads the language of an exercise while it plans
the first chapter, before sending a page to the worker. Before
[8bcda486f5](https://github.com/drnachio/postext/commit/8bcda486f5),
opening the Spanish guide in a new browser session could fail at that
point. The package id is known even before its code can answer. Start
the module alongside the UI translations, keep the existing loading
screen and mount the document provider only when language queries can
run. The source checkout still starts without fetching a module. A
failed download reaches the host error boundary and can be retried.

To exercise this path, use the installed build without an engine flag
and open `/es/sandbox#preset=postext-guide&lang=es&view=canvas&chapter=12&page=60`
in a new browser session. The guide opened with 114 pages. The two
systems of the score, exercise labels and comic were visible on the
60–61 spread. Both Content and Design were selectable. The PDF preview
made a 6,467,567-byte file with a PDF 1.7 header and an EOF marker.
Folio started on 60–61 and advanced to 62–63. The page requested the
layout module once. The existing PDF tab still uses the TypeScript
writer. In a separate fresh load the deep link restored page 60 and
searching for `Levels` in Design found the symbol font under Body text.

### Closing columns above wide boxes (30 December 2026, #2807)

With the change after `3ab01e5633`, all 67 installed-package edit checks passed.
Of 3,765 native builds, 1,882 matched exactly, 1,567 had only listed differences
and 316 had other differences. Two moved into the listed group and none regressed.
The same page count was found in 3,763 builds, lines in 3,673, appearance in 3,605,
tree in 3,463, warnings in 3,647, configuration in 3,765 and blocks in 3,731.

Both differences in page count are the same Spanish `senales` band (decision 509).
For `9/html-paged` the 134 flow lines occur in the same order on five pages
instead of six. In `book/html-paged` the 1,656 flow lines on 53 pages have just
three text changes from the 54-page reference. The contents correctly move the
three subsequent destinations from 46, 51 and 53 to 45, 50 and 52. The counts
of flow blocks (39 and 453) and floats (one and nine) are unchanged.

### Installed packages on 2026-12-30

The follow-up to `8a9ecf8ac6` passed 2,960 Sandbox tests with the installed engine. Running the
opt-in Word corpus separately (`WORD_CORPUS=1 pnpm exec vitest run scripts/word-corpus` in
`packages/postext-sandbox`) passed all 589 chapters. The 299 packaged API tests, 1,704 standalone
paragraph comparisons, 1,038 PDF tests with veraPDF (two skipped) and 1,459 tests in the six other
packages (36 EPUB skips) also passed. The PDF suite here still exercises the TypeScript PDF writer.

The chapter guides and the tests that used fixed Canvas widths now supply reproducible font files.
The two font generators are in the test fixtures, outside the package. The comics tests use real
lettering to check reflow, one-step undo and a concurrent edit of the same length (#2806).
The test of a side box checks that Rust keeps its six lines when the next section has no side column
(decision 373). A warning must point to the source even when the box needs a new page.

The same 67 editions passed the edit checks from a fresh tarball install. The 3,765 replays retained
every comparison below. In particular 3,461 trees still matched, after a trial that replaced hard
breaks in titles with spaces failed this check. The expanded source map now applies to titles with
resolved references. The 1.x recordings and the ledger of known differences were left intact.

The layout module was 20,158,719 bytes, 9,265,965 gzip and 7,109,728 Brotli. Its SHA-256 was
`6cdd5bb4ec6f6be8cf534862217481161dc698c6ae0e467451418012f38c7536`. The main npm tarball
was 13,467,557 bytes. The JSR dry run staged 18,248,499 bytes for the same package.

At `7a169c94a8` a fresh recording, tarball install and replay returned the same counts as `925c564b9d`
below, including all 67 worker edit checks. There were no gains or losses in the comparison. The ten builds,
the six sibling suites, the PDF suite with veraPDF and the 299 tests with the packaged module passed. The
Sandbox itself had 2,931 passes, 589 skips and the same 27 failures. Four added tests check citation credits.

The installed plain and styled paragraph APIs and the design CJK breaker now call the book engine. The
[paragraph measurements](../BENCHMARKS.md#native-standalone-paragraphs-30-december-2026-2444-2448)
describe the 1,704 isolated comparisons, the increase in per-call latency and the archive sizes. A separate
exploratory substitution of the packaged functions in 61 checkout test files still failed 238 of 991
assertions during development. Those files include mocked Canvas widths, JS call spies and additional layout
settings. They need separate verification with reproducible fonts and the distributed entry points.

At `925c564b9d` the npm tarballs installed outside the checkout took all 3,765 builds through Rust. The input
and the 1.x reference were the same recordings as in the earlier runs. Of those builds, 1,882 were equal, 1,565
differed only as listed in `known.json` and 318 had at least one other difference. The per-field counts overlap.
Page counts matched in 3,763 builds, lines in 3,671, appearance in 3,603, the tree in 3,461, warnings in 3,647 and
configuration in 3,765. The two page-count differences are still paged HTML of the Spanish *Señales* in
chapter 9 (zero based) and the whole book. Neither the controls nor the list of differences were updated.

All 67 installed editions also passed the worker edit checks, including restart, cancellation, a requested family
with no supplied file and the music example with its optional peer. See `package-check.mjs --all --edits --books`
above. The viewer, Folio, SCORM, citation, IDML, EPUB and PDF suites passed against the built engine, including
1,038 passing PDF tests and two skips with `VERAPDF=1`. The Sandbox suite still had 27 failures, 2,927 passes
and 589 skips. This checks integration with the existing writers. It does not certify their replacement by Rust
or complete visual equivalence.

The web module was 20,080,758 bytes (7,084,365 with Brotli). The compressed main npm archive was 13,505,772
bytes, including the module. The book compositor and dictionary files of 1.x were absent from the archive.
The standalone text measurement entry points still included TypeScript composition code at this revision.

### Earlier source comparison on 2026-12-30

The release-optimised layout module took 3,747 of 3,765 builds. Of these, 1,886 were equal, 1,603 differed only as
listed in `known.json` and 258 had at least one other difference. The comparison found the same page counts in
3,745 builds, the same lines in 3,650, the same appearance in 3,583 and the same warnings in 3,638. All 30 public
and 12 guide editions ran in Rust. Both page count differences were paged HTML of the Spanish *Señales*, chapter 9
(zero based) and the whole book. The two builds are related. Compared with the earlier development module, 10
builds improved and 14 lost a match, all losses in the guide's whole-book HTML. These results are an investigation
baseline. They do not waive a difference or authorise a release.

The two synthetic editions for a story carried across chapters and a font without a file accounted for nine
fallbacks each. The edit test took 65 of 67 editions through edits, background work, cancellation and restart,
with zero failures and the same two explicit skips. It loads a newly requested face from the edition when an edit
changes language. Use `--require-native` to fail on a skipped edition as well. A fallback is permitted only for
comparison in a checkout. An installed 2.x package cannot run the reference engine.

### Browser checks in the checkout

The same local Sandbox was opened twice with `?engine=typescript` and `?engine=native`, HarfBuzz measurement,
and a 1,600 × 960 window. The host set `NEXT_PUBLIC_SESSION_WASM_URL` to the URL of the layout module. Only
the native tab requested it. The build script sets the toolchain library search path on macOS, where rust-lld
can otherwise fail to load libLLVM. Direct cargo builds there can use
`export DYLD_FALLBACK_LIBRARY_PATH="$(rustc --print sysroot)/lib:${DYLD_FALLBACK_LIBRARY_PATH:-}"` from `rust/`.
These checks predate the final change to the individual note boxes. The viewer, UI and 1.x writers here are
TypeScript. The native worker supplies composed pages where the mode needs them.

| Mode | Observed with both engines | Remaining checks or differences |
| --- | --- | --- |
| Canvas | *Señales* had 56 pages. Its contents chapter matched in Design and Content, after a text edit and after undo. The Spanish guide had 114 pages. Double-page navigation and print proof worked. | Whole-book opening pixels differed in *Señales*. Two of three guide canvases matched in the sample. |
| Folio | The contents chapter matched. Turning a spread went from pages 2–3 to 4–5. The 2D surfaces matched and the WebGL canvas was visible. | No automated WebGL pixel comparison. |
| PDF | Chapter and book previews loaded complete PDF files with the 1.x writer. | File sizes differed. See the [subsequent Rust worker checks](#pdf-publication-in-the-layout-worker). |
| HTML | Paged and scrolling chapter text matched. Scrolling books had 15 sections. | Whole-book text differed. Paged *Señales* had 57 and 58 pages at this window size. The interactive preview still uses TypeScript. See the [subsequent Books downloads](#html-publication-in-the-layout-worker). |
| EPUB 3 | Fixed and reflowable books opened and advanced. The reflowable book had 15 documents. | Both used TypeScript in this checkout comparison. The [installed worker](#epub-publication-in-the-layout-worker) now writes both in Rust. |
| SCORM | Both 1.2 and 2004 built fixed and fluid packages with 14 SCOs. The download controls worked. | This checkout comparison used the TypeScript packager. See the [subsequent worker and LMS tests](#scorm-publication-in-the-layout-worker). |
| JATS | Article and book (BITS) XML and reading views showed matching text and the same metadata warnings. | In this earlier source check the writer ran in TypeScript. The installed package now writes both records in Rust. Checks, ZIP assembly and Crossref for edited records still run in TypeScript. |
| Comics | The Japanese *Pepper & Carrot* book had eight pages. Two chapter canvases matched after navigation. | Opening pixels differed for the book. Panel interaction still needs a check. |
| Composed pages | The illustrated timeline showed two pages and 15 findings. Both editor modes worked. | Pixel comparisons differed. |
| Diagrams | The process manual had six pages and navigation worked. | Pixel comparisons differed. Both runs reported nine unknown resources. |
| Versions | Student, teacher, default and custom-audience canvases matched after a clean load. The all-versions review showed three pages each and two contrast findings. | Review pixels differed. Changing projects without a reload needs a cache check. |

These observations cover the named controls and samples only. They are separate from the 1,280 × 900 recorded builds,
and do not certify every export or every combination of controls.

### Browser with the distribution build on 30 December

The same Next.js Sandbox also ran with a native `postext` build, with no
engine option in the URL or environment. This passes through the distributed
worker entry point, including its module loader. At that revision the UI
and several writers still ran in JavaScript. See the [current paths](#installed-modes-in-200)
for the later writer changes. These were interaction checks with the
packaged engine, separate from the two-engine comparisons above.

- *Señales* opened on Canvas with 56 pages. Editing the contents heading and
  undoing it restored its Markdown. Folio advanced from 2–3 to 4–5.
- The book PDF started with `%PDF-1.7` and had a closing `%%EOF`. HTML opened
  as 57 fixed pages and 15 scrolling sections. Fixed and reflowable EPUBs
  opened, the latter with 15 documents. SCORM 1.2 and 2004 fluid and 2004
  fixed builds offered downloads with 14 SCOs. JATS showed XML and reading
  views for a chapter and the BITS book.
- Japanese *Pepper & Carrot* opened with eight pages. Moving a gutter with
  the keyboard changed 43.6 to 44.6 percent in Markdown. Undo restored it.
  The timeline switched between Design and Content on pages 48–49.
  Navigation advanced from page 1 to 2 of the six-page diagram manual.
  Student, teacher and custom audiences loaded, as did the three-version review.
- A session switching between books made one network request for the layout
  WASM. Chromium had refused synchronous instantiation on the main thread.
  The loader now compiles and instantiates asynchronously and passes the
  compiled module to the worker. A worker checks its build identity.
- The installed package exposed a missing `childIds` relation when selecting
  blocks. With [the fix](../DECISIONS.md#486-resolve-the-child-ids-of-a-frame-after-assigning-the-final-block-ids),
  the Sandbox page-selection and continuation suites passed all 30 cases,
  including the facing copy. A later full Sandbox run passed all 3,601 tests.
