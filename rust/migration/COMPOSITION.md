# How the native engine composes a book

[Verification by phase](STATUS.md) · [Decisions](DECISIONS.md) · [Conformance](CONFORMANCE.md) · [Native SDK](../crates/engine/README.md)

The driver is `compose_pages` in [`layout/mod.rs`](../crates/engine/src/layout/mod.rs).
It reads the text once, then makes all the pages in passes until the numbers
that the pages print agree with the pages.

## Before the first pass

These are read once, in the order of the text, and no page changes them:

| What | Where |
| --- | --- |
| Blocks, spans and the source range of each | `markup/` |
| The style in effect at each heading and chapter | `layout/scopes.rs` |
| Numbers of headings, figures, formulas and statements, and the destinations of links | `layout/outline.rs` |
| Citations and their bibliography | `layout/cited.rs`, `citations/` |
| Questions, answers and solutions | `exercises/` |

## One pass

1. **Measure** (`layout/measure.rs`). Each paragraph is shaped and divided
   into lines for the width it is expected to have. The session keeps the
   result while the text, the style and the width are the same.
2. **Place** (`layout/flow.rs`, function `paginate`). Every run of sheets of
   one geometry is placed before a page is built, because a running head can
   print the number of pages of the book. This step tries floats, notes, keeps
   and cuts, and sets a band of columns again when its columns end uneven
   (`flow/cuts.rs`, `flow/balance.rs`, `flow/stretch.rs`). A trial is kept only
   if it is better, so these loops end inside the pass.
3. **Publish** (`publish` in `layout/flow.rs`). Pages receive their lines,
   figures, running heads, notes and folios.
4. **Read back** (`folios.rs`, `places.rs`, `outline.rs`). The driver reads the
   printed folio of each destination, the page of each resource and index
   mark, and the numbers that restart on a page.

## What a pass takes from the one before

| Value | Used by |
| --- | --- |
| `labels`: the folio of each destination | Contents, page references |
| `places`: the page of each resource and index mark | Lists of figures and tables, index, glossary |
| `positions`: the sheet of each composed page and comic | Left and right variants of a template, mirrored margins |
| `heading_positions`: where a designed heading starts | Designs that read the place of their title |
| Numbers that count by page or column | Calls of footnotes |

The first pass of a new book has none of them. The first pass of an edit takes
those of the last revision, and most edits confirm them in one pass.

## When it stops

The book has converged when all of this is true after a pass:

- `places` is the same as before the pass;
- `labels` is the same, or prints the same folios;
- no number that counts by page has changed;
- no composed page or comic has moved to the other side of the sheet in a book
  where the side matters;
- no heading whose design reads its place has moved.

`EngineOptions::max_passes` limits the passes: 8 by default, from 1 to 128.
A book that reaches the limit keeps the pages of its last pass,
`Statistics::converged` is false and the finding `layout-convergence` says so.
It never reports a book as converged without the comparison above. An edit
does not reuse such a book.

## After an edit

| What the edit changes | What is composed |
| --- | --- |
| The lines of one paragraph, and nothing that the book reads | Its region, up to a place where the page is as before (`flow/region.rs`, `flow/rejoin.rs`) |
| One chapter that starts on a new page | That chapter (`flow/chapter.rs`, [ADR 363](DECISIONS.md#363-an-edit-composes-its-chapter-not-the-book)) |
| Numbers or names that other chapters print | The chapters that read them (`flow/revision.rs`, [ADR 365](DECISIONS.md#365-a-structural-edit-composes-the-chapters-that-it-reaches)) |
| Anything else | The whole book |

Each shorter way checks its own conditions and gives up when one is not met.
[14,840 edits](CONFORMANCE.md#annotations-sequences-of-edits-and-damaged-inputs)
were compared with a new composition, and the pages were the same.

A chapter that is set alone has to know what the rest of the book did to it. Each composition keeps this for every chapter
(`flow/stretch/common.rs`, ADR 473):

- what the chapter asked of the balancing of the columns. Some steps are taken in the whole book as soon as one chapter asks for them, so
  the chapter set alone takes the steps of its book, and stands only while the book still takes them;
- whether its last band left something to the cuts of the next chapter, and whether the next chapter reads it;
- the marks of its last title across the page, which the first text of the next chapter still finds;
- the rounds of balancing that moved the chapters after it, and those that tried something in it. A round that moved one chapter says
  nothing about another one that it tried after it.

When one of these changes for another chapter, the book is composed as a whole. It is too, after every edit, while a decision of one
chapter cannot be told apart from those of the others: a figure found no place, or the rounds ran out. A paragraph that was tried at
another measure is marked even if the trial was not kept, and an edit in it does not take the shortest way.

A paragraph that ends with a colon stays with the list after it, so an edit that puts or removes that colon does not take the shortest way
either. An edit that fails or is cancelled leaves nothing to the next one: the words of the names of the cited authors, which are not
divided, are again those of the revision that stays.

## Composed pages beside 1.x

State of 30 December 2026, for [#2474](https://github.com/drnachio/postext/issues/2474). Each decision has the
reasons and the counts. Where 1.x is at fault, its issue is named if there is one.

### Different on purpose

| What | Native engine | 1.x | Decision |
| --- | --- | --- | --- |
| Ink that covers a justified line | The width that is painted | The width before justification ([#2755](https://github.com/drnachio/postext/issues/2755)) | [360](DECISIONS.md#360-overlaps-on-composed-pages-are-read-from-the-pages), 390 |
| Pictures and turned elements of a design in the overlap notices | Read where they are painted, also in vertical text | Sides exchanged on a vertical page | 360 |
| The page named in a finding | That of the book | That of the chapter | [370](DECISIONS.md#370-one-list-of-findings-in-the-words-of-1x) |
| An exercise without an answer, laid over a page | The finding has its page | No page | [373](DECISIONS.md#373-findings-about-comics-exercises-marks-and-the-places-of-a-page) |
| Answer fields over a turned frame | Turned around the corner of their box | Moved by the place of the box too ([#2756](https://github.com/drnachio/postext/issues/2756)) | 373 |
| `frame-overflow` | An extra notice, not given beside `floatShrunk` | Does not exist | 373 |
| A frame that goes on with the text of another frame of its stack | Takes the height of the text that is left | No height, and the text is cut | [390](DECISIONS.md#390-what-a-composed-page-changed-and-what-a-frame-still-needs) |
| The size offered for a short frame of a group | Tried with the same change in the settings, so it is the one the author gets | Tried in that frame only | 390 |
| An empty frame cut by a neighbour | Lists the steps of its group | Lists none | 390 |
| The page number in a mark on the half that crosses the fold | The final one | The one guessed before the pages were counted | [391](DECISIONS.md#391-the-tree-of-a-composed-page-describes-its-frames-in-their-own-coordinates) |
| `vertical-lr` in a frame | Followed | Ignored | 391 |
| Pieces of a line, face names, the numbers of blocks after a list of contents, `declaredRect` in a grid with a limited height, repeated anchors | Other values in the tree, with the same place on the page | | 391 |
| Smaller pictures | Reported only for a frame that has pictures to make smaller | Also for tables and for pictures in a box (#2755) | [392](DECISIONS.md#392-a-story-of-a-frame-can-hold-pictures-and-boxes-and-still-be-fitted) |
| A story right after a group of columns | The frame can end there | Never ends there, and shrinks the text of the next page | 392, 457 |
| A frame read from the right | Captions, notes, contents and index rows start at the right | At the left | [454](DECISIONS.md#454-a-frame-of-a-composed-page-treats-each-kind-of-content-as-a-box-does) |
| A vertical frame on a horizontal page | Pictures and tables stand upright, and anchors are where they are on the page | Turned, with anchors elsewhere | 454 |
| Scores and verse in a frame that shrinks, a formula beside an obstacle | Smaller, centred again and set in the room that is left | Kept as they were | 454 |
| A design in a frame | Measured in the writing mode of its frame | Not measured in that mode | 454 |
| Text that overflows a frame | Printed, as far as the paper goes | Some of it is not | 454 |
| An author's column break in a box that goes on to the next page | Opens one page | Opened 18 | 454 |
| Code that goes on in a narrower frame | Broken again, with every word | Loses words | 454 |
| `:::space` in a divided story | Kept once | Kept under each part | [457](DECISIONS.md#457-empty-chapters-parts-listings-tables-and-groups-of-columns-are-divided-as-in-1x) |
| The rest of a story when the last frame of an added page takes nothing | More pages open | Printed past the frame | 457 |
| `rotate` on a page read from the right | Clockwise, as the documentation says | Against the clock | [Pictures](CONFORMANCE.md#printed-pages-of-composed-pages-2474) |
| A mark with a transparent colour | Paints nothing | Painted yellow | The same |
| An upright table in a box or in `:::columns` of vertical text | Divided between the columns, or between pages with its box | Laid flat, against the [guide of Chinese pages](../../docs/chinese-layout-en.mdx) | 454 |
| Modules that go on from a template with `overflowTemplate` | Open a page of their own template, which has a place for them | Their texts go to a frame of the other template | |
| `{page}` in the mark of a story that goes on through `template:` | The page where it goes on | A page further on, because two frames have the same name | |
| The link to the next frame, on a page added by `template:` | In the tree | Missing | |
| The order of the notices when a story and modules go on together | By page and frame | Those of the modules first | |
| A story that goes on to an `overflowTemplate` without frames | Stays in the template of its page, with a place for it | Lost: 380 of 731 letters in a short document | |

The PDF pages of both engines were compared as pictures too: 150 requests, 379 pages, and 59 pages differ
([CONFORMANCE.md](CONFORMANCE.md#printed-pages-of-composed-pages-2474) has the causes and the command).

Two rules look like faults and are those of 1.x: in a frame, an object with `wrap` has no text beside it, and frames do
not avoid the holes of a die ([455](DECISIONS.md#455-text-keeps-clear-of-holes-in-every-direction-and-wrap-gives-the-notices-of-1x)).

### Still different, and work to do

For the later results see the [final frame comparison](#frame-results-after-the-book-corrections-2474).

3,000 random documents with frames (the kinds `frames`, `frame-content`, `frame-stories`, `frame-columns` and
`frame-titles` of [`random/documents.py`](random/documents.py), seeds 1, 2 and 3) were compared with 1.x. 1,919 have the
same tree, 576 more look the same, and 505 differ. These counts describe the original review (479).
The list below distinguishes the fixes to 1.x from the rules for upright objects and automatic heights in vertical
frames (454). The later [scale comparison](#automatic-height-when-fitting-text) covers the open point in that review.

- **Groups of `:::columns` in linked frames.** 1.x does not end a frame right after a group, and does not divide a group
  that fits whole. It leaves the frame empty, adds empty pages, makes the text smaller or prints past the foot (392, 457).
  About one in six documents with groups differs for this. In about half of them only the source ranges of the frames
  differ.
- **Room at the end of a story.** 1.x adds the room of a last `:::space` or `* * *` under each part of the story, so it puts
  fewer lines in each frame (457). In a frame of automatic height it also counts the room beside a `:::columnbreak`. Between
  two lists in a frame, 1.x drops the margin of the list.
- **Added pages.** In 1.x the last frame of an added page can stay empty though there is text left (457).
- **A first page that takes nothing.** 1.x prints the rest past the foot of the next page or adds up to 16 empty pages.
  Native goes on page by page (479).
- **Pages with too little room.** When a repeated title and the marks leave no room for a piece, both engines print the
  rest past the foot. The mark "From page N" stands over it, and can be on another page than in 1.x. Native still ends
  the page at a `:::columnbreak`; 1.x adds up to 16 empty pages (479). In the other cases where 1.x prints the rest past
  the foot, native goes on page by page. Each page repeats the title and the marks, so there can be more pages than in
  1.x. A vertical frame that takes nothing of a story sends it on only when the next page has a deeper one. When the last
  of the linked frames that received a story takes nothing, both engines make the text smaller to end the story there. If
  no size fits, native goes on to another page at full size, and 1.x prints past the foot (479).
- **The number in "From page N".** When the first frame of the receiving chain takes nothing, 1.x prints the mark in the
  next one with the number that it guessed. Native prints the label of the page that sent the story (479).
- **Empty frames with a title.** With an automatic height, the box has the height 0 in 1.x and the title is printed past it.
- **Places to cut.** 1.x divides a heading of several lines between two frames, and ignores a `:::columnbreak` before a box
  when a later cut fits. At some cuts in a paragraph it repeats or loses letters or words.
- **Narrow justified lines.** 1.x loses their tracking in the part of a paragraph that goes on in the next frame, and can
  break that part into other lines (313).
- **Code and verse that go on in a frame of another width** keep the lines of the first frame in 1.x, past the edge of a
  narrower one (454). In native they are broken again, and can take more pages.
- **Exercises** are laid for the width of the page's column in 1.x, and not for that of the frame.
- **Vertical frames.** 1.x turns a picture or a table with the text, and measures the numbers of lists for horizontal
  lines (454). In native they stand upright, in the room that 1.x gives them (479). One in a box is as deep across the
  lines as it is lying in 1.x, but its caption goes along the lines, so a picture there is smaller by the depth of the
  caption (some 14 % in the cases seen, more in a low frame). When no later frame is deeper it is also small enough for
  an empty frame, with at least a line, and several in one box share the last frame when each gets a third of it. 1.x
  prints them past the foot. One in a later column has the room of that column, where 1.x makes it 1 px wide. One that
  follows a box in the frame has what is left there by the formula of 1.x, which can be a few pixels in both engines.
  When only pictures and tables are left in linked frames that print "Continued", each frame holds one of them, with room
  for the mark, where 1.x makes the second one 1 px wide or goes past the foot. With text too, this is done in frames of
  several columns and when a group of `:::columns` comes first: native leaves room for the mark and goes on page by page,
  and 1.x makes most of these objects 1 px wide. In frames of one column, a picture that misses its place under the title
  and the marks goes past the foot of the last frame in both engines, with the rest of the story. When a story that ends
  in a frame would go a little past its foot, objects in the later columns give up that room, down to a third of a column.
  When nothing of a story fits in a vertical frame, 1.x gives it the height 0 and prints the first paragraph in it with
  one letter in each line; in native the frame takes nothing. When the frame is too small 1.x says that it makes the
  pictures smaller, but it leaves turned pictures as they are.
- **Vertical frames with automatic height.** Both engines look for the least height at which the lines have room (479). It
  can be less than the gaps between the columns, or than an object needs: then the columns or the object are 1 px or a
  few pixels long in both. An object alone under a mark has a real size in both. On a vertical page the frame, and what stands upright in it,
  goes at most to the foot of the page area. With several columns native can find a lower height than 1.x, because upright
  objects go into narrower columns. When its text gets smaller, each scale gets its own height search (554).
- **The gap between columns.** A story that goes on in a frame of several columns has in 1.x the gap of the frame that sent
  it, and in native that of its own frame. A paragraph can have one line more or less.
- **Frames from right to left.** The order of the columns, the place of the marks and that of captions follow the direction
  of the text in native, and not in 1.x (454, 479).
- **Notices.** `imageScale` where no picture changes (392), frames that cover others or leave the area (360, 390), the sizes
  and heights offered for a frame that is too small (390), `columnsTooNarrow` in frames, the page of `slotEmpty`, and the
  source of a ragged line in an exercise.
- **Line numbers** in frames with smaller or vertical text (454), and **Arabic** in a font that does not have it (391).

A named jump together with a change of template, a spread and modules that flow is compared in
[`composed/combined.mjs`](composed/combined.mjs): 228 cases. 83 have the tree of 1.x and 134 have the same pages with other
values in the tree. The other 11 are the modules with `overflowTemplate` and the page numbers of the table above. Before,
none of the 144 cases about spreads had the tree of 1.x, and in 121 of them the pages were others.

### Breaks in frames with several columns

[ADR 544](DECISIONS.md#544-measure-and-place-the-same-text-before-a-frame-break)
applies a manual break to the text actually placed. In `auv/6` of the
fifth review 1.x printed 176 px beyond the frame at a scale of 0.6.
The earlier native build printed 760 px beyond it at full size. The
new result keeps both illustrations and the continuation mark on page
one, continues the story at full size and has zero overflow in every
frame. The [small reproduction](https://github.com/drnachio/postext/issues/2821)
needs no external files or fonts.

The comparison used 3,920 distinct saved inputs with page templates
and column breaks from the frame reviews. Both builds rejected the
same 11 invalid resource declarations. Of the 3,909 documents composed,
47 trees changed. They retained all 33,550 non-spacing characters
(excluding hyphens) and 101 resource placements. No document had more
total overflow. Thirty-one used more pages and two used fewer. In
parallel stories the order across pages can change when a block moves
past a sibling. The comparison therefore checked character and resource
counts for each document, with a separate in-order test for the story.

Stored 1.x results were available for 2,924 inputs, including all 47
changed trees. One exact 1.x match and two earlier visual matches
changed. In
`up` 244 the two paragraphs had equal depth in adjacent columns and
1.149.1 kept both in the first frame across an explicit break. In
`bigv/209` and `bun2/262` it also placed content after the break in the
sending frame. The receiving frame now opens with that content.
The earlier reference trees are unchanged.

The same files went through `document_tree` with `WIDE=1 EDITS=12`.
All 3,909 valid inputs agreed between incremental and fresh composition,
including findings and the updated tree. The deltas kept 46,444 of
60,636 page entries across those edits. The installed worker also
produced byte-identical PDFs for the 67 recorded editions (10,380
pages) before and after the frame changes. The five-book comparison
kept all 90 export files byte-identical.

### Automatic height when fitting text

[Decision 554](DECISIONS.md#554-fit-an-automatic-frame-at-the-scale-that-will-be-printed)
covers automatic frames, a title across columns, the height of a
continuation and a sibling anchored below the frame. Use a checkout
with the 1.x comparison build and pinned faces used by
[`tree/public.py`](tree/public.py). The case directory must be new.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-engine --features csl --example document_tree
export POSTEXT_ENGINE=native POSTEXT_THREADS=1
python3 -B rust/migration/composed/turned.py "$WORK/turned" \
  rust/target/release/examples/document_tree --edits
node rust/migration/composed/turned.mjs "$WORK/turned" session.wasm session.node
```

The [generator](composed/turned.py) includes 24 reduced cases, 10
anchor controls and 288 combinations of page axes, widths, stories,
columns and fitting options. Before the fix 176 matched, 38 had the
same appearance and 108 differed. All 322 match after the fix, and
all 322 edit sequences agree with fresh layout. The [session
check](composed/turned.mjs) compares the decoded pages with the Rust
example and checks the binary tree after all 48 title edits and undos.

For the wider comparison keep the 3,920 inputs with explicit breaks
and the other 18,477 frame cases. Compare the earlier and current
Rust trees against the same 1.x recording. Of 22,397 inputs, 20,379
gave the same raw Rust output. Among the 2,018 changed outputs, 305
more match 1.x and another 48 now have the same appearance. No match
or visual match regressed. Six changed cases have no usable 1.x
result. They count in the comparison between native builds only.

No changed case gained or lost a page or increased its total overflow.
One had less overflow. The order and count of 558,450 non-spacing
body characters after removing possible hyphens, 2,980 resource
placements and the characters of titles were checked independently.
This count does not establish equality of glyphs, object sizes or
source positions. A new review of the 630 published chapters gave the
same results as before, including the recorded hashes of the pages.

With `EDITS=12 WIDE=1` the 3,909 valid inputs from the explicit break
set all agreed with fresh layout. They reused 46,444 of 60,636 page
entries, the same count as before. Compare the sequence of inputs in
file order. Names such as `frame-content 8/55` can recur in separate
runs with different Markdown or settings. The 3,920 inputs are distinct
even after removing the names.

### Refused, or left as text

| Case | Message or code | What happens |
| --- | --- | --- |
| A page fence without a template, or with one that does not exist | `templateUnknown` | Its content is set in the flow, as in 1.x |
| A template that extends itself | `templateExtendsCycle` | The template is dropped and the content of its pages is set in the flow |
| A box that holds a page fence | `page-in-callout` | The content stays in the box |
| A story too long for its frame, which does not go on elsewhere | `frameOverflow` | Printed past the edge, down to the end of the paper, and the rest is lost. The message says that it is cut at the foot of the frame |
| A story longer than 16 pages after its own | `frameContinuationLimit` | The last frame prints what is left past its edge, down to the end of the paper, and the rest is lost. The message says that it is cut at the foot of the frame. A program can ask for more with `ContinuationPolicy` |
| `continueIn` that names a page that is missing or comes earlier | `continueTargetMissing` | The rest goes on in added pages |
| Too many repeated items or modules on a page | `limit exceeded: page grid items`, `page grid expansion` or `page module expansion` | Error |
| A page without width, height or resolution ([460](DECISIONS.md#460-a-setting-changes-the-page-as-in-1x-unless-1x-breaks-its-own-rule)) | `invalid setting: …` | Error, where 1.x wrote columns of negative width |

The general limits are in [STATUS.md](STATUS.md#limits-of-the-native-engine).

## Kernels

Shaping, measure, bidi, hyphenation, word segmentation, kashida, line breaking
and pagination are the crates in `rust/crates`. 1.x runs the same crates as
WebAssembly. Their settings and rounding are the ones of 1.x, and the engine
has no second version of any of them.

## Line widths in headings and tables

[ADR 545](DECISIONS.md#545-apply-the-same-fitting-rules-to-paragraphs-in-headings-and-cells)
covers two separate decisions. The title “Rises in the hills and” in EB Garamond
700 at 31.25 px is 271.65625 px wide. In 46 mm at 150 dpi it fits the 0.005 px
allowance of plain greedy lines. At 271.65 px it still needs two lines. The
whole tree of the heading fixture now agrees with 1.x.

In a narrow cell, “Two *words* of it” used to start with “T-” in under 30 px.
The kerned pair takes 28.288 px, but this emergency break needs 21.44 px
for the letter and another 8.768 px for the mark. With 29.7037 px the first
word stays whole, as in 1.x. With 30.209 px the line ends at the hyphen and
the next line starts at the same source position. The remaining frame and
source differences in the table examples are independent of this decision.
Run `cargo test -p postext-engine --test paragraph joints::` in `rust/`
for both sides of each threshold.

On 31 December 2026 two disjoint comparisons used the saved 1.x trees and
the native build at ac919c05da. Of 18,477 inputs outside the explicit frame
break set, 199 trees changed. Five became exact matches and another 70
matched the lines and pages. Of the 3,920 inputs in the frame break set,
17 changed, one became exact and five matched the lines and pages.
Every previous exact or visual match still matched. The remaining 135
changed cases differed before and after the correction. No comparison
replaced a reference. The 630 public single-chapter trees were unchanged.

## A continuation moves past page nine

The regression in [ADR 546](DECISIONS.md#546-revisit-the-space-reserved-for-a-continuation-folio)
adds eight page breaks before a two-paragraph frame and removes them again.
The incoming mark “From page 2” takes 40 px and “From page 10” takes 80 px.
The text after it needs another 40 px. The test checks both reservations,
the frame height, the rebuilt tree and the one updated by the editor. It
also runs without an outgoing mark. A literal mark has no extra folio pass.

A sweep of 384 combinations of frame direction, width, target (next page,
template or a named page) and marks (incoming, outgoing, both or literal)
found 75 edit histories that differed from a clean composition before this
change. All 384 matched afterwards. The correction made no change to the
22,397 separate initial-layout inputs described above. No stored outcome
from 1.x was replaced.

## Continuation addresses and fit diagnostics

[Decision 555](DECISIONS.md#555-give-each-frame-of-an-added-sheet-a-distinct-address)
covers [#2753](https://github.com/drnachio/postext/issues/2753).
A continuation of the two-slot template now reads
`cp0:a → cp0:b → cp0:a~1 → cp0:b~1 → cp0:a~2 → cp0:b~2`.
The two views of a mark across a fold still refer to the same frame and
print the same destination folio. The automatic stack and the short
continuation both retain the text that fits.

Run the additional checks on the live snapshot before serializing each
successful input. Repeat after each edit. The last argument enables
chapter-local ownership, cross-fold and forward and backward lookup
checks. The same executable accepts a single case file or a stream.

```sh
document_tree cases.jsonl native.jsonl --check-frames
WIDE=1 EDITS=12 document_tree cases.jsonl /dev/null --check-frames
```

Of the 22,397 inputs above, 1,343 changed in this step. Every one had
a repeated address. The repair changed 2,095 frame ids and removed 2,970
self-links. The differences were in addresses, references to them,
and the derived layout keys. Of these cases 365 moved from exact to
visual agreement with 1.x. No case lost visual agreement.

[Decision 556](DECISIONS.md#556-check-the-line-and-pictures-that-a-frame-paints)
covers [#2755](https://github.com/drnachio/postext/issues/2755).
In a separate comparison against the same build with only the address
repair, 1,688 inputs changed. The changes were in the checks, fit logs,
image scale metadata and derived keys. They included 1,428 changed lists
of steps tried and 165 frame scale fields. Another 149 cases moved from
exact to visual agreement. No case lost visual agreement. The tests in
`document_tree.rs` check both values of the specific differences in the
six affected historical samples. The original trees are unchanged.

With both repairs the 384 continuation sequences and the 3,909 valid
explicit-break sequences still agree with a fresh layout. The latter
retain 46,444 of 60,636 page entries, with the same counts per case.
The eight focused reproductions and controls agreed between the Rust
and web sessions on pages and findings. Web edits matched fresh layout
and undo restored the original bytes. In the four examples from #2753
all 6, 10, 30 and 40 repetitions of the test sentence survived in order.
Both halves of the spread say `on page 4`.

## Frame results after the book corrections (#2474)

On 1 January 2027 the two retained batches above went through
`document_tree --check-frames` at 3115caf579 and 1138d09e8a. Use the same
inputs and fonts for each revision. Keep their 1.x streams in input order,
including each empty `{}` or refused entry where the old engine supplied
no usable result. For each batch run the following from the repository root.
Use a new report path and keep both original runs.

```sh
python3 -B rust/migration/tree/review_frames.py "$reference" "$before" "$after" >"$report"
(cd rust/migration/tree && python3 -B -m unittest discover)
```

The report gives the zero-based row, case name, before and after decisions
against 1.x, first remaining difference, page count, total overflow and items
to inspect. The name alone can occur in two batches. Of 22,397 inputs,
21,983 had byte-identical output. Of the 414 changed inputs, 67 came from
the explicit-break batch and 347 from the other batch.

| Before → after, each against the original 1.x | Inputs |
| --- | ---: |
| Exact → exact | 2 |
| Exact → visual agreement | 19 |
| Exact → different | 85 |
| Visual agreement → visual agreement | 23 |
| Visual agreement → different | 37 |
| Different → exact | 24 |
| Different → different | 213 |
| No usable 1.x result in either comparison | 11 |

Every changed input was also replayed with separate builds at the revisions
below. The table counts a case at the **last** step that changed its output.
There were 387 cases with one change, 21 with two and six with three.
The intermediate checks at cfdab3edc0, dcb46e1835, 7ff03f8261 and
1138d09e8a made no further change to these rows.

| Through | Last change | Inputs | Newly different from 1.x |
| --- | --- | ---: | ---: |
| 7797ce70be | Leave room for punched holes, including beside floats (#2794) | 57 | 13 |
| fbde46deb9 | Report an overrun of the last callout slot (#2758) | 6 | 0 |
| 53a372543f | Match backtick runs in table cells (#2743) and measure ruby bases directly (#2747) | 10 | 0 |
| 3f7d3ce29f | Report the part of the source placed in each frame (#2752) | 142 | 0 |
| ae86c93215 | Use the available depth of a column, keeping a box intact at its head (#2750) | 15 | 9 |
| 5b58be6f07 and 4b0e42200d | Reserve the chapter-note rule and use the space above the notes (#2742) | 51 | 39 |
| bc66e93a47 | Apply continuation edges to highlighted text (#2744) | 133 | 61 |

The step through 53a372543f affected the same literal code example in
12 book inputs and the ruby base width in ten generated cases. Four of
the books and six of the generated cases had no later change. The literal
in the cell after the two formula examples now keeps all three written
backticks before `abc`. The table check is separate from the inventory
of text in column blocks below.

All 24 returns to exact agreement came in the last group. The 122 new
visual differences remain in the comparison. The retained effects include
four extra pages to clear cuts and one for the placement of notes. No case
lost a page or gained more than 0.01 px of total frame overflow. No new
self-link or missing target was found. The 1,083 resource occurrences and
the character counts of title overlays were retained.

The additional body check inventories 2,100,619 characters of the earlier
changed outputs, after NFC, spacing and possible hyphen removal. It covers
column blocks and floats. Use the original tree comparison for styles,
whitespace, source offsets, metadata and exact glyph geometry. Ten cases
changed the order in which the checker encounters text. In nine, floats
change place relative to columns. In `mixed 1/50` the same callout at
source range 2143–2483 moves from the float list into the second column.
The only changes in the character inventory were three generated contents
digits in `mixed 1/142` and `mixed 4/183`. Each now points to the new
page of its heading. In particular “Hills and runs for many miles” and its
entry both moved from page four to page five. The title and body survived
in each case.

All 384 continuation edit histories and 3,909 valid explicit-break edits
still matched a fresh composition. The latter reused 46,451 of 60,642
page entries. The web module, native Node binding and WASM build with
IDML import agreed with the 322 turned-frame cases and eight focused
controls. Each also passed the 48 title edits and eight focused edits
and their undos. See the [printed-page review](CONFORMANCE.md#printed-pages-of-composed-pages-2474)
for the separate checks of imported pages, painting and publication.
