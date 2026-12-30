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
```

`../page-images.py cases OUT FILE.jsonl` compares the printed pages of such a file as pictures.

`tree/compare.py` decides what is equal. The report of a kind has these counts:

- `equal`: no difference.
- `sameLook`: the page looks the same within 0.6 px, and only recorded values, notices or the heights of columns differ.
- `different`: something on the page differs: a line, an object, a running head, a note, a design, a line number, or a line or
  band under words. A case for which one engine gives no tree in `--limit` seconds counts here too.
- `refused`: neither engine gives a tree.
- `groups`: the first difference of each case, grouped by field, with the numbers of the cases and the first pair of values.

| Decision | Kinds |
| --- | --- |
| 452 | before-part, formulas, closing-tables, wide-titles, parts, part-text, chapter-notes, vertical, other-sheets |
| 454 | frame-content, frames |
| 455 | wrap, holes |
| 456 | two-columns, arabic-marks |
| 457 | listings, long-tables, exercises, foot-boxes, frame-stories, frame-columns |
| 473 | mixed, books, settings, passages |
| 478 | note-figures, medley |
| 479 | frame-titles |
| [Pictures](../CONFORMANCE.md#printed-pages-of-composed-pages-2474) | cjk-lines |

The generators of decisions 452 and 454 were lost, and their kinds were written again from the cases stored in
`openers/chapter-rules.json`. The other kinds follow the first generators but join them in one program. The counts
here are therefore of other documents than those that the decisions give.

The files in `results/random` come from seed 1: 200 cases of each kind against 1.x (`KIND.json`), and 100 cases with
four edits each (`KIND-edits.json`). They were taken from the working tree of 27 December 2026,
and those of `cjk-lines` on 28 December.
