# Random documents

`documents.py` writes documents made at random, and `run.py` sets them with 1.x and with the native engine and counts
the trees that are equal. A case depends only on its kind, seed and number, so the same command gives the same documents.

```sh
cargo build --release -p postext-engine --example document_tree    # in rust/
export POSTEXT_ENGINE=native             # 1.x breaks lines with its native module
export POSTEXT_NATIVE_PATH=...           # that module, when it is not in its package
export POSTEXT_LETTER_DIST=...           # a build of packages/postext, when dist/ is not current
export POSTEXT_NAMED_FONTS=...           # as for tree/reference.mjs
export NATIVE=...                        # the example, when it is not in rust/target/release/examples

# in rust/migration/
python3 random/documents.py --kinds                               # the names of the kinds
python3 random/documents.py wrap 100 1 wrap.jsonl                 # kind, count, seed, file: cases for tree/reference.mjs
python3 random/run.py --count 200 --seed 1 --out results/random   # every kind
python3 random/run.py wrap holes --work DIR                       # two kinds; DIR keeps the cases and both trees
python3 random/run.py --count 100 --edits 4 --out results/random  # edited trees against new ones, native engine only
python3 random/run.py --count 200 --edits 12 --wide               # also passages, blocks, fences, attributes and undo
python3 random/run.py small --count 5000 --edits 12 --wide        # the same on the small documents of no-loss.py
python3 random/no-loss.py OLD NEW --jobs 8 --work DIR             # what a change of the native engine loses
```

`../page-images.py cases OUT FILE.jsonl` compares the printed pages of such a file as pictures.

`tree/compare.py` decides what is equal. The report of a kind has these counts:

- `equal`: no difference.
- `sameLook`: the page looks the same within 0.6 px, and only recorded values, notices or the heights of columns differ.
- `different`: something on the page differs: a line, an object, a running head, a note, a design, a line number, or a line or
  band under words. A case for which one engine gives no tree in `--limit` seconds counts here too.
- `refused`: neither engine gives a tree.
- `groups`: the first difference of each case, grouped by field, with the numbers of the cases and the first pair of values.

## Shorter text and missing reference trees

For the [2.0 comparison](../EXIT.md#generated-books) build
`document_tree` with `--features csl`. Use the same environment
as above. Run `python3 -B random/shorter.py` from `rust/migration`
to check the 17 apparent losses against 1.149.1. The checks compare
the parts of each callout to the source and the visible citations
to the selected edition. See [stalled.py](stalled.py) for the 78
cases missing a 1.x result. Set a limit on each reference request.

## What a change loses

`no-loss.py` compares two builds of the example `document_tree`, from before and after a change, with 1.x. Run it after
every change of the native layout, with `--features csl` for the kinds with citations. It sets, for each of the seeds 1, 4, 6,
7 and 8, 200 documents of every kind of `documents.py`, 1,000 small documents and 200 documents of every kind of `grids.py`.
`--seeds`, `--count`, `--small`, `--grid` and `--kinds` change that, and `--full` adds every document of the patterns.

`small.py` puts documents together from titles, spaces of one to three lines, floating boxes at the head and the foot,
ordinary boxes, listings, tables, lists, figures and notes, on pages of three layouts and five heights. The letters that the
check prints for one are the keys of `BLOCKS` there. Each document ends its chapter, and a third of them have another
chapter after it. `grids.py` does the same for what `small.py` leaves out:

- `grid-parts`, `grid-sections`, `grid-vertical`, `grid-rtl`, `grid-keep`, `grid-balance`, `grid-gutters`, `grid-notes`,
  `grid-across`, `grid-floats` and `grid-blocks` are drawn at random, each about the settings and blocks of its name.
- `full-between`, `full-titles`, `full-wide`, `full-kept` and `full-ending` are short patterns with every value of their axes.
  With seed 0 the number of a document counts through them.

The check fails when

- the new build gives no tree where 1.x or the old build gives one,
- a document that the old build sets as 1.x does is not equal with the new one,
- the new build has more lines one over another, more lines off the sheet, more titles alone at the foot of a column or
  more pages than 1.x and more than the old build. More pages are no loss when 1.x and the old build both have more of the
  other three: they save the page with text over text, text off the sheet or a title alone,
- it has other words than both, and than it has itself on a sheet three times as large, or
- with `--edits N`, one of N edits of a document gives another tree than a new composition.

A title counts as alone when the text of its chapter goes on in a later column. Under a title across the page that is the
column beside it, so that one is not alone. `faults.py` has these counts.

Some documents differ because 1.x is at fault. The check lets them pass in three ways, but never a document without a tree,
with lost words, with one thing printed over another, or with a wrong edit:

- The pages of 1.x show the fault: a figure for the whole page at the width of one column, a figure in the text that is wider
  than its column, or words that 1.x prints twice.
- `--trial BUILD` names the new engine with `as-1x.patch`, which puts five faults of 1.x back. What that build does not lose
  is no loss. Apply the patch with `git apply`, build, keep the example under another name, and take the patch back.
- `accepted-losses.json` has groups of documents with one reason each. A document goes there only when its cause was found,
  and 1.x is at fault or no line of the page differs. The reason says which.

`--work` keeps the trees of 1.x and what is known of the old build for the next run, and `--report` writes the first difference
of every document that is not equal. A build must not be written over while the check uses it.

The kinds `frame-*` need a build with the frames of the same state as the new one as the old build.

`../openers/even_columns.py` writes with 1.x the cases of `crates/engine/tests/even_columns/cases.json`, one or more
for each rule that the check led to.

## Notes on the kinds

1.x sets each chapter of `books` and `settings` as a document of its own. `tree/reference.mjs` joins them: the pages, boxes,
exercises and findings are counted on through the book. Where a chapter has no title of its own, 1.x forgets the title of
the chapter before. When nothing else differs, the case is `different` with the group
`.pages[].header a chapter without a title of its own (decision 481)`.

| Decision | Kinds |
| --- | --- |
| 452 | before-part, formulas, closing-tables, wide-titles, parts, part-text, chapter-notes, vertical, other-sheets |
| 454 | frame-content, frames |
| 455, 480 | wrap, holes |
| 456 | two-columns, arabic-marks |
| 457 | listings, long-tables, exercises, foot-boxes, frame-stories, frame-columns |
| 473, 480, 481 | mixed, books, settings, passages |
| 478, 480 | note-figures, medley |
| 479 | frame-titles |
| [Pictures](../CONFORMANCE.md#printed-pages-of-composed-pages-2474) | cjk-lines |

The generators of decisions 452 and 454 were lost, and their kinds were written again from the cases stored in
`openers/chapter-rules.json`. The other kinds follow the first generators but join them in one program. The counts
here are therefore of other documents than those that the decisions give.

The files in `results/random` come from seed 1: 200 cases of each kind against 1.x (`KIND.json`), and 100 cases with
four edits each (`KIND-edits.json`). They were taken from the working tree of 27 December 2026,
those of `cjk-lines` on 28 December, and `holes.json` on 29 December: with decisions 467, 471 and 480 the native
engine keeps text, titles and boxes off a hole where 1.x prints them over it, and fewer cases are equal.
Those of `books` and `settings` have only the first chapter of each book, which is what was compared before decision 481.

## Holes on both faces of a leaf

From the repository root with a release executable, run

```sh
python3 -B rust/migration/random/check-holes.py "$POSTEXT" --controls
(cd rust && cargo test --locked -p postext-engine --all-features \
  --test die_cuts --test chapter_rules --test document_tree)
```

The [check](check-holes.py) writes a temporary project and calls
`check --preflight --offline --json` with a 15-second deadline per
chapter. Use `--seed 2468 --count 60` for one seed. The full run uses
eight seeds, 60 chapters and three directions. Count a chapter once
for any zero `distanceMm`, including distances rounded to zero. A
positive proximity warning without contact is counted separately.
A timeout or an incomplete layout fails the run. `--controls` repeats
every chapter with wrapping disabled.

On 31 December 2026 the native executable before decision 559 and the
corrected one gave these results on the same inputs. Each row has 480
chapters. No layout exceeded the deadline.

| Direction | Earlier contacts | Contacts | Near only | Contacts with wrapping off | Earlier pages | Pages |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| LTR | 46 | 0 | 1 | 386 | 1,492 | 1,507 |
| RTL | 52 | 0 | 1 | 389 | 1,491 | 1,503 |
| Vertical RL | 44 | 0 | 1 | 375 | 1,495 | 1,512 |

All three positive findings are in seed 2468. The vertical chapter
at index 0 gives 1.2 mm, RTL 19 gives 1.4 mm and LTR 28 gives 1.0 mm.
Keep these findings. The opt-out permits the text to cross the holes.

The 44 additional pages occur in 38 chapters. If the holes have to
be cut on pages 1–3, they affect both faces of both leaves. A whole
box can then need to wait for an uncut page. The layout probe found
27 additional pages without text in total. The three instances with
a textless page past the cuts already had a blank before a recto
heading. Comparing the lines by source block and role in the 203
inspected cases retained all letters. On 31 inputs the order of the
lines relative to floating captions changed. The rest of the text
remained in order. This check ignores whitespace and discretionary
hyphens.

Six of the 3,306 reduced chapters in `../openers/chapter-rules.json`
require different positions. Three keep all text and geometry except
the horizontal position of a caption. In the ellipse, rectangle and
path cases the earlier line containing “wide”, “hive” or “bench”
touched the cut. The [additional checks](../../crates/engine/tests/common/cut_places.rs)
specify the replacement line ends, natural widths and bands and take
the text from the original manuscript. All six must differ from the
reference, keep their page counts and clear the holes. The unmodified
whole-book control “die beside/title of a whole page” also requires
the designed title to stay on its first page.
