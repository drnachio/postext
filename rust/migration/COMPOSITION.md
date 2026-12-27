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

## Kernels

Shaping, measure, bidi, hyphenation, word segmentation, kashida, line breaking
and pagination are the crates in `rust/crates`. 1.x runs the same crates as
WebAssembly. Their settings and rounding are the ones of 1.x, and the engine
has no second version of any of them.
