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
python3 -B rust/migration/tree/review.py check "$WORK/original" "$WORK/matched" \
  --against rust/migration/results/validators/chapter-review.json
(cd rust/migration/tree && python3 -B -m unittest test_review test_public)
```

The `shape` command checks the two original chapter trees for each
of #2835 and #2836 and calls HarfBuzz on their pinned font files.
It compares the separate and joint advances and the original and
native source starts. The review used HarfBuzz 15.0.0.
