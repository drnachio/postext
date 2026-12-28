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

State of 28 December 2026, for [#2474](https://github.com/drnachio/postext/issues/2474). Each decision has the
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

- **Groups of `:::columns` in linked frames.** Between a quarter and a third of the random stories differ in more than the
  source ranges they record. Columns that run beside each other stay together between frames (457).
- **A vertical frame that is too small** makes its pictures smaller in 1.x before the text overflows. The native engine
  gives a picture in a box all the room that is left and prints the rest past the foot.
- **Small values of narrow justified lines** in frames: their tracking (391).
- **Random frames.** 1,224 of 1,400 frames with content chosen at random have the tree of 1.x. The other 176 were not put
  in a list by cause (454).

A named jump together with a change of template, a spread and modules that flow is compared in
[`composed/combined.mjs`](composed/combined.mjs): 228 cases. 83 have the tree of 1.x and 134 have the same pages with other
values in the tree. The other 11 are the modules with `overflowTemplate` and the page numbers of the table above. Before,
none of the 144 cases about spreads had the tree of 1.x, and in 121 of them the pages were others.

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

The general limits are in [STATUS.md](STATUS.md#what-the-native-engine-refuses-or-leaves-to-1x).

## Kernels

Shaping, measure, bidi, hyphenation, word segmentation, kashida, line breaking
and pagination are the crates in `rust/crates`. 1.x runs the same crates as
WebAssembly. Their settings and rounding are the ones of 1.x, and the engine
has no second version of any of them.
