# Reviewing the 2.0 layout against 1.x

The rule for [#2451](https://github.com/drnachio/postext/issues/2451)
is [decision 433](DECISIONS.md#433-the-criterion-for-differences-with-1x).
Preserve the behaviour unless the change fixes a fault. Keep the 1.x
inputs and results. A different segmentation of a run can be harmless
for painting and still matter for cursor positions. A matching page
count can hide missing words.

## Published chapters

At `a0390edbce`, the [original comparison](tree/public.py) of the 630
chapters gave 570 equal, 31 `sameLook` and 29 different. The preceding
run gave 568, 32 and 30. The two primary workbooks now agree, down to
the source positions of the words below a search grid (#2834). No
chapter lost an equal result.

Five inputs needed the same supplementary fonts on **both** sides.
The [second run](tree/review.py) reuses the actual inputs of the first,
including prepared music, in a fresh directory. It checks all 28
[font identities and settings](tree/review-faces.json). The Spanish
`accessible-tagged-pdf`, `boxes-split-float-pin` and `print-ready-pdf`
then agree. The two `variable-font-axes` editions keep the same line
breaks with advances within 0.121 px. The second count is **573 equal,
33 sameLook, 24 different**. Keep the first count as well.

`equal` uses the existing [tree rules](tree/compare.py). The
[additional check](random/run.py) for `sameLook` requires the same
compared line text and page, with x, y and width each less than 0.6
CSS px apart and no remaining difference classified as painted. Neither
label guarantees identical pixels. The [report](results/validators/chapter-review.json)
records both verdicts and a digest of the ordered comparison findings
for each of the 60 original exceptions. The finding strings have the
comparator's 80-character limit. The report also checks the complete
set of input digests and raw page text independently of those strings.

### Literal text and reading order

The raw pass examines **all 3,046 pages**, including running text, floats,
tables and composed frames. In the 60 chapters above it covers 313 pages
and 8,352 lines. Exactly two of those chapters change any line strings.
Both editions of `thai-declaration-word-breaks` move ก from the end of
line 21 to the start of line 22 on page 7. The word กระทำ stays whole
(#2747). The concatenated characters on each page agree.

The other chapters also have to pass the raw check. The original has
89,084 line entries and Rust 89,043. The report records the following
details even where the existing tree rules return `equal`.

- In 41 running heads, 1.x stores an extra empty line. The pass requires
  a completely empty running text and unchanged remaining lines. A space
  or an empty line in the body fails that check.
- On page four of `activity-book-growing-boxes` in English, French and
  Spanish, the two overlay texts occur in a different storage order.
  The authored label stays near y = 777.36 px and the decorative
  continuation stays below it near y = 1,466.97 px. Only the latter is
  marked as an artifact. Its position in the painting list changes.
- On page two of `living-newspaper-video-loops`, the English title wraps
  before “know”. The author string and source span include the regular
  space. The native first line omits the unpainted trailing space.
  The check requires the full source string and both lines.

The report pins the two raw sequences by digest for each of the 47
affected pages. A change to a page, a different line break, a missing
case or a different supplementary input fails `check --against`.
There is no command to refresh the checked-in report.

### Changes since the first review

With the 1 January build (`1138d09e8a`), the same 630 inputs now give
**570 equal, 30 sameLook and 30 different**. With the supplementary
faces on both sides the counts are **570, 35 and 25**. All 630 chapters
keep the lines, page breaks and text of the previous native run.
The [supplement](results/validators/chapter-changes.json) retains the
original report digest, the new verdicts, a digest of the updated
report and a second digest covering the complete changed trees.

The [transition check](tree/review_changes.py) compared each field
with the preceding native trees. Nine original inputs changed. A
separate replay of the five chapters with paired fonts changed only
a font property.

- In both editions of `clinical-paper-line-edges` and
  `colour-coded-study-highlights`, and the Spanish edition of
  `prose-without-stacks`, six right and four left edges stop adding
  padding where a highlight continues on the next line. All ten
  ends already had square corners. In the Spanish paper, the highlight
  on `CP+` and `=` loses 1.5833 px on each side of the wrap. This
  accounts for the one change from `sameLook` to `different` in the
  original run. See decision 577.
- Each edition of `haiku-and-tanka` assigns distinct identifiers to
  nine more readings within verse. The base text and readings are
  identical. Fourteen lines in each Thai edition group adjacent
  segments differently. The spans between spaces and their advances
  agree within 0.00000001 px. See decision 564.
- With all 28 supplementary faces, the new `opticalFonts` property
  identifies the registered Roboto Flex families for painters receiving
  a page at a resolution other than 96 dpi. The two variable-axis
  chapters list five names. The remaining three list one, unused in
  their text. The property alone moves those three paired comparisons
  from `equal` to `sameLook`. See decision 574.

On 2 January, [the next comparison](tree/review_runs.py) checked every
field against the 1 January recording. Four of the 630 trees changed.
The [record](results/validators/chapter-runs.json) links the two
reviews. No chapter changed verdict, text, line break, page break or
finding count. All five trees with matched faces stayed identical.

- In each language of `course-notes-accessible-maths` the 57 inline,
  seven display and four caption formulas now set `color="#1d2130"`
  on the SVG element. Removing that one attribute reproduces the
  preceding drawings byte for byte. See [the formula checks](FORMULAS.md).
- In each language of `korean-essay-word-breaks` four lines regroup
  runs next to parentheses. Their words retain their full advances
  within 0.00000001 px. Justification ratios differ by less than
  0.000000000001. The HarfBuzz check also covers the marks in
  `맞춤법」(1988)도` and `‘헌법(憲法)은’`. See decision 606.

### Findings by recipe

The table groups both editions when a cause is shared. The JSON names
each edition and retains its separate result. Numbers refer to
[decisions](DECISIONS.md) and links to the associated regression.

| Recipe or group | What changed and why |
| --- | --- |
| `korean-essay-word-breaks` | Both editions explicitly set `ko`. Noto Serif KR gives the two quoted syllables 1.5 px more each in Korean. The original widths are those for the UI languages. [#2835](https://github.com/drnachio/postext/issues/2835) |
| `clinical-paper-line-edges` | At 16.25 px IBM Plex Sans, the ellipsis and the next word must be shaped together. The original loses 0.08125 px in English and adds 0.4875 px in Spanish. The boundary of the citation and the adjacent full stop also changes segment counts. [#2836](https://github.com/drnachio/postext/issues/2836) |
| `chinese-exercise-book` | The second exercise keeps a common number width through the answer lines. 1.x moves the first number by its 1.903125 px width difference with the second. [#2833](https://github.com/drnachio/postext/issues/2833) |
| `children-textbook-pages` (ar, ja, zh) | Position labels from the measured face and the local frame. Includes a Chinese empty spacer whose original bounds exceeded the frame. The large width change belongs to that empty line. Decisions 409, 479. |
| `amendment-redline`, `colour-coded-study-highlights`, `prose-without-stacks` | Highlight and rule edges follow the marked passage. 1.x counts a discretionary hyphen inconsistently. Decision 409. |
| `handwriting-workbook` | 1.x measures bold Arabic text and paints it in regular. Rust measures what it draws. Decision 456. |
| `kanbun-kundoku`, `zhuyin-vertical-reader` | The header loses a redundant clip flag. No letter crosses the bounds. Decision 408. |
| `songbook-melody-words-chords` | In Spanish the heading stays with the music. 1.x leaves the heading at the foot of the column. [#2766](https://github.com/drnachio/postext/issues/2766) |
| `tahqiq-critical-edition` | Reserve the space of the Latin parentheses that are actually painted around a number in design text. Decision 470. |
| `balloon-kinds`, `comic-epub-guided-view`, `comic-page-splitters`, `tebeo-album-page` | The Japanese runs name the fallback face for missing characters, for example 割 from Klee One in a Dela Gothic One run. Same line text and placement. Decision 409. |
| `thesis-abbreviations-and-glossary`, `ai-preprint-prompt-exemplars` | Adjacent pieces of the same style join across an em dash or em space. The complete lines, positions and total advances are unchanged. The exchange tree records the measured boundaries. Decision 499. |
| `arabic-novel-right-bound`, `arabic-research-article`, `bulaq-framed-page`, `shared-design-per-language` | Ink extents and notices track actual Arabic marks. 1.x also warns when only the containing words can meet. Decisions 409, 413. |
| `die-cut-window-cover`, `puzzle-page-upside-down-answers` | Account for the closing cut in available column height. 1.x drops it. Decision 456. |
| `haiku-and-tanka` | Only readings that belong to the same word determine `jukugo`. 1.x counted readings on other verse lines. Decision 409. |
| `markdown-from-other-tools`, `nights-ordinal-headings` | The directional mark after a percent sign and a left-to-right address have different segment boundaries. Literal text and line placement agree. Decisions 409, 456. |
| `proof-sheet-diagnostics` | A paragraph after a fence points to its own start. The earlier offset included the fence line. Decision 456. |
| `proper-name-marks`, `vertical-notes-and-sidenotes` | Side marks are centred using the actual face instead of a fixed 0.38 em. Decision 456. |
| `self-checking-course-module` | Anchors now target the requested exercise. 1.x linked to the following one. Decision 409. |
| `stepped-verse-lesenka` (en, es, ru) | Distinguish the character styles of different passages. 1.x reused the identifier. Decision 409. |

### Repeat the check

Use an isolated checkout with the workspace dependencies, the tested
1.x native add-on in `POSTEXT_NATIVE_PATH`, Bun, Node, HarfBuzz with
`hb-shape` and Python 3.10 or later. The reference build replaces the
local `dist` and is ineligible for packaging. For a release, rebuild the
[distribution](STATUS.md) in a clean checkout.

Set `WORK` to an empty working directory and `POSTEXT_NAMED_FONTS` to
a local font directory. The regular reference faces can be prepared
with `composed/prepare-named.mjs`. For the five matched chapters, provide
the cache files from the manifest above. For Commit Mono, set `MONO`
to a directory with `400-normal.ttf` and `700-normal.ttf`, or the two
corresponding WOFF2 files from the pinned URLs. In the latter case the
script uses fontTools with Brotli support and checks both digests. It
does not fetch any supplementary fonts.

```sh
pnpm --filter postext run build:reference
export POSTEXT_ENGINE=native POSTEXT_LETTER_DIST="$PWD/packages/postext/dist"
node rust/migration/composed/prepare-named.mjs "$POSTEXT_NAMED_FONTS"
python3 -B rust/migration/tree/public.py faces
(cd rust && cargo build --locked --release -p postext-engine --features csl --example document_tree)
exe="$PWD/rust/target/release/examples/document_tree"
python3 -B rust/migration/tree/public.py run "$WORK/original" "$exe"
python3 -B rust/migration/tree/review.py match "$WORK/original" "$WORK/matched" "$exe" \
  "$HOME/.cache/postext/fonts" --commit-mono "$MONO"
python3 -B rust/migration/tree/review.py shape "$WORK/original"
python3 -B rust/migration/tree/review_runs.py "$WORK/original" "$WORK/matched" \
  --against rust/migration/results/validators/chapter-runs.json
(cd rust/migration/tree && python3 -B -m unittest test_review test_review_changes test_review_runs test_public)
```

To inspect every field that changed on 2 January, add
`--before OLD_WORK OLD_MATCH` to `review_runs.py` with the 1 January
recordings (`1138d09e8a`) and their matched controls. Use
`review_changes.py` with those directories, `chapter-changes.json`
and `--before` pointing to the original `3115caf579` recordings for
the preceding transition. The earlier `review.py check` verifies that
first recording against `results/validators/chapter-review.json`.

The `shape` command checks the two original chapter trees for each
of #2835 and #2836 and calls HarfBuzz on their pinned font files.
It compares the separate and joint advances and the original and
native source starts. The review used HarfBuzz 15.0.0.

## Installed Sandbox and full books

The candidate at `a0390edbce` ran all 3,765 recorded builds in the
[67 editions](sandbox/README.md#what-is-recorded). All used Rust for layout.
The original comparison against 1.x reports **1,192 equal, 553 listed
and 2,020 different**. Keep those results. A versioned pagination
record now says `2.0.0/4` instead of `1.149.1/4`. A 1.x cache should
not be reused for 2.0.

A separate [review](sandbox/review.py) checks this precise transition.
There are 1,846 version changes. Nine records already differed in a
second field. The version alone accounts for the other 1,837 new
failures. Compare the entire decompressed output with the earlier
native package at `64057124a8`. All 1,919 builds without such a record
are byte-identical. So are the 1,846 after changing just that field,
including all configuration rows. The comparison preserves titles, manuscripts, warnings and all other version strings. This establishes that the version
bump introduced no layout change in this set.

For the comparison **with 1.x** apart from that field, 1,884 are equal
under the existing tree rules, 1,591 have listed differences and 290
have other differences. 245 of the 290 are in published editions and 45
in purpose-built controls. The 1,591 include 1,564 comparisons of pass
counts alone and 27 that also involve a guide's design coordinates.
The [original list](sandbox/known.json) is unchanged.

### Text and positions in the 290 builds

The [per-edition record](results/validators/sandbox-review.json) stores
the key of each build and three classifications, in order. Extract the
ordered line texts from columns and composed frames, then floats and
notes, then headers, footers, openers and design overlays. Compare line
and page boundaries before concatenating any text. Record the first
test that matches. Only the first row is literal agreement.

| First match | Body | Objects and notes | Running text and designs |
| --- | ---: | ---: | ---: |
| Lines on their pages | 246 | 274 | 272 |
| Join lines within each page | 1 | 3 | 16 |
| Join across page boundaries | 5 | 2 | 2 |
| Compare NFC text without whitespace | 12 | 0 | 0 |
| Also remove possible line-end hyphens and zero-width breaks | 7 | 0 | 0 |
| Character counts agree in another order | 0 | 7 | 0 |
| Other changes to strings | 19 | 4 | 0 |

These are diagnostics. Joining lines can hide a changed word boundary.
Removing a hyphen can lose an authored character. Character counts can
conceal a change of meaning. None of these operations affects the
verdict. The review also checks the hashes of the complete original
trees, the candidate, the comparison reports and the list of expected
differences. Pixel and assistive-technology checks are separate.

- Twelve final chapters of the three citation examples lose the
  second copy of the bibliography. The heading and all three entries
  remain. Thirteen additional builds carry the number of citation
  footnotes, including five pagination records. See decision 526
  and the [frozen and live requests](sandbox/README.md#pdf-publication-in-the-layout-worker).
- The chapter and book HTML examples of the answer key gain the
  missing solutions. In both languages of *Bioquímica*, the chapter
  and book HTML pages put the octet rule in the body instead of the
  floating layer. All four body changes have corresponding object
  changes. Counting both layers retains the text.
- The two page-count differences come from one column break in
  *Señales*, chapter 9 with zero-based numbering. 134 lines fit on
  five pages instead of six. The last two lines and the wide box use
  422.4 px of an 852 px area. The book has 53 pages instead of 54.
  Its three changed references move from 46, 51 and 53 to 45, 50 and
  52. This accounts for the last body text change. See
  [decision 509](DECISIONS.md#509-preserve-the-cut-above-a-spanning-box-during-final-column-balancing).
- The seven changes of object order are in the English and Spanish
  biochemistry editions and the English physics book. All 1,037
  objects have the same identities, page and box within 0.01 px.
  Of 282 pairs whose array order reversed, one pair of boxes intersects.
  In the scrolling physics book the note beginning with the
  `28vectorscalar` link has three trailing empty lines of zero width.
  Its printed line ends at y = 198725.49, above the diagram starting
  at y = 198762.34. Use the native reading order for logical traversal.
  The two arrays have different storage order.
- In the Spanish physics book, the dogs illustration is placed in the
  first free side column on the page of the reference. The two chapter
  records follow it from index 39 to 38. The two jump records in the
  synthetic transfer test include a native continuation, a new key and
  a final-bit difference in the list indent. These and the five counts
  above account for all nine earlier record differences.

Four further comparisons flag line boxes in the traditional Chinese
*Hongloumeng* while the tree verdict is equal. The line check counts
the width of a resource reservation. The tree compares the actual
rotated figure. The 1.x box covers the band and Rust reports the
centered figure, 84 percent of that band. Check each of 24 figures in
the chapter's three modes and in the paged book. The local image
rectangle, rotation, origin and center agree in every case
([decision 052](DECISIONS.md#052--resolve-the-resource-frame-before-breaking-its-text)).

### Remaining report fields

The raw comparison flags 94 builds for line geometry or text, 164 for
appearance, 303 for the tree, 40 for the block list and 118 for
warnings. These sets overlap. Settings agree in every build.
The Russian guide's chapter 12 paged HTML reaches convergence where
the old pass cap expired. The counts and guide coordinates remain
visible even where the differences are listed.

- Arabic mark warnings use the ink of the positioned glyphs. The
  recorded canvas used whole words and reflected positions. See
  [the chapter checks](#findings-by-recipe) and decisions 409 and 413.
- 24 builds report both the fallback character and its location.
  The recording predates the new symbol faces. Check
  [the current editions](CONFORMANCE.md#printed-symbols-in-six-public-editions-2818)
  separately. A difference in warnings in a frozen request does not
  establish missing glyphs in a new book.
- The missing-file control has no Arial file. The native run never
  delegates measurement to a canvas. Two Arabic guide builds report
  synthesized italic. Loose CJK lines and ragged exercise lines retain
  their own notices and source ranges.
- A different break can move or split a paragraph in the block list.
  Consult the retained first difference before accepting a new report.
  Review the [index links](sandbox/README.md#index-links-and-inline-fonts-on-31-december-2026)
  and [score controls](sandbox/README.md#fitting-score-labels-on-31-december-2026)
  with the pinned fonts. A match after supplying a missing face leaves
  the original comparison intact.

### Recorded endpapers after the measurement correction

Decision 556 changed diagnostic distances on 26 of these 3,765
requests. The source of a recorded endpaper already contains the
cover lettering chosen by the old builder. The result on that exact
input makes the overprint on the original sheet easier to detect.
The [new sheet checks](sandbox/README.md#cover-sheets-in-the-layout-worker)
exercise the builder as well. They show how decision 558 removes the
unintended lettering from the two live endpapers of each edition.

The [supplement](results/validators/sandbox-frames.json) records the
new report separately. In the 12 editions of *Pepper & Carrot* and
Arabic *One Thousand and One Nights*, the retained 2.0 runs before
and after `3115caf579` agree on drawing, text, provenance and
configuration. The [stream check](sandbox/review_frames.py) isolates
the generated frame key, horizontal excess, overlap areas and distances
of suggested moves. On each Arabic sheet three additional pairs occur
in both the notices and the composition log. The title overlaps the
spine title by 5.8 mm², and the volume line overlaps the blurb by
285.3 mm² and the imprint by 61.3 mm². All other rows of those streams
and all 54 other editions match the preceding 2.0 run byte for byte.

Against 1.x the raw counts are now **1,170 equal, 553 listed and
2,042 different**. Separating the version field gives **1,862 equal,
1,591 listed and 312 different**. Four of the 26 requests already
differed. All 22 additions have literal line text on the same pages
in every category. The earlier analysis of the other 290 stands.

### Kept boxes, figures and literal code

The [next check](sandbox/review_examples.py) follows decisions 561–563
(#2758, #2751 and #2743). It verifies the complete report digest and
re-reads the affected books directly. The [evidence](results/validators/sandbox-examples.json)
uses zero-based page indices, as in the document tree. Comparing the
preceding native streams with these found 81 changed builds in 16
editions. All other builds matched byte for byte.

- Five *Bioquímica* builds now report the excess of a kept box.
  No text or geometry changed. The Spanish print layout exceeds the
  column by 5.997 px on page 11. The two paged HTML boxes in each
  language exceed the available 852 px by 684.775 and 54.293 px.
  Each warning has to point to a matching source interval on the page
  and agree with the actual depth of that box.
- Eight *OpenStax* builds move one or more side figures onto the page
  of the reference in a divided box. These are Rosetta (1.9), Galileo
  (2.2), the heron (2.22), the jogger (2.25) and the dogs (2.27).
  Check the full resource id, reference number, citing paragraph and
  absence of overlapping floats on the new page. The two dog pictures
  are different resources. The following solar picture moves up within
  its original page. Four entries in each of the two pagination modes
  change index and number by one page to follow the figures. Page counts
  and line text by page are unchanged.
- In the 12 translations of the guide, the last example in the syntax
  table now shows three backticks followed by `abc` in one code run.
  The source uses four delimiters in Simplified Chinese and one in the
  other translations. The earlier reading loses two ticks or moves them
  to opposite sides of the word. Check all 68 occurrences, including
  tables continued on a second page. The changed fields are the content,
  runs and width of that one line. The `code` category accepts that exact
  line change only. It remains a difference in the original comparison.

The raw comparison now has **1,161 equal, 535 listed and 2,069 different**.
Separating the version gives **1,853 equal, 1,549 listed and 363 different**.
The 51 additional differences comprise four of the figure builds and
47 of the guide builds. The other affected builds already differed.
All 51 additions preserve body and running text literally on each page.
The comparison retains the engine version even when more than 40 other
fields differ more often. This prevents a truncated report from being
mistaken for a missing cache label.

### Column balance, note separators and title boxes

Compare the retained build of [the preceding review](results/validators/sandbox-examples.json)
with the candidate in [the balance supplement](results/validators/sandbox-balance.json).
The same 67 recordings give 3,765 builds. Of these 3,735 have unchanged
native rows. The other 30 have the same number of pages, the same body
lines in order and identical text of objects and running material on
each page. Four of them move lines between pages.

- In 17 *Señales* builds the new space above a separator puts 28 rules
  back in their columns. The print rule previously began 17.58 px above
  the column, the HTML rule 8.44 px above. The two neighbouring columns
  keep the rule in place as one more line of the note fits there. The
  check includes the earlier body in a mixed column, every note id, the
  full rule thickness and the foot of the last block. Sixteen HTML columns
  gain one 26.4 px baseline interval in balancing.
- In ten guide builds a list, formula or callout gives back an unused
  allowance. The German HTML chapter and book move four lines of items
  50 and 51 to the preceding page. In the two French pagination builds
  the last five lines of paragraph 40 move to the preceding page and the
  paragraph stays whole. The old first column on the following page was
  65 px too deep. Arabic, Russian and Simplified Chinese change positions
  within a page. All blocks in the 24 changed guide columns now fit the
  column depth.
- The other three builds are *Kokoro*. Ten false clipping warnings for
  the cover and title page disappear across those builds, with identical
  geometry and text. The old recording must **still** report the two
  clipped elements in its contents template. The live preset gives the
  leader and folio separate room (decision 572). Only page 9 of 344
  changed in the live preset check.

The raw comparison with 1.x now has **1,160 equal, 525 listed and 2,080
different**. Separating the version gives **1,851 equal, 1,529 listed
and 385 different**. The 22 additional differences comprise 15 note
builds, five guide builds and two *Kokoro* builds. The earlier checks
on code, figures and boxes still apply. The supplementary audit does
not change any 1.x input or verdict.

### Continued highlights in the guide

[Decision 577](DECISIONS.md#577-preserve-spacing-in-quotations-and-cap-only-the-ends-of-a-highlight-2744)
leaves the continued end of a highlight square and removes the padding
there. A page break or a changed word would require a separate review.
The [supplement](results/validators/sandbox-highlights.json) checks
20 recordings of the guide in seven languages. Chapter 8 is the sole
source of the changes, including in the full-book HTML views.

There are 24 changed ends, twelve on each side. In the print recordings
the radius falls from 5.9375 to zero and the width decreases by 4.75.
The HTML recordings use 2.85 and 2.28 respectively. At a left continuation
the start moves from minus the padding to zero. At a right continuation
the start stays fixed. All other fields, including every character, line
break, page position and colour, are unchanged.

The direct comparison with 1.x is **1,161 equal, 526 listed and 2,078
different**. Excluding only the version field gives **1,852 equal, 1,526
listed and 387 different**. The earlier reports retain their original
verdicts. The new comparison checks the original stream digests and
rejects any other change in the affected records.

### Japanese index widths

[Decision 589](DECISIONS.md#589-give-each-visible-fragment-its-own-advance-28492852)
changes the reported width of three lines in the 67 installed editions.
The [recordings](results/validators/sandbox-advances.json) are chapter 18
of the Japanese guide in print and paged HTML, plus the same entry in
the paged HTML book. The six segments in *Knuth–Plass法, 29* and
*Knuth–Plass法, 21* already occupied 335.9917 px in print and 161.276 px
in HTML. The old boxes reported 318.205 and 152.7384 px. Adding the
original advances in order predicts each new width exactly. Every
other field, including the glyph positions and the printed references,
is unchanged. The other 66 recording streams are byte-identical.

Of 3,765 comparisons against 1.x, **1,161 are equal, 527 listed and
2,077 different**. Ignoring just the version gives **1,853 equal, 1,527
listed and 385 different**. Two recordings move out of the last group.
The [standalone paragraph review](PARAGRAPHS.md) covers the public API.

### Letters in formula drawings

The [next comparison](results/validators/sandbox-formula-ink.json)
keeps every preceding 1.x verdict. Four of the 67 editions have different
SVG bytes in the tree. Chapter 2 of the English physics book, chapter 3
of its Spanish edition and chapter 6 of the German and Greek guides each
have six affected recordings. The remaining 63 streams are identical.

The [check](sandbox/review_formula_ink.py) reads each old drawing's
positioned letters. The SVG had dropped them. The 42 inline and 24
display drawings now paint 126 characters, including the π in an area
calculation. Every character, origin, font size, fill and position among
the paths agrees with the previous tree. Removing the inserted text
elements restores the preceding SVG bytes exactly. The comparison rejects
any other field change in the 24 recordings. See the [standalone
conversion and browser checks](FORMULAS.md) for the public entry.

### Note areas and QR codes

The [next comparison](results/validators/sandbox-notes.json) checks
all 3,765 recorded builds against the previous formula check. It
finds 20 changes in four editions. The comparison with 1.149.1 gives
1,158 equal, 527 listed and 2,080 different. Excluding just the cache
version gives **1,850 equal, 1,525 listed and 390 different**. The
number of body text differences beyond line breaks, page breaks,
spaces and hyphens stays at 19. The older reports and the 1.x
recordings are unchanged.

- In five scrolling HTML builds of *Física*, the bounds of six note
  areas now include all the notes they name (decision 601). Check the
  old and new top of each box, the same bottom, both side edges and
  identical values for the notes, rules, floats and all other page
  content. The counts include the same chapter in its book.
- In 15 builds of *Señales*, 18 of 65 QR codes previously extended past
  their note fragment. All 65 now fit. The [comparison](sandbox/review_notes.py)
  checks the link and matrix of each symbol, all 325 note lines and
  their source offsets, and the column and separator on each of the
  22 changed pages. Joining the rows alongside the symbol can move a
  whole note to the next page (decision 598). The body blocks and
  their positions are identical. In two English builds of chapter 8
  only the column depth and available height change, by 55 px.

### Line breaks in the Japanese and Chinese guides

The [next comparison](results/validators/sandbox-guide-lines.json)
keeps the previous report and every 1.x recording. Across the 3,765
builds there are 1,158 equal, 530 listed and 2,077 different results.
Excluding only the cache version gives **1,850 equal, 1,528 listed
and 387 different**. The same 19 body text differences still need
the explanations above. Three more builds match the listed cases.

Five paged HTML builds in two editions changed after the corrections
to mixed words and line fitting. Each of three paragraphs occurs in a
chapter and its book. The [check](sandbox/review_guides.py) finds the
paragraph in the 1.x recording and verifies line text, source ranges,
tracking, boxes, baselines and all content warnings. It allows distinct
segment records, IDs, internal content indices and the two earlier
Japanese balancing labels. All six `cjkLooseLine` warnings disappear.

- In Japanese chapter 11 the six lines on types of speech balloon
  fit in five. Tracking of 0.37 px is no longer needed. Four other
  blocks, including the diagram, move down exactly 32 px.
- In the Japanese glossary, the five lines for IDML still have the
  same breaks. The tracking is 0.185 px, up from 0.0925 px.
- In Chinese chapter 9 the five lines on running headers fit in
  four. The former tracking of 0.19 px is gone. Three list items
  and their bullets move up 32 px, leaving an extra line of space.

### Reproduce the full-book review

Use the original recording and a clean installation as described in
[the Sandbox instructions](sandbox/README.md). Keep the results even
when the strict 1.x comparison returns differences. A missing,
refused or stopped build fails the review. The optional `--before`
checks the earlier 2.0 build against the last native run before
the version change. For the current candidate use the full report
digest in the supplement. It includes every per-edition stream digest.
The normal verification requires only the 1.x inputs and the candidate.

```sh
python3 -B rust/migration/sandbox/test_review_books.py
node rust/migration/sandbox/run.mjs --installed "$INSTALL" --keep --jobs 2 \
  --replay --out candidate
python3 -B rust/migration/sandbox/review.py "$POSTEXT_SANDBOX_WORK" candidate >review.json
python3 -B rust/migration/sandbox/review_guides.py "$POSTEXT_SANDBOX_WORK" candidate review.json \
  --against rust/migration/results/validators/sandbox-guide-lines.json
```

To inspect the individual changes, retain the six preceding native
recordings as `examples`, `balance`, `highlights`, `advances`, `formulas` and `notes` with their respective
`review.py` reports. Check the 30 changes in column and note layout,
the 20 changed recordings of highlight ends, the three index lines and
the missing characters in equation drawings, the 20 note changes
and the five guide builds.

```sh
python3 -B rust/migration/sandbox/review_balance.py "$POSTEXT_SANDBOX_WORK" balance balance.json \
  --before examples examples.json --against rust/migration/results/validators/sandbox-balance.json
python3 -B rust/migration/sandbox/review_highlights.py "$POSTEXT_SANDBOX_WORK" highlights highlights.json \
  --before balance balance.json --against rust/migration/results/validators/sandbox-highlights.json
python3 -B rust/migration/sandbox/review_advances.py "$POSTEXT_SANDBOX_WORK" advances advances.json \
  --before highlights highlights.json --against rust/migration/results/validators/sandbox-advances.json
python3 -B rust/migration/sandbox/review_formula_ink.py "$POSTEXT_SANDBOX_WORK" formulas formulas.json \
  --before advances advances.json --against rust/migration/results/validators/sandbox-formula-ink.json
python3 -B rust/migration/sandbox/review_notes.py "$POSTEXT_SANDBOX_WORK" notes notes.json \
  --before formulas formulas.json --against rust/migration/results/validators/sandbox-notes.json
python3 -B rust/migration/sandbox/review_guides.py "$POSTEXT_SANDBOX_WORK" candidate review.json \
  --before notes notes.json --against rust/migration/results/validators/sandbox-guide-lines.json
```

To repeat the earlier endpaper isolation, keep its two original runs.
The first must match `sandbox-review.json` exactly, including the 2.0
engine labels. The second must match `sandbox-frames.json`.

```sh
python3 -B rust/migration/sandbox/review_frames.py frames-review.json \
  --streams "$POSTEXT_SANDBOX_WORK" previous frames \
  --against rust/migration/results/validators/sandbox-frames.json
```

Inspect the named editions on any mismatch. Do not copy a new digest
over the reviewed record to make an unexpected change pass.

## Anchored pictures and height suggestions

Decisions 593 and 594 close two questions from [decision 468](DECISIONS.md#468-every-difference-in-the-findings-of-a-book-has-a-cause).
The same picture can fit on the page and extend beyond the smaller
card to which it is attached. Its position and the resulting warning
are separate checks.

- Across 143 generated stacks, 46 pictures were reduced too far. In 26
  of those the whole image fits. All 143 now agree with 1.x on the
  page geometry, picture scale, text and overflow. The remaining fields
  are the height proposals and, in eight stacks, the measured area
  where a picture covers text. The latter uses actual line advances
  ([#2755](https://github.com/drnachio/postext/issues/2755)).
- On the same Rust engine, apply the old and new suggestions in
  separate copies. Of 134 increases suggested by 1.x, 125 still
  left ink outside the card. The 134 reductions cleared that warning.
  The new suggestions also handle three overhangs at the top.
  All 137 increases and 137 reductions cleared the targeted warning
  after composition. This comparison checks the specific overhang.
  Reducing a frame can still leave a separate text or image overflow.
- In the four original layouts (small/1023, 1125, 1193 and 1195), all
  18 changes cleared the targeted warning. The 1.x proposals left two
  warnings in place. In 1125 either 31 or 32 mm can fit after the
  image is rescaled. The conservative proposal allows 34 mm for the
  original picture. The shorter setting of 30 mm limits the picture
  frame instead.
- In the 1,223 [small layouts](findings/small.py) the comparison
  with 1.x moves from 1,191 to 1,138 matching sets of findings. The
  53 newly different sets contain changes only to the height advice.
  Of the 60 sets changed from the preceding native build, 59 differ
  only in proposals. The remaining case, small/1125, recovers the 1.x
  warning and its location. No other warning was added or removed.

[Repeat the 143 layouts](findings/anchored.py) with the pinned fonts,
the standalone 1.x reference and the `document_tree` example. The
[frame edits](../crates/engine/tests/mixed_frames.rs) also shorten the
preceding text and restore it. The [placement tests](../crates/engine/tests/overlap_notices.rs)
move a card to six positions and check both exact and fractional
measurements after applying each proposal.

The [stored findings test](../crates/engine/tests/layouts_of_findings.rs)
also checks the two labelled frames against the original 1.x records.
In each case 32 mm for the host still leaves the picture outside,
while 34 mm clears it. For the second picture both the old 29 mm
maximum and the new 30 mm maximum fit. The test applies each distinct
value to a fresh copy. All the remaining fields, including the path,
page, excess and source range of the notice, must agree.

## Figures and chapter notes

The [replay for #2858](random/endnotes.py) sets 200 note-figures
documents for each seed 61–64, 95 and 96. Check both the lines and
the rectangles of the notes, their rules and the objects, including
captions. Agreement with the old engine alone misses all 62
intersections between lines and resources in 34 documents.

The new trees have zero such intersections and nothing off the
sheet. Of 1,200 trees, 1,146 are identical to the preceding Rust
build. In the other 54, only a placed object moves down, including
its caption, cells and continuation. The relative row edges of four
tables can differ below 1e-9 px on subtracting their origins. All
4,664 pages, 1,370,600 alphabetic characters, note calls, words,
rules and source ranges survive. In note-figures 61/123 the picture
on page two starts at 329.796 px, below both notes, instead of
253.527 px. Its table stays on page three.

For the same case vary the height in mm (105, 110, 115, 125, 133,
145, 168, 200 and 300), the layout (single, double and oneAndHalf),
the alignment (foot or text) and hugClosingFloats (on or off). Of
108 layouts, ten printed 29 lines over objects. None do now.
The [small engine test](../crates/engine/tests/notes.rs) checks
the order even when both objects could fit in reverse order.
Run the native example again with `EDITS=8 WIDE=1` on the 1,200
inputs and the matrix. Each accepted edit must give the same tree
and findings as starting again. No differences in either run.

The 27 fixtures in `tree/named-sample.json` include three affected
books. In `notes single` the third float originally occupied y = 1336.22
to 1611.22 px across two note lines. In `chapters single` and `placed
wide` the figures rose above the notes that first called them. Each
group stays together below its callers. The [tree test](../crates/engine/tests/document_tree.rs)
checks both sets of seven positions and both tables' cell rectangles,
line positions and baselines. All other fields retain the normal 1.x
comparison. The fixture files are unchanged.
