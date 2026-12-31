# Native differential checks

## Project and language selection

Build the JavaScript reference as in [the benchmark protocol](BENCHMARKS.md).
Use a new scratch directory, leaving all tracked test fixtures unchanged.

```sh
out=$(mktemp -d)
python3 rust/migration/project-cases.py > "$out/cases"
POSTEXT_ENGINE=wasm node rust/migration/project-host.mjs < "$out/cases" > "$out/reference"
(cd rust && cargo build --locked --release -p postext-engine --example project_probe)
rust/target/release/examples/project_probe < "$out/cases" > "$out/native"
python3 rust/migration/project-diff.py "$out/reference" "$out/native"
node rust/migration/resource-data.mjs | cmp - rust/crates/engine/data/resource-types.json
POSTEXT_ENGINE=wasm node rust/migration/parse-host.mjs < "$out/reference" > "$out/parsed"
```

On 2026-12-19 the 1.149.1 corpus contained 602 tracked archives, 11 folder
presets, 2,445 default or explicitly named editions and 3,479 chapters.
The reader comparison found zero differences in selected language, name, declared
chapter title, file, Markdown, full effective configuration, resource ids and
warning strings. It compares JSON values independent of map order, with no
numeric tolerance. Execution time is excluded. These inputs produced no reader
warnings. Dedicated cases exercise ambiguous ids, locale fallbacks, lazy reads,
budgets, corrupt members, malformed paths, design-only input and deterministic
saving. The TS reference eagerly reads most assets. The native reader validates
their bytes lazily. Neither the order of asset reads nor all malformed-input
diagnostics are assumed identical.

The initial differential found 348 mismatching editions. Enabling exact decimal
round trips prevented adjacent binary64 values in dimensions. Inspecting all
lines in a verse fence preserved the paired metre used by Alf Layla. Both have
regression tests. No host fixture changed.

The separate parser reference saw 140,865 blocks and 24,263,545 UTF-16 body
units in these chapters. It calls the public front matter and chapter-option
resolvers before parsing each chapter. Matching project settings alone establishes
no block, page or export parity.

## Structured Markdown

With the scratch directory above, use the previously opened editions for both
parsers. Timing and serialization are outside comparison.

```sh
(cd rust && cargo build --locked --release -p postext-engine --example parse_probe)
rust/target/release/examples/parse_probe < "$out/reference" > "$out/parsed-native"
python3 rust/migration/parse-diff.py "$out/parsed" "$out/parsed-native" \
  --cases "$out/reference" --details "$out/differences.jsonl"
```

The comparator exits unsuccessfully on an empty input or any discrepancy.
It pairs chapters by file, requested edition and chapter identity. A chapter
with a different block count fails as a whole. It reports the unpaired block
count separately. The following comparisons are exact.

- Body start after the preamble, block count and kind, full displayed text,
  heading level, math source, resource id, list kind, depth, start number and
  checked state, footnote id and continued paragraphs.
- Heading, container and directive attributes and scope names. A missing
  attribute map and an empty map have the same meaning.
- Original block limits and every entry of the displayed UTF-16 source map.
- Intervals of bold, italic, underline and strike, including the host's nested
  decoration ranges. Runs are joined only across identical emphasis.
- Links with their addresses, references, formulas, note calls, citations,
  readings, chips, scripts, named styles, small capitals, colour samples, code
  and the entries of the index.
- Parser issue codes. `invalidFrontmatter` and `glossaryUndefinedTerm` are left
  out, because 1.x reports them apart from the parser.

For a new example, pipe its original Markdown to
`POSTEXT_ENGINE=wasm node rust/migration/inspect-parse.mjs`. An optional first
argument supplies a JSON configuration. Keep the published reference fixed
while diagnosing a change. The comparison omits internal container ids,
glossary metadata, attribute token positions, code marker details, math
interpretation, page layout and specialized graphical objects. It cannot
certify any of those capabilities.

The first native pass exposed discrepancies in 373 chapters, with 55
different block counts. A leading invisible index mark could turn a callout
into prose. A label inside a figure could close the figure one fence too
early. Other examples exercised voiced citations, exercise gaps, glossary
forms, local quotation pairs and code callouts. Keeping the original
source map through each transformation fixed the position differences.
The comparison also reads underline and strike intervals from the host's
nested link records. Treating them only as top-level text styles had
reported differences where the host actually applied the same decoration.

On 2026-12-27, all 3,479 chapters paired in order with 140,865 blocks and
140,865 matching UTF-16 maps, with zero differences in the fields above. The
comparator undoes two forms given on purpose, and counts them: an ornament read
as a group around its paragraph (ADR 327, 144 times) and the fixed space after
the dash of a dialogue (ADR 334, 259 times). The native tests also exercise
2,500 generated delimiter and Unicode sequences. No reference output was
updated.

### Text wrapped by its author, and text with faults

The public books keep each paragraph on one line, so for a week the comparison
did not see that marks across a line end were printed as typed (#2775). Two
scripts make harder text from the same chapters. Both have a fixed result.

```sh
python3 rust/migration/wrapped-cases.py < "$out/reference" > "$out/wrapped"
python3 rust/migration/damaged-cases.py < "$out/reference" > "$out/damaged"
```

Read them with `parse-host.mjs` and `parse_probe`, and compare as above.

| Text | Chapters | Differ | What is left |
| --- | ---: | ---: | --- |
| Wrapped at 60 letters, or between two Chinese or Japanese characters | 1,269 | 22 for text and positions | An `:index[…]` or a `[words]{#id}` cut by the line end: 1.x prints the mark, this engine reads it. The place of a formula cut by a line end is its last character here |
| One to three faults in each chapter | 1,458 | 25 for text and blocks | Pairs of marks that no rule covers, such as a doubled backtick inside bold |

With Windows line ends, a third of the chapters (1,149) give the same text and
structure. In 387 some block ends one unit earlier, before the carriage return,
or the space of a line end points at the carriage return and not at the line
feed.

Inline code that crosses a line end is code here, as in CommonMark. 1.x loses
the code style. This engine also reports a list of references or a table of
contents that is never closed (41 times in the text with faults). 1.x says
nothing.

This work corrected, besides the marks across lines: a line such as `[Note]:
several words`, which was taken for a link definition and vanished; links
written `[id]`; addresses in angle brackets; addresses with parentheses, titles
or spaces; pictures inside a sentence, which are left out as in 1.x; a directive
whose attributes never close; and the line ends between Chinese quotation marks.

### Projects saved by older versions

`rust/migration/stamp-cases.py` writes 9,832 small projects over every version
of the rules, and every one gets the same settings as in 1.x. 667 of them are
stored in `old-stamps.json` for `tests/old_stamps.rs`. The first run had found
wrong settings for dashes, hard breaks and diagrams.

## Fonts and language boundaries

Compare the integer glyph IDs, clusters, offsets and advances from the
original Node and WASM probes with a direct Rust call on the same EB Garamond
bytes. Also exercise the Amiri subset, vertical CJK, a variable instance,
shared backing, WOFF2 and malformed input in `tests/fonts.rs`.

After generating the host project cases above, run from the repository root
with `CASES` pointing to the host NDJSON file.

```sh
python3 rust/migration/language-data.py
POSTEXT_ENGINE=wasm node rust/migration/language-host.mjs "$CASES" > language-wasm.ndjson
POSTEXT_ENGINE=native node rust/migration/language-host.mjs "$CASES" > language-addon.ndjson
cmp language-wasm.ndjson language-addon.ndjson
cargo run --manifest-path rust/Cargo.toml --locked -p postext-engine --example language_probe < language-wasm.ndjson
```

With the same 1.149.1 corpus, both host backends produced SHA-256
`b6e2b9f46299b94edc4ac85c95d32db9531358068e9c9ba0967ed3c288226a03`.
All 102,922 token comparisons across the 54 advertised dictionaries and
51 word-list comparisons matched direct Rust. 64,828 tokens changed under
the active dictionary. Vocabulary comes from the existing regression tests
and up to 10,000 distinct samples per book language. Tries and script
coverage differ by dictionary. This gate covers the returned strings and
UTF-16 segmentation offsets. It does not certify the choice of breaks,
spacing, or rendered glyph positions inside a paragraph.

## Styles, paragraph decisions and geometry

Use the reference at 1.149.1, the nine CLI font files and the same host
case stream. Both reference engines must report no unmeasured fonts. Run
from the repository root, with scratch files outside the source tree.

```sh
POSTEXT_ENGINE=wasm node rust/migration/layout-host.mjs --defaults
POSTEXT_ENGINE=wasm node rust/migration/layout-host.mjs > layout-wasm.ndjson
POSTEXT_ENGINE=native node rust/migration/layout-host.mjs > layout-addon.ndjson
cmp layout-wasm.ndjson layout-addon.ndjson
cd rust
cargo run --locked -p postext-engine --example style_probe < "$CASES"
cargo run --locked -p postext-engine --example paragraph_probe < ../layout-wasm.ndjson > paragraphs.ndjson
python3 migration/paragraph-diff.py ../layout-wasm.ndjson paragraphs.ndjson > differences.ndjson
```

All 2,445 selected project editions produced valid page and text dimensions.
This establishes that the settings can be read. Full-book geometry requires
independent checks. The two host outputs for the 22 targeted layout cases
were byte-identical (SHA-256
`56ae454aeafd9467045029b856a4760c77a090fa7e98798bc02e08000979d1af`).

The paragraph probe deliberately measures **before** flow. It compares with
the completed host publication. It checks logical text, raw UTF-16 ranges,
line origin relative to the column, natural advance, height, discretionary
break and justified-space ratio. Geometry is rounded to 0.01 document
pixels and ratios to one part per million. It prints every discrepancy and
returns a nonzero status until all compared fields agree.

The initial paragraph run differed on six inputs. Implementing the short
last-line tracking ladder, separating text alignment from the natural line
box and projecting an authored soft hyphen into the preceding source range
left two differences on 91 paragraphs. The list marker contributes to
four line offsets in the host. The 24-paragraph pagination fixture has
145 host lines versus 144 isolated lines, with an additional line in the
first paragraph. Both effects require layout context. Neither difference
has been excluded from the comparison. Positioning of individual glyphs,
script routing, emergency wrapping, frames and end-to-end pagination need
separate assertions.

## Composed publication

The next gate feeds exactly the same stream to the entire native engine.

```sh
cd rust
cargo run --locked -p postext-engine --example layout_probe < ../layout-wasm.ndjson > differences.ndjson
```

All 22 documents, 30 pages and 346 lines agree with both 1.149.1 hosts on
the checked fields. These include the page size and label, fragment type,
source block index, physical page, column and box, logical line text, source
start and end in UTF-16, line box and baseline, discretionary hyphen, space
ratio and tracking. The rounding rules are those of the paragraph gate.
Marker glyphs and page furniture are excluded from the line stream on
both sides. The isolated paragraph differences above are resolved in flow.

The first run differed on the change from bullets to numbers. Resetting the
counter had introduced an extra 50 document pixels of top margin. Adjacent
items now use the gap of the shallower list. A focused regression test
covers that transition. The tests also open the real Lantern bundle with
an empty engine and exercise its embedded fonts, table, image, two chapters
and named references. This is a functional check for Lantern. Its complete
geometry, production color, specialized objects, and note placement still
require independent comparisons.

## Interactive geometry

Use the same 22 layout inputs. The host writes the exact probe points as
well as the rounded result coordinates. Rounding an input point at a
column boundary can turn a miss into a hit.

```sh
POSTEXT_ENGINE=wasm node rust/migration/layout-host.mjs --interaction > interactions-wasm.ndjson
POSTEXT_ENGINE=native node rust/migration/layout-host.mjs --interaction > interactions-addon.ndjson
cmp interactions-wasm.ndjson interactions-addon.ndjson
(cd rust && cargo run --locked -p postext-engine --example interaction_probe < ../interactions-wasm.ndjson)
```

The two 1.149.1 streams agree (SHA-256
`1201ef0d3b179e8cce6f42a7fd66e19944b95da3890e659147f055306e9c9316`).
The probe compares 2,070 caret segments, 2,070 point lookups including
misses, two logical grapheme moves at each position and 346 whole-line
selections. All 8,626 comparisons agree. The first run found 251
differences. Changes included strict block hit testing, a separate
nearest-text operation, space compression in overfull final lines,
ligature and tracking positions, explicit breaks, invisible soft hyphens
and the two sides of a column transition. Exact pointer coordinates were
added to the input. Removing that extra input from the augmented stream
reproduced the initial reference byte for byte.

Separate Rust tests cover Arabic and Latin direction changes, vertical
Chinese text, combining marks, cross-chapter and disjoint selections,
line goals across pages, table cells and images. These are native
invariants. Cross-host agreement on those additional cases, complex
frames and all font combinations remains a separate requirement.

## Display lists

Run each comparison independently. The unmeasured reference currently
returns a nonzero status from the native probe.

```sh
for mode in paint paint-measured; do
  POSTEXT_ENGINE=wasm node rust/migration/layout-host.mjs --$mode > "$mode-wasm.ndjson"
  POSTEXT_ENGINE=native node rust/migration/layout-host.mjs --$mode > "$mode-addon.ndjson"
  cmp "$mode-wasm.ndjson" "$mode-addon.ndjson"
  (cd rust && cargo run --locked -p postext-engine --example paint_probe < "../$mode-wasm.ndjson")
done
```

On 1.149.1 the two hosts agree in both modes. The default helper
(SHA-256 `1c500a4ccabc3c7f96571cc71314a5cb620ee8459bcb12bf2f7f180ad2e8f271`)
estimates a list marker as 0.55 em per UTF-16 unit. Four widths differ.
The shaped bullet is 12.43 px instead of 18.33 px, and the two numbered
markers are 25.87 px instead of 36.67 px. Pass the original helper's
optional measurement function backed by the same fonts
(`56b5db466a9853e445c2577ef4f3f76e53c52205bf8871d014b92be190f00721`)
and all 382 nonempty lines and 30 rules agree. The first run also caught
a folio on an inserted blank page and incorrect inheritance for strong
spans in quotations. Both were fixed in the native engine.

Compared fields are page, role, text, baseline, adjacent runs with the
same font, weight, slant, size and color, physical starts and advances, and
rule endpoints, width and color. Positions use 0.01 px resolution. This
does not establish pixel identity, every glyph position or all graphic
objects. Native tests exercise borrowed pointers, group balance, bounded
outlines, overhangs, clipping, cancellation and image deferral.

## Physical image output

`cargo test --locked -p postext-engine --all-features --test illustration`
decodes the three output signatures with a Rust codec, checks lossless
pixels against the RGBA buffer and compares each pixel of a partial
render with the corresponding complete page. The suite uses *The
Lantern* and a vertical CJK fixture at 54, 96 and 150 dpi. It exercises
transparent and white paper, deterministic SVG paths, clipping, limits
and cancellation. The CPU implementation uses fixed internal tiles and
a three-pixel antialiasing margin. It rejects nested SVG image lookups
instead of requesting files. The plain SVG output keeps embedded
artwork in a data URL used as an image. The default page writer exposes
outlines, not an editable font file. Color-font paint programs are
available through the visitor. `COLR` and SVG colour fonts are drawn in
all outputs since ADR 424. `CBDT` and `sbix` fonts keep the outline.
Bitmap-only glyphs need separate coverage.

Visual inspection of the first bundle render caught incorrect chapter
boundaries, reference abbreviations and float placement. These are
book layout gates. Pixel identity between a tiled and single request
does not prove agreement with the old host.

## Multi-chapter layout and illustration slots

Run from the repository root with the CLI workspace installed and its
Postext build available. Keep reference output separate from the probe.

```sh
for kind in wasm native
do
  POSTEXT_ENGINE="$kind" packages/postext-cli/node_modules/.bin/bun \
    rust/migration/book-host.ts docs/examples/open-bundle/lantern.postext > "lantern-$kind.ndjson"
done
cmp lantern-wasm.ndjson lantern-native.ndjson
cargo run --manifest-path rust/Cargo.toml --locked -p postext-engine \
  --example book_probe < lantern-wasm.ndjson > differences.ndjson
```

The two 1.149.1 host projections match. With the CLI's supplemental
faces registered alongside the project fonts, Rust matches all 65
records to 0.01 document pixels. These cover two pages, four text
frames with used depths, nine body fragments, 35 lines with UTF-16
ranges and baselines, two illustrations and captions, six table
cells including their line boxes and five pieces of furniture. The
first page occupies 15 and 3 grid lines and the second 9 and 10.
An independent test uses only fonts inside the archive. It does not
expect a missing supplemental folio face to paint identically.

The initial projection had 52 differences and a single page. Splitting
chapter flow, respecting resource type counters and dynamic styles,
reserving column depths and fitting the closing band cleared all but
four. A legacy plain word measured as two hyphenation pieces differed
from whole-word shaping by 0.4375 px. Respecting the versioned shaping
setting resolved those differences. Adding the four column records left
the previous 61 reference records unchanged. Sparse-frame property tests
cover 2,835 combinations of paragraph length and frame limits. Additional
cases cover deferred, inline, top, bottom and isolated illustrations.
Wider publication coverage, continuation pages, note bands, specialized
artwork and production color remain separate gates.

## Footnotes, endnotes and scripts

```sh
for kind in wasm native
do
  POSTEXT_ENGINE="$kind" node rust/migration/layout-host.mjs --notes > "notes-$kind.ndjson"
done
cmp notes-wasm.ndjson notes-native.ndjson
cargo run --manifest-path rust/Cargo.toml --locked -p postext-engine \
  --example note_probe < notes-wasm.ndjson > differences.ndjson
```

The two 1.149.1 host projections match. The first unreserved Rust
layout differed in 170 of 209 physical records on the 24 inputs.
Matching script metrics and number gaps left 145 differences.
Following the citing line and resolving note numbers on the resulting
pages left only the two columns at a forced column break. Suppressing
the trailing balance cap at that break gives zero differences on these
inputs. The probe checks note identities, physical blocks, lines, source
ranges, baselines, column capacities, used depths and separator geometry.
Both sides order records by physical page, column and position. Logical
reading order needs a separate check in each accessible export.

The Rust tests also cover old snapshot retention when editing a
definition, repeated citations and long continuations with page limits.
These checks do not certify every combination of floating bands, text
boxes, spread notes, East Asian side marks or split definitions.

## ICC and image separation

```sh
for e in wasm native
do
  POSTEXT_ENGINE="$e" node rust/migration/color-host.mjs > "color-$e.ndjson"
  POSTEXT_ENGINE="$e" node rust/migration/color-host.mjs --pixels > "pixels-$e.ndjson"
done
for test in color pixels
do
  cmp "$test-wasm.ndjson" "$test-native.ndjson"
  cargo run --manifest-path rust/Cargo.toml --locked -p postext-engine \
    --features press-profiles --example color_probe < "$test-wasm.ndjson" > "$test-diffs.ndjson"
done
```

The check compares the exact catalog and compact sRGB bytes on disk with
the 1.149.1 API. Only the explicit maintenance flag `--write-resources`
creates those inputs. The 15 press profiles are used unchanged from
[the existing CC0 catalog](../../packages/postext/icc/README.md).
Hosts agree. The numeric probe checks 13,144 rows at 106 colors per
option set across sRGB and 15 CMYK profiles, four intents, black point
compensation and neutral preservation. It checks metadata exactly and
the transforms at 1e-8 absolute error. The initial checker distinguished
JSON integer 1 from float 1.0 in the sRGB white. Comparing their exact
numeric values resolved the single representation mismatch without
changing the reference. The peak transform error is 3.41e-13.

A separate image probe compares 49,920 bytes across all 15 press profiles
for retained and flattened alpha, CMYK and soft proofs. It also checks
the old JavaScript and WASM pixel paths against each other. Every byte
agrees. Rust tests include gray gamma, v4 curves, invalid offsets, every
truncation of the compact RGB profile and 900 deterministic mutations.
The distributed press profiles are v2 LUT16. Matrix and v4 unit tests
are not a complete external ICC corpus or certification of a print job.

## Preflight and press policy

From the repository root with the 1.149.1 host packages built:

```sh
POSTEXT_ENGINE=wasm node rust/migration/layout-host.mjs --preflight > /tmp/press-wasm
POSTEXT_ENGINE=native node rust/migration/layout-host.mjs --preflight > /tmp/press-addon
cmp /tmp/press-wasm /tmp/press-addon
cd rust
cargo run --locked --release -p postext-engine --example preflight_probe < /tmp/press-wasm
cargo test --locked -p postext-engine --all-features --test preflight
```

All 39 host projections matched byte for byte. The Rust probe compares
each ordered finding and image placement, including source, rectangle,
measurements and severity. It rounds numeric fields to five decimals on
both sides. Initially 427 comparisons failed including cascades after
extra entries. Fixes included respecting explicitly empty furniture,
distinguishing pre-paint and actual emphasis colors, distinguishing
column continuation from unbounded flow, preserving a half-percent
threshold at floating point precision and restoring automatic figure
labels and inline spacing. The same references then passed all 195
records, including 102 findings on the 100-page case.

Additional native tests cover truncated image headers, reassembly of
JPEG ICC chunks, file and callback metadata, clipped placements, white
overprint, extra rule checks, cancellation and non-ASCII offsets.
This is a gate for the tested page types. Die cuts, folds, relief, margin
notes, non-running master layers, comic art, table-cell media, text
labels on figures, colliding swatches and multiple page sizes need their
own production fixtures as those layout paths migrate. Preflight does
not certify a PDF or replace accessibility validation.

## Reading formats

Generate the four-page samples using the commands in
[BENCHMARKS.md](BENCHMARKS.md#reading-formats-on-retained-pages).
The second input is the unmodified Lantern project used by
`publication.py`. Both Rust editions validate with EPUBCheck 5.4.0
in reflowable and fixed mode. No errors, warnings or notices were
reported. The 1.x EPUB and HTML suites include 536 ordinary tests plus
36 separate Java-backed conformance tests.

```sh
(cd rust && cargo run --locked --release -p postext-engine --example reader_probe -- /tmp/reader-lantern --lantern)
python3 rust/migration/reader-diff.py /tmp/reader-js /tmp/reader-rust
python3 rust/migration/reader-diff.py "$LANTERN_HOST" /tmp/reader-lantern
for dir in /tmp/reader-rust /tmp/reader-lantern; do
  for book in flow fixed; do epubcheck "$dir/$book.epub"; done
done
```

The differential tool exits nonzero on any disagreement. It reads
the OPF and spine, checks navigation, selected metadata and chapter
semantics, and compares non-whitespace characters per fixed page
including hyphens. The flowing comparison ignores presentational list
markers and collapses whitespace in text. The Rust integration tests
also resolve every emitted local link, image and fragment, verify unique
IDs, and check note backlinks after a paragraph crosses a page boundary.

| Input | Reflowable matching / total | Fixed matching / total | Raw discrepancies |
| --- | ---: | ---: | --- |
| Read & learn | 45 / 46 | 21 / 25 | [report](results/reader/read.diff.txt) |
| The Lantern | 35 / 35 | 11 / 15 | [report](results/reader/lantern.diff.txt) |

The nine reported records have four causes.

* The authored external link stops before the period. Rust preserves
  this range. The 1.x flowing output includes the period in its anchor.
* The 1.x fixed landmark list calls the first page a cover. Both sample
  first pages contain chapter content. Rust supplies only the start
  landmark. This accounts for two positions per publication.
* Fixed Rust notes include a return link. This changes the backlink
  count and the text of the first page of Read & learn.
* The fixed reading layer places each Lantern float after its referring
  paragraph and omits running furniture. The host places floats and
  furniture after body text on both pages. Painting remains in physical
  order. The running text is present in the artwork.

These results do not certify every reading system, assistive technology,
specialized inline, script, font or resource type. The browser reader,
its controls and host-specific actions stay in the integration layer.
Neither parser parity nor an EPUBCheck pass alone implies full editorial
or accessibility parity. Retain the current public exports until those
gates are met.

## Assessment records, chapter counters and character grids

Use the project projection above as input. Each chapter starts with a
fresh counter state in this comparison. The native book API can also
carry counters between chapters. The standalone set covers aliases,
teacher mode, key omission, a non-interactive edition and two exercises
on one page.

```sh
python3 -c 'import json; [print(json.dumps(c)) for c in json.load(open("rust/migration/baseline/exercises.json"))["cases"]]' > "$out/sentinels"
for backend in wasm native; do
  POSTEXT_ENGINE="$backend" node rust/migration/exercises-corpus.mjs < "$out/reference" > "$out/chapters-$backend"
  cat "$out/sentinels" "$out/chapters-$backend" > "$out/assessment-$backend"
done
(cd rust && cargo build --locked -p postext-engine --example exercises_probe)
rust/target/debug/examples/exercises_probe < "$out/assessment-wasm" > "$out/assessment-rust"
for backend in wasm native; do
  python3 rust/migration/exercises-diff.py "$out/assessment-$backend" "$out/assessment-rust" -v
done
```

The probe checks all object keys, array order, values, missing fields,
points and digital projections. The absolute numeric tolerance is
1e-6 including geometry in points. The initial comparison exposed 550
record differences, including answer-box identifiers, palette defaults,
the list separator in the Arabic author key, Chinese numerals and ruby,
the inner width of callouts and character-grid geometry. The original
player emits a second set of slots when generating the worked solution
of an open question. Preserve these IDs at the interchange boundary.
Native grading, source and control queries see one response per prompt.

The [19 frozen cases](baseline/exercises.json) and 159 real chapters
exercise 1,044 records across twelve activity types. The
[comparison](results/assessment/records.json) tests semantic data and
the grid descriptors. It does not demonstrate physical page layout,
all authoring options or LMS playback. The host chapter probe registers
the CLI's EB Garamond and Open Sans faces. Both hosts estimate unregistered
faces at half an em per character. The independent assessment pass uses
this estimate for the matching-row wrapping check. The page pass shapes
printable content with the registered fonts.

`tests/grid.rs` checks [127 grid projections](baseline/grid.json) for
vertical and horizontal text, side columns, clamping, em gutters,
margins and line pitch. `tests/numerals.rs` checks 2,566 original outputs
from [39 counter series](baseline/numerals.json). The fixture skips
large repeated-M Roman expansions. The native formatter bounds these at
999,999 and falls back to decimal beyond that. Spelling out ordinals
and cardinals as words is a separate capability.

### Placed exercise controls

The native integration suite composes the frozen activity set and checks
that each printed board corresponds to the same logical row-major cells.
It verifies the lookup round trip for crossword, arithmetic, matching,
scramble and open-response controls and the move to a later page. It
also requires generated drawing commands and rejects an oversized puzzle.
The physical tests are native invariants. A separate per-pixel comparison
of all drawing styles is still outstanding. Printing an individual board
is limited to 100,000 cells. The semantic reader permits up to one million
cells and bounds the crossword search separately.

### Course packages

Build `postext`, `postext-epub` and `postext-scorm` and install the
matching addon for the second host. The baseline uses 1.149.1.

```sh
out=$(mktemp -d)
POSTEXT_ENGINE=wasm node rust/migration/scorm-host.mjs "$out/wasm"
POSTEXT_ENGINE=native node rust/migration/scorm-host.mjs "$out/addon"
node rust/migration/course-assets.mjs "$out/wasm/2004-reflowable.zip"
(cd rust && cargo run --locked --release -p postext-engine --features course --example course_probe -- "$out/rust")
python3 rust/migration/course-diff.py "$out/wasm" "$out/rust"
python3 rust/migration/course-diff.py "$out/addon" "$out/rust"
node rust/migration/course-player.mjs "$out/rust"
```

All four manifests validated via `xmllint --nonet`. The 1.2 schema
`ims_xml.xsd` declares the XML namespace as a default namespace.
libxml2 warns about the declaration and accepts the manifest. The XSD
bytes are unchanged from both original hosts. The comparison resolves
actual TOC anchors before comparing destination files and compares unit
order, content inventory completeness, weights, mastery rules, launch
data, response keys, grading records, control ids and player assets.
The first comparison revealed a one-pixel difference in viewport height.
The fixed reader now uses the rounded width to derive its scale on both
axes, matching the original 643 × 908 viewport.

The fixed second SCO prints page 3 where the two separate calls to
`buildDocument` in the baseline each start at 1. The native example
composes one book with a blank verso before the second chapter. The
comparator requires those exact labels and reports the difference. Native
fixed pages use SVG and logical HTML overlays. The original renders
positioned text in XHTML. Font files, internal ids, CSS, ZIP order,
timestamps and the underlying markup differ. See also the independent
[reading-format checks](#reading-formats).

The released player was run in a Node test double against all eight native
launch pages. It ignored a foreign key and reported failure, success,
suspend data, restoration and one finish for each simulated session.
The package itself was never executed in the native engine. The Rust
tests cover all 19 assessment sentinels in both layouts, shared pages,
independent SVG glyph definitions, invalid UTF-16 ranges, grouping,
script escaping, omitted answers, cancellation and repeated archive
identity. A keyless unit intentionally has neither a grading target
nor a score.

The [Moodle run](sandbox/README.md#checking-attempts-in-moodle-2823)
checks 1.2 and 2004, both layouts, a negative mark, a retry, suspending
and reopening, and isolation between activities on the same origin.
The player tests cover failed initialization and a quota failure during
replacement of a long answer. The current attempt keeps its counts
and drops the reference to the old value. Testing with other products
and assistive technology remains open.

### Standalone Rust SDK

Use a fresh destination outside the checkout. The release step takes
only workspace sources, registry dependencies, the SDK and the
documented data files. Run the package verifier before any upload.

```sh
out=$(mktemp -d)
export CARGO_TARGET_DIR="$out/target"
cargo run --manifest-path rust/Cargo.toml --locked -p postext-package-sdk -- "$out/sdk"
cargo package --manifest-path "$out/sdk/Cargo.toml"
cargo test --manifest-path "$out/sdk/Cargo.toml" --all-features --all-targets
cargo test --manifest-path "$out/sdk/Cargo.toml" --all-features --doc
RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$out/sdk/Cargo.toml" --no-deps --all-features
python3 rust/migration/sdk-check.py "$out"/target/package/postext-*.crate --release --samples "$out/native.json"
```

The legacy command tests still need the matching executable. Set
`POSTEXT_BIN` to select it explicitly. The Rust client check builds a
new application outside the checkout against three paths. The first
links the workspace engine with the local `core_maths` patch. The
second uses the developer SDK with registry dependencies. The third
extracts Cargo's actual archive and uses only that package and registry
dependencies. All three applications run with empty PATH and missing
home, temporary, cache and CLI paths. The verifier compares bytes and
reports the first mismatch. SHA-256 is only a compact record of a run.
Do not treat the diagnostic representation as a stable wire format.

On the M4, [all three produced identical 6,442,528 bytes](results/sdk/comparison.txt)
of data from the Lantern and a two-page exercise before and after a
paragraph edit. This includes pages with shaped runs, glyph positions,
source and selection maps, caret geometry, preflight, edit damage and
nine native export modes. The registry consumer was 12,013,920 bytes
including the optional faces, CPU renderer and course support. The
archive was about 4.1 MiB compressed. These are local results. The
four OS and architecture jobs and the post-publication registry test
remain independent release gates.

The staged archive includes the original tests and six OpenType
subsets plus IBM Plex Sans Arabic for the justification test. The
test helper locates the fixtures relative to the single registry
package or the original workspace crate. The notices shipped
with the archive include the [Unicode data licence](https://www.unicode.org/license.txt),
[Roboto Flex](https://raw.githubusercontent.com/google/fonts/main/ofl/robotoflex/OFL.txt)
and [Noto Color Emoji](https://raw.githubusercontent.com/google/fonts/main/ofl/notocoloremoji/OFL.txt)
alongside the repository's existing font, ICC and language notices.

### Native binary and report contract

Build as in [the benchmarks](BENCHMARKS.md#standalone-command-with-no-host-on-path).
The CLI uses no implicit JavaScript fallback. Its source and registry
builds run five integration cases with empty PATH. They check binary stdout
followed immediately by the JSON trailer, error codes, rejection of links
on extraction, deterministic packing, natural input order, chapter subsets,
automatic thumbnails, resource discovery, nested settings and duplicate
image output paths. The original Rust and Python command tests for version,
image, images, info, check and pack/unpack also pass against the executable.
The other commands stay on the original distribution by default.

```sh
cargo test --manifest-path packages/postext-rust/Cargo.toml --no-default-features --features cli --test native_cli
POSTEXT_BIN="$native" cargo test --manifest-path packages/postext-rust/Cargo.toml \
  --no-default-features --features cli --test commands -- version image images info check pack_unpack --exact
PYTHONPATH=packages/postext-python/src POSTEXT_BIN="$native" python3 -m pytest -q \
  packages/postext-python/tests/test_commands.py -k 'test_version or test_image or test_info or test_check or test_pack_unpack'
python3 rust/migration/command-diff.py /tmp/reference.json
python3 rust/migration/command-diff.py /tmp/candidate.json --command "$native"
python3 rust/migration/command-diff.py /tmp/candidate.json --compare /tmp/reference.json
```

Run the reference command with the built 1.149.1 JavaScript packages.
Captures require a new path and fail if any repeated report changes. The
comparator excludes backend name and timings and exits nonzero on any
remaining field difference. The first run exposed 34 missing records
each for contrast, cross-reference checks, reading order and composed-page
reflow. Eight layout digests differed, 23 warning arrays, 21 check counts
and two font substitution records. The Lantern's text and geometry hashes
matched for the full book and both pages, including the continuation
fragment in column two. The preflight diagnostic arrays, labels and
three exit policies matched. Keep the original reference unchanged.

Build-scoped chapter selection and configuration share all source buffers.
A save with reordered and omitted chapters matches the byte stream of
the corresponding complete edit. Legacy rule pins are recomputed from
source only upon opening, as in the original reader. The GFM image
resolver gives precedence to explicit resource IDs, then relative
filenames, then stems. Occurrences of one image can have different captions
and descriptions. Unresolved images are diagnosed and never loaded over
a network. Application and embedded fallback families cannot displace
a family explicitly supplied by the book.

### Named destinations and reference labels

`references.mjs` verifies the 62 checked-in locale templates and writes
31 **inputs** for the measured layout harness. The original WASM and
Node bindings agreed on 40 pages and 114 lines with no missing faces.
The first native run differed on all 31 documents. A printed heading
prefix was being used as an entire label, page numbers lost their
localized text, Pandoc prefixes could miss targets and the first heading
of a group snapped to the baseline grid too early. After correcting
resolution and the flow flags the same probe reported zero differences
in page, block and line records, including geometry and source ranges.
The test covers 16 locales, authored templates, unnumbered headings,
case, title and number overrides, forward references and page feedback.
It does not cover equation or statement numbering.

```sh
POSTEXT_ENGINE=wasm node rust/migration/references.mjs > "$work/refs"
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" node rust/migration/layout-host.mjs --stdin \
    < "$work/refs" > "$work/refs-$backend"
done
cmp "$work/refs-wasm" "$work/refs-native"
(cd rust && cargo run --locked -p postext-engine --example layout_probe < "$work/refs-wasm")
```

`Snapshot::reference_target` and `reference_targets` borrow the same
destination index used for composition. Exact names take precedence
over prefix aliases. A retained revision keeps its prior numbers and
titles after an edit. `tests/references.rs` checks the new revision
against a fresh composition and checks the old one independently.

### Native quality review

The native check adapter now consumes the same `Snapshot::review`
result a Rust editor receives. At this checkpoint all 34 check counts,
contrast reports, reading-order counts and cross-reference counts match
`baseline/commands.json`, as do the warning arrays and font records for
all 36 commands. The comparison includes 11 authored-reference warnings
and four reading-order warnings with named source files, exact lines and
the existing structured payload. The font tests distinguish requested
weights 300 and 600 from physical faces 400 and 700. All 14 contrast
cases pass, including a press-only ratio, low contrast on both media,
reversed text and an accepted exception. The 1.x interchange adapter
omits list marker runs from the text digest, represents an inline
resource by its reserved box and includes footnote definitions.

Four full layout digests remain distinct at this checkpoint, two with
a callout and two with an automatic picture cited in the opening
paragraph. The command fixture only tests ordinary flow for the reflow
array. It provides no evidence for template reflow. Named equation and
statement labels, all mixed-emphasis links, complete selections that
depend on excluded chapters, complex backgrounds and variable weight
interpolation still require separate evidence.

### Citation timing and closing floats

The 26-case `float_probe` now matches all 147 records with the same
input files as the initial measurement. A reference at the start of
a paragraph enters the queue after its line. Explicit openers can use
the head of a frame. Column notes reserve the bottom before floated
pictures. Closing stacks of full-width floats use the space beneath
the grid-rounded end of the last text band unless the edition opts out.
Intermediate pages and column-width pictures on multi-column pages keep
their existing reservations. Other float policies, especially complex
wrap contours and multi-page tables, are outside this comparison.
The original 36-command comparison now differs only on the two callout
layout digests. The Lantern, notes, interactive and paint comparisons
still have no differences.
### Native callout frames and the command layout digest

With the original `--boxes` inputs and their measured font files, the
release and debug layout probes now agree with 1.149.1 on 23 documents,
24 pages and 97 non-marker text lines. The initial Rust projection had
96 lines. None of the references changed. The comparison covers text,
UTF-16 extents, boxes, baseline, source index, column, justification,
tracking, breaks and page labels. It does not compare the hosted title
overlay itself. Native tests cover title painting, hit testing, nested
source addresses, column band boundaries, continuation headers, footnote
anchors, HTML accessibility and incremental edits versus fresh pagination.

The command differential now matches all 36 reports, including the
two remaining callout layout digests, against the same 108 reference
runs. Its comparison excludes engine version and elapsed time. It covers
the commands and scenarios in `command-diff.py`, not arbitrary 1.x input.
Custom callout designs, corner icons, shape wrapping, embedded column
fences, fixed and side placements, variable-width continuations and the
full set of list overrides need additional differential fixtures.

### In-process sessions in five runtimes

The [protocol replay](session-diff.mjs) compares the actual Node N-API
module with direct WASM in Node, the shared library through the Python
adapter, Chrome and a module Web Worker. It checks that WASM has no imports,
compares every JSON value including floating-point coordinates with no
tolerance, and compares every binary byte. The browser test intercepts all
navigation in a fresh origin, with no server. Build the [artifacts](../crates/session/README.md)
and the `postext` package before running the probe.

```sh
node rust/migration/session-diff.mjs "$wasm" "$addon" "$(command -v python3)" "$shared" --browser
```

The first run on the reference Mac matched in all five environments across
26 sessions, 205 replies and 690,336 raw result bytes per environment.
With manuscript-only editions, 27 sessions, 211 replies and 692,489
bytes per environment still match. This covers BRF and PEF before layout,
metadata overrides, failed exports and retained publication diagnostics.
The fixture set includes The Lantern, a virtual project, a multibyte edit,
23 frame cases, geometry with positioned glyphs, carets and selections,
stale edits, bad offsets, diagnostics and review, edited source and bundle,
both HTML and EPUB modes and SVG. Expected error codes, known text, page
counts, independent handles, closed handles, aliased buffers, memory growth
and reentrancy have separate assertions. The C executable also opens and
composes the project with an empty PATH. The workflow in
[../.github/workflows/rust.yml](../../.github/workflows/rust.yml) builds the
adapters and exercises the same paths on Linux.

Agreement here establishes consistency of the new clients. The independent
1.149.1 comparisons, accessibility checks, optional feature sets, asynchronous
cancellation and packaging for each target remain separate gates. The 1.x
JavaScript main exports and Python command client continue to work without
the additional artifacts.

### Scholarly reference gates

The two 1.149.1 host configurations produced identical records for all
78 cases, including all XML, figures, warnings, deposits and ZIP bytes.
The two default scholarly fixtures matched their committed originals.
Both Lantern XML files matched the independently captured Bun CLI files.
The eight official NLM grammars accepted 77 of the 78 outputs. Case 77
is The Lantern written as a JATS Publishing 1.4 article. Its `front`
contains only `article-meta`. The journal identifier and ISSN required
in `journal-meta` are absent from this book. Keep this failure visible.
The reference validation command intentionally returns nonzero. The
corresponding BITS book is valid. These are pre-migration observations,
independent of native writer coverage.

### Six-dot editions and native formulas

The native Rust release probe matched both original hosts on all 3,240
piece translations and all 125 book jobs. This compares code, effective
grade and dimensions, title, language, warnings and every BRF and PEF byte.
The public native CLI also reproduced both original Lantern files with
an empty executable search path, including the 1,771 byte BRF and the
6,987 byte PEF with the same date supplied explicitly. Unlike the Bun
command, the native CLI omits the PEF date unless supplied.

The [separate formula ledger](results/braille/formulas-loaded.json) records
all 75 exceptions by one-based input position, SHA-256 of mode, newline
and original TeX, occurrence count and failed fields. Run the
[probes](BENCHMARKS.md) to obtain the complete old and new records.
The comparison exits unsuccessfully while any difference remains.
These observations cover the 3,479 chapters of the parser corpus.

| Check | Unique expressions | Occurrences |
| --- | ---: | ---: |
| Parsed for inspection | 1,040 / 1,040 | 2,339 / 2,339 |
| Exact MathML, labels, non-Core elements and unknown macros | 1,038 | 2,335 |
| Exact Nemeth cells from that inspected tree | 997 | 2,273 |
| Exact Nemeth with the book writer's strict eligibility rule | 965 | 2,165 |

- Cases 257 and 258 use equation labels already seen in another language.
  The original host reported duplicate labels. Running just those two
  expressions in a fresh process for each original backend produced the
  same two MathML strings as Rust. No native state crosses these calls.
  The ordered reference remains unchanged.
- The 32 inputs with unknown macros retain the commands as marked text
  in inspection mode. The strict book writer instead transcribes the
  entire original TeX as literary text and warns. The eight other
  unsupported Nemeth cases (42, 46, 129, 380, 812–814 and 977) include
  Cyrillic, a long reaction arrow, a product sign, a double vertical line
  and a nested under-mark. Several of these signs disappeared in the
  original output. A silent omission is unacceptable.
- The remaining 33 differences include return-to-baseline indicators in
  nested scripts, functions and fractions, numeric mode near punctuation,
  placement of dots and under-marks, unit notation and whitespace in
  matrices and mixed text. Their first differing cells are in the ledger.
  The book comparison covers its own 55 inline and one display example only.

These counts are of the first writer, which was compared cell by cell with
the speech engine of 1.x. [Decision 431](DECISIONS.md#431-nemeth-braille-follows-the-code-and-not-the-speech-engine-of-1x)
replaced that comparison: the writer follows the Nemeth code, and each of the
508 differences with 1.x has its rule. A certified transcriber has still to
read those rules (#2773).

The integration suite further checks all 64 cell patterns, eight-dot
rejection, long words and pathological indentation, grade fallback,
front matter, literal XML escaping, unsupported TeX, 1,800 deterministic
generated inputs, recursion and size limits, cancellation and equivalence
between manuscript and snapshot exports.

### Bibliography input

Use [the 1.149.1 controls](BENCHMARKS.md#bibliography-input). The Rust
reader consumes only the source column. The diff checks every field,
ordered name list, warning message and UTF-16 position, retaining every
unequal pair and failing on missing records.

```sh
(cd rust && cargo build --locked --release -p postext-engine --example bibtex_probe)
PATH="" rust/target/release/examples/bibtex_probe < "$out/bib-wasm" > "$out/bib-rust" 2> "$out/bib-rust.json"
python3 rust/migration/bibtex-diff.py "$out/bib-wasm" "$out/bib-rust" "$out/bib-delta"
```

All 233 inputs matched. They cover 542 works and four recovery diagnostics.
A separate unit test confirms that the public reader eats the optional
space after an escaped symbol. Cases include malformed input, nested
braces, string concatenation, editorial suffixes, CJK names and accents.
The parser caps expanded field and diagnostic bytes at 16 MiB per source,
100,000 records and 4,096 diagnostics. The limits return typed failures.

The data reader does not establish parity for the citation style processor,
locator handling or locale-dependent bibliography formatting. Those remain
separate gates.

### Statement numbering

```sh
POSTEXT_ENGINE=wasm packages/postext-cli/node_modules/.bin/bun rust/migration/statements-host.ts "$projects" --chapter > "$out/stmt-chapter" 2> "$out/stmt-chapter-time"
(cd rust && cargo build --locked --release -p postext-engine --example statement_probe)
PATH="" rust/target/release/examples/statement_probe < "$out/stmt-chapter" > "$out/stmt-rust" 2> "$out/stmt-rust-time"
python3 rust/migration/statements-diff.py "$out/stmt-chapter" "$out/stmt-rust" "$out/stmt-delta"
```

All 485 destinations, 308 display equations including original, tagged
and resolved TeX, and 186 callout headings match across 45 documents.
Without `--chapter` the original standalone probe tokenizes the YAML header
as Markdown. Seven documents then disagree in **block ordinals only**,
by 1, 10 or 11 blocks. Both variants are reproducible. The chapter variant
uses `extractFrontmatter` as the original book pipeline does. Neither
variant changes a reference file.

Native tests also exercise proof labels and end marks through an edit,
a forward cross-chapter reference, a heading excluded from numbering,
a starting counter in Arabic digits, a repeated label on one formula,
nested aligned rows and empty counter levels. An inserted equation must
change the earlier printed reference and keep the old snapshot readable.
This verifies labels and text projection. The print composer still exposes
TeX in its specialized-content fallback until mathematical glyph placement
is available. A callout that opens without prose uses the heading area for
a run-in title. The legacy layout can insert a separate label paragraph.

### Native JATS, BITS and delivery packages

Run the [host control](scholarly-host.mjs) with `TZ=UTC` as above. From
the repository root, use a fresh path for each output.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-engine --example scholarly_probe
env PATH="" rust/target/release/examples/scholarly_probe --timings \
  < "$host" > "$native" 2> "$samples"
python3 rust/migration/scholarly-diff.py "$host" "$native" "$differences"
python3 rust/migration/scholarly-validate.py "$native" "$dtd_directory"
```

The Rust driver takes only the case selectors and export settings from
the control. It reopens the original files from the repository. It does
not import the reference XML, figures, archive members or warnings.
The first comparison found chapter-prefixed article labels and missing
links to glossary entries defined later. The shared outline now recognizes
article scope, respecting explicit book settings and custom templates.
The reader seeds definitions across the edition and retains the first
use's chapter, even when a host reads chapters out of order. An edit that
can change the glossary revisits dependent chapters.

The final debug and release runs agreed with the two hosted controls on
all 58 articles, 20 books, 71 warnings with paths, 78 image sidecars, six
complete packages and one Crossref deposit. The same 77 of 78 documents
passed the eight NLM grammars. Keep the known failure of case 77 above.
The deposit passed `xmllint --nonet --noout --schema` with the official
[5.3.1 XSD](https://www.crossref.org/schemas/crossref5.3.1.xsd) and its
22 transitive schemas resolved locally. Two MathML import locations cause
one redundant-import warning. No DOI request was sent.

Scope limits remain. The fixture processor uses citation-order numbers.
Full CSL rendering, other reference formats, exact locale-specific
collation (the current index uses folded Unicode with numeric sorting),
scientific notation outside the bounded TeX grammar and independent
validation of additional manuscript profiles need separate evidence.
Original companion files are compared exactly. TIFF and PNG conversion
have structure, pixel, budget and fallback tests, not byte parity across
arbitrary codecs. The original XML files remain unchanged.

### Native scholarly commands and adapters

The direct SDK command tests use an empty environment and PATH. The
Lantern JATS and BITS files and both loose SVGs matched the 1.149.1 CLI.
The article from the CLI with the fixture resource directory differed
from its citeproc-js control in seven XML lines. Three in-text citation
strings, two extra labels and two mixed citations reflect the numbered
fixture processor. The other lines matched. A requested PNG and TIFF of
the original 200 × 100 CSS pixel SVG were 625 × 313 pixels in both
implementations. ImageMagick normalized RMSE was 0.00405239 and 0.00280618
respectively. The original SVG was identical. Do not equate conversion
by resvg with exact raster parity with the host Canvas renderer.

The protocol replay now covers 29 sessions, 227 replies and 710,562 raw
result bytes per implementation. The addon, standalone WASM, Python
shared library, Chrome and module worker agree on all five paths,
including figure files, a local deposit, MECA, ZIP, JATS Archiving 1.3,
BITS 2.1, and BITS from composed pages. The replay starts with an empty
WASM import set. These checks complement the legacy writer comparisons.

### Native CSL and book extraction

The [native probe](../crates/engine/examples/csl_probe.rs) runs over
unmodified CSL-JSON and citations from the public adapter. A second mode
accepts only relative Markdown paths, style XML or its identifier, locale
and rendering options. This mode parses the sources itself. It receives
no known keys, normalized items, formatted results or selected IDs.

From the repository root, create the independent controls as described in
[the CSL benchmark](BENCHMARKS.md#csl-before-the-formatter-migration), then
use the same empty output directory and the following commands.

```sh
for backend in wasm native; do
  POSTEXT_ENGINE="$backend" node rust/migration/csl-books.mjs "$out/books-$backend"
done
cmp "$out/books-wasm" "$out/books-native"
cargo run --manifest-path rust/Cargo.toml --locked -p postext-engine --example csl_catalog
cargo build --manifest-path rust/Cargo.toml -p postext-engine --locked --release --example csl_probe
probe="$PWD/rust/target/release/examples/csl_probe"
check=rust/migration/csl-compare.py
env PATH="" "$probe" --timings <"$out/csl-wasm" >"$out/native" 2>"$out/timings"
python3 "$check" compare "$out/csl-wasm" "$out/native"
env PATH="" "$probe" <"$out/books-wasm" >"$out/formatted"
python3 "$check" compare "$out/books-wasm" "$out/formatted"
python3 "$check" sources "$out/books-wasm" | env PATH="" "$probe" --sources >"$out/parsed"
python3 "$check" compare --markdown "$out/books-wasm" "$out/parsed"
```

The first native pass matched 4,785 of 5,659 markers and 2,143 of 4,295
entries. The corrections include inherited group delimiters, sorting,
substitution, locale forms, date punctuation, repeated notes and rich
affixes. The current 508 controls agree on the entire result, including
entry order and attributes, HTML and whitespace, numbers and terms.

The additional [24 cookbook sources](csl-books.mjs) exercise 48 edition
and style selections. They include individual chapters, author-date,
numerical, note, warichu and custom styles. The controls retain the
Markdown parts in marker order and use the English part where a translated
part is absent. Graphics, separate resource captions and script-generated
text outside these Markdown parts are excluded. The initial result was
570/591 citations and 516/581 entries. All 48 now match from both input
paths. The independent parse also matches 583 full records, all cluster
fields including note positions and emphasized affixes, and selected IDs.

The processor retains a legacy no-printed-form marker when a repeated note
has no first number. `Output::empty_forms` identifies those clusters to
native consumers.

#### Generated citations and works

[csl-cases.mjs](csl-cases.mjs) writes citations and works from a seed, in
any of the 22 styles and 21 locales, with the values of 1.x. Its kinds are
names, titles, dates, types, numbers, clusters, repeated citations, works
that read the same, signs, and all of them at once. Two more kinds, `fields`
and `order`, give every field a hard value and the lists many authors who
are nearly the same. They are written only with `--only fields,order`. The
same command always gives the same file. The addon and the formatter need
no change.

```sh
node rust/migration/csl-cases.mjs "$out/cases" --seed 1 --count 2400
"$probe" <"$out/cases" >"$out/cases-native"
python3 "$check" differences "$out/cases" "$out/cases-native" --show 2
```

`differences` compares the letters and their formatting, however the tags
are nested. These five files are the last ones read. Two were written by a
second generator, which knows nothing of the first one, and look for hard
names, dates, numbers and signs.

| | Compared | Before | Now |
| --- | ---: | ---: | ---: |
| Cases that differ | 12,000 | 10,134 | 3,590 |
| Citations that differ | 97,238 | 27,833 | 4,204 |
| Works that differ | 75,247 | 25,227 | 3,220 |
| Lists in another order | 12,000 | 1,910 | 3 |

Every cause seen more than a few times was looked for and read. What is
left is in the table of faults of 1.x below, or in the open cases after it.
The differences were not all sorted one by one.

| Fault of 1.x | Why it is not copied |
| --- | --- |
| The prefix of a narrative citation is printed twice, before the author and in the brackets | The prefix is given once |
| A narrative citation loses the italics and quotation marks of a title that stands for the author | CSL formats the title in the same way everywhere |
| A work without author is joined to the next one with a comma, or with nothing, in the place of the semicolon of the style, and a narrative citation repeats "Anon" | The sign between works does not depend on their authors |
| A citation has the year alone after the work of another author, `(Ann 2020; Kim 2018; 2021)` | The year would be that of Kim |
| A numbered style writes `d’ Aubignac` with a space, `"van Happel"` with the quotes that keep the name whole, and "Gogh" for "van Gogh" in a sentence | Other citations of the same name are right |
| A numbered style changes "and" inside the name of an organisation, "Food et Drug Office" | It is part of the name |
| A citation with nothing to print has `[CSL STYLE ERROR: reference with no printed form.]` in the middle of a cluster | It is a message, not text. A note with nothing else keeps it, see above |
| MLA loses the opening bracket after a suppressed author, and GB/T 7714 prints `(; Doe)` | The brackets belong to the whole citation |
| Brackets in a field change the kind or the number of the brackets around it, `(1999].`, `(b]` | A bracket closes the one that was opened |
| "n.s. 4" is printed as "s. 4", and "S12–S19" as "S12–19" | The number loses letters that the author wrote |
| The first sign of a title is lost in styles with a column of numbers, ".NET" becomes "NET" | It is part of the title |
| A digit or a letter is glued to what follows, `20011` for "2001" and "1" | They are two numbers |
| A range has a hyphen in some places and a dash in others, "4a5-4a9" and "8n11564–8n1568" | Both are ranges |
| The second date of a range has brackets of its own, `(2019–(2021))`, or loses its hyphens or a space | The affixes of a date go once around the range (CSL 1.0.2) |
| SIST 02 leaves a bracket open | The style closes it |
| `<` and `>` of an address are escaped twice | The address does not work |
| ISO 690 numeric turns the italics of `<i>Isis</i> studies` inside out in some works and not in others | The style asks for italics around a title once |
| A letter after the year, or the initial that tells two authors apart, comes late or not at all where the other work is only in the list or is cited later | Every citation of a work needs the same form, that of the list |
| A work without need of a letter has one, or a work without a date has "b" | A letter only tells two works apart |
| GB/T 7714-2025 with a range of years never gets letters or given names | Two works read the same |
| ISO 690 and GOST put the letter of the year after the date of access or of an event too | The letter belongs to the year of the work |
| Names added to tell two works apart stay when they do not help, or are missing when they would | CSL 1.0.2 adds them only where they help |
| Works of one author are not together when one of them is cited later | The style sets them together |
| A person with only a given name is not in short citations | The person is the author |
| A comma follows a prefix that ends in a quotation, `He said “so.” , [2]` | Nobody wrote it |
| Rows of note numbers lose the sign between them in some places | The style gives the sign |
| `ibid.` is used after a citation with a place, or an empty one, in the same note, and the place is compared with that of the first work of the citation before | CSL 1.0.2 asks for the same place as the work just before |
| "AD" is printed only before the year 500 | CSL 1.0.2 gives it to years of fewer than four digits |
| `language: EN` is not English in GB/T 7714 | The name of a language has no case (BCP 47) |
| A word in raised letters or after nested quotes keeps its small letter in a title in capitals | The words around it have theirs |
| OSCOLA prints `——` for a title that is the same as the one before | The dash stands for the author |
| Two full stops, `Salt..` or `et al..`, and none in other works of the same style | One is enough |
| An entry moves to the next work when a work prints nothing (personal communications) | Each work has its own entry |
| "et al." of an English work is in the language of the book in some GB/T 7714 entries, and not in others | The two rules of 1.x change with the order of the works |
| A Greek capital keeps or loses its accent depending on the letters after it | Greek capitals have no accent |

These rare cases are open:

- a person with a family name alone, "de Saussure", who is first of several
  authors can stand in another place of the list than in 1.x (four of 550
  lists that were written to look for it);
- in Chicago, three works whose authors differ only in "Jane K.", "J.K." and
  "J K" can stand in another order;
- two people who differ only in "freiherr von" and "Von" are not told apart
  as in 1.x;
- two titles that differ only in their signs, such as «vie» and "vie :", can
  stand in another order;
- in GOST numeric, "p. 4" as the place of a time stamp keeps its "p.", and
  1.x prints a space.

[245 cases](csl-cases.json) with 1,212 citations and 884 works are stored
with the values of 1.x, and cover the corrected causes in all styles and
locales. The ones named `round2` come from the second generator. Write the
values again, or make a new file from any list of cases, with `--from`:

```sh
node rust/migration/csl-cases.mjs "$out/stored" --from rust/migration/csl-cases.json
cargo test --manifest-path rust/Cargo.toml --locked -p postext-engine --test csl_cases
```

#### The public CSL suite

[csl-suite.mjs](csl-suite.mjs) reads a copy of the test suite of the
Citation Style Language project. The suite has no licence file, so nothing
of it is stored here. Its text says that it is there to test processors,
and it was only run. Give the folder `processor-tests/humans` of a copy.

```sh
node rust/migration/csl-suite.mjs "$suite/processor-tests/humans" "$out/suite"
"$probe" <"$out/suite" >"$out/suite-native"
python3 "$check" suite "$out/suite" "$out/suite-native" --show 3
```

Of its 845 cases, 838 were run. Seven give the author or the place by hand,
which the public functions do not take.

| | Before | Now |
| --- | ---: | ---: |
| 1.x gives the result of the suite | 745 | 745 |
| The native processor gives it | 513 | 671 |
| Both processors write the same | 577 | 744 |
| Only the native processor gives it | 1 | 0 |

The 74 cases that only 1.x passes use parts of CSL that no style of the
catalog uses: citation labels, letters of the year that a style sets apart
from the date, names that take their form from the bibliography, counts
over several variables, quotation marks in the text of a style, and dates
that do not exist. Custom styles that use them can differ.

#### Citations around the processor

[Document cases](braille-citations.ts) and [page tests](../crates/engine/tests/citation_pages.rs)
have the values of 1.x for these points.

- A citation in a heading is printed as it is written, `[@key]`.
- `[@a][@b]` gives the two works by name, as 1.x reads it. With a space
  between them they are two citations.
- `@key` in the words of a link is text.
- A citation in a cell is printed as it is written, with its emphasis set.
- A last chapter without text gets a page for the list of works.
- Emphasis inside a citation, `[see *also* @key]`, does not end the emphasis
  of the sentence around it.
- A citation that prints nothing in its style, such as `[-@key]` in MLA,
  leaves nothing in the text.

1,500 whole books were written from a seed and read as braille by both
versions. They mix 22 styles and 16 languages, works in BibTeX, YAML and
JSON, headings, tables, notes, lists, boxes and quotations. 158 differ, all
by a fault of 1.x in the table above or by one of these:

- with numbers that begin again in each chapter, 1.x keeps the numbers and
  the order of the chapters before;
- 1.x loses a sign between the numbers of a note, or a bracket;
- 1.x prints the message `CSL STYLE ERROR` in the text;
- 1.x loses the italics or the quotation marks of a title in a sentence.

Random edits in and around citations, works and notes leave the pages of
the same text composed from nothing. 17,000 edits in six styles were made
with `random_edits_of_citations_match_a_fresh_book`.
[Random works and styles](../crates/engine/tests/csl_hostile.rs) must end
without a panic, and may not print an internal sign.

### CSL in JATS, BITS and the native CLI

The default scholarly control still loads the numbered test processor
and asserts the two original XML files. Run it again with `--configured`
to use the installed citeproc-js package, passing each fresh path only once.

```sh
out=$(mktemp -d)
for backend in wasm native; do
  TZ=UTC POSTEXT_ENGINE="$backend" node rust/migration/scholarly-host.mjs \
    "$out/$backend" --configured > "$out/$backend-times"
done
cmp "$out/wasm" "$out/native"
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-engine --example scholarly_probe
env PATH="" rust/target/release/examples/scholarly_probe --timings \
  < "$out/wasm" > "$out/rust" 2> "$out/rust-times"
python3 rust/migration/scholarly-diff.py "$out/wasm" "$out/rust" "$out/differences"
python3 rust/migration/scholarly-validate.py "$out/rust" "$dtd_directory"
```

All 164 configured records matched across both controls and Rust, including
101 articles, 63 books, 71 findings, 164 sidecars, six packages and the
local Crossref deposit. This covers all 22 catalog styles on the article
and book, five marker policies in three languages, chapter numbering,
localized citations and all three DOI policies. In the first extended run,
ten records had a spurious comma before Chinese 和 in a three-author list
and three used the page-layout title in JATS. Removing every such comma
regressed nine independent cases. The final rule respects an explicitly
requested delimiter for a pair of Latin-script names. The original 508
formatter and 48 book controls and the 78 numbered records still match.
The DTD run accepts 163 records. The remaining one is still case 77,
The Lantern without journal metadata. No metadata was synthesized.

The standalone command now emits the same article XML as the existing CLI
in all three figure modes, including the citation in the table caption,
with no executable search path. The earlier comparison of PNG and TIFF
image pixels still applies. The session command retains its numbered
default and accepts `scholarly.citationStyle = "configured"`.

### Placed citations and bibliography lists

```sh
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/layout-host.mjs --citation-pages > "$out/pages-$be"
done
cmp "$out/pages-wasm" "$out/pages-native"
cargo run --manifest-path rust/Cargo.toml --locked -p postext-engine --example layout_probe < "$out/pages-wasm"
cargo test --manifest-path rust/Cargo.toml --locked -p postext-engine --test citation_pages
```

The [20 input documents](citation-pages.mjs) now agree on all 24 pages and
138 lines in the layout probe. Compare with [ADR 031](DECISIONS.md) before
integration. The comparison covers generated and authored content ordinals,
boxes, logical line text, positions and widths. The first implementation
misplaced 77 lines due to bibliography spacing and collapsed 11 prefixed
citation groups differently. Inter-entry spacing in em uses the body size.
The final entry also contributes spacing. A prefix before the first number
does not break a collapsible sequence. The native source address remains
independent of the expanded ordinal in the 1.x exchange format.

Six direct tests exercise source mapping after a surrogate pair, placement,
reading order, mixed authored and generated notes, links, and replacement
across revisions. The formatter and scholarly controls still agree on
508 and 164 records respectively. These fixtures do not establish parity
for all possible float collisions or Japanese split-line notes. The latter
still require dedicated warichu geometry.

The expanded session replay now covers 50 sessions including these 20
placements. All 393 replies and 792,910 payload bytes were identical in
the Node addon, standalone WASM, Python calling the shared library, Chromium
and its Web Worker. The tests compare the native session protocol. The
separate layout comparison above uses the original TypeScript host.

### Inline boxes, spacing and source-preserving metadata

Before [ADR 033](DECISIONS.md), the native reader recognized the
inline object syntax but produced 18 lines with no boxes. All thirteen
documents differed. Both host backends produced 21 lines with 37 boxes.
The [control](chip-host.mjs) and [probe](../crates/engine/examples/chip_probe.rs)
now agree on each line's text, origin, width and baseline, plus each
box's style, label, advance, outside width, ascent, descent, padding,
border, radius and field name. Run the commands in [benchmarks](BENCHMARKS.md).
The native [tests](../crates/engine/tests/chips.rs) also cover border
curves, the full authored selection, blank fields, repeated labels and
missing glyphs. An object survives in the session run projection. Its
nested text uses real shaped glyphs in the drawing stream.

A separate PDF probe exposed a 0.04 pt displacement after the fi ligature
in *office*. Glyph advances now include spacing for each original grapheme
in the cluster. Potential hyphenation breaks are rejoined before shaping
on the general Unicode path as well. Test both composed and decomposed
accented prefixes. Ordinary Markdown links inherit the text color.
The reference color continues to apply to explicit references.

`Document::with_chapter_metadata` carries build-local fields through
edits and chapter selection by file identity. It leaves source bytes,
body offsets and packed files intact. Replaced fields lose their original
value ranges. An article's first folio follows its positive integral
`article.fpage` when allowed by the pinned settings. The effective
numbering format travels with each page. Regression tests cover first
folio overrides, invalid inputs, Roman labels and a save after reordering.

### Independent PDF comparison before switching hosts

After the [archival controls](BENCHMARKS.md#pdf-controls-before-the-native-writer),
run the two probes against separate directories (reference first).
The first uses Poppler. The second uses PyMuPDF and NumPy as test tools.

```sh
python3 rust/migration/pdf-diff.py "$control" "$candidate"
python3 rust/migration/pdf-paint.py "$control" "$candidate"
```

Poppler's structural dump prints indirect object numbers. Different
writers allocate objects in a different order. The default assigns an
ordinal at first use, retaining occurrence, sharing, order, nesting and
cardinality. Pass `--object-ids` to retain the literal numbers as well.
Words are compared on their original page to 0.001 pt. The second probe
checks outlines, page labels, boxes, attachment bytes, fields, links and
targets. It reports every non-identical 144 dpi RGB raster. Use
`--exact-pixels` to make a one-channel, one-step difference fail the run.

Keep the additional 1.149.1 host controls separate (`--extended`).
On those files veraPDF 1.28.2 passed 14 of 16 checks. Both 32 (A-4)
and 37 (A-2u) fail 6.3.3, test 2, on the checkbox's down appearance
`/AP /D`. The first native writer passes all 16. Its Poppler comparison
initially differs in word geometry for 10 of 14 cases, two plain text
readbacks, two structure trees and one URL list. The original host drops
the second destination in `[a](https://a.com)[b](https://b.com)`.
Keep the controls unchanged and describe each fix and retained difference.

### Existing PDF host correction (#2452)

The new checkbox test failed first on the public host (a down
appearance remained). Restricting the archival annotation dictionary
to the normal appearance leaves both Off and the custom on state 1
intact. The non-archival widget retains its down appearance. On rebuild,
both hosts again agreed byte for byte with each other. Relative to the
frozen 1.149.1 controls, only 32 and 37 changed. The 29 original and 16
additional profile checks all passed on the updated output. With veraPDF
enabled the package suite passed 1,020 tests with two skips.

### Adjacent link destinations (#2453)

The original [segment contract](../../packages/postext/src/vdt/segments.ts)
explicitly includes punctuation glued to a word. The missing second
destination of `[a](https://a.com)[b](https://b.com)` was a separate
defect in the host attribution pass. It kept only the first target.
The compatibility path now partitions that measured segment at its
second target and recomputes visual indices only for a split line.
The native engine retains both `GlyphRun::span` for authorship and
`GlyphRun::hyperlink_span` for activation. It measures the full word
before applying any link boundary coinciding with a discretionary break.
This removed a 0.032 pt difference at `before[word](https://example.org),`.

Only extended case 39 changed relative to the preceding checkbox fix.
Together the changes affect exactly three of the 37 original host PDFs.
Both updated hosts agree. The two adjacent targets in 39 now occupy
[36, 40.128] and [40.128, 44.784] pt on all three paths. The original
missing URL remains visible when comparing to the frozen control.
Check the new hit, RTL, HTML and PDF tests and the Rust interactive
suite. The latter also verifies the punctuation's own source extent.

### Interactive form values

`field-host.mjs` obtains normalized field definitions from the public
composition path and display strings from `formatFieldNumber`. The Rust
`field_probe` parses the Markdown and compares the typed field, parsed
calculation tree, distinct dependency order, flags, options and formatting.
All 22 field definitions and all 910 display strings match both controls
([replay instructions](BENCHMARKS.md)). The `forms` integration tests
also exercise bounded nesting, unknown operators, nonfinite operands
and negative rounding ties. Field evaluation takes a caller-provided
lookup function. It never evaluates source as code. PDF viewer actions
and appearance streams are separate publication checks.

### Rust PDF writer

Build the [native probe](BENCHMARKS.md#native-pdf-writer) and use the
same fresh host directories. Inputs are unchanged by this comparison.

```sh
python3 rust/migration/pdf-diff.py "$host" "$dest"
python3 rust/migration/pdf-paint.py "$host" "$dest"
python3 rust/migration/pdf-validate.py "$host/cases.ndjson" "$dest" "$verapdf"
```

The updated host pair agrees byte for byte. Debug and release native
exports agree byte for byte. There are 23 standard, 14 extended and
18 print controls, 57 pages altogether. All 55 documents match on the
structural observations, including word boxes rounded to 0.001 pt, text,
normalized tag trees, selected metadata, page labels, navigation,
annotation rectangles, field values and attachment payloads. Object
numbers, compression, font program internals, producer identifiers and
stream syntax are implementation dependent. The originals with the
pre-fix checkbox and link differences remain available through the
commits recorded above. The two independent tools expose raw object
IDs and exact pixels on request.

| Controls | Successful veraPDF 1.28.2 checks | Changed RGB pixels at 144 dpi | Largest per-page RMSE on [0,1] |
| --- | ---: | ---: | ---: |
| Standard | [29](results/pdf/standard-validators.ndjson) | [35,140 of 11,040,000](results/pdf/standard-pixels.ndjson) | 0.000698 |
| Extended | [16](results/pdf/extended-validators.ndjson) | [18,933 of 7,680,000](results/pdf/extended-pixels.ndjson) | 0.001557 |
| Print | [10](results/pdf/print-validators.ndjson) | [18,258 of 9,319,217](results/pdf/print-pixels.ndjson) | 0.000467 |

`--exact-pixels` still reports a difference on each page. The remaining
maximum absolute channel difference is 15/255. The observed residuals
are at glyph edges, thin rules, clipping and antialias boundaries. The
native streams use document pixel space under a DPI transform, embedded
subsets from a different subsetter and relative glyph positioning.
Unrounded floating-point matrices and font subsets differ. Preserve
the per-page observations. A low aggregate error cannot establish that
a glyph or a fine line is correct. The checks exposed a clipped final
line inside an AcroForm widget, joined table corners and a partially
inverted last scanline. Fixes use a compound widget clip, separate
butt-ended table rules and a points-based page ground and proof overlay.

These are checks of specific PDF/A and PDF/UA files. They confer no
blanket certification, particularly for PDF/X, colour separations,
human reading order, alternate text quality, assistive technology or
right-to-left speech ([#2417](https://github.com/drnachio/postext/issues/2417)).

The two-page Lantern is a second, independent PDF test using actual
bundled fonts, table and SVG. On the first run, all the explicitly named
archive profiles passed but the PDF/A-1a file failed PDF/UA-1 clause
7.18.3 because annotated pages omitted `/Tabs /S`. The writer emits this
key on tagged PDF 1.4 pages too. The repeat passed
[10 checks on six files](results/pdf/lantern-validators.ndjson) and the
55 control checks above. Reproduce in a fresh directory, with `native`
an absolute path to the Cargo CLI executable.

```sh
book=docs/examples/open-bundle/lantern.postext
for part in 1a 2u 3a
do
  env PATH='' SOURCE_DATE_EPOCH=1770000000 "$native" pdf "$book" --pdfa "$part" --pdfua 1 -o "$out/$part.pdf"
done
env PATH='' SOURCE_DATE_EPOCH=1770000000 "$native" pdf "$book" -o "$out/plain.pdf"
env PATH='' SOURCE_DATE_EPOCH=1770000000 "$native" pdf "$book" --pdfua 2 -o "$out/ua2.pdf"
env PATH='' SOURCE_DATE_EPOCH=1770000000 "$native" pdf "$book" --pdfa 4f --pdfua 2 \
  --set 'pdfGeneration.archive.attach=["source","config"]' -o "$out/4f.pdf"
for part in 1a 2u 3a 4f
do
  "$verapdf" --flavour "$part" "$out/$part.pdf"
done
"$verapdf" --flavour ua1 "$out/plain.pdf" "$out/1a.pdf" "$out/2u.pdf" "$out/3a.pdf"
"$verapdf" --flavour ua2 "$out/ua2.pdf" "$out/4f.pdf"
```

### Standalone SDK with PDF delivery

Repeat the [Cargo archive test](#standalone-rust-sdk) with the PDF-enabled
client. All three applications [returned 6,584,571 identical bytes](results/sdk/pdf-comparison.txt)
on the M4. This covers ten export modes, including the first native PDF
writer at 256d35f39. The local archive was 4,933,678 bytes. The archive
consumer was 17,931,552 bytes with default features disabled and the
publication, bundled fonts, raster, press profiles, course and PDF
variable-font features enabled. The [101 samples](results/sdk/pdf-native.json)
in this probe time the open, composition and HTML export of the Lantern
under CPU contention. They do not measure PDF export.

Cargo staged 367 files. All 153 test cases and five documentation examples
passed with the independent crate, including the JATS comparison using
the packaged article fixtures. Documentation built with warnings denied.
The local CLI suite includes companion PDF bytes in editorial delivery
packages and standalone PDF from Markdown or a bundle. The native example
ran with empty PATH and emitted 21,526 PDF bytes and 256,097 EPUB bytes
after a local edit. The command compatibility suite still uses the
matching legacy executable. No registry upload is needed for these checks.

### Shared publication sessions with PDF

Repeat the [five-runtime replay](#in-process-sessions-in-five-runtimes)
with the PDF feature enabled. The native Node reference, standalone WASM
in Node, C library through Python, Chromium and Web Worker agreed for
51 sessions, 405 responses and 1,651,999 raw binary bytes per environment.
The protocol asserts eight registration strokes, distinct trim and
sheet areas, a grayscale PDF/A-2u and UA-1 publication, PDF 2.0 with
A-4f and UA-2, a BITS companion identical to the standalone PDF, and
the PDF member of a JATS MECA archive. Other controls include failure
paths, persistent edits and Unicode positions. Validation of the
document profiles is separate from header and byte comparisons.

On macOS arm64 with Rust 1.99.0 the release module was 7,388,526 bytes,
the N-API artifact was 7,523,888 bytes and the shared C library was
7,102,288 bytes. These figures are for the standard session builds,
including PDF and excluding the optional image codecs, embedded faces,
variable font instancing, course runtime and press catalogue. They
are distinct from the original kernel module distributed with the
JavaScript API. WASM declared no imports. The standalone C11 example
opened the Lantern with empty PATH and reported two pages, two spreads,
one converged layout pass and no composition diagnostics.

### Vector art in PDF

Follow the [control run](BENCHMARKS.md#vector-artwork-controls) and
preserve both directories. Repeat with the current probe and run the
following checks. The strict pixel report intentionally fails on
observable differences. Use the other three commands independently.

```sh
python3 rust/migration/pdf-diff.py "$out/wasm" "$out/candidate"
python3 rust/migration/pdf-validate.py "$out/wasm/cases.ndjson" "$out/candidate" "$verapdf"
python3 rust/migration/pdf-vector.py "$out/wasm" "$out/raster" "$out/candidate" --require-reuse --check-samples
python3 rust/migration/pdf-paint.py "$out/wasm" "$out/candidate" --exact-pixels
```

* All 20 controls matched the structure reader. Figure tags include page
  references, block placement, bounds and a Unicode alternative. The
  text in 89 is selectable and matches the control reader's glyph
  positions within the existing tolerance. [39 machine checks passed](results/pdf/vector-validators.ndjson).
  The CLI's six Lantern variants also passed ten independent checks.
* [Art crops at 288 dpi](results/pdf/vector-art.ndjson) were identical
  for 12 pages, including all eight placements on 76. The eight pages
  share one form and no image stream. Eighteen documents use vector
  paths. A PDF/A-1 opacity group on 87 and a blur on 88 use the
  whole-image CPU fallback. Strict opacity and resource limits can
  reject a drawing instead. Text whose glyph order or font cannot be
  mapped for extraction can be outlined with a diagnostic.
* All [27 full pages](results/pdf/vector-pixels.ndjson) differ at least
  at some pixels. Distinguish the existing text antialiasing and edge
  differences from the larger paint differences in the art crops. On
  77, opacity applies once to the composited group. On 80 and 81 the
  normalized gradient is transformed with the bounding box. The host
  emitted a missing image for 84 and 88. The Rust writer keeps both.
  On the 23 specified interior samples, the largest channel error
  against independent color calculations was 3/255 (limit 4).
  These points cannot certify the entire surface. The later
  [comparison with librsvg](#vector-plates-against-librsvg-2454)
  covers whole plates and closed #2454. The other colours are a fault of 1.x
  ([#2768](https://github.com/drnachio/postext/issues/2768)).

### Editable Word manuscripts

Run the [Word controls](BENCHMARKS.md#word-publication-before-the-rust-writer)
and [native writer](BENCHMARKS.md#editable-word-repeat) in one fresh
directory. Keep all original packages and their observations. The
following commands use the actual shipped importer from `postext/word`.
They also examine the internal maps of styles, numbering, notes and
media that would disappear in an ordinary JSON serialization.

```sh
python3 rust/migration/word-package.py "$out/wasm" "$out/rust" --flow
node rust/migration/word-read.mjs "$out/wasm" "$out/rust" --flow --report
python3 rust/migration/word-edits.py "$out/wasm" "$out/rust" "$out/revised"
node rust/migration/word-read.mjs "$out/revised/host" "$out/revised/candidate" --report
mkdir "$out/office-rust"
profile=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve().as_uri())' "$out/profile-rust")
soffice -env:UserInstallation="$profile" --headless --norestore --convert-to pdf --outdir "$out/office-rust" "$out/rust"/*.docx
python3 rust/migration/word-paint.py "$out/wasm/cases.ndjson" "$out/office" "$out/office-rust" --flow --exact-pixels
```

* [40 neutral and styled files](results/word/flow.ndjson) agreed with
  the two host controls on model fields, successful reapplication with
  no changes, bookmarks, body element counts, text, part names, custom
  properties and the complete uncompressed export map. Each file has
  valid internal relationships and parseable XML. Native debug and
  release bytes agree. The ZIP encoders and XML layouts differ from
  those of the original writers.
* [42 independent edits](results/word/edits.ndjson) changed only visible
  Word text, leaving the original bookmarks, chapter snapshots and
  metadata untouched. Both sets returned the exact expected Markdown,
  including the surrounding markup and untouched chapters. The cases
  include note bodies, links, code, combining characters, text next to an
  equation, RTL text and the second chapter. Replacing the equation
  itself, tracked changes and conflicts require separate controls.
* [45 pages](results/word/flow-pixels.ndjson) matched pixel for pixel at
  144 dpi through LibreOffice 26.8.2.2 and MuPDF, with the same fonts on
  both paths. Earlier runs had 18 structural differences, then different
  style and list records. Even after the model matched, 26 pages painted
  differently. The final discrepancy was 144 twips of margin repeated
  between individual footnotes. The area separator already provides it.
  The original control files have not been changed.

The input settings here correspond to `buildDocument` directly. Projects
can add a palette and resource catalog and therefore yield a different
trace. The comparison caught part-opening margins that used factory
geometry instead of the selected page margins. Part typography now also
inherits body and list settings until overridden. The flow writer retains
the pipe table as editable source and reports it. This run does not
qualify embedded fonts, complex art, nested mixed lists, arbitrary
section designs, tracked revisions or Microsoft Word on another OS.

### Native Word import

Start with the [pre-migration Word reader controls](BENCHMARKS.md#word-reading-before-native-import).
Only the fixture id and optional original chapters reach the probe.
The native executable opens each package once for conversion, checks
both chapter policies and materializes the split project using the
regular in-memory provider. The independent comparator checks exact
Unicode data and list order. It never writes to the reference directory.

```sh
controls="$out/read-wasm"
cargo build --manifest-path rust/Cargo.toml --release --locked -p postext-engine --example word_import_probe
python3 rust/migration/word-return-diff.py "$controls" > "$out/word-inputs.ndjson"
PATH=/nonexistent rust/target/release/examples/word_import_probe "$controls" --bench \
  < "$out/word-inputs.ndjson" > "$out/word-rust.ndjson"
python3 rust/migration/word-return-diff.py "$controls" "$out/word-rust.ndjson" \
  --timings "$out/word-rust.json"
```

For the 116 packages in this set, the Rust reader reproduces all 334
top-level block counts, titles, authors, 116 single conversions and
129 split chapters. Picture ids, descriptions and member names,
table models, skipped picture lists and counts of suppressed heading
notes agree. This set contains only two image placements and one
native Word table. The [separate tests](../crates/engine/tests/word_read.rs)
cover merged and covered cells, external and shared picture references,
style overrides, inherited roles, both byte orders of UTF-16, DTD refusal,
package-relative names, explicit cancellation and independent budgets.
Reader support is for transitional WordprocessingML, the dialect emitted
here. General third-party fidelity, shapes, active content, all field
codes, embedded fonts and change tracking need separate evidence.

### Word review controls

Prior to native revision placement, freeze additional author operations
on current editable documents. Both original hosts must agree on every
projected return value before comparing the native result. The host
runner also adds the 14 historical template fixtures.

```sh
python3 rust/migration/word-reviews.py "$out/read-wasm" "$out/reviews"
for be in wasm native
do
  POSTEXT_ENGINE="$be" node rust/migration/word-return.mjs \
    "$out/reviews/semantic" "$out/reviews/formatted" "$out/review-$be" > "$out/review-$be.json"
done
diff -rq "$out/review-wasm" "$out/review-native"
```

The original implementations agreed on 24 operations in both designs,
48 additional cases. These include mixed local and incoming changes,
a previously applied change, removed and reordered chapters, a
supplementary character, decomposed accents, changes at word boundaries,
insertions, deletions, split runs, line and paragraph breaks, formatting,
a changed equation, math properties alone, an edit to a generated
reference, a tracked replacement and a comment after a local insertion.
The fixtures retain the original compressed source and map.

### Native Word revisions

The [reader probe](#native-word-import) compares revisions by default.
The `--visible-only` flag on the Python comparator isolates the original
conversion measurement. Repeat the command with `controls="$out/review-wasm"`
for the [extended inputs](#word-review-controls). The probe receives
case identifiers and the current chapter texts. Only the comparator
knows the expected changes, final book, comments and dispositions.

All 102 mapped returns in the first group and the additional 48 match.
They contain 84 change records, comprising 68 ordinary replacements,
six formatting changes, two paragraph edits, two tracked edits, four
conflicts and two protected labels. The two comment ranges also match.
The 14 older templates in each group exercise visible import only.
Repeating the operations on 40 native editable packages gave 130 exact
returns, including their 90 edited copies.

A separate LibreOffice 26.8.2.2 save of those 40 native exports in a
fresh profile produced zero mapped edits and zero review diagnostics.
Both readers agree on the visible result of each save. Four links
gained a trailing slash and two list sequences restarted in the visible
conversion compared to the initial packages. The original source
remained identical. [#2455](https://github.com/drnachio/postext/issues/2455)
tracks the explicit soft hyphen element. One unique renamed bookmark
may replace a missing original in a note. Surviving originals take
precedence over copies. The tests cover damaged and ambiguous anchors,
invalid offsets, field caches and boundaries inside surrogate pairs.

An independent whole-book comparison can capture packages during the
existing slow integration test. Use a fresh directory with several GiB
of free space. It contains complete manuscript text and must be treated
as private. Each JSON record is created only after all Word edits of
the corresponding book have passed the original round trip.

```sh
corpus=$(mktemp -d)
(cd packages/postext && WORD_CORPUS=1 WORD_CORPUS_RECORD="$corpus" \
  pnpm exec vitest run src/word/integration/corpus.test.ts)
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-engine --example word_corpus
PATH=/nonexistent rust/target/release/examples/word_corpus "$corpus" semantic \
  > "$out/semantic-returns.ndjson"
```

For the editable writer this yielded 664 books and 1,586 returns.
Every operation matched the original editor records. The probe also
checks source independently by applying the recorded word replacement
to the original chapter and comparing all chapters. The 12 guide
editions contain 768 historical offsets, each independently identified
by its own contiguous source address. Regenerating them after
[#2456](https://github.com/drnachio/postext/issues/2456) removed every
recovery and preserved all 115 results. The old packages were kept.

The first 634 page-positioned books (1,108 returns) also matched. The
raw map calls this variant `formatted`. Its labels can have repeated
paint addresses and its layout can change paragraph alignment at a
line boundary. Unverified painted characters are protected. Native
format reconstruction in this variant, arbitrary resource edits,
missing-map recovery, moved sections and all third-party Word
transformations remain outside this equivalence claim.

### Sequential Word stories

Use the [corpus recording](#native-word-revisions) with the `formatted`
prefix for the historical page-positioned writer. To reproduce
[#2457](https://github.com/drnachio/postext/issues/2457) independently
of enumeration order, find the JSON manifest named
`apps/web/public/presets/alf-layla/chapters/ar` with variant `formatted`
and pass its filename stem as the filter.

```sh
PATH=/nonexistent rust/target/release/examples/word_corpus \
  "$corpus" formatted-001299 --large > "$out/alf-layla-returns.ndjson"
```

One unchanged return and 45 independently edited copies of this
68-chapter facsimile matched, including every chapter and change record.
Add `--unchanged` for one pass. The explicit test policy allows 512 MiB
per entry and 24 million XML nodes. The same file continues to exceed
the default per-entry limit. [Timing and RSS](BENCHMARKS.md#sequential-zip-and-word-xml-batches)
include the single-run command.

[ZIP tests](../crates/compress/src/zip/reader.rs) exercise window edges,
short reads, incomplete entries, the 32 KiB dictionary, plain storage,
Huffman streams, CRC mismatches and both directions of a size mismatch.
The [input tests](../crates/engine/tests/word_read.rs) force cuts with
several buffer sizes and a single-tree control. They compare 1,200
multilingual paragraphs with entities, CDATA, comments and a BOM.
An invalid suffix, duplicate attribute, DTD, unbound namespace,
oversized child or exhausted aggregate node budget fails the operation.
[Review tests](../crates/engine/tests/word_review.rs) keep fields and
bookmarks open across batches. A field still open at the end of a
story blocks a mapped revision, even if the visible text can be read.

### Code listing controls before native placement

The 24 cases in [listings.mjs](./listings.mjs) exercise default and
custom listing styles, indentation, gaps, tab stops, Unicode clusters,
CRLF, empty rows, adjacent boxes, a 73-row split across three pages,
titles, borders, a gutter and wrap, clip and shrink policies. The harness
registers the checked-in JetBrains Mono regular and bold files as the
Source Code Pro family on both sides. That is a test alias, never a
change to a user's font registration. All cases report empty missing
face lists from the current host.

```sh
out=$(mktemp -d)
for be in wasm native; do
  POSTEXT_ENGINE="$be" node rust/migration/layout-host.mjs --listings \
    > "$out/$be" 2> "$out/$be.log"
done
cmp "$out/wasm" "$out/native"
(cd rust && cargo build --locked --release -p postext-engine --example layout_probe)
env PATH='' "$PWD/rust/target/release/examples/layout_probe" --listings \
  < "$out/wasm" > "$out/differences"
```

On 1.149.1 the two host streams compare byte for byte. The 26,062-byte
stream has SHA-256 `56177a0edc529bb8849e8d35b838a8568490c085c67fdde599a9d19a4c3ffcd6`.
It contains 27 pages, 64 frame or block records and 149 lines. The
initial direct engine diverged on every document, with 144 line records,
57 block records and 6 spacing records different. It painted only 145
lines. These are counts of divergent array positions, including any
shift following a missing entry. The existing matcher checks source
intervals, content and frame ordinals, rectangles, baseline, hyphen
flags, tracking and justification ratios. It does not check syntax
highlighting, painted continuation marks or line-number glyphs.

Use `--listings-bench` on the host and `--listings --bench` on the
native probe to measure 101 compositions after five warmups. Native
timings are printed only for documents passing the projection. Keep
the host measurement files separate from the JSON controls.

### Native listing geometry

The same 26,062-byte reference, without edits, now matches in 24/24
cases, 27 pages, 64 frame or block records and 149 lines. The release
probe runs with an empty executable search path. Both original hosts
reproduced the recorded stream during the timing repeat. Rebuild the
probe and use the exact procedure above.

[Integration tests](../crates/engine/tests/listings.rs) cover negative
numbers, title and line bands, CRLF and blank line carets, wrap and clip
ranges, tabs, non-BMP and combining clusters, a row crossing multiple
pages, cache invalidation when just the starting number changes and
agreement with a cold recompose. The generated frame is not a second
reading-order item or a second link destination. Fixed and reflowable
HTML retain the listing title and exclude the gutter from selectable
text. The tagged PDF structure treats generated numbers and wrap signs
as artifacts. No claim about token classification, code callouts,
vertical listings or pixel identity follows from the line projection.
### Syntax highlighting and UTF-16 boundaries

The original 595-case [host control](./code-tokens.mjs) remains the
reference recorded in [the baseline](./BENCHMARKS.md). In #2460, the
HTML attribute scanner produced separate punctuation tokens for the
two halves of a supplementary character. This makes encoding an
individual run lossy. The corrected host uses Unicode matching on that
single fallback. Only records 375 and 400 change. Joining adjacent
high- and low-surrogate punctuation tokens in the original accounts for
the entire difference. The corrected stream has 270,898 bytes and
SHA-256 `a5c7907f684bcd1c2d7bd28469e55d14e06d24d845b19987b4823b905841ddfe`.

Extending the same seeded generator from 48 to 1,500 cases per language
produces 15,115 records. Exactly 97 pairs in 75 HTML cases need that
join. All other fields, text, line breaks and classifications agree.
The regression test also covers XML and consecutive supplementary
scalars. Retain the distinct pre-fix control when checking a new scanner.
### Listing styles on the page

Run `POSTEXT_ENGINE=wasm node rust/migration/layout-host.mjs --listings-ink`
and repeat with `native`. Feed a saved control to `layout_probe --listings`
as for the listing geometry check. Compare each visible segment's exact
text, advance (hundredths of a pixel), weight, slant and RGB value.
Generated continuation labels are separate marker lines in Rust. Project
their actual reserved advance, including the space before the first
authored glyph. Keep the older geometry control intact.

Both pre-port hosts produced identical streams of 23,890 bytes with
SHA-256 `97c880a7b71242130646ddb855757f57727e25aeb35c9e66391d88a324a426d6`,
20 documents, 20 pages, 51 lines, 241 segments and no unmeasured faces.
The Rust composition before token styling differs on 45 segment lists
in 18 documents. No page, line, spacing or frame projection differs.
The unregistered language and explicitly disabled highlighting match.
The test includes all nine grammars, token overrides, tabs, multi-line
strings, comments, labels, shrinking, clipping and wrapped lines.

### Native token and style parity

Capture separate streams using `code-tokens.mjs` with no switch,
`--stress` and `--extended` under both hosts. Check the engine kind
and compare bytes with the corrected TypeScript controls from before
the port, retaining the two explicit corrections in #2460 above. Use
[the Rust probe](../crates/engine/examples/token_probe.rs) on the same
streams to check both typed UTF-8 slices and staged UTF-16 boundaries.

| Stream | Cases | Highlighted | Bytes | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| Default | 595 | 537 | 270,898 | `a5c7907f684bcd1c2d7bd28469e55d14e06d24d845b19987b4823b905841ddfe` |
| Stress | 15,115 | 13,605 | 6,396,738 | `11388e8806286cecaf01606d335080a70be01dcb53b5327c93cb8b5560b69116` |
| Extended | 7,795 | 7,017 | 4,086,123 | `cb88e86fb4428bcc77c3670058094e31d63443fa19beb27eca7447a5cfef3d6d` |

All six public streams match and all three inputs pass both paths in
the Rust probe. The suites overlap. The original 20 ink documents now
have zero differences across all 241 projected segments, including the
advance between a generated continuation marker and the first visible
glyph. Both rebuilt hosts reproduce the original ink stream byte for
byte. The public API still honors registered highlighters and supports
an older addon or an unavailable synchronous instance. A name inherited
from JavaScript's object prototype is not a built-in language.

### Whole Word corpus and split review ranges

Run the [recording procedure](#native-word-revisions) from a checkout
with the historical packages. Replay the two writer variants in order,
including unedited documents, with the larger test-only story limits.

```sh
PATH=/nonexistent rust/target/release/examples/word_corpus \
  "$corpus" '' --large > "$out/all-returns.ndjson"
```

| Historical writer | Books | Chapters | Edited copies | Change records | DOCX files | Bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Semantic | 664 | 1,664 | 922 | 923 | 1,586 | 1,553,966,591 |
| Formatted (page positioned) | 664 | 1,664 | 914 | 914 | 1,578 | 2,705,902,383 |

These are the same 12 guide editions, 622 recipes and 30 showcases
per writer. One semantic copy reports two changes. The original host
completed and recorded all books with zero content problems. The single
30-showcase formatted Vitest group exceeded its 30-minute wall limit
under shared load. Its timing failure is separate from the comparisons
below. No missing or failed recording is counted as a pass.

Re-ran the unchanged formatted showcase test with one Vitest worker
and `WORD_CORPUS_ONLY` set to each of the 11 showcase folder prefixes,
splitting `hongloumeng/chapters/` by `en`, `zh-Hans` and `zh-Hant`.
All 13 groups passed within the original limit, covering the same 30
editions. The first Arabic retry also timed out during contention.
Its isolated rerun took 647.74 seconds and reported 68 chapters,
45 word edits, 23 chapters without an editable prose paragraph and
zero problems. These retries did not replace the original recordings.

The first native replay returned the exact final chapter texts but
missed three change ranges in the two Chinese editions of Hongloumeng.
A word crossed two text boxes. Expected versus initial UTF-16 ranges
were [4751,4757) vs [4751,4754), [5638,5648) vs [5642,5648), and
[2841,2846) vs [2841,2844). The engine now compares consecutive parts
of a logical block in part order before detecting changes. A missing
part or a change of target, role or block ends that comparison. Offset
maps, equations, comments and tracked edits move with the parts.

All 3,164 native returns now agree on chapter content, change records,
changed state and diagnostics with the same saved files. The 768 known
offset recoveries on the twelve original editable guide copies remain
visible. The explicit test policy peaked at 740,769,792 resident bytes
on the reference Mac. The 150 smaller historical returns and the 130
returns on native writer output also still agree. This checks importing
the recorded Word files, independently of native export coverage.

On 31 December a fresh recording from the checkout ran the same two
variants with one Vitest case per showcase and the original timeout.
All 64 cases passed in 3,849 seconds, with 1,664 chapters per variant
and the same 922 and 914 edited copies. The native reader with
`--large` accepted every unchanged and edited return. This run covers
1,586 semantic files (1,576,921,899 bytes) and 1,578 formatted files
(2,706,000,102 bytes). The two recordings remain separate. The five
files opened by desktop Word are described in the
[application checks](desktop/README.md).

### Fixed Word pages and pictures

Use the [original inputs](#editable-word-manuscripts) and a second run
of `word-host.mjs` with `--media` for the separate [picture controls](BENCHMARKS.md#word-pictures-before-embedding-them-in-native-exports).
Keep the snapshots before #2458 and #2461. Use distinct directories
for the fixes. Each variant is still inspected with the original JS
reader and apply API. For example, from a built checkout:

```sh
POSTEXT_ENGINE=wasm node rust/migration/word-host.mjs "$out/pictures" --media > "$out/host.json"
cargo build --manifest-path rust/Cargo.toml --release --locked --all-features -p postext-engine --example word_probe
PATH=/nonexistent rust/target/release/examples/word_probe "$out/native" --bench \
  < "$out/pictures/cases.ndjson" > "$out/native.json"
python3 rust/migration/word-package.py "$out/pictures" "$out/native"
python3 rust/migration/word-pictures.py "$out/pictures" "$out/native" "$out/host.json" "$out/native.json"
mkdir "$out/import"
node rust/migration/word-read.mjs "$out/pictures" "$out/native" "$out/import"
```

The strict reader comparison retains six PNG byte differences. The
[Pillow check](word-pictures.py) separately verifies the file parts,
relationships, alt text, inline and fixed placement dimensions, crops
and decoded fallback pixels. Do not ignore other reader differences.
All 27 packages match the corrected structural, source-map and warning
projections. Thirty pictures use 27 byte-identical source parts and six
PNG previews with 6,615,000 identical RGBA pixels. Each pair of duplicate
resources shares one image part. The original invalid bitmap cases are
the two exceptions described in #2461. Without a rasterizer the original
facsimile fallback decoded to blue with alpha 127. After #2462 both
writers give alpha zero and a warning.

Render both sets independently with LibreOffice 26.8.2.2 in separate
profiles and use `word-paint.py --exact-pixels` as above. The first
flow implementation differed on 18 pages despite matching drawing
records. Caption paragraph spacing and leading explained the differences.
All 27 pages now agree in size, extracted text and every pixel at 144 dpi.

The original 60 general files give 60 unchanged returns from the JS
reader and 68 pages with the same dimensions. The terminal note marker
correction in #2458 accounts for the two changed map offsets in one file.
With that correction 59 of 60 package projections and 67 of 68 rendered
pages match. The remaining `formula-facsimile` case paints positioned
vectors and reserves nonbreaking spaces in the host. This Rust revision
uses Office Math inline and retains the display source. Its map, text,
drawings and ink differ. No such exception is needed for either flow
design in this set. This comparison does not certify third-party font
substitution or general editing of an embedded resource.

The [native tests](../crates/engine/tests/word_pages.rs) exercise
multi-volume page sections, privacy, cancellation, limits, independent
labels, image deduplication, UTF-16 boundaries within marked captions,
stale media declarations, invalid SVG, and both feature configurations.

### Word session protocol

The protocol test first failed on absent format discovery. With ADR
044 it verifies the two flow exports before composition, stable bytes
after composition, new review packages after an edit, malformed options,
private-source removal and the layout guard. Raw binary comparisons in
`session-diff.mjs` cover review IDs, an explicitly clean copy and request
recovery. WASM without imports, Python via the native library, Chromium
and its Worker agreed with the N-API session on 52 sessions, 417 replies
and 1,691,560 binary bytes per host. The fixture uses registered,
nonredistributable faces. Independent Python ZIP reads also checked the
actual absence of custom properties and review parts. This does not test
whether a particular Office application will honor an embedded face.

### Implicit figures and editable table cells

For the additional controls run the [Word host](word-host.mjs) with
`--tables` instead of `--media`, pipe its `cases.ndjson` into the same
Rust probe and run the [package](word-package.py), [legacy reader](word-read.mjs)
and [rendered page](word-paint.py) checks without changing the controls.
The initial 42 outputs stayed identical after adding the automatic
picture control for the three designs. The WASM and N-API accelerators
agreed on all 45 outputs.

The first native table implementation matched 30/30 logical outputs
and 14/15 positioned outputs in the package checks. It restored the
Lantern table, picture, chapter numbers and source targets. The
independent 1.x reader returned all 45 chapters unchanged. LibreOffice
26.8.2.2 rendered the same page counts and sizes, 44/45 with identical
text and pixels. A split solid background over three fractional widths
had the same pixels but an extra vector rectangle. Merging at the
existing coordinate tolerance also removed the structural difference.
`tbl-markup-facsimile` exposed missing inline formatting, a formula
and a note in the native page model. None of these are differences
in the original source text, which is why the reader alone is insufficient.

### Named tables, resource text and pictures in cells

Repeat the [package and independent page comparisons](#fixed-word-pages-and-pictures)
with `--cells` and `--rules` in place of `--media`, using new output
directories for each group. Run `word-pictures.py` on the two directories
from `--rules`. Check warning lists separately. They are intentionally
strict and the current native warning delta is described below.

With 1.149.1 controls and the new placement code, all 30 resource-text
files and all 54 table-style files match the checked OOXML properties,
bookmarks, drawing positions, cell grid and source map. LibreOffice
26.8.2.2 rendered the same 84 pages, text and pixels at 144 dpi. The
1.x reviewer returned all 84 sources unchanged. The six SVG fallback
PNGs have different compressed bytes. The independent Pillow check
compared 2,736,250 decoded RGBA pixels and all 12 original media parts
exactly. The legacy reader's six binary differences stay visible.

The logical Rust writers additionally report `missing-resource` for a
cell naming an absent image. Both produce the same editable text as
1.x in that cell. On the original 45 cases the native logical writers
also report `docxPipeTable` for literal pipe-table markup. Keep these
warning differences separate from the page comparison. Inline markup,
links and the closing note now agree on the mixed fixed table. Its
mathematical representation still differs from the original anchored
illustration, which also reports `svg-raster-failed` in the 1.x writer.
These checks do not certify every mathematical expression, table
fragmentation across pages, mirrored tables or visual rendering by
every Word client.

## Closing column balance and explicit column counts

Generate fresh references in a temporary directory. The native Node
addon in this comparison still uses the 1.x coordinator. The executable
calls the Rust engine directly and checks page geometry, line geometry,
source offsets, block content and spacing as well as the ordered set of
column count diagnostics using the public `formatWarning` formatter.

```sh
out=$(mktemp -d)
node rust/migration/closing-columns.mjs > "$out/inputs"
for host in wasm native; do
  POSTEXT_ENGINE="$host" node rust/migration/layout-host.mjs --stdin --column-warnings \
    < "$out/inputs" > "$out/$host" 2> "$out/$host.log"
done
cmp "$out/wasm" "$out/native"
(cd rust && cargo build --locked --release -p postext-engine --example layout_probe)
env PATH='' rust/target/release/examples/layout_probe < "$out/wasm"
```

Both 1.x hosts agree on 363 documents, 363 pages and 3,150 lines.
Direct Rust also agrees. The first 345 cases exercise heading groups,
a title after prose, hard breaks, different widow minima and trailing
balance. Before the correction 225 of those differed. A balancing trial
must keep a heading with its successor even when the heading would start
an empty column. The initial cut includes collapsed before-space. Retry
up to three additional grid rows when a heading makes fit non-monotone.
Retain the original flow if no admissible cap succeeds.

The final 18 cases include lower and upper limits, fractions, malformed
settings, a heading override and an unused count. `double` is separate
from `multiple`. The latter rounds and clamps to 3–8 even for 999999,
which used to be rejected by Rust. Preserve the input value and report
`columnCountClamped`. A gutter that leaves no usable frame is still a
configuration error. These cases check reporting for a heading-specific
override. They do not prove all mid-page layout switches or asymmetric
float reservations.

## Word command, authorized faces and fitted runs

Use the protocol in [Word command and embedded font baseline](BENCHMARKS.md#word-command-and-embedded-font-baseline).
Require a new directory per build and keep the original exports. The
comparator checks the actual fonts and GUIDs by family and style,
relationships, hyperlink extents, text, table counts, review targets,
source Markdown, media names and unmodified resource snapshots. For an
independent render, generate the input list and use a separate user
profile per writer. The following commands assume `soffice`, PyMuPDF and
NumPy are available. They are test dependencies only.

```sh
python3 - "$out/wasm" > "$out/paint-cases" <<'PY'
from pathlib import Path
import json, sys
for file in sorted(Path(sys.argv[1]).glob("*.docx")):
    print(json.dumps(dict(id=file.stem, variant=file.stem.split("-")[1])))
PY
for host in wasm rust; do
  mkdir "$out/$host-pages"
  profile=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve().as_uri())' "$out/$host-profile")
  soffice -env:UserInstallation="$profile" --headless --norestore --convert-to pdf \
    --outdir "$out/$host-pages" "$out/$host"/*.docx
done
python3 rust/migration/word-paint.py "$out/paint-cases" "$out/wasm-pages" "$out/rust-pages" --exact-pixels
```

On LibreOffice 26.8.2.2 all 18 pages of the 12 documents now agree in
size, extracted text and every rendered pixel at 144 dpi. At the start
of fitting, 13 pages differed visually and four in extracted text.
The last 127 changed pixels came from splitting one hyperlink at a
tracking adjustment. Compare the relationship and its full text even
where the runs have different properties. The 34 embedded face parts
are identical to the authorized references. Semantic files embed none.
After the table coordinate changes the independent 54 rule and 30 rich
cell documents still match exactly. The separate 45-case suite still
has one mathematical illustration difference.

Strict package comparison continues to flag six Lantern resource
snapshots. The original CLI synthesizes `createdAt` and `updatedAt`
for both `hours` and `lantern` from the wall clock. Even the two 1.x
references differ. Rust preserves their absence and preserves original
dates when supplied. No other compared field differs. Keep the warning
vocabularies separate too. On the short facsimile the 1.x CLI reports
both a located and an aggregate fallback warning for the lantern
character, whereas Rust reports a single missing-glyph finding with
the source span. A passing render does not imply matching diagnostics,
equivalence in all other Word clients or full review parity.

## Named Word imports and returned reviews

The [inspection and conversion protocol](BENCHMARKS.md#native-word-inspection-and-conversion)
uses real Word documents and both existing hosts. Each of the 11
quality and tracking projections matched. For all 11 conversions the
manifest values, exact non-manifest file contents, ordered findings,
tracking, chapter count and warnings matched. ZIP compression differs.
These cases disable the optional cover. The native CLI test checks that
the default cover is a readable JPEG separately.

Use a new directory per run. Generate DOCX with both writers and edit
only visible Word runs, keeping source snapshots and bookmarks intact.
Run each return through the existing command on both hosts and the native
command. The script creates disposable copies of the original project for
every case. It compares the dry run, the actual save and a second dry run.

```sh
rev=$(mktemp -d)
tool=rust/migration/word-revise.py
python3 "$tool" generate "$legacy" wasm "$rev/wasm-input"
python3 "$tool" generate "$rust_cli" rust "$rev/rust-input"
for origin in wasm rust; do
  for host in wasm native rust; do
    exe=$legacy
    if [ "$host" = rust ]; then exe=$rust_cli; fi
    python3 "$tool" record "$exe" "$host" "$rev/$origin-input" "$rev/$origin-$host"
  done
  for host in native rust; do
    python3 "$tool" compare "$rev/$origin-wasm" "$rev/$origin-$host"
  done
done
```

48 returns per host, 24 per writer, three designs. The 1.x hosts agree.
Initially all six returns on a chapter with a byte-order mark differed
by one code unit in both reported offsets. The Word CLI now consumes
the mark for comparison and restores it on save, matching the public
command. The native source API continues to index the original text
exactly. All 48 command cases now match, including diffs, chapter bytes,
edit status and location, book, variant and writer identities. A change
that overlaps an author's edit is reported with status 3 while a separate
compatible change still lands. A second dry run preserves the files.
Enclosed book paths, unused translations and binary attachments survive.

These controls cover Markdown review with a valid map. They do not prove
reconstruction after loss of the map, review of every resource field,
or real application behavior in all versions of Word or Google Docs.

### Review of resource fields

Run [the resource controls](BENCHMARKS.md#returned-word-resource-edits-before-native-merging).
All 30 comparisons now agree across the legacy WASM and addon commands
and the native Rust command. Check exit status, individual edits, origins,
reasons, old and new values, warnings, diff, file set and bytes after saving,
then repeat against the saved project. Compare Markdown, manifest and
resources.json separately. Preserve the BOM, indentation and trailing
newline of JSON edited through the command. An untouched attachment
must survive in a nested project. No loose edit derives a disk path from
a Word relationship.

* The normal correction applies five edits from four visible Word runs.
  A second dry run proposes none.
* In the concurrent prefix case the first command keeps “In Autumn”
  after applying “Winter” → “Autumn”. All three hosts report a conflict
  on the **second** dry run for cell 1,0 (`changed-since-export`, exit 3).
  This existing behavior remains visible across all three Word designs.
* Missing assets and missing fields have separate fixtures. A missing
  target must never turn into a new table row or a change to the chapter.
* Edition tests include a shared resource, inherited and local tables,
  alternate wording and a language without a pre-existing override. The
  Rust document API creates a layer for that last translation even if
  the command reference would have modified a shared value. A book with
  no stated home and an explicitly selected language does not grant that
  language ownership of the shared value.

This comparison covers returned text in known fields. It does not certify
stale maps, reconstructed labels, unknown cell payloads or arbitrary
changes to the structure of a Word table.

### Field geometry

The [geometry probe](BENCHMARKS.md#cursor-positions-inside-a-field)
measures each occurrence in the public VDT. Check field and line IDs,
authored interval, page, advance box, baseline, ownership of the center,
chapter caret, physical stroke and valid offsets. The comparator still
fails on one inline formula width and two chapter result differences.
A dedicated field hit and the compatibility chapter hit are separate
observations.

The [Rust tests](../crates/engine/tests/resource_geometry.rs) cover
markup delimiters, links, automatic numbering, ligatures, combining
marks, a surrogate pair, a ZWJ sequence, two directional edges at one
byte, clipping repeated placements by page, horizontal text in a vertical
book and rejecting a point in cell padding. A compact row with a merged
cell failed before preserving the source index independently of the
grid index. The test edits the next visible cell in both a dense and a
compact row and composes again. Physical placement of vertical and
turned objects is a separate differential check.

### Physical resource placement and source hits

Run the [placement baseline](BENCHMARKS.md#placed-resource-frames-before-sizing-and-turns)
both with `--placement` and with `--placement --turns`. Omit
`--compose` for the second corpus. The 1.x geometry probe composes each
story, maps the resource through its local frame and the page flow,
then asks the public chapter and segment lookup APIs about the physical
line center. The raw advance of a line is distinct from its justified
body width. Generated labels come from the reference segment metadata.
They cannot acquire a source caret from the text of the next line.

Both legacy backends agree on 120 placements and 72 additional turns.
The latter cover a resource alone, before, after or between paragraphs,
after a forced break and before text that continues to another sheet.
Before the frame change all 72 differed. After it there are zero reported
differences in both corpora. The probes check page count, neighboring
body lines, diagnostics, frames, 1,284 resource lines, baselines, chapter
hits and field targets. Rust also checks 9,822 visual stops for valid
source ranges, 1,230 editable center hits and 54 generated label hits.
These field checks extend the public 1.x geometry contract.

The earlier 43-story resource suite has one remaining difference on 274
lines, the advance of the inline equation in `tbl-markup`. Rechecked
the 129 closing-column cases and 216 additional variations without
differences on their 3,083 lines. Native tests include both turn
directions, a clipped display replay, a 150 dpi bitmap with a physical
preflight rectangle and 128 named plates sharing one anchor. Repeated
references to one floating plate do not schedule it again. No reference
output was regenerated to accept a change of position.

### Locale, spine and regional rules

Run the [page defaults probe](BENCHMARKS.md#spine-and-break-defaults-before-regional-resolution).
Both 1.x engines and native Rust agree in all 174 cases. The native
checks read the effective flags from the typed page and paragraph
styles. Compare the CJK section separately, excluding the calculated
grid dimensions. The language can determine emphasis independently
of the region used for punctuation. An explicit script can select a
different direction from the default for its language. A comic's
reading order can change its binding without reordering body text.

The [script catalog check](script-data.mjs) needs Node with ICU 78.3
and CLDR 48.0, plus the same public package build as the controls.
[UTS #35](https://unicode.org/reports/tr35/#Likely_Subtags) describes
likely subtags. The pinned source files below supply candidate keys.
The generator reads the script for each key from ICU. It includes a
regional exception when that script differs from the language alone.
The [Unicode license](../crates/engine/data/CLDR_LICENSE.txt) travels
with the catalog. No generator runs in Cargo or in an application.

```sh
out=$(mktemp -d)
base=https://raw.githubusercontent.com/unicode-org/cldr-json/48.0.0/cldr-json/cldr-core/supplemental
for name in aliases likelySubtags; do
  curl -fsSL "$base/$name.json" -o "$out/$name.json"
done
(cd "$out" && shasum -a 256 -c - <<'HASHES'
38345946ad457213fb39e9645ab50f36b61681bf674b2eef2979a3b58d04afc8  likelySubtags.json
b7011c866f27502ed6f160ca83f2a83fa42bce9fdc2176e60e2c6630961d877c  aliases.json
HASHES
)
for host in wasm native; do
  POSTEXT_ENGINE=$host node rust/migration/script-data.mjs "$out" --probe > "$out/$host"
done
cmp "$out/wasm" "$out/native"
env PATH='' rust/target/release/examples/page_defaults < "$out/wasm"
```

The 1,364 sorted fixed-width records occupy 13,640 bytes. The oracle
covers 8,015 language and region combinations plus 175 explicit scripts.
It exercises direction without assuming that every distinct script has
a distinct direction. Native tests also exercise script overrides,
private use subtags, vertical binding and paired page placement.

Reran the 613-project differential after sharing the matcher. The same
2,445 editions and 3,479 chapters pass with zero reported differences
and all selected styles resolve. In the 360 Word controls, the 40
configuration digest differences disappear. The other comparison
records are unchanged. This check isolates the effect of configuration
from the following drawing and section changes.

### Column bands, broad floats and placed Word stories before projection

Repeat [the physical resource checks](#physical-resource-placement-and-source-hits)
with `--placement --spans` and `--placement --bands`. The first 32
stories vary the point of insertion and the requested span. The other
180 vary the position, paragraph count, balance and anchor among
paragraphs for a table and an image. Legacy hosts agree. Compared with
2631ed095 there are 12 and 50 differing stories respectively. Body
and field positions, column width, page breaks and float reservations
contribute to these differences.

Repeat [the Word controls](BENCHMARKS.md#word-publication-before-placement-projection)
using `--turns` and `--spans` in place of `--placement`. Both
reference hosts agree on 216 and 96 additional packages. Prior to
placement projection and regional resolution, 116 and 43 packages
respectively differ. The former include 48 configuration digests.
For the original 360 placement controls, run the [rendered page check](word-paint.py)
on the very same `cases.ndjson` with `--exact-pixels` after converting
both directories with isolated LibreOffice profiles. Baseline on
26.8.2.2 has zero page count or size differences, eight pages with
different text and 55 of 389 pages with different pixels.

### Adjacent columns, closing bands and stable head reservations

Repeat [the physical resource checks](#physical-resource-placement-and-source-hits)
with `--placement --groups`. The 144 new stories vary the resource
(table or image), three or four columns, requested position, group size
(including numeric strings and over-wide groups), and following text.
Both reference hosts agree. All 144 differed from the pre-change native
reader (2,504 field differences). Resolving the effective placement
before sizing a slot now reserves each covered column, including the
gutters. The head of a group precedes the text it displaces. A trial
balance cannot split that group or move it after its own text.
Full-width inline objects retain a pending gap between bands. A queued
page-wide head may instead use the closing foot.

| Placement controls | Stories | Lines | Source stops | Generated hits | Different stories |
| --- | ---: | ---: | ---: | ---: | ---: |
| `--groups` | 144 | 720 | 7,488 | 0 | 0 |
| `--bands` | 180 | 900 | 9,360 | 0 | 0 |
| `--spans` | 32 | 184 | 1,652 | 4 | 0 |
| `--turns` | 72 | 576 | 3,636 | 36 | 0 |
| default | 120 | 708 | 6,186 | 18 | 0 |

All 548 stories compare body and resource positions, page counts,
and field geometry with the original readers. Of the 3,088 line
centres, 3,030 identify editable fields. The 58 generated labels have
no editable source range. These checks cover the placements in this
matrix. They do not clear the independent inline mathematics exception
or establish equivalent Word pagination.

### Word placement and source ordinals after projection

The [geometry probe](resource-geometry.mjs) now includes the legacy
content index on body lines and on every resource. The extra field
exposed eight more stories with twelve incorrect ordinals. The 1.x
stream wraps a page-wide inline resource in two synthetic callout
directives outside a box. A floating plate does not receive that
wrapper. A compact ordered list of wrapped indexes now preserves both
the original `BlockId` and the expanded `Snapshot::interchange_index`.
The 548 placements pass with this additional comparison. An empty
opening sheet before a turned plate is a body sheet with its own
master. Only explicit parity skips create `PageRole::Blank`.

Use the [original publishing command](BENCHMARKS.md#word-publication-before-placement-projection)
and replace `--placement` by `--turns` or `--spans` for the other two
groups. Run the package comparison, `word-read.mjs` and
`word_import_probe` on both outputs, feeding the latter the same
`cases.ndjson` and comparing records except `times`. Convert each
directory in isolated LibreOffice 26.8.2.2 profiles, then run
`word-paint.py --exact-pixels` at 144 dpi.

| Stories, each in three designs | Packages | Different before | Different after | Rendered pages | Different pixels after |
| --- | ---: | ---: | ---: | ---: | ---: |
| Position, angle, width, vertical writing | 360 | 84 | 0 | 389 | 0 |
| Quarter turns with different neighbors | 216 | 116 | 0 | 324 | 0 |
| Spans including initial and final objects | 96 | 43 | 0 | 108 | 0 |

All 672 native packages reapply without any changes in both readers.
Import records also match between packages. The original renders had
55, 102 and 48 differing pages respectively, plus four document
page-count differences in the span group. All page counts, sizes and
text now match. This covers the tested layout and reader, not arbitrary
Office versions, formulas or imported table styles.

A facsimile projects a table or picture about its own centre. A turned
table stays editable inside a single anchored text box. Other tables
may float if there is room on the sheet including the anchor paragraphs.
The alphabetic baseline in vertical Word boxes comes from the registered
face's central axis. Flowing Word output groups adjacent wide objects
in a continuous section, restores the chapter measure, and balances
trailing columns only at chapter boundaries. The plain design stays
single-column.

### Literal tables in Word

The [pipe controls](BENCHMARKS.md#literal-markdown-tables-before-review-projection)
exercise both named and generated table IDs. The native writers went
from 23/39 differing packages to zero. The two readers independently
reapplied all 39 unchanged. LibreOffice 26.8.2.2 now yields 39 matching
pages in the 144 dpi text and exact pixel comparison. Different indents
after a first and continuation line can require a second paragraph in
one cell. These paragraphs retain one review bookmark. The original
216 general, picture and named table cases now have only the two known
formula differences. The extra `docxPipeTable` warning in flowing
outputs still identifies literal source, independently of OOXML.

A table column ignores hyperlink destinations when measuring its visible
label. A body break written with two backslashes needs a following
separator. Title and snippet breaks may directly precede text. The
first attempted body rule changed 25 titles in 21 chapters. Keeping
that distinction restores agreement on all 140,865 records and source
maps across 3,479 chapters. Tests cover CRLF, LF, a preceding surrogate
pair, formatting, caption IDs, generated fields and turns. As in ADR
055, a synthetic table has no writable project resource in the package.
A review of a changed synthetic field is reported for inspection.

### Formula ink and geometry before page integration

For each of 11.25, 16 and 33⅓ px, 1,038/1,040 ordered expressions
match dimensions, view box, scale, path colors, commands and points.
The only differences are cases 257 and 258, the same duplicate-label
diagnostics as the earlier MathML comparison. In a separate process
the two cases also agree with both 1.149.1 backends at every size.
All 1,040 native results are unchanged with an empty executable
search path. The synchronized source of the two historical errors
is not part of the native document contract. The ordered comparison
continues to fail and logs both differences. See the [recipe and
costs](BENCHMARKS.md#standalone-native-math).

The additional [structural cases](math-structures.mjs) cover 429
combinations and 2,355 paths. An initial run differed in 21 cases
covering binomials, operator names, text italic and a nested radical.
The same records now agree in geometry and MathML. The additional
Nemeth comparison starts at 315/429 exact transcriptions. It includes
legacy omissions and transcriptions with non-Braille characters.
This check is independent of geometry.

The comparison starts from raw TeX. The [maintainer
tool](tex-data.mjs) repacks font data only and does not read the
corpus. The Rust test walks every record and checks a rolling checksum
over 442,072 decoded commands and coordinates against the independent
TypeScript path projector. External text fallback remains visible
through `MathLayout::fallback_text`, which records scalars the 1.x
renderer kept as SVG text. The vector comparison cannot prove their
final appearance. The module does not claim support for arbitrary
TeX, arbitrary macro execution or multiple tags on one expression.
Inspect diagnostics before using an expression in a publication.

### Nemeth structural controls after formula geometry

The [updated run](results/braille/formulas-structural.json) uses the
same verified reference digest as the earlier formula ledger. Only
case 536 changed in the books. An underline on a compound expression
now includes the expression, under indicator, line and terminator.
This brings inspected agreement to 998/1,040 (2,274 uses) and strict
agreement to 966/1,040 (2,166 uses). The 429 additional cases increase
from 315 to 351 exact transcriptions. MathML, labels, unsupported
elements and macro inventories agree on all 429.

Test the additional cases with `math-structures.mjs` as the stdin source
for `math-host.mjs` and `math_probe`, then run `math-diff.py` on those
two outputs. It reports 13 groups of six differences across display
mode and size. [#2463](https://github.com/drnachio/postext/issues/2463)
tracks their disposition.

| Condition | Inputs | Current distinction |
|---|---|---|
| A sign is absent in the host cells or cannot be represented in BRF | product, reaction, two Cyrillic examples | Preserve the expression and warn while the operator or alphabet is unresolved |
| Modifiers | double dot, wide tilde, inverted caret | Keep the two dots and distinguish the extended mark and inverted caret |
| Alphabet and typeform | math italic, Fraktur | Retain a per-letter English typeform or a German indicator as appropriate |
| Unresolved structural notation | breve, overbrace, monospace | Report unsupported transcription |
| Matrix with a single enlarged left brace | one-column system | Preserve the brace on each row pending review |

The rules used for the focused fixes are in the [Nemeth Code
2022](https://brailleauthority.org/sites/default/files/2025-01/Nemeth_2022_3.pdf),
sections 6.2, 7.2, 15.1–2 and 15.6 and examples 19-11 and 19-34.
See also the [BANA errata and chemistry code](https://brailleauthority.org/nemeth-code).
The comparisons do not substitute for transcriber approval.

### Equation placement and paint (ADR 056)

The pre-integration page probe differed on all 1,040 corpus records
and all 57 supplementary controls. With native composition all 1,040
records match both unchanged host streams on text, line positions,
extents, baselines, advances and object dimensions to .01 px. The
controls cover scale, disabled math, macro arguments, adjacent objects,
mixed inline styles, repeated formulas, multiline blocks and references.
An independent six-case multi-row comparison also matched all 151
path placements. Label scope remains per document.

Against the original host, 56/57 controls pass. Index 24 exposed a
literal inline expression measured as U+FFFC when math was disabled.
[#2464](https://github.com/drnachio/postext/issues/2464) fixes the
projection before measurement in `cce1efde4`. Only that case changed.
Both host paths and the Rust page now match on all 57 controls with
95 objects. The native tests also check source ranges, per-character
literal carets, fallback faces, clip, hit bounds, cancellation of an
ink visitor and semantic text in SVG and PDF.

All 22 scientific PDFs differed against the original 1.x writer.
Its quadratic conversion changed the outline, it lost SVG text and
it overrode the configured foreground. Matching commands could be
displaced by as much as 5.064377 pt. See
[#2465](https://github.com/drnachio/postext/issues/2465) and
`cc2b6531f` for the separate host correction. Keep these results
distinct from comparisons against the corrected writer.

`pdf-equations.py` checks the 22 one-page files independently of
PDF object numbering. Both corrected hosts agree. The native release
matches their 45 formula alternatives in marked-content order,
extracted text including é, fill colours, 242 paths, 7,317 cubic
segments and 65,856 coordinate scalars within .0001 pt. Maximum
observed discrepancy was .000061036 pt. Both writers pass 38
veraPDF checks (16 each for 2a and UA-1, three each for 4 and UA-2).
These are automated checks only.

Two observations remain open. Poppler's word list in `108-repeat-0`
orders the same 38 words differently with identical positions at .001 pt.
The flat extraction agrees. The independent 144 dpi pixel comparison
reports differences on all 22 pages, up to 17/255 per channel and
.001287 normalized page RMSE. The structural and raster comparators
continue to fail on these differences. Neither is filtered by the
equation comparator. See [measurements and commands](BENCHMARKS.md#native-page-equations-and-tagged-export).

### Word equation drawings and review (ADR 057)

In the new 72-package set, all 24 facsimiles now match on part names,
picture relationships, text, bookmarks, review addresses, drawing
positions, transforms and sizes. The controls include 55 drawing
occurrences, 35 distinct SVG parts and 33 different previews. All 35
native SVGs parse independently, have vector ink and preserve the TeX
as a MathML annotation. Both readers return the original chapters on
all 72 exports from both writers. At this stage the structural comparator
still reports differences on 15 semantic and 12 formatted packages.
The strict 1.x reader also reports 23 media-byte differences in the
facsimiles (flattened outlines and MathML metadata versus definitions
and glyph references) and 19 block differences in the editable versions.

The 1.x baselines exposed two independent faults. Before
[#2466](https://github.com/drnachio/postext/issues/2466), 33/35
standalone SVGs had an undeclared xlink prefix. With an explicit
rasterizer, this produced 31 raster warnings and 22 blank PNG parts.
After `dd0a17735` all 35 parse and all 33 PNGs contain ink. Before
[#2467](https://github.com/drnachio/postext/issues/2467) the inline
colour case was black. Only the two explicitly coloured packages
changed in `eef23ec74`. These controls are distinct from the original
references in the baseline.

On both corrected hosts, select `--equations --raster` in the
[Word harness](BENCHMARKS.md#word-equation-baseline-adr-057). The
following command checks all drawings and compares exact preview
pixels. It exits unsuccessfully on the differences below.

```sh
python3 rust/migration/word-math-media.py "$work/word-eq-wasm" "$work/word-eq-rust"
POSTEXT_ENGINE=wasm node rust/migration/word-host.mjs "$work/word-with-face" \
  --equations --raster --equation-font > "$work/word-with-face.json"
python3 rust/migration/word-math-media.py "$work/word-with-face" "$work/word-eq-rust"
```

31/33 PNGs match exactly. The integral has a maximum alpha difference
of 16/255. The other difference is the unregistered fallback é. The
first JS control has no system fonts and no Word SVG font plan, leaving
the scalar in a generic serif text node. The extra run supplies Lora as
the serif SVG face and matches the Rust output exactly. It does not
replace the first input.

Using independent profiles, convert each directory's `*-facsimile.docx`
with LibreOffice 26.8.2.2, then use `word-paint.py --exact-pixels`
on the facsimile subset of `cases.ndjson`. All 24 documents match
page count, size and extracted text. At 144 dpi, 22 are pixel-identical.
The colour control differs by one channel level in two pixels and the
unregistered fallback differs in 73 pixels. With the same explicit
Lora outlines the latter page is pixel-identical. The full parser replay
also retains all 140,865 projection and source-map matches after the fix
for adjacent inline formulas.

Use `--raster` without `--equations` to repeat the 60 general
Word controls with the same preview service. Both 1.x backends agree
with the native package structure on all 60. The original run without
the preview service has a different parts list in `formula-facsimile`.
Keep the original output separate.

### Editable Office Math (ADR 058)

The [standalone and review checks](BENCHMARKS.md#standalone-office-math-baseline-adr-058)
are separate. The host can keep a source map unchanged even when
its visible equation is wrong. Three captures locate the first change.

* The original MathJax input retained two identifiers between books.
  Indices 256 and 257 could only be converted in a fresh process.
  At `7bc87fe70` [#2468](https://github.com/drnachio/postext/issues/2468)
  resets the TeX input's labels and counter for each independent expression.
  Only those two entries change in Office Math, MathML/Nemeth and the
  drawing comparison. None of the 1,040 page projections changes.
* The Word label control used to print `(???)` inside a reference to
  a numbered equation. At `cf0f6cd13` [#2469](https://github.com/drnachio/postext/issues/2469)
  resolves the reference from the edition before conversion. Only the
  two labelled editable review hashes change. The original source
  still contains `\eqref{x}`. The 1.x tests exercise both directions.
* Against the updated hosts the Rust package comparator matches
  72/72. The public reader matches all editable models and flags
  different SVG bytes in 23 of the 24 facsimiles as described above.
  The two importers recover unedited source on both sets of 72.
  The 48 editable files render with identical page counts, dimensions,
  text and pixels in LibreOffice 26.8.2.2 at 144 dpi. The initial Rust
  source style added 120 twips before and after the raw display in both
  designs. Restoring single spacing and zero margins corrected the two
  affected pages. This checks LibreOffice, not a save by Microsoft Word.
  The 39 pipe, 672 placement/rotation and 216 other Word packages match
  when both sides have the same preview service. The literal controls
  with no rasterizer still expose the previously recorded parts difference.

The standalone result is byte-identical XML in 994/1,040 book cases and
420/429 structural cases. Both reject the other 46 and 9 respectively.
The six separate row controls all require a document fallback. A single
tagged cell can use the document writer's side label. Multiple labelled
cells and rows retain editable Markdown in a content control. That
is not an editable equation array. Unlabelled aligned rows are equations.

`math-operators.mjs` adds 56 controls in display and text style.
Run these through the formula, geometry and Office Math commands.
Originally 46 matched MathML, 48 matched geometry and 34 matched the
first extended Office writer. Now all 56 match each of those projections.
The explicit role of a sized delimiter survives parsing even when the
interchange MathML is identical. The TeX operator dictionary governs
limit placement, including the author's overrides. Compare every
positioned path. The current book pass compares 17,910 objects and
the structural pass compares 2,355. The new operators add 342.
The corrected standalone book projection matches all 1,040 MathML
outputs and 1,000 Nemeth outputs (968 directly supported). Only
54 of 56 new Nemeth controls match. The reference omits the product
sign in both styles. Retain the source and a diagnostic under
[#2463](https://github.com/drnachio/postext/issues/2463).

Reconstruct a manuscript without a source map by placing **only**
the public writer's Office Math in independent packages. Each source
file and input position receives a unique id. `word-return.mjs` rejects
duplicate names before copying. Use a new directory for every capture.
The commands below assume the [standalone outputs](BENCHMARKS.md#standalone-office-math-baseline-adr-058).

```sh
node rust/migration/math-operators.mjs > "$work/operators"
POSTEXT_ENGINE=wasm node rust/migration/word-math.mjs \
  < "$work/operators" > "$work/omml-operators-wasm"
PATH="" rust/target/release/examples/word_math \
  < "$work/operators" > "$work/omml-operators-rust"
python3 rust/migration/word-math-diff.py "$work/omml-operators-wasm" "$work/omml-operators-rust"
python3 rust/migration/word-math-import.py "$work/omml-books" "$work/omml-math-input-wasm"
python3 rust/migration/word-math-import.py --prefix 1 "$work/omml-controls" \
  "$work/omml-structures-wasm" "$work/omml-operators-wasm"
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" node rust/migration/word-return.mjs \
    "$work/omml-books" "$work/omml-controls" "$work/omml-import-$backend" \
    > "$work/omml-import-$backend.json"
done
cmp "$work/omml-import-wasm/cases.ndjson" "$work/omml-import-native/cases.ndjson"
python3 rust/migration/word-return-diff.py "$work/omml-import-wasm" > "$work/omml-ids"
PATH="" rust/target/release/examples/word_import_probe "$work/omml-import-wasm" \
  < "$work/omml-ids" > "$work/omml-read"
python3 rust/migration/word-return-diff.py "$work/omml-import-wasm" "$work/omml-read"
```

The result covers 1,470 equations and 14 existing files, 1,568 blocks
and 1,493 chapter projections. The baseline differed in both single
and split Markdown on 766 inputs. The updated reader agrees on all
1,484. The comparison measures public import behavior. It does not
prove that every source expression can be reconstructed from OMML.
The tests also exercise altered operands, retained labels, unknown
marks, different namespace prefixes and bounded nesting.

### Incremental equation edits

Run `cargo test --locked -p postext-engine --test edits` from the
workspace. In the 37b485eab engine the isolated expression, leading
inline expression and enabled macro cases had no preview. The
reference and diagnostic cases already followed publication flow.

The regression cases exercise two adjacent math objects, a leading
delimiter after a blank boundary, CRLF, a Unicode variable, non-ASCII
text before the edit, multiple widths, a scaled macro, replacement
with text, restoration, an edit spanning more lines within a hard
page, literal mode, display fences, references and invalid TeX.
Compare all pages, diagnostics, chapter spans, anchors and locations
with a new session. Check the preview without a revision change, the
resolved expression, the highlight of the exact source interval,
old and new damage coverage, UTF-8/16 displacement of later content
and pointer identity of retained pages. A clean final comparison
also runs on every [long-book measurement](BENCHMARKS.md#editing-an-inline-equation).

The isolated path is intentionally conservative about contextual
syntax. A refused preview means the caller should schedule normal
layout. It makes no prediction about how much of the book will move.

### Projected equations, rules and cell content

Protocol 1 has an additive `equation` operation. Repeat the
[session comparison](session-diff.mjs) with `--browser`. On this run
the Node add-on, standalone WASM in Node, Python shared library,
Chromium and its module worker agreed on 56 sessions, 453 replies
and 2,448,331 binary bytes per implementation. The comparison includes
a typeset fraction with an explicit label, inline MathML, a stale
address after an edit, a reversible preview, a six-field geometry
transform, and a table with rules, a spanning cell, image alternative
text and a field-local equation. The latter must not claim an interval
in the Markdown of the enclosing resource instruction.

Run `cargo test --locked -p postext-session --test protocol` in Rust
and set `POSTEXT_SESSION_LIBRARY` for the eight Python session tests.
The latter remove commands from PATH and fail on subprocess creation.
Keep the separate [pre-change and updated projections](BENCHMARKS.md#session-object-projection)
for payload and coverage comparisons. Protocol agreement does not
establish PVDT archive compatibility.

### PVDT v1 host controls

Repeat the [PVDT baseline](BENCHMARKS.md#pvdt-v1-before-a-native-object-codec)
without `--baseline`, once per engine choice. The three regression
tests in `packages/postext/src/__tests__/vdt/compact.test.ts` failed
against the old reader. With the corrected field reader all eleven
tests pass. Compare both [WASM](results/compact/compact-wasm.json) and
[add-on](results/compact/compact-native.json) samples with the two
original captures. All 18 frames are byte-identical across the change,
including the 16,648-byte edge fixture. All values survive decoding
and all 18 frames now re-encode identically. Byte fields decoded from
a Node Buffer no longer alias it. At 5,000 pages the respective decode
p50/p95/p99 were 72.731/90.071/92.861 and 71.646/91.187/96.166 ms.
This addresses #2470 without changing the encoder or acceptance version.

### Rust PVDT v1 interchange

The [native probe](../crates/engine/examples/compact_probe.rs) opens
the host's original binary, reads every one of 6,606 pages and 13,218
blocks by index, and compares each to the corresponding full decode.
It reconstructs all nine files byte for byte with both fresh storage and
reused buffers. There is no JSON conversion or preserved raw payload
in the writer. See the [reproduction steps](BENCHMARKS.md#native-pvdt-v1-archive-access).

The reverse test adds a Rust-only extension to the edge document.
The [host reader](compact-read.mjs) checks the resulting values,
constructs the expected extension independently, writes it with the
public 1.x writer and compares the bytes. Both [WASM](results/compact/check-wasm.json)
and [N-API](results/compact/check-native.json) host selections recover
all nine inputs and the same new 16,823-byte document. This tests the
actual JavaScript reader and writer with each kernel selected. It does
not measure transporting an entire archive through the session ABI.

Run `cargo test --locked -p postext-layout --test compact` from Rust.
The committed [edge fixture](../crates/layout/tests/data/edge.pvdt)
comes from the unmodified host and has the digest recorded in both
baseline manifests. The suite covers every truncated prefix, malformed
sections, invalid lengths and deltas, duplicate fields, nesting and
allocation limits, mutation cases and generated numeric trees. A
well-formed value stream can still lack document fields. Callers need
to validate the document schema at their own boundary. Interchange of
existing archives and composition of a new 1.x-compatible VDT remain
separate acceptance tests for #2445.

### Retained PVDT queries over ABI 1

Use the [retained session benchmark](BENCHMARKS.md#retained-pvdt-sessions)
for the full binary comparison. The native SDK, shared library from Python,
WASM and N-API produced matching whole, page and block digests for every
one of nine host archives. The JS test independently reads each selected
value and re-encodes the corresponding original object for byte comparison.
Run `cargo test --locked -p postext-session --test protocol` and the nine
Python session tests for generation guards, document independence and
failure recovery. The TS package adds a single named export,
`decodeCompactValue`, returning unknown for values that are not documents.
The existing `decodeCompactVdt` signature is unchanged.

With the archive case in `session-diff.mjs --browser` the five hosts now
agree across 57 sessions, 468 replies and 2,470,885 binary bytes. The case
interleaves source composition and archive reads, checks an extension
with an own `__proto__` property, verifies an expired close cannot release
a replacement, and compares an invalid-checksum response. These errors
are required outcomes. All other failures in the new case fail the run.

The repeated-request suite adds an archive with its checksum flag and
digest cleared. The first and second complete requests both return the
independently recorded checksummed bytes. Archive statistics still
describe the original. The Rust protocol test overwrites the first
response before asking for the next one. A failed cached full read does
not prevent a smaller page read. The cross-host suite now compares 472
replies and 2,504,181 binary bytes in 57 sessions with no differences.
All 36 retained and 36 repeated-request observations of document, page
and block digests match across the four measurement paths.

### IDML controls before native reading

The [eight InDesign inputs](../../packages/postext-idml/src/__fixtures__)
weigh 354,494 bytes. Their 159 parts expand to 1,834,361 bytes. The
current reader reports no warning. The model contains 32 pages, 47
stories, 232 top-level paragraphs, 77 indexed items and 126 styles
(48 paragraph, 17 character, 33 object, 18 table and 10 cell).
The automatic importer emits 96 findings, grading seven results as
lossy and one as approximate. This existing loss must stay visible.

The [reader comparison](BENCHMARKS.md#idml-reading-and-conversion-before-migration)
freezes 12 sections per file. Compare the package manifest and bytes,
authoring model, transforms, calculated styles, text and formatting,
swatches, reading order, inspection and four import policies (default,
flow, pages and review with supplied pictures). All 96 detailed files
match exactly across the two host modes. Maps are ordered pairs, binary
fields carry byte length and digest. The two resolver graphs use IDs
to refer to records already inspected in full. Nonfinite numeric input
to comparison fails. Conversion from bytes and from the retained model
must agree without mutating that model. The pre-change package passes
all 401 tests in 31 files. The [source corpus](../../packages/postext-idml/corpus/README.md)
describes the InDesign generation procedure.

### Native IDML package and XML admission

In `rust/`, run `cargo test --locked -p postext-engine --test idml_package`.
The initial six integration tests open all eight registered files,
verify the CRC and length of all 159 members, read every XML part and
check the expanded total against the original controls. Additional cases
include a re-zipped package without a media type, byte-order marks,
absolute references, aliased paths, an INDD signature, truncation,
cancellation, damaged picture bytes after a readable design map, raw
text and ACE instructions, CDATA, literal unknown entities, an incomplete
story, one million opening angle brackets and 10,000 nested elements.

The native reader checks individual payloads on demand. The TypeScript
reader inflates the XML together when it reads the media type. Neither
package-open measurement should be mistaken for a full parse. The
native input has an independent byte budget, counts directory entries
toward the member limit, rejects duplicate normalized names and reports
an error for an explicit unsafe lookup. The 1.x directory keeps the last
matching name and reports a missing result for an invalid direct lookup.
Both ignore entries outside the package during enumeration. The native
reader checks UTF-8 rather than inserting replacement characters. It
does not follow a reference outside the ZIP. Keep these admission
differences visible when evaluating compatibility. No exception to the
publication gate is implied.

### Authored IDML controls before a native writer

[The driver](idml/publish.mjs) opens nine frozen PVDT frames and
emits 19 jobs. Five documents each have a default, facing frames and
reflowing thread case. The four long books use defaults. The original
host runs and a repeat produced identical ZIPs and manifests, including
the order, byte length and digest of each member, link and font.
The packages contain 6,618 pages, 3,394 stories, 13,287 top-level
paragraphs and 10,189 members in 8,536,561 compressed bytes. Reopening
them with the 1.x reader returned no warnings. Preserve both authoring
warnings. Arabic reflow (`text.rtl`) requires the story direction to
be set in InDesign. Vertical reflow (`text.vertical.kinsoku`) delegates
kinsoku and mojikumi choices to the InDesign user. Reopening through
the same library cannot demonstrate fidelity in Adobe InDesign.

### IDML resources and style inheritance

[The native comparison](idml/measure.py) checks the source bytes and all
96 host projection digests against both existing manifests before using
the projections. On the eight Adobe controls, every member name, byte
count and SHA-256 matches (159 members). The complete design map before
story-local destinations, all four resource parts, warning lists and
the 126 style paths, inheritance chains and computed property sets have
zero differences. Ordered maps are compared as sequences of pairs.
Attribute order in object notation is immaterial. Values, types and
numeric coordinates are checked without a tolerance. Later operations
must compare the full document including the story destinations.

`node rust/migration/idml/languages.mjs` checks the 74 dictionary names
in the checked-in table against the existing language mapping. Unit
cases also cover escaped language IDs, unknown dictionaries, missing
resources, path rejection, the aggregate node limit, group names,
escaped parents, duplicate IDs, cycles, spot colors and gradient stops.
The maintenance driver does not run in Cargo builds.

### Native IDML spreads and media

The differential now also compares every master and ordinary spread
recursively. Across the eight Adobe files this covers nine masters with
18 pages and nine top-level objects, then 23 regular spreads with 32
pages and 60 top-level objects. All fields match, including source
paths, overrides, local transforms, links, frame settings, media and
original XML properties. This check precedes locating frames in page
space. The reader keeps lengths in points and stores both original
edges. Authoring transforms reuse the engine's affine type. Inversion
uses the 1.x near-singular threshold and operation order.

Additional integration cases cover a two-column frame, opacity and
effects, an interactive state, custom alt text, inline unpadded image
bytes, escaped links, non-orthogonal handles, reflections, page sides,
missing and duplicate parts. A link name is display metadata. No URI
is dereferenced during these checks.

### In-memory IDML authoring document

The owned `idml::Document` returns the full authoring tree, including
the four destinations from stories, XMP title and author, XML properties,
thread metadata, nonliteral characters, hidden ranges, change tracking,
table spans, anchored shapes and nested notes. The eight Adobe archives
agree field for field with both host projections, including every
inline and the separate plain-text projection across 47 stories and 232
top-level paragraphs. The [reopen driver](idml/reopen.py) also compares
both complete models of each of the 19 ZIPs written by 1.x. All 19
matched the Rust reader. This separates package fidelity from later
interpretation of the stored content.

`cargo test --locked -p postext-engine --test idml_package` includes a
truncated text property, 180 nested footnotes, a 120-level group chain,
note range reuse with local overrides, inserted and hidden conditional
links, unknown ACE deduplication, nested tables, merged and graphic cells,
and cancellation. It checks aggregate XML and decompression budgets,
including aliases of a repeated part. The latter was a failing case
before a separate remaining-byte counter was introduced. Optional XMP
diagnostics cannot turn cancellation or resource exhaustion into success.
The 1.x group descent stops after depth 64. Rust keeps the same prefix.
No source fixture or expected projection was changed.

### IDML item and master resolution

`Document::item_index` visits regular spreads, then masters, and indexes
group and interactive state children. Geometry checks across all 77
indexed objects match both 1.x controls exactly, including nested
transform chains, selected page, outline handles, insets, columns and
crop fractions. Master controls independently verify 29 inherited
objects across all 32 pages. A separate two-master cycle tests stacking
order, transforms, page and replacement overrides and inheritance
stopping at a hidden master. Placement tests include objects on the
pasteboard, hairlines on a page boundary and duplicate identifiers.

Generate the extra projection with `POSTEXT_ENGINE=wasm POSTEXT_THREADS=1
node rust/migration/idml/master.mjs "$controls/masters"`, and repeat
with `native` in a separate directory. Add the option
`--master-control "$controls/masters"` to the eight-file Python command.
The comparator checks its digest against the
[WASM](baseline/idml/master-wasm.json) and
[add-on](baseline/idml/master-native.json) runs before using it.
The original 12 host projections are unchanged.

### IDML reading, style and inspection queries

The eight Adobe cases match both 1.x controls field for field for
all of `formats`, `colours`, `order` and `inspect`. The probes check
232 top-level paragraphs and 364 runs including five with ruby and two
with kenten. They resolve 144 swatches at full strength and again at
50 percent. They follow 44 top-level stories and three embedded ones.
The comparison includes frame locations, reading-order flags, counts
in UTF-16 code units, missing links and the full list of warnings and
attention codes. No importer policy participates in these queries.
Conversion to flow, page and review documents remains a separate test.

The fixed traces do not exercise all failure paths. Run `cargo test
-p postext-engine --test idml_package` for additional checks including
cyclic and disconnected frames, ties in horizontal bands, embedded
stories, right-to-left traversal, overrides, tint chains, supplementary
characters and document-level diagnostics.

### Native IDML production

Run the writer checks in [BENCHMARKS.md](BENCHMARKS.md#first-standalone-idml-producer).
`produce.py` verifies the original display and archive digests against
both pinned hosts before examining output. The 19 cases include the
three policies on five varied publications and the four page counts.
All 10,189 members matched in order and expanded bytes (26,799,559).
The 1.x compressor produced 8,536,561 packed bytes in total. The first
Rust writer produced 8,422,001. No member, sidecar or diagnostic changes
were required. Both independent host reads matched all 33,997,384
encoded authoring-model bytes by digest across 6,618 pages, 3,394
stories and 13,287 paragraphs. The legacy reflow diagnostics for Arabic
and vertical text remain part of this comparison. The wording of the
RTL warning is misleading for stories that already carry RTL direction.

The [Arabic reflow correction](DECISIONS.md#536-keep-paragraph-direction-when-indesign-recomposes-the-lines)
on 31 December 2026 supersedes that warning in Rust. On the original
nine inputs, 18 Rust archives stayed byte-identical. The 19th changed
only the body style and four stories. The new paragraphs carry the
right-to-left direction and World-Ready composer. The original geometry
supplies a 12 pt first-line indent and a 103.2252 pt verse override.
The obsolete `text.rtl` warning disappeared. Both 1.x reader hosts
verified all 19 corrected deliveries, including all 33,997,748 bytes
of model data, with explicit checks of the ten new attributes. To
reproduce, pass `--check-rtl` to `produce.py`. Without it, the raw
1.x comparison still reports all seven differences.

The test uncovered an alphabetic note key in the rich fixture and
first-use font and swatch ordering differences in two reflow jobs.
The adapter accepts the authored note name. The reflow writer now
surveys the style of an empty header run before eliding its text.
No expectation was regenerated.

`cd rust && cargo test --locked -p postext-engine --test idml_write`
covers a different path, from native documents through the Rust VDT
without trace JSON. It exercises the Lantern project, links, type and
spread policies, RTL and vertical stories, cropped pictures, font
rights, tables, equations, budgets, cancellation, XML well-formedness
and reopening with the Rust reader. This cannot establish 1.x layout
parity or how InDesign will recompose the book. Conditional variants,
specialized production layers, conversion to editable Postext projects
and application round trips still need independent gates under #2471.

### Native IDML command and session parity

With the default release session modules the differential now covers
60 sessions, 499 replies and 3,345,989 binary bytes. Node N-API, the
standalone WASM module, Python, Chromium and a Web Worker agree exactly.
The new cases export a project, Markdown and scientific content. They
verify the requirement for a composed revision, the archive directory,
policy changes, standalone font permission, rejected options and byte
limits. The comparison explicitly checks that a failed export did not
discard the last successful font companion. The protocol tests also
edit the source and verify both the new text and the loss of stale
companions.

The native executable tests run without PATH. The CLI writes a
one-file publication on stdout and places linked images beside named
output. The test compares the link URI inside the package with the
actual file and original picture bytes. The SDK command client and
the direct binary write the same file. These checks cover active
compositions. They do not prove all conditional variants are present.

### Printer delivery ZIPs and collection faces

[Archive](../crates/engine/src/publication/idml/archive.rs) resolves
links inside one delivery. [The differential](idml/archive.py) checks
complete contents against independent 1.x controls. The archive index
includes 12 files after removing three Finder entries. Two distinct
images have the same decoded basename. The controls select both,
including a decomposed name and a percent-escaped URI. Rust and both
host configurations agree on every selected byte, missing link, face,
name, weight, embedding warning and style in this fixture.

Record the boundaries separately from those matches. Rust rejects
duplicate normalized paths and charges ignored members and directories
against the entry limit. Ties use a deterministic name order independent
of a machine's locale. The Rust extractor requires a supported sfnt
signature, distinct table tags and a head adjustment slot. Only the
requested face is expanded and the size is checked before copying.
A bad sibling leaves the other indices intact. WOFF2 inspection here is
only the 1.x placeholder. Actual decoding, font registration, permitted
use and restrictions on export are separate steps. Tests cover invalid
headers, overflowing offsets and truncated directories, name lookups,
conflicting embedding bits, shared tables, cancellation and admission
on an archive with discarded members.

### Optional InDesign round trip

[roundtrip.jsx](idml/roundtrip.jsx) is a desktop-only acceptance
probe for trusted fixtures. Provide the absolute path of a fresh
directory containing an `input` folder of sample IDMLs as its first
script argument. The script refuses to reuse a report or output
folder. It opens the samples without windows, recomposes each one,
exports to a separate IDML, reopens it and records the two count vectors
in `report.tsv`. Check each vector for overset text and uninstalled
fonts even when the totals are stable. Inspect visual differences and
reading order separately. This probe is never loaded by the SDK.

The first two attempts timed out before opening a file. On 31 December
2026 the authorized desktop probe completed with InDesign 21.6.1 and
22.0.1. The optional second argument `proof` stages document fonts,
saves proofs, records story lines, changes the two classroom conditions
when present and tests insertion without saving the edit. The
[52 observations](results/validators/desktop/indesign.tsv) cover 13
files opened twice per application. There were no overset stories or
cells. The [desktop report](desktop/README.md#adobe-indesign) includes
the two unavailable TrueType family entries in the original classroom
control, the CFF control and the limits of changing audience in InDesign.
The corrections and follow-ups are tracked under #2774 and #2825 to #2831.

### Checked materialization and streaming (#2473)

The checksum recurrence is tested against its original byte-by-byte
reader at every split of lengths 0 to 96, across 16 starting offsets,
then across irregular chunks spanning several 64 KiB windows.
`ZipMember::read_while` checks cancellation before opening and after
each decode batch. A cancellation discards the output. It reuses the
streaming checks but retains all verified bytes for consumers needing a
complete member. The sequential Word reader keeps a bounded window.
Test stored and compressed members at window boundaries, maximum-distance
history, stale lengths, truncation, corrupt tails and early termination.
After the change, all eight model controls, including inherited master
geometry, still match both 1.x backends. These checks complement the
delivery differential, the exact WASM ABI manifest and the standard
compression tests.

### Native parts and delivery into Word projects

Repeat the project and language commands above with
`rust/target/release/examples/project_probe --adopt < "$out/cases" > "$out/direct"`
and `python3 rust/migration/project-diff.py "$out/reference" "$out/direct"`.
The probe stages the selected edition without eagerly copying unrelated
binary attachments. Both opening paths agree with the 1.x reader across
613 sources, 2,445 editions and 3,479 chapters on all reported fields.
The save differential in [project-parts.py](project-parts.py) separately
checks complete bundle bytes. The Lantern case checks shared source
addresses, original text and preset bytes after source and table edits,
unselected chapter retention and asset access. Include unknown manifest
keys, a second locale, v1, duplicate paths, mismatched chapter lists,
cancellation and exact limit boundaries.

The Word importer now calls the same constructor. For untrusted imported
data, bound preset nesting and encoded size before returning a project.
A conservative bound usually suffices. For values near the limit count
the exact serialized bytes with a bounded writer, retaining no copy.
The 11-document native CLI import suite still matches both original host
reports, manifests, tracking, warnings and all other file contents using
[word-convert.py](word-convert.py).

### Live IDML import operations (#2471)

[The Vitest transform](idml/trace.config.mjs) observes the 1.x reader
and converter used by the unmodified tests. It records decompressed
member identities, lookup calls and their original results, options,
font payloads and the full result including the report. It checks for
mutations of the model, inconsistent answers to a repeated request
and the actual backend. Only [the hashes](baseline/idml/import-traces.json)
are committed. Reproduce with the built 1.x packages and both backends
available. Set `controls` and `folder` to the fresh read and delivery
controls from [the benchmarks](BENCHMARKS.md).

```sh
traces=$(mktemp -d)
for k in wasm native; do
    mkdir "$traces/$k"
    POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 POSTEXT_CAPTURE_IDML="$traces/$k" \
      pnpm --dir packages/postext-idml exec vitest run \
        --config ../../rust/migration/idml/trace.config.mjs
done
(cd rust && cargo build --locked --release -p postext-engine --example idml_replay)
python3 -B rust/migration/idml/replay.py "$traces/wasm" "$traces/native" \
    "$controls/wasm" "$folder" "$traces/plan" --stage plan
```

Both runs passed 209 tests in 18 files, producing the same 134
distinct requests on 104 source packages. These include 76 reflow
and 58 page imports, 203 generated chapters and 97 different finding
IDs. The additional 34 controls cover four policies per fixture and two
different members of a printer's delivery. The script rechecks the
frozen hashes, including the actual supplied files, before replaying
the requests in an empty working directory with an empty PATH. It writes
discrepancies to a new directory and exits unsuccessfully on a mismatch.

The planning gate matches all 168 layout choices and reasons, plus
reader warnings, unplaced stories, text on paths, disconnected paragraph
continuations and edited thread markers. Visibility counts can increase
when the converter places artwork. Check those in the complete report
and cover text visibility separately in `idml_import`. These checks do
not establish full book conversion or equivalence of final page breaks.

Run the same command with `"$traces/setup" --stage setup` for all
page, layout, direction, conditions and variables fields. These match
in 168 cases, including unequal columns, mixed margins, mirrored pages,
localized variants and custom text. The setup gate also checks page
size and margin findings, bleed, slug, grid, master policy and vertical
flow. Additional Rust tests cover colliding keys, unknown conditions,
mixed Boolean expressions, unsupported numbering and a section prefix.
The final report will include later changes of numbering as well.

Use `"$traces/styles" --stage styles` to compare every paragraph
mapping, role, count and reason, including tables, nested frames and
notes. Compare the corresponding body, lists, numeric heading levels,
named heading styles and paragraph definitions as well as the findings
specific to those operations. All 708 mappings in the 168 requests
match the original. One additional design, `Opener (page 2)` in
`b48e3fe299bb0bfc`, is synthesized by `flowUnits.ts` from page artwork.
It was the only difference when comparing the entire heading style
array here. The paragraph gate reports designs without a source text
mapping separately. The complete result must include that design.
Full palette order and placement-related findings are also part of
the complete result. No pinned request or answer has been changed.

### Complete in-memory IDML conversion (#2471)

Run the reader controls above with `--stage book` and a fresh output
directory. This time compare the complete result, including the opener
design, every chapter, ordered resources, font usage, missing links,
configuration and the full report. No layout fields are suppressed.
Only the replay program encodes binary payloads for transport. The
comparator decodes each one and checks its length and SHA-256 digest.
The Rust program runs with an empty `PATH`.

```sh
python3 -B rust/migration/idml/replay.py "$traces/wasm" "$traces/native" \
    "$controls/wasm" "$folder" "$traces/book" --stage book
python3 -B rust/migration/idml/ink-words.py
export POSTEXT_IDML_MARKS="$traces/book/marks.ndjson"
(cd rust && cargo test --locked -p postext-engine --lib \
    publication::idml::import::marks -- --include-ignored)
```

The initial conversion matched **168 of 168** cases with zero differing
fields. A second check compared the complete parsed results directly
with the native-host captures. Across requests, 90 flowed and 78 kept
the source pages. They cover 423 input pages, 581 stories, 102,797
paragraphs, 5,902,228 reported characters, 258 output chapters, 172
resource definitions, 115 binary files and 170 templates. The 1,300
matching findings include 186 loss records. Repeated inputs under
different policies contribute to these totals. Matching a reported
loss demonstrates 1.x compatibility and leaves the original limitation
in place.

The mark trace has 102,342 calls per host and 433 distinct input and
output pairs. The replay verifies the pinned set before the Rust test
checks every output, including nested emphasis, changes of style in
a word, ruby, links, escaping and forced breaks. The ink vocabulary
check compares the shipped finite terms against the 1.x sources.
Integration tests also exercise a resolver rejection, cancellation
during asset retrieval, immutable repeated imports, shared picture
buffers, Arabic text, internal destinations and template continuations.
These controls stop before bundle creation or subsequent pagination.

### Project adoption and storage from IDML (#2471)

Run the live captures above and `books.mjs` from [the saving
baseline](BENCHMARKS.md#saving-converted-adobe-books-2471) first.
The test-only writer driver checks the original import and blob
identities before producing another 134 project controls. The checked-in
[file hashes](baseline/idml/packed.json) cover these independent
1.x writer results. Replaying a test never replaces the controls.

```sh
mkdir "$books/packed"
for k in wasm native; do
    POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/idml/packed.mjs \
        "$traces/$k" "$books/packed/$k" > "$books/$k-pins.json"
    cmp "$books/$k-pins.json" rust/migration/baseline/idml/packed.json
done
python3 -B rust/migration/idml/replay.py "$traces/wasm" "$traces/native" \
    "$controls/wasm" "$folder" "$traces/project" --stage project --projects "$books"
```

The first run produced 168 differences. All of them came from dropping
the explicit left spine as a default. In a right-to-left edition this
can reverse a spread. The project writer now omits only automatic
binding. A regression test uses the Arabic chapter path. All 168
reopened manifests, 258 chapter paths and 380 non-manifest members
(7,366,486 bytes) now agree with the controls. Comparisons include
the empty save-warning list for these cases. Native adoption returns
an error for missing required payloads or restricted custom fonts.
Import findings are checked separately by the book test.

The test compares the native document before and after the ZIP round
trip and checks original contents after expansion. ZIP metadata,
compression and JSON representation can differ. The six-chapter
flow test also compares native SVG bytes before and after storage,
using a fixed test font. It does not establish layout equality with
InDesign or the 1.x composer.

### IDML command and package companions

The [command comparison](BENCHMARKS.md#the-native-import-idml-command)
checks the structured conversion report, selection errors and every
expanded member. All 19 cases agree with both 1.x controls. The 13
successful outputs have 3,546 manifest numbers that serialize with a
decimal fraction of zero in Rust. Numeric values are identical. The
six error records agree even at the normalized JSON byte level.
Host timings, the native engine marker and a checked folder file count
are adapter data. Test ZIP bytes differ as described above. Automatic
covers are disabled for cross-host comparisons. The native CLI suite
also checks the default JPEG cover, command-client import, stdin
isolation, unsafe picture links on Unix and refusal to overwrite an
existing project folder. Cover pixels still depend on layout fidelity.

The controlled single-document delivery in `idml/command.py` declares
Amiri and includes two pictures. An explicit picture override changes
one payload. The report retains only the other package picture. A
matching font in a supplied subdirectory wins over the packaged face,
including its path. Member-selection errors list choices. The bundled
executable runs the existing Rust SDK's `idml_and_import_idml` test.
Both original Bun package suites still pass with 28 assertions.

### Direct IDML opening in retained sessions

Build both adapters and the shared library using the optional reader
features. Run [the cross-host suite](session-diff.mjs) with
`--browser --idml-import` as in the session CI job. The extra fixture
set exercises the eight original IDMLs and a delivery with two
documents. Only the test assembles the ZIP. A staged picture survives
an ambiguous selection and an invalid layout request. The successful
retry uses a linked picture from the delivery and the staged one.
It composes the edition, reads the first page with glyphs, edits the
third chapter, checks the changed source and unchanged resources in a
second bundle, and lists members again without disturbing the live
revision. For ordinary imports, the first chapter source is checked
against the corresponding archive entry. Native session tests cover
invalid options, limits, a failed open and the narrower build.

The five environments agree across 69 sessions, 593 responses and
3,571,847 binary response bytes per environment. They include the
N-API reference, a WASM instance under Node, the Python shared library,
Chromium and a module worker. The default builds also agree on the
existing 60 sessions, 499 responses and 3,345,989 bytes. The C example
opened the two-page Lantern book with an empty PATH. Python ran 45 tests,
including direct admission with subprocess creation disabled. The
TypeScript entry built and passed its three memory and error tests.
The separate [timing control](BENCHMARKS.md#direct-admission-to-a-session-2450-2471)
compares all ten original reports, selection metadata, chapter files
and binary assets against 1.x. Matching hosts share a layout engine,
so these checks cannot certify fidelity to a different composer.

### Standalone package after adding authoring commands

The native CLI tests use the same picture and scholarly manuscript
in a checkout and in the published file layout. The SDK builder copies
the image and JATS directory, the sparse configuration includes them,
and [the consumer check](sdk-check.py) compares the packaged test data
to the originals. The all-feature documentation build also checks
links after crate relocation.

The offline package contained 605 files (5,789,292 compressed bytes).
The staged tree passed 214 tests, five doc tests and the native example.
One opt-in external trace replay is counted separately above. To check
the normalized manifest independently, unpack the verified Cargo archive
and run `cargo test --locked --offline --no-default-features --features
cli --test native_cli` there. All 17 tests passed. The release clients
using the workspace, SDK checkout and extracted package produced identical
6,599,173-byte outputs with an empty executable search path. Both Rust
1.88 and 1.99 checked the checkout. This exercise runs before publication.

### Composed page controls before native placement

Build the original engine, IDML package and both kernel hosts as for
the IDML reader. Use Node 24.22.1 from the repository root. Read the
fixture module using Node's type stripping. Keep traces in new temporary
directories. Supplying `--smoke` after the directory skips most timing
samples, leaving the full differential intact.

```sh
out=$(mktemp -d)
python3 rust/migration/composed/files.py > "$out/list"
for k in wasm native; do
  POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/composed/host.mjs \
    "$out/$k" < "$out/list"
done
python3 rust/migration/composed/verify.py "$out"
```

The two hosts agree on the [pinned traces](baseline/composed/traces.sha256).
Of 61 requests, 23 exercise focused syntax and layout, two use the
Spanish and English textbook fixtures, nine use fixed-page conversions
of eight IDML files and 27 use project chapters from the repository.
The controller selects the default edition, preserves the source and
effective resource descriptions, and drops only the wall-clock import
timestamps of the resources from the trace. The original objects go to
the composer. The parse projection uses the public Markdown defaults.
The layout projection uses each request's configuration.

The traces cover 152 parsed fences, 970 template queries including 14
module expansions and 212 more queries over 26 boundary configurations.
They include named slots, configuration warnings, field origins, frame
rectangles, placement steps, reading and paint order, selected source
hits, text and line geometry, overflow and reflow across 231 physical
pages and 859 frames. The frame block lists include 4,222 line records.
A missing-face callback fired in 35 requests. The raw series preserve
each requested face. These are useful structural inputs with unverified
typographic fidelity. The timed textbook fixture requested no unmeasured
face. Control agreement does not establish parity with a native port.

The [validation extension](composed/diagnostics.mjs) exercises malformed
configurations independently of the compositor. Run it with the same
two environment settings and compare stdout to the [pinned stream](baseline/composed/diagnostics.ndjson).
Both 1.x hosts agree on 99 findings in eight requests including
transpositions, pointer escaping, nested module cycles, mixed units,
resource anchors and viewer-specific overrides.

### Native page design resolution and geometry

Use the unmodified host outputs from [the composed page controls](#composed-page-controls-before-native-placement)
and compile the native probe without optional features.

```sh
(cd rust && cargo build --locked --release --no-default-features \
    -p postext-engine --example composed_probe)
python3 -B rust/migration/composed/compare.py "$out/wasm" \
    rust/target/release/examples/composed_probe --report "$out/design-diff.json"
```

A missing result, a type change or an ordered field difference fails
the comparison. Numeric tolerance is 0.00000001 absolute. The host
hashes and the complete request stream are checked independently.
All 1,168 base and side queries, 14 module expansions, 1,182 ordered
rectangle lists, 1,182 placement schedules, 87 label lists and 87
warning lists agreed, including missing-template results. The eight
extra validation streams also agree on all 99 warnings. The probe
checks complete settings and pointers, including frame and group
references, decoration and continuation targets, label resources,
fallbacks, suggestions and ordering. The Rust suite exercises cyclic
graphs, name and memory bounds, actual height callbacks and sharing.
Tests run with and without optional features. Actual placement of
text remains a separate comparison against the saved layout records.

### Source assignment before correcting page fences

Run [the template controls](#composed-page-controls-before-native-placement)
first, then keep the two parser calls separate. The plain Markdown
entry treats a YAML preamble as ordinary text. Opening an edition
extracts metadata and passes the chapter parser options to the body.
The latter offsets are relative to the body in the control. Rust
source addresses include the original file prefix.

```sh
for k in wasm native; do
  POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/composed/fences.mjs \
    "$out/$k" > "$out/$k-fences.ndjson"
done
cmp "$out/wasm-fences.ndjson" "$out/native-fences.ndjson"
```

The two original hosts agree on [the raw trace digest](baseline/composed/fences.sha256).
The 61 primary inputs and 21 extra fence cases include 3,011 standalone
blocks, 2,986 chapter blocks, 173 page scopes and 60 slot findings in
each projection. Before the fix, the native chapter projection had
the same **count** of blocks. Comparing block kinds, container or
directive names and UTF-16 ranges identified 28 divergent documents.
A paragraph could swallow the closing fence. A second page could nest
inside an unclosed one. The native chapter scan took 33.100 ms for
the whole stream in one unoptimized run. This diagnostic observation
is unsuitable for a performance ratio.

The extended Rust scanner now treats a matching long fence as a
paragraph boundary. Opening another page closes each intervening scope
with an empty source range at the new opener and preserves one issue
per recovered container. The chapter projection agrees for all 2,986
block kinds, names and ranges. Rebuilding the embedded module and the
Node binding preserves the original 82 raw traces byte for byte. The
parser and composed page Vitest suites pass all 1,284 assertions
registered as tests. This gate covers boundaries only.

### Story assignment before native frame layout

The hosts agree on [an independent trace](baseline/composed/stories.sha256)
from 92 inputs. It captures 181 admitted pages, 779 story heads,
42 repeated designs after expansion, 68 slot warnings and one look
suggestion. Ten extra inputs stress paired grids, module-local repeats,
forward and backward links, empty styles, out-of-order text, missing
frames, a listing and an astral heading. Retain the original indices
through the host's synthetic story boxes to compare logical order
separately from painting. Generate the private host modules in an empty
temporary directory without modifying the distributed package.

```sh
temp=$(mktemp -d)
ln -s "$PWD/packages/postext/node_modules" "$temp/node_modules"
printf '%s\n' '{"type":"module"}' > "$temp/package.json"
pnpm --dir packages/postext exec tsc -p tsconfig.build.json \
  --outDir "$temp/js" --declaration false --incremental false
for k in wasm native; do
  for mode in trace bench; do
    POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/composed/stories.mjs \
      "$out/$k" "$out/$k-fences.ndjson" "$temp/js" "--$mode" \
      > "$out/$k-stories-$mode.ndjson"
  done
done
cmp "$out/wasm-stories-trace.ndjson" "$out/native-stories-trace.ndjson"
```

The [WASM](baseline/composed/stories-wasm.ndjson) and
[Node](baseline/composed/stories-native.ndjson) controls time
`wrapComposedPages` on the same parsed blocks after five discarded
runs, including gathering pages and resolving designs. The results
include the host's synthetic boxes. Font handling, paragraph composition,
output projection and file I/O are outside the timed interval.

### Native source binding, diagnostics and story chains

Use the raw controls above. Compare each entry point separately,
including the three recovery diagnostics in each projection.

```sh
(cd rust && cargo build --locked --release --no-default-features \
  -p postext-engine --example composed_source)
probe=rust/target/release/examples/composed_source
python3 -B rust/migration/composed/source.py "$out/wasm" \
  "$out/wasm-fences.ndjson" "$probe"
python3 -B rust/migration/composed/source.py "$out/wasm" \
  "$out/wasm-fences.ndjson" "$probe" --stories "$out/wasm-stories-trace.ndjson"
python3 -B rust/migration/composed/source-bench.py "$out/wasm" \
  "$out/wasm-fences.ndjson" "$out/wasm-stories-trace.ndjson" "$probe" "$out/plan.ndjson"
```

Both 82-document projections agree, including all 173 page scopes,
all 60 slot findings, exact block identities and attribute spans. Two
heading attributes originally fell outside the visible heading text.
The reader now checks the remainder of the authored line, bounded by
the next block. A cyclic design remains a declared name for slot
checking, even though no layout can use it.

The extended 92-document comparison agrees for all 181 admitted
page plans, 779 story assignments, 42 repeated designs, 68 warnings
and one look suggestion. Controls include the original source index
of each block, drop cap attribution, chains, empty styled frames,
unassigned content and all changed design properties. This comparison
precedes line breaking, geometric fitting and pagination.

The native timings separate configured chapter parsing (including
metadata), gathering indices, checking slots and planning stories.
The latter includes a second gather and expansion of repeated designs.
The host wraps content in new blocks. Rust returns direct indices and
keeps the catalog across calls. The benchmark checks input hashes and
reported counts before writing 101 samples of each operation.

### Placed frame control before native pagination

The pre-placement Rust engine at `0b677a050` opened and converged on
61 of 61 inputs with the nine registered faces used by the original
hosts. It produced 216 pages and **zero of 859 named frames**. Only
27 page counts agreed, and just two projections matched. Both of
those cases deliberately use an unusable design. The original host
produced 231 pages. The 20-fence edit control produced 17 ordinary
Rust pages. Those are failures even when some text coordinates happen
to agree. Preserve the probe with the baseline commit when replaying
the old behavior.

```sh
(cd rust && cargo build --locked --release --no-default-features \
  -p postext-engine --example composed_layout)
probe=rust/target/release/examples/composed_layout
python3 -B rust/migration/composed/layout.py "$out/wasm" "$probe" \
  --capture "$out/placed.ndjson" --report "$out/differences.json"
"$probe" --time < "$out/wasm/inputs.ndjson" > "$out/placed-time.json"
```

The comparison checks the original trace digests before running. It
exits unsuccessfully on any mismatch. Use `--require KEY` for a
specific regression test while retaining the complete report. It
compares page geometry, folios, design identity, physical and reading
order, frame boxes, sources, continuation links, line text, ranges,
ink positions, baselines and hyphens. It does not certify paint or
resource bytes. The corpus passes resource metadata only. The test
adopts the original Markdown as a single chapter via `from_parts`,
including front matter. The old host's build call took Markdown as
given. Capture offset differences explicitly.

The edit probe alternates two source revisions of the tenth fence
and verifies the last paginated revision against fresh composition.
`work` records parsed blocks, measured paragraphs, retained paragraphs,
built pages, reused pages and damage entries. `build` includes session
creation and excludes file reading, adoption, registration and output
serialization. `first` measures time to the first provisional page
callback. `hit` queries the center of the tenth page's content area.
This differs from the original host's frame-center source query.

### Placed frame regression set

Run the placement comparison above without a selector to see the
full report and fail on any difference. Add `--placed` to require
the 23 focused cases and both school pages, including every check
on all 52 frames. The selection is by position in a hash-verified
input file. A missing case, a different trace, an error opening the
document or a lost convergence bit fails the test. Save each run
under a fresh name. The old controls have not been regenerated.

In the first live run with panels, 61 inputs opened and converged,
25 projections matched and 51 page counts agreed. There were 222
physical pages and 821 frames. Among the original 859 frame
addresses, 752 IDs, 248 rectangles, 449 line-text arrays and 106
arrays of line rectangles matched. Each field compares a complete
array and an absent frame counts against it. These figures are a
migration checkpoint. They are insufficient to claim page parity.

In native memory a picture has an image object. The exchange adapter
derives its placeholder line from the actual image bounds. The VDT
retains marker lines for list bullets and paints them. The 1.x
paragraph lines field omits those markers. The adapter also applies
the vertical frame's inverse quarter turn and a face-dependent
alphabetic baseline when exporting logical lines. Tests separately
assert native coordinates, hit testing, rotation and a real authored
space next to ideographs. `node rust/migration/composed/markers.mjs`
checks the 63 localized continuation entries against the installed
compatibility package.

Of the remaining 36 cases, 35 recorded unregistered families on the
original measuring canvas. That implementation estimates advance as
one half em per scalar. The Rust engine chooses an installed fallback
and emits a substitution diagnostic. It retains actual shaped
positions and the strict-font option. Missing fonts do not explain
all of the differences. To isolate the effects of measurement,
perform an additional run using exactly the same requests. Register
the four EB Garamond faces as explicitly selected substitutes for
the [30 unregistered families](composed/bound-families.json). This
leaves the two originally registered families intact. It does not
supply absent script coverage, confer equivalence to the requested
faces or replace the original fidelity test.

```sh
bound=$(mktemp -d)
for k in wasm native; do
  POSTEXT_ENGINE="$k" POSTEXT_THREADS=1 node rust/migration/composed/bound.mjs \
    "$out/$k" "$bound/$k"
done
cmp "$bound/wasm/expected.ndjson" "$bound/native/expected.ndjson"
python3 -B rust/migration/composed/layout.py "$out/wasm" "$probe" \
  --bound "$bound/wasm" --corrected-columns --capture "$bound/rust.ndjson" \
  --report "$bound/differences.json"
```

Both original hosts reported zero unregistered families in this
second experiment. Their inputs, aliases, font file digests,
missing-family logs and page traces agree. The comparison checks the
[separate trace pins](baseline/composed/bound.sha256) before using
the diagnostic run. A complete report is written even when the
comparison fails. Keep the two sets of results separate.

With those explicit substitutions the first native placement matched
25 complete projections, 55 page counts, 785 of 846 IDs, 325
rectangles, 583 line-text arrays and 276 arrays of line rectangles.
The original hosts produced 225 pages in that run. Different faces
can change the number of frames created by continuation. There are
still differences with exactly the same face bytes. Examples include
the collection of notes on fixed pages, variant continuation designs,
the mapping of named styles and rotated or crossing spread content.

### Retained sheets and diagnostic positions

The retained-sheet changes reproduce both complete native layout captures
from 9d170474c byte for byte, including the 61 original and 61 explicitly
font-bound cases. The previous host differences remain visible. The
[long edit series](BENCHMARKS.md#isolated-frame-edits-in-a-long-textbook-2446-2474)
checks both directions against full native layout. Tests exercise successive
edits to two anchored stories, scale fallback, rotated RTL and vertical
damage, cancellation at the provisional page, overlapping findings and
one-by-one and bulk lookups across old and new multichapter revisions.
The range test enumerates every valid byte interval in short chapters with
leading whitespace, CRLF, accents, supplementary characters and headings.

```sh
cd rust
cargo test --locked -p postext-engine --no-default-features \
  --lib --test edits --test fixed_pages --test composed
```

### Progressive page delivery on the same publication

With the early delivery path enabled, the 82 source documents and
92 story cases still match their pinned reference fields. Both 61-case
layout captures are byte-identical to their pre-streaming native results.
`fixed_pages` also checks running chapter headings and folios across a
mixed stream, a hidden or visible total field, page order, shared fragment
storage and cancellation before ordinary pagination. Each timing run
retains a clone of the first physical page for equality after commit and
checks the order and total of every page delivered. The 101-sample
[initial control](baseline/composed/progress.ndjson) comes from fc5b5bf23.

### Physical notes on composed sheets

Use the [note comparison](BENCHMARKS.md#baseline-for-notes-cited-inside-template-pages-2474)
with the pinned aliases. Check a previously captured native projection by
passing the file as the final argument with `--read`. Add `--strict` to
require every case to match. The two original engines agree on all
17 projections. The baseline matched one. The first implementation
of attached notes matches 14. Sixteen cases agree on note bodies,
line metrics and source ranges, separator rules and note areas.
Measurements of physical geometry round both sides to .01 px.
The comparison maps the extra native note column to the single page
column in the 1.x sheet projection.

- In the converted lighthouse book, three calls are still in the first
  body frame. The original controller continues the story to named
  pages and places these notes on zero-based sheets 4, 7 and 10.
- Two copies of the guide chapter include a first-page content area
  override. These two cases have no note floats. Their page rectangles
  are still checked.

The complete placement comparison now has 52/61 matching page counts
on the original inputs and 58/61 with explicit aliases. The existing
25 full matches in each run are unchanged. The earlier ordinary
footnote probe still agrees on 209 records in 24 documents.

### Named story continuations

Use the [named destination controls](BENCHMARKS.md#named-destinations-on-authored-sheets-2474)
at bc18a0b2b. Run the following from the root with a release build of
the example. Remove `--authored` to gate all 25 cases including IDML.
The report always includes the mismatches outside the acceptance set.

```sh
python3 -B rust/migration/composed/layout.py "$out/jumps-wasm" \
  rust/target/release/examples/composed_layout --jumps --authored \
  --report "$out/destinations.json"
(cd rust && cargo test --locked --no-default-features \
  -p postext-engine --test fixed_pages --test fixed_jumps)
```

All 23 authored inputs now match on the compared fields. Across all
25, 88 physical pages and 95 frames, the page counts, predecessor and
successor IDs, and missing-target warning counts agree. Mismatching
checks fell from 1,151 to 36. The separate 61-document runs kept the
previous 25 full matches in each font configuration. Total failed checks
fell from 4,663 to 4,626 with the original registrations and from 3,394
to 3,297 with substitutions. No per-document count for an individual
check increased in either run.

- The lighthouse book now has the same ten links, moves its heading to
  the next page, and repeats all three calls, notes and rules on pages
  4, 7 and 10 (zero-based). The independent note probe agrees on 15/17.
  The two copies of the guide still differ in their first content area.
- IDML reference and the lighthouse book still differ in resource and
  table lines, style and control ranges, and some text positions. The
  1.x frame projection uses a single line for a placed table or picture
  with its caption. The native trace currently includes the text inside
  the table and the separate picture caption.
- Native tests exercise carried source addresses, chapter-local frame
  IDs, links and surrogate pairs under remeasurement, a full receiver
  with its own continuations, edits in the carried text, cancellation
  and a fresh rebuild. Page text, positions and ranges are compared in
  the host set. The reflow event log and every warning field are outside
  this particular assertion.

### Invisible edges in composed stories

The same named destination run now agrees on both source boundaries
of all 95 frames. Eleven discrepancies were at the start of a styled
passage, a break or the final closing delimiter. The count on those 25
documents fell from 36 to 25 failed comparisons. The two imported books
still differ in line projection and placement. The 61 original-font cases
went from 4,626 to 4,574 failed checks without a regression by case and
check kind.

A frame spans the segment of the story that fed it. A line still points
to its own text. The public tests cover a hidden break across chapters,
a styled paragraph with a supplementary character, and the retained
bounds of an untouched styled frame when its neighbor grows. They read
both the old revision and a fresh rebuild. The destination keeps the
originating chapter even if both chapters use the same local frame ID.

### Named frame typography

Run the [twenty spacing controls](BENCHMARKS.md#named-frame-typography-and-inner-resource-placement-2474)
with `--spacing`. All twenty now pass the frame comparison, including
the text, line advances, baselines, frame geometry and both source
endpoints. The release control at bc77a05a9 matched two. Correcting source
edges, quotation measures and collapsed margins raised that count to
fifteen. The remaining five needed an ordered marker column measured at
the proper weight and size before the first item.

The native tests also check the distinction between a run and a shared
level, per-item sizing, start alignment, a nested list with a different
number format, and the zero case. Geometry comparison in these twenty
examples covers the text following the marker. Individual marker glyphs
and independently styled separator runs need separate checks.

### Resource contents inside frames

Both 1.x traces agree on the [object probe](composed/objects.py) for all
61 inputs. The first independent Rust measurement, before changing the
exchange line representation, matched 36 complete cases, including all
three resources, twelve cells and fourteen field lines of the lighthouse
book. All 170 resource IDs occur in the right order in the right frame.
155 are on the expected page, 29 have matching body boxes. All 59 cell
addresses, spans and header flags agree, 12 cell boxes match. 54 of 112
expected lines are present with matching text. Fourteen agree on box
and baseline. Missing captions in the multilingual children's book and
differences in the position of whole tables contribute to the remaining
382 comparisons. The probe pairs occurrences by resource ID and field
name, checks order separately and reports unmatched items even when a
resource has no text.

### Chapter-local artwork text and frame exchange (177663c4f)

[ADR 080](DECISIONS.md#080--resolve-a-figures-wording-in-the-source-chapter)
separates the exchange placeholder from the actual resource line, cell
and image geometry. The [paired controls](BENCHMARKS.md#figure-words-labels-and-notes-2474)
exercise both arrays. The probe visits caption, note and cell arrays in
exchange field order, independently of native paint and logical order.

With the explicit font assignments, 27/61 frame projections now match,
including the 15-page imported book and the links and notes import.
The named-page controls match 24/25 including all 23 authored jumps.
The original-font run remains at 25/61. There are 3,010 open frame
comparisons with the substitutions and 4,444 without. In the first
run, three counts by case and check kind increased (one source start,
one line array and one range array). Do not use the aggregate count
as a monotonic gate.

The independent resource probe now pairs all 112 expected field lines,
106 with the same text and 45 with the same box. 51/59 cell rectangles
and 54/170 artwork or table rectangles match. 116 excess lines in six
captions of the vertical Japanese and Chinese books bring the open
inner comparisons to 401. Their narrow frames currently take a
one-pixel image dimension. The old runner omitted the captions.
Across the additional 23 figure controls, Rust now matches four
complete frame projections and four inner records. The remaining
differences include derived note sizes, type-level caption styles,
above-image placement and isolated labels.

### Axis-specific placement controls

The [33 independent cases](baseline/composed/axes.sha256) use
asymmetric page margins, unequal insets, page binding overrides,
repeated placements, explicit turns, a second text frame and facing
pages. Run `bound.mjs` with `--axes` in each host as in the
[figure protocol](BENCHMARKS.md#figure-words-labels-and-notes-2474).
Use `--axes` instead of `--figures` in both Python comparisons.
Omit `--measure`. The 1.x hosts agree on all four trace hashes.
At 177663c4f Rust matches 14/33 layout projections, 8/33 inner
records, 11/45 body rectangles and 2/9 legend rectangles.
Physical figure coordinates in this trace include conversion from
page flow and any inner rotation of the resource. The 1.x accessors
read the record before the enclosing frame's separate transform.
Test physical points after that final transform independently in Rust.

The native page-to-flow transform and placement of upright resources
now match all 33 projections, all 45 image boxes and all nine inner
text records. The in-process tests check the physical image rectangle,
the hit target at its center, caption hits in Markdown and inverse
transforms in seven settings, including a vertical frame on a mirrored
sheet and a horizontal frame on a vertical sheet.

On the 61 publication controls all 170 objects now have the expected
resource sequence, page and frame. All 112 legend and cell lines pair
in order and have the expected text. The 116 excess lines disappeared.
99/170 body boxes, 51/59 cell boxes and 45/112 text boxes match. The
213 inner differences affect 18 cases. In the template comparison the
open counts are 3,827 with the original fonts and 2,320 with the font
substitutions. Eight ink counts increased by case and check kind in
the latter run. The matching document counts remain 25 and 27.

### Caption bands and notes (#2474)

Compared the same 23 controls across 1.x WASM, 1.x Node native and
the Rust API. All 25 resource bodies and the text, rectangles and
baselines of all 48 field lines agree. Additional native assertions
cover the label fill separately from strong emphasis, a generated
label's empty source range, hit geometry, the background rectangle,
an explicitly pinned note and a note inheriting 85% of the final
type-specific size. The native DOCX path reads that same style.

The 61 publication controls improve from 27 to 28 exact template
projections with fixed aliases (`idml-tables-0`). There are 2,318
remaining comparisons in that report, and 3,827 with the original
font names. The inner report improves from 213 to 198 differences
across 17 cases. Exact body boxes rise to 100/170, cell boxes to
55/59 and text boxes to 50/112. No expected file changed.

### Subcolumns of a standalone frame (#2474)

All 37 projections match, including 47 frame continuation links and
line arrays. The suite exercises one to six columns, linked stories,
minimum lines on either side, headings, automatic and fixed heights,
right-to-left flow, scale, padding and a bounded retry for an empty
sender. The tests in `fixed_columns.rs` also compare an incremental
edit against a new session and check a 16-line selection across three
sheets. A complete block span remains available for native queries
when the 1.x group range contains only the synthetic opening fence.

In the 61-document corpus the differences fall from 3,827 to 3,731
with the supplied font names and from 2,318 to 1,944 with explicit
aliases. The number of completely matching projections stays at 25
and 28. No check kind gains a difference in any document. The inner
comparison now has 58 open differences across 15 cases. Exact body
rectangles rise from 100 to 144 of 170 and field rectangles and
baselines from 50 to 98 of 112. Cell rectangles remain at 55/59.

### Capitals in composed layouts

The 30 controls in [caps.mjs](composed/caps.mjs) now agree with
both 1.x paths, including mixed spans and line ranges across a
change in the number of UTF-8 bytes. The uppercase filter operates
on a copy of the shaping units. Span splitting reuses the underlying
font library, distinguishes the four regular emphasis slots and
their raised and reduced variants, and keeps the existing measurement
wire format. Full support for font-specific OpenType small caps is
a separate claim. Base `bodyText` resolution follows 1.x
`defaults/text/bodyText/resolve.ts` for word spacing. Character
tracking on the resolved style and explicit overrides remains available.

Of 61 book and import cases, 25 match on the original profile with
3,683 open comparisons (down 48), 29 match with identical registered
families with 1,874 open (down 70). The imported style sheet now
agrees on all projected checks. No previously green comparison kind
in a case regressed. Objects still match in 46 of 61 cases. The
isolated 91-paragraph gate still exposes the same list and pagination
context differences documented above. No expected output was replaced.

### Inline samples and complete named jump controls

Run the [sample controls](BENCHMARKS.md#inline-swatches-2444-2474)
plus `cargo test --locked -p postext-engine --test chips --test paragraph`
from the Rust workspace for native geometry. The projection suite
matches 30/30 on both reference hosts. Native checks exercise the
fill and stroke, selection over the complete replacement, literal
invalid syntax, missing inks, alpha and gap direction. An independent
test with the Noto Serif JP subset caught vertical composition measuring
the placeholder as text when the fixture font covered the ideographs.
Both axes now use the same measured replacement width, including
the trailing gap, before deciding the cut.

Run the named continuation suite **without** `--authored`. All 25
projections now match, including both IDML imports. No expectation
changed. The 61-document run keeps 25 matches and 3,683 open comparisons
with original registrations. With identical families there are 30
matches and 1,867 open comparisons, including a complete match on
`idml-reference-0`. Object geometry now agrees in 47 documents, with
57 comparisons still open. Agreement on sampled text geometry alone
does not establish print color or accessible export equivalence.

### Callout cuts and source ownership

The [34 callout controls](BENCHMARKS.md#named-paragraphs-inside-callouts-2444-2474)
exercise ordinary, named and nested text, box spacing expressed in lines,
dimensions or inherited values, negative pulls and story continuations.
Both hosts return the same projections. All 34 now agree in Rust.
`fixed_jumps` checks a complete source range ending at the closing
delimiter, the intervening newlines and the first visible paragraph
of the next frame. `callouts` also checks local `containerSpacing`
independently of the surrounding body.

The original 61 registrations keep 25 matches and 3,683 open comparisons.
With matching faces, 31 cases agree and 1,843 comparisons remain,
24 fewer than before. The nested table in `idml-anchored-0` has the
correct content area, page and reading order. Inner geometry agrees
in 48/61 cases with 44 open comparisons. All 59 table cell boxes
match. 102 of 112 fields agree on box and baseline. The remaining
differences stay in the report.

### Two painted views of one story (#2445, #2447, #2474)

Use the [spread controls](BENCHMARKS.md#facing-page-content-2445-2447-2474).
Both 1.x hosts agree on all 41 cases. The native run moves from zero
complete matches to 39. The remaining cases, `vertical-left` and
`vertical-left-next`, use the session's `vertical-lr` setting.
The 1.x page axes recognize `vertical-rl` and fall back to horizontal
for this input. Rust places the fold along the other axis. Both
differences remain in the report. The native regression checks the
physical rect, owner and translation for left-to-right vertical text.

`fixed_spreads` checks that facing pages borrow a single paragraph,
paint it through separate clips and preserve the original caret and
reading-order location. The windowed selection covers both halves.
The SVG facing view is hidden from assistive technology and the tagged
PDF contains one paragraph. Replacing a word of the same length
invalidates both views. The previous revision keeps its original ink.
Clicks outside the clip and lines with no visible advance cannot
resolve to the hidden text. `resource_geometry` checks cell hits and
selection of an authored field on both sides. Protocol 1 retains the
owner address for hits and clipped selections.

The 61 original face registrations hold at 25 matches. Open comparisons
drop from 3,683 to 3,409. The explicitly substituted set holds at 31,
with 1,565 open comparisons, down from 1,843. The gains are in the
children's textbook, illustrated timeline and school atlas. No case
adds a difference. All 25 named jumps, 20 spacing controls, 34 insets
and 33 axis controls match. The inner object set still has 44 open
comparisons. The 22 general layout cases match both 1.x hosts on all
346 lines.

### Bounded measurement of long column continuations (#2475)

Run `chains.py` using the [multicolumn baseline](BENCHMARKS.md#one-long-story-in-a-multicolumn-frame-2475).
Every complete placement hash matches, covering 13,200 pages and
79,200 lines across two types of input. The direct cut tests compare
the bounded and complete galleys with two, three and six columns,
several child minima, mixed line depths, headings, forced placement,
negative spacing and near-exact fits. All 37 1.x column controls and
25 named jumps still agree. No comparisons changed on either set of
61 face registrations or the inner object run.

`fixed_columns` cancels after receiving four tentative pages of an
edit to a 100-page story. The old revision stays active. Retrying
adds a page and preserves all 602 lines. Both types of input give
exactly the same pages and diagnostics as a new independent session.

### Group and member containing areas (#2474)

Use the [36 pinned placements](BENCHMARKS.md#containing-areas-of-stacks-and-rows-2474).
Agreement goes from 3 to 35 complete matches and from 54 to 77 of
77 line break arrays. The seven remaining differences are all in
`cell-frame`. A three-row member must give 54 px to its sibling.
The missing redistribution changes both heights, the second frame's
scale and baseline, ink origin and both shortage amounts.

The 61 primary layouts now have 3,397 open checks, down 12. The
61 controlled registrations have 1,545 open checks, down 20. The
changes affect the children's textbook and illustrated timeline.
No previously passing check changed. Inner objects remain at 48/61.
The two vertical-lr spread discrepancies are unchanged. Replayed
the 37 column, 25 jump, 20 spacing, 34 inset, 30 case, 30 swatch,
23 field and 33 axis controls without a new discrepancy.

`fixed_groups` checks the group anchor after shortening its first
story, compares all pages to a fresh session and reads the old
snapshot again. It checks explicit children on page axes, end
alignment and fill in an elastic group and the position of a
crossing and a constrained frame on the same spread.

### Inspecting composed pages from the session adapters (#2450, #2474)

The [session suite](session-diff.mjs) with `--idml-import --browser`
now compares 71 sessions, 607 replies and 3,571,841 binary bytes
per host. Node native, WASM, Python, Chromium and Web Worker agree.
The new cases require a non-BMP attribute's source range, a shared
frame address and fragment interval on opposite sides, a translated
hit and selection, invalidation of both views after an edit, reading
the updated owner via a single fragment and identifying a swatch.
TypeScript also opens separate sessions over both binding types
and follows the address from the second page. See the [API example](../crates/session/README.md#composed-sheets-and-views).

### Stack shortage and fitting order (#2444, #2474)

The [32 cases](BENCHMARKS.md#stacked-frames-with-insufficient-space-2444-2474)
now have 29 complete matches and 54 open checks, down from 308.
All 36 containing-area cases now agree. In `cell-frame` the grid
member gives 54 px to the following frame and reports that same
amount as a shortfall. In `empty-middle` the unfilled member has
10 px left and reports 116 px missing. Empty slots now emit the same
native `frame-overflow` diagnostic as occupied ones. The placement
projection compares the numeric amount separately from warning text.

`fixed_stacks` exercises priority and weight, moving past two pins,
the half-pixel tolerance, growth up to a frame limit, source order
different from template order and a one-line edit that creates a
shortfall in another slot. The edited pages and diagnostics equal
an independent recomposition. No comparison changes in either
61-chapter profile or the inner objects. The remaining cases are
`forward`, `continued` and `between`. All three send a story through
a stack on another page. They require a new set of visible members
and a distinct size solution for each additional sheet.

### Carrying a stack between sheets (#2444, #2474)

All [48 continuation controls](BENCHMARKS.md#stacks-on-continuation-sheets-2444-2474)
match across 130 pages and 297 compared frames, up from 10/48.
All 32 previous shortage cases and all 36 containing-area cases
also agree. Replay of the two registration profiles and the inner
object run on the 61 chapters shows no change. The group, grid,
continuation and reflow tests of the existing package passed on
both host paths, 314 tests each.

`fixed_stacks` follows successors and predecessors through an empty
sender and through six sheets with a trailing answer slot. It reads
all words in order, exercises two senders on the same sheet and
checks the terminating visible overflow on a receiver which cannot
advance. Cancelling an edit preserves the original revision. Retrying
adds a seventh sheet and matches a fresh session page for page,
including diagnostics. A change of template, an incoming named
jump, a linked chain and a spread are separate dispatch paths.
The reuse tests establish same-template single-column stack behavior
only. A body can still require repeated measurements of its unread
suffix. Longer stories need a separate performance check.

### Debit of emitted stack pieces (#2476)

All eight input and placement digests in the [stack comparison](BENCHMARKS.md#limiting-repeated-stack-cuts-2446-2476)
agree before and after the optimization. The suite compares source
text and ranges at every cut. It requires the final answer rectangle
at (119, 221) with size 650 × 126 and checks that no earlier page
reserves it. Four unit tests compare bounded and exhaustive cuts
at different margins, line heights and child minima, verify the
remaining depth after every debit and reject unsupported or inexact
measures. The 48 stack transfers, 32 shortages, 36 group placements
and both font profiles of the chapter corpus show no regression.
The [eligibility decision](DECISIONS.md#090--reuse-the-unread-height-only-when-subtraction-is-exact)
keeps the existing full fit available. It gives no general latency
bound for all stack stories.

### Sending a story to another template (#2477)

The [50 controls](BENCHMARKS.md#overflow-to-a-different-design-2477)
advance from four to 49 exact projections and from 4,038 to nine
open checks. All 172 pages and 225 frame links agree. The remaining
case, `hyphen`, has a supplementary character between two spaces.
The native single-word measurement refuses the pair of code units
and the paragraph takes the general line builder. #2479 compares
this path independently. A change of width must also preserve the
tracking of a paragraph whose first lines are already placed.

`fixed_templates` exercises a receiving design on alternating sides,
a selection across five pages, line sources, caret and hit queries,
a repeated ID on an empty sibling, queue conflicts, page limits,
a receiver with no legal cut, cancellation and retry against a fresh
composition. The source and measured stories are shared across
template changes. The added sheets can change name and geometry.
Mixed jump and template routing, repeated grids, generated modules,
spreads and re-styling a partial child are outside these controls.

The primary 61-chapter profile stays at 25 exact projections. The
English and Spanish activity books remove 17 checks each. The French
book adds 26, with the native opener on page four where the host
still has an earlier worksheet. Its missing fonts alter the number
of sheets before the transfer. Overall primary gaps go from 3,397
to 3,389. With explicit face aliases all three resolve the correct
destination and remove 51 checks in total, leaving 1,494 across
the 61 chapters, 31 complete. List spacing and cuts are tracked in
#2478. The inner object comparison stays at 48 exact and 44 open
checks. The 25 named jumps, 32 stack shortages, 48 stack transfers,
36 group placements, 37 column controls and the 16 long stories
preserve their placement comparisons.

### Source offsets after an invisible opportunity (#2480)

On the original [greedy controls](baseline/composed/greedy.sha256)
the 1.x range walker advances by one UTF-16 unit at the wrap after
`apple`. The source has both U+200B and an ordinary space at that
boundary. Lines 5–8 of the `discretionary` case should cover
`157..184`, `185..214`, `215..244` and `245..265`. The old ranges
were `156..183`, `183..212`, `212..241` and `241..261`. The enclosing
paragraph end also moves from 261 to 265. The eight strings, glyph
space and placements do not change.

Six of twelve direct `lineSourceEdges` combinations failed on the
old range walker. They include U+00AD, U+200B, two hidden units and
a real U+0020, U+00A0 or U+2009 retained by the following line.
The updated walker passes all twelve, with 388 passing tests across
21 suites on each package backend. The two updated hosts produce
identical captures for all 31 greedy cases. The original hashes for
the 84 `scalars` and 50 `templateflow` controls hold unchanged.

For the current package follow the [capture recipe](BENCHMARKS.md#capitals-in-composed-paragraphs-2444-2474)
with `greedy` in place of `caps`. Pass the additional flag only to
the Python comparison.

```sh
python3 -B rust/migration/composed/layout.py "$out/greedy-wasm" "$bin" \
  --greedy --corrected-source --report "$out/greedy-locations.json"
```

The flag requires the exact changes above, checks the new slices
against the manuscript and verifies every other byte by reconstructing
the old digest in memory. It neither modifies a capture nor suppresses
a host-to-Rust comparison. Omit the flag for an original host capture
from `11c1826aa`. It must still report a difference at `/pages/0/body/4/0`.

### Native paragraph advances and wire text (#2479)

A paragraph containing a supplementary scalar can now use the same
Rust paragraph breaker as its neighbours. The caller first tries the
word cache. Only a declined run needs the exceptional token scan.
A prepared word has the actual width of the registered face chain,
a UTF-16 interval and the number of extended graphemes. A prepared
token cannot override an internal break or a space. Unpaired units,
duplicate or out-of-order tokens, bad spans and invalid numeric widths
are rejected. The existing typed-array entry point still declines its
unverified input. These advances are local to the composition.

The 84 [scalar controls](BENCHMARKS.md#supplementary-words-across-two-measures-2479)
now match across 259 pages, up from 33 complete cases. All 50
[template transfers](#sending-a-story-to-another-template-2477) now
match, including the narrower receiver with a supplementary word.
The [31 wrap controls](#source-offsets-after-an-invisible-opportunity-2480)
match the corrected hosts. On the unchanged historical controls
only the identified `discretionary` source range still differs.
The comparator always checks the exchange text verbatim.

`fixed_templates` locks the three lines already placed before the
measure changes. It exercises a selection across pages, rejects a
UTF-16 edit halfway through a scalar, replaces a whole word with
a joined sequence, compares incremental and fresh layouts and checks
the old snapshot. `fonts` uses a real covering color face for U+1F4DA
alongside a primary face without the glyph. The source intervals of
isolated, embedded and adjacent fallback glyphs have the original
two units each. This complements the missing-glyph controls in the
differential. No claim is made for arbitrary joining-script words
with internal discretionary marks or every font chain.

Replaying the guarded build against both rebuilt 1.x paths matches
all 346 lines of the 22-document flow check, the 82 source documents
and the 92 story controls on the fields above. The original 61 books
and imports stay at 25 complete comparisons and 3,389 open checks
with their recorded registrations. The controlled aliases stay at 31
and 1,494. The separate object checks stay at 48 and 44. Both long
column and stack replays retain all eight short-run digests each.
Two previously recorded vertical-lr spread cases remain open. The
prepared-word result alone does not close these discrepancies.

### List markers, runs and receiving frames (#2478)

The native measurement at this step uses the document's number
column, the box's own list settings and the correct level-specific
indent for each item. It keeps adjacent items in one vertical run
across a change of kind. The receiver can use a different number
face, bullet, gap, indent, body size or spacing. A name reused on
the receiving template does not by itself repeat a label or title.
A cut after one item may be forbidden even though a legal cut
exists two lines earlier inside the item. The native cutter now
tries that alternative before removing the entire item. The
heading and both minimum-line checks still apply.

The [45 framed lists](BENCHMARKS.md#markers-in-styled-stories-2478-2481)
move from 15 complete comparisons to 44. The four remaining fields
belong to the drawn task control. Both explicit character policies
now match inside and outside frames. The [receiving template
set](BENCHMARKS.md#list-styles-on-a-receiving-template-2478) moves
from 2 to 36 complete comparisons on 73 pages, including renamed
frames, tabs joined to the frame, interrupted list items, the
number column across 9 to 10 and a change of body size.
The `markers` integration tests also check the public panel, the
absence of duplicate labels and a legal internal cut when leaving
one entire item would be forbidden.

With the controlled aliases the 61-document corpus advances from
31 complete comparisons to 39. There are 1,438 open comparisons,
down 56 with no new failures. All three activity workbook editions
(English, French and Spanish), both labelled atlases (English and
Spanish) and three timeline editions (English, Japanese and
Spanish) now match. The separate object comparisons remain at 48
complete with 44 open. All 346 flow lines still match, as do the
82 source and 92 story controls on their selected fields.

Keep the primary registrations as well. They retain 25 complete
comparisons but move from 3,389 to 3,392 open. The primary host
estimated missing glyph advances and Rust measured substitute faces.
After the changes the English workbook's `pasos` sender places 15
lines against 13, and the Spanish receiver places 3 against 5.
Two hyphen array lengths and two source limits now differ, while
one timeline baseline resolves. The other fields in these frames
already had failures. The third profile in #2482 will check the
actual named faces independently. No registration has been changed
in either existing profile.

### Drawn task labels (#2481)

The [list controls](BENCHMARKS.md#native-task-drawing-2481) now
match all 45 framed cases and all 36 transfers. The task suite
moves from 4 to 26 complete cases out of 28. All 109 label
comparisons agree, including the 66 drawn squares. Of the 97
formerly open comparisons two remain. In `faces` and `faces-frame`
the fourth row is an ordinary bullet with family `No such face`.
The 1.x host estimates 16 px and the available substitute advances
11.936 px. Keep both body x differences (4.064 px) in the report.
The 61-placement and 61-object comparisons are unchanged for both
the primary and the controlled font runs where applicable.

The Rust `markers` tests place the square in horizontal, RTL and
both vertical modes. They check the tick direction, display region,
missing glyph count, independent marker color and completion style.
Selecting a body excludes the marker. Toggling a task in flow and
in a template keeps old snapshots readable and gives the same
lines as a fresh composition. The fixed reader has selectable text.
The reflowable version uses one named image in the reader's em,
as in the existing EPUB writer. Only chapters using the SVG receive
the manifest property. Character overrides still need coverage in
the selected fonts. The release host tests passed 309 cases on
each kernel backend.

Run from the root with a new directory. NumPy 2.4.6, Pillow 12.2.0,
PyMuPDF 1.27.2.3 and Poppler 26.10.0 are test tools only.

```sh
out=$(mktemp -d)
(cd rust && cargo build --locked -p postext-engine --features pdf,raster --example task_labels)
PATH="" rust/target/debug/examples/task_labels "$out/files"
python3 rust/migration/task-labels.py "$out/files"
for book in "$out/files/"*.epub
do
  epubcheck "$book" || exit 1
done
verapdf --format text --flavour ua1 "$out/files/"*.pdf
verapdf --format text --flavour 2u "$out/files/"*.pdf
```

EPUBCheck 5.4.0 reports no errors or warnings for all six packages.
All three PDFs pass both veraPDF 1.28.2 profiles. The example
deliberately withholds the host font in reflowable HTML and EPUB.
The PDF includes a text font subset and two small vector glyphs
with Unicode mappings. Both MuPDF and Poppler return ☐ then ☑ in
content order, once each, including in the vertical case. Poppler's
physical `-layout` mode reports the two vertical markers in reverse
order. It can also split the vertical body into letters. This does
not establish assistive technology reading order.

The [24 observations](results/composed/task-labels.ndjson) include
every 23 × 23 px crop at 150 dpi. All three renderers reproduce the
four edges, the expected empty or checked interior, and the blue ink
within one channel level. Pixel equality remains open. Against the
native PNG, the largest channel difference is 59 for MuPDF and 206
for Poppler. Mean absolute differences range from 1.50 to 3.81 and
10.24 to 27.21 channel levels respectively. Retain the first failed
extraction and its resolution in [decision 100](DECISIONS.md#100--make-pdf-task-labels-searchable-as-well-as-visible).

### Task labels across session adapters (#2450, #2481)

The [session suite](session-diff.mjs) with `--idml-import --browser`
now compares 72 sessions, 616 replies and 3,600,850 binary bytes
per host. The Node addon, standalone WASM, Python shared library,
Chromium and Web Worker agree. The new transcript requires a drawn
empty and checked label to have zero glyphs. It checks the geometry
with and without detailed glyph data, edits a source bracket, then
compares the actual PDF and SVG bytes. The last two labels are both
checked. Native protocol tests also verify the color and dimensions
through a single-line request.

The separate `captured_idml_marks` test passed after verifying all
433 distinct input operations against both host captures and the
existing [digest](baseline/idml/marks.json).

### Named faces and actual glyphs (#2482)

[The third registration profile](BENCHMARKS.md#direct-composition-with-named-faces-2482)
leaves the two prior controls intact. The direct run against each 1.x
host has identical placement, selected face counts and diagnostics.
There are 32 complete placement matches out of 61, 30 also free of
missing glyphs. The [first run](baseline/composed/named-rust.ndjson)
records the failed field and location for each of the 1,823 remaining
comparisons. The full report includes both values. Placement excludes
font registration and glyph coverage. Of 173,821 text glyphs, 481
use glyph zero. Inline objects and math add no further missing glyphs
in the lines visited by the probe. Rust selects 55 of 132 ordinals
across all 27 registered families. Counts for text runs, canvas
requests and glyphs are different units.

The English and Spanish workbooks match. In French the title
`Où se trouve l’eau ?` places the narrow no-break space in a
run requesting Baloo 2 at 800. The file lacks U+202F. The line
measures 453.698 px on the host and 458.916 px in Rust. Keep
that difference separate from chips and script coverage. All ten
textbook editions have unresolved placements. The Japanese and
Arabic editions have complete registered text requests and no
missing glyphs. Arabic folio labels in the atlas use the wrong
digits. All nine IDML cases still request at least one unavailable
family.

All 481 missing glyphs select EB Garamond. The `rtl` and `vertical`
controls account for 12 and 7 respectively, despite matching geometry.
The mixed IDML case accounts for 462. Registered script coverage
exists too late in the ordered list to reach the original four-face
measurement stack. Track the correction independently in [#2483](https://github.com/drnachio/postext/issues/2483).

### Coverage past four families (#2483)

The [132-face run](BENCHMARKS.md#selecting-a-late-face-in-rust-2483)
has zero missing glyphs across the 61 documents, including measured
objects. Both host references show identical native changes. The
three affected documents previously had 481 missing glyphs.
Complete placement matches fell from 32 to 30. Open checks rose
from 1,823 to 1,831. Keep these differences visible.

- `rtl` selects Baloo Bhaijaan 2 for 12 Arabic glyphs. Width changes
  from 214.3333 to 165.3333 px. The host requested EB Garamond,
  whose registered regular face lacks the letters.
- `vertical` selects Klee One for seven glyphs. The first central
  baseline moves from 153.8871 to 153.0871 px. The previous run
  placed glyph zero on the primary face's central axis.
- `idml-cjk-rtl-0` has 462 fewer missing glyphs. Its two `t1`
  frames now contain eight lines each. The host has five and nine.
  The second page's `t2` width moves from 1,105.0833 to 1,106.3333
  px, against 1,395.8333 in the host. The original requests include
  Hiragino Mincho ProN and Geeza Pro, both unavailable in this run.

The two earlier profiles retain 25 and 39 complete placements, with
3,392 and 1,438 open checks. Object comparison retains 48 matches
and 44 open checks. Both long continuation suites retain all eight
digests through 5,000 pages. The existing two vertical spread
failures remain. Short-stack word tests separate the original scalar
staging policy from native combining marks. For an A followed by
U+0300 the former solver reserved 20.4 px where the selected face
needed 23.0667. The corrected width and final glyphs match direct
selection of the covering face.

The [session suite](session-diff.mjs) compares 73 sessions, 630
replies and 3,615,643 binary bytes per host across the Node addon,
standalone WASM, Chromium, a Web Worker and Python. It checks the
selected font ordinals, glyph IDs, source edits, selections, PDF
bytes and inflated ToUnicode maps. The edited PDF passes veraPDF
PDF/A-2u and PDF/UA-1. MuPDF still extracts the Arabic word in
reverse when Japanese follows on the same line. That run loses its
odd embedding level on the CJK path. Track this independently in
[#2485](https://github.com/drnachio/postext/issues/2485). A matching
protocol response or character map alone cannot verify reading order.

### Mixed CJK and RTL lines

[ADR 102](DECISIONS.md#102--apply-bidi-levels-after-selecting-cjk-line-boundaries)
now has a [direct replay](composed/directions.py). Run the following
from the repository root. The first command must still report the 25
original failures and return 1. Both hosts are pinned independently.

```sh
python3 -B rust/migration/composed/directions.py rust/migration/baseline/composed/directions-before.ndjson
python3 -B rust/migration/composed/directions.py rust/migration/results/composed/directions.ndjson
```

33/33 cases now agree on levels, visual cluster order and the 46
selected script words' glyph IDs, clusters and advances. The inputs
contain 587 UTF-16 units, of which 581 occur on the composed lines.
All 41 line texts, ranges and widths are unchanged. The run observations changed in 25 cases. The direction
oracles use BMP text. Separate Rust tests include a supplementary
character, mixed selection and hit testing, weak digits, combining
marks, an edit and both vertical axes. The two 22-document layout and
interaction replays remain exact. The 82 source and 92 story controls
and both series of 100 to 5,000 linked pages retain their projections.

The 61-document layout comparisons retain the same 25 primary, 39
aliased and 30 named matches. The named comparison still has 1,831
differences and zero missing glyphs. To diagnose changes below the line
level we also compared the run order, font ordinals, embedding levels,
glyph IDs and cluster bounds of placed text with `d4a6ef9ee`. Three
documents changed. Positions here use zero-based page and block numbers.

* In `idml-cjk-rtl-0` on page 1, block 21, the two words of the
  Arabic quotation and their space change from level 0 to 1. The
  second word now draws first. It uses seven glyphs of family 22
  instead of five. The other word also gains contextual forms.
* In the Arabic children's book, 76 runs keep the same glyph IDs
  but join marks to the base cluster. The Arabic atlas has another
  40 such runs. For example, the mark in `واحدًا` and the preceding
  letter now share the UTF-16 interval [74, 76) within the line.
* Page 3, block 30 of the same atlas no longer draws glyph 3 from
  face 88 for U+200F. The visible parenthesis keeps glyph 1415.

The five-host session comparison now exercises 106 sessions, 861
replies and 3,615,719 identical binary bytes per host. The edited
sample's content stream includes the logical Arabic word in
`/ActualText`. Its PDF/A-2u and PDF/UA-1 checks pass. All 55 original
PDF controls pass the structural comparison and veraPDF again.

Add `--mixed-pdf "$out/edited.pdf"` to the session comparison using
a new output name. Then run the independent reader check with
PyMuPDF and Poppler installed on the test machine.

```sh
python3 -B rust/migration/composed/directions-pdf.py "$out/edited.pdf"
```

The reader check **still returns 1**. Compare the [original](baseline/composed/directions-reader-before.json)
and [new observations](results/composed/directions-reader.json).
MuPDF 1.27.2.3 now recovers the logical word when ignoring replacement
text. Default extraction and both Poppler 26.10.0 modes still return
the code points in visual order. Keep the logical string in the PDF.
Reader and assistive-technology checks remain open in
[#2417](https://github.com/drnachio/postext/issues/2417) and
[#2454](https://github.com/drnachio/postext/issues/2454).

### Folio and page identity

[ADR 103](DECISIONS.md#103--separate-the-folio-sequence-from-the-printed-page-identity)
separates the logical sequence from printed identity. See the [replay
commands](BENCHMARKS.md#folios-before-native-digit-resolution). The
two host captures agree on the inputs, the requested outputs and
the issues selected by [the capture](composed/folios.mjs). Both
the debug and release native builds match all 187 short cases and
all 6,600 pages of the four long books. The offline result is
reproducible without a JS installation.

```sh
python3 -B rust/migration/composed/folios.py rust/migration/results/composed/folios.ndjson
```

The comparison checks physical order, logical values, style names,
printed labels, literal flags, ids, footer text, restart boundaries,
two configuration issue codes and three identity warnings with page
and UTF-16 ranges. Independent Rust tests exercise a changed label,
a changed starting directive, unchanged source elsewhere, old
snapshots, reuse after a restart and an anchor inside a named frame.
The test for streaming holds back the first sheet that needs a total,
including when the first header is hidden. In PDF, an explicitly empty
or numeric label uses a literal prefix. A following ordinary decimal
range resumes its own counter. Arabic and Persian prefixes are encoded
as UTF-16BE.

The primary, aliased and named runs improve by the same 13 labels,
nine on the Arabic children's book and four on the Arabic atlas.
The remaining layout differences are 3,379, 1,425 and 1,818
respectively. Complete matches are still 25, 39 and 30 of 61. The
named run retains zero missing glyphs. The object comparison retains
48 matches with 44 open differences and the spread comparison still
has two open cases. No reference document was rewritten.

The engine accepts integral page counters. The native `start` spelling
remains available as an alias for `startAt`. A standalone Rust view
counts the current publication. It cannot infer the page count of an
independently composed volume that the caller did not provide.
Generated counters beyond page numbers have separate checks under
[#2486](https://github.com/drnachio/postext/issues/2486).

With these controls included, the [protocol replay](session-diff.mjs)
matches 293 sessions, 1,906 replies and 3,615,719 binary bytes across
Node native, WASM, Python, Chromium and Web Worker. It checks every
short case against the 1.x control before comparing the hosts. All
55 PDF controls still pass structural comparison and veraPDF. The
mixed-script PDF is byte-identical to the previous reader sample.
### Generated markers and running chapter numbers

[Replay](composed/counters.py) the [two 1.x captures](baseline/composed/)
using the [measurement commands](BENCHMARKS.md#paper-counters-before-shared-formatting-2486).
Resolving the numeral policy before setting type reduces 249 differing
document/field pairs to 16. The four remaining documents each differ
in page labels and footers, headings, paragraphs and page-indexed
source ranges. Their next chapter must open on the fifth page.
The native run currently opens it on the third (#2487).

The 121 list markers agree on text and geometry including zero, a wide
column, Roman overflow, a nested list and Arabic alphabetic formats.
All 60 note bodies and 22 plate captions agree. The tests for an edit
also inspect the painted origin and the Latin form of a period in
Amiri Bold. Two extra digits move the next word by 1.17 em. A trailing
space or a literal digit in a template must survive substitution.
The visible heading prefix excludes the separator. An empty named
template can suppress the fallback ordinal. A plate can opt out of
updating the running chapter. Marker font selection still uses the
document cascade. An inline formula or a chip measured on the previous
line must never supply a glyph advance in the next marker.

The previous [folio and identity](#folio-and-page-identity) controls
still match on the 187 documents and all four long books. The primary
61-case replay is unchanged at 25 matches and 3379 differences. The
aliased and named runs improve one and two comparisons respectively,
to 39 matches / 1424 differences and 30 matches / 1816 differences.
The old object result and the two open vertical spread cases persist.
The fixtures do not establish parity for independently styled separator
runs, every chapter opener or every publication format.

### Chapter separators and running titles

In `4736c4274`, [ADR 105](DECISIONS.md#105--record-the-purpose-of-each-separator-in-the-pagination-pass)
preserves every observed field of the 104 pinned chapter cases on the
direct Rust path. Both original hosts agree on 605 page labels and
running text, 142 forced separators, 90 extra parity blanks, 256
headings, 374 paragraphs and their 630 page-indexed UTF-16 ranges.
A forced blank keeps the previous running chapter. A parity blank can
adopt the following chapter. This restores all four remaining counter
cases from #2486. The 84 counter documents now match on all 181 pages
and 364 source spans including the 121 marker measurements.

The [native tests](../crates/engine/tests/chapter_breaks.rs) cover
opening exceptions, progress snapshots, empty sheets, physical parity,
running marks, edits and page limits. The probe checks both directions
of each edit against a fresh view. See [measurements and damage](BENCHMARKS.md#chapter-separators-and-local-changes).
The original `PageBreak` expectation caught a regression during
development. That assertion remains in place. The separate
`ParagraphStyle::force_separator` flag carries the extra instruction.

The 187 folio controls and the 100, 500, 1000 and 5000 page books
still agree. The 61-document primary, alias and named-font checks retain
25, 39 and 30 complete matches with 3379, 1424 and 1816 differences
respectively. The object checks retain 48 matches and 44 differences.
Neither the two known vertical spread disagreements nor the outstanding
discrepancies in named frames count as passes. Both current host
backends also pass 451 selected existing TypeScript checks each.

### Placement of reusable modules

[ADR 106](DECISIONS.md#106--lay-out-a-module-in-a-local-area-retaining-frame-identities)
uses a page-level order and a second cached order for the frames inside
each instance. An explicit stack visits nested tracks. It does not
recurse on group nesting depth. Column widths are available before
shaping the contained stories. A final step uses the measured height,
alignment and optional clipping at the track foot.

On the [51 controls](BENCHMARKS.md#placement-of-module-instances-before-the-local-pass-2488)
the direct path agrees on all 59 sheets, 191 module entries and
220 frames. The first implementation matched 46 documents. The five
remaining cases involved whole rows crossing a page boundary. An
overset following a clipped row can also move that earlier row in full.
A row that cannot advance has to keep its overset visible.

The [API tests](../crates/engine/tests/fixed_modules.rs) shorten a
paragraph and check the new position and UTF-16 attribute range of
the following instance against a fresh composition. They verify
weights, nested runs, a two-cell continuation, a 32-sheet case with
shared pending definitions and one oversized row per sheet. They
also query the original snapshot after an edit. The original host's
nine module and grid suites pass 110 tests on
each backend. The two aligned-font organigrams improve from 96 to
six differing observations each. The remaining fields are the width
of a caption anchored to an image within a repeated gallery (#2489).

The native next-page path uses the original design. A transfer to
a different template, interactions with other independently flowing
stories, connector painting and accessibility traversal require
separate coverage. No public interchange format has been extended.
## Repeated captions and row fit (#2489)

Using the [original inputs](BENCHMARKS.md#repeated-grid-anchors-2489),
the native run now matches both original hosts on all 44 documents
with 475 nested frames and all 44 with 1,011 separate frames. Each
suite started at two matching documents. The module controls remain
at 51/51. The first grid pass alone matched 41 and 40. Two more
changes resolved the difference. A label with automatic width needs
a measurement before line wrapping, constrained by its own limit.
A scale trial must also recompute the positions of other members of
the row, including when a later row falls below the available area.

The [native tests](../crates/engine/tests/fixed_grid.rs) check a
three-line caption becoming one line on edit, its source range, the
position of the following row, a reference to a later declaration,
a label above its parent, centered labels at their natural width and
at the maximum, and clipping across two rows. A new composition after
the edit matches a fresh session. The old snapshot remains readable.

In the 132-registration replay the two organigram editions and
`river-places-before` now agree. Across the module and grid changes,
the number of fully matching documents rises from 30 to 33 of 61.
Differences drop from 1,816 to 1,612 with no previously matching
document lost. The controls compare frame and line projections.
They do not certify rendered decoration, accessibility traversal or
routing a continuing module to a different design.
The primary registration still matches 25/61 documents. Four fewer
hyphen fields differ (3,375 observations remain). The explicit same-face
comparison rises from 39 to 42 full projections (1,424 to 1,220
differences). The complementary object checks now match 50/61, up
from 48, with 32 differing observations. Neither font profile loses
a passing document. The paired controls also leave the earlier 25
named jumps, 20 spacing cases, 50 template transfers and the two
known vertical spread differences unchanged.
## Retained sessions with counters and chapter breaks

The [session checks](session-diff.mjs) with `--idml-import --browser`
now include [188 additional controls](composed/counter-cases.mjs).
The native Node addon, standalone WASM, Python using the C ABI,
Chromium and Web Worker agreed on 481 sessions, 4,578 replies
and 3,615,719 binary bytes. The counter and separator checks compare
the expected contents and numbering of the pages against the pinned
original first. This is separate from the direct grid replay.

At `2dd80f479` the locally built release module was 12,029,032 bytes,
the Node addon 11,629,440 and the macOS ARM64 shared library 11,206,944.
The workspace ran 716 tests. A separate engine build with every
feature enabled ran 586 tests. All 50 SDK guide examples passed.
Clippy, Rustdoc and wasm32 checks passed in both configurations.
The 433 IDML mark inputs passed separately. The independent 22-document
layout and geometry replays retained all 346 lines, 2,070 edges and
hits and 346 selections on each original backend. The 55 PDF
structures and all 55 veraPDF checks still pass. These are local
results. Reader behavior, target-platform CI and production paint
checks remain separate.
### Moving between facing pairs and single pages (#2477)

The [52 controls](BENCHMARKS.md#continuations-across-a-fold-2477)
now match all 321 physical pages and 210 frame records. Only six
documents matched before the transfer change. The first routing pass
matched 51. A final unused column had lost its link even though it
still belonged to the chain. Retain the link without making up a
source range. An extra physical view of a crossing frame does not
send a second continuation.

The [SDK checks](../crates/engine/tests/fixed_transfers.rs) exercise
a 12-page sequence with 23 source lines, two crossings and three
parity blanks, links in both directions, a page limit one below the
required count, an empty last column, cancellation and a fresh build
after a deletion. A single opening page can cause an extra blank
before the first receiving pair. The existing 50 template transfers,
139 module and gallery controls and 25 named jumps still agree.
Both original backends pass 247 tests across 12 files.

The 132-registration replay now reaches all five pages for the
German, English and Spanish editions of `magazine-threaded-frames`.
The number of differing fields per edition falls from 146/146/142
to 58/53/49. Across 61 documents, 1,338 observations still differ.
Source breaks around a dropped initial, a pull quote and an image
are among them. In the aligned-font comparison English still ends
after four pages. There are 986 differences in that profile and
3,159 under the primary registration. None of the three gains or
loses a complete match. Continued page-number text requires a
separate test of the actual printed label. A link by itself cannot
validate a marker.

### Printed continuation labels (#2490)

Use [paired.py](composed/paired.py) with `pagemarks` and the
[pinned digests](baseline/composed/pagemarks.sha256). The original
WASM and Node hosts agree. Direct composition now matches all 61
documents, 278 physical pages and 348 lines of generated art. The
[observations](composed/pagemarks.mjs) include text, advance, aligned
position, baseline, page labels, owner, links and the ordinary frame
projection. The first run had 670 differences across 59 documents.

- The sender on the verso points past the facing page to “viii”.
  The receiver points back to “vi”. Named, empty and repeated
  substitutions, queued flows, styles sharing a factory identifier
  and a numbering directive before a multi-page fence are separate cases.
- A supplied callout style list replaces the factory examples. The
  local `note` in the three alignment tests inherits 32 px type on
  42 px leading. The factory's 33⅓ px type on 50 px leading had
  forced an extra page.
- A continuation that switches templates can use up to 16 further
  generations. The last frame retains all unread text, including
  overset. The long case compares the last frame's scale, overflow
  and contents. It does not assert warning equivalence.
- A printed folio can rewrap. In the 130 px control “See page 189”
  sets two lines on 42 px baselines. Its original design block remains
  42 px high. The exchange projection divides that reservation into
  two 21 px slots and compares baselines separately. The [native
  guide](../crates/engine/README.md#follow-columns-and-continuations)
  exposes both the reserved area and each line's painted geometry.

[Chapter jumps](../crates/engine/tests/fixed_jumps.rs) verify distinct
printed labels for identical frame IDs, delivery during progress,
cancellation, retry, snapshot isolation and equality to a new session.
[Reflow](../crates/engine/tests/fixed_transfers.rs) changes an incoming
mark from one line to several while keeping a following mark and all
body fragments intact. Both original hosts also pass 277 tests across
20 suites.

All 187 short folio inputs and the 100, 500, 1,000 and 5,000 page
controls still agree, as do the 84 counter documents, 104 chapter
separators, 25 jumps, 50 template transfers and 52 spread transfers.
The three larger frame projections still match 25, 42 and 33 of 61
documents for the original, aliased and named registrations,
respectively. The previous vertical spread, discretionary source
range and task-face differences remain open.

### Sessions with modules and printed folios

The IDML-enabled [session suite](session-diff.mjs) queries 593
sessions. The Node addon, standalone WASM under Node, Python through
the shared library, Chromium and Web Worker agree on all 5,613
replies and 3,615,719 binary output bytes per replay. The 112 new
sessions add 1,035 replies. The [module and marker checks](composed/session-frames.mjs)
first compare the reference adapter against the pinned 1.x fields,
then the runner compares each adapter's entire reply against Node.

- 51 module documents include 59 pages and 191 instance records
  across the visible and pending windows. Look up each instance,
  including deferred ones, by effective name. Check assigned rows,
  logical boxes, attribute values and UTF-16 ranges. The byte ranges
  must slice back to the corresponding Unicode value. Query a missing
  name on every page, including a parity blank.
- 61 continuation documents check final marker texts, owner links,
  printed page labels, reserved slots, advances, baselines and source
  exclusion. Only selected page requests include all glyph data.
- The [protocol test](../crates/session/tests/protocol.rs) walks a
  16-sheet stack. Each reply lists only one instance and a count.
  A direct name lookup follows a pending card through placement,
  then a stale revision is rejected after editing its attribute.
  The [TypeScript and Python API](../crates/session/README.md#read-an-instance-or-continuation-mark)
  keeps this lookup separate from loading further pages.

The five-host replay checks the current session implementation.
The longer 32-card trial exposed a separate 1.x difference at the
continuation ceiling, tracked in [#2491](https://github.com/drnachio/postext/issues/2491).
See the [page-call samples](BENCHMARKS.md#projecting-assigned-modules-and-continuation-reservations)
for the cost of the new fields.

### Terminal continuation checks (#2491)

[59 controls](BENCHMARKS.md#terminal-turns-and-warning-locations-2491)
now match the two original hosts on all checked fields, covering
1,100 physical pages and 1,051 frames. The 177 ordinary overflows and
37 terminal overflows agree on code category, physical page and the
start and end of the source interval, including null spans. For the
Rust diagnostic API, `frame-overflow` corresponds to `frameOverflow`
and `frameContinuationLimit` uses the exchange spelling. The probe
checks frame identity, scale and overflow in pixels separately. It
does not compare the warning's suggested fixes, localised text,
tried steps or the complete set of 1.x preflight fields.

- In a repeat after 51 hard lines, adding one line leaves the page
  count at 17 and produces a warning on the last page. Removing it
  restores the original pages and diagnostics. Cancelling delivery
  during the last page leaves the old revision readable. A hard
  budget of 16 physical pages fails before the publication ceiling.
- On the last sheet of 32 short modules, 16 instances remain. The
  first reports ordinary excess height in the space it received.
  The last reports the shared cut. Both warnings are terminal.
  With no gap, the zero-height cells start at the foot and each
  reports an individual overflow on the authored sheet.
- Changing a receiving template leaves the initial column wrapper
  intact. A 78-line body starting in two columns needs 13 pages,
  including when the receiver declares one or three. The native
  tests check [changed designs](../crates/engine/tests/fixed_templates.rs),
  [remaining modules](../crates/engine/tests/fixed_modules.rs)
  and [long stress sessions](../crates/engine/tests/fixed_columns.rs).

The earlier 61-chapter comparisons still have 25, 42 and 33 fully
matching projections across the three font registrations. The
[session extract](baseline/composed/session-terminal.ndjson) adds
the final frame name, ID, scale, overflow, diagnostic categories,
source intervals and page numbers to the existing session checks.
The [extraction procedure](BENCHMARKS.md#the-final-receiver-and-the-physical-budget)
validates both host digests before writing a separate file.

The IDML-enabled release replay now includes 652 sessions, 5,967
replies and 3,615,719 binary output bytes on each host. The Node addon,
standalone WASM, Python through the shared library, Chromium and Web
Worker agree. The 59 additional cases exercise the last page and
diagnostic records, including UTF-8 and UTF-16 slices through the same
source. The full frame subset accounts for 171 sessions and 1,389
queries. Both original hosts also pass 163 tests across 11 module,
grid, jump and continuation suites. The Rust workspace passed 726
tests, the full-feature engine passed 595 and 52 guide examples ran.

### Sparse occurrences in a repeating grid (#2492)

The [refit suite](BENCHMARKS.md#trial-grid-placement-inside-a-module-2492)
covers 46 pages, 92 module instances and 1,412 frames. The original
sparse input placed four extra empty frames and disagreed on 60
fields. A repeated piece without a story now leaves an ordinal gap.
Its source remains available to the parser and the repetition limit
still counts it. An explicit styled head can own an empty story.
The other members of a nonempty occurrence remain in the cell even
when a caption is absent.

All 46 comparisons pass. The [parser and planning tests](../crates/engine/tests/composed.rs)
exercise the distinction between an empty head and an empty linked
member. The [edit test](../crates/engine/tests/fixed_grid.rs) erases
a separate caption and restores it without renumbering a later photo.
The 82 source documents and 92 story documents still match both raw
and chapter controls on their respective projections.

### Fit trials with shared placement order (#2492)

Using the [paired controls](BENCHMARKS.md#reusing-grid-placement-order-2492-2446),
Rust now places all 1,412 frames and 92 modules across the 46 cases.
The extra two primary and two secondary frames in `sparse-empty`
are gone. The following occurrence still uses its authored ordinal.
Both release builds agree with the hosts on all 44 `cells`, 44
`cards` and 51 `modular` layouts. All 59 terminal receivers retain
their expected warnings. The group, stack, row, template and gallery
controls also pass in debug, 454 cases in total including these sets.

The sample changes only which work is shared. Tests for a missing
local target, external reference, cycle, temporary subset and later
reuse of the full order cover the general path. The full 61-chapter
sets retain 25 original, 42 explicitly substituted and 33 named
matches, with 50 matches on the additional object fields. The first
two runs have unchanged difference counts of 3,159 and 986. The
parser controls (82 inputs), story controls (92 inputs) and the two
22-document geometry replays agree.

### Inherited box declarations and publication defaults (#2493)

The [inheritance replay](BENCHMARKS.md#inheritance-across-callout-boundaries-2493)
takes its expectations from the public 1.x inheritance function,
the validator and two actual layout builds. There are 248 declarations
and 16 missing-parent or cycle findings. Effective style and warning
matches move from 2/54 to 54/54. The comparison translates only the
path spelling from a native JSON pointer to the 1.x property notation.

The 54 layouts move from 7 matches and 142 differences to full
agreement. The intermediate change that resolved the parent graph
matched 30/54. The remaining cases are nested passages. A supplied
style must still take its own edition's indentation, leading and
type when those fields are absent. An automatic first-line indent
from the built-in note added 42 px to the very first control.

The graph test resolves 10,000 names in reverse declaration order.
A second test bounds repeated expansion without requiring a large
allocation. The public integration tests check unchanged input,
measured body bounds, shared styles after an edit, diagnostics on
both revisions and equality with a fresh composition. The 82 source
cases, 92 story plans and both 22-document layout checks still pass.

The original 61-chapter report retains 25 complete matches and falls
from 3,159 to 2,978 differing fields. With the substituted registrations,
42 chapters still match and the difference count falls from 986 to 486.
The corrections are in the ten editions of the children's textbook.
802/846 frame rectangles agree, up from 686. 785/846 line-break
sequences agree, up from 755. The named-font run retains 33 matches
and the additional object projection retains 50. The remaining
contents rows and vertical geometry require independent work.

### Styles and repeated frames in retained sessions (#2492, #2493)

The [session controls](composed/session-boxes.mjs) add 46 repeated
layouts and 54 inheritance cases. They check source intervals,
frame bounds, scale and overflow against 1.x. A missing parent
or cycle also has to report the original code, offending value,
pointer and suggestion when present. Two edits change only the
second occurrence. Both resulting sheets and their fragments
match fresh compositions.

From `rust/migration` use the two original dual-host captures,
each containing `wasm` and `native` directories. The extraction
requires the original digests, including declaration results.
Write to a fresh directory, then run the
[session replay](session-diff.mjs) with `--browser --idml-import`.

```sh
python3 -B composed/session-records.py --boxes "$refit" "$inherit" "$out/session-boxes.ndjson"
cmp "$out/session-boxes.ndjson" baseline/composed/session-boxes.ndjson
```

At `ebacb44a4` the Node addon, standalone WASM, Python shared
library, Chromium and Web Worker agree across 752 sessions,
6,525 replies and 3,615,719 binary output bytes per host. The
Python integration suite passes 46 tests. Both original kernel
hosts pass the 226 selected TypeScript tests. The C example opens
a two-chapter archive with an empty executable search path.

### Resuming a justified paragraph in a narrower frame (#2496)

The 1.x build at `ad78d5f83` on both hosts produces a blank first
line in `narrow-justify`. Forcing a break in the new setting can
leave a trailing space on a line of its own at the end of the
prefix. Its hard break covers [131, 131) in the paragraph and
[173, 173) in the source. The next line also starts at 131.
The single forced remeasurement now prefers that next line if it
consumes text. Ordinary cuts, hints, authored breaks at a different
position and the fallback to the previous line are unchanged.

Run `composed/bound.mjs` with `--links` as for the other frame
controls. Use `composed/layout.py DIR BINARY --links` on the original
capture and append `--corrected-cut` for a fresh capture from the
corrected source. The latter must reconstruct the original SHA-256
digest by adding one empty line of height 42, displacing the six
following lines by 42 and restoring the paragraph height from 252
to 294. This checks every other byte in the original file. Both
WASM and the native addon produce the same result. All 67 other
documents remain identical. The unmodified digest and the original
timings remain the comparison point for the Rust migration.

### Sideways words and quoted upright runs (#2497)

The [120 controls](composed/sideways.mjs) compare horizontal and
vertical settings, greedy and optimal breaks, short and wide lines,
year and identifier digits, combinations, Greek, Cyrillic, accents,
emoji, Japanese marks, spaces and quoted CJK. Both 1.x hosts reproduce
the pinned bytes with the rebuilt measurement kernel. Native Rust
matches all 120. Reproduction and costs are in the
[paired results](BENCHMARKS.md#vertical-word-breaking-after-2497).

The measure crate checks 117,649 contexts against an independent
left and right neighbour search, plus a paragraph with 100,000
separated numbers. Its token test moves the only legal cut in
three adjacent boxes and checks both solvers. A style boundary
alone must never introduce a break. Horizontal plain text with
isolated characters such as 第12回 stays on the plain path.
Punctuation rules are shared with the CJK cell solver.

The [paragraph tests](../crates/engine/tests/paragraph.rs) assert
actual glyph IDs, source clusters, offsets and advances under both
rotations. An [editing test](../crates/engine/tests/interactive.rs)
walks every grapheme and copies and highlights two upright characters
between sideways words. These tests require the registered faces
to cover their text. The 1.x probes accept vertical-rl only. Both
vertical-rl and vertical-lr run in native tests.

### Contents rows and linked measures (#2494, #2495)

Each placed row has its own `Fragment::contents_entry()`. The
directive owns its manuscript range. `ContentsEntry::target`
identifies the originating heading or part. Use
`Snapshot::contents_destination` to follow the current edition's
physical link. A part without an opening page can direct a reader
to the first following block. The title, subtitle, marker, folio
and leader are distinct. A leader run is decorative and has no
selected text. A split row remains one logical item.

The [contents comparison](composed/contents.mjs) moves from
0/67 to 67/67 documents against the two pinned hosts. It covers
114 pages, 207 entries, 234 lines, 118 markers and 184 leaders.
This checks the text, breaks, entry and line ranges, positions,
baselines, marker fields, leader strings and advances, target
pages and outline sources. Two malformed open-part documents
are preserved separately in the set. Matching a part's reserved
space and label does not validate its artwork. Dedicated part
pages, complex artwork and lists of resources need their own
controls.

The [linked cases](composed/links.mjs) move from 18/68 to 67/68
against the original bytes. In `narrow-justify` the original
contains an empty line of height 42 at the start of the receiver.
It pushes the remaining six lines down. Both rebuilt 1.x hosts
and Rust agree on 68/68 with the [independently checked correction](composed/layout.py)
for #2496. The comparison must first reconstruct the original
digest. The other 67 cases are unchanged.

Run `cargo test --locked -p postext-engine --no-default-features --test contents --test linked_frames`.
The public API tests include repeated turns, differently sized
receivers, shared terminal shrink, unused and skipped slots, source
selection, multiple directives, chapter boundaries, a split inside
a generated row, stale edits, cancellation and comparing edits
with a new session. See [measurements](BENCHMARKS.md#generated-rows-and-linked-receivers-after-2494-and-2495).

Together with the vertical correction, the 61-chapter run retains
25 whole matches with the original registrations. Field differences
fall from 2,978 to 2,892. The children's books lose 88 differences.
In the German and Spanish magazine, the final two frames are empty
in Rust with those fonts. The first now points to the last declared
empty receiver. The 1.x editions still have copy there and point to
the middle frame. These two new differences remain counted. With
the explicit font aliases, 42 matches become 43, differences fall
from 486 to 391, 822/846 frame boxes and 795/846 line-break
comparisons agree. The mixed CJK and RTL chapter now matches in
that run. The two profiles must be reported separately.

### Two contents directives in one publication (#2494)

Use the [publication commands](BENCHMARKS.md#two-contents-lists-before-publication-links-2494).
With PyMuPDF installed for the external test, run the following
from `rust` in the same shell.

```sh
python3 -B migration/contents-check.py "$out/wasm" "$out/native" "$out/rust"
cargo test --locked -p postext-engine --all-features --test reader --test pdf
for profile in ua1 ua2 2u 4
do
  case "$profile" in ua1|2u) file=ua1 ;; *) file=ua2 ;; esac
  verapdf --format text --flavour "$profile" "$out/rust/$file-book.pdf"
done
for format in fixed flow
do
  java -jar "$EPUBCHECK_JAR" "$out/rust/ua1-$format.epub"
done
```

Both original hosts agree on five payloads. In the first Rust
capture, both PDF editions pass all four applicable
machine checks together, despite the missing links. EPUBCheck
reports duplicate IDs `g1` and `g2` in the reflowable book. The
fixed version has the first two rows out of order in its text
layer.

The new files pass all four PDF checks and EPUBCheck 5.4.0
on both editions with no errors or warnings. The independent
decoder checks all twelve PDF annotation rectangles and page
targets, twelve EPUB links and six structure destinations in
the PDF/UA-2 file. A Link owns both the marked text and the
annotation. The repeated dots do not appear in text extraction.
The public Rust tests follow links across chapter boundaries
in both HTML and both EPUB outputs.

A reference to a heading lands at that heading's coordinates.
The 1.x PDF host lands at the page top and uses the first heading
on the page for a structure destination. The native result
disambiguates the two targets on each page. The first and second
contents directives have distinct groups, even with no other
semantic content between them. The 1.x fixed EPUB links to a
page anchor. Native HTML and EPUB use unique heading IDs and
native HTML also exposes the row links. These differences are
intentional and remain visible in the decoder and fixture.
This check does not evaluate assistive technology or visual
identity of the entire page.

### Retained contents across hosts (#2494, #2450)

The [session controls](composed/session-contents.mjs) compare
[207 original entries](baseline/composed/session-contents.ndjson)
across 67 documents. The extractor first checks both pinned
1.x digests. See [the reproduction commands](BENCHMARKS.md#contents-queries-before-exposing-destinations-2494-2450).
Use the same regular, italic, bold and bold italic EB Garamond
faces. Omitting the bold face changes the leader in the explicit
chapter numbering control.

The [protocol replay](session-diff.mjs) with `--idml-import --browser`
now compares 819 sessions, 7,041 replies, and 3,615,772 bytes of
binary results. Node native, standalone WASM, Python, Chromium
and its worker agree. The JavaScript API follows a title edit
and a moved folio on the same handle. Rust and Python also
resolve non-ASCII heading offsets and confirm that glyph details
remain optional. The Python suite has 47 passing tests with
external command execution blocked during in-process calls.

## Linked fitting and an exhaustive replay (#2498)

Use the [linked case driver](composed/linked-proof.mjs) and the
[build instructions](BENCHMARKS.md#alternating-measures-before-bounded-fitting-2498).
Run the driver against both the release Node adapter and the WASM
artifact. Both match the exhaustive collector on 327 documents,
1,429 pages and 11,562 lines. The digest includes the input, all
glyph-bearing pages, continuation addresses, source spans, warnings
and convergence. Compare each document independently. Measurement
counts and timing have a [separate report](BENCHMARKS.md#linked-fitting-with-a-bounded-prefix-2498).

The Rust placement test compares both cursors, each column's
constituent line ranges, offsets, heights and used extent after a
width change increases or decreases line count and leading. It
also verifies exhaustive treatment of negative margins. The
[public integration tests](../crates/engine/tests/linked_frames.rs)
check the default ceiling, repeated measures beside changing ones,
a long split child, a late edit, cancellation, old snapshots and
a fresh composition. Keep the 1.x tests as an independent measure
of editorial fidelity.

## Editing a linked story across hosts (#2499)

Run the [session replay](session-diff.mjs) with `--idml-import`
and `--browser`. The [linked edit cases](composed/session-linked.mjs)
pair 15 active revisions and the same 15 sources opened fresh.
Compare every page with glyphs, UTF-8 caret, UTF-16 edit ranges,
preview, invalidation, convergence counts and diagnostics. Only
the handle-local revision number is removed for comparisons
against the fresh page and caret. All emitted fields are compared
when replaying the same requests across runtimes.

The 10 local cases cover equal, growing and shrinking measures,
a third width, centering, rotation, RTL, both vertical page axes
and vertical frames. The five publication cases cover the default
limit with overset, continuation marks, a break at a different
width, a changed line count and an unavailable glyph. Each local
edit replaces one page. The three-width case counts five paragraph
measurements. The public Rust tests also compare consecutive edits
on one handle, including recovery from a forced overflow.

With `0dc04abcf`, Node native, WASM, Python, Chromium and Web Worker
agree on 849 sessions, 7,421 replies and 3,615,772 bytes of binary
results. Release WASM and the Node addon also match all 327 pinned
page projections with 1,429 pages and 11,562 lines. The C executable
runs with an empty PATH. All 47 Python tests pass. Workspace,
all-feature and guide runs pass 757, 621 and 53 tests respectively.
See [costs by slot](BENCHMARKS.md#retained-edits-in-both-linked-frames-2499).

## Restored text before a pushed frame continues (#2501)

At 24bacdccc both host engines lost a full printed line in three
[reference cases](composed/exclusions.mjs). Two different settings
put the receiver's first word at the same source offset. At full
measure the word starts one line earlier. The sender resolved the
ending offset before it wrapped around the picture and then stopped
at the old line number. The receiver started at the correct word.

The original `exclusions.sha256` is unchanged. Current builds restore
“Without it, tomatoes and” in `thread` and `narrow-tail` and “lettuces
would not grow in summer. A” in `repeated`. Rerun the
[frame exclusion capture](BENCHMARKS.md#frame-exclusions-before-native-line-insets-2500)
into an empty directory on both hosts. Supply `--corrected-exclusions`
along with `--exclusions` when running `composed/layout.py` against
the new output. It verifies all three strings, offsets, widths,
baselines and positions, removes only those rows in memory and backs
out their height and two enclosing range changes, including the hit
result at the center. The entire previous file must hash to its
original digest. All inputs, fonts and other fields still match.

Six targeted tests with a fixed advance failed before the change.
Both the print and editing variants now keep all 28 words, once and
in order, in equal and narrower receivers and on a new sheet. The
tests also check the unwrapped controls, the fourth placed line,
the first offset on receipt and continuity of every source interval.
The four related suites pass 105 tests per backend including styled
lists, intentional hard breaks and the synthetic break from #2496.

## Picture destinations and story exclusions (#2500, #2502, #2479)

On `a4ba02efe`, the [frame tests](composed/exclusions.mjs)
match **75/76** full projections after the line restoration in
[#2501](https://github.com/drnachio/postext/issues/2501). This
includes all 197 line-break comparisons. Use the instructions for
[the original capture](BENCHMARKS.md#picture-fitting-and-forced-segments-before-their-native-fixes)
and point `--exclusions --corrected-exclusions` at a fresh capture
on the two corrected hosts. The comparison reverses only the three
known omissions in memory and requires a byte match against the original
pin. The remaining `vertical-lr` case stays red. The legacy builder
takes horizontal axes on this input. Native Rust accepts the vertical
mode explicitly. Content height is 1347.5591 vs 1475.6693 px and the
first baseline is 113.60 vs 113.16 px. Independent Rust tests check
mask clearance, advances, opposite 42 px column steps, hits and source
selection in both vertical directions.

The [56 fitted picture cases](composed/pictures.mjs) now match for
all frame projections, image bodies, and 61 caption and note fields
including boxes and baselines. The body gets smaller while the lettering
keeps its size. This also fixes the obstacle at the new edge of the
picture. A declared contour wins over a trace. A trace must identify the
current bitmap and threshold. When neither fits the request the engine
uses a rectangle and reports the missing contour. Check a trace after
cropping, and both sides of any page mirror. Cross-page groups, multiple
picture slots, rotated crops and image pixels remain independent gates.

All [72 forced and emergency controls](composed/obstructed.mjs) agree,
including all 126 frames. The final segment can now take a requested
change in line count. Each later segment sees its actual line number.
For very narrow measures the text exposed by `Snapshot::exchange_line_text`
can include a consumed separator. Native glyphs, carets and selections
end before it. The 25 px styled control paints `I-` with an empty
source range on the inserted hyphen. The 7 px version retains the
word intact. Both preserve the spelling after an edit and fresh build.

The [12 direct API tests](../crates/engine/tests/exclusions.rs)
also check polygon and bitmap masks, shared image and prose slots,
fitted caption geometry, invalid traces, cancelled edits and an older
snapshot after a successful edit. The original, aliased and named
61-book projections preserve 25, 51 and 39 complete matches after the
image and hard-break changes. At the start of #2500 those counts were
25, 43 and 33. The named run has zero missing glyphs. It still has
670 field differences. Keep missing families and placement errors
separate. Six additional differences after the first contour step
affect the Japanese and Chinese editions. See
[#2503](https://github.com/drnachio/postext/issues/2503).

## Fitted tabs, titles and directional insets (#2503)

At `5323719ce` the [ribbons](composed/ribbons.mjs) and
[ribbonfit](composed/ribbonfit.mjs) probes match all 99 and 111
original layouts respectively, up from 37 and 23. Both 1.x hosts
give the same projections. All 1,166 prior differences disappear
without changing the original inputs, pinned hashes or tolerances.
This includes the tab rectangle, label and title text, advance,
inline start, baseline, frame placement, fit and body lines. Reproduce
both runs with the [capture and comparison commands](BENCHMARKS.md#labelled-frames-on-the-block-axis-before-the-change-2503).

The [five Rust tests](../crates/engine/tests/frame_panels.rs) use a
registered face. They exercise both directions of vertical progression,
a title losing a line at reduced scale, hit testing after rotation,
source spelling with accents and supplementary characters, a cancelled
edit and a successful edit. A Japanese opening bracket following a list
number keeps its marker gap. An RTL frame containing Latin prose can
tighten. The shared joining table identifies connected scripts.
2,150 TypeScript tests pass on each rebuilt kernel, covering the
vertical, RTL, CJK, frame and callout suites and three kernel checks.

| 61 document comparison | Complete before | Complete after | Field differences before | Field differences after |
|---|---:|---:|---:|---:|
| Original registration | 25 | 25 | 2,852 | 2,800 |
| Same fallback face | 51 | 53 | 283 | 189 |
| Named families | 39 | 40 | 670 | 575 |

The Japanese and Chinese editions of the children's textbook now
match with the shared fallback face. This profile matches 816/846
line break checks, 837/846 frame rectangles and 807/846 line ink
checks. There are still eight incomplete projections, including
two copies of the guide, the Arabic atlas, two IDML examples and
three magazine translations. Named registrations have zero missing
glyphs and 209 substitution diagnostics. Keep these profiles distinct.
The legacy document builder lacks a vertical-lr control. Rust tests
verify it separately. The protocol 1 panel mapping and actual
publication paint require separate checks.

## Fitted frame lettering in retained sessions (#2503, #2450)

The [session check](composed/check-panels.mjs) at `0dd456f91` now
matches 210/210 original projections on WASM and the native addon.
The previous result was 156/210. The same 54 reduced frames failed
on both hosts. Protocol 1 now expresses the tab and title in the
unturned coordinates of the surfaces. Positions, advances, font
sizes and relative glyph geometry are scaled at projection time.
The 1.x exchange spelling can include a consumed trailing space.
This check excludes consumed whitespace when comparing the visible
text. The direct exchange check above compares the complete string.

The [cross-host replay](session-diff.mjs) includes eleven physical
points inside fitted text, two lines of one vertical title, rotated
and mirrored cases and a miss in each of five frames. It compares
all 1,064 sessions, 8,292 replies and 3,615,772 binary bytes on the
native addon, WASM, Python, Chromium and Web Worker with no differences.
The [protocol tests](../crates/session/tests/protocol.rs) also compare
the glyph and cluster arrays of a scaled line with its full-size
counterpart, and check a title supplied by the design with no authored
source. All 21 protocol, 6 adapter and 48 Python tests pass. The
session guide documents [revision-checked hit tests](../crates/session/README.md#hit-test-a-label-or-a-title).

### Original drop cap defects in 1.x (#2505)

At `57070680d`, `no-next` lost its only letter. Without a first
body line no block owned that initial. `columns` gave both column
fragments the same mutable initial. Moving the continuation moved
the first letter too and issued a warning about the wrong lines.
The original [hashes](baseline/composed/initials.sha256) stay
unchanged. Build `packages/postext`, repeat the `initials`
collector in two new output directories and pass
`--initials --corrected-initials` to the comparator. This option
requires the restored A and its three source hits, one deliberately
skipped initial, the single H at x = 0 and no spurious split.
It reverses only those repairs in memory and requires an exact
digest match for the original 90 host outputs. It never writes
a reference or changes a native candidate.

All eight new cases failed before the change. The 79 test files
for initials, callouts, composed reflow, columns and spliced
warnings now pass on both 1.x backends, 798 tests each.

### Reserved space and empty trailing pages in 1.x (#2506)

The original [sinks trace](baseline/composed/sinks.sha256) ends in a
blank page on eleven inputs. The first page fragment took every line
when only the space below the initial was missing. That cut always
advanced to another column. An empty continuation owned no text.

Run the two `sinks` collectors with the current 1.x package in new
directories. Use `--sinks --corrected-sinks` with [layout.py](composed/layout.py).
Two previously empty last pages disappear in the 85 px controls.
Nine other paragraphs now open the last page with the same letter
and their reserved depth. Every warning follows its own paragraph.
The comparator requires all eleven placements. It reverses these
specific shifts, warning addresses and two empty pages in memory
and verifies the original bytes with the pinned SHA-256. No
candidate is modified. Both hosts agree on 80 documents, 250 pages
and the original 720 body lines after the repair. Three regressions
failed before it. The expanded 80-file suite passes on both hosts
with 815 tests each.

## Initials in the visual tree (#2504)

The original [90-case trace](baseline/composed/initials.sha256)
compares paragraph and heading settings, refusals, named styles,
direction changes, frame transfers, punctuation, accented clusters,
the remaining word and body lines. The separate [80-case trace](baseline/composed/sinks.sha256)
checks every body line around a page boundary. See [the baseline](BENCHMARKS.md#paragraph-initials-before-migration-2504)
for collection commands and the two 1.x repairs above for the
distinction between a historical and a corrected run.

The first implementation matches 88/90 corrected cases and 80/80
corrected page sequences, including 144 initials and 720 body lines.
With the original host data the results are 86/90 and 69/80.
`hebrew` and `hebrew-rtl` use a real Open Sans shin in the native
font library, while the registered EB Garamond face in the original
string has no shin. The resulting advances are 112.868390 and
79.818530 px respectively. The paragraph breaks into six and five
lines. See [#2507](https://github.com/drnachio/postext/issues/2507).
These controls keep their red result.

The [Rust integration tests](../crates/engine/tests/initials.rs)
also verify actual ink, logical cluster ownership, out-of-column hit
tests, selections, shaped links, cancellation and repeated placement.
A separate kernel check exhausts 7,560 combinations of length, sink,
rise and available first-column space. Forty tests in the layout
and measure packages pass. The rebuilt WASM and native addon each
pass 827 tests in 84 files. IDML admission of new line roles is
part of the typed projection. A text box for an opening glyph
still needs application-level round-trip checks. A successful
layout comparison alone does not establish reading or PDF parity.

## Font declarations and paragraph initials (#2507, #2504)

Add `--declared-fonts` to the Rust [comparison](composed/layout.py)
for the publication cascade. It affects the candidate's font policy
only. A second run without the flag retains generic registered
coverage. The [symbol tests](../crates/engine/tests/symbols.rs)
verify both compact and extended stacks, alias preference, isolation
between sessions, no primary family, absent glyphs in the letter
alone, paint face identity and strict errors. The numbered-item
case also caught a paragraph-only style applied to list text in the
same group. Limit the override to actual paragraphs as the reader
does.

| Comparison | Original 1.x against default | Corrected 1.x against default | Corrected 1.x against declared |
|---|---:|---:|---:|
| `initials` | 86/90 | 88/90 | 90/90 |
| `sinks` | 69/80 | 80/80 | 80/80 |
| `symbols` (identical original and current hosts) | 47/56 | 47/56 | 56/56 |

The corrected commands require `--corrected-initials` and
`--corrected-sinks` respectively. Each one validates the original
pin independently. The eleven residual default differences involve
actual Hebrew glyph coverage. The declared profile can legitimately
have a missing glyph. It must keep that diagnostic, and a strict
consumer must reject the proof. A successful comparison in this
column does not clear a font error in the original document.

The 61 original chapters still match 25 entire layouts. The same
explicit substitutions as before match 53/61, including 819/846
sets of line breaks, 809/846 ink comparisons and all 846 frame
IDs. Against the last labelled-frame implementation the total
field differences fell from 2,800 to 2,796 and 189 to 179
respectively. The named-face profile matches 40/61, with 132
registrations and zero missing glyphs. The fallback change alone
caused no regression on either of the first two profiles.

## Retaining an edited initial (#2508)

An unchanged `:::paragraphs` fence can isolate a replacement just
like a frame fence. The preview includes the new detached lines
and first-line shape. It leaves the old snapshot intact. A preview
with `preserves_flow == false` describes the natural paragraph,
before wider placement decisions. The following cases still require
a document pass.

- The original or new opening has a warning. A missing letter, a
  strict font error or a change to the required depth must take the
  normal diagnostics path.
- A receiver uses another measure, a sheet has a placement dependency,
  or the actual line on the page differs from the measured line.
- A split, keep or other pagination constraint invalidates the proof.

The [tests](../crates/engine/tests/initials.rs) cover adding and
removing a hanging mark, a first-line lead, changing the width of
a letter, recovery after a missing glyph and strict rejection. The
multi-page test cancels at the first page callback, then commits the
same revision, checks every caret at the start of every line against
a fresh composition and rejects the stale request. The initial occurs
once. Both the old and new ink lie inside the returned damage. The
[driver](../crates/engine/examples/support/opening.rs) verifies all
pages and diagnostics on every forward and reverse edit. Where the
preview promises local replacement it also checks the opening and
all placed body lines against the preview.

## Reading detached initials in publications (#2509)

Build the same example at `7e6a50ba4` and `93fef690e` with the
[original commands](BENCHMARKS.md#reading-words-with-detached-letters-before-publication-changes-2509-2510).
Preserve each output directory and adjacent JSON. From `rust` run

```sh
python3 -B migration/initial-check.py "$out/rust" --before "$original/rust" --native
node migration/initial-browser.mjs --flow "$out/rust"
```

The [checked-in result](results/initial-book-rust-check.json)
compares all ten manuscript paragraphs, including the two without
initials, in both PDF profiles, both HTML editions and both EPUBs.
The direct Cargo example runs with an empty `PATH`. The following
independent consumers are used only during verification.

- **PDF**. Poppler raw text and PyMuPDF each recover 10/10 paragraphs,
  up from 3/10 each. Both profiles have eight replacement spans reachable
  from the structure root. Seven belong to a paragraph. The eighth,
  `Riverside`, belongs to one link with two unchanged rectangles.
  Every page matches the earlier pixels at both 72 and 144 dpi.
  veraPDF passes UA-1 and A-2u for the first file, UA-2 and A-4
  for the second. The 1.x PDFs still score 3/10 in MuPDF.
- **Fixed editions**. The two inline SVGs and the two SVGs packed
  into the fixed EPUB match byte for byte. All seven split words
  are repaired in both selectable layers.
- **Reflowable editions**. Both contain eight styled openings and
  preserve all ten paragraphs. Chrome accepts the `initial-letter`
  property yet the first attempt rendered 0/8 enlarged spans at
  320 px. With a single floated range, [both 320 and 720 px](results/initial-book-flow.ndjson)
  show 8/8 at the declared size inside their own paragraph, with
  the raised initial above the first body line. Both EPUBs pass
  EPUBCheck 5.4.0 with zero warnings.

Both debug and release generate identical bytes. On the separate
four-page contents book the six outputs match the older writer
exactly. All 12 PDF rectangles, 12 page targets, six PDF/UA-2
heading links and 12 EPUB targets still match. The [reader](../crates/engine/tests/reader.rs)
and [PDF tests](../crates/engine/tests/pdf.rs) also cover combining
marks, ideographs, non-breaking spaces, partial links, conflicting
CID readings, cancellation and builds without PDF. A native screen
reader review and complex-script publication checks remain open.

## Detached paragraph openings in retained sessions (#2504, #2507, #2450)

The [controls](composed/session-openings.mjs) compare 396 pages from
226 1.x cases on both WASM and the native addon. All 226 now match,
up from 29 before the session change. That includes 262 initials
and 91 opening notices. Check the word and remaining body length,
line count, sink, letter and punctuation geometry, glyph count,
UTF-8 and UTF-16 spans, notices and corresponding diagnostic ranges.
For the Hebrew and Arabic fixtures compare positions in 1.x logical
coordinates, mirroring the physical origin even where the locale
provides the direction. Each host declares the same face policy.
The alternative registered-face policy keeps its independent native
results. The original hashes for the 1.x controls remain unchanged.

With the IDML reader enabled the [host replay](session-diff.mjs)
now checks 1,290 sessions, 11,400 replies and 3,615,772 binary
bytes per host. The Node addon, standalone WASM, Python dynamic
library, Chromium and Web Worker agreed. The direct JS and Python
tests also exercise preview, a change to the letter, stale revision,
punctuation and rejected fallback policies. The C11 example opened
the two-page Lantern book with an empty PATH. Rust ran 23 protocol
tests, and the Python package passed 49 tests. See [query usage](../crates/session/README.md#reading-or-editing-a-paragraph-initial)
and [transport measurements](BENCHMARKS.md#reading-detached-initials-through-session-queries-2504-2450).

## Receiving a story beside a pushing frame (#2513)

The [linked exclusion fixtures](composed/threadwrap.mjs) now match
108/108 across native composition and both 1.x hosts, up from 23/108.
All 506 frames agree on the breaks of 2,215 lines, their positions,
continuation names and source limits over 181 pages. The original
run had 947 field differences. The [direct tests](../crates/engine/tests/exclusions.rs)
also check the edge of the first four lines with both page directions,
leaving an obstacle at equal width, reflow at unequal width, a new
template, old snapshots and a cancelled edit. The unmasked linked
proof still agrees for 327 stories, 1,429 pages and 11,562 lines.

The 61-chapter comparison keeps 25 complete matches with only
the primary face, 53 with the substituted families and 40 with the
named registrations. With substitutions, field differences fall from
179 to 110 and frames with matching breaks rise from 819 to 828 of
846. With 132 named registrations they fall from 556 to 436 with
no missing glyphs. The three threaded magazines explain these
changes. The Spanish quotation still takes a different number of
lines with the substitute font. Keep those discrepancies visible.

An independent check against the obstacle rectangles found **42
line intersections in 18 cases** even when the hosts agree. In
`end-one-block` the receiver's first line and the quotation both
start at (606, 52). This affects a paragraph continued from inside
a child. [#2514](https://github.com/drnachio/postext/issues/2514)
tracks that error and its separate acceptance criteria. The 108
matches describe the recorded behavior before that repair.

## Resuming inside a paragraph beside an obstacle (#2514)

Run `bound.mjs` on both existing hosts with `--threadwrap` and
`--splitwrap`. Pass the corresponding mode and `--corrected-receivers`
to `layout.py`. The [independent verifier](composed/receivers.py)
checks both original streams against their immutable hashes,
inspects masks and clearances in page coordinates, compares text
to the source of every affected line and checks each changed key.
It rejects changes to a previously clear case, the first sender and
any whole pages before the first intersection. Reviewed output
digests include warnings. Leaving off the correction flag continues
to require the original output.

The original rectangle checks counted 42 and 207 direct line
intersections in 18 and 63 stories. Extending the test to rotated
bounding boxes adds one. Include the clearance around a collapsed
slot and there are 78 and 287 clearance violations in total over 37
and 63 stories. A zero-height slot with no clearance occupies no
space. One with a 12 px gap reserves that space even if its quotation
appears only on the first sheet.

Both hosts now change exactly those 100 stories. No violations
remain. The original host reports lose 75 `frameCovered` warnings.
Three `raggedLine` warnings disappear and five appear as lines
break differently. All other warnings in these cases survive.
The Rust projection matches 108/108 and 72/72. Replaying the
previous native binary against the repaired hosts matches 71/108
and 9/72. The [third comparison](composed/exclusions.mjs) needs
`--exclusions --corrected-exclusions --corrected-receivers`.
In `right-tail` two lines now begin at x=765 rather than 626.
The verifier restores their eight changed fields and the three
earlier #2501 corrections in memory and checks the original hash.
The single existing `vertical-lr` discrepancy stays visible.

The [Rust tests](../crates/engine/tests/exclusions.rs) read each
fragment and caret after varying the width and direction, compare
an edit with fresh composition and read the earlier snapshot again.
The [host tests](../../packages/postext/src/__tests__/composed/reflow/pushedThread.test.ts)
failed six times before the repair. Each backend now passes 2,421
tests including the editing and print paths. The #2495, #2504 and
#2502 obstacle controls reproduce the same bytes. The independent
327-story unmasked proof has no different pages or diagnostics.
The 61-chapter results stay unchanged.

## Retained edits at a receiver mask (#2514, #2450)

The [linked session tests](composed/session-linked.mjs) change a
word in ten of the split stories, including rich text, a hard
break, an initial, mirrored coordinates and a third slot. They
check the visible first four lines in the receiving frame against
the original mask and compare each committed page, glyph, hit,
caret and diagnostic response with reopening the modified Markdown.
An edit replaces `water` with `café` after a quotation and checks
both UTF-16 and UTF-8 positions. These cases take the publication
reflow path. Speculative composition declines rich text and hard
breaks in this set. The other eight previews report that flow can
change.

The Node addon, standalone WebAssembly, Python, Chromium and Web
Worker agree over 1,310 sessions, 11,578 replies and 3,615,772
binary bytes per host with IDML enabled. The native C11 consumer
also read the two-page Lantern archive with an empty PATH. This
replay checks engine binding consistency separately from the
[existing document builder](#resuming-inside-a-paragraph-beside-an-obstacle-2514).
Both current 1.x hosts regenerate the same original SHA-256 for
the 61 matched-family chapter projections.

## Threaded magazine editions (#2515)

Resolve a local style after its alignment and type size are known.
The [title, colophon and quote controls](composed/journal.mjs)
now agree in 114/114 cases, up from 59. In Spanish the quote at
62 mm takes three lines. The extra line in the earlier result also
shortened its neighbouring story. In a plain ragged heading the
interchange string can end with the consumed space. Tracking and a
hyphenation zone select rich measurement. [Rust tests](../crates/engine/tests/journal.rs)
check the visible word, glyph measure and source separately.

A link can point at an empty frame after the story has ended.
The previous nonempty frame owns the closing paragraph delimiter.
The line itself still has just the text. All 60 [terminal controls](composed/storyend.mjs)
agree, up from 26. Check both UTF-8 and UTF-16 across a non-BMP
character, cancel a replacement, then compare the retained result
and both old and new ranges with a fresh layout.

The English, German and Spanish editions now match every compared
field with the common face map and with named faces. Neither profile
loses a previously matching chapter or introduces a new failing path.
All 61 chapters opened and converged in each profile. Under the
original registration two title differences disappear. In Spanish,
two frames now have matching line counts but still differ within the
lines. The first different hyphen in a third frame moves one line.

| Input | Exact chapters before and after | Differences before and after |
|---|---:|---:|
| Original registration | 25 → 25 | 2,796 → 2,794 |
| Same files for each family | 53 → 56 | 110 → 63 |
| Named faces, 132 registrations | 40 → 43 | 436 → 415 |

The common-file check matches 839/846 frame line breaks, 838/846
rectangles and 826/846 ink comparisons. The named run has no missing
glyphs. A matching face name alone cannot establish equal advances.
The two guide copies, one Arabic atlas and two IDML chapters still
differ in the common-file run. These figures predate #2516.
All 327 unmasked stories retain their page and diagnostic digests.
Each of the 180 masked stories matches the #2514 comparison. These
checks cover the selected projections and the separate chapter
reports retain all differences.

## Short final columns and continuation space (#2516, #2517)

Before the repair, the box measured the space under the last child
in reading order. An earlier column could be taller. The unused
space below the final child came out of the available depth twice.
Use the actual group depth when the group supplies the final unit.
A following child still sets the end of the stack.

Seven [host tests](../../packages/postext/src/__tests__/composed/reflow/shortColumn.test.ts)
failed before the change. Both hosts now place all lines at full
size in the four-column control, 18 then 11. Nine initial frames
which previously held nothing now have content. The only removed
warning was the 92.4 px of false overset. The two whole articles
that cannot continue retain their overflow. The native
[public API tests](../crates/engine/tests/fixed_columns.rs)
also click every line in five uneven articles and cancel and
repeat edits at the receiving page. The 1.x exchange range still
uses completed child boundaries for a group split inside a
paragraph. Native editors have `frame_source` for whole source
blocks and `line_source` for the exact text of a piece.

The [independent verifier](composed/short_columns.py) reads the
original archived bytes. All 71 unaffected controls must match
exactly. Each of the 40 changed ones must preserve the ordered
line text, ranges, advance, height and hyphens, and meet the listed
cut. Both backends agree on 2,397 lines over 186 pages. Rust matches
111/111 projections, up from 71. A separate mutation check changed
a page height in one affected and one unaffected record in each
of three sets. All six changes were rejected.

Only `idml-magazine-pages-0` changes among the 61 projections.
With identical font files, the second frame takes 57 lines and
leaves two on the fourth page. All 199 lines retain their order
and metrics. With the original registration and the named profile
the complete article's 250 lines move from 134 + 56 + 50 + 10 to
140 + 58 + 52. This removes one generated sheet, one eight-character
italic run and one request for an unregistered face at that size.
The article's other frames still differ from the native version in
these two profiles. The table counts the original fields again
against the corrected hosts, using exactly the same Rust binary.

| Profile | Full projections before and after | Failing checks before and after |
|---|---:|---:|
| Original registration | 25 → 25 of 61 | 2,794 → 2,748 |
| Same files for each family | 56 → 57 of 61 | 63 → 51 |
| Named faces | 43 → 43 of 61 | 415 → 369 |

Use `--snakes` in the paired recipe with `bound.mjs`. Run
`layout.py` with `--snakes --corrected-columns` for a new capture.
Pass `--corrected-columns` also with `--bound` or `--named` for
captures made after #2517. Omit it for historic captures. The
ordinary `verify.py` checks the original trace digest or verifies
the single reviewed magazine change and reconstructs the original
digest, including parser and template output. The coverage check
also requires the original named profile digest after reversing
the one removed run. All checks are in memory. The original pins
and unadjusted Rust comparison remain available.

## Retain a printed tab at a soft line boundary (#2519)

When the next line starts with a tab, the tab can be part of the
printed text. Both 1.x hosts previously consumed it at the line
break even if an aligned field actually printed it. In the 223 px
example the second line opened five source units too late and
extended a unit past the end of the last word. A hit at the frame
centre selected the adjacent letter.

Five [regression cases](../../packages/postext/src/__tests__/pipeline/text/tabStops.test.ts)
failed before the change. They include a literal, a directive, an
invisible break, a supplementary character and a start stop. Run
`bound.mjs` with `--aligned` and add `--corrected-tabs` to
`layout.py --aligned` when using the corrected package. For the
original capture omit that flag. The verifier checks the seven
corrected line intervals against their actual source text and
six associated centre hits. Reversing just those changes in
memory must reproduce the original SHA-256 digest. The unchanged
128 controls and every line box, tab, leader and other field of
the seven controls participate in the same digest. Changing a
range, a hit or an unrelated width breaks verification.

Both hosts pass the 2,659 geometry, measurement, text and layout
tests. The 61 complete documents in each of the three font
registrations produce byte-identical projections before and after
this correction. The 31 greedy cases still pass the independent
#2480 check.

## Native aligned fields and tab stops (#2518)

The [135 controls](composed/aligned.mjs) compare line text, ranges,
rectangles, baselines, hyphens, stop positions, logical offsets,
alignment, exact leader patterns, rule extents and vertical warnings.
[Placement](../crates/engine/src/paragraph/tabs/field.rs) measures
the following field in the current paragraph. The resolver handles
one-use stops, style inheritance, positions in physical units, em,
percentages, intervals and the current line end. It keeps equal
positions in author order. Threading into another measure recalculates
both the positions and the field anchor. The VDT keeps a borrowed
slice of placements. Selection uses the authored tab once. A repeated
pattern is shaped independently using the contents-row fitter. A rule
emits a line segment in a decoration group.

The unmodified reference matches 128/135 documents, up from 1/135.
The seven remaining differences are the reviewed ranges in #2519.
With `--corrected-tabs`, both hosts and Rust agree on 135/135,
139 frame checks per field, 217 lines, 227 placements, 90 text
leaders, ten rules and four vertical warnings. The IDML price row
now measures 713.4615 px including the initial inset calculation.
An authored paragraph containing only a tab has a source interval
on its owning frame and no ink. An empty generated contents query
has no such interval. A first attempt left that distinction out
and failed the `frame-empty` contents case. Both suites pass now.

The [Rust tests](../crates/engine/tests/tabs.rs) check the actual
separator glyph, rule and leader placement, logical and visual RTL
positions, source ranges including Unicode, both caret affinities,
selections, repeated literal tabs and a linked price list. Replacing
digits before the separator can move the field. Replacing the fraction
leaves its start intact. All four cancelled and retried edits agree
with an independent composition, including the previous snapshot.
The standalone API check varies the width by a pixel over 218
measures. These checks cover native geometry. The projection omits
individual glyphs. Publication structure, combined annotation
processing, vertical alternatives, binding exposure and retained
edits have separate checks.

### Decimal catalog

The reference calls `Intl.NumberFormat` with `latn` digits. Rust
uses a [packed catalog](../crates/engine/data/decimals.txt) of
language, script and region exceptions. Unicode's [number symbol
definitions](https://unicode.org/reports/tr35/tr35-numbers.html#Number_Symbols)
describe the locale data. The [CLDR locale list](https://raw.githubusercontent.com/unicode-org/cldr-json/48.0.0/cldr-json/cldr-core/availableLocales.json)
and the aliases from the script catalog supply test keys. Node 24
with CLDR 48.0 verifies 1,845 cases and 353 twelve-byte exceptions.
The [Unicode license](../crates/engine/data/CLDR_LICENSE.txt)
applies. Cargo embeds 4,236 bytes. No ICU or JavaScript runtime
is required for lookup. Reproduce in a temporary directory with
the repository root as the working directory.

```sh
out=$(mktemp -d)
base=https://raw.githubusercontent.com/unicode-org/cldr-json/48.0.0/cldr-json/cldr-core
curl -fsSL "$base/availableLocales.json" -o "$out/availableLocales.json"
curl -fsSL "$base/supplemental/aliases.json" -o "$out/aliases.json"
(cd "$out" && shasum -a 256 -c - <<'HASHES'
2961ccc06b437a732c689ad59e891b563e6618546b4c4cda7216549d8a0b4528  availableLocales.json
b7011c866f27502ed6f160ca83f2a83fa42bce9fdc2176e60e2c6630961d877c  aliases.json
HASHES
)
node rust/migration/decimal-data.mjs "$out"
```

## Full bidirectional classification and resolution (#2522)

The engine contains the versioned Unicode 18 ranges. Building or
using it requires no UCD download. The default tests read the
existing 4,966 character cases and 19,260 sequence/direction pairs
from the repository. The slow comparison with the external class
file is explicitly ignored in that mode. To run the full
[UAX #9](https://www.unicode.org/reports/tr9/) controls, download
these three [Unicode 18 UCD](https://www.unicode.org/Public/18.0.0/ucd/)
files to a fresh directory. Use the plain filenames, including
the one from the `extracted` directory.

| File | SHA-256 |
|---|---|
| [BidiCharacterTest.txt](https://www.unicode.org/Public/18.0.0/ucd/BidiCharacterTest.txt) | `045b24d2c8ab066951bd32fe8c6b4de34647f72b5b1c7df0265f24ab53573e01` |
| [BidiTest.txt](https://www.unicode.org/Public/18.0.0/ucd/BidiTest.txt) | `9af2f882a4ab50912e388f069a673b94eacd82fa6d07d20a3ff7f3c759e905aa` |
| [DerivedBidiClass.txt](https://www.unicode.org/Public/18.0.0/ucd/extracted/DerivedBidiClass.txt) | `d9e23222522551348ea1ccfbb4f62efbf98982afb95840f8959c08ed992c5607` |

From the repository root, with the current WASM and native addon built,
set `POSTEXT_UCD_DIR` to that absolute directory.

```sh
export POSTEXT_UCD_DIR
(cd rust && cargo test --offline --locked -p postext-bidi -- --include-ignored)
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 pnpm --dir packages/postext \
    exec vitest run --testTimeout=180000 --maxWorkers=1 src/__tests__/rtl/bidi.test.ts
done
```

The Rust fixture reader checks the full case counts when the directory
is set. It rejects a missing file or an accidental subset. The
complete replay includes 91,707 character records and 770,241
sequence/direction combinations from 490,846 class sequences. It
compares embedding levels and visual order, including removed
controls. The independent class reader applies the UCD default
ranges and explicit overrides to all 1,114,112 code points. A
second test compares the compiled classifier with the original
ranges, all 65,536 individual UTF-16 values including unpaired
surrogates and all 1,048,576 valid supplementary pairs. Each
pair must preserve its tail. Lengths around the batch threshold
exercise both the classes and the bitmask used by the resolver.
Four simultaneous workers check 384 dependent calls with changing
paragraph direction, controls, empty text, combining marks and emoji.

The production classifier passed all eight Rust checks with the
external data. The rebuilt WASM and Node addon each passed 27 bidi
checks with the full data and 2,132 tests in the wider typography
and layout panel. The workspace passed 827 tests, the engine passed
680 with all features and the SDK passed 58 documentation examples.
All 441 paired layout records, 327 full session digests and 7,000
replies on 829 session cases agreed with the previous results.
The 61-book comparisons remain at 25 exact with primary fonts, 57
with identical aliases and 43 with named faces. None of their open
differences disappeared from the report.

The timing comparator initially treated request counts as output.
It now reports cold and retained costs independently of content.
Four deliberate mutations still fail. The captured reference records
and content digests remain unchanged.

## Reading aligned fields through a session (#2518, #2450)

After [ADR 140](DECISIONS.md#140--preserve-aligned-fields-as-line-details-in-sessions),
the [original test](BENCHMARKS.md#retained-field-evidence-before-the-session-projection-2518)
passes 135/135 on both release modules, from 7/135. Fields must
resolve to the directive or literal run at both UTF-8 and UTF-16
boundaries inside the placed line. The protocol checks the advance,
alignment, fitted repetitions or rule, warning ranges and ownership
of the leader. Rust compares plain and ruled RTL boxes with actual
selections. Repeated literal stops have distinct bounds and the same
source. A forced break changes the origin of the next row.

The [session suite](session-diff.mjs) covers 1,445 sessions, 13,341
replies and 3,615,772 binary bytes on the native addon, standalone
WASM, Python, Chromium and a module worker. The four replays agree
with the native transcript. The 327 older full-page digests also
agree, across 1,429 pages and 11,562 lines. A C11 build opened the
two-page Lantern project with an empty executable search path.
The workspace passed 830 tests, the engine passed 682 with all
features and the SDK passed 58 documentation examples. The native
protocol passed 24 cases, Python passed 50 and TypeScript passed
42 focused tests plus type and lint checks.

Use [one line's stops](../crates/session/README.md#reading-aligned-fields)
when a toolbar needs only that information. This verifies the
retained projection. #2523 checks the physical drawing and the
reading editions independently.

### Fit of price columns in a reading system (#2525)

Run the aligned publication commands with the 1.x artifacts from
`8fd1ed40e` as the reference. Pass `--require --corrected-epub` to
[the archive check](fields-check.py) and `--require` to
[the browser check](fields-browser.mjs). Both rebuilt hosts retain
the original fixed HTML, fixed EPUB and two PDFs byte for byte.
Only the Azúcar and Sal rows in one XHTML member change. Both
EPUBs pass EPUBCheck. All 48 words, both link labels, the page
marker and the hard break remain. Both releases of the PDF pass
all four applicable veraPDF checks across the pair.

At 200, 320 and 720 CSS px, all 26 cells now fit inside 12 rows.
The dialogue columns still align when a row starts at an end stop.
An initial page marker or anchor stays with the first real cell.
The fixed layers keep 15/15 starts and both link targets. See the
[separate measurements](results/price-epub). The EPUB suite passed
416 checks with 36 skipped on each host. Three focused regressions
failed on the original writer. #2523 tracks the direct Rust writers.

### Mapped decorative leaders (#2524)

[The native field proof](results/leader-fonts) passes
`fields-check.py --fonts` against the 1.x exports. The same
check rejects [the pinned Rust control](baseline/fields-book).
Both PDF generations now have the correct reading for all 550
painted glyphs, including 26 en dashes used only as decorations.
All four veraPDF checks pass. Both extraction tools still return
the same 48 words. Eight decorative groups remain outside reading
order, with empty replacement text. The two annotation rectangles
and reachable links survive. Comparing the Rust PDFs immediately
before and after this change gives identical glyph origins and
pixels on both pages at both 72 and 144 dpi.

The [font tests](../crates/engine/tests/leader_fonts.rs) inspect
the actual font streams, including one shaped `fi` glyph, a contents
leader, a pattern with spaces and a glyph also used by ordinary text.
A tab painted with a space glyph keeps the normal U+0020 mapping
for that CID. Literal tab positions remain in the VDT. The 49
targeted layout and PDF tests and all-feature Clippy pass.
This result leaves rule geometry and reading editions to #2523.
It does not settle the separate assistive-technology work in #2417.

### Read aligned text in a publication (#2523, #2518)

Use [the physical proof](fields-book.json) and the commands in
[the benchmark log](BENCHMARKS.md#aligned-fields-in-reading-editions-before-2523).
Run both `fields-check.py` and `fields-browser.mjs` with `--require`.
These checks compare independent properties of the same book.

- The display list and `PlacedLine::tab_rule_bounds` use the em
  retained at composition. A rule is centred 0.1 em below the
  baseline, with thickness 0.05 em and a floor of half a document
  pixel. Leading and the next run's emphasis are independent of
  both numbers. The clip test includes the rule's ink.
- PDF has 550/550 matching glyph IDs, including the 26 glyphs
  checked in #2524. Both rules match the 1.x drawing within .001 pt.
  Both link regions and their structure tags remain reachable. Two
  extractors recover the same 48 words. The four veraPDF checks pass.
  At this stage the effective em still differs slightly in some
  renderers. [#2526](https://github.com/drnachio/postext/issues/2526)
  measures this difference independently.
- Fixed HTML and fixed EPUB position the reading layer by the
  physical left and right edges of each shaped field. The tab
  remains one selectable character. At widths of 320, 850 and
  450 CSS pixels all 15 field starts are within .027 pt of the VDT
  and both links respond at the text. Formerly 0/15 and 1/2 passed.
- Reflowable HTML and EPUB preserve the authored hard breaks and
  allow the other lines to wrap again. At each of 200, 320 and
  720 CSS pixels all 26 cells fit inside 12 rows, both dialogue
  columns align and both links survive. The ten decorative guides
  are visible borders with no text. Both EPUBs pass EPUBCheck.
- [Reader regressions](../crates/engine/tests/reader/fields.rs)
  include supplementary characters, repeated tabs, a note, a linked
  initial, an inline rule and one row crossing pages. The VDT
  [offset regressions](../crates/engine/tests/field_offsets.rs)
  found two different origin errors. A detached initial had shifted
  the first tab onto the final letter of the label. A receiver of a
  rebroken suffix returned offset 10 on a line starting at 20.
  Both now return original paragraph offsets and the right run
  ordinal. Source, hyperlink and appearance are checked separately.

The evidence covers the fixture, independent XML and navigation
checks and a Chromium reading environment. Fixed copying on arbitrary
rotated frames and testing with actual assistive technology remain
separate. No released host default changes.

### Reading a note exactly once (#2527)

Use the [paired reader commands](BENCHMARKS.md#reading-a-resolved-footnote-before-2527)
with [note-reading.py](note-reading.py). Both recreated differential
reports match the [original reader results](#reading-formats) byte
for byte. The nine known differences stay visible. The duplicate
label added two observations in the [failing replay](baseline/note-reading/read.diff.txt).
All four EPUBs from the [corrected run](results/note-reading)
pass EPUBCheck 5.4.0 with no warnings.

[The note tests](../crates/engine/tests/reader/notes.rs) cover
superscripts, inline numbers, Roman and templated labels, em and en
spaces, multiple calls, a link, emphasis and a real digit immediately
following the number. [Citation checks](../crates/engine/tests/citation_pages.rs)
include numbering restarted on each page and two kinds of note in a
single paragraph. A placed generated note has the same reading and
span indices as the composed lines. Its unnumbered source stays in
the citation edition. The return link has no authority over the text.
The Word manuscript, fixed-page, review, import and note suites
still pass, as do the IDML writing checks.

### Physical PDF text and graphic origins (#2526)

[ADR 143](DECISIONS.md#143--emit-page-text-in-physical-points)
keeps the VDT in document pixels. The page stream emits the font
em, text origins, stroke widths, clip paths and image destinations
in PDF points. The writer projects a translated group's origin
directly into the same bottom-left point space as its annotation.
It applies the page reflection twice locally, once to cancel the
parent reflection and once as part of the computed placement.
A nested or rotated drawing retains its local coordinate system.
SVG resources, Type 3 glyphs and equations also keep their own
design units. No raster correction is applied.

Repeat the [physical specimen](BENCHMARKS.md#physical-type-across-layout-resolutions-before-2526)
with `--physical --exact-pixels`. Pass `--require --exact-pixels`
to [fields-check.py](fields-check.py). The [320 sizes](results/type-size/rust.json)
now have zero em disagreements, down from 84. The 2,880 glyph IDs
are unchanged. Their largest origin error is .00003052 pt. Both
specimen densities have zero changed pixels. The [field proof](results/physical-fields)
matches all 550 glyph IDs and all eight full-page raster comparisons
(two pages, two PDF generations, two rendering densities).

[Full pages](results/type-size/dpi.json) from the PDF probe at 72,
144 and 288 dpi are identical to the original 1.x exports for all
23 standard, 14 extended and 18 print cases. Before this change all
57 pages differed at each scale. In an intermediate run, rounding
the translated origin of a widget still changed 14,786 pixels
across nine PDFs at 144 dpi. The [regression](../crates/engine/tests/pdf.rs)
now checks the origin against the annotation in the actual stream.
The 75 PDFs agree on structure, boxes, navigation and attachments.
The four validator runs pass 29, 16, 10 and 39 checks respectively.
The visual and conformance checks are independent.

Keep [vector artwork](#vector-art-in-pdf) distinct. At 144 dpi,
15 of 27 full pages now match. Twelve still differ with 782,067
changed pixels in total. The [independent art comparison](results/type-size/art.ndjson)
still has 12/27 exact crops at 288 dpi and a maximum interior sample
error of three channel levels. The original host drops two drawings.
The strict comparison continues to fail. The earlier diagnoses
about opacity, gradients and filters still apply.

Run from `rust/migration` with the directories from the original
control runs. For each of standard, extended and print, set `host`
and `candidate` to the corresponding host and Rust folders.
Keep `old` and `new` for the separate publication examples before
and after the change. Use `--initials --smoke` for the opening
example and `--smoke` for the generated contents example.

```sh
for dpi in 72 144 288
do
  python3 -B pdf-paint.py "$host" "$candidate" --dpi "$dpi" --exact-pixels
done
python3 -B physical-books.py "$host_toc" "$old_toc" "$new_toc" --exact-pixels
python3 -B physical-books.py "$host_caps" "$old_caps" "$new_caps" --initials
```

- [Contents pages](results/type-size/contents.json) match in all
  24 comparisons. All twelve PDF and twelve EPUB destinations
  still work. The PDF 2.0 edition has six heading targets.
- [Paragraph initials](results/type-size/initials.json) retain
  eight marked opening spans per profile, the four link rectangles,
  all SVGs and complete text in two independent readers. The
  second page is identical. The first page still differs in 49,
  93 and 205 pixels at the three scales, per profile. At 144 dpi
  the original clips 19 pixels of the opening quotation mark at
  the body edge. Another 74 lie over the acute on the initial A.
  The original paints a base and combining mark. Rust paints the
  single shaped glyph and preserves the two input scalars. The
  [strict option](physical-books.py) `--exact-pixels` still reports
  these differences. Neither the reference nor the text is changed.
- All four reader artifacts in both examples are byte-identical
  to the preceding Rust build. Both PDF generations and the fixed
  and flowing EPUB of each of the three proofs, including fields,
  pass their machine validators. Passing does not establish
  assistive-technology equivalence.

## Explicit orientation in vertical text (#2528)

The first [release replay](results/composed/ruby-orientation-layout.json)
uses the inputs and fonts from [the original measurement](BENCHMARKS.md#ruby-and-explicit-orientation-before-2528).
Only five of 115 projections changed. `vertical-manual`,
`vertical-mixed`, `vertical-numbers`, `vertical-sideways` and
`vertical-upright` now agree with both 1.x hosts. Complete line
and frame matches rose from 80 to 85. The 30 remaining documents
have 85 differences and zero missing glyphs in the base text.
Annotation ink is a separate comparison.

The native solver accepts optional cluster boundaries and advances
for sideways text. This preserves the source and font coverage of
`:sideways[本ABC]` through the ordinary CJK solver. Word-oriented
prose can also include explicit upright and combined cells.
A combined group uses the same horizontal scale through script
and face changes. Test horizontal controls, column progression in
both directions, combining marks, an astral ideograph and UTF-16
intervals with `cargo test --locked -p postext-engine --test
paragraph orientation::`. The 61 existing vertical, CJK and
binding suites passed 773 tests on each rebuilt 1.x backend.

On the same M4 the explicit group now takes
[.0529/.0537/.0557 ms](results/composed/ruby-orientation-rust.ndjson)
in the warmed release probe (101 compositions), with 650 requests
and 939,476 bytes at the median. The earlier run used 673 requests
and 947,144 bytes. The plain control used 621 requests and 688,437
bytes on both. The timings are too close to establish a speedup.

## Vertical reading transport (#2529)

The vertical Zhuyin control contains 紅 with the reading ㄏㄨㄥˊ.
The segment already identified the separate tone mark as upright.
Both 1.x display lists lost that instruction. A consumer could
turn the mark sideways while using exactly the published offsets.
The optional `DisplayAnnotation.upright` flag now follows its VDT
counterpart. Horizontal lines and ordinary readings omit it.

The new display-list test failed on the missing property. The
display list, formatted Word, CJK and vertical suites now pass
930 tests per backend, one skipped in each. The two builds
produced identical traces. [The verifier](composed/ruby_tone.py)
requires equality between the VDT and the displayed reading. It
then removes exactly one property from the tone in the **paint**
portion of that one record and checks the original SHA-256 digest
over all 115 records. Every other byte is pinned. The original
hash in [ruby.sha256](baseline/composed/ruby.sha256) is unchanged.
This gate covers the transport of the author's instruction. Each
writer needs its own rendering test.

## Reading geometry and glyph coverage (#2528)

A Rust caller can now iterate `line.readings()` without a parser, a
JSON copy or a display backend. `Reading.base` is in paragraph UTF-16
units, `Reading.source` in the owning block. The reading's own local
glyphs are in `ReadingRun.line`, placed from the aligned base-line
origin by `ReadingRun.origin`. The base keeps its own logical text,
selection ranges and source map. `Reading.ink_bounds()` returns the
physical ink in local axes. `PlacedLine::reading_bounds` adds line
placement. Apply the enclosing fragment transform for page coordinates.
The VDT reports both the measured base advance and the one exported
by the 1.x interchange at a line edge.

Use the [original procedure](BENCHMARKS.md#ruby-and-explicit-orientation-before-2528)
for probes built from b2e5ac7c9. With the current Rust example add
`--corrected-readings` for traces generated at or after e7b6e8f28.
Omit that flag for original traces. The [reading check](composed/reading_ink.py)
is independent of the frame projection. It uses the original base
and display strings, the UTF-16 positions within each line, group
membership, available word identifiers, allocation, insets, spacing,
reading widths, side, fonts, colour and displacements of each run.
It also requires actual ink, non-empty glyph output and no missing
glyphs. Whole-page image similarity is outside this check.

| Verified registration profile | Before | With readings |
|---|---:|---:|
| Complete projections, 115 controls | 80 | 115 |
| Projections with matching breaks | 89 | 115 |
| Differences in measured frame and line fields | 102 | 0 |
| Attached readings | 0 | 157 |
| Shaped reading fragments | 0 | 165 |
| Reading glyphs | 0 | 510 |

The [report](results/composed/ruby-composition-layout.json) retains
the discrepancy in the old display list from #2529. The corrected two
hosts also agree, including the upright tone. None of the 510 glyphs
is missing. In the full 61-chapter replay, binding all requests to the
same verified font bytes restores the fourth line, discretionary mark
and original ranges in frame t1 of `idml-reference-1`. The total moves
from 57 to 58 full projections and from 50 to 45 differences. With
the default and name-based profiles the legacy host reports unmeasured
Minion Pro in this frame and produces three lines. Rust uses registered
fallback glyphs. Both profiles now have a length mismatch in all five
line comparisons there, including baselines. Their totals move from
2,748 to 2,749 and 369 to 370 respectively. No previously matching
document was lost. All three profiles retain the original imported
spelling. Font substitution remains a separate problem under #2482.

Tests also cover a paired word with a bold second base next to another
reading, horizontal and both vertical directions, a group wider than
its measure, full-sized kana, literal tabs, a forced break, supplementary
characters, missing glyphs, mixed RTL runs, inline equations, linked
bases, new font registration, reusing a worker and clearing the cache.
The shared plan checks the growth of every prefix and suffix against
a fresh fit for all tested alignments. These results cover VDT ink.
Pixel placement, editing, export, emphasis dots and other annotations
need independent checks.

### Selecting and editing the base

`Snapshot::reading_source(fragment, placed, index)` resolves a
verbatim base in a chapter or resource field. Its returned range
includes UTF-8 bytes and UTF-16 code units. A hit over the reading
returns the base's source and a caret on the nearest cluster of
that base. The highlight includes the ink when the selected range
contains the whole base. Selecting part of a group leaves the
rest of its text unselected. No extra caret stop is added inside
the pronunciation.

The [interaction cases](../crates/engine/tests/readings.rs) exercise
all six bases from the publication control, three writing modes,
three frame turns, marks outside the advance box, immutable old
snapshots, damage bounds and equivalent composition after editing
only a pronunciation. The hit test uses the inverse frame mapping.
A generated label with no editable source has no invented interval.

## Annotated Japanese publications (#2530, #2528)

Repeat the [before experiment](BENCHMARKS.md#reading-paint-and-vertical-extraction-before-2530) with
FontTools available and `--require` on `reading-proof.py`. Use a
fresh directory for every run. Compare the [untouched controls](baseline/reading-book.json)
and the [native replay](results/reading-book.json). The two original
JavaScript hosts reproduce all ten publication files byte for byte.

Both native PDF profiles preserve the thirty base glyphs and draw
all sixteen reading glyphs in the configured colour. The verifier
visits the six `Ruby` elements in structure order, follows the `RB`
and `RT` references, checks their parent references and marked content,
then checks Japanese language, pronunciation and the linked fifth
reading. All four files extract the authored base exactly once with
default, layout and raw Poppler and with MuPDF, after removing
whitespace. The control still records the two repeated suffixes in
MuPDF. The [writing mode decision](DECISIONS.md#146--encode-the-actual-writing-mode-of-each-pdf-run)
explains the change in vertical order.

| Axis | Equal contours | Vertical alternates | Differing pixels at 72 / 144 / 288 dpi |
| --- | ---: | ---: | ---: |
| Horizontal | 46 | 0 | 0 / 0 / 0 |
| Vertical, right to left | 19 | 27 | 1,684 / 4,281 / 10,363 |

Counts apply separately to UA-1 and UA-2. The [outline check](reading_outlines.py)
compares the embedded outlines with the original JP face and its
`vert` substitutions. Both vertical subsets draw the brackets with
the expected substitutions. The 1.x writer also keeps nominal kana
where the shaper uses a vertical variant. The native PDF uses the
shaped forms. Every differing pixel lies within the union of those
changed glyph bounds with one pixel of antialiasing allowance.
The four changed origins are を and three occurrences of た. The
face reports a vertical origin of 881 units for these glyphs. At
18 pt the difference from 880 units in a 1,000-unit em is 0.018 pt.
The verifier recomputes this from the glyph bounds and `vmtx`.

The URI in both orientations stays the same. The linked reading
extends the clickable base by 3.568 pt at the bottom horizontally
and by 0.406 pt to the left vertically. The check recomputes the
union of the base and the four actual reading glyph boxes. It
rejects an oversized link as well as a clipped one.

veraPDF passed the eight profile checks across both axes. Both
reflowable and fixed EPUBs passed EPUBCheck 5.4.0 in both directions
without warnings. All four HTML and EPUB variants retain the six
`rt` elements and their link. Fixed pages and the standalone SVG draw
the six coloured readings. Standalone page SVG carries no live URI.
Reflowable readers keep the semantics and rely on the reader's
presentation. This test does not establish exact CSS colour in reflow,
vertical left-to-right extraction, assistive technology output or
parity for all fonts. The [Rust tests](../crates/engine/tests/readings.rs)
also exercise left-to-right columns, rotated frames, sideways Latin,
combined numbers and distinct links.

## Query and edit a pronunciation through a session (#2531)

Use the [retained line operation](../crates/session/README.md#reading-a-pronunciation)
or borrow `Line::readings()` in Rust. Both use the same source
resolution as `Snapshot::reading_source`. No session client parses
the annotation. The [offline experiment](BENCHMARKS.md#reading-projections-before-2531)
starts with 42 inputs captured from the two 1.x backends. Its
[checks](composed/session-readings.mjs) now pass in WASM and the
native addon, with 72 placed readings. They include the rendered
parts, union of ink, base width in the interchange, source bytes,
UTF-16 positions and the relation between the bases and their runs.
One base glyph 日 is still missing on each of the two JIS controls.
Each case names that exact gap and requires full coverage of its
pronunciation.

[Three additional sessions](composed/session-readings.mjs) hit a
specific point in the first reading in horizontal text, right-to-left
columns and left-to-right columns. Selecting the base covers the
point. Previewing a shorter pronunciation preserves the original
query and page. The commit reports paragraph reflow and a single
damage rectangle. The old revision is rejected. The preview and
committed reading geometry match after attaching the committed
source ranges. The [native edit controls](BENCHMARKS.md#retained-edits-to-a-japanese-reading-2531)
exercise the larger fallback separately.

The [complete replay](session-diff.mjs) with `--idml-import --browser`
matches the native addon on standalone WASM, Python with an empty
executable search path, Chromium and a module worker. Each comparison
covers 1,490 sessions, 13,551 replies and 3,615,491 binary bytes.
The initial browser run exposed a signed zero in six line-edge
displacements. A zero left overhang could become negative zero on
negation. The VDT stores positive zero for either zero displacement
and keeps every nonzero displacement. The original strict comparison
still distinguishes both signs.

A separate replay on the previous 1,445 inputs against the library
before this change found one additional projection in 13,341 replies.
The [imported Japanese story](idml/session-cases.mjs) gains the four
readings of 縦, 書, 物語 and 灯台守 and four run indices. Removing only
those fields reproduces the previous response exactly. Binary replies
are identical. The older [aligned field run](#reading-aligned-fields-through-a-session-2518-2450)
predates several changes. Its 281 extra bytes are confined to four
PDF exports, a PDF companion, its containing archive and two HTML
exports. Differences in the companion size, tab offsets after
initials, imported line fit and missing-glyph diagnostics also
precede the new session operation. No archived digest was replaced.

### Copying the base once in the 1.x writer (#2530)

The [earlier report](results/reading-book.json) preserves the MuPDF
duplication. The [direct comparison](results/reading-order.json)
adds the corrected 1.x files and the original file hashes. For a
repeat, run the [two orientations](BENCHMARKS.md#reading-paint-and-vertical-extraction-before-2530)
on the current build. Add `--require --require-host` to
`reading-proof.py`. To compare the original artwork too, use the
same 1.x build commands with the PDF package from 77dd8732a in a
separate directory. Pass the original output prefix, without `-h`
or `-v`, to `--previous-host`.

```sh
python3 -B rust/migration/reading-proof.py "$out/wasm" "$out/native" \
  "$out/rust" "$out/checked.json" --require --previous-host "$earlier/wasm"
```

The two 1.x backends still agree byte for byte. The new and old 1.x
outputs agree on HTML and both EPUBs. In each of four PDFs, the four
base replacements end before the corresponding reading glyphs. Each
line with a pronunciation has an additional empty plain replacement.
The test walks the structure tree, resolves the MCIDs back to the
page and checks the pronunciations on `RT` in logical order. The
first three pairs use ids 1/6, 2/7 and 4/8. The link still owns
pair 13/15. All six pairs remain searchable in the structure.

The first attempted ordering recovered the base text but shortened
the first Poppler word box from 180 to 108 pt and indented three
lines. See [decision 148](DECISIONS.md#148--paint-a-pronunciation-after-the-complete-base-line).
The final output agrees exactly with the original on Poppler default,
raw, layout and bounding-box output, including whitespace. MuPDF now
extracts the base once. The URI and rectangle, all 46 glyph characters,
sizes, colours and origins, and all 12 raster comparisons at 72, 144
and 288 dpi are unchanged from the 1.x artwork. Both profiles passed
both relevant veraPDF checks in each orientation. This comparison
leaves the recorded differences between native and 1.x vertical forms
intact. It does not measure screen reader output.

## Part opening bands and source queries (#2533)

The [extended result](results/composed/part-extended.json) and
[baseline](baseline/composed/part-extended.json) cover the same
127 comparable documents and one deliberately invalid configuration.
Run the part example from [the benchmark guide](BENCHMARKS.md)
with `--extended` on both host calls and add `--check-reviewed` to
the Python checker. Its `--require` flag continues to demand zero
differences. The reviewed check requires the two specific unmodified
1.x projections and pins every field of their Rust counterparts.
All other documents must match within 1e-8. It also checks the
unresolved glyph warning on the astral character and the invalid
three-column spelling.

125 complete matches, up from eight. All 127 agree on the part
sequence, running text, folios, blanks and block sources. The
`trim` case gives 1.x bare numbers for bleed and mark offset
and gets nonfinite positions. Rust supplies finite dimensions.
The typed `crop` case agrees. The `vertical-lr` case stays
vertical in Rust. This release of 1.x falls back to horizontal.
The corresponding right-to-left vertical case matches.

`cargo test --locked --offline -p postext-engine --no-default-features
--test parts` exercises opening headings outside column flow,
attribute-relative source mapping, selective highlights, caret
geometry, parity, numbering, links, style scope, body overrides,
edits and painting. The projection gate also covers manual and
automatic breaks. Boundaries introduced by a part preserve automatic
balancing. An explicit authored separator uses the full column.
The separate 459 controls across contents, columns, jumps, page
marks, terminal frames, short columns, links and greedy layout
remain green. The guide's two copies recover their special content
height, with 225/225 same-face content areas. Inline ink and
atlas differences keep the complete same-face score at 58/61.
Native artwork coverage here includes text, solid panels, rules,
anchors, offsets, relative leading, manual breaks, ellipses, palette
overrides and numeric substitutions. Complex compositing, images
and number words still need independent controls.

## Contents designs and navigation (#2494 and #2533)

The [row check](results/composed/part-rows.json) uses the original
67 contents documents and 58 additional cases. Its two byte digests
preserve the first 97 and the following 28 independently. Use the
built packages and the same faces as the part opening check.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 node rust/migration/composed/part-pages.mjs \
    --contents > "$out/$backend" || exit 1
done
(cd rust && cargo build --locked --offline --no-default-features \
  -p postext-engine --example part_pages)
PATH="" rust/target/debug/examples/part_pages --contents \
  < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/part-rows.py "$out/wasm" "$out/native" \
  "$out/rust" --report "$out/report.json" --require
```

All 125 projections agree across 424 sheets, 110 part rows and
181 placed elements. This includes the target page, printed label,
reservation and element boxes, element IDs, kinds, colors, line
text, offsets, baselines and natural widths. Two intentionally open
containers in each of two fixtures produce four diagnostics.
The 67 original pagination projections also pass with their
original empty flow line, including in chained frames. The new
check reads the actual design separately. For a leader, it
reconstructs the printed string by replacing the logical space
with the fitted characters. The native integration test checks the
glyph count separately, and requires empty logical clusters.

The first run exposed different middle ellipses, raw forced breaks
in the index and a literal leader placeholder. The second caught a
vertical fill marker. 1.x omits that marker in vertical flow. The
tests preserve both sets of reference rows. Truncation now retains
partial words at both ends of a middle cut while protecting joining
scripts and whole graphemes. Running titles join forced breaks with
a space. The plain heading uses an ideographic space between wide
characters and no space at a wide and narrow boundary. A cut in an
ordinary word never splits a multi-scalar grapheme. Tests also cover
a title change, old snapshot isolation, the affected list and opener,
independent colors and leader fonts, folios of hidden parts, a
five-file navigation tree and a literal copy of the spoken text.
These controls measure geometry. They do not prove clipping, images,
arbitrary rotations or translucent layers.

## Code in prose and named frames (#2535)

The first [native pass](results/composed/inline-first.json) agrees
on all five fields in 69 of 80 documents, up from two. It retains
source ranges, links, individual glyphs and an independent border on
each occupied line. Both copies of chapter 10 of the guide now match
the existing matched-face measurements. In that run 60 of 61
composed projections agree, with 225 of 225 content rectangles.
The Arabic atlas remains open. On the separate named-face run
43 of 61 projections agree and 221 of 227 content rectangles agree.

The 11 remaining focused cases include repeated spaces, outer
padding, inherited Note settings, script fallback, a placeholder
math formula and differences between logical and physical positions
on RTL and justified lines. Use the [display check](BENCHMARKS.md#line-positions-before-2536)
alongside the logical records. The test corpus includes both a
missing and an initialized 1.x formula engine. The native engine
uses real formula ink in both. The Japanese fixture contains only
a subset of its original glyphs.

After whitespace and callout resolution all 80 line texts and all
80 sets of source offsets agree. Now 73 cases match every logical
field. On [the separate placement corpus](results/composed/inline-note.json)
105 of 196 documents agree in every field, up from 85. This includes
all eight callout controls and all 14 space controls. For an implicit
Note, layout takes its paragraph settings from this edition. An
explicit empty catalogue leaves children in normal flow. An absent
or unknown `type` selects the first public style. The nine native
callout tests cover the choice, diagnostic and local geometry. The
54 inheritance, 34 inset and 36 grouped-frame controls also pass.
The named and matched-face runs retain the same 43 and 60 matches.
The 73 documents with different loose-line warnings remain open.

## Loose justified lines (#2536)

The [placement comparison](results/composed/loose-lines.json)
now agrees for spacing and the ordered warning ratios on all
196 documents, including 79 loose lines in 439 lines of text.
The 143 pt guide example places the first command at 69.168 pt
in text and in a named frame. The first 60 pt example retains
the required 6.5 ratio after dropping the 0.36 pt of additional
tracking. The word `now` starts at 41.964 pt. Native tests verify
the actual glyph command, caret, hit, selection and source range.
The threshold checks at 49.07 and 49.09 pt straddle a required
ratio of three. Local edits exercise the last finding and the
cached slice, including equal-length replacements, independent
UTF-8 and UTF-16 changes and an unrelated parser or layout finding.

166 of 196 documents agree on all four fields. In 24 of the other
30 the plain emergency prefix has a different natural width
(#2537). The remaining six involve direction, script fallback
and formula initialization. The 80-case logical inspection still
compares the printed position to a sum before spacing. On justified
lines only its first affected command now agrees. Both operating
points remain in the record. The composed run passes 583 focused
documents. The matched-face and named-face controls retain their
60 of 61 and 43 of 61 matches.

## Plain overflow fitting (#2537)

Of 240 documents [201 match in full](results/composed/forced-fit.json)
after the first fit pass. The 1,367 lines include the original
source intervals. All short and long letter-only samples now agree
on box, runs, spaces, text and source offsets. Compare the 43.32
and 43.33 pt measures. The latter fits one more grapheme under the
original 0.005 px tolerance. The caret, selection and hit use the
shaped advance of 43.092, while the reserved width is 43.332.
The code placement run now passes 190 of 196 documents.

The overwide corpus still distinguishes numerical strings, glued
words, Arabic font coverage and equal ink grouped into different
runs at discretionary boundaries. As a cross-check, the 72 obstructed,
31 greedy, 99 ribbon, 108 linked and 72 split frame controls all
pass. The corrected receiver reference leaves only `vertical-lr`
different on the 76 exclusion documents. Earlier host output for
`right-tail` predates the receiver correction.

## Numerical overflow (#2538)

An editor can call `diagnostic_line(i)` for a placement finding,
then `line`, `resource_target` and `resource_range` with that address
to recover the geometry, resource and original field. The line
retains a `number_overflow` flag. Keep the chapter address of the
reference separate from the field range. Tests cover a price edit,
a table with and without hyphenation, clearing the finding, retained
old snapshots, source units and fixed and reflowable HTML. The
grouped figure `300 000 000` fits two groups at 41 pt and only one
at 40 pt. The first seven characters occupy 40.896 pt.

The [declared face run](results/composed/numbers-declared.json)
matches the 82 ordered-by-key warning records, including the
resource IDs, fields and original cell coordinates. The 72 cells
all agree. In all, 251 of 262 documents agree in every field.
The remaining 11 involve thin spaces or DOI breaks. This face set
has missing glyphs in the eight Arabic-digit fixtures.

With [registered fallback](results/composed/numbers.json), 243
documents agree in full. Plex Arabic supplies actual glyphs
for `١٢٬٥` at 18.672 pt. The host reports EB Garamond at 24 pt
or 24.624 pt in bold. The latter triggers a warning at 24 pt
that the covered native line does not need. There are 81
native numerical warnings on this run. Both results preserve
the number and the source. Neither case warrants silently
substituting a missing glyph for an available one.

### Printed spaces at a forced word split (#2540)

In `echo red\u2003blue\u2003ink now.` at 28 pt, the line
beginning with the second em space covers [13,17) in UTF-16.
Both the greedy and plain optimal controls had [14,18), which
included an unrelated word separator. In the corresponding
digit control the two em spaces can each occupy a line. Four
intervals beginning with the first such line were off by one.
These are the only six changes allowed by `--corrected-spaces`
in the [identifier comparison](composed/inline-code.py).

Use `--joints` on all three programs and add `--corrected-spaces`
only on the Python command for the fixed 1.x hosts. The verifier
requires the six corrected intervals in their exact documents.
It then restores their prior values in memory and checks the
original capture hash excluding timings for each backend. A
modified word in an unrelated document fails that check. The
non-corrected mode still requires the original capture.

Eight of the 16 new direct source tests failed on the earlier
walker. They cover U+1680, U+2003, U+2009 and U+205F in plain
and segmented lines, retained and consumed. All 3,053 tests
across the text pipeline, blocks, measurement, editing, geometry
and CJK suites pass with each backend. The 31 greedy cases of
#2480 also reproduce their previous captures. These tests make
no exception for other source, text or geometry differences.

### The two ends of a hanging space in 1.x (#2541, #2542)

Use the [original procedure](BENCHMARKS.md#hanging-spaces-before-2541) with
`--hanging` and add `--corrected-hanging` to the Python check
of a new capture. For `--joints` use `--corrected-spaces` and
`--corrected-hanging` together. Keep the two original captures
for the unmodified checks. Both switches verify specific, independent
corrections before checking the original hashes.

The two 1.x hosts agree on all 176 documents. All 543 line texts,
source ranges and logical boxes stayed fixed. All 772 caret points
hit the correct offsets and all 386 selections have the measured
width. Eleven negative gaps disappeared. The first 48 pt line
now asks for 4.915 ordinary spaces, so it stays ragged with a
2.4 pt gap. A justified line with a required ratio at or below
three still fills its measure. The 33 changed paint records include
centred and right-aligned lines that had ignored the hang.
No CJK control changed. Five of 369 word-joint cases change
paint and spacing after the separate source correction in #2540.

[The verifier](composed/hanging-geometry.py) derives the gap and
coordinates from the fixed control font, cumulative tracking and
the prior runs. It checks every changed field against the new
geometry. It then uses [only the old field values](baseline/composed/hanging-fields.ndjson)
to reconstruct the original streams in memory. An injected 0.001 pt
shift of the first stop fails. Changes outside the correction still
fail the original hash. This procedure leaves native comparisons
against both versions available.

Negative tracking on two optimal 75 pt cases exposed a further
0.03 pt centre and 0.06 pt right alignment error. Before the fix,
both new tests using the existing EF-153 heading without any U+3000
failed. At +3 pt tracking a centred caret was at 155 instead of
156.5 pt and a right-aligned one at 292 instead of 295 pt. Check
the selection and caret against actual canvas text, retain the
full advance and hit its outer end even beyond the box. Recheck
the placement when line and segment tracking change on a reused
line. All 3,811 tests across 216 suites passed with each of the
WASM and Node backends, including editing, HTML and paint.

### Native line ends, optical width and fallback (#2539, #2541, #2542)

Use the [hanging controls](BENCHMARKS.md#hanging-spaces-before-2541).
On the corrected hosts add `--corrected-hanging --require` to
the Python command. The direct Rust program runs with an empty
`PATH`. It agrees on 176/176 documents, including 1,033 measured
intervals on 543 lines, 772 stops and coordinate lookups and 386
selections. Comparing against the unmodified host controls still
gives 16/176 complete documents. The 543 texts, ranges and logical
boxes all agree there too. The 33 paint, 11 spacing, 160 stop,
160 selection and 37 hit differences are exactly the corrections
above. The initial Rust probe incorrectly looked up the eight
second-page frames on page zero. The new probe uses the page
returned by each caret. This accounts for eight former misses
independently of any engine change. The old report stays intact.

For the 369 word-joint cases request `--joints --segments` on
the Rust probe and `--joints --corrected-spaces --corrected-hanging
--require` on the verifier. All 369 pass, including the 95 link
intervals. Against the initial capture, all 369 texts, boxes and
link sets match. The three source and five paint and spacing
differences remain visible. The 262 declared-face number controls
still match. No earlier exception disappeared by relaxing the
comparator. The forced breaks still match 234/240 documents with
240/240 texts and source ranges, the original code positions
190/196 and the logical code projection 73/80. The named and
same-face book suites retain their previous 43/61 and 60/61.

`word_joints` checks the original UTF-8 bytes and UTF-16 line range,
two distinct faces within one measured word, the final ordinary
or hanging advance and the result of replacing a space in an
editing session against an independent composition. An aligned
heading checks both signs of tracking with left, centre and right
alignment. These tests keep the measured run slice, the original
glyphs and the source of the preceding revision available.

### Shaped inline code and paragraph direction (#2545)

Use the [direction probe](composed/line-directions.mjs) with the
same fonts as [code in prose](#code-in-prose-and-named-frames-2535).
Rebuild `packages/postext` first. The original 1.x output is
reproducible at 1f9140f9a with `--directions` alone. Run the
following after the editor correction.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_ENGINE="$backend" POSTEXT_THREADS=1 \
    node rust/migration/composed/inline-code.mjs --directions \
      --corrected-labels > "$out/$backend" || exit 1
done
(cd rust && cargo build --locked --offline --release --no-default-features \
  -p postext-engine --example inline_code)
PATH="" rust/target/release/examples/inline_code --directions \
  --corrected-labels < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/inline-code.py "$out/wasm" "$out/native" \
  "$out/rust" --directions --corrected-labels --require --report "$out/report.json"
```

The [verifier](composed/label-geometry.py) derives five boundary
positions from the actual Open Sans advances of `echo` in regular,
italic and bold. It uses the border and padding at the declared
font size. The source position after the last letter must stay
inside any closing backtick, emphasis or link. It checks both
selections and both ends of each label at 0.5 and 1.8 pt inside
the border. Each click is followed by a fresh lookup at the
returned source position and affinity.

A [compact record](baseline/composed/label-stops.ndjson) preserves
only the five old editing fields of the 174 boxed examples, grouped
by identical observations. The verifier restores these observations
and removes the extra padding queries before checking the original
digest. All 60 other controls and all 258 text and source intervals
remain in that digest. The comparison still runs on the actual
unmodified records. A one-unit mutation in any of the ten measured
fields fails.

All 234 controls now agree. The 1.x editor initially counted the
padding in the selection and shared the entire width uniformly.
For a regular label, the four glyphs occupy 17.1408203125 pt out
of 21.5408203125 pt. A click inside either side must select an
edge of that text even if a space outside its delimiters is
closer. This accounts for 336/696 clicks in the previous native
build and 312/696 in an intermediate 1.x build with correct
offsets but ambiguous affinity. There are no such differences in
the corrected run. The two editions of the linked PDF and both
EPUBs stay byte-identical to their respective pre-editing versions.
Four veraPDF profile checks and two EPUBCheck runs pass again.
The [known raster differences](BENCHMARKS.md#end-spaces-and-linked-examples-in-actual-books-2541-2535-2544)
between the two PDF writers remain observable.

This probe uses a Latin code label, including between Arabic and
Hebrew words. It cannot certify mixed-direction labels, font
fallback, glyph substitution in vertical scripts or an unstyled
backtick span's preferred boundary when two caret positions coincide.

### Read a code span in logical and painted order (#2535)

In the inline-code probes, Rust's `CodeBox::natural_start` is
the prefix advance of the logical segments. Its `start` is the
visual pen. In the justified guide they are 109.656 pt and
114.9686015625 pt before adding the frame origin. In the RTL
example they are 27.708 and 30.468 pt. In a vertical column the
raw display list uses coordinates before turning the text
item around its center. The sheet check above remains independent.

`Line::code_segments(index)` borrows the measured intervals of
that label. A change of script can produce distinct shaping runs
in the same measured face interval. The Greek and Cyrillic test
also checks the intervening fixed space. A Hebrew run between
Latin parentheses keeps its own direction and remains separate.
Consumers can inspect all the contributing runs and their glyphs.

The raw probes now give 76/80 logical and 192/196 placement
matches with the coverage-oriented default. The other cases are
`ar-code`, `ja-code`, `ja-text` and `mixed`. With `--declared` on
the Rust producer the counts are 79/80 and 195/196. This mode
matches the limited font list, including missing-glyph advances
from Open Sans and a Japanese subset. Preflight still reports
those glyphs. Do not select this mode to silence diagnostics.

The same formula appears with and without a loaded math engine
in the paired host controls. The 1.x placeholder makes the
line 0.863376 pt narrower. Rust always lays out the actual
formula. Pass `--math-ready` to both 1.x invocations and the
Python verifier for a comparable run. It requires the two
observations to be identical and reconstructs the original
digest using the two prior coordinates only. Under both these
explicit input conditions all 80 logical and 196 placement
controls pass `--require`. Use the original commands without
these options to inspect the raw differences.

### Inline text comparisons in CI (#2451)

The Linux session job also runs the following from the repository
root. Use the same Node installation and compiled native addon as
that job. On macOS copy the native library to a file ending in
`.node` before setting `POSTEXT_NATIVE_PATH`. The 1.x code and
its pinned WASM must be built and the workspace installed.
Only the compatibility harness requires Node and Python.

```sh
pnpm --dir packages/postext build
(cd rust && cargo build --locked --no-default-features \
  -p postext-engine --example inline_code)
out=$(mktemp -d)
POSTEXT_NATIVE_PATH="$RUNNER_TEMP/postext-session.node" \
  python3 -B rust/migration/composed/verify-inline.py \
    rust/target/debug/examples/inline_code --out "$out/observations"
```

Every host runs in a fresh process for each corpus. Each Rust
execution receives a copy of the input on standard input and an
empty `PATH`. The optional output directory must be new. It keeps
three sets of observations and one report per corpus. No pin is
written. A missing backend, a changed host digest or an unexplained
native difference fails the job.

| Comparison | Cases | Conditions |
| --- | ---: | --- |
| Code labels | 80 | Declared fonts, initialized formulas |
| Placement | 196 | Same, with justification and line findings |
| Direction | 234 | Registered fallback, verified stops and padding |
| Forced words | 240 | Declared fonts, measured intervals |
| Numbers | 262 | Declared fonts and original diagnostic positions |
| Word joints | 369 | Registered fallback, measured intervals and reviewed source and spacing changes |
| Hanging spaces | 176 | Registered fallback and reviewed optical edges |
| Paragraph ends | 480 | Printed, closing and authored positions, hit and selection |
| Visible suffixes | 120 | Both affinities and both sides of the caret after closing Markdown |
| Final stretch | 420 | Ragged, justified, authored breaks, short pages and last-line costs |
| Detached spaces | 1,008 | Reviewed hits, detached cells, paragraph endings and warning counts |
| Divided words | 480 | Fallback cells, discretionary breaks and independently measured remainders |

The 4,065 comparisons include some of the same inputs measured
through different projections. Keep the broader registered-font
and cold-start comparisons and the PDF
raster proofs separate. A match here cannot establish the absence
of missing glyphs, identical pixels or full-book equivalence.

### Editing a trimmed endpoint (#2543)

`--trimmed` reads [the original observations](baseline/composed/trimmed-ends.json).
All 480 records agree on 720 lines and their source ranges, 1,440
strokes and hits and 960 selections. In `- echo red\t` the raw
list body retains the tab while the line and click stop at offset
10. In `> echo red\t` the quote owns the trimmed suffix through
offset 11. A list item ending in a regular space, U+3000, tab and
U+3000 preserves both full cells and the intervening measured gap.

The native `interactive` tests also check an immutable revision
while a later edit removes or reinstates the suffix, emphasis or
a link. Each revision has the same page and endpoint as a fresh
composition. A hidden suffix remains selectable as source without
an extra visible rectangle. A padded code label retains its own
click behavior.

### The last representable step at a block edge (#2543)

Run `--hanging --edges` on the three executables. Give
`inline-code.py` the same options plus `--corrected-edges` and
`--corrected-terminal` for the current hosts. The original mode remains
available. Neither changes the
[detached-space baseline](baseline/composed/detached-space.json).

Before accounting for roundoff, 12 right-aligned examples lose
both caret hits for a trimmed U+3000 and one justified example
loses its last hit after a visible U+3000. That is 25 missing
hits across 13 records. Each reported caret lies exactly one
representable step beyond the right edge. The verifier checks
`nextafter` and the expected source address, then restores the
25 null values before testing the original digest. It rejects the
uncorrected captures, an adjacent insertion address and a
coordinate changed to the exact edge.

The 1.x hit test only allows for arithmetic error on its second
pass over the blocks. An exact neighbor still wins. The unit test
at x = 82 also rejects a point 0.00000001 pt beyond the frame.
Both hosts and native Rust now agree on all 4,200 hit results.
At this step 889 of 1,008 records agree in full.

### Fixed cells after forced breaks (#2543, #2540)

With `--corrected-edges`, the checker now also reconstructs each
affected source range from its line text, computes the first
detached cell's row from independent font advances and checks
the remaining runs against the original capture. For 64 cases it
uses the [old fields](baseline/composed/detached-fields.ndjson)
to reproduce the unmodified host digest after checking all the
new values. Changing a single word-space ratio, advance, source
limit, stroke or selection fails validation.

* The 64 records comprise 48 cases after an ordinary space,
  12 after a long word and four after a shorter split.
* Restoring the cells and adjacent gaps adds 64 painted intervals
  across 46 records. In 32 records it corrects the range of at
  least one line. The line text, boxes and hits do not change.
  This step gives 953/1,008 complete matches, with 5,488 painted
  intervals on the current hosts.
* In the separate word-joint sweep, pass `--fixed-cells` along
  with `--joints --corrected-spaces --corrected-hanging`. The two
  former leading-em-space warnings are the only additional
  changes. The checker verifies the exact two intervals on the
  affected line, restores those warnings, then independently
  checks the earlier source correction and the original pin.
  The previous native build agrees in 367/369 and the current
  one in 369/369, with no change in paint or link ownership.

### Replaying actual paragraph rules (#2547)

The [book list](baseline/composed/line-break-books.json) names the
source archives and records their hashes, VDT hashes, chapter and
page counts and digests of the exact paragraph calls. The set covers
25 books, 46 chapters, 265 pages and 2,540 calls. A book without
any calls to this breaker still has a VDT witness. Use a matching
checkout with the regular package build, Bun 1.4.5 and a single
layout thread. From the repository root, after the
[standalone build](../README.md#strict-paragraph-replay), run

```sh
out=$(mktemp -d)
python3 -B rust/migration/composed/line-break-books.py "$out/books"
PATH="" rust/target/release/postext-bench --require "$out/books/calls.ndjson"
packages/postext-cli/node_modules/.bin/bun rust/bench/replay.mjs \
  --embedded --require "$out/books/calls.ndjson"
```

The recorder takes a new output directory, copies each input and
runs the existing CLI benchmark there. Use `--inspect` on an old
directory to check its captures again. No command writes a pin.
Any input, page count, VDT or call stream change fails the check.
The pinned 1.x hashes cover the reference books and break search.
This is not a test of every native page decoration or export.

At a68bfe80d an earlier 23-book capture had 61 replay differences
in 2,486 calls. The recorder omitted 206 space costs in
`polish-novel-chapter` and 923 in `russian-novel-notes-by-page`.
The six and 55 divergent calls respectively disappeared when the
costs were carried through, with identical inputs and breaks
elsewhere and all 23 VDT hashes unchanged. The two additional
archives are `prose-without-stacks` and `clinical-paper-line-edges`.

The first of those ships with warnings. On a private copy we
changed `config.bodyText.stacks` to `avoid` and set `enabled`,
`ladders`, `lastWord` and `fewerHyphens` under its `hyphenation`
to `true`, `avoid`, `avoid` and `35`. The 16 captured calls included
both repeated edges and hyphen costs. All 16 matched in standalone
Rust, the TypeScript reference, the WASM adapter and the addon.
CI uses six short records whose expected breaks differ with and
without each rule. Removing the glue cost, dropping an edge table
or stripping the normalized hyphen inputs from those controls made
both strict runners fail.

### The paragraph's last line (#2546)

The final stretch and forced penalty offer a single break. Both
Rust searches and the TypeScript fallback use the penalty and
retain the stretch for scoring the line. Old saved breaks on
that filler end at the penalty. The tests exercise both looseness
modes, graded costs, up to 1,024 varying words and variable measures.
An internal or authored space, a nonzero closing advance and two
consecutive hard breaks remain distinct.

Use `--terminal` on both 1.x hosts, `--trimmed` on the standalone
`inline_code` probe, and `--terminal --corrected-terminal --require`
on `inline-code.py`. All 420 inputs now match on 859 lines and
source intervals, 1,260 strokes and hits, and 840 selections.
[The original capture](baseline/composed/final-stretch.json)
still includes the extra 108 lines. All 42 authored-break cases
are unchanged. Twelve following paragraphs move back to the foot
of the first page. With space for only two lines the following
paragraph stays on the second page.

[The verifier](composed/final-stretch.py) checks the source
endpoint and page of the next word. It can then reconstruct the
previous empty lines in memory and verify the original digest
for each host. It checks the right edge of four terminal U+3000
examples before restoring the old second-line caret. Reintroducing
one wrong page or moving one stroke back to the empty line fails.
The separate 1,008-case sweep loses exactly eight empty lines.
The result at this step is 961 complete matches. Four forced
words and 43 soft-hyphen cases remain different.

### Discretionaries in a word with an ideographic space (#2543)

The [extended sweep](#the-last-representable-step-at-a-block-edge-2543)
now agrees on 1,008/1,008 cases. Its 2,882 lines, 5,488 measured
segments, 4,200 caret edges and hits, and 2,100 selections retain
the original source and the reviewed corrections. The 1.x probe
checks all 114 loose-line warnings against actual reported ratios.
The strict comparison checks native counts and ratios per case.
The justified `shy` setting at 115 pt now fits on one line and
loses its previous warning.

Use `--hanging --divisions` on all three producers and the checker
for the [additional 480 cases](baseline/composed/space-divisions.json).
After ADR 171, all 1,992 line texts and ranges, all 1,440 clicks
and 77 warnings match. A break at U+200B leaves its source
between the lines. A selected soft hyphen belongs to the preceding
line. Unused soft hyphens carry no extra tracking. At 115 pt,
`coun` and `try　` share the Latin glyph run. Only the latter
borrows the second face. Its tracked space selects 11.88 pt.

At this step 468/480 records agree in full, up from 238. The 12
remaining 1.x records in #2548 retain kerning between characters
on different lines. A tighter `twice` and `strong` setting loses a
loose-line warning at 49 and 64 pt respectively. `hidden` gains
one at each of those widths. Both hosts confirm the changed
findings. All other diagnostic sequences are unchanged.

### The next line after a mandatory split (#2548)

Use `--corrected-cuts --require` with `--hanging --divisions`
on the checker. The 1.x measurement of the remainder now uses
the kerning of the letters that actually share the new line.
In a narrow setting of `a­bove­board　red`, `ve-` is 12.924 pt
and `e-` is 7.968 pt. The earlier widths of 12.744 and 7.668 pt
kept the pair adjustment with the preceding line. An isolated
U+3000 now takes a full 12 pt after `board` or bold `ground`.
The old widths of 11.76 and 11.856 pt also narrowed selections
and displaced the leading or trailing caret.

The [checker](composed/space-remainders.py) uses the isolated
advances of the printed pieces to predict the boxes, run widths,
alignment, stops and selections. It verifies those fields before
restoring their [original values](baseline/composed/space-remainder-fields.ndjson)
and hashing both recordings. Only 12 records change across the
two widths, two alignments and two breaking modes. Perturbing any
of the reviewed widths, a stop or a selection fails the check.
All 480 records agree with direct Rust, with the same line breaks,
source ranges and findings as before. All 1,008 detached-space
records and 25 frozen book traces stay unchanged.

### Paragraph shortening without discarded ink (#2549)

The [materialized control](../crates/engine/examples/support/trials.rs)
calls `Composer::compose` with automatic adjustment disabled,
once for the original block and once per attempted tracking value
with `looseness = -1`. It independently selects the first acceptable
setting. [The sweep](composed/tracking-trials.py) compares the whole
selected paragraph in Rust before checking the frozen decision
digest. The 786 cases include 40 accepted settings, 328 rejected
searches and 418 natural settings. The projection includes glyphs,
runs, exact metrics, source, short-line status and selected tracking.

Reusing prepared text across zero tracking without checking the
word mode changed 11 of the 1,008 detached-space cases. At 76 pt
`echo red　blue　ink now.` incorrectly stayed on three lines.
The independent control chooses two at 5 thousandths of an em.
Track changes of word mode in both directions. The tests include
slashes, U+2003, U+3000, two consecutive manual breaks, more
segments than the local cache can hold, explicit looseness,
leader fields, links and code. The scope of reuse is one automatic
search. No document or font identity survives that call.

The original 3,945 strict comparisons pass. All 1,132 standalone
records across the 18 frame, exclusion, contents and book groups
are byte-identical to their pre-change native captures. This also
preserves the known differences from 1.x in the exclusion, bound
and named-font comparisons.

### Exact shorter settings (#2550)

[ADR 174](DECISIONS.md#174--preserve-exact-shorter-settings-with-a-checked-line-count-limit)
retains the first four successive uniform counts and all earlier
nonuniform counts. Longer prefixes compete on price separately
for each fitness class. A tie at the limit forces a complete
search. The old negative search remains available through
`LoosenessMode::Single` or `Breaker::set_short_cut(false)`.

Run the four `shorter_tests` in release mode. The full search
and the bounded one agree on 16,384 generated paragraphs, including
grid ties, changing measures, fixed prefixes, avoided hyphens,
tracking, ragged text, zone limits, negative rewards, forced
penalties and different shortening targets. Other tests require
a complete retry on a winning longer chain, a tie in either
offer order and a nonfinite cost. Check the [replay](BENCHMARKS.md#searching-for-a-shorter-setting-with-a-checked-limit-2550)
and the [frozen controls](baseline/composed/shorter-breaks.json)
as well. The Linux session job rejects a changed recording
before comparing it through the separate bindings.

All 25 new search controls and six existing rule controls agree
across the TypeScript reference, both WASM strategies, the Node
addon and direct Rust. All production paths keep the recorded
2,540 calls and 25 VDT digests. The single-search experiment
retains its seven known positive-looseness differences. The 786
paragraph settings and 3,945 strict inline comparisons also pass.
All 1,132 standalone outputs in the 18 frame and book groups
are byte-identical to the earlier Rust captures. No 1.x reference
was replaced.
### Picture neighbours and caption labels (#2551, #2552)

Use the verified original host captures from this chapter as `HOSTS`
and a release `composed_layout` executable as `BIN`. The host adapters
select the embedded kernel and the locally built addon explicitly.
Use empty output paths. Each host's inputs, font aliases, full
layout and inner resources are pinned separately from timing.
The Rust subprocess runs with an empty `PATH`.

```sh
cd rust/migration/composed
for s in peers labels; do
  for b in wasm native; do
    POSTEXT_ENGINE="$b" POSTEXT_THREADS=1 node bound.mjs "$HOSTS/$b" "$OUT/$s-$b" "--$s"
    pin="$PWD/../baseline/composed/$s.sha256"
    (cd "$OUT/$s-$b" && shasum -c "$pin")
  done
  python3 -B layout.py "$OUT/$s-wasm" "$BIN" "--$s" --measure --report "$OUT/$s-layout.json"
  python3 -B objects.py "$HOSTS/wasm" "$OUT/$s-wasm" "$BIN" "--$s" --strict --report "$OUT/$s-objects.json"
done
```

- [Peer fit](composed/peers.mjs) exercises 60 authored layouts,
  69 picture placements and five caption or note lines. Include
  placements on both sides of the short frame, floors, fixed boxes,
  padding, alignment, two pictures, a spread, columns, continuation,
  conflicting rules and independent grid or module instances. The
  89943d287 executable matches 15/60 layouts (315 differences) and
  15/60 inner traces (58 differences). Three caption strings belong
  to a second failure, an undeclared type in an explicit catalog.
- [Labels](composed/labels.mjs) isolates 35 projects at ample height.
  All 35 bodies agree. Only 11/35 layouts and 12/35 inner traces
  agree, with 49 and 48 differences respectively. Each project asks
  for five references (short, full, number, uppercase, explicit).
  Check label punctuation and the spacing before the description
  separately from the space before the reference number. The
  picture fixture retains the host warning for the legacy key
  `bodyText.snapToGrid`. These projections do not assert general
  diagnostic parity, accessible tagging or pixel equality.

The two gates are independent. Failure of either is visible in the
corresponding report. Do not use the reported timings as a substitute
for the inner resource check.
#### Resource catalog resolution (#2552)

[ADR 176](DECISIONS.md#176--keep-the-counter-reference-and-printed-caption-distinct)
separates the catalog from the counter entry and the printed label.
Add `catalog` to the `peers labels` loop above. The additional 35
pinned inputs exercise partial declarations, old catalogs missing a
video or example type, a resource declared as unnumbered, explicit
overrides and five document languages. In both sets together, each
1.x host produced identical input and layout bytes, including every
inner picture and caption trace. The native executable now matches
70/70 layouts (previously 19) and 70/70 inner projections (previously
21). There are 350 inline references, including explicit text. This
comparison checks printed words and positions. Time is excluded from
every reference hash.

Native tests in `figures.rs` check immutable revisions, the destination
of a reference with no printed number, and reset levels across chapter
and section boundaries. `word_pages.rs` checks all three DOCX variants
and the editable mapping. `scholarly.rs` checks that JATS keeps its
description without manufacturing an empty label. The data check
below is independent of the Rust build and the host pins.

```sh
node rust/migration/resource-data.mjs --supplement | cmp - rust/crates/engine/data/resource-supplement.json
cargo test --manifest-path rust/Cargo.toml --locked --offline -p postext-engine --all-features \
  --test figures --test word_pages --test scholarly
```

The additional data contains the 62 music example labels and the
unnumbered record. A full record supplied by a project takes
precedence. Default labels for a missing field use `config.locale`,
then the hyphenation locale and then the selected edition. The public
`Document::resource_type` remains the original catalog view. This
change does not introduce example types into saved projects.

#### Pictures in a stack or on a spread (#2551)

Use the commands under [Picture neighbours](#picture-neighbours-and-caption-labels-2551-2552)
with `for s in peers tall`. The 1.x WASM and addon records agree
with the saved hashes. With the label correction in f6e54014d, only
15/60 layouts and 15/60 inner traces match for `peers`. The other
45 projects account for 315 and 55 differences respectively.
For `tall` the same executable matches 6/36 layouts and 6/36
inner traces, with 160 and 38 differences.

The native solver now matches all **96 layouts and inner traces**,
including 105 picture bodies. Two checks separate different limits.

- A picture in a horizontal fixed frame can take its natural height.
  With `fitFiguresToPage` enabled reserve one line plus actual caption
  and note depth. A 420 × 840 px picture therefore uses 747.559055 px
  without fields and 644.229055 px with both. Vary crop, automatic
  width, caption edge, alignment in both directions, padding and
  fractions near the page limit.
- Apply group requests to that body. Preserve the caption and note
  size. Give back any reduction requested by a frame that continues.
  On the Arabic atlas spread the map goes from 944.882 to 897.638 px.
  On the last sheet it takes 80% with the alias faces and 97.5% with
  the named faces. The legend fits without a residual overset.

[Direct tests](../crates/engine/tests/picture_groups.rs) check hit
targets, reference identity, alt text, physical paint commands and
cancellation. Replacing four words with one and undoing takes a map
from 178.5 to 210 and back to 178.5 px. Each revision reparses and
measures one block, damages a single page and agrees with a fresh
layout including diagnostics. Keeping the reduced picture as the next
edit's starting point used to leave the shorter legend at 178.5.

Of 1,132 captures across 18 suites, only the two registrations of the
Arabic atlas change relative to f6e54014d. The alias set matches
225/225 page content areas and 846/846 frame rectangles but two
lines are 12.5 px too wide
(60/61 documents). The named set matches 43/61 documents. In its
atlas three line widths, one hyphen flag and one frame height still
differ (#2553). Retain the vertical-lr difference in the exclusion
controls. Linked, rotated, vertical and multi-column picture frames
and safe-area fitting need separate coverage. A matching paint
command does not validate the final decoded SVG or PDF.

### Arabic elongation and word edges (#2553, #2554)

[The controls](composed/arabic-lines.mjs) reduce the first and
second page of the Arabic atlas to two plain paragraphs. Set their
available measures to 476.96850393700794 and 501.96850393700794 px
respectively. Distinguish typed tatweels, attached marks, automatic
elongation, language overrides, word limits and mixed Arabic, Latin
and numbers. Face names in the pattern controls are deliberate
aliases of one Noto Naskh Arabic file. `Atlas substitution` uses the
same EB Garamond bytes as the alias corpus. Missing glyphs in this
case are intentional. Check [the pinned face](composed/named-faces.json)
before running. Use the same Node setup as other paragraph checks,
with `POSTEXT_NATIVE_PATH` set to the absolute path of the addon.

```sh
cd rust
cargo build --locked --offline --release -p postext-engine --no-default-features --example arabic_lines
BIN="$PWD/target/release/examples/arabic_lines"
cd migration/composed
for s in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$s" node arabic-lines.mjs "$CACHE" --measure > "$OUT/$s"
done
PATH="" "$BIN" "$CACHE/noto-naskh-arabic/400-normal.ttf" --measure < "$OUT/wasm" > "$OUT/rust"
python3 -B arabic-lines.py "$OUT/wasm" "$OUT/native" "$OUT/rust" \
  --report "$OUT/report.json" --samples "$OUT/warm.json" --require
```

Both 1.x hosts produce the identical pinned record after removing
timings. Use [the direct probe](../crates/engine/examples/arabic_lines.rs)
and [field comparison](composed/arabic-lines.py) with new output
paths. Compare every array with absolute tolerance 1e-8 for numeric
fields. A failed field retains the first difference for each
paragraph. Rebuild the 1.x ink from the actual publication runs and
the host shaper. Remove only inserted indices from glyph source
ownership. Compare physical word edges and selections directly
with the editor API.

Before either fix (9ecc5e5ff engine), **187/305** paragraphs match
all ten fields. Text and source spans agree on all 826 lines.
97 paragraphs differ in natural width and spacing, 101 in glyphs,
owners, origins, stops and highlights, and 61 in hit results. Four
pattern controls differ in glyphs with the same line widths. In 17
cases only the click differs. The reference has 25,921 non-space
glyphs, 8,306 word edges and 4,153 selections. Switching only the
limit from 0.6 to 1 em on the substitute changes the two reduced
lines from 450 and 480.75 to 462.5 and 493.25 px.

After resolving the default, script and effective face (#2553), the
release probe matches all 826 lines, all 25,921 glyph IDs, source
owners and origins, all 8,306 stops and all 4,153 highlights. Only
the point query remains different for 63 clicks in 60 paragraphs
(#2554). The substitute deliberately exercises the missing-glyph
path. The script tests include explicit Latin on Arabic, Punjabi
in Pakistan and Kashmiri in Nastaliq script. Invalid modes now
follow the document default as in 1.x. Use `none` to disable
elongation. The previous native-only spellings `false`, `never` and
`off` are not valid values in the publication format.

The separate **61/61** alias layout comparison now matches all 225
page content areas and the geometry and projected lines of all 846
frames. The named run still has 43/61 fully matching and 338 field
differences. On the named atlas two widths, one hyphen flag and one
frame height differ. All other 1,130 projections in the 18-suite
replay are byte-identical to 9ecc5e5ff. The direction replay matches
33/33 and all 46 selected Arabic or Hebrew words. None of these
results establishes equivalence of final PDF outlines or extraction.

#### Points beside an opposite-direction word (#2554)

Add `--edges` to the two `arabic-lines.mjs` commands and the
`arabic-lines.py` comparison above. Omit timing flags and use a
fresh output directory. Both hosts agree on 128 additional controls
with the same Noto Naskh and Plex bytes. Each includes the two ends
of every word and physical points 0.00001 px on either side. Use
four widths, both publication directions, opposite-direction words,
European and Arabic digits, spaces, punctuation and parentheses.

The 9b3da4fc1 engine matches all 156 line boxes and 2,308 non-space
glyphs and their source ranges and all 1,056 computed word edges.
The first pass differs on 176/1,056 exact clicks (107 paragraphs)
and 304/2,112 adjacent clicks (120 paragraphs). The reference joins
the two parentheses and their enclosed Latin word in eight RTL
selections where Rust reports three independently directed pieces.
No paragraph matches every check. Keep these records separate
from the initial 305 controls.

#### Round trip through page coordinates (#2555)

With a 20 px inset and 25 px Noto Naskh Arabic in an RTL document,
the left edge of the leading `ABC` in `ABC كتاب المسافر 2026 ABC`
falls at 350.675 for a 380 px measure. At 652 px it is 622.675.
Converting to flow coordinates gave 69.32499999999999 and
69.32500000000005 respectively. On the first page both 1.x paths
resolved the caret to the beginning of the word and on the second
to its end. A deterministic size-aware stub reproduces the error
at three of four widths in the unit test.

The 1.x compatibility path now considers distances within eight
machine epsilons at the scale of the page and the placed line
to be the same edge. Select in logical order there. This changes
exactly **22** of the 1,056 edge hits in 21 paragraphs. No adjacent
hit changes. All 305 original records remain byte-identical.
The [checker](composed/arabic-lines.py) accepts the old files in
`--edges` mode. For current host files also pass `--corrected-edges`
to the Python comparison only. It must see each of the 22 corrected
answers with both neighbours. Undo only those entries in memory to
verify the complete original byte digest. Independent negative
checks reject an old answer, a changed side, changed glyph, changed
origin, an additional hit change and a missing record.

#### Querying the same boundaries from native Rust (#2554)

With the current hosts, direct Rust matches the original 305
paragraphs and all 128 edge cases. Keep the two batches distinct.
The first contains 826 line boxes, 25,921 placed non-space glyphs,
8,306 carets and 4,153 word selections. The second includes the
1,056 exact and 2,112 adjacent hits above. For each computed
caret compare `Snapshot::caret_at` with the text target obtained
from `Snapshot::hit_test`. Compare the paint rectangles obtained
from `Highlight::regions` with 1.x. In the native tests also check
the underlying source pieces, separate selections and real gaps.
A parenthesized word in RTL still has three directions.

The [inline checker](composed/verify-inline.py) includes a separate
120-case sweep. Use `--trimmed --suffix` on the two 1.x hosts and
on `inline_code`. Pass the same flags plus `--corrected-suffix
--require` to [the comparison](composed/inline-code.py). It checks
an em space and a non-breaking space, ten prefixes, three writing
directions, a final paragraph and a following paragraph. For each
of 240 carets, check the exact hit and the hits 0.00001 px on both
sides along the inline axis. Both 1.x builds before the suffix
correction reproduce the digest in decision 178. The 16 changed
hits are downstream at the exact RTL seam after strong text,
a link, inline code or the second styled word. All other bytes
must match the original after reversal. Removing or duplicating a
row, reverting one answer, editing any of the three hits, moving a
caret or changing unrelated metadata all fail this check on both
host files. Keep the original 480 paragraph-end controls.

#### Elongation and breaks in the rivers paragraph (#2553)

Repeat the Arabic replay above with `--divisions` in both Node
invocations and on the Python verifier. Use fresh output paths
and omit `--require` to inspect the initial failures. The same
Rust executable reads the mode from the records. The two 1.x
traces, after removing timings, each have SHA-256
`d42c593b6cd46a5d03cc2db85f1ecacc5acc86a851bde8b16657b338385059f9`
on e4eb5d655. The 296 paragraphs include the complete second
paragraph of the relief page in the Arabic school atlas. Its
column measures 502.14566929133866 px, with a 25 px opening indent.
Also isolate its last two sentences and vary five widths, two
faces, the breaking strategy, the elongation setting and the
punctuation. Check the two line flags separately from the text.

Direct Rust originally passes 176/296. Of 812 lines and 27,151
non-space glyphs, 25 **paragraphs** differ on line text and ranges,
81 on widths, spacing, glyphs, ownership, origins, carets and
highlights, 72 on flags and three on hits. Preserve the failures
per field, including on optimal lines. In the complete Naskh case
1.x gives 461.125, 489.300 and 490.600 px for the first three
lines. Rust gives 434.875, 452.550 and 474.850. With elongation off
both give the latter widths, but Rust still misses the flag for
the break after `أ–` on the fourth line.

The native line adapter now uses the same bounded point cache,
scratch buffers, word measurer and placement function as the full
paragraph. Only the successful offsets and advances transfer to
each reconstructed word. Repeating an earlier job after a bad
range, invalid slot or nonfinite request gives the original answer.
Letter-to-letter greedy divisions stay available with
`breakAfterDashes: false`. The optimal breaker can use the enabled
closed-dash opportunity with zero cost. A range such as `١–٢`
stays together, including runs where a digit needs two UTF-16
units. The flags distinguish hard hyphens from closed dashes.

The number of complete matches goes from 176 to 212 with shared
elongation, 283 with first-fit joints and **296/296** with the
optimal cost. Four standalone Plex regressions failed before their
respective fixes. The 305 original and 128 additional Arabic controls
continue to match. The 4,065 inline comparisons retain their pins.

Of 1,132 captures across 18 suites, 17 suites are byte-identical.
In the named trace the relief page now agrees on all three advances
and the division flag. Three Spanish magazine line widths also
change by at most 1.14e-13 px, below the existing numeric tolerance,
with unchanged text, position and break decisions. Keep both
appearances of each line in the captured pages and frames. The
number of first differences in the named projections falls from
338 to 336 across 18 documents. The Arabic atlas still differs in
an automatic key height (#2556) and one colophon width (#2557).
A separate comparison of 31 older suites against the pre-change
release has identical native captures on 1,753 controls, including
the original 61 object records. This last test checks stability
even on older suites with outstanding differences against 1.x.

### Automatic frame height after a scale change (#2556)

Use the original inputs for `bound.mjs` with the same substitute
registrations as the [fitted frames](composed/ribbonfit.mjs).
Set `BASE` to the verified original host pair, `BIN` to the release
`composed_layout` executable and `OUT` to a fresh directory. Set
`POSTEXT_NATIVE_PATH` to the absolute path of the compiled addon.
From `rust/migration/composed` run the following.

```sh
for host in wasm native; do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node bound.mjs \
    "$BASE/$host" "$OUT/$host" --autosize
  (cd "$OUT/$host" && shasum -c "$PINS")
done
python3 -B layout.py "$OUT/wasm" "$BIN" --autosize \
  --capture "$OUT/rust" --report "$OUT/layout.json"
PATH="" "$BIN" --aliases bound-families.json --height-edits \
  < "$OUT/wasm/inputs.ndjson" > "$OUT/edits"
```

Use the absolute path to [the digests](baseline/composed/autosize.sha256)
as `PINS`. The 112 [controls](composed/autosize.mjs) test the
implicit and explicit automatic height, anchored frames and the
frame below, a neighbour in a stack, both page directions, top
and bottom alignment, fixed and fill heights, rotation, minima and
maxima, multi-line titles and disabled fitting. Check the body,
title and label geometry, page, scale, overflow, order and source
ranges. All three original host files agree byte for byte.

Before the change 64/112 projections pass. There are 114
field mismatches, including 52 frame rectangles. With 167 px
available and a chosen scale of 0.75 an automatic frame is 164.5 px
high. Rust originally keeps 167 px, leaving a 2.5 px displacement
at a bottom anchor or a dependent frame. With the named fonts
on the Arabic atlas the key's natural 271.029111 px at 0.975 must
occupy 264.253383 px. Rust leaves 265.748031 px there.

The [edit probe](../crates/engine/examples/support/heights.rs)
alternates a short text and the full passage. Each edit is checked
against independent full composition including diagnostics.
Round-trip the physical caret inside the body and, when present,
a second caret in the following frame. The opening and restored
layouts can both agree with an incorrect fresh layout. Keep the
host comparison independent.

After #2556 all 112 projections match. This covers 124 frame
rectangles with their labels, titles, line ink, baselines, ranges
and overflow. Run `cargo test -p postext-engine --test fixed_pages`
to check the two physical regressions as well. A three-line story
fitted to 0.90 fills 135 of 137 px. Its neighbour must follow the
new bottom edge, including the 85 px shift when the story loses
two lines and the reverse shift when they return. A rotated frame
at a bottom anchor must keep its bottom edge, with the pivot at
the new centre. A 136 px minimum and a 137 px fixed height each
take precedence over the 135 px natural height.

Of 2,885 previously recorded inputs in 49 other sets, 2,884 give
byte-identical native projections. The named Arabic atlas is the
one change. Its key is now 264.25338336614163 px high. The other
field, overflow, changes from zero to 5.54e-14 px, below the
solver and comparison tolerances. The frame now matches the host.
The issue with the period in its colophon remains in #2557. The
substitute-face set still matches 61/61, the named set 43/61,
and the separate frozen object replay 61/61.

### Contextual punctuation in an Arabic colophon (#2557)

Use the [Arabic replay](#arabic-elongation-and-word-edges-2553-2554)
with `--contexts` instead of `--divisions` for both hosts and the
Python verifier. Omit `--require` to inspect the initial failures.
The Rust program reads its mode from the same input. The original
traces have SHA-256
`48967017811cc5f04b6b2a12e6f09816452cac42e5e27dfa7fa3dbbe20918a22`
after excluding timing data. The [336 inputs](composed/script-context.mjs)
vary context, adjacent script, base direction, ten language tags,
three faces, line width and breaker. Include the two-line colophon
of the Arabic school atlas. The license reads `CC BY 4.0.`.

Take glyph origins and text starts from the original display list.
Look up `scriptContext` on the containing VDT segment, as used in
[PDF text emission](../../packages/postext-pdf/src/pdf-backend/blocks/blockRender/segments.ts).
The display word alone omits this information. Resolve the glyphs
with that context and the verified face. Record the embedding
level and the script of each of the 6,198 non-space glyphs.
The recorded native baseline exposes levels and no script tags.
Neither file is allowed to supply the other engine's policy.

On 4d68d2638 native Rust matches 203/336 complete cases. All 404
line texts and source ranges already agree. Of the 133 failures,
28 include different widths, 18 different levels and one has
both. The remaining 88 differ exclusively on the order of the
paint rectangles within a selection. Retain the strict comparison
for all 1,494 selections. The left-to-right period within
`4.0` is glyph 170 with 268 units of advance in Noto Naskh Arabic.
Shaping it as 169 with 206 units changes the first line from
465.375 to 464.2770833333334 px. The isolated control measures
464.2770833333334 on both sides. A separate difference in the
percent sign of `10%` follows the locale, even with context off.

#### Order of selection paint (#2554)

The previous [physical iterator](../crates/engine/src/interactive/selection.rs)
remains available as `Highlight::regions`. A caller of
`Snapshot::flow_regions` can request the order of the 1.x
`rangeRects` API. It orders the separate pieces before mapping
them to the physical sheet. Only horizontal lines on a mirrored
sheet reverse the region traversal. The first menu target in a
two-line selection still belongs to the first line. Both paths
borrow the same pieces, positions and source ranges.

On the `--contexts` replay this single change accounts for all
88 differences with identical coverage. Each affected selection
had two disjoint rectangles in the opposite order. The score rises
from 203 to 291 of 336. No sort or order tolerance was added to
the verifier. The previous 305 paragraph, 128 edge and 296
division controls still pass in full. The 45 other cases retain
their differences in script, direction or both.

#### Initial number direction (#2557)

Both the general and the rich paragraph paths now take the Arabic
number rule from the publication direction and the resolved
language script. For an RTL edition of `az-Arab` or `ks-Aran`,
the percent sign in `4.0. 2026 10%` starts the visual line at
level 1. In `ar-Latn` it follows the digits at level 2. Run
`cargo test -p postext-engine --test paragraph arabic::` to
exercise the same text with a language override, a changed local
direction, both context settings and a closed dash.

The strict score rises from 291 to 308 of 336. All 18 outstanding
level failures now pass, including the case that still differs
in width. All 6,198 levels, source owners and 2,988 hits agree.
The 28 remaining cases differ on width, glyphs, origins, carets
and highlights. Three also differ on spacing.

#### Neighbouring alphabets and off-sheet hits (#2554, #2557)

Use `--neighbours` instead of `--contexts` in the Node and Python
commands. Omit timing flags. The two 1.x byte streams have SHA-256
`0c9c884afb69a4cd386d0710044e37d858cb57dafc64abcb45adebadb837277a`.
The 192 cases put a Latin, Greek, Hebrew, Cyrillic, Arabic, Syriac,
Indic, Han, Deseret, Thai or Armenian neighbour before and after a
number. Include a combining sequence, tatweel, an emoji, a
supplementary Arabic letter, a closed dash, time punctuation
and a 92 px column with an indivisible number. Missing glyphs
are intentional here. The script determination uses the source.

In the first narrow case the ink extends to x = 150.925 on a
132 px sheet before the script change. The original Rust runner
aborted because `hit_test` returned a text position while
`caret_at` and both 1.x backends found no point on this page.
The direct queries now share an outer sheet boundary and retain
the existing bleed clip on spreads. Selection by source and
`nearest_caret` can still address the part that overflows.
An additional Plex regression probes all offending digit
boundaries in both directions.

The runner now reaches the end without relaxing the assertion.
At this stage 145/192 projections pass. Record the first difference
in each field, including levels on a new line, cluster ownership,
and the Han and supplementary-script cases. Do not infer shaping
parity from the matching text of all 226 lines.

#### Carrying the selected script to the glyphs (#2557)

Repeat `--contexts` with `--check-scripts --require` on the Python
command. The published executable returns a script tag or null
for each non-space glyph. No hint enters through the Rust input.
[The integration tests](../crates/engine/tests/paragraph/script.rs)
use the repository's Naskh subset. The Latin and Arabic forms of
the period there are 91 and 90. Alternating the setting, replacing
a substitute with the requested family, clearing the cache and
switching the publication locale must keep the original snapshot
unchanged. Test rich and general breaking. Supplementary Arabic
letters must trigger bidi resolution too.

The original 1.x pins are unchanged on both rebuilt hosts.
Direct Rust now matches 336/336 including all 6,198 script tags
and levels, 404 lines, 2,988 positions and hits and 1,494
selections. The 305 paragraph, 128 edge, 296 division and 4,065
inline controls still pass. Of 2,885 projections in 49 other sets
only two have changed from a317cc712. With the named faces both
Arabic editions now agree in every inspected field. The line in
the atlas measures 465.375 px and the one in the school book
804.25 px. Another width differs from the earlier Rust build by
less than 6e-14 px. The substitute-face replay still matches 61/61
and the named set improves from 43 to 45 of 61. The other 16
documents remain under test.

Use `--neighbours --check-scripts` without `--require` to inspect
the 12 remaining failures out of 192. Two are generated Greek
hyphens. The original host projection assigns the extra glyph to
the first character of the next line, outside `sourceEnd`. Seven
cases have equal visible text and geometry but differ in the levels
of an all-LTR line or a Han line. The legacy segment can omit the
level there. Three mixed Han and number cases still differ on
geometry, one on the mapping of a physical hit. Keep these records
and determine the cause independently.

### Reuse within a script interval (#2558)

The [series checker](composed/neutral-series.py) checks 813
line ranges and advances and 5,376 Latin script assignments by
count in 12 paragraphs. It pins the reference geometry independently
of timings. The Rust executable compares every line and its glyphs
on each iteration. A second check in the shared measurer resolves
the same UTF-16 pieces in both directions and out of order against
an independent scalar scan. Boundaries include split surrogate
pairs, malformed inputs and unexpected strong scripts. The
resolver never shares state between paragraphs or parities.

The 336 contextual and 192 neighbour outputs are byte-identical
to the earlier native outputs. The two rebuilt hosts reproduce
both pins. All 2,885 projections across the 49 other layout
sets also remain byte-identical. The 12 open neighbour differences
above remain visible. See the [paired runs](BENCHMARKS.md#reusing-the-nearest-eligible-script-2558).

### Cell spacing and broken words (#2485, #2559)

Use the [Naskh comparison](composed/arabic-lines.py) with a new
directory. Set `cache` to the verified face directory and `addon`
to the built library. The `--cells` command also registers the
repository's Noto Serif SC language fixture, which covers all
360 glyphs on the Han-face side. The Naskh controls deliberately
include 100 missing glyphs. Each face has its own measurement.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked --no-default-features -p postext-engine --example arabic_lines
exe="$PWD/rust/target/release/examples/arabic_lines"
cd rust/migration/composed
export POSTEXT_NATIVE_PATH="$addon" POSTEXT_THREADS=1
for set in cells pieces
do
  for host in wasm native
  do
    POSTEXT_ENGINE="$host" node arabic-lines.mjs "$cache" "--$set" --measure > "$dir/$set-$host"
  done
  PATH="" "$exe" "$cache/noto-naskh-arabic/400-normal.ttf" "--$set" --measure < "$dir/$set-wasm" > "$dir/$set-rust"
  python3 -B arabic-lines.py "$dir/$set-wasm" "$dir/$set-native" "$dir/$set-rust" \
    "--$set" --check-scripts --report "$dir/$set.json" --samples "$dir/$set-time.json"
done
```

Use `--require` to fail on any difference. Keep the report
alongside the [direction check](composed/script-direction.py).
It uses the original paragraph and line bidi APIs directly.
Start from the same directory and variables. The second test
requires the Rust ranges to agree before checking the levels
and visual order at each glyph. Each inserted Greek hyphen has
a zero-length source at 5. The original host projection assigns
it the interval 5..6, already occupied by the following line.

```sh
for set in cells neighbours
do
  for host in wasm native
  do
    POSTEXT_ENGINE="$host" node arabic-lines.mjs "$cache" "--$set" --directions > "$dir/$set-dir-$host"
  done
done
POSTEXT_ENGINE=wasm node arabic-lines.mjs "$cache" --neighbours > "$dir/neighbours-wasm"
PATH="" "$exe" "$cache/noto-naskh-arabic/400-normal.ttf" < "$dir/neighbours-wasm" > "$dir/neighbours-rust"
python3 -B script-direction.py "$dir/neighbours-dir-wasm" "$dir/neighbours-dir-native" "$dir/neighbours-rust"
python3 -B script-direction.py "$dir/cells-dir-wasm" "$dir/cells-dir-native" "$dir/cells-rust" --cells
```

At 6a8a115a0 the strict check matches 58/112 cell records and
133/256 broken-word records. Of 123 differing word records, 88
differ only on text. The new word controls record the exchange
string verbatim. Check the paint text without the consumed
separator and limit the generated hyphen's ownership to the line
end. The separate direction check passes on 192 neighbours and
fails on `han-rtl-comma-114` in the cell set. Keep both captures
pinned. None of the other hosts' pins have changed.

### Packaged font fixtures and public links (#2449)

Repeat the [standalone package comparison](#standalone-package-after-adding-authoring-commands)
after enabling contextual script resolution. This checks the single
registry crate with the extra `unicode-script` edge. The SDK test run
needs the column fixture to resolve relative to the source file and
the IBM Plex Sans Arabic fixture and its OFL notice to be present in
the archive. [The external client check](sdk-check.py) compares both
files byte for byte with the repository. Require `RUSTDOCFLAGS="-D warnings"`
when documenting both `postext-engine` and the staged `postext` crate.
The public links for reading annotations, tab stops, leaders and
resource targets must resolve in both module trees.

On arm64 macOS Cargo packaged 724 files into 6,212,488 bytes.
The staged tree passed 277 tests including the doctests, with
two opt-in tests skipped. The [debug consumer run](results/sdk/script-comparison.txt)
produced the same 6,660,035 bytes from all three dependencies
with an empty executable search path, absent home, cache and
temporary directories and an unavailable CLI. This comparison
uses a local Cargo archive. Publication to a registry is separate.

### Cell spacing on mirrored pages (#2485)

Repeat the [two comparisons](#cell-spacing-and-broken-words-2485-2559).
The cell composer now handles horizontal paragraphs with more
CJK letters than word spaces on either page direction. The 47
differing boxes and one differing break now agree. All 128
line ranges, boxes and spacing records agree. The 716 glyphs
also agree on their scripts. The separate direction check passes
on 112/112 cell paragraphs and 192/192 neighbours. All 33 original
mixed-direction tests still pass. The 336 context, 729 other
Arabic, 4,065 inline and 2,885 layout projections are unchanged.

Strict VDT equality stays at 58/112 for cells. The 44 cases which
differ only on level have omitted levels in 1.x. In eight other
cases the 1.x display list also leaves a period on the other side
of the line. The final two records differ only on a trailing
exchange space (#2559). The neighbour series stays at 180/192.
All of its boxes now agree. Two of its Han records have the same
period difference. A click differs on one of those two records
and on four of the cell records.

Specifically, in `4.0. 本 GP` with an RTL base the 1.x paragraph
API places units 5,6,7,8,4,3,0,1,2 in that visual order. Its CJK
display list instead paints in logical order. With the resolved
levels the end of `GP` and the end of the space before `本`
coincide. A click exactly there selects position 5. A click
0.00001 px inside `GP` selects its end. For `本 10:30.` the
time and its trailing period have separate visual regions. The
[interaction test](../crates/engine/tests/interactive.rs) checks
both sides of that boundary and the two selection widths. These
are tracked differences against the 1.x display list. The raw
comparison still fails on them.

### Break switches, language and optimal lines (#2559)

Repeat the [two loops](#cell-spacing-and-broken-words-2485-2559)
with `for set in pieces piece-rules` in both. After the second
loop use this check for each of those two names.

```sh
for set in pieces piece-rules
do
  python3 -B script-direction.py "$dir/$set-dir-wasm" "$dir/$set-dir-native" "$dir/$set-rust" "--$set"
done
```

On these plain inputs the direction capture requires both
a discretionary ending and a verified extra character after
the source slice to classify a generated mark. The neighbour
and cell pins stay unchanged. Compare 4,240 authored glyphs
and 44 insertions for `pieces`. For `piece-rules` both 1.x
hosts agree on 4,608 authored glyphs and 79 insertions. The
[new controls](composed/script-context.mjs) use eight words,
two faces and four widths. The four settings disable both
break switches, select host shaping language, enable justified
optimal breaks or enable ragged optimal breaks.

The initial native comparison at 60392a2f5 matches 152/256
across 708 lines in the 1.x reference. There are 31 cases with
a different line range, 53 with different ink, 54 with different
script tags, 78 with different exchange text and four with
different hits. These sets overlap. Until the line ranges and
generated marks agree, the direction check fails as well.

### Word context at an actual division (#2559)

The [pieces check](#cell-spacing-and-broken-words-2485-2559)
moves from 133 to 252 complete matches out of 256. All 661
lines, 4,284 glyphs, source ranges, positions, tags, 2,048
stops, 2,048 clicks and 1,024 selections agree. The four
differences are omitted levels in 1.x for `كتاب-4.0` at
82 px. All 256 [direction checks](#break-switches-language-and-optimal-lines-2559)
agree including level 2 for the digits. Keep both reports.

The [native tests](../crates/engine/tests/paragraph/script.rs)
cover the intact word, the selected cut and a second cut in a
numeric remainder. The registered Naskh test face remaps its
glyph ids. Check the same 34.65 px or 33.1 px for `4.0` with
context on or off and verify the source of the period.

Both cell exchange strings now agree as well (60/112 fully
matching). The neighbour series remains at 180/192. The
direction checks pass on both. The 336 original contexts,
729 other Arabic cases and 2,885 layout projections retain
identical captures. The 4,065 inline comparisons pass.
The independent `piece-rules` suite moves from 152 to
209/256. Its missing mark at `naskh-en-noDash-82` is
still an error. [Timings and allocation counts](BENCHMARKS.md#resolving-the-script-at-the-selected-cut-2559).

### Break policy and per-piece measurement (#2559)

[Original controls](#break-switches-language-and-optimal-lines-2559)
and [raw samples](BENCHMARKS.md#native-word-pieces-under-four-break-policies-2559).
The strict `piece-rules` result moves from 152 through 209 to
253/256. Both hosts agree on all 708 ranges, boxes and lines,
4,687 glyphs, source intervals, levels and script tags, 2,048
stops, 2,048 clicks and 1,024 selections. The direction check
agrees on all 79 insertions. The four `pieces` differences
remain confined to levels absent from the legacy VDT.

Three documents in the first comparison still have different
glyph origins. At 124 px with justified optimal breaks, 1.x
sets block tracking to −0.25 px on `Book-4.0` and `4.0-Book`
and −0.125 px on `pre-2001`. The original host capture
increments the pen by the shaper advance alone within each
run. The first run of `CC` starts at x=20. Each C advances
17.75 px and the display run for the pair is 35 px on the
first two cases. The native second C is at 37.5 and the raw
projection at 37.75. The same issue affects the second line.

Keep that pin and report. Capture the advances with the actual
`DisplayRun.tracking` independently. This check is restricted to
these simple non-RTL runs. It verifies one glyph per character,
consecutive clusters and exact measured run end (1e-7 px).
The two supplementary host captures differ from their originals
only in 39 x coordinates over those three documents. Both match
all 256 native records with `--require`.

```sh
# Continue in rust/migration/composed with the same variables.
for host in wasm native
do
  POSTEXT_ENGINE="$host" node arabic-lines.mjs "$cache" --piece-rules --with-tracking > "$dir/tracked-$host"
done
for set in pieces piece-rules
do
  PATH="" "$exe" "$cache/noto-naskh-arabic/400-normal.ttf" --edit-words < "$dir/$set-wasm" > "$dir/$set-edited"
  python3 -B script-direction.py "$dir/$set-dir-wasm" "$dir/$set-dir-native" "$dir/$set-edited" "--$set"
done
python3 -B arabic-lines.py "$dir/tracked-wasm" "$dir/tracked-native" "$dir/piece-rules-edited" \
  --piece-rules --with-tracking --check-scripts --require --report "$dir/tracked.json"
```

The edit loop replaces each full word with `4.1`, then
`Book–4.2`, then the original, in one session per record.
Each of the 1,536 revisions matches independently reopened
pages, diagnostics, glyph positions, selections and clicks.
Both the retained first snapshot and restored result match the
input. The 2,885 layout projections and 4,065 inline cases
are unchanged. Coverage includes short ranges and compounds,
an exponent, disabled dash breaks and the fallback on a word
wider than a line. See the [native regression tests](../crates/engine/tests/paragraph/script.rs).

### Slash opportunities and emergency cuts (#2561)

[Inputs](composed/word-joints.mjs) and [ordinary slash rule](DECISIONS.md#187--distinguish-a-slash-opportunity-from-an-emergency-cut).
Set `addon` to the built module and `dir` to a fresh absolute
directory. Start at the repository root. `--joints` selects the
existing paint and link projection. The new flags choose the
controls. `--dictionary` requests English hyphenation with the
ragged default. `--ragged-dictionary` also enables hyphenation
on left-aligned text.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked --no-default-features -p postext-engine --example inline_code
probe="$PWD/rust/target/release/examples/inline_code"
export POSTEXT_NATIVE_PATH="$addon" POSTEXT_THREADS=1
cd rust/migration/composed
for mode in ordinary dictionary ragged-dictionary
do
  set -- --joints --slashes
  if test "$mode" != ordinary
  then
    set -- "$@" "--$mode"
  fi
  for host in wasm native
  do
    POSTEXT_ENGINE="$host" node inline-code.mjs "$@" --measure > "$dir/$mode-$host"
  done
  for view in runs segments
  do
    if test "$view" = segments
    then
      PATH="" "$probe" --joints --segments --measure < "$dir/$mode-wasm" > "$dir/$mode-$view"
    else
      PATH="" "$probe" --joints --measure < "$dir/$mode-wasm" > "$dir/$mode-$view"
    fi
    python3 -B inline-code.py "$dir/$mode-wasm" "$dir/$mode-native" "$dir/$mode-$view" "$@" --report "$dir/$mode-$view.json"
  done
done
```

Repeat with `--require` for an exact comparison. The first
set combines 22 words at five measures in plain, bold, optimal,
disabled and linked form plus a frame at 40 pt. It includes
166 link segments. Both additional sets use plain, bold,
disabled and framed text. The three pairs of pinned 1.x
captures agree on 1,566, 977 and 984 lines respectively.

At b37eabe11 direct runs match 449/572, 275/352 and
243/352. The segment projection, which exposes the same
boundaries as the original display list, matches 428/572,
271/352 and 233/352. The ordinary set differs on 66 line
ranges and 102 boxes. For example, with 40 pt of space
`abc/xyz` in bold measures 38.544 pt on the host. Adding
the two natural widths separately gives 38.64 pt in Rust.
At 60 pt `echo PDF/` fits as the first line but that cut
is ineligible for `PDF/UA`. Use the [named-face comparison](composed/named-faces.json)
to check the actual guide, whose publishing card uses
8.3 pt Lora with 11.8 pt leading.

### Ragged hyphenation zones (#2562)

Use the executable, host paths and working directory from the
[slash probe](#slash-opportunities-and-emergency-cuts-2561) with
a fresh `dir`. The 520 [controls](composed/word-joints.mjs)
combine eight phrases, five zones (omitted, zero, 12 pt,
3 em and 80 pt), greedy and optimal left alignment and optimal
justification at 40, 60, 96 and 118 pt, plus framed greedy
text at 60 pt. All request US English ragged hyphenation.

```sh
for host in wasm native
do
  POSTEXT_ENGINE="$host" node inline-code.mjs --joints --zones --measure > "$dir/$host"
done
PATH="" "$probe" --joints --segments --measure < "$dir/wasm" > "$dir/engine"
python3 -B inline-code.py "$dir/wasm" "$dir/native" "$dir/engine" --joints --zones --report "$dir/diff.json"
```

Both 1.x paths agree over 2,086 lines and 6,140 runs. Before
the change, 363 native results agree across all fields. Line
ranges and words agree in 444 cases, boxes in 428, spacing in
489 and paint in 363. `--require` fails for any mismatch.

### Subpoint widths at word joints (#2561, #2562)

Reuse the [zone procedure](#ragged-hyphenation-zones-2562)
with `--thresholds` instead of `--zones` on both hosts and
on the comparison command. Timing is disabled for this sweep.
Seven words at 34 widths and three settings cover 714 inputs
and 2,047 lines. A word with a combining acute accent exercises
the tracking trials and both sides of a slash. A bare and a
marked break at the same offset distinguish the source ranges.

The [pre-change report](results/composed/slash-thresholds-before.json)
uses the same b37eabe11 release binary as the other two sets.
The hosts agree on all cases. Rust matches in 555, including
630 matches on line breaks and ranges, 606 on geometry,
555 on paint and 669 on spacing. Check the first differing
field at each width, including 38.6 pt for `abc/xyz` and
84.6 pt for `ACC/AHA/AAPA`. Both fit with the kerning across
the first slash preserved.

### Slash, tracking and zone replay (#2561, #2562)

Run [ordinary slash](#slash-opportunities-and-emergency-cuts-2561),
[zone](#ragged-hyphenation-zones-2562) and
[threshold](#subpoint-widths-at-word-joints-2561-2562)
checks with `--segments` and `--require`. Use `--edit-joints` on
the native execution for the separate [retained test](../crates/engine/examples/support/joint_edits.rs).
[CI](composed/verify-inline.py) does this for all five inputs.
The two 1.x hosts agree with each other and the original digests.
Rust compares the words, source intervals, line geometry, spacing,
positioned segments and links. The segment view preserves a breaker's
measured pieces even when final shaping combines them into one run.

| Input | Before | After | Lines | Painted segments |
|---|---|---|---|---|
| Ordinary | 428/572 | 572/572 | 1,566 | 2,579 |
| Dictionary | 271/352 | 352/352 | 977 | 1,565 |
| Ragged dictionary | 233/352 | 352/352 | 984 | 1,586 |
| Zones | 363/520 | 520/520 | 2,086 | 6,140 |
| Thresholds | 555/714 | 714/714 | 2,047 | 3,929 |

The previous and updated reports keep the raw run comparison
separate. Across the 2,510 inputs the native test additionally
substitutes `ACC/AHA`, then a word containing a discretionary
hyphen, a zero-width space and a combining accent, then restores
the original. Each of 7,530 revisions matches its own fresh
composition for physical pages, findings, lines and mapped
intervals. The initial result still reads as the unedited page.
The joint and zone controls join the earlier 4,065 checks for
a total of 6,575. The [break flags and wording of findings](https://github.com/drnachio/postext/issues/2563)
have their own gate.

The native paths keep slash policy separate from address punctuation.
They measure an unbroken prefix before deciding whether it fits,
including kerning over a potential cut. The optimal breaker can
use sorted native cluster ends for a tracked prefix that exceeds
the simple counter's repertoire. Its additional classification
input carries authored marks and free joints. The original
`measure_layout` interface remains available.

The two guide chapters now match. On physical page seven the
three affected cards are each 843.536745 layout pixels high
instead of 827.703412. `PDF/UA` starts the next line, which ends
in `press-ready`, leaving `sheets.` on its own line. The original
face profile is at 47/61 complete, the explicit substitution
profile at 61/61. Across 2,885 cases in 49 profiles, 47 entire
captures are byte-identical. Both named profiles also have a
two-line change of 2.84e-14 px in the 150 dpi Spanish organisation
chart. The changed additions round the last binary digit of
154.29666666666668 px. No break or source interval changes
there. The two profile results and every other case remain
visible separately.

### Emergency word divisions and warnings (#2563)

Use the executable, host paths and working directory from
[the slash probe](#slash-opportunities-and-emergency-cuts-2561)
with a fresh directory. Use [the same words plus 280 controls](composed/word-cuts.mjs)
for joining scripts, hard and nonbreaking hyphens, whole numbers,
links, accented text, long words and unbreakable spaces.

```sh
for host in wasm native
do
  POSTEXT_ENGINE="$host" node inline-code.mjs --break-info --measure > "$dir/$host"
done
PATH="" "$probe" --break-info --measure < "$dir/wasm" > "$dir/rust"
python3 -B inline-code.py "$dir/wasm" "$dir/native" "$dir/rust" --break-info --report "$dir/diff.json"
```

Both 1.x paths agree on 2,790 inputs and 8,595 lines. They
include 2,424 flagged lines and 521 findings with the page,
UTF-16 source range and text. Of these, 329 report character
division, 151 syllable division, 31 an overwide number and 10
a joining word that would lose its shaping if divided.

[Baseline](results/composed/word-cuts-before.json) at 2f8eceabf.
The initial probe can report actual number overflow, hyphen flags
and the native diagnostic line. There is no native division field
at this revision. The empty division list is deliberate. Across
all fields 2,439 cases match. Words and intervals match in 2,776,
hyphen flags in 2,700, divisions in 2,481, overflow in 2,780 and
findings in 2,476 cases. The 14 differing texts contain either
an explicit soft hyphen before an overwide suffix or U+2011.
Add `--require` to fail on any discrepancy.

### Native line findings and immutable revisions (#2563)

[The same 2,790 inputs](#emergency-word-divisions-and-warnings-2563)
now agree on all six observed fields, including all 521 word
findings. The [updated report](results/composed/word-cuts-after.json)
preserves every additional native finding separately. In particular,
498 paragraphs also reported the original generic `emergency-break`.
[Track its removal and local edit costs separately](https://github.com/drnachio/postext/issues/2564).

A soft hyphen before an overwide remainder no longer prevents
a fresh dictionary lookup in that remainder. U+2011 retains
its no-break meaning in ordinary flow and permits an emergency
character division when the whole word cannot fit. A URL joint
in an optimal line retains its break penalty without acquiring
the hard compound flag.

[CI](composed/verify-inline.py) exercises `--edit-joints` on
this suite too. All 9,365 comparisons across 18 suites passed.
The 5,300 cases that also change words each passed three revisions
against independent composition. The additional
[page insertion check](../crates/engine/tests/paragraph/divisions.rs)
covers a new page before the warning, a different UTF-8 byte
count, a shifted final range and clearing a previously visible
finding. The index and materialized diagnostics agree.

All 2,885 earlier layout projections retain the same pages and
lines. Two obstruction cases and the long-word capitals case
gain one finding each. In the retained mixed-script checks,
58 of 256 rule cases and 35 of 256 ordinary cases gain word
findings. No other field changes in those captures. These
tests exercise flowing text and placed frames. A repeated design
label without a fragment address needs independent treatment.

### Diagnostic ownership during edits (#2564)

[The indexed run](results/composed/word-cuts-indexed.json)
still matches all 2,790 line projections, including 521
word findings. The [probe](../crates/engine/examples/support/word_cuts.rs)
now also rejects any remaining `emergency-break`, including the
498 cases with that extra paragraph warning in the previous run.
All 9,365 controls and the 5,300 three-revision comparisons pass.

In 2,885 layout projections only `caps/long-word` and
`swatch/overfull` lose the generic paragraph warning. The
first retains a syllable finding. The second retains its
70 px object on a 55 px line. It has a physical overrun and
no split word. The [native tests](../crates/engine/tests/paragraph/divisions.rs)
check the line flag directly and include a free slash, a second
page that moves in source coordinates, stale-slice prevention
after a local replacement, a page reflow and a change that
escapes the page. A stored earlier revision remains readable.
The retained mixed-script projections lose the generic warning
on 69 of 256 rule cases and 52 of 256 ordinary cases. Removing
only that code from the earlier captures yields exact equality.

### Cursor placement at the ragged edge of a receiver (#2565)

The [recorded input and 1.x observations](baseline/composed/line-clicks.ndjson)
cover a paragraph split across frames with an exclusion, left,
right and centre alignment in both directions. Each version of
the story is opened separately. At 90 points per layout the
[host probe](composed/line-clicks.mjs) records the source offset
under the pointer. The printed run edges are independent of the
cursor query. Native and WASM kernels give byte-identical input
to the Rust probe.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$backend" node rust/migration/composed/line-clicks.mjs > "$out/$backend" || exit 1
  cmp "$out/$backend" rust/migration/baseline/composed/line-clicks.ndjson || exit 1
done
cargo build --manifest-path rust/Cargo.toml --release --locked --offline --no-default-features \
  -p postext-engine --example composed_layout
PATH="" rust/target/release/examples/composed_layout --line-clicks < "$out/wasm" > "$out/rust"
```

[The native baseline](results/composed/line-clicks-before.ndjson)
on `c0fe11f65` matches 980/1,080 offsets. All twelve documents
have at least one error. After replacing `water` with `café`,
the first line in frame B reads `sun makes a long path` between
815.17 and 1066 in the mirrored left-aligned case. At (774, 70)
the correct UTF-16 position is 171. The exact hit returns the
fragment. Both native caret calls selected 193 on the next line.
At (821, 70) both the editor and Rust select 172.

The retained receiver test was written before `ad1a221d9`.
At that earlier origin (768) the same point hit the first
word. Preserve the test of the actual advance as well as a
query at the old coordinate. The editor uses [block and line
selection](../../packages/postext/src/geometry/textGeometry.ts)
followed by inline clamping. The exact object query intentionally
leaves whitespace assigned to its owning fragment.

The [after capture](results/composed/line-clicks-after.ndjson)
matches all 1,080 editor positions. The [regression test](../crates/engine/tests/interactive/line_clicks.rs)
also checks all 1,080 object results and 1,080 drag results
against the native baseline. Both are unchanged. The row test
runs in upright frame coordinates. Additional checks exercise
rotations of −23° and 29°, the exact boundary of two adjacent
lines, both vertical directions and a point off the text. Run
`cargo test --manifest-path rust/Cargo.toml --locked --no-default-features -p postext-engine --test interactive`.

### Retained word review and cursor queries (#2563, #2564, #2565)

The [retained cases](composed/session-word-cuts.mjs) cover an
authored dash, a short word, a number, a joining word and two
different kinds of emergency cut. Compare the summary, an
indexed result, the full list and both forms of the press
report. An uncommitted prediction keeps the previous item
readable. A committed change makes that request stale. The
[receiver tests](composed/session-linked.mjs) retain the old
(774, 70) click and compare an ink hit at (821, 70), both with
the freshly opened document. At the old coordinate the fragment
is the physical object, position 171 is the insertion point
and 193 remains the closest point for a drag. These queries are
documented in the [session API](../crates/session/README.md#word-divisions-and-interactive-review).

Run the session differential with `--browser --idml-import`.
The addon, WASM, Python shared library, Chromium and the browser
module worker agree across 1,496 sessions, 13,631 responses and
3,615,693 bytes of binary replies. The shared-library Python
suite passes all 54 tests. The packaged TypeScript wrapper
passes the six focused tests under each kernel selection.
The native protocol adds cases for malformed input and a
document-level warning without a line.

### Original configuration keys and strict checking (#2560, #2566)

[The 15 command cases](config/commands.py) use isolated working
directories. The Bun command runs with each 1.x kernel, the Rust
command with an empty executable path. The current CLI and local
package report version 1.149.1. Use `--offline`, no network fonts
and `SOURCE_DATE_EPOCH=1700000000`. The [before run](results/config/commands-before.json)
on `393d81ff0` confirms that a loose `--config` with
`bodyText.fontSzie` or `layout.guterWidth` succeeds under
`--strict`. A misspelt `rotate` survives in a frame. Combining all
three only reports the frame. The project, project overlay and
`--set` controls catch the original spelling. The standalone
command misses all of these findings.

[Public checker inputs](baseline/config/keys.ndjson) separately
preserve 157 expected findings across 18 configurations. The
projections include the message, property name, suggested spelling
or null, dotted or pointer path, override order, case, accented
letters, a supplementary character, author-defined dictionary
entries, diagram classes, types and theme layers. The original
Rust engine agrees on just the four clean controls. Every layout
also receives a text change compared with fresh composition.

```sh
out=$(mktemp -d)
for backend in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$backend" node rust/migration/config/keys.mjs --measure > "$out/$backend" || exit 1
done
cargo build --manifest-path rust/Cargo.toml --release --locked --offline --no-default-features \
  -p postext-engine --example config_keys
PATH="" rust/target/release/examples/config_keys < "$out/wasm" > "$out/rust"
python3 -B rust/migration/config/verify-keys.py "$out/wasm" "$out/native" "$out/rust" --out "$out/report.ndjson"
cargo build --manifest-path packages/postext-rust/Cargo.toml --release --locked --offline \
  --no-default-features --features cli --bin postext-native --target-dir rust/target
python3 -B rust/migration/config/commands.py rust/target/release/postext-native "$out/commands.json"
```

Run from the root of a built workspace. Point `POSTEXT_NATIVE_PATH`
at the local addon if needed. The JavaScript fixture uses Node
24.22.1 and the command fixture uses Bun 1.4.5.

[After the loose Markdown fix](results/config/commands-loose.json),
the two existing kernel selections agree on all 15 command cases.
The CLI checks authored keys before constructing the in-memory
bundle. The existing per-run reporter coalesces a repeated spelling
from `--set` or a key that survives default removal. Two chapters
produce two warnings for the two distinct typos. Adding a frame typo
adds just its own warning. The clean spelling stays clean. With
`--fail-on unknownConfigKey` the example fails. Without either
failure policy it succeeds with the original warning. The native
program in this record is still the baseline control. The
[focused command tests](../../packages/postext-cli/src/__tests__/looseKeys.test.ts)
also cover a settings file wrapped in a manifest and `$schema`.

### Native key review in projects, sessions and commands (#2566)

The [first native capture](results/config/keys-after.ndjson) matches
the original 18 inputs and 157 ordered findings. The [command matrix](results/config/commands-after.json)
matches on all 15 inputs including exit status, severity and message.
Add `--require` to both Python invocations above. No expected page,
line, horizontal position, advance or edit path changed. A bilingual
[project test](../crates/engine/tests/project.rs) adds two typos to just
the French edition and reopens its saved bytes. Editing retains the
cached slice. Replacing the configuration clears the two warnings
while preserving the previous snapshot.

To run the [CI gate](config/verify.sh), set `POSTEXT_NATIVE_PATH`
to the built addon and run `bash rust/migration/config/verify.sh`
from the repository root with the public package built. This also
checks the TypeScript tables against their Rust generator. Both 1.x
kernels, direct native opening and adoption through `from_parts`
agree on 602 archives, 11 project folders, 2,445 selected editions
and 3,479 chapters. No selected edition has an unknown setting.
The corpus supplies negative controls. The authored cases above
supply known failures.

The [session controls](config/session.mjs) require exactly the same
typed fields, formatted messages, severity and order before and
after a text replacement. They also check document-level locations,
content preflight and rejection of a stale read. An early Chromium
run lost the own key `__proto__` during injection of the test
object. The browser runner now transmits JSON and decodes it in the
page before dispatching to both clients. With that key still in the
test, the addon, WASM, Python, Chromium and worker agree on all
1,514 sessions, 13,829 replies and 3,615,693 binary output bytes.

The first review covers top-level names, publication and diagram
sections, HTML overrides and template fields. A comparison of 2,885
layout projections with the previous native build changed only
diagnostics on 983 inputs. The 61 graphical object projections
have no diagnostic field. In the other 2,824 inputs both original
hosts confirm 971 occurrences of `bodyText.snapToGrid`, 12 of
`bodyText.letterSpacing` and six of `bodyText.indent`. Two further
findings are missing in this pass, `paragraphStyles[0].spacing` on
`insets/add-local` and `headings.h1` on `caps/heading`.

The loose-line and word-cost inputs contained `bodyText.snapToGrid`,
which the original checker rejects. Remove that ignored property from
the isolated line tests and [cost input](composed/word-cost.json).
The [dedicated regression](../crates/engine/tests/loose_lines.rs)
retains the invalid spelling and a valid named style. It requires the
same page geometry, all prior line findings and one additional
document warning. The historical captures are unchanged.

### Style names and nested key review (#2566)

The [extended review](results/config/styles-after.ndjson) matches
11/11 controls with all 167 warnings in order. It retains all 505
measured local edits. In total the [CI gate](config/verify.sh)
requires 324 ordered findings across 29 inputs. Both 1.x kernels
and both forms of opening a project still agree on the 2,445 live
editions. The session replay now covers 1,525 sessions, 13,950
replies and 3,615,693 binary bytes on each of five transports,
including all 29 key controls before and after the edit.

Run the following on the `inputs.ndjson` captures from the
[layout suite](composed/layout.py). Use each file once, excluding
the separate graphical object projection. Supply the addon path
as for the CI gate and compile the `config_keys` example first.

```sh
for mode in wasm native
do
  POSTEXT_ENGINE="$mode" POSTEXT_THREADS=1 node rust/migration/config/review-inputs.mjs \
    rust/target/debug/examples/config_keys "$@" || exit 1
done
```

All 2,824 inputs across 48 profiles match both original hosts,
including paths, suggested replacements and formatted messages.
984 inputs trigger 991 warnings, including both previously
missing fields. No font setup or successful layout is required
for the `--review` operation. The independent set of 61 object
projections remains unchanged.

The code-token check now descends only into registered token
kinds. The former TypeScript lookup also traversed objects named
after inherited properties such as `constructor`. Treat the
unknown token itself as one warning, consistent with diagram
types. [Rust](../crates/engine/tests/style.rs) and [TypeScript](../../packages/postext/src/__tests__/pipeline/code/codeBlocks.test.ts)
retain that case including a literal `__proto__` property. The
generated vocabulary preserves the public `CODE_TOKEN_KINDS` order.
The scope of nested key review still excludes independent checks
for design elements, exercises, production settings, die cuts and
cover blocks. No value validation is implied by a clean key check.

### Running text and actual PDF glyphs (#2534)

The [initial run](results/config/running-before.json) captures
the original public check and export with each kernel and the
in-process native command. It also compares the [public document
API](config/running.mjs) with the [native probe](../crates/engine/examples/running_faces.rs).
Use the same M4 setup, Node, Bun and addon as for key review. Set
`POSTEXT_NATIVE_PATH` to the addon and `kr` to a directory with
Noto Sans KR static weights 400, 500 and 700 under the usual
`400-normal.ttf` naming convention. The record pins font hashes.
The PDF inspection tool is PyMuPDF 1.27.2.3. All fonts are local.
The command test uses `--offline`, supplies no system font option
and empties PATH for Rust. The in-memory probe registers only
the 400 and 700 Korean faces and Open Sans 400, 600 and 700.

```sh
out=$(mktemp -d)
cargo build --manifest-path rust/Cargo.toml --release --locked --offline --no-default-features \
  -p postext-engine --example running_faces
cargo build --manifest-path packages/postext-rust/Cargo.toml --release --locked --offline \
  --no-default-features --features cli --bin postext-native --target-dir rust/target
for mode in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$mode" node rust/migration/config/running.mjs "$kr" --measure > "$out/$mode" || exit 1
done
PATH="" rust/target/release/examples/running_faces "$kr" --measure < "$out/wasm" > "$out/rust"
python3 -B rust/migration/config/running.py rust/target/release/postext-native "$kr" "$out/cli.json"
python3 -B rust/migration/config/verify-running.py "$out/wasm" "$out/native" "$out/rust" "$out/cli.json" "$out/run.json"
```

In the default two-page book each 1.x host passes strict checking
and paints four glyph IDs of zero on page two in Open Sans 600.
The same false pass occurs with a Korean title on an English
publication, a Korean title supplied through metadata, an explicit
header, an explicit footer and the document without Korean faces.
The native proof draws the Korean letters with registered fallback
when available but omits the fallback warning. Without a covering
face the native export also contains four zero IDs.

### Placed design lines and first use after #2534

Run the [same commands](#running-text-and-actual-pdf-glyphs-2534) with
`--require` on `verify-running.py`. The harness constructs its own
offline catalogue with the known static weights of Noto Sans KR.
Both the local catalogue used in the original measurement and the
isolated copy produce identical results after timing fields are
removed. The [observations](results/config/running-after.json) keep
all per-command warnings, page counts, font names and zero glyph
counts. The two 1.x hosts agree on all twelve results. The native
program ran with an empty executable search path.

- Korean, mixed-language and front matter titles now use a loaded
  heading or body face that covers the complete expanded string.
  All three hosts have zero missing glyphs. In the English edition
  a Latin folio still uses Open Sans. A book-level text language
  takes precedence over the edition. Worker jobs carry the language
  and a reused chapter cache distinguishes editions.
- Explicit Open Sans running heads and footers fail strict checking
  on the first affected page. The 1.x permissive proofs show four
  zero glyphs. The registered Rust fallback paints all four letters
  in Noto Sans KR, retains the request and identifies the provider.
  Without a covering face each proof has four actual missing glyphs.
  A parity-suppressed element and an empty slot produce no warning.
- Of eleven direct cases the three with authored, unsupported
  characters and a usable fallback account for 102 changed advances,
  including the title on 100 successive pages. Every other occupied
  line matches in text, page, requested and resolved family and
  weight, and advance within 0.000001 document pixels. The one truly
  unavailable character is reported on the affected page. An edit
  is checked against full layout after each measured operation.
- Weight 600 with only the static 400, 500 and 700 faces loaded
  selects 500 in the original native publication policy and 700 in
  the two CSS hosts. The catalogue classifies this as an available
  cut that was not loaded. This difference is tracked in [#2567](https://github.com/drnachio/postext/issues/2567).
- Against the previous 2,885 composed projections, 2,877 were
  unchanged. Five bound controls gain 18 missing-glyph findings,
  including ten in the Arabic textbook and five in the Arabic
  atlas. One named control gains a glyph fallback. Two other
  controls gain one configuration warning each from #2566.
  The change is confined to diagnostic codes and their counts.
  The 61 object controls and the 9,365 inline controls still agree.

### Static publication weights before #2567

Use the original CSS helper through the public package with both
backends active. Run from the checkout with built TypeScript packages,
`POSTEXT_NATIVE_PATH` set to the addon and a locked offline Rust
toolchain. The positive and negative input values encode upright and
italic static cuts respectively. The Rust probe registers the same
descriptor matrix over test fonts. It uses a Latin primary in the
small stack and an Arabic letter supplied by the nineteenth family
in the extended stack.

```sh
out=$(mktemp -d)
cargo build --manifest-path rust/Cargo.toml --release --locked --offline --no-default-features \
  -p postext-engine --example face_matching
for mode in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$mode" node rust/migration/config/weights.mjs > "$out/$mode" || exit 1
done
PATH="" rust/target/release/examples/face_matching < "$out/wasm" > "$out/rust"
python3 -B rust/migration/config/verify-weights.py "$out/wasm" "$out/native" "$out/rust" "$out/result.json"
```

All twelve families cover both requested slants and every integer
weight from 1 to 1,000. The TypeScript hosts agree on 24,000 picks.
The direct native method matches 21,106. The 24 shaped weights per
slant include 399–401 and 499–501. Both shaped paths agree with the
native lookup in all 576 cases. Each agrees with the CSS selection
in 468 cases. The validator independently computes the nearest
cut including its original ordinal. An exact tie keeps the first
registered face. The [running text test](#placed-design-lines-and-first-use-after-2534)
separately verifies actual static fonts embedded in PDFs.

### Static publication weights after #2567

Keep both unmodified host responses and the nearest response from
[the original recipe](#static-publication-weights-before-2567).
Use a new output name for the combined comparison. Use the same
offline CLI, Noto Sans KR cuts and tool versions as the running
text suite, with fontTools available to compare embedded outlines.

```sh
PATH="" rust/target/release/examples/face_matching --css < "$out/wasm" > "$out/css"
python3 -B rust/migration/config/verify-weights.py "$out/wasm" "$out/native" \
  "$out/rust" "$out/new.json" --publication "$out/css"
python3 -B rust/migration/config/weights-cli.py "$native" "$fonts" \
  "$out/catalogue.json" --capture-legacy
```

- The CSS policy agrees on all 24,000 direct queries and all 576
  placements in **each** stack. The nearest policy retains its
  original face index for every query and placement. Compare the
  [combined evidence](results/config/weights-after.json) to the
  [frozen inputs](results/config/weights-before.json).
- Five [offline cases](results/config/weights-catalogue.json)
  exercise both original CLIs and native Rust. A request for 600
  resolves to Noto Sans KR Bold 700 with identical letter contours
  and extracted text across 15 PDFs. Only an advertised, unavailable
  600 normal causes a strict failure on page one. No catalogue,
  an absent variant, another style and another weight all pass.
  Changing the listing preserves geometry within each host. The
  separate 36 running cases now check 700 and strict status 3 for
  the missing listed cut across the three paths.
- The capture switch requires the known 0.848 pt position difference
  in this revision (#2568). The two JS hosts embed 280-unit spaces
  between Hangul words. Rust embeds 227-unit spaces. The normal
  assertion requires equal advances and origins within 0.0001 pt.
  Each glyph index addresses its own embedded subset. The probe
  compares contour endpoints, coordinates and flags across subsets.
- The transport replay includes edits under both policies and
  rejection of an unknown value. Across 1,528 sessions, 13,974
  replies and 3,644,983 binary bytes per host agree on the addon,
  WASM, Python, Chromium and Web Worker.

### Running text from VDT to PDF before #2568

Use the same Noto Sans KR static 400 and 700 files as the running
font controls. The input generator records both file hashes.
Build the TypeScript packages including postext-pdf first. Use
the 1.x native addon in `POSTEXT_NATIVE_PATH` and the locked Rust
toolchain. The verifier uses Python, PyMuPDF, NumPy and fontTools.

```sh
out=$(mktemp -d)
fonts="$HOME/.cache/postext/fonts/noto-sans-kr"
cargo build --manifest-path rust/Cargo.toml --release --locked --offline \
  -p postext-engine --no-default-features --features pdf --example running_spaces
for mode in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$mode" node rust/migration/config/spaces.mjs \
    "$fonts" "$out/test-$mode" --measure > "$out/test-$mode.jsonl" || exit 1
done
PATH="" rust/target/release/examples/running_spaces "$fonts" "$out/test-rust" \
  --measure < "$out/test-wasm.jsonl" > "$out/test-rust.jsonl"
python3 -B rust/migration/config/verify-spaces.py "$out/test" "$out/before.json" \
  --capture-before --legacy-metadata
```

The [before record](results/config/spaces-before.json) is a positive
test for each known difference. The generator opens each preset and
chapter in memory. All 27 widths, baselines and starting positions
agree within 0.000001 pt. Rust checks the transforms and placed glyphs
on the display list against the actual PDF, within 0.0001 pt. The
original hosts emit identical outlines, positions, widths, readings
and pixels to each other. Relative to Rust they show these differences.

- Seven headers exceed their line's measured advance. A 280-unit
  space replaces the 227-unit space in a 1,000-unit em. At 8 pt
  this moves each subsequent letter by 0.424 pt per substitution,
  up to 2.120 pt on the five-space control. The legacy title
  `첫 번째 장` measures 33.072 pt and ends at 33.920 pt. The same
  difference occurs in `AV To office` under Korean document shaping.
  The controls include the `ffi` ligature and three kerning pairs.
- The seven cases differ at each of 72, 144 and 288 dpi. All other
  strips are identical. The strip spans x = 30–135 and y = 26–47 pt.
  Raw hmtx entries, positioned ink and actual raster samples test
  different stages of the pipeline.
- Two original headings read U+0020 for U+00A0. The native PDF
  preserves both non-breaking spaces in each heading. In document
  mode the legitimate 280-unit no-break spaces already fit.
- Three catalogues say `en-US` when the manifest alone selects `ko`
  or `en`. Native output uses the served locale. Explicit `ko`, `en`
  and `ja` overrides agree. This is the independent #2569 control.

### Running text from VDT to PDF after #2568

Use the [original commands](#running-text-from-vdt-to-pdf-before-2568)
in a fresh directory. For this intermediate build use only
`--legacy-metadata` when verifying the space controls and remove
`--capture-legacy` from the [offline weight test](#static-publication-weights-after-2567).
Validate the written files with veraPDF 1.28.0.

```sh
python3 -B rust/migration/config/verify-spaces.py "$out/test" "$out/fitted.json" --legacy-metadata
verapdf --format text --flavour ua1 "$out"/test-*/*.pdf
```

- [Fitted controls](results/config/spaces-fitted.json) retain the
  original measurements and native glyph arrays. All 27 cases now
  have matching extracted text and advances. The largest position
  difference is 0.00002671 pt. The three 27-file sets pass all 81
  PDF/UA-1 checks. Each of the 81 raster strips per host now matches
  native output exactly. This verifies the actual header region only.
- [Five offline catalogues](results/config/weights-catalogue-after.json)
  on three CLIs produce the same six glyph advances and outlines.
  The weight, strict status and first-use page remain unchanged.
  All 36 running cases retain their expected missing-glyph results.
- Per-glyph `ActualText` on the shared space preserves U+00A0.
  A whole-line replacement had duplicated the final syllable in
  PyMuPDF extraction and was rejected. The underlying font map still
  gives U+0020 to both spaces. Read with marked content enabled.
  Tests cover already fitting lines, an unrelated advance, the
  original unmeasured path, kerning, ligatures, silent text and cache
  isolation. Ordinary body text keeps its previous extraction policy.
- The [5,452-byte test subset](../../packages/postext-pdf/src/__tests__/fixtures/cjk/make_running_fixture.py)
  is built from the same Noto Sans KR Bold file with fontTools.
  Its GSUB and GPOS rules run in the engine tests and the PDF suite.
  This small fixture requires no installed font or network download.
  The full-file matrix above remains independent of the subset.

### Edition metadata before #2569

Use the [running title setup](#running-text-from-vdt-to-pdf-before-2568)
and the same native binary and font folder as the
[offline weight check](#static-publication-weights-after-2567).
Build the updated `running_spaces` example. Use a fresh directory
and the 1.x addon at `POSTEXT_NATIVE_PATH`.

```sh
out=$(mktemp -d)
for mode in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$mode" node rust/migration/config/editions.mjs \
    "$fonts" "$out/test-$mode" --measure > "$out/test-$mode.jsonl" || exit 1
done
PATH="" rust/target/release/examples/running_spaces "$fonts" "$out/test-rust" \
  --measure < "$out/test-wasm.jsonl" > "$out/test-rust.jsonl"
python3 -B rust/migration/config/verify-editions.py "$out/test" "$out/report.json" \
  --capture-before --period-control
python3 -B rust/migration/config/editions-cli.py "$native" "$fonts" "$out/test-wasm.jsonl" \
  "$out/cli.json" --capture-before --period-control
```

- [24 cases](results/config/editions-before.json) cover twelve
  editions with and without a structure tree. Each original host
  sends actual chapter jobs to a Node worker. Compare the returned
  VDT with an in-process build, then demand identical PDF bytes.
  Direct Rust opens the same two files through an in-memory provider.
  Its second export must be identical.
- The selected edition, extracted text and all glyph origins agree
  within 0.0001 pt. Twenty language tags differ between the original
  writers and Rust. The original catalogue inherits `en-US` or a
  hyphenation override unless the config has its own locale. Tagged
  outputs name the same language in the catalogue and XMP. Plain
  files have no structure tree or Dublin Core language entry.
- [CLI checks](results/config/editions-cli-before.json) compare 36
  project PDFs plus a loose file on each host. Two two-chapter
  projects are also exported with `--threads 2` on both original
  hosts. Ten of twelve project tags disagree. Explicit `es_mx`
  and `ja` overrides agree. The two loose input defaults still
  differ and remain checked independently.
- Eight single-page cases preserve a difference of nine RGB
  channels, maximum 20, at 72 dpi. A period after `한지` uses
  278 or 279 font units (#2570). Changing language metadata must
  preserve each host's recorded paint, content stream and text.

### Edition and passage languages after #2569

Repeat the [before procedure](#edition-metadata-before-2569) with
`--capture-before` removed from both commands. Keep `--period-control`
to reproduce this revision. Check the 36 tagged PDFs independently.

```sh
verapdf --format text --flavour ua1 "$out"/test-*/*-tagged.pdf
```

- [24 in-memory cases](results/config/editions-accessible.json)
  agree on publication language across all three hosts. XMP agrees in
  every tagged file. Workers reproduce the direct 1.x output byte for
  byte. All text, origins, content stream hashes and rasters match the
  respective before records. Eight cross-host rasters still differ
  at the final full stop (#2570).
- [12 projects](results/config/editions-cli-metadata.json) now agree
  in both 1.x CLI modes and the native executable. Four threaded
  exports reproduce their serial controls. The loose-file controls
  continue to enforce each CLI's previous default.
- All 36 tagged files pass veraPDF 1.28.0 PDF/UA-1 (34 before
  correcting paragraph tags). There are no paragraph language
  overrides in this corpus. The Rust PDF integration tests separately
  require a genuine passage override, script and region casing and
  preservation of extension and private-use subtags. The earlier
  27 spacing controls also pass PDF/UA-1 in all three hosts (81 PDFs).

### Edition selection and OpenType before #2570

At the revision introducing this section, build the original packages
and the native addon as in [the edition controls](#edition-metadata-before-2569).
Use the same Noto Sans KR folder, with `POSTEXT_NATIVE_PATH` set.
Use the repository root, an empty output folder, Python with fontTools,
NumPy and PyMuPDF 1.27.2.3, and the locked Rust workspace.

```sh
out=$(mktemp -d)
python3 -B rust/migration/project-cases.py > "$out/projects"
for mode in wasm native
do
  export POSTEXT_THREADS=1 POSTEXT_ENGINE="$mode"
  node rust/migration/config/edition-ink.mjs "$fonts" "$out/test-$mode" \
    --measure > "$out/test-$mode.jsonl" || exit 1
  node rust/migration/project-host.mjs --languages < "$out/projects" \
    > "$out/projects-$mode" || exit 1
done
(cd rust && cargo build --locked --release -p postext-engine --no-default-features \
  --features pdf --example edition_ink --example project_probe)
PATH="" rust/target/release/examples/edition_ink "$fonts" "$out/test-rust" \
  --measure < "$out/test-wasm.jsonl" > "$out/test-rust.jsonl"
PATH="" rust/target/release/examples/project_probe --languages \
  < "$out/projects" > "$out/projects-rust"
python3 -B rust/migration/config/verify-edition-ink.py "$out/test" "$out/projects" \
  "$out/report.json" --capture-before
verapdf --format text --flavour ua1 "$out"/test-*/*.pdf
```

- [Before record](results/config/edition-ink-before.json). The original
  hosts agree on all 32 layouts and produce identical PDF bytes. The
  driver records the actual advance requests that reach HarfBuzz.
  Cached requests can be absent. It also shapes the first word and
  the isolated period directly on the original font. The PDF check
  expands the TrueType outlines and compares points and contour ends.
  Subset glyph numbers are local to a file.
- The regular period in `한지.` is glyph 15 (278 units) under `en-US`
  and glyph 22503 (279) in a Korean Hangul run. On its own it is 15
  under either language. With no explicit text language, 1.x resolves
  `en-US` and permits character breaks. Rust uses the Korean edition,
  keeps words together and measures 16.952 pt against 16.944 pt.
  The suffix after that period moves by 0.008 pt in the mixed sample.
- Across the 32 cases there are 14 different shaping languages, 12
  different effective passage languages, ten changes of word breaking
  policy, nine first-word glyph differences, 13 line width differences
  and 12 pages with different outlines and pixels. The controls include
  explicit `ko_kr`, local language declarations, Latin kerning and a
  ligature, digits, two weights, a legacy config and a locale map.
  All 96 PDFs pass veraPDF 1.28.0 UA-1.
- The configuration-only check opens 602 archives and 11 project
  folders, selecting 2,445 editions with 3,479 chapters. Served locales
  and the Korean word break flag agree. There are 92 different layout
  tags and 91 shaping languages after ignoring case and separators.
  Ninety differences belong to empty designs. One chapter is affected
  by the OpenType language discrepancy. This comparison does not render
  the archived books.

### Edition selection and OpenType after #2570

Repeat the [before procedure](#edition-selection-and-opentype-before-2570)
without `--capture-before`. Also repeat the
[metadata procedure](#edition-metadata-before-2569) without
`--capture-before` or `--period-control`. Use the rebuilt WASM and
native kernels for both original hosts.

- [32 cases](results/config/edition-ink-native.json) now agree on
  document and passage shaping languages, Korean word breaks, original
  full-word and isolated probes, layout width, embedded periods and
  expanded glyph outlines. All 96 page comparisons at 72, 144 and
  288 dpi are pixel-exact. Absolute PDF origins agree to 0.0001 pt.
  Both original hosts still reproduce the original record. All
  2,445 selected project configurations agree on both tags and the
  word-break flag, with no change in served editions.
- The [24 publication cases](results/config/editions-period.json) and
  [12 CLI projects](results/config/editions-cli-period.json) agree
  across the three hosts. The old 1.x paint and operators stay fixed.
  Ten native streams split the first syllable from the second. The
  verifier reverses only that exact operator sequence in memory and
  requires the full old stream digest. Eight of these pages also now
  use the old 1.x period outline. The two legacy files retain the
  old raster. All 96 tagged lettering PDFs, 36 tagged publication files
  and 81 earlier running-space PDFs pass veraPDF 1.28.0 UA-1.
- The 49 layout profiles (2,885 cases), 61 object projections and 512
  retained Naskh controls preserve their previous captures. Replay
  the [inline checks](#inline-text-comparisons-in-ci-2451) for the
  additional 9,365 controls. Native integration tests cover the
  underscore spelling on the offline bold subset, project reopening,
  a local language change and a line whose period paints a localized
  glyph while retaining the measured cell width.

Two actual books have layout tag differences in the before record.
Render them with `pdf FILE --offline --json --font-dir DIR -o OUT`
in both original modes, and with an empty executable search path in
the native command before and after the change. Use the same cached
Nunito and Fredoka static cuts in DIR. The previous and revised native
page text, operators and pixels at 72 dpi match within each book.
[The Lantern](../../docs/examples/open-bundle/lantern.postext) has
two pages with matching extracted text and different cross-host
rasters. In [Our World](../../apps/web/public/docs-examples/our-world-before.postext)
both original modes have three pages and three `contentInConfig`
warnings. Both native runs produce one page with just a title and
folio and no warnings. Track the missing content in
[#2571](https://github.com/drnachio/postext/issues/2571).

## Structural headings and running designs (#2571)

Start in the repository root with the existing 1.x builds of core,
bundle, CLI, WASM and the Node add-on. Point `POSTEXT_NATIVE_PATH`
at the compiled add-on. The two open type families in the CLI and the
offline Fredoka and Nunito cache must match the 17 checksums in
[the original record](results/sections/before.json). The harness
performs no network lookups.

```sh
out=$(mktemp -d)
fonts="$HOME/.cache/postext/fonts"
for mode in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$mode" node rust/migration/sections/section-pages.mjs "$fonts" --measure > "$out/$mode"
done
(cd rust && cargo build --locked --release --no-default-features -p postext-engine --example section_pages)
PATH="" rust/target/release/examples/section_pages "$fonts" --measure < "$out/wasm" > "$out/direct"
python3 rust/migration/sections/verify.py "$out/wasm" "$out/native" "$out/direct" --baseline rust/migration/results/sections/before.json
```

The digest covers every original case including its inputs and tree,
excluding only timings. The two 1.x projections must be identical.
Each direct case compares page count, labels and blank reason, heading
visibility, text, ID, level, style, source range, position and height,
body text and origins, running resource, text, path, crop flag,
rectangles and line positions. Tolerance for numbers is below 0.000001
layout units. The warning field compares `contentInConfig` alone.
The direct probe also lists every diagnostic code separately. Add
`--require pages labels headings body` for a flow gate and `--require all`
for the whole projection. Inspect each mismatch before changing code.

At `e4efc081f` only 17/29 cases agreed on page count, 1/29 on all
heading fields and 13/29 on the body. The originals produced 61 pages
and Rust 42. The archived book `our-world-before.postext` accounted
for three original pages with three pictures and three review findings.
The native painter emitted ten glyphs and zero images on a single page.

The first flow pass after ADR 200 restored 61 pages and 29/29 matches
for labels, blank reasons, headings, ordinary body and contents rows,
and the entire footer. Header geometry matched 28/29. The real book
still needed design elements and warnings. Two corrections to the
native probe count a contents row as a paragraph and distinguish the
source of a part divider from a Markdown heading. The baseline file
retains the first projection. Neither correction changes the 1.x inputs
or trees. The independent contents suite still matches 67/67. Both
`flow-collapsed` and `frame-collapsed` retain the structural heading
but no longer report an ink line for `# First {hidden="true"}`.

Two books in the 2,885 layout controls dropped one spurious
`missing-glyphs` finding each under substituted fonts. Imported
`idml-cjk-rtl-0` also dropped one `glyphFallback` with named fonts.
Both page templates in that import turn off both slots. The Arabic
`children-textbook-pages` edition suppresses the header in `saberes`
and both slots in `unidad`. Removing only those explicit false values
from in-memory inputs reproduced both prior projections byte for byte
with each font profile. The fixed-template regression exercises a
strict missing glyph in a disabled slot and an independently replaced
footer.

### Section artwork and publication

The extended [placement result](results/sections/paint.json) compares
all 96 sheets in 64 cases. Scope includes container, page and outer
anchors, offsets, fixed, auto, fill and capped widths, horizontal and
vertical alignment, marked and plain lines, case, explicit leading,
wrapping, clip declarations, all three ellipses, rectangles, rules,
template precedence and the three physical pictures. All geometry and
projected text matched. The remaining 19 cases with a content warning
are a separate gate. Run the section commands above with
`--baseline rust/migration/results/sections/designs-before.json`.

With the same inputs, the CLI built from `packages/postext-rust` and
the bundled CLI dependencies installed, run the following. Build the
fixed and flow outputs in fresh directories. `$out` and `$fonts`
come from the previous check. Set `cli` to the absolute path of the
Rust binary. The scripts need Python with PyMuPDF. The binaries under
test read the local project with an empty executable search path.

```sh
sh rust/migration/sections/commands.sh "$out/cli" "$cli" "$fonts"
(cd rust && cargo build --locked --release --no-default-features --features pdf,raster -p postext-engine --example section_pages)
head -n1 "$out/wasm" | PATH="" rust/target/release/examples/section_pages "$fonts" --measure --out "$out/sdk"
python3 -B rust/migration/sections/publication.py "$out/wasm" "$out/cli" "$out/sdk" \
  --baseline rust/migration/results/sections/publication-before.json
verapdf --format text --flavour ua1 "$out/sdk/book.pdf"
epubcheck "$out/sdk/flow.epub"
epubcheck "$out/sdk/fixed.epub"
```

The [first complete paint result](results/sections/publication-before.json)
compares both original CLI kernels, the Rust command and the direct SDK.
All reproduce the same three bookmarks, complete extracted PDF text,
one painted image per sheet and nine independent RGB hashes with
PyMuPDF 1.27.2.3. The native output passes veraPDF UA-1 and both EPUBs
pass EPUBCheck. The separate six-page part and contents design control
retains all 36 exact rasters across UA-1 and UA-2.

**Open at this checkpoint.** Neither original PDF associates any of the
sixteen text elements with the tag tree. The first native result has
three empty H1 tags. The legacy fixed HTML and EPUB have all nine body
paragraphs. They are missing from the first native HTML and EPUB text
layers and the original reflowable EPUB. The editable native Word
facsimile and IDML story payloads contain the nine paragraphs in design
order. These checks cover text and linkage. They do not prove an
identical result in desktop Word or InDesign. `--require-reading` and
`--require-warnings` make the two additional gates mandatory.

### Configuration content review (#2571)

The [direct review](results/sections/content.json) checks every verdict,
ordered path, first sample, count, character total, owner ID and formatted
message against both hosts. Original hashes cover the inputs as well.
Direct hashes cover the returned fields only. The groups are compared
field by field in [verify-content.py](config/verify-content.py).
All 5,280 settings, 440 individual verdicts and 51 grouped messages
agree. The 2,445 resolved edition configurations are checked with empty
metadata to isolate the rule from project loading. The independent
[layout run](results/sections/review.json) now agrees on all 64 groups
of warnings as well as all 96 sheets. The CLI comparison with
`--require-warnings` requires the three original messages, order,
severity and kind on all four commands plus the native CLI's diagnostic
`code` equal to the original kind. No additional properties may appear.

`heading_sections` also changes the front matter, edits the body,
undoes the title edit and replaces the preset. The title change can
both introduce and suppress a warning. A body-only edit shares the
original findings and old snapshots stay readable. Disabled checks
still allow individual classification. Supplementary-plane samples
count scalars, path lists stop at twenty and aggregation spans both
template sides. The diagnostic flags potential authoring problems.
It is independent of page semantics, font selection and text placement.

### Standalone lesson publications (#2571, ADR 201)

Repeat the section commands above with `--require-warnings` and
`--require-reading` on `publication.py`. Install NumPy alongside
PyMuPDF for the additional profile comparison. The SDK check writes
`ua2.pdf` using PDF/A-4 and PDF/UA-2 together. Validate it independently
with `verapdf --format text --flavour ua2` and `--flavour 4`.
[Before changing the tags](results/sections/profile-before.json)
the native CLI at `6603c258b` used the same font directory and
`--set 'pdfGeneration.conformance=["pdfa-4","pdfua-2"]'` on the PDF
command. The existing [1.x baseline](results/sections/publication-before.json)
is unchanged.

The [post-change record](results/sections/reading.json) verifies the
three lesson openings. Each of the 16 authored texts maps to its own
logical element. The 23 marked runs occur in order on the correct
pages (8, 9 and 6). Follow the structure root to its children, check
the page and MCID on every reference, isolate each node's content in
an in-memory copy, decode the words and check the page parent trees
in reverse. The native CLI and both SDK profiles pass. The original
PDFs expose no such associations. The three headings retain the
same bookmark destinations. Each native HTML and EPUB edition
contains every lesson paragraph once, with the original order of all
labels, titles, paragraphs and the rain gauge caption. Standalone
SVG groups label all 16 elements without repeating wrapped text.
DOCX facsimile and IDML retain the nine paragraphs in order.

Both PDF profiles exactly match their own pre-change RGB rasters
at 72, 144 and 288 dpi. The two profiles share identical page
drawing streams. The PDF/A-4 file declares an sRGB output intent.
The default file has no output intent. Between those output
conditions MuPDF changes some components by one level out of 255.
The per-page channel counts and peak deltas remain in the record.
No cross-profile tolerance is used to accept a same-profile change.
veraPDF passes UA-1 for the first file, UA-2 and A-4 for the second.
EPUBCheck reports zero errors and warnings on the two SDK archives.

### Optional page design protocol (#2450, #2494, #2533, #2571)

[The focused check](sections/session-design.mjs) compares all page
and summary hashes from the [pre-extension run](results/sections/binding-before.json),
including 896 pages with and without glyphs. Both release hosts reject
the same invalid triple layout. The [new transcript](results/sections/binding.json)
also compares standalone and combined responses in each host and
between hosts. It checks all 106 part elements, 181 elements in 110
designed contents rows, their leader substitutions, title sources,
hidden fragments, original configuration paths and sheet rectangles.
The 64 section cases include 35 grouped findings and all 16 reading
elements of the lesson project. The typed findings match the original
checker. Plain `page` and `fragment` clients never receive the extension
unless requested on `page`.

`session-diff.mjs` now compares 1,530 sessions, 13,991 replies and
3,645,114 binary bytes per host across the Node addon, standalone
WebAssembly, Python, Chromium and a module worker. Two new end-to-end
cases include a designed contents row and part, an independent hidden
lesson with bold text, a title edit and two stale queries. The release
run has zero differences. The Python suite exercised the real shared
library without a PATH and passed 58 tests. The Rust session suite
passed 30 protocol tests and the public TypeScript adapter passed seven
in each host mode.

### Package check after page design queries

At `19106f040` the offline Cargo archive contains 738 files
(13.2 MiB, 6.0 MiB compressed). Repeating the [standalone package
procedure](#standalone-package-after-adding-authoring-commands) on
macOS arm64, [sdk-check.py](sdk-check.py) reports identical 6,667,882
checked bytes across workspace, checkout and archive consumers.
Their SHA-256 is
`94cd9a30e1a1f1e42b8c167b5ec29f7d76c494f9cd3ed8317c0a67786e4fe9ad`.
The native example with `PATH=""` produces one page with 48 glyphs,
one highlight, one changed region, a preview, one print warning,
21,484 PDF bytes with no writer findings and 256,097 EPUB bytes.

Formatting and workspace Clippy with warnings denied passed. The
ordinary workspace suite passed 1,067 tests. Separate engine runs
passed 883 with all features and 634 with defaults disabled.
Two tests opt out of ordinary execution. With `POSTEXT_IDML_MARKS`
set to the 433 captured operations and `POSTEXT_UCD_DIR` set to the
Unicode 18 data directory, both also passed in the workspace and
the staged SDK. The 9,365 inline comparisons passed. Relative to the
previous section publication run, 2,885 layout projections and their
warning counts were unchanged, as were 512 full and retained Arabic
records. That comparison preserves the open named-font discrepancies.

### Alphabetic baselines and rotated letters (#2572)

The [initial run](results/composed/vertical-axis-before.json) uses the
engine at `b527733b1`. The 144 cases cover 13 pinned faces, a horizontal
control, a turned page and a named frame, two sizes and pitches, leading
emphasis, fallback, code and a link. The [capture](composed/vertical-axis.mjs)
applies the display item's rotation about its own centre. The
[Rust consumer](../crates/engine/examples/vertical_axis.rs) walks the
display stack and transforms the actual first A outline origin.
Both hosts produce the same observations and PDF page rasters.
The [comparator](composed/vertical-axis.py) verifies the original bytes
excluding elapsed samples, checks line fields to 1e-8 px, and compares
origins extracted by PyMuPDF 1.27.2.3 within 0.0001 pt for 32-bit
coordinate readback. A separate 144 dpi RGB test requires exact pixels.

```sh
# Set POSTEXT_NATIVE_PATH to the 1.x native addon and cache to the
# font directory used for named-faces.json. Run at the repository root.
out=$(mktemp -d)
export POSTEXT_NATIVE_PATH POSTEXT_THREADS=1
for mode in wasm native
do
  POSTEXT_ENGINE="$mode" node rust/migration/composed/vertical-axis.mjs \
    "$cache" --measure --pdf "$out/$mode-pdf" > "$out/$mode"
done
(cd rust && cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf --example vertical_axis)
mkdir "$out/rust-pdf"
PATH="" rust/target/release/examples/vertical_axis "$cache" --measure \
  --pdf "$out/rust-pdf" < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/vertical-axis.py \
  "$out/wasm" "$out/native" "$out/rust" "$out/summary.json" \
  --pdf "$out/wasm-pdf" "$out/native-pdf" "$out/rust-pdf"
```

Initially, text and source matched in 144, bounds in 140, baselines
in 96 and A origins in 44. PDF confirmed 24 upright A glyphs among the
96 sideways samples. Only 35 full-page rasters matched. Both 1.x
hosts emit a zero glyph for 中 in 12 EB Garamond cases. Rust uses a
covering face throughout. That changes the measured ideograph width
and following A origin on four horizontal sheets.

The [corrected run](results/composed/vertical-axis-after.json) checks
the same input and host bytes. Add `--require` to the last command to
enforce the 140 agreements and the four specific horizontal fallback
differences. All 144 lines now agree on the baseline, turn, text and
source. A leading label keeps its own em while using the paragraph's
axis. The earlier paragraph test assumed a quarter turn about the
horizontal 80% line baseline. That gives 3.2 px for a 16 px pitch
regardless of font size. The original host commands and PDF give
3.44 px at 12 px with EB Garamond. The test now independently rotates
the shaping offset about the measured family axis, retaining its
glyph, source and advance checks.

In the 132-face [named run](#coverage-past-four-families-2483),
`vertical` and the Japanese children's textbook now agree on every
projected field. All 481 previously recovered glyphs remain. Of 2,885
captured layouts only these two change. The small frame has two
corrected line offsets. The book has 17 and also moves 12 markers
by 0.025 px. The latter positions are native observations outside the
named host projection. No warning changes. This leaves 49/61 complete
named matches and 305 reported differences on 12 documents. The
same-face control remains at 61/61. All 9,365 inline checks and the
512 Arabic records are unchanged.

veraPDF passes UA-1 for 144/144 native PDFs. The maximum difference
between a native PDF A origin and its own display command is below
0.000006 pt. Of 144 pages, 123 now match the full 144 dpi RGB raster.
The 12 .notdef controls remain different. Nine horizontal code panels
have the same raster as the original native run at 72, 144 and 288 dpi.
Against 1.x they differ in 0, 1,076 and 2,099 channel samples with a
maximum delta of 2/255, along the panel edge. All nine remain visible
in the comparison. A passing placement check does not assert pixel
identity.

### The position of CJK dash rules (#2573)

The [initial run](results/composed/dash-rules-before.json) uses the
engine at `80b3a9792`. The [witnesses](composed/dash-rules.mjs)
include U+2014 and U+2015, rules of one to eight strokes, tracking,
links, heavy text and named frames. The first 320 cases vary region
and face. Another 96 separate language, region and script. The font
directory is the named-face cache plus the regular Noto Sans KR file
at `noto-sans-kr/400-normal.ttf`. The generator verifies the original
font bytes before composing. The [comparator](composed/dash-rules.py)
pins the original host data excluding elapsed samples and checks each
source interval. It compares all 1,360 printed glyphs, turns, positions
and complete page rasters. The PDF limits are the same as for #2572.

```sh
# Set cache and POSTEXT_NATIVE_PATH as in the preceding section.
out=$(mktemp -d)
export POSTEXT_NATIVE_PATH POSTEXT_THREADS=1
for mode in wasm native
do
  POSTEXT_ENGINE="$mode" node rust/migration/composed/vertical-axis.mjs \
    "$cache" --dashes --measure --pdf "$out/$mode-pdf" > "$out/$mode"
done
(cd rust && cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf --example vertical_axis)
mkdir "$out/rust-pdf"
PATH="" rust/target/release/examples/vertical_axis "$cache" --dashes \
  --measure --pdf "$out/rust-pdf" < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/dash-rules.py \
  "$out/wasm" "$out/native" "$out/rust" "$out/summary.json" \
  --pdf "$out/wasm-pdf" "$out/native-pdf" "$out/rust-pdf"
```

Both 1.x engines agree. The original Rust run matches 330/416
lines and 75/416 RGB rasters. The native display list agrees with
its own PDF for all 1,360 mark origins. Only 150 positions and
773 directions agree with 1.x. There are 528 origins outside the
trim. In `h-2-mainland-em-16-two`, Noto Serif JP's first dash at
12 pt prints at y = −20.71 pt. The reference baseline is 30.8 pt
with a −1.35 pt shift. The reference position is 29.45 pt.
All Rust samples have actual glyphs. Both old hosts emit glyph zero
for 中 in 64 EB Garamond samples.

Run the same comparison with `--require` to enforce the corrected
[positions](results/composed/dash-rules-after.json). Native Rust
matches the full text, UTF-16 ranges and baselines on 416/416 pages
and the entire line projection on 384/416. All 1,360 strokes turn as
the hosts intend, lie on the sheet and match the native display list.
1,248 origins coincide with 1.x within 0.0001 pt. The other 112
follow an uncovered 中 on the 32 horizontal EB Garamond pages.
Both old hosts emit glyph zero there. Using an actual covering face
adds 12 or 17.5 pt per ideograph. The 32 vertical pages reserve an
em even with the missing host glyph. Preserve native coverage and
keep the comparison red for the affected fields.

Noto Serif JP now prints the first stroke of `h-2-mainland-em-16-two`
at y = 29.45 pt. The layout resolves proportional versus em rules
from the paragraph language and text and keeps that decision through
painting. The family measurement follows the 100 px sampling order
of `measureCentralBaseline`. A public face's design-unit metric
continues to describe the actual outline. Both PDFs and Rust account
for nine extra source units on real ligatures. MuPDF reports their
Unicode continuations at the same origin with glyph index −1.
A proportional pair splits only if its separate widths recover the
measured advance. The per-stroke tests cover navigation, retained
previews and selection in three writing modes, including the
transition from one to two to three strokes and back.

318/416 entire RGB pages match at 144 dpi. The 64 missing-glyph
pages and [34 differences in upright characters](https://github.com/drnachio/postext/issues/2574)
remain visible. veraPDF passes all 416 Rust files under PDF/UA-1.
The preceding 144 vertical baseline controls still have 140
matching line projections and 123 identical rasters. All 2,885
wider layout projections keep their previous values, including the
remaining 12 named-family differences. All 9,365 division and
placement controls pass. The 512 full and retained Arabic line
captures are unchanged. These results cover ordinary flow and named
text frames. Test separate title, balloon and running-element paths
before extending the claim to them.

### Upright text in vertical cells (#2574)

The [input matrix](composed/upright.mjs) exercises Klee One, Noto
Serif JP, Noto Serif SC and Zen Maru Gothic with the same registered
faces as #2573. Include horizontal Japanese controls, vertical
Japanese, mainland and Taiwan settings, kana, phonetic marks,
punctuation, explicit orientation, short numbers, text inside
brackets, tracking, rubies, links, non-BMP and decomposed characters.
The [comparator](composed/upright.py) checks the source text behind
each painted base, including UTF-16 boundaries. It flattens the
TrueType contours of the actual embedded glyphs and compares points,
contour ends and on-curve flags independently of CID assignment.
The printed glyph comparison follows paint order, skipping extra
Unicode values of a single glyph. Record a different glyph count
separately. Also compare text trace values, positions within 0.0001 pt,
turns, placement against the native display list and RGB page hashes
at 72, 144 and 288 dpi. MuPDF 1.27.2.3 and fontTools 4.63.0 read the
PDF files for this run.

```sh
# Use cache and POSTEXT_NATIVE_PATH from the preceding controls.
out=$(mktemp -d)
export POSTEXT_NATIVE_PATH POSTEXT_THREADS=1
for mode in wasm native
do
  POSTEXT_ENGINE="$mode" node rust/migration/composed/vertical-axis.mjs \
    "$cache" --upright --measure --pdf "$out/$mode-pdf" > "$out/$mode"
done
(cd rust && cargo build --offline --locked --release -p postext-engine \
  --no-default-features --features pdf --example vertical_axis)
mkdir "$out/rust-pdf"
PATH="" rust/target/release/examples/vertical_axis "$cache" --upright \
  --measure --pdf "$out/rust-pdf" < "$out/wasm" > "$out/rust"
python3 -B rust/migration/composed/upright.py \
  "$out/wasm" "$out/native" "$out/rust" "$out/summary.json" \
  --pdf "$out/wasm-pdf" "$out/native-pdf" "$out/rust-pdf"
```

At `641788eb0` [all 376 line projections](results/composed/upright-before.json)
match both 1.x engines. No font misses a glyph. Yet at 72 / 144 / 288 dpi
only 179 / 211 / 179 pages match. 3,775 of 3,794 native glyphs print
at their recorded origin with their recorded rotation. The 19
discrepancies occur on 18 pages. The error is 0.006 pt on a 12 pt
glyph with an odd width. Six pages have different glyph counts on
decomposed text. Among the 3,750 glyphs on equal-length pages, 3,170
origins, 3,676 turns and 3,404 outlines agree. The previous dash
packet gave two examples. Klee One's 中 has the same 76 points but
moves 0.42 pt at 17.5 pt. Noto Serif JP's の has 68 points in the
native vertical shape instead of the original 66 even at exactly
the same position.

With only the PDF metric correction in ADR 205, the
[second capture](results/composed/upright-w2.json) keeps all 376
projections and all native source intervals and glyph placements
unchanged. Only the 18 PDF byte streams previously affected change.
The files grow by 432 bytes in total, to 2,311,326 bytes. All 3,794
printed positions and turns agree with the display list. Enforce
this property by adding `--require-display` to the comparison. Odd
widths use an explicit horizontal component for the CID's vertical
origin. Horizontal text and even widths keep their old encodings.
The embedded-font tests exercise both the original and compact CID
assignments. All 376 files pass veraPDF under PDF/UA-1. The 1.x
raster counts are unchanged. Differences in the composition itself
remain independent of this representation change.

The [companion packet](results/composed/upright-companions-before.json)
preserves an additional 304 pages at `bfcbf2ef6`. Repeat the previous
commands in a new directory with `--companions` on the Node generator
and Python comparison. Use the same `--upright` Rust binary and cache.
The cases pair precomposed characters with decomposed sequences,
narrow marks with fullwidth pairs, isolated numbers with embedded
digits, and automatic orientation with explicit choices. All 304
line projections and 2,845 printed placements against the native
display list pass. Full rasters match on 94 / 118 / 94 pages at
72 / 144 / 288 dpi. In 24 pages the original host uses one glyph
per scalar of a decomposed cluster. In 24 Japanese vertical pages
the original host draws fullwidth exclamation and question mark
pairs with their narrow counterparts. The older Rust code scales
the fullwidth outlines. Preserve the authored characters in the
VDT and in accessible text regardless of the drawn marks.

### Original upright forms, combined numbers and vertical alternates (#2574)

Repeat both packets above with `--require` on `upright.py`. The
[376 primary pages](results/composed/upright-after.json) and
[304 additional pages](results/composed/upright-companions-after.json)
keep their original line text, ranges, boxes, alphabetic baseline and
physical anchor. The compositor shapes an upright cell horizontally,
centres the cluster on the paragraph family's axis and advances once.
A real vertical form must differ from the ordinary glyph and the
fullwidth form. Small kana and punctuation follow their regional
fallback. A combined number or a Japanese pair occupies one cell.
The fullwidth punctuation draws with narrow outlines when present.
Consecutive upright cells from the same measured segment can share
a paint run after shaping. A link, substitution of face, change of
style, turn, scale or different direction still separates the runs.

| Observation | Before | After |
| --- | ---: | ---: |
| Identical RGB pages at 72 dpi | 273 | 650 |
| Identical RGB pages at 144 dpi | 329 | 650 |
| Identical RGB pages at 288 dpi | 273 | 650 |
| Equal outlines on pages with equal glyph counts | 5,839 / 6,419 | 6,419 / 6,419 |
| Equal rotations on those pages | 6,285 / 6,419 | 6,419 / 6,419 |
| Matching physical origins on those pages | 5,407 / 6,419 | 6,401 / 6,419 |

The comparison uses the pre-composition engine with the PDF metric
fix for the second packet. All 6,639 native glyphs print at their
display-list positions. No native or original host glyph is missing.
veraPDF passes all 680 native files under PDF/UA-1. Three distinctions
remain explicit.

- On 30 pages with decomposed e and acute or ka and dakuten, 1.x
  paints two glyphs. Rustybuzz composes the cluster into one.
  The comparator rejects a lost source unit and checks both original
  characters in the text trace. All 24 pairs of equivalent spellings
  in the second packet match each other in native glyph IDs, origins,
  scale, turn, advances and at each of the three raster densities.
- On 18 other pages, the extracted host origin of z, é or i is half a
  thousandth of an em to the right of the native one. The verifier
  checks this signed difference for an odd CID width and requires
  matching rasters at all three scales. See the explicit `W2` check.
- On 31 pages with quotes or combined punctuation, the original
  host's glyph trace gives the replacement characters. Rust preserves
  the authored characters in its Unicode mapping. Both print the same
  contours. The assertion checks the spelling against the input,
  independently of the host trace.

These are observed differences. None has an automatic parity waiver.
The [dash controls](results/composed/dash-rules-upright.json) now match
352 entire RGB pages at 144 dpi, resolving the 34 upright differences.
The other 64 pages still have the missing host ideograph described
in #2573. The 144 controls from #2572 keep the previous results.

For the annotated Japanese book, run `reading-proof.py --require --require-host` with the current 1.x captures. The [new proof](results/reading-book-upright.json)
checks 46 contours per page against both the original face and
the host. Only the brackets and stops in this book request vertical
alternates. All three raster densities now agree exactly, in both
directions and both PDF profiles, including all 27 historical
differences in kana and the four 0.018 pt shifts. The six
base and reading associations, the link, pronunciation, language and extraction
checks pass. All eight veraPDF checks pass across PDF/UA-1, PDF/A-2u,
PDF/UA-2 and PDF/A-4. Use `--require-vmtx` with the historical files
to reproduce the earlier top-to-bottom shaping proof. This produces
the unchanged [historical report](results/reading-book.json) byte for
byte.

The 2,885 wider page projections retain their layout, diagnostics,
coverage and source fields. Only two run counts in the named Japanese
children's textbook change, from 960 to 933 and 46 to 44. Rejoining
the positioned glyphs avoids 344 additional runs across the Japanese
and Chinese books compared with the first split implementation.
All 9,365 division and placement comparisons pass and 512 Arabic
full or retained paragraph captures are unchanged.

The [cross-runtime checks](composed/session-readings.mjs) now include
the true glyph IDs of 本の！？本12本 in the repository face. The tests
preview and commit a swap of the two marks in both column directions.
Each of the eight UTF-16 intervals survives. The two upright groups
each occupy one cell. The remaining bytes match the edited source.
Across all 1,532 sessions the Node addon, standalone WASM, Python
shared library, Chromium and Web Worker match on 14,009 responses
and 3,645,154 binary bytes per host. The 58 Python checks pass.
This exercises the retained-session ABI. The original host comparisons
above use the separate 1.x document builders.

### Package check after upright composition

The b5dafbe9d archive includes 740 files, 13.3 MiB and 6.0 MiB
compressed. The offline workspace, checkout SDK and extracted Cargo
archive return the same 6,669,586 checked bytes. SHA-256 is
`c2be905945d4ba54b5089023d2bdf03337966e3acff710e1f4b3e28fa3e6e0e2`.
The native example with an empty executable search path reports one
page, 48 glyphs, one highlight, one changed region and the existing
small process text finding. It returns 21,484 bytes of PDF and
256,097 bytes of EPUB in memory.

### Positioned predictions and committed lines (#2575)

Repeat the [session replay](session-diff.mjs) including `--browser`
and `--idml-import`. The [prediction checks](composed/session-previews.mjs)
open 13 original sources and 13 independently edited copies. Every
edited page agrees with the fresh page including its fragments,
decoration, metrics and glyphs after checking the revision counters
separately. The metrics-only prediction retains its previous digest
for every case. The inline interactive field still requires a document
pass. Both requests return null on that control.

On the other twelve, check all predicted runs and glyphs, including
the hanging quote and initial, against the committed lines. Translate
the local bounds and the six matrix components of each code box or
equation. Require equality within 1e-8 px for the translation. A
four-part code example exercises the distinct visual run intervals
and byte ranges after line breaking. Ruby and tab projections retain
their local values and gain committed source positions. Both vertical
directions expose the 13.68 px baseline offset and the two combined
groups at glyph intervals [2, 4) and [5, 7). The first group keeps a
unit scale. Tests reject a partial UTF-8 character, an invalid detail
flag and a stale revision. Re-reading the source and page before
commit shows no change.

The session run checks 1,558 sessions, 14,236 responses and 3,647,042
binary bytes per environment. WASM, Python, Chromium and the browser
worker agree with the native Node module. The Rust session tests
pass with all features (32) and with defaults disabled (29). Both
TypeScript runs pass eight tests. The Python package passes 60 tests,
including direct vertical predictions with subprocess creation blocked.
See the [session coordinates](../crates/session/README.md#preview-positioned-glyphs)
and [timing packet](results/composed/preview-after.json).

### Predicting inline fields and links (#2576)

Use the [four-size protocol](BENCHMARKS.md#isolated-fields-colours-and-link-targets-before-2576)
with the committed 1.x captures. The two original engines agree on
all 39,600 rows in both revisions at 100, 500, 1,000 and 5,000 pages.
Check page index, text, chapter UTF-16 range and all box components
and baseline at 0.01 px. The field checks include name, format,
visible label, width, ascent, descent, padding, stroke width and
corner radius. The swatch checks include RGBA, side and stroke. Treat
a missing opaque alpha suffix as 255. Include the authored hyperlink
in the projected line. The [original session](results/composed/inline-projection-before.json)
omits the 13,200 destinations. The [new session](results/composed/inline-projection-after.json)
matches all 39,600 rows and their hashes. The timing check verifies
the entire earlier detailed line after separately asserting and
removing only the newly added `href` on linked runs.

The [native regressions](../crates/engine/tests/edits/inline.rs)
exercise both directions, repeated named fields, a changed target
with identical drawn letters, cancellation, stale revisions, a label
requiring more pages and a deterministic series of edits and
reversals at Unicode scalar boundaries. Source positions on a later
retained page track the changing lengths in bytes and code units.
Ambiguous brackets, nested links, reference definitions and table
delimiters still need a chapter parse. A link crossing a receiving
frame now admits a prediction in `receiver-end-rich`. It reports
`preservesFlow: false`. Check its fresh two-fragment result,
activation area, hit target, source range and diagnostics. The hard
break case still declines prediction. The underlying examples and
measured results from #2499 are unchanged.

Run `session-diff.mjs` with the browser and IDML options. Its 1,564
sessions and 14,314 replies include 3,943,938 binary bytes per host.
Both Node engines, Python, Chromium and the browser worker agree.
The [new requests](composed/session-previews.mjs) compare complete
outputs for an inline price, colour and URL. Each changed snapshot
is checked against a publication pass replacing a heading with all
the new source. This gives both documents revision 1. Revision 0
has a different XMP instance identifier and consequently a different
trailer identifier. All twelve results match byte for byte with the
same revision across fixed and reflowable HTML, EPUB and PDF.
Inspect visible prices, the PDF field name, the new link, the absence
of the previous link and the fixed swatch colour independently.

A shared error can survive comparison to a fresh native edition.
The adaptive HTML sample still prints U+2064 in place of its colour
sample in this capture. See #2577 for the separate 1.x comparison.

### Package check after inline predictions

The offline consumer comparison following 7e274c319 caught a broken
`GlyphRun::hyperlink` doc link when Cargo embeds the engine under
`postext::engine`. The module-relative link resolves in both builds
with rustdoc warnings denied. The 741-file archive is 13.3 MiB and
6.0 MiB compressed. The workspace, checkout SDK and extracted package
agree on 6,669,586 bytes with SHA-256
`c2be905945d4ba54b5089023d2bdf03337966e3acff710e1f4b3e28fa3e6e0e2`.
All six packaged doctests pass. The native example with `PATH=""`
returns a preview, one page, 48 glyphs, one highlight, one changed
region, one small process text finding and 21,484 PDF and 256,097
EPUB bytes.

### Reading controls after parsing (#2577)

In the [keys and answers source](inline-reader.json) both 1.x paths
parse `:chip[]{style="field" field="second"}` as literal text. The
first Rust capture created a third PDF widget and an extra box. The
corrected line has the literal spelling. The two remaining PDF fields
are `row.price` and `answer`. This changes the first page drawing and
some following lines. Both passes have three pages. The enclosing
Markdown links are absent from both original EPUBs. Preserve them on
the typed Rust spans and runs and in reading order. An unrelated
`href` object attribute cannot create a link. The initial corrected
PDF still has no annotations for the atomic runs. Follow #2578.

Run the same [publication benchmark](BENCHMARKS.md#reading-editions-with-typed-inline-objects-2577-and-2578)
at this parsing change before comparing writer bytes. The following
SHA-256 digests separate the layout change from the export work.

| Output | SHA-256 after parsing |
| --- | --- |
| First PNG | `681d367529b99ca0f322cde58a692fb2727713dc73bc3ceb263dd60f9d4b450d` |
| Fixed HTML | `1a5aac774def969806a91bdc645fffde2e049f6eb5c0e21dcbb1ea7209a32984` |
| Fixed EPUB | `6ef607eeae62c2eef30dd174c1a595355a37ad287e3274b32996851335064edf` |
| UA-1 PDF | `3203a7fcb9289452ad533553d7b9dba2a30af203b14eaa7bb33d4a189999edb2` |
| UA-2 PDF | `3536dca15a383b914be6217a323c7ec85b0b5245f933bad3abe9db54deb6ea63` |

### Reflowable labels and colour keys (#2577)

After the [three engine capture](BENCHMARKS.md#retained-colour-keys-and-labels-after-the-writer-change)
run the following checks on the actual bytes. Both EPUBs validate
with EPUBCheck 5.4.0. Validate the session exports independently of
the fresh versus retained assertions.

```sh
python3 -B rust/migration/composed/reader-objects-check.py \
  "$out/wasm" "$out/native" "$out/rust" "$out/sessions"
epubcheck "$out/rust/ua1-flow.epub"
epubcheck "$out/rust/ua1-fixed.epub"
```

All twelve HTML or XHTML readings pass. The original source has 12
swatches and 24 labels per edition. Across 144 swatches and 288
labels compare colour names, alpha, palette references, relative
measurements, explicit and missing borders, corners, trailing gaps,
style fallback, empty fields, Arabic text, escaped characters, marks
and wrapping. Check all original declarations in the matching eight
base and named rules. The two original kernels agree. The current
Rust and session bytes agree for the source. WASM and the Node
addon also agree after each of four successive edits to the price,
colour, empty field and Arabic name. Each result matches a new
session with the same manuscript.

The original reading output drops two enclosing links and the field
names. Native readings preserve 24 active links and 24 named fields
across the twelve editions. No event handler or script is emitted.
Direction uses `dir="auto"` on the label. An earlier CSS rule using
`unicode-bidi` failed EPUBCheck CSS-001. A zero-radius style resets
the inherited box radius. Ambiguous CSS identifiers are disambiguated
in source order, including a literal `_2f` adjacent to a slash.
The [unit controls](../crates/engine/tests/reader/objects.rs) check
untrusted values and embedding permission for a face used exclusively
inside a label. All fixed outputs match the [post-parse bytes](#reading-controls-after-parsing-2577)
before the dedicated #2578 changes.

In the complete [session comparison](session-diff.mjs) each host
matches the native addon on 1,564 sessions, 14,314 replies and
3,947,792 binary bytes. The field and colour checks now inspect the
actual adaptive HTML as well as equality with a second build.

### Fixed objects before projection (#2578)

Use the [17f7a7787 measurement](results/composed/inline-reader-after.json)
and the [same source](inline-reader.json) after the correction to
literal brackets. The [fixed verifier](composed/fixed-objects-check.py)
fails on an SVG placeholder. Fixed HTML and the EPUB each expose
24 swatch and 24 label markers across the three pages including
the SVG art. The original 1.149.1 editions contain neither. An
unfilled named field has no accessible name in that original
overlay. The two corrected PDF forms are present in Rust, but
both URIs are absent from page annotations and the colour squares
are artifacts. EPUBCheck 5.4.0 reports no errors or warnings and
veraPDF passes UA-1, 2u, UA-2 and 4 even in this state.

### Fixed names and activation areas (#2578)

Run the [object and link verifier](composed/fixed-objects-check.py)
on the [same edition](#fixed-objects-before-projection-2578).
Each fixed reader spreads 27 named SVG lines over three pages.
HTML and EPUB each expose 24 readable labels, twelve swatches,
two fields (`row.price` and `answer`) and two URI links. No typed
marker reaches a name or the selectable copy. The line geometry
and vector artwork match 17f7a7787 after excluding the updated SVG
names. The first page PNG is byte-identical. In both fixed editions
the link rectangles agree with both PDF variants to within
0.00005 pt on every edge.

Both PDFs have twelve tagged figures with colour alternatives,
bounding boxes, two annotated targets and two form fields. Clicking
a field activates the field even if the source also contains an
outer link. An unsafe URI cannot acquire a PDF action through a box.
All 18 full-page raster comparisons with 17f7a7787 are identical
at 72, 144 and 288 dpi. veraPDF passes PDF/UA-1, PDF/A-2u, PDF/UA-2
and PDF/A-4. EPUBCheck 5.4.0 accepts both EPUBs.

The structure tree contains the authored labels `بغداد` and `مصر 21`
as whole logical `ActualText` values. The test reads those entries
directly. Plain text extraction remains reader-dependent. For
example, PyMuPDF returns `دادغب` and `21 رصم` in paint order.
Poppler's layout mode also emits directional controls. Moving the
replacement to a single marked-content sequence did not recover
both strings in both readers. Removing per-run mappings broke a
ligature. Keep these extraction checks separate from tagged reading.

The [binding comparison](results/composed/inline-reader-fixed.json)
uses the same title for the snapshot and the edition. Six outputs
match directly between Rust, WebAssembly and Node. Each binding also
compares 26 retained publications with fresh opens. Edits change a
number, colour, blank field and Arabic word. A combined equation,
label and swatch regression checks that actual TeX survives both
inline and display projection. A typed replacement leaves the
source, glyph and UTF-16 indices untouched. An authored scalar
without such a run stays in the text.

### Code in a neighbouring script or case before correction (#2579)

The [254 controls](composed/code-neighbours.mjs) give the same
904 lines, source intervals, ink measurements and 279 code box and
face records in both 1.149.1 hosts. The digest covers every byte
except the timing arrays. Of these, [146 documents](results/composed/code-neighbours-before.json)
match a0442b118 using only declared faces. The remaining 108 include
46 short-quotation cases, 16 cell layouts, 36 involving uppercase
or small caps and ten containing a zero-width space or soft hyphen.
Four of the ten cannot be composed at all.

The Japanese fixture lacks U+002E. When unrestricted substitution
is enabled Rust finds a period from another face, changing its
advance by 9.24 pt at 12 pt. Only 28 entire documents then match.
Do not disable fallback in the application to make that measurement
green. The declared-face control deliberately preserves these 162
missing-glyph diagnostics to isolate changes in paragraph layout.

### Invisible words, quotations and case (#2579)

A formatted literal keeps authored U+00AD and U+200B during shaping.
Ordinary discretionaries outside it keep their original behaviour.
The source stays editable through the control. The 1.x spelling
removes U+00AD, including from the end of the source interval when
the unprinted control is last. The new tests assert both values.

Use [the placement companion](composed/code-neighbours.mjs) to
repeat 172 cases including ten actual prediction inputs before
and after edits. Both 1.149.1 hosts agree on 484 positioned lines
and 132 physical code boxes. The [older native build](results/composed/code-cells-before.json)
matched 62 documents. It rejected `iı PATH` in small capitals
with an invalid position. UTF-16 case conversion preserves the
unit count but changes the number of bytes. The new literal keeps
its logical substring and maps each shaped run back to those bytes.
The 254-document set now matches 238 entire documents before any
changes to cell spacing.

One #2575 prediction was internally consistent and wrong. It put
a 217.81885 px command across the narrow column. On both JS hosts
the command wraps into seven boxes. After editing `Café` to `cacao`
the first column contains `Write`, `echo`, `cacao`, `and` and
`watch`. The next contains `all`, `the`, `news` and `here.`.
Keeping the code break opportunities in the Unicode fallback fixes
this overflow. Check the original and revised hashes separately.
The 275 px control still uses four boxes.

### Word and label edges in cell composition (#2579)

[ADR 211](DECISIONS.md#211--resolve-spacing-on-both-sides-of-an-inline-label)
separates the break class from the two edges used for Han–Latin
spacing. The sparse labels leave the existing host ABI intact.
The independent JS composers use the original chip rules. The
native solver now sees the individual framed words. Placement joins
the survivors on each line. A typed space inherits the preceding
font and the width assigned by that solver. At 12 pt in the mixed
Japanese control the inner advance is 7.4 pt, including the 4.4 pt
released by the two hidden edges. With a bare hyphen those edges
disappear. If the solver actually inserts a gap at the change of
script it contributes to the box width and has no glyph or source
unit. The vertical controls check the advances before rotating the
complete box.

| Input | Cases | Lines | Code boxes | Complete before | Complete now |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Neighbours, case and controls](results/composed/code-neighbours-after.json) | 254 | 904 | 279 | 146 | 254 |
| [Object placement and previews](results/composed/code-cells-after.json) | 172 | 484 | 132 | 62 | 172 |
| [Space and hyphen placement](results/composed/code-joins-after.json) | 264 | 1,002 | 414 | 12 | 264 |
| [Same examples, source and face runs](results/composed/code-runs-after.json) | 264 | 1,002 | 414 | 6 | 264 |
| Changes of script, placement | 484 | 1,834 | 788 | 38 | 484 |
| Same changes, source and face runs | 484 | 1,834 | 788 | 38 | 484 |

The first four baselines are from a0442b118. The last two use
32f30c6c1 with the literal fix already in place. The script controls
are additional probes of the same solver. An intermediate build
matched 430 of 484 in each projection. All 54 remaining cases had
dropped the synthetic gap in examples such as `echo-本`. No change
of line text, source or measured face run was needed for those.

For the third and fourth rows see [the original captures](BENCHMARKS.md#interior-code-spaces-and-hyphens-in-cjk-2579).
One source error belongs to the 1.x scanner. After a wrap just
before the opening backtick in `` 先生の本に` echo `と私の名。 ``,
the scanner consumed the first space twice. At 31 pt the standalone
example occupied [7,14) in its old source projection instead of
[6,13). The latter includes the painted space and stops just before
the following kana. Both producers now count it once. For
`--cell-runs` add `--corrected-code-space` to the comparator.
It checks each literal slice and its contiguity, reverses only those
12 cases in memory, then requires the original SHA-256. Changing
any one of the twelve starts back by one failed the check.
The historical files remain unchanged.

Add `--script-joins` to the JS and Python commands in either mode
for the last two rows. Omit timing and the range correction for
that series. The [CI runner](composed/verify-inline.py) requires all
six rows in addition to the 9,365 existing checks. On Node 22.23.4
both rebuilt kernels and the empty-PATH Rust executable pass all
11,287 comparisons. This counts projections, including two views of
some inputs. Chrome, a Web Worker, standalone WASM and Python agree
with the Node session on 1,570 sessions, 14,371 replies and 3,950,338
binary bytes each. The two retained JS sessions also check 38
predictions, including the corrected seven-box wrap.

**Scope.** The short Japanese fixture has deliberately incomplete
coverage. Using [all registered faces](results/composed/code-neighbours-registered.json)
matches 90 of 254 complete cases, up from 28. In 162 Japanese inputs
a different period changes the measured advance. In two other cases
the zero-advance U+2060 is supplied by EB Garamond instead of Open
Sans. The declared-face comparison retains 162 missing-glyph
findings. The sample configuration also carries `bodyText.snapToGrid`,
reported as an unknown key. The placement columns above test ragged
warnings separately from the native diagnostics in each report.

The 2,885 publication projections preserve layout and diagnostics.
The two copies of `postext-guide.postext` chapter 10 move a single
space from face ordinal 50 to 54, with both run and glyph counters
changing by one. The 61 same-face checks still pass and 49 of 61
named-family results still match. That was the last run of these 61
documents by geometry, on 22 December. The rules of the layout have changed
since (ADR 391, 392 and 452 to 460). 59 of them, all but the two copies
of the guide, were [compared as pictures](#printed-pages-of-composed-pages-2474)
on 27 December. All 512 full and retained Arabic
line checks are byte-identical to their prior captures.

## Editing ordinary paragraphs across columns and pages (#2580)

[ADR 213](DECISIONS.md#213--rejoin-body-text-at-a-verified-paragraph-boundary)
defines the entry and exit conditions. Run the
[direct tests](../crates/engine/tests/edits/rejoin.rs) with
`cargo test --locked --offline -p postext-engine --no-default-features --test edits rejoin`
from `rust/`. The four writing and direction configurations, three
frame configurations, 13 source positions and two edit directions
give 312 revisions. Full physical pages, original Markdown blocks,
absolute source ranges, the location of every fragment, anchors
and diagnostics must equal a clean composition after every edit.
Both vertical directions use the same Latin face. This exercises
the placement axes. It adds no coverage for CJK glyph selection.

Additional controls verify the changed split of the edited
paragraph itself, a move back to the previous sheet, a changed
column, page numbers, a later heading, a moved destination and
the reference that prints its new page number. Old page objects
must remain shared outside the exact damage list. Interruptions
at each provisional page or at completion preserve the previous
revision. No speculative page may be emitted from a failed attempt.
The tests for note reservations, floating artwork, paragraph
loosening, contents, a page reference and a changed page count
continue to require a publication pass.

The [host comparison](BENCHMARKS.md#height-changes-in-ordinary-flow-before-2580)
uses the same 1.x input on both kernels. It checks projected lines,
UTF-16 spans, geometry and baselines. Only the Rust comparisons
use the entire native page and direct block locations. No interchange
hash can establish that an unchanged page shares its storage.

## Float anchors and a second band (#2581)

A [reserved figure](DECISIONS.md#214--preserve-the-text-anchor-when-reserving-a-figure-slot)
can occupy the head of the next page without pushing its source
anchor onto that page. Run `cargo test --locked --offline -p postext-engine --no-default-features --test edits figures::`
from `rust/`. The [direct checks](../crates/engine/tests/edits/figures.rs)
assert physical coordinates, order, the VDT destination and the
absence of overlaps in a fresh document. Each edit also checks a
clean build. Cancelling when the figure page is delivered keeps
the previous revision and the subsequent retry usable.

In the [132-state comparison](BENCHMARKS.md#reserving-figure-space-after-the-anchor-2581)
all 42 previous reservation failures now converge. The paired
case needs the first and second columns of the same sheet or two
sheets for a single column. A note consumes space before the
illustration. Its own text is checked directly in Rust. Heading
and explicit page breaks have separate controls. The 2,885
earlier publication projections and diagnostics remain unchanged.
The 12 resource label differences are tracked in #2582. The
reservation ceiling still applies to new cases including complex
notes and page-wide groups.

## Named resource destinations in the VDT and publications (#2582)

[ADR 215](DECISIONS.md#215--separate-a-resource-label-from-its-placed-destination)
and the [measurements](BENCHMARKS.md#named-fragment-lookup-and-label-feedback-2582)
cover 96 initial documents and their edited versions. Rust, both
1.x builders and both session backends agree on 192/192 paragraph
projections, figure sets and page counts. There are 192 verified
destinations, up from 72 using a block's first location. The 48
anchor and heading states retain their previous Rust results.
The [new lookup](../crates/engine/README.md#following-a-reference)
returns the same placement for a bare name and an unambiguous
typed alias. A declared resource owns the first declared placement,
including when a reference allocates its number first. A known
resource with no placement has no physical address. Inline anchors
use their owning block's start.

Use [the baseline session recipe](BENCHMARKS.md#resource-labels-and-destinations-before-2582)
on the new files, replacing `--before` with `--placed` on
`resource-sessions.mjs` and adding `--require` to `resource-exports.py`.
Run both commands a second time with `--described` and new output
paths. Compare every binary pair, reopen the files and match the
independently observed labels and link targets against the saved
1.x projections.

- [Original controls after the fix](results/composed/resource-exports-after.json)
  cover 90 outputs per session host. HTML and EPUB point at the
  actual object or text paragraph. In PDF the implicit citation
  and picture share a block on one page. The annotation covers
  “Fig. 1” and jumps to (16, 64) pt, the picture's top left.
  The prefixed reference now changes physical page from 1 to 0.
  IDML links join each source in a story to its document-wide
  destination and page. Opening the files in InDesign is a separate
  check.
- Both editable DOCX variants use a single bookmark per destination.
  The only `PAGEREF` in the nine examples belongs to the text
  anchor. An independent Word reader test reopens two references
  to a single image and two named spans in a paragraph with zero
  applied edits. The inline anchor loses its `docxLink` warning.
  The numbering directive still raises `docxSource`. All other
  diagnostic lists are unchanged in the original controls.
- JATS and BITS point to `ship` with the requested resource label.
  BRF and PEF now retain the prefixed reference. The source-based
  Braille reader uses the anchor's text where the final printed
  page is unavailable.
- The eight original figures lack alternative text. Each triggers
  `pdfMissingAlt`, and each original PDF with a figure fails
  veraPDF UA-1. The text-only case passes. The prefix control
  reports ISO 14289-1 clause 7.3 test 1. Keep this failure visible.
- [Described pictures](results/composed/resource-described.json)
  supply a blue sailboat and a Spanish description in the same slot.
  The 99 outputs per host include nine PDF 1.7 and nine PDF 2.0
  files. Check the figure alternatives via their structure elements
  and the link text and coordinates in both versions. All 36 profile
  checks pass. EPUBCheck reports zero errors and warnings on nine
  original and nine described EPUBs. These are automated file checks.
  Human assessment of alternatives and reading order remains separate.

Run the external validators from the described output's `wasm`
directory. The second version uses the extension `.pdf2` to keep
its path distinct. Require nine passes for each profile.

~~~sh
for profile in ua1 2u
do
  verapdf --format text --flavour "$profile" ./*.pdf
done
for profile in ua2 4
do
  verapdf --nonpdfext --format text --flavour "$profile" ./*.pdf2
done
for file in ./*.epub
do
  epubcheck "$file"
done
~~~

Regression runs preserve all 2,885 publication projections and
diagnostic lists. The 11,287 inline controls and 512 retained
paragraph snapshots match their established checks. The integration
suite compares 14,371 replies from 1,570 sessions per host, including
WASM, a browser, a worker and Python against Node. Legacy target
records omit placement and unrecognized names remain null.

## Resuming a change of page count (#2583)

[ADR 216](DECISIONS.md#216--continue-a-plain-text-run-from-a-retained-page-boundary)
extends the ordinary text controls above. Run the same
`cargo test --locked --offline -p postext-engine --no-default-features --test edits rejoin`
from `rust/`, plus `cargo test --locked --offline -p postext-engine --lib sequence::tests`.
The [new cases](../crates/engine/tests/edits/rejoin/resume.rs) check
the following boundaries.

- Add and remove a sheet on 82-page books in one and two columns.
  Check the first, interior and final physical positions. Compare
  every provisional page with the committed result. Count the
  actual records passed to pagination. The unchanged page prefix
  must retain object identity.
- Change a final chapter after a Roman folio restart in a separate
  chapter. Check the last label against full layout. A running
  total in the footer instead invalidates the first page. A table
  of contents and a reserved note also exercise full placement.
- Delay a return to the same whole paragraph by 9, 12, 16, 17,
  32 and 63 pages, then reverse the edit. The cases cross and
  coincide with the current 64-item batch boundary. Compare the
  shared prefix and suffix, damage and all reverse addresses.
- Split very long paragraphs across physical pages, including the
  edited paragraph and two further large ones. Check both edit
  directions in LTR, RTL and both vertical modes, with mirrored
  margins and a baseline grid. The Latin text tests flow direction
  and cuts separately from script-specific shaping.
- Apply 16 edits at different positions before undoing them in
  reverse order. Every revision must match new composition for all
  blocks, source spans, page contents, locations, anchors and
  diagnostics. Prove that the original snapshot is still valid.
- Cancel at three physical pages and on final delivery, then retry.
  Try to grow past the page limit and follow it with a valid edit.
  No failed attempt may replace the document or any committed page.

The [size matrix](BENCHMARKS.md#growing-and-shrinking-the-end-of-a-book-after-2583)
adds complete 1.x line projections and both session adapters. Use
the native checks for object identity. Both adapters compare the
ordered damage list and the old half-open page range to remove.
A last-page edit reaching the end retains `publication`. A delayed
return to a verified successor yields `region`. These values have
no fixed timing guarantee.

At d5adaabaa the independent session replay with raster and IDML
enabled matched the native Node module on 1,570 sessions, 14,371
responses and 3,970,746 binary bytes per host. The hosts were
standalone WASM, Chromium, a Web Worker and Python. The 62 Python
checks passed. The Rust workspace passed 1,131 tests and one
documentation test. The engine passed 943 with every feature and
684 without default features. Run the separate Unicode 18 class
and captured IDML checks with their inputs to include both ignored
tests.

### Retaining headers, folios and column rules (#2584)

At b463dc836 the [edit tests](../crates/engine/tests/edits/rejoin/running.rs)
and [fixed-page tests](../crates/engine/tests/fixed_pages.rs)
exercise the dependency check in [ADR 217](DECISIONS.md#217--resume-page-local-running-matter-with-the-original-resolver).
They compare the actual pages and display output after growth and
undo, including an inherited chapter number and title, a Roman
folio, section-independent design on alternating pages, a column
rule and a new image selected by the folio. A previously unseen
side can introduce a missing character. The revision reports it
once. Cancellation or a strict font error retains the old result.
An image key can read the total even if the running text does not.
A template affected by that total defers delivery until it is known.

The [four edit cases](BENCHMARKS.md#running-matter-during-a-height-change-after-2584)
preserve the body controls from #2583. For each size and direction
of change, [the report](composed/reflow-report.py) checks the source
and line projection, the last and affected page, the printed
field digest across all sheets and the expected amount of work.
The session checks compare both retained bindings with their
pre-change captures and both independent 1.x builder routes.
[The native executable](../crates/engine/examples/flow_edits.rs)
also checks damage, removal and page sharing against fresh layouts.
This corpus covers numbers, side selection and rules. Selection by
editorial page role is measured separately in #2585.

The retained module replay across 1,570 sessions matched all
14,371 replies and 3,970,746 binary bytes in WASM, Chrome, a
worker and Python against Node. All 62 Python checks passed.
The WASM build with raster and IDML was 15,485,255 bytes with
no imports. The Rust client from the workspace, a separate
path consumer and a consumer of the extracted Cargo archive
produced the same 6,682,734 checked bytes with an empty `PATH`.

### Selecting and exposing page design roles (#2585)

At d0cae1b5e the [native classifier](../crates/engine/src/vdt/design_role.rs)
is used when assembling and inspecting each sheet. See
[the ordered slot comparison](BENCHMARKS.md#selecting-running-elements-by-page-role-after-2585)
for independent role and output checks. A physically empty leaf
can have a different padding reason from another with the same
design. An opener can start with a hidden, level-specific or
named heading. A later heading leaves the earlier body in place.

The [Rust tests](../crates/engine/tests/design_roles.rs) cover
these differences, inherited template role names, a verso slot
and original element ordinals after filtering. A skipped total
does not defer the early template offer. The offered page equals
the final page. The [edit case](../crates/engine/tests/edits/rejoin/running.rs)
gains a second side and loses it three times. Inactive headings
with missing characters cannot abort strict composition or leak
a warning. The old snapshot remains independently queryable.
Both Word writers omit unmatched elements. The editable Word test
reads the header references of five sections and their actual
stories. It checks an ordinary first paragraph followed by a
title, a later opening title, a named level, a part divider and a
non-opening heading.

The [cross-host replay](sections/session-cases.mjs) now covers
1,572 sessions, 14,384 replies and 3,970,746 binary bytes.
The new cases remove a heading and parity leaf in one edit and
select a custom template followed by a plate. WASM, Chrome,
a worker and Python matched Node. All 62 Python tests passed.
The WASM module with raster and IDML was 15,490,458 bytes.
All three Rust SDK consumers produced the same 6,682,734 checked
bytes. Packaging included 751 files. The archive was 6.0 MiB.

The 1,143 workspace checks, 955 all-feature engine checks, 694
minimal engine checks and the separate Unicode and IDML data
runs passed. The larger checks preserve all 2,885 projections
and their diagnostics, all 11,287 inline cases, 512 full and
retained Arabic paragraphs, 132 float states and 192 resource
destination states. Both retained adapters reproduced the same
99 exports from nine described examples. The earlier twelve
open named-family comparisons remain open.

Real edge placement is tracked in [#2586](https://github.com/drnachio/postext/issues/2586).
A [comic script](https://github.com/drnachio/postext/issues/2587)
also needs separate evidence. The three instances of each label
in the ordered slot test use explicit template names.

### Page-wide illustrations and physical media edges (#2586)

The native placement resolver keeps a content plate separate
from a template role. The [first comparison](BENCHMARKS.md#native-edge-placement-2586)
includes 128 content plates, 128 trim plates, 128 bleed plates,
12 neighbouring ordinary floats and 36 ineligible or disabled
pictures. The 1.x controls call the original builder in a new
process per kernel. Every change crosses the retained session
boundary, and its pages and diagnostics must equal fresh layout.
The six `move` cases change the anchor page. The 12 initial
frame-overflow warnings are gone. All 408 states converge in one
pass. A top float can wait for the next physical head while its
chapter continues. The closing barrier can still offer the foot.
The grid's extra space remains outside an inline image box.

Run from `rust/` with the original fixture files available.

~~~sh
cargo test --locked --offline -p postext-engine --no-default-features --test plates
cargo test --locked --offline -p postext-engine --features raster,pdf --test plates
cargo test --locked --offline -p postext-session --test protocol the_plate
~~~

[The integration tests](../crates/engine/tests/plates.rs) use a real
200 by 240 PNG with an asymmetric vertical crop. They check the
printed pixels per inch against 120 visible rows, compare decoded
colours in the image and the outermost tile at 72, 144 and 288 dpi
and compare every tile sample with the same full-page sample.
The SVG must keep the original alternative and embedded bytes.
A clip entirely outside the flow box still paints the picture.
An overlapping note gives an editable field caret and selection.
A template named `plate` alone cannot manufacture this geometry.

The metadata measurements keep the host's 372 empty-caption,
24 missing-video-URL, 12 missing-poster and 12 movement warnings
separate from native layout diagnostics. Warning equality requires
a separate comparison of content checks and page locations.

### Upright pictures and both quarter turns (#2588)

All [252 upright and rotated states](results/composed/across-compact.json)
and [408 dedicated sheet controls](results/composed/plates-compact.json)
agree with both original builders for every projected geometry
field, compared with 8 and 12 respectively before #2588 and #2586.
All 132 earlier float controls and 192 reference placements still
match. See [the measurement protocol](BENCHMARKS.md#upright-and-turned-figure-results-2588).
The same-file comparison with the previous Rust implementation
retains every byte of 2,885 separate publication projections and
512 full and retained paragraph projections. A first pass changed
23 floating-point values in six unrelated publications after
regrouping the caption and note heights. Restoring the original
addition order removed all 23 differences.

`cargo test --locked --offline -p postext-engine --test angled_figures`
checks that the preflight picture box, region command and
selection on a turned caption use the same physical placement.
The upright 90-unit tier fits a 48 by 63 image with a 62.54911-unit
caption measure. A wide picture can move to tier two on its
citing page. A generated counter can break across lines and
retain a division without reporting an authored word. Source
ranges remain empty on these generated lines.

The geometry comparison does not imply matching review messages.
There are 168 empty-caption, ten movement and four ignored-turn
messages from 1.x on the 252 states. The native layout reports
two movements and four ignored turns. See [#2589](https://github.com/drnachio/postext/issues/2589)
for source, page, remaining space and the separate content checks.

### Registration and archival output (#2590)

[ADR 222](DECISIONS.md#222--select-the-registration-alternate-from-the-pdf-output-intent)
keeps the `/All` separation and selects the alternate after the
writer resolves its archive and press intents. On the [paired
runs](BENCHMARKS.md#registration-on-archival-and-ordinary-sheets-after-2590)
veraPDF passed 32 of 64 archive checks before and 64 of 64 after.
These include 12 PDF/A-1b, 28 PDF/A-2u, 12 PDF/A-3u and 12 PDF/A-4
validations. The [reader](registration.py) compares decoded page
operators against the previous files on all 80 outputs. No
operator changed. The 48 previously unaffected files remained
byte-identical. There are eight 0.25 pt, 5 mm strokes with full
registration tint in each of 68 marked files. The 12 unmarked
files have no registration strokes. The test checks intent
profiles and both tint endpoints separately. PDF/X certification
still requires an appropriate print workflow.

With the six [physical pictures](results/composed/picture-prints-before.json)
as another control, the two archives per picture now pass all
12 archive and 12 accessibility checks. The unmodified files
already passed the accessibility checks. The same 1,954 interior
sample positions agree at each of 72, 144 and 288 dpi. All six
fixed EPUBs still pass EPUBCheck. For both original kernels the
PDF package passed 1,014 tests with 25 skipped on this host.

After the picture and turn controls were added, the [retained
session replay](session-diff.mjs) covered 1,575 sessions with
14,417 replies and 3,970,746 binary bytes on each host. WASM,
Chrome, a worker and Python matched the native Node session.

### Editable backgrounds on picture sheets (#2591)

The [independent readers](composed/plate-exports.py) now find
all 14 required bands in each writer and none on the four
negative controls. They read actual Word anchors, placement
and ordering, the IDML spread, frame paths and swatches, the
lamp image bytes and the original source crop. The [paired
measurements](BENCHMARKS.md#picture-packages-with-caption-backgrounds-2591)
include a change of wording and the subsequent export. In the
separate six-sheet replay against #2590 exactly four files
changed in each set of 66. Both fixed DOCX and IDML changed on
the trim and bleed examples. The content picture, upright
picture and both quarter turns remained identical. The band
does not create another picture or another copy of the label.
The earlier desktop check in #2471 remains open. IDML frame
names still need separate export options for #2592.

The 19 frozen writer controls retain their original Rust
archives and XML, including the 5,000-page case. The 1.x reader
with each kernel produced the same 33,997,384 model bytes
covering 6,618 pages and 3,394 stories. All 401 IDML tests and
894 Word tests per kernel passed. Seven opt-in Word tests per
kernel are tracked separately with the corpus runs.

The native checks passed 1,154 workspace, 966 all-feature engine,
702 minimal engine and one documentation test, plus both
external-data test runs. All 62 Python tests passed. Each of
WASM, Chrome, a worker and Python matched Node over 1,575
sessions, 14,417 replies and 3,970,738 binary bytes. The earlier
eight-byte decrease is confined to the archive control in
#2590. Comparing the two Node sessions immediately before
and after #2591 found no changed protocol replies.

### Poster geometry and float release (#2593)

The [release comparison](BENCHMARKS.md#poster-geometry-and-closing-reservations-after-2593)
agrees on all 694 page counts, body line sequences, physical
sheets and picture projections. Before [ADR 225](DECISIONS.md#225--resolve-a-video-poster-as-an-aspect-ratio)
only 330 projections matched. For each edit the retained result
equals a fresh native solve. Both 1.x hosts agree across the
matrix. The [native tests](../crates/engine/tests/video.rs)
check the selected file, source crop, 80 ppi preflight result,
painted pixel, embedded SVG media and running image dimensions.
An incomplete movie size falls back to 16 by 9. A missing
poster has neither a picture file nor a picture crop in the VDT.
The 144-unit inline reservation contains a 72-unit picture
or a smaller 24-unit print bitmap. The label retains the
aligned origin of the reduced measure.

The first sizing correction matched 658 states. Twelve more
required ignoring an authored crop when a plate has no poster.
Four needed a separate float identity after a forced break.
Twenty oversized floats required a fresh sheet at their column
measure with the subsequent paragraph still on the citing
sheet. Two further states already matched geometrically but
oscillated between an offered foot and a fresh head. A closing
foot can be used only if the final line which made that offer
possible stays in place. Both now converge. The comparison
independently derives 84 real overflows from the original frame
and sheet rectangles. Each has a native warning. Two unrelated
missing-glyph diagnostics remain. No overlapping frame was
introduced.

The 408 dedicated sheet states, 252 upright and rotated states,
192 referenced placements and 132 standalone float controls
retain their original matches. Direct comparison with the last
Rust version preserves all 2,885 additional projections and
diagnostics, including the unresolved named-font controls.
The Rust checks passed 1,162 workspace, 975 all-feature engine,
710 minimal engine and one documentation test, plus the separate
Unicode and captured IDML checks.

The matrix covers sizing and placement. The source and remaining
space reports in #2589, independent static asset selection,
playback links and overlays in #2594, and ordinary picture
height in #2595 are separate checks. In particular, a compact
document can still expose a playback file through a generic
publication fallback. See the [publication issue](https://github.com/drnachio/postext/issues/2594).

The 1,575 binding sessions (14,417 replies) agree across Node,
standalone WASM, Chromium, a worker and Python. Compared with
the preceding Node binary, only reply 7 of `import-anchored`
changes. Its two inline *reservations* now use the column width
of 1,332.874015748032 in place of the art widths 41.66666666666667
and 833.3333333333333. Both actual picture bounds are unchanged.
The 62 Python tests pass. All 108 IDML controls from #2592 have
identical archives. In the Rust clipped poster control only,
computing the aspect first changes the internal picture height
from 107.99999999999997 to 107.99999999999999, the frame height
by the same amount, the caption origin from 158.99999999999997
to 159 and its baseline from 168.59999999999997 to 168.6. Both
link modes and bindings agree. The two captures stay separate.

### Word corpus after the running element change (#2585)

The 1.x suite passed 5,686 tests on each host with seven optional
cases disabled. Enable the separate Word runs in `packages/postext`
with `WORD_CORPUS=1 DOCX_DUMP=1`. Give each host its own
`DOCX_DUMP_PATH`. Use `POSTEXT_THREADS=1` and run `pnpm exec vitest
run --maxWorkers=1 src/word/integration/corpus.test.ts
src/word/formatted/dump.test.ts`. Both sample packages have SHA-256
`041134b6fa70f2721e91e2658ffadae37ee53aee55bbf6b8629f7579c4f14188`.
The WASM run passed all seven tests in 2,044.15 s. The addon run
took 3,915.81 s. Six tests passed and the formatted showcase run
exceeded the 1,800 s timeout despite reporting zero differences.
These are whole test durations during concurrent work.

The original timeout stays in place. The same 30 books passed
in 13 separate native invocations, including all 589 chapters,
440 word edits and 149 chapters without a plain paragraph.
The test exercised both writers in the combined run. The split
rerun targeted the one timed-out case.

~~~sh
export POSTEXT_ENGINE=native POSTEXT_THREADS=1 WORD_CORPUS=1 WORD_CORPUS_VARIANT=formatted
for part in bioquimica-feduchi deep-sky don-quijote kokoro openstax-fisica \
  paradise-lost pepper-carrot pintura-espanola senales hongloumeng/chapters/en \
  hongloumeng/chapters/zh-Hans hongloumeng/chapters/zh-Hant alf-layla
do
  WORD_CORPUS_ONLY="presets/$part" pnpm exec vitest run --maxWorkers=1 \
    --silent=false --reporter=verbose --testNamePattern="every showcase preset book" \
    src/word/integration/corpus.test.ts || exit 1
done
~~~

### Picture names and custom descriptions in IDML (#2592)

Both writers now emit an explicit description on the graphic
rectangle. [ADR 226](DECISIONS.md#226--separate-the-picture-name-from-its-accessible-description)
describes the distinction from a frame label. The [package
checks](BENCHMARKS.md#idml-picture-descriptions-after-2592) restore
64 of 64 authored descriptions across both book importers, up
from zero. There are also four 1.x placeholders with the original
missing-image warning. Their descriptions survive on empty
rectangles. They correctly supply no book image. Both Rust hosts
retain their two resource errors. The 40 archives without a custom
description are byte-identical.

The [Rust tests](../crates/engine/tests/idml_write.rs) and the
[adapter tests](../../packages/postext-idml/src/export/originals.test.ts)
also read a table with two instances of the same image. Both
receivers see two names, one authored alternative and no custom
text for the caption-only label. The display list marks generated
labels, including panel numbers. Existing design captions remain
available for HTML. No description is inferred by comparing
label strings.

The previous 19 writer controls retain all 3,394 stories,
6,618 pages, 13,287 paragraphs and 33,997,384 model bytes on
both readers. The package suites pass 407 tests per host and
the broader public package checks pass 6,695 per host with
seven optional cases skipped. Both packages build and pass
type checking and targeted lint. The Rust workspace passes
1,164 tests, the engine passes 977 with all features and 710
with minimal features, and the documentation, full Unicode
and separate captured IDML checks pass.

This verifies Postext import and archive structure. The
[desktop verification](https://github.com/drnachio/postext/issues/2471)
still requires an actual InDesign result. The ordinary
uncropped frame still has the two transform differences in
[#2595](https://github.com/drnachio/postext/issues/2595).

## Keeping a heading above an illustration (#2596)

The native [line adapter](../crates/engine/src/layout/flow.rs)
keeps the minimum room check on a heading when a manual break
ends a run. A following atomic resource advances on its own.
An unsplittable paragraph still asks for its preceding heading
when the style requests it. See [ADR 227](DECISIONS.md#227--distinguish-heading-lookahead-from-text-rollback).

The [404 heading states](results/composed/resource-transitions-heading.json)
match both 1.x captures, up from 268. The revision changes
136 heading placements, 132 sets of body lines and artwork,
30 page counts and 120 warning lists. All 144 moved-resource
warnings now carry the expected measurements. For the two
original edited documents the heading stays in column zero.
The next frame receives the picture at 16, followed by body
at 144. The preceding column had 112 units available, or
39.5 mm. The prior snapshot still has no warning.

The [independent review](results/composed/resource-review-heading.json)
matches all 848 ordered notice lists with no duplicate.
The [reader](composed/resource-review.py) accepts changed
geometry only with the same original document, the old and
new transition digests and evidence that the mismatched
fields now agree with 1.x. All 516 break states retain their
earlier native digests, including 168 open differences in
[#2597](https://github.com/drnachio/postext/issues/2597).

Separate comparisons retain the 252 rotation, 408 sheet,
192 reference, 132 float and 694 video states. The 2,885
wider projections reproduce the previous native results,
including open differences. The workspace passes 1,171 tests,
the engine passes 984 with all features and 717 in the two
minimal runs. Rustdoc, the separate UAX #9 runs and the
captured IDML marks also pass.

## A float before or after a manual break (#2597)

[ADR 228](DECISIONS.md#228--separate-the-source-of-a-float-from-its-first-eligible-slot)
preserves a declaration's block identity. The outline records
the first eligible text reference and its order in the paragraph.
The [reservation pass](../crates/engine/src/layout/flow/floats.rs)
can release an ordinary float there. An isolated upright opener
keeps the break and a requested bottom placement uses the same
baseline rule as a queued picture. A final separator can close
the citing column even if the body has no more text. Successive
page breaks collapse on a still empty sheet. They advance past
a head already reserved by an earlier citation.

All [516 break states](results/composed/resource-transitions-after.json)
now match, up from 348. This corrects the page count in 20 states,
body lines in 88, sheet metadata in 72 and the physical picture
or caption in 160. In the original vertical examples the first
body line stays at 16 in flow coordinates. The uncited picture
moves to the next sheet, at x = 96. A preceding citation keeps
it at x = 16 on the citing sheet. Removing the citation changes
the new destination and leaves the old revision readable.

Both original builders agree across all 920 states, including
the 404 heading controls. Every native solve settles on its
first outer pass without a reported overlap. The [separate
review](results/composed/resource-review-after.json) retains all
848 ordered matches. The prior 252 rotation, 408 sheet, 192
reference, 132 float and 694 video states remain exact. The
2,885 broader native projections have no changes. The workspace,
all features and minimal runs pass 1,174, 987 and 720 tests.
Documentation, the separate UAX #9 runs and IDML marks pass.

The scope here is a first text reference in the same chapter.
Dedicated sheets, fixed frames, chapter transfers and the treatment
of a reference inside a split paragraph require separate evidence.

## Media notices across revisions and clients (#2589)

[ADR 229](DECISIONS.md#229--one-media-review-for-direct-and-retained-clients)
keeps media inspection in [Rust](../crates/engine/src/quality/media.rs).
`Snapshot::resource_review_with` returns Markdown conversions
and media separately. `media_notices_with` is the narrower
query. Both are cancellable. A new snapshot resolves the two
historical vertical layout codes before building the index
that protects their source and page through later edits.
Four of 18 historical reports already had the right location.
All 18 now agree with the typed notices.

The [direct replay](results/composed/resource-review-located.json)
and [sessions](results/composed/media-adapters-after.json)
agree with both original builders at all 848 states. There
are 548 empty labels, 100 moves, 16 ignored rotations, 24
missing posters, 44 missing addresses and 12 invalid service
addresses. Each session reads both revisions and rejects the
superseded one. All 920 separate heading and break projections
retain their digests.

The [protocol](../crates/session/README.md#media-notices) has
one optional operation. WASM, Chromium, a Web Worker and Python
each reproduce the Node addon's 14,427 replies across 1,576
sessions, including 3,970,738 binary bytes. Against the previous
native binary the only 22 differences are 20 capability objects
with the added key and the two successful calls to the new
operation. The new transcript also tests staleness and checks
the exact UTF-8 and UTF-16 offsets after an edit with a non-BMP
character.

All 30 native command cases match both 1.x clients on page
count, order and complete media records, including printed
labels, file and line, message, severity, optional page and
movement data. The separate four native frame overflows and
two missing glyph reports remain. The original CLI gives two
fallback messages per affected glyph state. These controls
cover valid archive declarations. [#2598](https://github.com/drnachio/postext/issues/2598)
tracks missing files and expanded editor metadata at the ZIP
boundary. [#2599](https://github.com/drnachio/postext/issues/2599)
tracks a malformed embed left in prose.

The 20 native command tests run with an empty executable search
path. Rust workspace, all features and minimal suites pass
1,175, 988 and 721 tests, with rustdoc, separate Unicode and
IDML checks. Python passes 63 tests. The TypeScript package
builds, type checks and passes lint on the changed files.
[Reproduction and costs](BENCHMARKS.md#located-media-queries-and-complete-command-output-2589)
separate process startup from the retained query.

## Literal directives in retained source (#2599)

[ADR 230](DECISIONS.md#230--review-literal-directive-lines-in-retained-source)
adds a cancellable [markup review](../crates/engine/src/quality/syntax.rs)
for apparent directives printed in prose. The scanner uses the
existing parser's directive, native container and fallback container
lookups. It reads original lines of parsed paragraphs. The optional
ending of the 1.x embed test leaves a bare `::figure` unreported.
`::figure{x}` and `::resource` are both warnings. A final dash in
a fence name follows the ASCII word boundary rule. Nonbreaking
spaces and the byte order mark trim, U+0085 stays.

Both public 1.x builders, a fresh Rust book and a retained Rust book
agree on 85 unknown directives and 59 malformed embeds in
[196 states](results/composed/literal-source-after.json), up from
78 clean matches. Both original offsets, the name, page and order
agree. The 59 separate missing glyph reports remain. The reader
freezes body line and object geometry, page counts, one-pass
convergence and successful negative cases. A page-spanning test
locates different warnings from the same paragraph on pages one
and three.

The [native command and retained clients](results/composed/literal-adapters-after.json)
also match all 196 states. Commands compare file, line, label, full
message, kind and severity. Clients check both source units after
each edit and reject a stale revision. Replaying the independent
[#2589 controls](#media-notices-across-revisions-and-clients-2589)
still yields 744 media records and all 40 command warnings.
The [benchmark](BENCHMARKS.md#literal-directive-baseline-2599)
includes the independent captures and both replays.

The [protocol](../crates/session/README.md#literal-source-lines)
matches across the Node addon, standalone WASM, Chrome, a Web
Worker and Python for 1,577 sessions, 14,435 replies and 3,970,738
binary bytes. A separate replay against the preceding binary
isolates 21 capability additions and two successful queries.
Workspace, all-feature and minimal tests pass 1,178, 991 and
724 checks. The external Unicode and IDML tests, rustdoc,
Clippy, 21 command tests and 64 Python tests pass. Both
TypeScript runs pass the selected 825 tests, with the package
build, type checking and lint on the changed files.

## Compact project media (#2598)

[ADR 231](DECISIONS.md#231--resolve-compact-bundle-media-without-loading-every-picture)
separates [bundle resolution](../crates/engine/src/project/bundle_media.rs)
from the deferred editor catalog. The native command opts in on
archives and folders before composition. A Rust caller uses
`document.resolve_bundle_media()?` on the selected edition.
The [session option](../crates/session/README.md#compact-project-media)
works with either project or archive input.

All [58 complete reports](results/composed/bundle-media-indexed.json)
match both reference clients, up from 22. These include required
bitmap and vector files, playback file and poster, unused items,
renamed files, relative and nested paths, remote movies, invalid
poster types, editor-only identities, top-level precedence and
inferred video format. Errors are compared with just the temporary
project path replaced by `<book>`. All 14 required-file failures
and the 24 affected warning lists now match. Four videos that
occupied three pages return to one. The inferred movie without
an explicit video kind follows the legacy required-file rule.

The provider tests cover an absent optional member, original
manifest round trips, cancellation, idempotent inspection, a
budget failure, rejected aliases and one cached access when the
index method is unavailable. The folder command rejects a symlink.
The operation verifies file presence and declaration precedence.
Print companion validation, poster rendering and playback have
separate contracts.

All 848 media states, 30 valid media commands and 196 literal
command and session cases retain the #2589 and #2599 controls.
With `--editor-shape` the 30 extra cases agree on media and
pagination. The two vertical font cases still use one native
missing glyph message where the original emits a pair of fallback
messages.

All 1,578 sessions and 14,445 replies match across the Node
addon, standalone WASM, Chrome, a Web Worker and Python, including
3,970,738 binary bytes. Against the preceding binary the 22
capability changes and six other reply changes are confined to
advertising the flag and exercising it on the new project.
A rejected open leaves the staged files repairable. Replacing
the broken preset then admits the edition. The workspace,
all-feature and minimal suites pass 1,182, 995 and 728 checks.
Both selected TypeScript runs pass 863 checks. The command passes
22 tests and Python passes 65.

### Placed video artwork and static publication (#2594)

The [review](composed/video-checks.py) now projects actual display
commands through their stack of turns and translations. The
[first implementation](results/composed/video-art-after.json) retains
all 51 physical placements, all 51 playback descriptions and all 51
drawings. This includes 16 posters, 49 play controls and 40 codes with
11,178 horizontal runs. Both 1.x hosts agree before rounding to the
same 0.00001 layout pixel grid used for the other placement tests.
Every case also compares a partial display with the same full drawing
and checks that an off-page clip is empty.

The 60 static exports complete. None requested the playback file
through the recording provider, down from ten reads. The
[artifact check](composed/video-artifacts.py) inspects files and
relationships, including the page containing the turned object for
single-page formats. [Results](results/composed/video-artifacts.json)
include 10,143 physical runs across nine vector-bearing formats,
4,205 module centres on 150 dpi PNGs, 12,615 centres on 288 dpi PDF
renders and 8,410 centres on Word bitmap previews. The latter caught
an empty one-pixel preview when a poster bitmap was nested in SVG.
Word now renders that preview directly from the checked bitmap and
the same control paths. Untrusted SVGs retain the existing ban on
nested dependencies. The vector-only Word build can embed the SVG
and reports an unavailable PNG preview. A PDF build without raster
can draw the empty frame and controls. It reports an unsupported
operation for a bitmap poster.

The linked PDF figure owns one marked-content scope. Its parent
Link owns the annotation. All 15 PDF variants have the expected
watch URI and physical activation rectangle. The five PDF/A-2u
plus PDF/UA-1 and five PDF/A-4 plus PDF/UA-2 files passed both
corresponding veraPDF profiles (20 checks). Both EPUB variants
passed EPUBCheck on all five inputs without warnings. These checks
cover the fixture profiles only. InDesign associates the link with
the placed graphics frame using the [IDML page item source](https://community.adobe.com/havfw69955/attachments/havfw69955/indesign/632652/1/idml-specification.pdf#page=79).
The test follows its source and destination IDs in the archive.
An application placement test remains separate.

SVG, fixed and reflowable HTML, EPUB, SCORM, both Word layouts and
IDML keep the accessible label and enabled watch link. JATS retains
the original authored media address including its time spelling,
as in [the article writer](../../packages/postext/src/jats/body/figures.ts).
Decorative art has no activation. The [native tests](../crates/engine/tests/video/publication.rs)
also cover disabled links, unavailable named posters, movie aliases,
shared stills used with different links, and unchanged returns
through all three Word designs. An explicitly missing still reports a
publication error or a Word picture warning. A movie with no declared
poster instead draws the dark fallback. Interactive playback is a
separate consumer operation. These static files do not bundle a movie
or start an embedded player.

Run the paired captures in [Benchmarks](BENCHMARKS.md), build
`video_art` with `pdf,raster,course` and repeat with a fresh capture
directory. The example alone writes these files when requested.
The engine uses the same in-memory export API for both runs.

```sh
mkdir "$out/art"
env PATH="" POSTEXT_VIDEO_CAPTURE="$out/art" "$bin/video_art" --smoke --publish \
  < "$out/video-art-inputs" > "$out/inspection.ndjson"
python3 -B "$suite/video-checks.py" "$out/video-art-inputs" \
  "$out/video-art-wasm" "$out/video-art-native" "$out/inspection.ndjson" \
  --smoke --require --before rust/migration/results/composed/video-art-before.json
python3 -B "$suite/video-artifacts.py" "$out/video-art-inputs" \
  "$out/video-art-wasm" "$out/art"
for profile in ua1 2u ua2 4
do
  case "$profile" in ua1|2u) file=ua1 ;; *) file=ua2 ;; esac
  verapdf --format text --flavour "$profile" "$out/art"/*/"$file.pdf"
done
for file in "$out/art"/*/epub*/book
do
  cp "$file" "$file.epub"
  epubcheck "$file.epub"
done
```

Set `bin` to the absolute directory containing the Cargo example.
Pillow, PyMuPDF, veraPDF and EPUBCheck are independent test tools.

## Ordinary picture fitting in running flow (#2595)

The [450 requests](../crates/engine/examples/support/stills.rs) vary the
artwork, caption and note across nine positions, with and without
`fitFiguresToPage`. Each includes two different source revisions. Both
original builders agree on the complete [reference](results/composed/stills-before.json).
They read exactly the same configuration, resource declarations and
font data. [The comparison](composed/stills.py) requires the same case
names and input and control digests. It compares visible line text,
page assignments, page roles, labels, running elements, content areas,
floats, frames, source crops, physical image sizes, effective resolution,
descriptions, caption and note baselines, and caption bands. Geometry
is recorded in 100,000ths of a layout unit.

All 900 [native projections](results/composed/stills-after.json) agree,
up from 340. All 900 page counts and ordered media reviews agree, up
from 742 and 774. The 740 findings consist of 684 empty captions, 54
moves and two warnings for widths below half the intended print size.
These checks retain the extra native `frame-overflow` diagnostic in
each of 112 states with fitting disabled. Sixteen bottom floats extend
above the text area and 96 frames below it. The published body remains
the size the author requested. No text overlaps an image, no placement
exhausts the float iteration limit, and every retained edit and undo
matches its independent composition.

[Regression tests](../crates/engine/tests/stills.rs) cover the placed
image command, the position of an inside caption, safe crops within an
earlier crop, resolution metadata, a scale that would overflow either
physical dimension, the minimum acceptable size for a local fit, and
the grid reservation. The uncut 200 by 240 lamp now occupies 144 by
172.8 layout pixels. The old 133⅓ by 160 restriction came from reserving
two extra lines before the placement decision. [ADR 234](DECISIONS.md)
records the measurement and rollback rules.

A separate comparison against the native engine before this change
kept all 2,885 composed projections and 3,446 resource states unchanged.
These cover 920 break transitions, 848 review states, 694 posters,
408 dedicated sheets, 252 upright and rotated figures, 192 named
references and 132 anchors. Keeping the original multiplication order
in the container and frame paths also retained all 120 files from the
band and sheet captures, including unrounded page geometry.

Of 14,457 replies across 1,579 retained sessions, exactly four differ
from the older native library. In `book` the object height changes
from 489.05019685039366 to 489.0501968503936. In `import-anchored`
the frame and its object height change from 333.33333333333326 to
333.3333333333333. Both changes follow the running builder's
resolution and aspect-ratio calculation. In `import-magazine-pages`
the diagnostic count falls from 51 to 50. Only the obsolete eight-pass
`float-convergence` warning disappears, with the original
`frame-overflow` still reported. An exact deep comparison after
accounting for these fields finds no other change. These comparisons
measure regressions relative to native Rust. The wider corpus retains
known differences from 1.x.

The [retained check](results/composed/stills-adapters-after.json)
verifies both Rust bindings and the native command. The two session
implementations report all 740 findings, including the same two
print-width notices. The 40 archived command inputs match all page
counts, non-media messages and ordered lists of 34 empty captions, six
moves and two print-width warnings. See [measurements and
reproduction](BENCHMARKS.md#picture-fitting-across-revisions-2595).

## Editable poster geometry in IDML (#2600)

The [placed comparison](results/idml-alternatives-placed.json) replays
the [earlier controls](idml/evidence/README.md) in both link modes.
The 108 valid packages reopen. The four missing-resource requests
still fail. The [comparison](idml/alternatives.py) with
`--require --require-placement` verifies 1.x and Rust frame and
graphic placement separately. All match, including the uncut
illustration in #2595 and the supplied video poster. Compared with
the [intermediate SVG](results/idml-alternatives-combined.json),
only the two poster variants in each of the two Rust hosts change.
The 104 other successful archives keep their digests.

The [new projection](../crates/engine/src/publication/idml/write/native/objects.rs)
keeps the PNG, its editable crop and its custom description in the
graphics frame. A linked poster retains `Links/lamp.png`. A single
page-item hyperlink targets its watch address when allowed. The
controls immediately follow the picture in paint order. The QR mark
uses one editable compound polygon. Posterless output continues to
use the fallback artwork. No script or helper process is part of
the IDML writer.

[An independent XML check](composed/poster_xml.py) inspects the
frame, resource identity, graphic transform, polygons and control
colours on 28 authored posters. It compares all 14,966 dark runs
against original coordinates, including counter-rotation and the
largest symbol. The new packages carry 24 enabled links. Both IDML
readers recover one original bitmap and the description `Velero` from
all packages. The [direct reader](idml/posters.py) also reopens the
original packages for a total of 56 book conversions. The retained
Rust and direct Rust archives agree byte for byte.

Intentional differences from 1.x are the enabled watch link, the
colour resource name for identical RGB, and separate fill and stroke
opacity on the outlined play control. The original exporter does
not attach that link. Requesting font embedding in Rust reports the
two restricted fonts. There is no substituted-SVG warning. The
resource-provider trace reads `preset.json`, `one.md` and `lamp.png`.
The movie is never opened.

All 70 [static publication files](results/composed/video-editable.json)
remain identical through the allocation changes. The independent
checks cover 60 publication requests, 25,230 raster samples, 10,143
vector runs, 20 successful veraPDF validations and ten clean EPUBCheck
reports. Both 1.x hosts also reopen 19 other native IDML
exports with 6,618 pages, 3,394 stories and 13,287 paragraphs each.
Opening the files in the desktop application remains a separate
[verification step](https://github.com/drnachio/postext/issues/2471).

A separate [restoration check](results/idml-alternatives-preserved.json)
locks these archives and corrects one intermediate view change on the
trim plate. Both Rust hosts and link modes recover the pre-fit crop
coordinates. Its y component returns from 0.2 to 0.19999999999999996
and its height from 0.49999999999999994 to 0.5. All 108 archive hashes
stay fixed. The checker verifies the exact older view hash in these
four positions, the exact intervening observation as a negative control
and every other non-timing field. Repeat the earlier four-host capture
and pass `--require --require-placement --before
rust/migration/results/idml-alternatives-preserved.json` to
`alternatives.py`.

## Comic split expressions and physical panels (#2587)

The [native grid](../crates/engine/src/comics/grid.rs) reads the
existing split grammar and returns the panel polygons, raw and clipped
bounds, touched edges, handles, gutter widths, logical paths and drag
limits. The new [public operations](../crates/engine/README.md#edit-a-comic-panel-grid)
take UTF-8 strings and layout coordinates. The [example](../crates/engine/examples/comic_grid.rs)
projects each field to the existing exchange shape for testing.

[All 63 expressions](results/comics-grids.json) match both 1.x hosts
on the entire projection, including the sixteen syntax and overflow
issues and 1,202 divider moves, splits and merges. The 252 layouts
produce 920 polygons and 3,680 edge predicate answers. The first
direct implementation of the unit normal using the platform hypotenuse
differed in 120 coordinates across five expressions, by at most
2.274 × 10⁻¹³ px. Scaling before squaring eliminates all 120. The
comparison now rejects any numeric difference in these projections.

Ten cells in the stress inputs have empty polygons and two reduce to
a segment. The original convex half-plane predicate accepts points in
an empty set of constraints. The separate physical hit test requires a
noncollapsed cell. [Rust tests](../crates/engine/tests/comic_grid.rs)
cover these cases, 289 generated pairs of slants with reflected targets,
active bleed sides, constrained edits and excessive depth or numbers.
The parser accepts at most 64 nested brackets, returning a structured
limit error on deeper input. This check covers the grid API independently
of source binding, image selection and lettering.

## Comic source binding and inline correspondence (#2587)

[ADR 236](DECISIONS.md#236--bind-comic-scripts-to-existing-markdown-blocks-2587)
keeps the existing directive block and adds a [typed, sparse
index](../crates/engine/src/markup/model.rs) of [native scripts](../crates/engine/src/comics/script.rs).
The [reader](../crates/engine/src/comics/read.rs) consumes the same
chapter projection as prose. The [binding](../crates/engine/src/markup/comic.rs)
restores original positions after substitutions and index marks.
Comment replacement preserves UTF-16 length, including surrogate pairs.
Ordinary edits can share the entire index and relocate a fence through
the chapter's persistent block sequence. An edit within a script
currently reparses the chapter.

[The first 145 inputs](results/comics-scripts.json) match both 1.x
hosts on all 275 scripts, including the 1,085 panels, 1,805 items,
1,905 attributed runs, 44,449 source offsets and all split tokens and
issues. Checks cover unclosed fences, empty or inferred panels,
continuations, notes, sound effects, vertical writing, direction,
utterance attributes, ruby and upright digits. The probe also pins
the earlier directive kinds, block counts and parser diagnostics.

The first run split verbatim code into a separate run. The lettering
reader now keeps protected punctuation with adjacent text in the same
style. The normal paragraph reader retains its code role. A second
[set of 40 inputs](comics/edges.mjs) caught blank-line and backslash
handling, an index at the start of a balloon and incomplete exchange
projection for link intervals, strikethrough, ruby and formulae. The
raw index offset for the first visible letter of `:index[word]`
was seven units early. Reading on the projection fixes the range.
[All 40](results/comics-boundaries.json) now match including the extra
41 directives and 249 displayed units. They are separate from the
original performance comparison.

The [tests](../crates/engine/tests/comic_script.rs) additionally cover
54 generated word/separator pairs and a retained edit followed by a
script change. They check pointer identity, immutable old text and
fresh parse equality. This gate covers reading and grid editing.
Physical page and strip placement, artwork, lettering layout,
publication and preflight need their own checks. Composition still
reports an unsupported directive where there is no placement.

## Comic frame and artwork controls (#2587)

[ADR 237](DECISIONS.md#237--keep-the-full-image-and-the-source-crop-separate-2587)
introduces the [in-memory frame API](../crates/engine/README.md#resolve-panel-artwork-in-memory).
The [native transcript](results/comics-art.json) matches the [unchanged
original](results/comics-art-before.json) without tolerances for every
field, including 720 crops, 3,600 anchor projections, 2,160 exclusion
rectangles and 64 strip size combinations. The full frame pass compares
both physical views of 151 chapters, including 390 left-to-right and
172 right-to-left layouts. It checks all 2,210 panel records and
frame identifiers, 44 insets, 2,128 art placements, 28 foregrounds,
2,114 alternatives, 256 fitted pages and 234 ordered protected-area
warnings. This pass deliberately excludes text layout.

[Direct Rust tests](../crates/engine/tests/comic_art.rs) cover metadata
lookup without decoding, missing pictures, reflected anchors,
callout backgrounds, overlapping insets, style inheritance, viewer
density, invalid positions and 288 combinations of image and target
geometry. For each combination the projection of the visible source
recovers the intersection of the panel and the authored image crop.
Shared crop code also runs under the regular picture, plate and
resource geometry tests. Frame-level measurements leave pagination,
the two halves of a spread, dialogue, drawing and
publication to separate checks.

### Spread projection, transfer and outlines (#2587)

[34 pairs](results/comics-sheets-direct.json) match both 1.x hosts for
the two physical halves, warnings, continuation checks, ownership and
the reconstructed join. All 175 physical pieces have frame descriptors.
The joined exchange view retains its 92 left descriptors, including
their clipped coordinates. Rust keeps all 112 uncut panel frames for
editing. The [native tests](../crates/engine/tests/comic_sheets.rs)
place a warning exactly on the spine, reverse reading direction and
clip an oblique handle. They check the shared source image, hit both
halves of a join and move an illustrated strip through a rotated slot.

All 75 strip placements, 2,210 outlines and border paths, 6,630 SVG
pictures and 238 deliberately rough strokes reproduce the controls
exactly. Compare the raw vertices before rounding. Check XML structure
and accessible names independently. The raster feature test actually
renders a rounded panel and checks RGBA inside and outside the clip.
The native link adapter has explicit URL and opacity types and rejects
unsupported schemes. This does not authorize loading external resources.
Only the caller provides image addresses. These checks cover panel
pictures, leaving final dialogue and the enclosing publication open.

### Japanese and Chinese word hints (#2601)

[Decision 239](DECISIONS.md#239--make-comic-word-hints-independent-of-the-host-2601-2587)
pins [ICU 78.3](https://github.com/unicode-org/icu/blob/release-78.3/icu4c/source/data/brkitr/rules/word.txt)
as the lexical reference. The 315,964 word costs are indexed by
initial BMP character and suffix length. The only active state is
per-call scratch, which can be retained between jobs. The
[notices](../crates/engine/data/CJ_WORDS_LICENSE.txt) accompany
the packed data. The build downloads nothing.

Direct Rust and a WASM module with no imports match all 2,445 segment
ends and classifications from 323 strings in the frozen comic examples.
In an initial 565-case extension, both targets incorrectly separated
the combining marks of decomposed Japanese voicing. The lookup now
preserves the mark with its preceding word. It allows adjacent Katakana
on either side to join without losing internal dictionary boundaries.
The original 565 controls are byte-identical in the expanded suite of
[5,191 inputs](results/comics-words-extra.json). All 38,584 segment
ends and statuses match, including 29,974 word-like segments.

[Property tests](../crates/engine/tests/cjk_words.rs) verify monotonic
UTF-8 and UTF-16 boundaries after normalization and across successive
requests. The long-run test covers 49,152 characters without recursion.
These results cover the lexical hints required by comic lettering.
Other ICU services, arbitrary-script dictionaries and general word
selection have separate contracts.

### Literal line separators in snippet maps (#2602)

At `296c064b8` the 1.149.1 mapper consumed a later break or the
entire remaining input when plain text and source both contained
U+2028. The two regression cases in `inlineSnippet.test.ts` failed
before the fix. The literal now consumes one source unit. Space
breaks, backslash forms and CRLF use their existing paths.

[The original dialogue proof](results/comics-dialogue-before.json)
is unchanged. Across 171 chapters and 1,825 utterances the sole
difference in both hosts is `letter/18`. Its old raw map was 40
followed by eighteen copies of 61. The corrected UTF-16 map is
`[40,41,42,43,45,46,47,48,49,50,51,52,53,54,56,57,58,59,60]`.
Both prepared variants retain the first 15 entries of the respective
map. This changes 18 + 14 + 14 positions. In `--separator-fix` mode
the [verifier](comics/audit.py) checks all three arrays exactly,
reverses those 46 entries on a copy and checks the full original
SHA-256. A changed input, mark, break or other field still fails.
The live native projection always compares against the corrected
host. The 30 extra inline controls, 145 base scripts, 40 boundary
chapters and both sets of grid edits retain their original proofs.

### Generated lettering pairs (#2587, #2601, #2604)

The [pair generator](comics/matrix.mjs) and [full-output SHA-256
checks](comics/audit.py) extend the timing corpus with adversarial
combinations. These are conformance runs. The reference comes from
the TypeScript parser at `4d2aaafd9` under both WASM and the Node
addon. Use the same `POSTEXT_LETTER_DIST` setup as for the lettering
baseline in [BENCHMARKS](BENCHMARKS.md). A bounded subprocess keeps
a failure to advance in a synchronous parser from hanging the suite.

```sh
for cases in matrix adjacent
do
  pairs=$(mktemp -d)
  for host in wasm native
  do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" python3 -B -c \
      'import subprocess,sys; subprocess.run(["node", *sys.argv[1:]], check=True, timeout=60)' \
      rust/migration/comics/dialogue.mjs "$pairs/$host" "--$cases" --smoke
  done
  set --
  if test "$cases" = adjacent
  then
    set -- --reference-fix
  fi
  python3 -B rust/migration/comics/audit.py "$pairs" --letters --pairs "$cases" --smoke "$@"
done
```

Both hosts agree on 2,916 Unicode inputs (1,546 distinct lexical
cases) and 1,305 Markdown inputs (175 lexical cases). The initial
native trial disagreed on 272 penalty values in 68 Unicode cases.
It assigned a letter cost after a supplementary letter where the
reference assigned the neutral cost of its last UTF-16 unit. The
first Markdown trial differed on 139 readings. These include the
overlap of reference and annotation syntax tracked in #2604.

### Overlapping reference and role syntax (#2604)

In `s/12/15` through `s/12/18` the parser has already consumed a
role name as the suffix of a reference ID. The bracketed text stays
literal. The mapper now leaves those brackets and the rest of the
line available to the cursor. In `s/12/20` the earlier chip pass owns
its opener. A fixed-width mask prevents that chip from extending the
ID in the source scan. In `s/7/26`, `s/9/25` and `s/10/25` escaped
punctuation maps to the printed payload after a matching closer.

Together these are 45 raw offsets and 90 corresponding prepared
offsets. The `--reference-fix` check above requires exactly the three
corrected arrays in each of the eight cases, undoes the corrections
on private copies and verifies the previous SHA-256 across all
1,305 inputs and outputs. No changes in wording, marks, break costs
or segmentation. Omit the flag for data collected at `4d2aaafd9`.
The 171 original chapters and 30 inline cases keep their previous
proofs, including the separate #2602 check.

### Dialogue and lettering parity (#2587, #2601, #2603, #2604)

The [native guide](../crates/engine/README.md#prepare-dialogue-and-query-line-candidates)
uses independent text, preparation and breaking APIs. Raw text retains
direction isolates in opening order. The snippet reader separates
adjacent upright cells, preserves the source of escaped characters
and applies the lettering rules for references, literal mentions,
paired readings and repeated markers. The first and last UTF-16
positions of a scalar are always handled together for slicing. The
left CJK penalty class keeps the neutral weight used by 1.x after a
supplementary letter. The legality check sees the entire scalar.

The [normal](results/comics-dialogue.json), [inline](results/comics-dialogue-inline.json)
and [caller-styled](results/comics-dialogue-styled.json) runs contain
233 input chapters, 1,887 utterances, 3,774 prepared variants and
22,685 candidates. The two generated suites above bring the total
to 4,454 inputs, 6,108 utterances, 12,216 variants, 141,780 prepared
UTF-16 units, 42,750 candidates and 2,076 lexical controls. All text,
marks, source maps, reconstructed markup, segment ends, penalties,
forbidden and mandatory boundaries and interior flags agree in the
two original hosts, direct Rust and the independent import-free WASM
build. There is no tolerance for a changed candidate. The separate
orientation and direction checks include adjacent marks, nesting
and reading IDs. These controls precede shaping and contour fit.

Follow the [native replay](BENCHMARKS.md#native-lettering-replay-2587-2601-2603)
commands for the generated suites too. Use `$pairs` as the directory,
pass `--smoke` to the executable and both Python invocations, and
keep the flags from the pair generator in place of `--before`. Omit
`--output` for these untimed checks. The verifier always checks the
frozen reference and the current host agreement before comparing the
direct result. `--require` rejects any mismatched projection.
### Balloon bodies and connectors (#2587, #2605)

[Replay procedure](BENCHMARKS.md#direct-body-and-connector-replay-2605)
and [first direct report](results/comics-contours-first.json).
Compare each input and both original outputs with their pre-port digests.
Require identical numeric fields, command and vertex order, presence of
a core or replacement outline, and SVG strings. No contour tolerance,
coordinate normalization or fixture substitution is applied. Both native
Rust without a host program in PATH and the bare WASM module agreed on
all 108 styles, 96 bodies and their translations, 3,690 original hull
vertices, 5,616 core samples, 768 speaker proposals, 480 tails, 36
replacement outlines, 96 joins, 53 dash patterns and 1,248 path strings.
[ADR 241](DECISIONS.md#241--preserve-side-selection-at-a-sampled-vertex-2605-2587)
retains the rejected numerical approaches and the remaining differences
in isolated arithmetic probes. The original input digests and
the geometric controls remain unchanged.

Run `cargo test --locked --no-default-features -p postext-engine --test comic_balloons`
from `rust`. This also covers coincident exits, large and invalid inputs,
unpainted reserves, negative coordinate ties, all 13 sides of a burst,
supplementary seeds, and the half-perimeter sample that previously moved.
These cases begin with fixed line ink rectangles. Font-dependent line
selection, collision search and the final VDT require separate end-to-end gates.

### Dialogue ranking and arithmetic (#2587, #2606)

The [native search](BENCHMARKS.md#direct-dialogue-line-selection-2606)
and its import-free WASM build agree with both 1.x traces on all
681 requests for 227 items. Check 5,837 ranked results, 33,107 lines,
781 word cuts, the exact UTF-16 boundaries and advances, aspect, break
cost, score and stable order. A ranking with original advances is an
independent test of line selection. Actual glyph formation, selected
ink and scene placement require separate evidence.

The first run matched every break and placement in the ranking. The
logarithm used to score the aspect produced differences in 295 scores
across 127 items, with an absolute maximum of 1.4210854715202004e-14.
The fix preserves the [reference operations](https://github.com/nodejs/node/blob/v24.22.1/deps/v8/src/base/ieee754.cc)
in the positive-finite case with explicit fused rounding. The
[license](../crates/engine/data/CONTOUR_NOTICES.txt) accompanies the
crate. The original trace is untouched. No score tolerance is used.

Run this after the original capture on the reference Node 24.22.1
host. Compile the exact production source twice. Check all 5,837
ratios plus 200,000 deterministic samples near one, across the
exponent range and inside the typical scoring interval. Both Rust
targets agree exactly on all 205,837 values. The native driver also
checks the count to detect truncation.

```sh
(
  cd rust
  rustc --edition 2024 -O migration/comics/ratio.rs -o "$lines/check"
  rustc --edition 2024 -O --crate-type cdylib --target wasm32-unknown-unknown \
    migration/comics/ratio.rs -o "$lines/ratio.wasm"
  node migration/comics/ratio.mjs "$lines" "$lines/ratio.wasm" > "$lines/ratios"
  env PATH="" "$lines/check" < "$lines/ratios"
)
```

The solver unit test enumerates every partition for one to eight
points with 24 different advance and penalty patterns and four limits.
All 3,456 trial optima and ties agree. Integration tests exercise
surrogate interiors, cancellation mid-measure, retry, eviction, forced
empty lines, mandatory heights above sixteen, non-monotone advances
and the two bounds on vertical length.

### Registered dialogue advances (#2587, #2606)

With the [same face files](comics/rank-faces.json) the native and
bare-module examples reconstruct the prepared text, attributes,
6,650 source positions, base directions, 1,681 boundaries and 9,037
candidate advances for all 227 inputs. The checker verifies the
original input and ranking digests before projecting these fields.
See the [independent replay](BENCHMARKS.md#registered-dialogue-advances-2606).

The initial comparison had 2,745 width differences on 46 items.
Initializing the em of every participating font slot, including
runs without dashes, left 17 on nine items. Three involved a
sideways space adjoining an upright digit in the Japanese title.
Use the same cell plan as the paragraph breaker for mixed runs.
Fourteen were rounding in the sum of directional pieces. Resolve
the line before cutting at word separators so the level of a
neutral at a word edge has its full context. That exposed two
Arabic whole-title cases where treating LF as a paragraph boundary
changed the shaping of the adjacent words. For the total advance,
give LF the bidi context of its measured space. Preserve the LF
and its original forced cut everywhere else.

All comparisons are exact. The original measurements exercise the
stand-alone language convention. Document-specific punctuation,
final glyph and ink placement, and selected page positions require
independent checks.

### Typeset dialogue alternatives (#2587, #2606)

[Replay](BENCHMARKS.md#typeset-dialogue-alternatives-2606) the
prepared input using registered face bytes. No measured widths enter
this operation. Compare the projected results of `LineSearch::typeset`
to both original hosts. All 227 inputs agree, covering 628 alternatives
(84 vertical), 2,066 lines, 30 readings and 2,096 metric rectangles.
Of the lines, 402 have explicit run arrays with 684 spans, including
166 right-to-left spans and 12 combined cells. The checker retains
source intervals, levels as expressed by the original direction flags,
visual permutations, font strings, scales, offsets, baselines, bounds,
scores and ordering. The Rust API also retains levels and plain runs
where the exchange format omits them.

Candidate widths and final advances can differ. The mirrored isolate
case `test/9` chooses a first line of width 86.31808000000001 and sets
it at 87.67232000000001. Both values are tested. Keep the hidden
directional control in the prepared interval even if it is the only
content of a run. Native checks also exercise mixed supplementary
characters, Devanagari, Arabic, stacked scripts and explicit orientation
across language, aspect, mirror and axis changes. Verify both visible
UTF-8 slices and prepared UTF-16 ranges after each change. These
controls end at the text blocks and the geometry used to fit them.
Glyph selection and actual paint transforms require separate evidence.

### Drawing from selected lettering (#2587, #2606)

The [independent comparison](BENCHMARKS.md#native-lettering-draw-replay-2606)
checks all 3,296 drawing requests from the two original hosts against
native Rust and bare WASM. All transforms, strings, colours, tracking,
directions and faces agree. So do all 18,559 glyph IDs, clusters,
advances and offsets. The 342 zero IDs in the 22 out-of-subset inputs
stay queryable through `LetterPaint::missing`. The 180 translated
utterances have complete coverage in these probes.

Six coordinates initially differed in `test/21`. The shaped string
`待って！` has a combined advance of 3,950 design units in that face.
The next punctuation starts after four measured cells of 1,000 units.
Share the line solver's measured run boundaries when advancing the
drawing origin between adjacent marks. Retain the actual OpenType
advance within each request.

The [position checker](comics/positions.mjs) rebuilds the visible
intervals from the original lines and order permutations, removes
directional isolates, resolves annotation bases and positions the
original shaped glyphs using the submitted affine matrix. It uses
independent grapheme segmentation for tracking and sorted cluster
boundaries for both directions. All glyph origins, pens, advances,
visible UTF-16 ranges, logical strings and original source positions
agree, including 102 annotation glyphs and three compressed fullwidth
pairs. These are derived positions. The 1.x browser API does not expose
the browser's fallback or rasterizer glyph stream. Stand-alone coverage
excludes alternate vertical face registration, implicit system fonts
and final panel placement.

The Rust tests separately check a missing supplementary character in
an isolate, rebased source intervals, compressed punctuation, a turned
ellipsis, ruby, heterogeneous faces, cancellation, invalid indices
and direct drawing via [the public API](../crates/engine/README.md#paint-lettering-and-find-missing-glyphs).
### Panel edges and ordered candidates (#2607)

The [native replay](BENCHMARKS.md#native-panel-geometry-and-origins-2607)
and the same code compiled to bare WASM match both 1.x hosts for all
152 scenes. Check the original outline after page clipping, visible
and border insets, every speaker and standalone face, mouth filtering,
contact flags, foreign art and occluders, trim and sheet edges. Retain
62,578 origins in their actual order. Check all six logical edge
requests with and without border contact for each of 764 alternatives,
including alternatives held back until a retry. All 9,168 edge probes
match. Scoring and search are separate gates.

[Native tests](../crates/engine/tests/comic_placement.rs) cover reversed
winding, a coincident clipping vertex, empty intersections, full
collapse of the inset, contacts at one quarter of a face width,
duplicate identifiers, RTL, oversized shapes, half-pixel ties,
non-finite coordinates and extreme aspect ratios. The scene and
the grid divider share distance and convexity predicates. Their
clipping policies differ as recorded in ADR 244.
### Placement penalties and anchor identity (#2607)

Run the [independent scoring probe](BENCHMARKS.md#native-scoring-against-an-existing-layout-2607).
Native and import-free WASM match the two original transcripts in
all 152 scenes. Check the winning pose and three samples of each
candidate list, including deferred alternatives. Each of the 32
term names occurs in the controls. All 2,497 evaluations, 17,525
contributions, five kinds of unresolved constraints, reading-order
and coverage subtotals agree. The combined test executables are
4,832,096 bytes native and 4,634,712 bytes WASM.

Only 139 of the 141 point targets are references to an anchor
(138 mouths and one head). The fixture retains identity separately
before serialization. A native test uses the same position twice
and checks that an explicit point adds a torso-crossing cost of 5
while a mouth reference does not. A second check projects an off-panel
voice equidistant from the top and bottom of a clipped rectangle.
The cut starts at the top-right and runs clockwise. Its bottom edge
wins this tie on both original hosts. Preserve the cyclic order when
replacing or optimizing polygon operations.
### Position search, diagnostics and crossing repair (#2607)

[Replay instructions](BENCHMARKS.md#native-position-search-and-repairs-2607).
The inputs contain 205 groups and 764 alternatives in 152 scenes,
including the 68 shapes added after an initial attempt. No expected
placement goes to the solver. The same code on native and bare
WASM matches both 1.x hosts for all origins selected, levels, indices,
order, retry decisions and diagnostics. Of 33 expansion requests,
one had no additional alternatives. Compare 36 outstanding conflicts
by item, panel, range, sorted reasons and exact sequence of fallback
actions. These are expected results where the original could not
satisfy all constraints.

The [separate crossing check](comics/crossings.mjs) compares all 42
returned placements, including the 24 moved by the original.
The native tests use a pair of tied ranks with U+10000 and U+E000
to distinguish UTF-16 from byte ordering. Other cases verify the
strict primary count contract, pinned strip avoidance, accepting
a deferred alternative, retaining an earlier result when a search
is cancelled or exceeds its work budget, repeated crossing repair
and empty input. [ADR 245](DECISIONS.md#245--keep-placement-state-local-to-one-search-2607)
defines the order and retry rules. This stage uses measured shape
inputs. Actual generation of those shapes from text remains an
independent comparison.
### Adversarial candidate ordering (#2607)

Starting with the [position search build](BENCHMARKS.md#native-position-search-and-repairs-2607)
and the geometric probes, rerun [these mutations](comics/scan-cases.mjs)
without feeding any known winner to the search.

```sh
scans=$(mktemp -d)
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/comics/scan-cases.mjs \
    "$scans/$host" "$probes/$host/placement-inputs.jsonl" --smoke
done
env PATH="" "$dir/release/examples/comic_dialogue" --solve --smoke \
  < "$scans/wasm/solve-inputs.jsonl" > "$scans/direct.jsonl"
node rust/migration/comics/wasm.mjs \
  "$dir/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" --solve \
  < "$scans/wasm/solve-inputs.jsonl" > "$scans/bare.jsonl"
for host in direct bare; do
  python3 -B rust/migration/comics/audit.py "$scans" --solved --stage solve \
    --solve "$scans/$host.jsonl" --scans --smoke --require
done
```

The digest covers every input and original decision. Reverse unit
order and reading direction, vary the number of passes and the active
shape prefix, introduce ties across the surrogate boundary and vary
costs by less than the comparison tolerance. Half the panels include
a negative weight. Some pins precede the top-left corner. Both
1.x hosts, direct Rust and bare WASM agree for all 152 additional
scenes, including 282 deferred variants, 52 pins, 36 retries and
33 outstanding conflicts.

### Panels from logical text and registered faces (#2607, #2587)

Follow the [direct panel replay](BENCHMARKS.md#direct-panel-composition-and-drawing-2607).
Only the 21 pinned font files and the original `lettered-inputs`
records go to `Letterer`. These records contain page-space panel
geometry, measurement policy and styled utterances. No measured
widths, source ranges for lines, selected origins or shape alternatives
are supplied to Rust. The intermediate comparison uses the separate
[solver baseline](results/comics-solve-before.json) as an oracle.
The [output baseline](results/comics-panels-before.json) is fixed
independently. Both references came from the two 1.x hosts.

* All 205 group decisions in 152 panels agree between the original
  hosts, native Rust and bare WASM. The check covers 968 fitted
  bodies, 45,408 samples, 68 deferred variants and 33 retry requests.
  Both direct targets have identical geometry for all 764 variants.
* The original hosts match 763 of the 764 variants exactly. In
  `episode/ar/0/1`, group 0, spare 5, one power changes the horizontal
  radius from 58.74668607785029 to 58.746686077850285 px. The
  remaining propagation covers 231 numeric fields in total, with a
  maximum difference of 2.842170943040401e-14 px. The vertical radius
  stays at 129.16686489197824 px. The [auditor](comics/audit.py)
  pins both complete variants. It recomputes the limiting point at
  65 and 110 decimal digits, rounding the intermediate powers to
  binary64. Both agree with Rust. Preserve [ADR 241](DECISIONS.md#241--preserve-side-selection-at-a-sampled-vertex-2605-2587)
  and the original result. Variant 4 wins on every host. No tolerance
  applies to other coordinates, the chosen shapes or the output.
* [All panel results](results/comics-panels-retained.json) agree for
  both the fresh call and reuse. This includes 221 visible items from
  222 inputs, 570 lines, 172 serialized paths, 142 tips, 5,753 mapped
  UTF-16 units and 36 diagnostics including source ranges. A joined
  path preserves its individual semantic items. The
  [public API tests](../crates/engine/tests/comic_panels.rs) cover
  revision-local positions, supplementary characters beside bidi
  isolates, expansion under uppercase, a Japanese column with ruby,
  joined paths, explicit pins, group overflow, cache eviction, limits,
  cancellation and font replacement with unchanged face count.
* [Selected text](results/comics-panel-glyphs-direct.json) agrees on
  769 draw calls and 5,884 glyphs before effect transforms. The
  [independent position check](comics/positions.mjs) reconstructs
  each origin and advance from original per-string OpenType results
  and Canvas request matrices. It uses the original printed maps.
  For unmapped synthetic items the probe obtains identity maps in
  a separate 1.x run and requires equality of every existing output
  after removing those new maps. One combined punctuation substitution
  and two missing glyphs, 東 and 京 in `control/turned`, are preserved.
  All 180 episode items have complete coverage in this test. Browser
  fallback, outlines after rasterization and document exports are
  separate checks.

The original `control/sfx-only` exposed a second arithmetic difference
at −3 degrees of skew. The direct targets now evaluate the tangent
with the same [bounded angle routine](../crates/engine/src/comics/lettering/angle.rs)
and distribution notices as the contour trigonometry. Run the
[precision build](BENCHMARKS.md#check-contour-math-after-the-first-shape-replay-2605)
with the following lines inside the subshell after building both
targets. The [sweep](results/comics-skew.json) covers every 0.001° from
−60° through 60°. Both direct targets agree with all 120,001 calls
on Node 24.22.1 arm64. The platform tangent differs on 47,354 inputs
and the earlier portable tangent differs on 5,274.

```sh
node "$source_dir/skew.mjs" prepare
env PATH="" target/release/math < skew-input > skew-output
node "$source_dir/skew.mjs"
```

### Project lettering and cast selection (#2608)

Compare the [1.x baseline](results/comics-catalogue-before.json) and
[direct results](results/comics-catalogue-direct.json) with the
[replay](BENCHMARKS.md#direct-project-lettering-2608). All 236
catalogues, 2,199 styles including 75 custom entries, and 2,085 cast
selections match the original hosts in native Rust and bare
WebAssembly. This checks 59 vertical defaults, 337 italic styles, 119
double outlines and 595 explicit final-stop policies. The corpus
includes 151 project records and 85 additional combinations of
locale and overrides. The same palette lookup is used for panel
artwork and dialogue. These comparisons stop before actual glyph
measurement, fitting and placement.

### Decimal sizes on fitted sheets (#2609)

[ADR 248](DECISIONS.md#248--preserve-the-size-of-fitted-text-on-the-js-measurement-path-2609-2608)
retains the original failure. The [width replay](BENCHMARKS.md#corrected-fitted-css-measurement-2609)
now matches 24 of 24 independent font advances in each 1.x host,
up from 12. The JS file adapter and stand-in canvas share a bounded
whole-token scanner. The parser tests include signed tracking, line
height, exponent notation, malformed runs of 200,000 digits, an
absent family and 2,048 generated binary64 bit patterns.

The [complete sheet delta](results/comics-precision-layout.json)
checks both original traces and both corrected traces, including
the order of operations and input identifiers. Of 562 views, 39
request one of the affected base sizes. The only 35 changed views
are in this set. There were 132 changed balloons, including 112
outlines and 95 tail tips. Earlier changes affected the neighbouring
ink passed to 86 solver calls. The panel geometry, sources, authored
item requests and placement policy are unchanged. The overall line
count falls from 10,808 to 8,774, with all 3,610 balloons present.
Overflow notices go from 734 to 609. The other 184 notices remain.
The verifier pins both full traces, including diagnostics, without
overwriting the old results.

### Complete illustrated sheets (#2608, #2587)

Follow the [native replay](BENCHMARKS.md#native-illustrated-sheets-2608).
The original hosts first record each panel request, then repeat
the composition without the observer. The Rust probes start from
the source, font files, resource metadata and page dimensions. They
project the native results at the end. Both Rust targets agree
exactly on the complete unrounded transcript across 562 jobs and
586 physical pages. There are 24 spread jobs and 50 strips. All 24
timed, 16 vertical-axis and 48 smaller examples match both originals.

The [broad check](results/comics-illustrated-broad.json) covers 2,254
panels, 1,900 actual solver calls, 3,610 items and balloons, 8,774
lines, 793 warnings including 609 overflow diagnostics, 2,940 anchors,
4,292 protected rectangles, 3,012 weighted or unweighted soft zones,
62 gutter constraints, 1,865 previous bodies, 1,163 previous tails and
6,282 neighbouring art regions. This includes 744 RTL panel requests,
232 vertical defaults and 526 effects. Shape strings, frames, source
maps, line content, ruby artifact flags, reading order, labels,
warnings, fallbacks and page assignment all agree with the originals.

560 jobs agree on every scalar with 1.x. A strict comparison stays
red for twelve numbers, with a maximum absolute delta of
2.842170943040401e−14 px. Two winning superellipse widths differ.
In `one-page-six-languages/content.zh.md/0/0` the width changes the
x origin and the tail tip of `1:0`. Those three changes plus the
projected tail start recur in two later solver inputs. In
`tebeo-album-page/content.es.md/0/0` only the width of `6:1` changes.
Both paths retain full precision. See [ADR 241](DECISIONS.md#241--preserve-side-selection-at-a-sampled-vertex-2605-2587).

To verify the diagnosis, use the `work` directory and exports from the
benchmark. The first run observes the two original winning supports.
The verifier recomputes their powers at 65 and 110 decimal digits.
A separate replay substitutes only these two power results in a
private copy of the 1.x fitter at import time. This reproduces the
Rust boxes and tail tips. The verifier checks the full, unmodified
1.x transcripts and the two Rust transcripts by identity and digest.
It also records every changed path and pair of numbers. There is no
coordinate tolerance. The diagnostic replay is never used as a
reference.

```sh
s="$work/broad"
mkdir "$work/observe" "$work/replay"
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/sheet-powers.mjs" \
    "$work/observe/$host" "$s" --illustrated
done
python3 -B "$src/sheet-powers.py" "$work/observe" --operations "$work/operations.json"
for host in wasm native; do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/sheet-powers.mjs" \
    "$work/replay/$host" "$s" "$work/operations.json" --illustrated
done
python3 -B "$src/sheet-powers.py" "$work/observe" --replay "$work/replay" \
  --sheets "$s" --direct "$s/direct.jsonl" --bare "$s/bare.jsonl" \
  --output "$work/coordinates.json"
```

The [native integration tests](../crates/engine/tests/comic_illustrated.rs)
also exercise cancelled jobs, source relocation with supplementary
characters, a lettered panel next to art under an inset, and a change
to protruding ink which invalidates only the affected neighbouring
panel. A view can translate positioned ink without allocating new
paths or shifting the source. These checks cover isolated sheets.
Book flow, full text panels and publication are distinct checks.

### Repeated candidates in a lettering search (#2610)

[ADR 250](DECISIONS.md#250--bound-repeated-geometry-tests-within-a-panel-search-2610)
limits reuse to a single contest. Up to 256 ordered span and neighbour
pairs may index at most 65,536 overlap records for the first 16
neighbours. Counts of 255 or more are always computed in full.
A pair keeps the two connector classifications separately. Every
penalty still enters the score at its original place. Connector and
scene tables grow in blocks of 128, to at most 2,048 origins per
table. Each concession level has its own scene table. The height term
still runs for each bias. Check the existing lower bound again if a
hard penalty has increased before the next neighbour. Retain the
source of each violation and the evaluation and cancellation budget.

The 4, 72 and 96 edge tests translate vertices before subtracting,
preserve the original near-zero rule and accumulate the two possible
signs across all edges. Synthetic tests compare every tested point
to the original predicate on reversed, warped, thin, translated,
coincident and irregular contours. A joined shape counts a covered
point once, including across 128-point batches. Tests also move and
reorder neighbours, change the concession level and exceed the table
capacity.

Replay the [timed and broad inputs](BENCHMARKS.md#reuse-during-a-search-2610)
and the existing solver, signed-weight, crossings, original panel,
spare variant and paint checks. The two Rust targets match each other
on all 562 jobs and both original hosts on all 24 timed originals
and edits. The complete comparison retains the same twelve differing
fields in two jobs. The 152 ordinary solves, 152 scan controls, 18
crossing layouts, 152 selected panels, 769 draws and 5,884 glyphs
remain equal to the original controls. The original unselected Arabic
spare and two missing synthetic glyphs are still observable.
### Authored comic pages in a book (#2611)

The [book comparison](BENCHMARKS.md#native-book-flow-around-comic-pages-2611)
reads 47 complete publications. The book probe calls the public session
API, visits every physical leaf, uses `Snapshot::page_source` to locate
each fence and verifies that the two projections of a spread borrow
the same Rust allocation. The comparison covers index, size, content
rectangle, folio label and value, parity, binding, column count,
presence of running content and the full original comic field. This
includes the panel polygons, fitted artwork, dividers, direction, text
blocks and runs, group identifiers, outlines, tips and source offsets.
Ordinary prose contributes the surrounding flow, without a claim about
every prose glyph in this test.

Both 1.x hosts, direct Rust and import-free WASM agree on all fields
across 172 physical pages. There are 135 comic pages including 22
spread sides, six parity blanks, 402 physical panels, 372 pictures,
267 dividers and 373 balloons. The direct host had three different
margin cases before reflecting the resolved rectangle. The original
Arabic chapter needed the document shaping language. Japanese and
Simplified Chinese required the selected design lines to receive
the document's CJK composition. A forced document region changed a
Japanese vertical effect in a different language and is deliberately
kept separate from the lettering locale.

The [book tests](../crates/engine/tests/comic_book.rs) also check
source relocation across distinct UTF-8 and UTF-16 changes, a real
edit inside the script versus a fresh full composition, physical
ownership across both bindings, unavailable pictures and fonts, a
page limit reached between two sides and cancellation during delivery.
The last published revision survives cancellation. Artwork decoding,
rich text frames, strips, interactive selection, publication consumers
and the display stream have their own acceptance checks under #2587.
The mirrored content change also went through the 48 existing layout
series (2,824 projections) and the separate 61-case object check.
All 49 comparison reports were byte-identical to the pre-change reports
with the prior content formula. The 48 previously open layout cases
remain visible. Comparing the raw Rust rows before the checker, 7,033
floating-point values moved, with a maximum absolute change of
5.116e-13 px. These were confined to the bound (3,318), named (3,591),
jump (9) and object (115) captures. All 136 changed page content
coordinates now match the corresponding original fields exactly.
There were no other changed values. The separate 562 standalone sheet
jobs retain their prior two power-function exceptions.

### Physical paint and reading order for comic pages (#2612)

Use the [drawing replay](BENCHMARKS.md#native-command-lists-for-illustrated-books-2612).
The [native command probe](../crates/engine/examples/support/comic_drawing.rs)
checks the envelope of each group, contour, image handle, transform,
dash pattern, direction, tracking and actual paint text. It projects
rounded corners to the original arc calls after checking the native
outline. Balloon paths follow the interchange precision of the original
two-decimal SVG and, on a translated leaf, the three-decimal move.
These conversions happen only in the comparison. The uncut traces
also include each full-precision path, placed glyph matrix, cluster
and source interval. A halo emits a decorative fill and stroke in the
Canvas projection. Its underlying text remains a separate command.

The [evidence](results/comics-drawing-direct.json) covers 48 books,
136 illustrated pages and 3,344 Canvas submissions. Direct and import-free
WASM agree on all projections and on the additional raw evidence from
6,373 native commands, with 404 clip paths, 836 outline submissions,
376 positioned balloons, 1,128 glyph runs and 9,756 positioned glyphs.
The original submitted text calls cannot vouch for a browser's actual
fallback, glyph stream or pixels. The raw glyph comparison is between
the two Rust targets.

The strict original comparison passes 47 of 48 books. One scalar on
the right leaf of `comic-double-spread/content.en.md` differs. The
line “my beret!” has a board origin of 1688.6972144729941 px, a leaf
translation of −963.779527559055 px and an inset of 17.5655 px.
The original moves the text box before adding the inset and submits
742.4831869139391 px. The shared board positions the line before
translating the group and submits 742.483186913939 px. The checker
reconstructs both values exactly from the recorded operands, requires
the same position and one unit in the last place and retains the
mismatch in the report. `--require` continues to fail on it.

The [integration cases](../crates/engine/tests/comic_paint.rs) exercise
a directional spread, mirrored slanted art, rough lines, a pop-out,
joined dialogue, double outlines, dashes, an angled effect and its
halo. A region crossing multiple tiles equals the corresponding full
CPU pixels byte for byte at 96 and 137 dpi. A missing file fails on
export. Neither composition nor list inspection reads the image.
An edit before a seeded border initially left stale geometry when the
paragraph still fit. A sparse chapter index now identifies the later
fences whose strokes actually depend on the UTF-16 shift. The tests
move a rough edge immediately and 20 breaks later, check both revisions
against fresh layout, retain the intervening pages and cancel during
delivery. A byte change with zero UTF-16 shift retains the same page.

To repeat the independent output check, use the repository's existing
CLI SVG codec and an environment with PyMuPDF, NumPy, Pillow and
veraPDF. Only the optional fixture capture writes artifacts to disk.

```sh
dir=$(mktemp -d)
POSTEXT_COMIC_CAPTURE="$dir" cargo test --locked --manifest-path rust/Cargo.toml \
  --all-features -p postext-engine --test comic_paint
node rust/migration/comics/drawing-svg.mjs "$dir"
python3 -B rust/migration/comics/drawing-publication.py "$dir"
for flavour in ua1 2u ua2 4; do
  case "$flavour" in ua1|2u) file=ua1 ;; *) file=ua2 ;; esac
  verapdf --format text --flavour "$flavour" "$dir"/*/"$file.pdf"
done
```

The [artifact report](results/comics-drawing-publication.json)
checks 20 exact colour samples across a reflected picture and the
two sides of the slanted divider, 14 SVG labels, 42 tagged items in
logical tree order and 24 physical utterances in nine PDFs, including
the halo without a repeated text layer. Each crossing illustration
has one description per book. veraPDF 1.28.0 passed all 12 checks of
the six dual-profile files (A-2u and UA-1, A-4 and UA-2). The plain
PDF is inspected separately. The optional renderers have distinct
pixel grids and antialiasing. At 96 dpi the CPU rounds the physical
height to 907 pixels and MuPDF uses 908. The report compares every
shared RGB channel, unscaled, recording the differing count, maximum
and mean absolute error per page and renderer. Across these cases
the maximum reaches 239 of 255 and the highest mean is 0.749 or less.
This is evidence about specific output fixtures. Pixel identity
across rasterizers and manual assistive-technology review remain open.

### Strips inside ordinary text (#2613)

The [flow and newspaper checks](BENCHMARKS.md#native-in-flow-strip-books-2613)
match all 52 original documents on both Rust targets. The native
figure remains in a text column or its own spanning band. A heading
may follow an advancing strip to the next column. A tall atomic
figure that defeats the trial cuts leaves the next span on a fresh
page. Only a whole-block tail can be sent back through closing
column balancing. Authored manual separators freeze the preceding
flow. A fixed sheet [closes the preceding band](#recovered-prose-keeps-its-own-pages-2618). The figure's caption, including its optional coloured
bar, follows the flow axes. The artwork remains upright.

Exercise the following additional controls with the same four
executables and verified 29 files. The [checker](comics/strip-boundaries.py)
pins the complete input and both sets of output digests and rejects
new deviations. Its `--require` option deliberately fails while the
last two groups differ from 1.x.

```sh
src=rust/migration/comics
for set in boundaries fallback extension; do
  d="$work/edges/$set"
  mkdir -p "$d"
  for host in wasm native; do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$src/strips.mjs" "$d/$host" \
      --illustrated --smoke "--$set"
  done
  env PATH="" "$native" --illustrated "$POSTEXT_SHEET_FONTS" --smoke \
    < "$d/wasm/strip-inputs.jsonl" > "$d/direct.jsonl"
  node "$src/wasm.mjs" "$bare" --illustrated < "$d/wasm/strip-inputs.jsonl" > "$d/bare.jsonl"
done
python3 -B "$src/strip-boundaries.py" "$work/edges"
```

The [extra controls](results/comics-strip-boundaries.json) agree
between the 1.x hosts and separately between both direct targets.
All 102 boundary inputs match across all four paths. They cover
139 pages, 108 strips, 78 floats, 96 captions, 18 numbers and the
transition from a seven-row to an eight-row atomic obstruction.
Two additional comparisons remain open.

* Six Arabic labels in Comic Neue differ in natural width only.
  The original file probe selects four glyph-zero advances of
  526 units in the bold cut. The native runs for `شكل` and `١`
  use Playpen Sans Arabic with advances 703, 372, 756 and 355 in
  1,000 units per em. At 16 px the change is 1.312 px. The driver
  verifies these advances independently. The native unit test uses
  the checked-in WOFF2 subset with different glyph IDs. All six
  paired cases declaring the Arabic-capable face explicitly match.
  Removing the visible glyphs would be a regression.
* Twelve inputs request `vertical-lr`. The 1.x [document type](../../packages/postext/src/types/page.ts)
  admits `horizontal-tb` and `vertical-rl`. Its runtime keeps the
  horizontal axes on these inputs. The Rust SDK and the
  [session protocol](../../packages/postext/src/session/types.ts)
  also support left-to-right vertical flow. The 862 compared field
  differences, including page changes, are retained. The test
  separately checks the actual axes. No exception is approved here.

Across the existing 49 designed-flow and object series all 2,885
result classifications and difference reports are unchanged. The
only raw changes are 96 ordinary line y values on the two copies of
the guide chapter in the two registration profiles, at most
4.55e−13 px, from adding the top band's origin before the row
offset. The designed-frame projection does not compare the
surrounding body. [#2614](https://github.com/drnachio/postext/issues/2614)
records a separate, pre-existing difference there.

```sh
out=$(mktemp -d)
(cd rust && POSTEXT_STRIP_CAPTURE="$out" cargo test --locked --all-features \
    -p postext-engine --test comic_strip)
python3 -B rust/migration/comics/strip-publication.py "$out"
for ua in ua1 ua2; do
  other=2u
  if [ "$ua" = ua2 ]; then other=4; fi
  for profile in "$ua" "$other"; do
    verapdf --format text --flavour "$profile" "$out"/*/"$ua.pdf"
  done
done
```

The first two PDF/UA-2 checks exposed an invalid caption directly
under the document through a transparent `Div`. A captioned strip
now owns a `Sect`. The `Caption` precedes or follows its speech in
the structure tree according to placement, as specified by
[WTPDF 1.0 section 8.2.5.27](https://pdfa.org/wp-content/uploads/2024/02/Well-Tagged-PDF-WTPDF-1.0.pdf#page=25).
The [inspection](comics/strip-publication.py) follows the actual
child array, checks marked content, reads the logical speech and
compares physical text positions on four exports. All eight veraPDF
1.28.2 profile checks passed. Extraction in content-stream order may
still encounter speech before an upper caption. The physical draw
order and the logical reading order are distinct.

### Column geometry around atomic strips (#2613, #2615)

Use the [unrounded frame capture](BENCHMARKS.md#column-capacities-around-strips-2613-2615)
to check the reading-order column index, band, span flag, physical
flow rectangle and used depth, including columns with no text. The
first correction matches 361 of 362 columns on 213 pages. All 429
surrounding text records and 175 strip records still agree. In
`strip/here` the 144 px cut ends before the full-width strip. The
columns below now have 533.8582677165354 px available for 504 px of
body text. In `strip/heading` eleven three-line paragraphs retain
45 px of before-space when a keep moves the heading to column two.
The old column reports 837 px consumed. A heading group test exercises
both kernel rewind sites and compares every packed slice with the
unobserved entry point.

The one remaining difference in [this run](results/comics-strip-columns-direct.json)
is page index 1 of `strip/numbers`. The column above an ordinary picture
retains 803.4330708661417 px in Rust. Both 1.x hosts report
515.4330708661416 px after growing the picture by twelve grid rows.
The strict comparison fails on that field. Keep this checkpoint when
testing the independent picture change.

### Protected picture and column flow (#2615, #2616)

Run the [protected-picture matrix](BENCHMARKS.md#protected-floats-before-growth-2615).
The two 1.x hosts agree. Direct Rust and the same public Rust API
compiled to a zero-import module also agree, before and after each
edit. The retained revision must match a fresh composition in pages
and diagnostics. No image bytes are needed to lay out the probes.

- [Short controls](results/composed/float-growth-direct.json) cover
  91 books before and after the edit. The original source windows,
  destination rectangles, occupied frames, column capacities, text
  records and strip placements now match in all 182 states. All 80
  missing growths are restored. [The broader strip projection](results/comics-strip-columns-grown.json)
  agrees in all 154 cases, including all 362 column frames. The
  protected image in `strip/numbers` now occupies 552.5669291338583 px
  and leaves 515.4330708661416 px of column height.
- The strict full projection matches 62/182. Use `--explain-legends`
  with [the checker](composed/float-growth.py) to recover both exact
  coordinates of each of the 188 lines attached to the main image.
  [The 1.x builder](../../packages/postext/src/pipeline/resources/resourceLayout/resourceBlock.ts)
  shifts an already measured baseline with the caption and then moves
  the resource to the sheet. Twelve closing stacks receive an extra
  [translation](../../packages/postext/src/pipeline/build/pass/breaks.ts).
  [PlacedLine::baseline](../crates/engine/src/vdt/model.rs) adds the
  shaped offset to the physical line origin. The two orders explain
  all 124 unequal baselines and six unequal origins. The other image's
  two lines agree exactly. In `area/top/left` the first baseline is
  409.15275590551175 versus 409.1527559055118. The native
  line and its glyphs share the same frame.
- The last two differences are convergence flags. In the unedited
  `multi-close/bottom` and `multi-close/auto` both hosted runs
  stop after five passes without reporting convergence. Rust reaches
  a stable placement. Both hosts and both direct builds report the
  same 480 px cut. The edited versions converge on all four paths.
- [Eight sections](results/composed/float-growth-sections-direct.json)
  cover 100 pages and 128 figures. All 16 states agree on page and
  column assignment, text, line partition and visible source. A
  standalone declaration follows the last slice of its preceding
  paragraph. A citing reference can release a picture earlier. A
  head float whose row has no more empty columns waits for the next
  sheet while the chapter continues. A closing cut must leave the
  entire reservation at the foot below it. A continued paragraph
  can now enter the closing cut with its original line indices
  and without a second drop cap.
- The 16 section projections all still fail strict equality. The
  remaining numeric differences are in physical origins, heights
  and occupied column depth. The kernel advances a used-height
  cursor. [1.x placement](../../packages/postext/src/pipeline/blocks/placement.ts)
  subtracts each space and block from the remaining capacity, then
  derives the next origin from the difference. At 300 dpi the grid
  pitch itself is 49.99999999999999 px. The first changed heading
  in `sections/bottom/plain` has y 1379.9704724409448 versus
  1379.9704724409446. Retain every raw comparison, including the
  422 differing body fields, 58 column fields and 64 inline picture
  fields. The maximum absolute difference is 4.547473508864641e-13 px.

[The native tests](../crates/engine/tests/picture_growth.rs) exercise
cancellation at the resize boundary, undo, a protected subwindow of
an authored crop, forced breaks and the changed six-page tail. The
publication test creates a three-color PNG in memory. Compare the
wide view to a protected green center by sampling the same seven
page coordinates in the CPU, SVG and two PDF views of each state.
The PDF resource retains all 900 × 300 source pixels. The alt text,
marked content and caption belong to the same figure.

```sh
# From the repository root, with the CLI's resvg test dependency
# and the PDF inspection tools used by the comic publication tests.
dir=$(mktemp -d)
export POSTEXT_PROTECTED_CAPTURE="$dir"
cargo test --manifest-path rust/Cargo.toml --locked --all-features -p postext-engine --test picture_growth
node rust/migration/comics/drawing-svg.mjs "$dir" --protected
python3 -B rust/migration/composed/protected-publication.py "$dir"
for f in ua1 2u ua2 4
do
  case "$f" in ua1|2u) name=ua1 ;; *) name=ua2 ;; esac
  verapdf --format text --flavour "$f" "$dir"/*/"$name.pdf"
done
```

All 56 pixel probes, four caption and alternative checks and eight
veraPDF inspections passed. The probes check the crop and semantic
ownership. They do not compare whole-page rasterization.

### Advanced heading use in projects (#2617)

The [isolated inventory](results/heading-uses-isolated.json) records the number of page
openers, inline overlays and unmeasured font requests per enabled archive,
in that order. The capture digest covers every path, original archive
digest, declared kinds, resolved page, column, style, source range,
reservation height, primitive kinds, missing face reports and
convergence flag. The two original engines produced byte-identical
records. Files with the same content at different paths count as
separate examples. Only the default locale of each archive is built.

Of 602 tracked archives, 429 enable an advanced design on a numbered
level or a named heading. They declare 340 level and 518 named designs.
606 specify a minimum height. All 429 use at least one such slot in the
original build. The 511 chapter documents cover 3,060 sheets. There
are 464 page openers and 1,057 inline overlays, with 4,262 text
elements, 1,013 boxes, 710 rules and 571 images. Two more slots are
synthesized defaults. The checker counts those separately.

This is a usage census. The 132-face [profile](composed/named-faces.json)
covers every requested measurement in 61 archives with 179 advanced
slots. At least one family was reported unmeasured in each of the
other 368 archives. A report applies to the whole archive. It cannot
identify a particular missing glyph or title. Both original hosts
reported unresolved pagination for chapter 0 of the Spanish exam paper.
The survey leaves optional math and music engines inactive. The hosts
also warned about missing Arabic hyphenation patterns. Keep these
outcomes visible when selecting smaller, fully provisioned controls.

From the repository root, use the compiled modules and Node add-on
from the [placement probes](BENCHMARKS.md#panel-placement-probes-2607).
Set `POSTEXT_NAMED_FONTS` to the directory verified by
[prepare-named](composed/prepare-named.mjs). No fonts are fetched by
the capture. Only run it on the versioned local fixtures.

```sh
d=$(mktemp -d)
git ls-files -z -- '*.postext' > "$d/files"
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/openers/survey.mjs \
    < "$d/files" > "$d/$host.jsonl"
done
python3 -B rust/migration/openers/survey.py "$d/wasm.jsonl" "$d/native.jsonl" \
  --check rust/migration/results/heading-uses.json
```

### Isolated font coverage (#2617)

The [first run](results/heading-uses.json) reused each host for all
archives. A new measurement cache per book did not isolate the font
callback. The two byte-identical copies of the guide reported different
families. The first recorded `31.25px Comic Neue` and `75px Bangers`,
the second none. Both now report both. Reopening **each archive** in a
fresh process, with identical font bytes, yields another byte-identical
pair of traces across hosts. [The comparison](openers/survey.py)
requires equality for duplicate archive bytes and pins the shared trace.
Only the list of missing measurements changes. It gains 693 entries
across 74 files, including 24 formerly counted as complete. Use 61
archives and 179 advanced slots for coverage. The shared run's 85 and
271 are superseded. These processes belong only to the 1.x test driver.

```sh
# Continue with the same files, modules, fonts and addon as above.
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" python3 -B rust/migration/openers/isolated.py \
    < "$d/files" > "$d/isolated-$host.jsonl"
done
python3 -B rust/migration/openers/survey.py "$d/isolated-wasm.jsonl" "$d/isolated-native.jsonl" \
  --prior "$d/wasm.jsonl" --check rust/migration/results/heading-uses-isolated.json
```

Repeat the [smaller controls](BENCHMARKS.md#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
in a clean process for every revision. Each of the 234 revisions
converges and matches its frozen projection without an unmeasured
font on either host. This includes chapter 10 of the guide in
isolation. Other chapters can request different fonts.

```sh
# Use out from the mixed, design and recover controls.
for host in wasm native
do
  for group in mixed design recover
  do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" python3 -B rust/migration/openers/isolated.py \
      --verify "$out/$group/$host"
  done > "$out/isolated-$host"
done
cmp "$out/isolated-wasm" "$out/isolated-native"
echo "4b834faeb988afe9593f208d5d2d6e297be949c135f346a549adc62491ca132b  $out/isolated-wasm" | shasum -a 256 -c -
```

### Ordinary pages and design reservations before migration (#2614, #2617, #2618)

The [new controls](BENCHMARKS.md#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
retain the composed-page references unchanged. The two original
hosts agree on inputs and outputs. The two direct builds also agree
with one another. All measurements used registered files. No family
was reported unmeasured. Every control includes the original and a
retained insertion, with separate UTF-16 and UTF-8 positions.

- [Mixed sheets](results/heading-mixed-before.json) include all
  13 inputs in the 61-case set with at least one ordinary page.
  Six are real books whose ordinary page is initially blank.
  Six additional `tail/` derivatives put prose after their final
  frames. All 38 states retain page labels, the composed flag and
  ordinary columns. Across 82 ordinary pages the original has 716
  paragraph or list lines and 36 headings. The source and line text
  agree in 34 states. The exceptions are both states of both copies
  of guide chapter 10. Only 25 states agree on body geometry, 35
  on the sequence of pages and six on all recorded fields.
- [Designed headings](openers/cases.mjs) exercise numbered levels,
  named styles, automatic and minimum heights, a moving bottom edge,
  non-reserving artwork, empty slots, lead and summary attributes,
  missing fields, rules, links, bitmaps, cut text, parity, forward
  references, alignment, column changes and page breaks. Among
  [84 states](results/heading-design-before.json), 80 slots use an
  advanced design and two use a synthesized default. There are 36
  page openers and 46 inline overlays. Body text and its source
  ranges agree in all 84 states. Heights agree in 31, body placement
  in 29 and all fields in two. The four states with equal artwork
  have no slot. The native control does not yet expose artwork.
- [Page recovery](openers/recover.mjs) covers an unknown template,
  a cycle in template inheritance, a page without a flow frame and
  a valid flow frame. The 14 variants include empty, adjacent and
  final pages, prior and subsequent prose, an explicit break, a
  nested callout, a frame assignment, overflow and columns.
  [The 112 states](results/heading-recover-before.json) agree on
  49 page sequences, 47 body placements and three full projections.
  In the first two groups an opening fence can incorrectly join the
  previous page. Loose content can also absorb following text.
  A valid flow page retains its neighbours. The two-column cut
  immediately before it is still missing.

Each result records the input and result digests and the affected
fields per case and revision. The checker identifies the first
difference in each field. A changed array length counts as a
structural difference. Replaying retains both complete arrays.
The line projection uses top-level column paragraphs and list items
and the ordinary lines of headings, separately from their slots.
It excludes a distinct initial, generated markers, child fragments
inside a native callout, frame contents, running furniture and
annotations. The original host flattens the unstyled callout's
paragraph into the column in six recovery states. The resulting
line-count discrepancy does not prove that the paragraph was lost.
The raw warning field compares the original document's optional
`warnings` to native snapshot diagnostic codes. Some original
checks run in a separate validation pass. Keep these differences
visible without suppressing a native diagnostic or inferring
preflight parity. The direct transition independently requires
the entire fresh and retained diagnostic lists to agree.

### Recovered prose keeps its own pages (#2618)

Repeat the [mixed and recovery matrices](BENCHMARKS.md#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618).
The original [block dispatcher](../../packages/postext/src/pipeline/build/pass/blocks/blockDispatch.ts)
closes a flow segment when entering an unresolved template and before
the first block after it. The native [measurement pass](../crates/engine/src/layout/measure.rs)
now retains those boundaries. A [placed sheet](../crates/engine/src/layout/flow/fixed.rs)
also closes unassigned text before returning to ordinary prose.
A fence can advance the cursor without demanding an extra physical sheet.
The [tests](../crates/engine/tests/fixed_recovery.rs) check a final
page at the configured limit, empty, adjacent and cyclic templates,
an explicit separator, two consecutive undo and redo cycles, and
two columns on both sides of a sheet.

An explicit manual separator still freezes the preceding columns.
A composed page closes that band. If an unobstructed band is already
within one line of level, [cutting its columns](../../packages/postext/src/pipeline/build/pass/bands.ts)
after placement keeps the occupied height under each painted line.
On the default 300 dpi page, the first column retains 50 px while
the untouched neighbour gets (236.22047244094486 + 49.99999999999999)
− 236.22047244094486 = 49.99999999999997 px. Applying that smaller
height before the first placement had moved even the first baseline.
The native [solver](../crates/engine/src/layout/flow/balance.rs)
now distinguishes the two operations. Local page reflow and full
composition also use the same remaining-space arithmetic.

[The recovery replay](results/heading-recover-direct.json) preserves
all 112 page sequences, all 266 column rectangles and occupied depths,
and 106 complete body traces. Six states expose the child paragraph
of a callout at the original column level. The [1.x commit](../../packages/postext/src/pipeline/build/pass/callouts/calloutCommit.ts)
adds the children to the column separately from their frame. Rust
records the parent and the column. The original top-level adapter
excludes those children. Keep its result, then replay every input
with descendants and a separate [slot validation](openers/validation.mjs).

```sh
# Use out, target and the font and module variables from the original run.
d="$out/recover"
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/openers/validation.mjs \
    < "$d/$host/mixed-inputs.jsonl" > "$d/slots-$host"
done
cmp "$d/slots-wasm" "$d/slots-native"
python3 -B rust/migration/openers/nested.py "$d" --emit > "$d/all-input"
env PATH="" "$target/release/examples/comic_dialogue" --named "$POSTEXT_NAMED_FONTS" --smoke \
  < "$d/all-input" > "$d/all-native"
node rust/migration/comics/wasm.mjs "$target/wasm32-unknown-unknown/release/examples/comic_dialogue.wasm" \
  --named < "$d/all-input" > "$d/all-wasm"
python3 -B rust/migration/openers/nested.py "$d" "$d/all-native" "$d/all-wasm" "$d/slots-wasm"
```

[The check](openers/nested.py) verifies the two addition orders
without an epsilon. All six lines have identical text, UTF-16 ranges,
baseline, vertical position, width, height and hyphen flag. The
[original shift](../../packages/postext/src/pipeline/callouts/calloutLayout/geometry.ts)
adds the frame origin to the local inset plus indentation. The
[native callout](../crates/engine/src/layout/inset.rs) first places
the inset on the page and then positions the line within it. These
produce x 252.16535433070862 and 252.16535433070865 respectively.
The public slot validator and direct snapshots agree on all 68
diagnostic codes and source intervals. The native frame solver
additionally reports `frame-overflow` at 44..653 and `raggedLine`
at 44..76 on both revisions of the overset story. The slot validator
does not measure text. Neither code is removed from the comparison.

### Standalone chapters with designed headings (#2617)

[Extract](openers/projects.mjs) all default-language chapters
with an advanced heading on an ordinary page from the 61 archives
with complete isolated heading coverage. Preserve archive paths,
chapter indices, configuration, resource bytes and Markdown. Drop
only the synthetic resource creation and update timestamps that
the reader generates at import. Insert `2 ` after the first such
heading's ATX marker and check the position independently in bytes
and UTF-16. The 71 chapters have 275 ordinary pages, 179 designed
headings, 516 text elements, 117 boxes, 102 rules and 48 images
before editing. This tests each chapter as a separate document.
Book numbering and convergence across chapters have their own
controls. Formulae here use the host's default placeholder path.

The [pre-change report](results/heading-projects-before.json)
requires identity within each pair of hosts. Of 142 states, the
two implementations agree on all heading source spans in 138,
ordinary heading lines in 50, column frames in 92, body line text
in 36 and body source ranges in 32. No state agrees on every
heading height, reserved rectangle, painted element or body line
position. Preserve the 142 records of differences alongside the
reference digests. A missing slot counts as a difference.

Use [the four paths](BENCHMARKS.md#standalone-heading-chapters-before-native-placement-2617)
and then run each revision once more in its own process. Both
original hosts converged without an unmeasured family and produced
the same control as in the multi-chapter capture for each state.

```sh
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" python3 -B rust/migration/openers/isolated.py \
    --verify "$out/projects/$host" > "$out/projects/isolated-$host"
done
cmp "$out/projects/isolated-wasm" "$out/projects/isolated-native"
echo "299adc4f721ca8ef434a5a76cac86e3031abe3400bafab73b4f7cfe0db95e79d  $out/projects/isolated-wasm" | shasum -a 256 -c -
```

### Physical trims and heading claims (#2620, #2617)

The [preset cases](openers/trims.mjs) read the fourteen names from
the compiled 1.x defaults and include `custom`. Exercise a single
column, either factory dimension specified separately, two explicit
point dimensions, and two columns at another resolution. Insert
a word into running prose after an ordinary heading. Before the
change, only 46 of 150 states agree on all column frames and 78
on body text. All agree on the heading lines. Even with both
dimensions specified, absolute body line positions can differ.
For instance `trim/11x17/both` puts the first line at y
61.33333333333337 in 1.x and 61.333333333333336 in Rust. The
[placement loop](../../packages/postext/src/pipeline/blocks/placement.ts)
subtracts remaining space from column height each time.

The [limits group](openers/cases.mjs) compares column and page
headings in single and double columns. Test a reservation with
room below, a bottom margin that crosses the foot on snap,
an exact fit, an oversized minimum, a fixed box reaching off
the sheet, a non-reserving box, unsnapped spacing and a text line
below the trim. Across 64 states the original heading lines all
agree with the unmodified engine. Only eight heading heights and
six body placements agree. The baseline has no visible native slot.

Use [the baseline commands](BENCHMARKS.md#physical-trims-and-heading-claims-before-placement-2620-2617)
to reproduce both groups. The original host pairs and direct target
pairs agree separately. All four outputs remain subject to exact
comparison including the final floating-point bit.

### Preset resolution through opening and export (#2620)

The [before record](results/trim-inventory-before.json) preserves
all 57 divergent selections from 23 paths. With [the shared table](../crates/engine/src/style/trim.rs),
all 2,445 editions from 602 archives and 11 directories agree on
file, requested and selected locale, chapter count, preset, dpi and
both physical dimensions. The two original hosts also match byte
for byte. This step resolves styles without opening a font.

```sh
# Use the compiled 1.x packages and POSTEXT_NATIVE_PATH as above.
out=$(mktemp -d)
python3 -B rust/migration/project-cases.py > "$out/cases"
for host in wasm native
do
  POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node rust/migration/project-host.mjs --trims \
    < "$out/cases" > "$out/$host"
done
(cd rust && cargo build --locked --no-default-features -p postext-engine --example project_probe)
env PATH="" "${CARGO_TARGET_DIR:-$PWD/rust/target}/debug/examples/project_probe" --trims \
  < "$out/cases" > "$out/direct"
python3 -B rust/migration/openers/trim-inventory.py "$out/wasm" "$out/native" "$out/direct" \
  --before rust/migration/results/trim-inventory-before.json --require
```

Use e04d3f73e with only the new probe adapters and `--check` in
place of `--before`, omitting `--require`, to replay the prior
counts. Use separate Cargo target directories for independent
source trees. A cached binary built from a different source tree
with the same package name and version can survive an incremental
build when their targets are shared.

In [the four-path placement check](results/heading-trims-preset.json),
all 150 states agree on all heading data, body text and ranges,
page labels, column frames and warnings. Resolve the 12 consumed
heights, 489 baselines and 486 y values separately in #2621.
The maximum absolute displacement is 2.984279490192421e-13 px.

Replaying the standalone headings with this change alone affects
the six states of the three Cyrillic specimens. Their first frame
width grows from 826.771653543307 to 1033.4645669291338 px. The
unchanged English-path input goes from 109 body lines to 92. The
Spanish and Russian paths go from 110 to 92. The original host
places 165. All three are seven pages in the direct build against
four in 1.x, with no change in native diagnostics. These counts
precede the slot work in #2617. The other 136 states are unchanged.

[Style tests](../crates/engine/tests/style.rs) cover the fourteen
names and custom at all four combinations of supplied dimensions.
[The edition test](../crates/engine/tests/project.rs) retains an
inherited width, reopens the other language and checks saved bytes.
[The template tests](../crates/engine/tests/fixed_templates.rs)
verify each sheet independently and inspect exported geometry.

### Placed heading labels before substitution (#2617)

The [labels group](openers/cases.mjs) covers both revisions of
82 chapters with known faces. Test left, center and right alignment,
intrinsic and filled widths, positive and negative tracking, four
independent insets, baselines within fixed-height boxes, upper and
lower Roman and alphabetic counters, implicit decimal counters,
unnumbered headings, chapter identity, and four editable front
matter fields. The active teacher edition supplies another label.
The rule cases include offsets along the previous element's top
and bottom. The unsupported edge `after` in `beside` exercises
the original top-left fallback. It does not cover `right-of`.

[At 706616c27](results/heading-labels-before.json), the originals
contain 76 openers, 100 overlays, 176 text elements and 36 rules.
The Rust and bare WASM builds agree with one another but omit all
slots. Both have the right ordinary heading lines in 158 states,
height in 98, page labels and count in 160 and body text and ranges
in all 164. Only 64 match body placement. Verify the input and
original geometry digests with [the same benchmark](BENCHMARKS.md#heading-labels-before-substitution-2617).

### Column arithmetic, grid rows and released pictures (#2621)

[Repeat the placement runs](BENCHMARKS.md#physical-column-debits-2621).
The [trim comparison](results/heading-trims-direct.json) is exact
for 150 states, including all 521 body lines and 180 column frames.
The six affected states derived from `illustrated-timeline-spread`
also match. The [mixed group](results/heading-mixed-placed.json)
moves from 22 to 28 exact states out of 38. Direct diagnostics
still include `spreadMismatch`, `templateUnknown` and `slotEmpty`
in the two revisions of each invalid case. The four remaining
guide states include page-wide heading designs and loose paragraph
balancing (#2617 and #2619). This measurement isolates the column
change from those features.

[All 16 section states](results/composed/float-growth-sections-placed.json)
now agree across both 1.x paths and the two Rust targets. The
[previous projection](results/composed/float-growth-sections-direct.json)
recorded 422 differing body fields, 58 column fields and 64 inline
picture fields. No epsilon is used. Compare 100 sheets, 200
columns, 936 text blocks, 128 figures and 128 legends, including
the original and the insertion beside the fourth declaration.
A foot picture can become eligible partway through a column.
On page index 4 in `sections/bottom/safe` the first two blocks
consume space in a 2362.2047244094488 px column. The third sees
1703.346456692913 px. The following heading begins at
1661.2204724409448 px and consumes 124.99999999999977 px. An
early debit changes both numbers. The [retained test](../crates/engine/tests/picture_growth.rs)
also verifies exact used depth, the two closing frames, fresh
composition after insertion and restoration after undo.

The smaller 91 picture controls keep their previous raw results,
including the unresolved caption positions. The 154 strip and 47
book controls still match. The single drawing displacement in
`comic-double-spread/content.en.md` remains. All 49 composed
comparison reports retain their previous results. Of 2,824 layout
inputs only `flow-parts`, `flow-open-part` and `flow-author` changed
their raw coordinates. In the contents projection all 23 changed
values with a matching expected field now agree. The additional
flattened page rows repeat nine line origins and four matching
marker rows. The last changed origin belongs to the ordinary
heading “Morning”, at y 915.3871391076113 in both the original
builder and direct placement. The separate 61 object records
remain identical. Fixed text frames use their existing placement
and transforms.

[Source and paint checks](../crates/engine/tests/edits.rs) exercise
a fractional origin, edit and undo. The public shaped row can be
shared by multiple placements. Read `PlacedLine::baseline` for its
physical position, including the paragraph-local correction.

### Authored text in heading slots before placement (#2617)

The [88 short chapters](openers/cases.mjs) in `--titles` cover page-wide
and column-local artwork. A named style sets a title, an attribute,
or both, with explicit breaks, touching delimiters, italic and bold
spans, escapes, spare spaces, non-BMP characters, tracked Japanese
text, alignment and five overflow modes. Each input changes once at
a checked byte and UTF-16 boundary in the title or the attribute.
Both original hosts resolve the same registered faces. A font that
lacks a particular glyph can still be resolved.

At d349caafd, [the native and bare results](results/heading-titles-before.json)
preserve the body text and source ranges in all 176 states, the
ordinary heading lines in 120 and body placement in 25. All 176
designed slots are missing, including 352 text labels. A forced
break in a heading can separate two lines on the page even when
the ordinary reading joins those words. Attribute escapes and title
breaks have different syntax. Compare each reading, the source of
each element and the final footprint separately. The projection
records line text, offset, baseline and width. Its agreement alone
cannot certify styled glyphs or fallback coverage.

### Consecutive title breaks before mapping (#2623)

[These 80 inputs](openers/cases.mjs) expand eight adjacent-break
cases from the [authored title run](#authored-text-in-heading-slots-before-placement-2617).
Each chapter contains a named title. Test two and three consecutive
breaks with and without intervening spaces. Vary emphasis, wraps,
non-BMP text, repeated groups, a single break elsewhere in the title,
column versus page design and an edit before the group. The raw title
ends immediately before the space that opens its attribute list. Count
that boundary in UTF-16 on both versions of each input.

Both original hosts [agree](results/heading-breaks-before.json).
They cut the last line, heading and slot owner short in **112 of 160**
states. Of the 112, 34 lose one code unit, 42 lose two, 20 lose three,
14 lose four and two lose five. The title field itself remains mapped
to the final letter. Emphasis next to the separator can keep both
spaces visible and the source complete. Check those cases alongside
the ordinary single break. Keep the captured spelling and geometry
when restoring the missing offsets.

### The final letter after a collapsed break (#2623)

The 1.x source walker counts a repeated title separator as unprinted
only when the line omitted it. Consecutive separators between lines
advance to the next visible letter. An italic or bold run can print
both spaces, in which case both keep their own positions. The title
field follows the visible characters independently of the heading's
complete interval and closing Markdown markers. The editing layout
retains its own handling of authored breaks.

The two original hosts now reach the authored ends in all 160
[break states](results/heading-breaks-sources.json). Alongside 112
restored intervals, 32 mirrored titles regain missing spaces. For
example “thehidden harbour” reads “the hidden harbour” after wrapping.
Four of those titles occupy three rows instead of two. Their label
height grows from 30 to 45 px. The reservation, body, ordinary printed
lines, columns, page sequence, ink and warnings remain unchanged.
The separate [176 title states](results/heading-titles-sources.json)
change eight final boundaries and no paint. Preserve both original
files. The native controls in this comparison use the pre-opener
binary unchanged, so their results retain both original digests.

Reproduce the two groups with [the same host procedure](BENCHMARKS.md#adjacent-title-separators-before-source-repair-2623)
using the 1.x package from 518d24719 for `old` and this source
repair for `new`. Add `--verify-breaks` to the `--breaks` capture of
the repaired hosts. It checks every non-space UTF-16 unit against
the author text, including both halves of a supplementary character.
[Compare the four directories](openers/breaks.py) with the command
below. The four committed reference hashes are mandatory.

```sh
python3 -B rust/migration/openers/breaks.py \
  "$old/breaks" "$new/breaks" "$old/titles" "$new/titles"
```

[Source and selection tests](../../packages/postext/src/__tests__/geometry/unprintedSource.test.ts)
check CRLF, wrapping, emphasis, selection geometry and the per-character
display list. [Band selection](../../packages/postext/src/__tests__/geometry/caretDesignTitle.test.ts)
checks the last letter after the ordinary line has wrapped.

### Short columns after an opener (#2625)

The [100 chapters](openers/cases.mjs) in `--short` exercise one to
five columns. Each heading reserves a page-wide design. Vary grid
placement, a manual page break, available depth around the foot,
short and long paragraphs and enabled or disabled widow and orphan
rules. Keep a full-height control. Compare the same inputs after a
title edit. Both original hosts agree on 336 pages, 990 columns,
200 openers and 728 ordinary lines. The direct [starting point](results/heading-short-before.json)
preserves every ordinary title line and title source interval but
omits the 200 designs.

In the two-column one-line case the title uses 444 of 460 px. A
16 px remainder cannot accept the first two 12 px lines. With
protection on, all three lines belong to the next page. In the
unsnapped case the visible frame can start at the next grid line
even when the first body baseline is measured from the unrounded
foot. Check both rectangles and the actual line placements.

### Placed heading bands and source ownership (#2617, #2623)

The [native tests](../crates/engine/tests/heading_bands.rs) read
the same physical heading through the VDT, the display list and
the position APIs. They cover ordinary lines hidden by the design,
authored line breaks and faces, sources in UTF-8 and UTF-16, a
printed attribute beyond the title range, a front matter title,
one default span with no enabled artwork, a protected crop, forward
references, cyclic and dangling anchors, conflict diagnostics,
named styles, alternating pages and a folio total changed by a
later edit. The inserted paragraph and its removal each agree with
clean composition. A bleed panel remains visible in a region
outside the body. The text is painted once.

The [short-column intermediate](results/heading-short-placed.json)
matches every heading, slot, ordinary heading measurement, body
string, source interval and warning in 200 states. The direct
engines agree. The reference puts body lines in different positions
in 26 states, has different column frames in 48 and a different
page sequence in 16. The union is 50 states (#2625).

Repeat the [mixed replay](BENCHMARKS.md#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
in smoke mode with `design labels titles breaks limits mixed recover projects`.
For `titles` and `breaks` use the `-sources.json` controls after
#2623. Before changing the short-column rule, both direct builds
agree with one another across all these groups. Counts below
require equality of the complete recorded projection with 1.x.

| Group | Exact states | Remaining evidence |
| --- | ---: | --- |
| design | 84 / 84 | All measured variants agree |
| labels | 152 / 164 | Twelve content-in-configuration reports use a different warning channel |
| titles | 152 / 176 | Ordinary text fallback and missing glyphs, plus fractional coordinate differences |
| breaks | 144 / 160 | Sixteen missing-glyph reports in the emoji cases |
| limits | 60 / 64 | Short columns |
| mixed | 28 / 38 | The guide reserves 1,495 px, subsequent line fitting still diverges |
| recover | 48 / 112 | Recovered body and opener projections still differ |
| projects | 6 / 142 | 358 reference slots, 74 states agree on all slots, 106 on reservations |

Keep the underlying chapter controls. Two correct headings on the
same page cannot establish parity for the text that follows them.
The archive test uses the same restricted resource inputs as its
baseline. Missing resources, named styles, split column streams,
page-relative positions and alternate fonts still need investigation.
The projection does not test publication tags, raster output,
accessible text export or arbitrary independent custom fields.

### Short-column recovery below designed titles (#2625)

The kernel now bypasses the emergency split in an empty frame
shortened by more than one baseline. Four such moves belong to one
block. The next frame may force a cut if a line fits. A full-height
empty column and a reservation of exactly one grid line retain the
ordinary emergency rule. A zero-height reservation cannot emit an
empty line. The first column holds the spanning title. It consumes
none of the four empty-column moves.

The visible heads of the other columns follow the next page-grid
line, capped at the foot. A body line retains its independent origin.
For example, after a 425 px unsnapped heading in a 440 px frame,
the other four column heads are at 432 px. A 12 px line allowed
to start at 425 px consumes 5 px of that visible frame. The
[integration test](../crates/engine/tests/heading_bands.rs) checks
both protected and free lines and replays an edit against a clean book.
The [kernel tests](../crates/layout/src/paginate.rs) cover the limit,
emergency cut and sparse frame sequences.

Both direct builds agree exactly with both original hosts in
[200 short states](results/heading-short-direct.json) and
[64 limit states](results/heading-limits-direct.json). This removes
the previous 50 and four differences. Rebuilt 1.x WASM and Node
hosts reproduce the two input and control digests. Both pass 12,230
package tests with 12 skipped. The other seven opener group counts
remain as [reported above](#placed-heading-bands-and-source-ownership-2617-2623).
The 49 composed suites retain their report results relative to
d349caafd. Raw changes in the bound and named streams are confined
to the two copies of guide chapter 10 affected by #2617.
A separate replay matched the 3,446 illustration controls and all
900 stills. The stills include 112 reported overflows. Keep the
[separate publication issue](https://github.com/drnachio/postext/issues/2627)
open even where all columns agree.

### Opening a new band later on the page (#2626)

The [initial run](results/heading-middle-before.json) at 836274f2d
covers 192 chapters before and after extending a heading. Use
`--middle` for levels and named styles, one to four columns, default
and designed headings, one to three successive openings, two sides
of the minimum-depth test, margins on and off the grid, balanced
and unbalanced prose, overflow and real page breaks. The 1.x hosts
agree on 534 pages, 2,054 columns, 6,472 body lines, 184 opening
slots and 280 overlays. Direct Rust and bare WASM agree with one
another. All 384 states retain the body text, source intervals
and warnings. Only 76 match the whole projection. Two have a
different page sequence.

Compare the previous bottom and the next top separately. With
`spanBreak: false` a cut can be accepted before keep-with-next
moves the title to another page. The empty band left in that case
has its own position in the reference VDT. When the initial fit
test fails, the previous band remains open until the page foot.
[Decision 260](DECISIONS.md#260--let-a-later-title-open-a-band-without-losing-the-previous-foot-2626)
records the distinction.

### Two sides of a mid-page cut (#2626)

The [direct replay](results/heading-middle-direct.json) matches
both original builds on all 384 states, including all 464 heading
slots and 2,054 column records. The accepted cut and new column
origin are separate. A heading kept with a paragraph can leave
an empty receiver after the cut. The [integration tests](../crates/engine/tests/heading_bands.rs)
reconstruct that sequence, move the heading to page zero, undo
the change and compare both revisions with a clean book. Three
successive titles exercise public band numbers, reference destinations
and cursor geometry from one to four columns.

The 200 short, 64 limit and 84 basic design controls stay exact.
The six other opener group counts are unchanged. Replaying all 49
composed suites against 836274f2d changed no raw case. The nested
112-state check still verifies its 68 slot reports, six inset
addition orders and two extra diagnostics on both overflow states.
The short paragraphs after each title in this group do not cover
a run of lower-level headings or a callout kept with that title.

### Title keeps, inset children and pending figures (#2626)

The [keepers baseline](results/heading-keepers-before.json) at
240e7b399 compares 144 inputs before and after extending the
title. It covers one to three columns, balanced and free endings,
three remaining depths, a short heading, a wrapping one, a run of
three, explicit space, kept or splittable insets and top, bottom
and inline figures. Include children in both projections from the
outset. All 4,968 body lines agree in text and source across the
four builds. Both original hosts agree with each other, as do
Rust and bare WASM. The complete projection agrees in 92/288
states between the two pairs. All 288 original warning lists are
empty. Direct reports retain their source ranges, including twelve
frame-overflow cases and five float-convergence cases.

The first run exposes three different effects. A short band can
fit its page-wide title without the heading or the box kept with
it. A title followed by a heading can finish between grid lines,
so the next heading must snap relative to the column. A title
that does move can leave some of the intervening spacing in the
original column. The original host treats this spacing separately
from the removed heading rectangles. Keep every observed coordinate,
including fractional positions of child text.

## Check the contents of a published title (#2627, #2628)

[One source](openers/publication.json) carries a first-page heading
with a forward target, a linked attribute, furniture, a rule and one
content illustration. There is a return link on page two. Supply the same
EB Garamond file for every requested weight and alias and the corpus
lamp for both spans. Use Node 24, the built workspace packages, a matching
native addon, Rust 1.99, the bare wasm32 target and Python with PyMuPDF
1.27.2.3. From the repository root, for the captured baseline checkout,
run the following with a fresh output directory and `POSTEXT_NATIVE_PATH`
pointing to the addon. Omit `--smoke` on the four producers for timing.

```sh
set -eu
d=$(mktemp -d)
export POSTEXT_THREADS=1
for host in wasm native
do
  POSTEXT_ENGINE="$host" node rust/migration/openers/publication.mjs "$d/$host" --smoke
done
(
  cd rust
  cargo test --locked -p postext-engine --all-features --test heading_publication
  cargo build --locked --release -p postext-engine --features pdf,raster --example title_publication
  cargo build --locked --release -p postext-engine --features pdf,raster --example title_publication --target wasm32-unknown-unknown
  target_dir=${CARGO_TARGET_DIR:-target}
  env PATH="" "$target_dir/release/examples/title_publication" "$d/direct" --smoke
  node migration/openers/publication-wasm.mjs "$target_dir/wasm32-unknown-unknown/release/examples/title_publication.wasm" "$d/bare" --smoke
  python3 -B migration/openers/publication.py "$d" "$d/direct" --bare "$d/bare" --check migration/results/heading-publication-before.json
)
```

The two original hosts agree on ten files and the two Rust targets on
24 files byte for byte. No imports exist in the WebAssembly example. The
test harness copies and saves bytes outside the measured interval. The
native executable can use files for the captured results. The engine
only receives in-memory inputs and returns bytes. Keep the original
source and the original host digests pinned with `--before`. A timed run
can write a **new** record with `--output`.

The [independent inspection](openers/publication.py) follows structure
children from the PDF catalog, checks physical word and picture boxes
to four decimal places, typed destinations, outlines and extraction,
skips hidden artwork when reading markup and examines both XML text
and image assets in editable archives. The first page in the native
baseline matches the physical words and picture, outline and page-two
return link. Both link annotations, their structure and the Figure
alternative are missing. Reflow loses *Cape Verde* and *Brass lantern*.
Both fixed readers keep the lead and lose both actions and the accessible
picture. All eight veraPDF passes (UA-1, 2u, UA-2, 4) and four EPUBCheck
5.4.0 passes are green even in this state. These validators establish
format conformance only within the tested profiles.

### Resolved destinations and reading order (#2627)

[New evidence](results/heading-publication-direct.json) preserves
the reference files and [original measurements](results/heading-publication-before.json)
from `c8756d98c`. In the commands above use the revised executable,
module and checkout. Replace the final comparison with the following
from `rust/`, using the same temporary directory.

```sh
python3 -B migration/openers/publication.py "$d" "$d/direct" --bare "$d/bare" \
  --before migration/results/heading-publication-before.json \
  --check migration/results/heading-publication-direct.json --require
for profile in ua1 ua2 2u 4
do
  case "$profile" in
    ua1|2u) file=ua1 ;;
    *) file=ua2 ;;
  esac
  verapdf --format text --flavour "$profile" "$d/direct"/*/"$file.pdf"
done
for file in "$d/direct"/*/*.epub
do
  epubcheck --locale en "$file"
done
```

The strict check rejects the old Rust files. Both spans now match the
reference on all recorded fields of the ten common outputs. In each
PDF the two reachable Link children of H1 contain marked content and
own the actual annotations through OBJR. The displayed rectangles are
[20,20,116,35] and [20,38,116,53] in top-left points. The first targets
page two. The second URL ends in `/lantern`. Their names are *First light*
and *Cape Verde*. The content figure carries *Brass lantern*. Text, word
and image rectangles, the return link, structure order and outline
match. All eight veraPDF 1.28.0 and four EPUBCheck 5.4.0 checks passed.

The fixed EPUB has reciprocal, resolvable spine anchors. Reflow contains
one metadata value and the actual unmodified PNG. The standalone SVG
can follow the external action. A reference to a different sheet has
no target in this one-sheet document. The two Rust targets agree on
all 24 files. Both native PNGs retain their original bytes. Comparisons
against 1.x cover selected observations. The two writers produce different byte streams.

`heading_publication.rs` also covers inherited, missing and forbidden
destinations, same-sheet SVG anchors, multiline actions, PDF/X-4 without
annotations, decorative and undescribed figures, repeated plates, title
fragments, composite attributes, emphasis and a retained URL edit with
a full build and undo across six formats. Word and IDML files here remain
the independent pre-change controls for #2628.

## Review old heading maps (#2629)

Keep the original sample, input digests and pre-change outcomes.
`openers/preview/facsimile.docx` is a synthetic two-page document,
without external content. The reference producers use the same local
measurements and document inputs as `openers/publication.mjs`. Use the
built packages and set `POSTEXT_NATIVE_PATH` to the matching addon.
Run in `rust/`, with the same tool versions as the publication test.

```sh
set -eu
d=$(mktemp -d)
export POSTEXT_THREADS=1
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/publication.mjs "$d/$h" --smoke --exchange
done
python3 -B migration/openers/review.py "$d" "$d" "$d/edits" --preview
cargo build --locked --release -p postext-engine --features pdf,raster --example title_review
cargo build --locked --release -p postext-engine --features pdf,raster --example title_review --target wasm32-unknown-unknown
t=${CARGO_TARGET_DIR:-target}
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/review.mjs "$d/edits" "$h" --smoke > "$d/edits/$h.jsonl"
done
env PATH="" "$t/release/examples/title_review" "$d/edits" --smoke > "$d/edits/direct.jsonl"
node migration/openers/review.mjs "$d/edits" bare "$t/wasm32-unknown-unknown/release/examples/title_review.wasm" --smoke > "$d/edits/bare.jsonl"
python3 -B migration/openers/review-evidence.py "$d/edits" --check migration/results/heading-review-before.json
```

Remove `--smoke` from the review runners to time. Use `--output` with
a fresh path to record. The control edits only Word text nodes and
keeps the original source, relationships, export map and bookmark ids.
There are seven cases per file including an unchanged review and a
neighboring paragraph edit. All 14 original writer cases agree in
the original and Rust readers. Across the remaining 14 inputs the two
readers disagree on eight resulting chapters. In particular, changing
only *Navigation* to *Orienteering* produces *Orienteeringt* in JS and
*First ligghteer* in Rust. Both results are wrong. The fault counts in
the baseline include two previously successful title-only edits per
reader that fail the new conservative rejection policy. The conformance
gate covers preservation of unrelated edits as well as preventing an
unverified assignment.
Run the protected readers with the same commands, replacing the last
invocation with

```sh
p=migration/results/heading-review
python3 -B migration/openers/review-evidence.py "$d/edits" --before "$p-before.json" --check "$p-protected.json" --require
```

The [protected results](results/heading-review-protected.json) match
all 28 expected chapters, change lists with their source coordinates,
rejection reasons and change flags. All ten affected reports also carry
`docxAmbiguousHeading` in Rust. This is the only allowed report
difference. Rejections refer to an empty range at the start of the
suspect map. Independent paragraph edits are still applied. The same
guard covers other numbered facsimile headings with overlapping source
claims across lines or boxes. Repeated positions inside a single line,
adjacent intervals and disjoint intervals in visual order are allowed.
## Editable heading controls (#2628)

Use a fresh `d` and the build steps from heading publication and Word
review above. Add `--exchange` to `publication.mjs` on both hosts.
Run `title_publication` and `publication-wasm.mjs` as before. Use the
following checks from `rust/`, with the same environment and binaries
as #2629. The baseline uses the protected readers from `12d3a7807`.
Do not pass `--preview` to the exchange run.

```sh
p=migration/results/heading
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" --check "$p-exchange-before.json"
python3 -B migration/openers/review.py "$d" "$d/direct" "$d/edits"
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/review.mjs "$d/edits" "$h" --smoke > "$d/edits/$h.jsonl"
done
env PATH="" "$t/release/examples/title_review" "$d/edits" --smoke > "$d/edits/direct.jsonl"
node migration/openers/review.mjs "$d/edits" bare "$t/wasm32-unknown-unknown/release/examples/title_review.wasm" --smoke > "$d/edits/bare.jsonl"
python3 -B migration/openers/review-evidence.py "$d/edits" --exchange --check "$p-review-exchange-before.json"
```

Omit `--smoke` on all runners and replace `--check` by `--output`
with new paths for timed evidence. The two JS paths agree on all eight
files and the two Rust paths agree on all 26 including the independent
publication controls. All eight interchange inspections differ between
implementations. The direct flow files omit the lead in both modes and
the styled book also loses content art and the generated mark. The
facsimile merges fields and omits the illustration and rule. IDML merges
three separate labels into the body story. The two page frames have
different dimensions and an internal page target replaces two URL
fragments. The reference does not export the two designed actions in
these formats. Its ordinary body link is present in the two flow files
and IDML.

Ten of 72 intended reviews cannot be constructed from the native flow
outputs. Both readers return the same Markdown for all 62 available cases
but six authored edits are blocked in the ambiguous native facsimile.
All 16 report differences are retained. Ten concern decision 262 and
six concern generated labels in the original styled book. JS reports a
source-less rejection and Rust emits `docxGeneratedReview`. No change
to generated content should enter Markdown.
## Edit independent Word heading fields (#2630)

From the interchange control in `rust/`, prepare another input directory
and run the same four review commands, using `fields` in place of
`edits` in the paths. The original producers, the JS reader and the
two Rust targets are pinned before the fix at `fef24c244`.

```sh
python3 -B migration/openers/field-review.py "$d/fields" --prepare "$d" "$d/direct"
# Run the four review commands from #2628 with the new directory here.
p=migration/results/heading-field-review
python3 -B migration/openers/field-review.py "$d/fields" --check "$p-before.json"
```

For timing use the same commands without `--smoke` and `--output`
with a new path. Thirteen edits, two spans and three contracts give
78 inputs per reader. The [baseline](results/heading-field-review-before.json)
includes 36 incorrect chapters through JS, 48 through Rust and 20
differences between reports. For example, an insertion of *A* and a
space at the start of *Cape Verde* changes the end of *First light*
in both facsimile readers. Deleting the full lead in the styled book
and manuscript removes the rest of the heading line through JS. The
test requires a rejection for an added break or braces, verifies the
source of an unrelated body edit, and checks quoted and non-BMP text,
duplicate visible strings and simultaneous title and lead edits.
To check both readers after the change, use the same inputs and replace
the last command with

```sh
python3 -B migration/openers/field-review.py "$d/fields" --before "$p-before.json" --check "$p-protected.json" --require
```

The [protected results](results/heading-field-review-protected.json)
cover the same 78 cases. All expected chapters, flags, edit positions,
reasons and reports agree. The checked-in [released facsimile](openers/preview/original.docx)
is the exact page-wide control from 1.149.1. Both integration suites
also apply it to a newer chapter. Changing the property key or delimiter
produces a conflict even when the visible substring is unchanged.
For instance changing the outer quotes to single quotes while the
return introduces an apostrophe in *Cape d'Verde* used to close the
value early. Editing the title elsewhere, including changing its
UTF-16 length, still permits the lead correction. The two suites
also check deleting only the title, preserving its identifier and lead.
The older #2629 rejection policy and the uncorrected #2628 writer
failures still replay against their own separate controls.

## Separate the facsimile fields and verify the printed result (#2628, #2631)

At this checkpoint the direct facsimile keeps separate text shapes for
the title, authored lead and generated mark. Only the first two have a
writable bookmark. A typed attribute role and separate block keys
protect their boundary on return. A duplicate projection, a clipped
label, a composite template or a generated mark receives no writable
range. [Integration cases](../crates/engine/tests/word_heading.rs)
verify cluster offsets, ligatures, combining signs, markup, repeated
hard breaks, UTF-16 pairs, pictures and actual source edits.

The [separated projections](results/heading-exchange-separated.json)
retain the exact 1.149.1 files. All [62 available reviews](results/heading-review-exchange-separated.json)
now produce the intended Markdown. The six remaining reporting
differences concern the original generated mark. Ten flow controls
are still unavailable. The [extended run](results/heading-exchange-plates.json)
adds one embedded facsimile in each span. Only the actual EB Garamond
regular face is marked redistributable. Alias registrations serve
composition only. Run the editable publication steps with a fresh
directory and the original JS writers at `dd9523f50`. The Rust probe
now produces 14 files per span. The original host takes `--exchange`
and produces five per span. Keep the reading formats from the separate
host run in `$reading`. From `rust/`, using the paths above

```sh
p=migration/results/heading
python3 -B migration/openers/publication.py "$reading" "$d/direct" --bare "$d/bare" \
  --require --before "$p-publication-before.json" --reading "$p-publication-direct.json"
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" --before "$p-exchange-before.json" --check "$p-exchange-separated.json"
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" --plates --check "$p-exchange-plates.json"
python3 -B migration/openers/field-review.py "$d/plates" --plates --prepare "$d" "$d/direct"
# Run the four review commands from #2628 for "$d/plates" in place of "$d/edits".
python3 -B migration/openers/field-review.py "$d/plates" --plates --before "$p-field-review-before.json" --require --check "$p-field-review-plates.json"
```

The [156 returns per host](results/heading-field-review-plates.json)
include both versions of the two facsimiles and the original flow
controls. All four readers agree on chapters, flags and reports.
When the runs are split for font spacing, the probe replaces only
whole text nodes within one paragraph. It preserves the other runs,
bookmarks and original map. The original 78 control digests still match.

For the independent print test, use `$joined` for the retained output
of the native writer before separation. It has no embedded control.
Use a full path to `soffice`, three fresh output directories and a new
profile for each conversion. For example, with absolute paths and
one source per directory pair

```sh
render_titles() {
  mkdir "$2" || return 1
  for span in page column
  do
    mkdir "$2/$span" || return 1
    profile=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).as_uri())' "$2/profile-$span")
    "$soffice" "-env:UserInstallation=$profile" --headless --norestore --convert-to pdf \
      --outdir "$2/$span" "$1/$span/"*.docx || return 1
  done
}
render_titles "$d/wasm" "$d/ref-pdf"
render_titles "$d/direct" "$d/native-pdf"
render_titles "$joined" "$d/old-pdf"
python3 -B migration/openers/office.py --version "$("$soffice" --version)" \
  --writer reference "$d/wasm" "$d/ref-pdf" --writer separated "$d/direct" "$d/native-pdf" \
  --writer joined "$joined" "$d/old-pdf" --check "$p-office-before.json"
```

The [22 retained renderings](results/heading-office-before.json) use
LibreOffice 26.8.2.2 on macOS and PyMuPDF 1.27.2.3. All packages pass
CRC, content type, relationship, bookmark and review checks. These
are application checks, without a full OOXML schema validator. The
joined preview loses the image and rule. The original and separated
narrow boxes lose *light* and *Verde* and break the final letter of
*Navigation* onto a second line with Linux Libertine G. Both embedded
files keep all three labels in place. The missing generated label in
a plain manuscript is intentional. The office check records each
writer independently and requires an unchanged body, second page and
artwork when checking a width correction. Microsoft Word and Google
Docs were not exercised.

## Check free space and return a saved Word document (#2631)

Both Word facsimile writers keep the first glyph at 20 pt. A free
96 pt slot now has a 98 pt text box, including the 2 pt start margin.
An adjacent picture at 80 pt leaves a 62 pt box. The two spans agree
on positions, line pitches, art, alternative, cropping and rule color.
The one deliberate interchange difference on these facsimiles is the
more specific role for the editable attribute in Rust. See the [package
comparison](results/heading-exchange-fitted.json) and [external reader
evidence](results/heading-office-fitted.json). Both embedded and
substituted runs now print all three labels as individual lines.
[The field test](results/heading-field-review-fitted.json) compares
all 156 reports with the original outcomes and requires the input
digests to change only for the fixed files.

Repeat the preceding steps against the new writers, with `$d/plates`
prepared for the new inputs and `render_titles` on the two fresh
directories. These commands apply to the checkpoint before migrating
the two flow writers.

```sh
p=migration/results/heading
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" --plates \
  --sizing "$p-exchange-plates.json" --check "$p-exchange-fitted.json"
python3 -B migration/openers/field-review.py "$d/plates" --plates --require \
  --sizing "$p-field-review-plates.json" --check "$p-field-review-fitted.json"
python3 -B migration/openers/office.py --version "$("$soffice" --version)" \
  --writer reference "$d/wasm" "$d/ref-pdf" --writer separated "$d/direct" "$d/native-pdf" \
  --before "$p-office-before.json" --check "$p-office-fitted.json"
```

Repeat `render_titles` with `--convert-to docx` in place of
`--convert-to pdf`, writing the same two spans into fresh
`$d/saves/reference` and `$d/saves/direct` directories. These are
independent saves by the same external office application. It can
split runs and change style definitions. Check reports after the save
using the four review commands from #2628 for `$d/saved-edits`.

```sh
python3 -B migration/openers/office-review.py "$d/saved-edits" --prepare "$d/saves"
# Run the four review commands here.
python3 -B migration/openers/office-review.py "$d/saved-edits" --check "$p-office-review-fitted.json"
```

All [72 returns per reader](results/heading-office-review-fitted.json)
agree. All 16 unchanged packages keep the source with no edit or
diagnostic. After saving, the test changes the visible text of the
title, body, lead and all three together. The four direct flow files
are still missing the lead here. They contribute just the title and
body edits. Only the save itself uses LibreOffice. The edits exercise
the resulting XML and do not simulate keystrokes or tracked changes.

## Word heading stories without layout (#2628)

Use the JS environment and kernel choices from the [publication
comparison](#check-the-contents-of-a-published-title-2627-2628).
Run from `rust/`, with a new `d` and `t` as the Cargo target directory.

```sh
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/flow.mjs "$d/$h"
done
cargo build --locked -p postext-engine --features pdf,raster --example word_probe
env PATH="" "$t/debug/examples/word_probe" "$d/direct" < "$d/wasm/requests" > "$d/report"
python3 -B migration/openers/flow.py "$d" "$d/direct" --check migration/results/heading-flow-before.json
```

The [25 stories](openers/flow-cases.mjs) exercise two different
logical writers, named styles, anchors, generated text, missing
values, alternative pages, duplicate and shadow labels, escaped
breaks, pictures selected from Markdown, inline marks, a combining
sign after a non-BMP character and a second heading. Both JS modes
write each package twice and reapply it unchanged. The generic Rust
probe initializes a separate engine for its physical tests. All 50
flow requests use `Document::manuscript` without attaching that
engine or its fonts. Inputs contain project settings, source and the
original image bytes. They carry no coordinates or measured text.

At `479b3d0a8` the [first inspection](results/heading-flow-before.json)
finds 47 different projections. In 45 the source fields and story
paragraphs diverge. Pictures differ in 24, rules in 23, visibility in
four and explicit paragraph outline levels in six. Link destinations
agree. The two-kernel reference files are identical. The initial
timing controls are the two flowing DOCX rows of each span in
[the original interchange run](results/heading-exchange-before.json)
and [the latest pre-change run](results/heading-exchange-fitted.json).
The expanded 50-case comparison is about correctness. Do not mix the
generic debug probe timings with release publication measurements.

## Whole-book review after protecting heading fields (#2629, #2630)

[Recorded checks](results/heading-word-corpus-protected.json) cover the
pre-width-change Word writer through both JS kernels. To reproduce, use
a844ddd00 for the inputs and reader, the pinned fonts and native addon
from the [publication comparison](#check-the-contents-of-a-published-title-2627-2628)
and the current [checker](word-corpus.py). Work from the repository root.
Set `d` to an empty absolute directory. Use a release build in `t`.
The JS tests produce separate edit manifests and record DOCX archives.
These contain manuscript text. Keep them private.

~~~sh
set -eu
export WORD_CORPUS=1 POSTEXT_THREADS=1
cargo build --manifest-path rust/Cargo.toml --locked --release \
  --target-dir "$t" -p postext-engine --example word_corpus
for v in formatted semantic
do
  export WORD_CORPUS_VARIANT="$v"
  for h in wasm native
  do
    export POSTEXT_ENGINE="$h"
    for part in small bioquimica-feduchi deep-sky don-quijote kokoro \
      openstax-fisica paradise-lost pepper-carrot pintura-espanola senales \
      hongloumeng/chapters/en hongloumeng/chapters/zh-Hans \
      hongloumeng/chapters/zh-Hant alf-layla
    do
      x="$d/$v/$h/${part##*/}"
      mkdir -p "$x"
      export WORD_CORPUS_RECORD="$x"
      if [ "$part" = small ]; then
        unset WORD_CORPUS_ONLY
        pattern='the guide in every edition|every Cookbook recipe text'
      else
        export WORD_CORPUS_ONLY="presets/$part"
        pattern='every showcase preset book'
      fi
      (cd packages/postext && pnpm exec vitest run --maxWorkers=1 \
        --silent=false --reporter=verbose --testNamePattern="$pattern" \
        src/word/integration/corpus.test.ts) > "$x/run.log" 2>&1
      env PATH="" "$t/release/examples/word_corpus" "$x" "$v" --large > "$x/final.jsonl"
    done
  done
done
python3 -B rust/migration/word-corpus.py --formatted "$d/formatted" \
  --semantic "$d/semantic" --current-only \
  --check rust/migration/results/heading-word-corpus-protected.json
~~~

Each variant covers 664 books (12 guide editions, 622 recipes and 30
showcase books) with 1,664 chapters. The formatted recordings produced
914 edited returns per kernel and the semantic ones 922. All 1,328
original packages and all input and edit manifests matched byte for byte
across kernels. Each edited pair had equal expanded bytes for every
member, including export maps and media. ZIP timestamps can differ.
The guard checks all names and payloads and refuses omitted, extra,
repeated or inconsistent returns. Optional music and equation rendering
is outside this review test. Keep separate publication fidelity checks.

The reader compared every chapter's identity, title and resulting
Markdown, the changes and their source ranges, the change flag,
comments and diagnostics. All 6,328 current returns passed without code
range recovery. Recordings were taken across the local-conflict guard
change in #2630. Both kernels had identical inputs, outputs and expected
edits. This corpus changes the returned Word package in isolation.
See the concurrent-source cases above for edits on both sides.

A separate replay also passed on 3,164 historical returns. The retained
archives lacked their sidecars. Match each original by embedded chapter
identity and exact source text against the current manifests and check
the numbered edited copies before reusing a manifest. The older semantic
maps needed recovery of 768 code ranges in 12 originals, affecting 115
returns including edits. The historical originals have their own digest.
The checker can include a private combined recording with
`--historical DIR --log older-kv5.jsonl` in place of `--current-only`.
Current-only verification explicitly skips those files.

The opt-in `--large` profile applies to this controlled test. It allows
512 MiB input and 24 million XML nodes. The default profile rejected
the 13 formatted Paradise Lost returns. Keep resource limits explicit
for untrusted documents.

## Competing Word heading copies (#2632)

The two logical exports of `duplicate` in [the story
controls](#word-heading-stories-without-layout-2628) print one property
twice. The [frozen styled example](openers/preview/repeated.docx)
contains two distinct bookmarks with the same typed source range
[68, 78). Use the same JS producers in `$d/wasm` and `$d/native`.
Use 78436d1a6 readers with the probes from this change for the
[initial comparison](results/heading-copies-before.json).
Rebuild the example in both targets with the default features.
Both Rust probes now consume each request's current chapters, as the
JS harness does. Only actual inputs enter the readers. The earlier
probe embedded the one fixture shared by all previous review cases
and could not measure concurrent changes.

~~~sh
cargo build --locked --release -p postext-engine --example title_review
cargo build --locked --release -p postext-engine --example title_review --target wasm32-unknown-unknown
python3 -B migration/openers/copies.py "$d/edits" --prepare "$d/wasm"
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/review.mjs "$d/edits" "$h" > "$d/edits/$h.jsonl"
done
env PATH="" "$t/release/examples/title_review" "$d/edits" > "$d/edits/direct.jsonl"
node migration/openers/review.mjs "$d/edits" bare "$t/wasm32-unknown-unknown/release/examples/title_review.wasm" > "$d/edits/bare.jsonl"
python3 -B migration/openers/copies.py "$d/edits" --check migration/results/heading-copies-before.json
~~~

Of 42 cases per reader, the original readers both returned the wrong
chapter in 22 and missed at least one source or report requirement in
34. Two reports differed only in hunk order when both occurrences
changed to “São Vicente”. Multiple prefixes, distant edits, deletions
and partially valid changes can silently alter the result. A single
changed copy must remain writable. Compare imported reviews against
the original manuscript when recovering files processed by an older
reader. The regression never edits the embedded export map.

### Resolve repeated prints as one source field (#2632)

The [protected result](results/heading-copies-protected.json) matches
all 42 independent expectations in all four readers, including the
current chapter, changed flag, reported edit intervals, alternatives
and reasons. One edit in either print is accepted, identical readings
apply once, and distinct proposals are presented in projection order.
In the local-source case the current value “Santiago” survives. In the
independent body case “diagram” becomes “map” while the heading stays
unchanged. A renamed property causes one local conflict even when both
reviewers agreed on the value.

Repeat the preceding commands with the rebuilt readers in a fresh
directory and substitute this final command. The source and input
hashes and all previously correct results stay fixed.

~~~sh
p=migration/results/heading-copies
python3 -B migration/openers/copies.py "$d/edits" --before "$p-before.json" \
  --require --check "$p-protected.json"
~~~

The 156 single-field returns, 72 returns after an external save and
28 early overlapping-map controls still satisfy their respective gates.
The last group retains the ten previously recorded diagnostic differences.

### Native Word heading stories (#2628)

[Native output](results/heading-flow-direct.json) matches the [initial
fifty controls](#word-heading-stories-without-layout-2628) on all
inspected properties. Repeat that procedure with the updated reader
and writer, keeping both original producer directories intact. The
comparator checks the hashes of the previous writer's inputs and both
JS hosts' original output, then compares expanded Word fields, stories,
structure, selected style properties, links, drawings, visibility and
outline. Rust exports each file twice. The direct integration test
also constructs an in-memory project and exports from the manuscript
without an engine or font registration.

~~~sh
p=migration/results/heading-flow
python3 -B migration/openers/flow.py "$d" "$d/direct" --require \
  --before "$p-before.json" --check "$p-direct.json"
cargo test --locked --all-features -p postext-engine --test word_heading
~~~

Both source labels in `duplicate` are now editable. Run the
[repeated print commands](#competing-word-heading-copies-2632) with
both `"$d/wasm" "$d/direct"` following `--prepare` in a new directory.
Use `--both --require --before "$p-before.json" --check "$p-direct.json"`
with `p=migration/results/heading-copies` on the last line. All
[84 returns](results/heading-copies-direct.json) per reader match,
including the disagreements between two printed copies. The existing
facsimile policy for overlapping or generated labels remains separate.

### Additional logical Word controls (#2628)

The first projection matched 37 of [64 further
cases](results/heading-flow-details-before.json). The additional
controls exercise generated numbers, title aliases, repeated fields,
paragraph columns, permission to list a heading, image proportions,
alternative text and decorative punctuation. For this snapshot repeat
the fifty-case procedure in a separate directory, passing `--details`
to `flow.mjs` after the path and using the comparison below.

~~~sh
python3 -B migration/openers/flow.py "$d" "$d/direct" --details \
  --check migration/results/heading-flow-details-before.json
~~~

This gate inspects the actual DOCX packages and records any divergence.
It does not compare the line breaking of a third-party word processor.

## Keep mapped hidden text during Word review (#2633)

The [numbered heading](openers/preview/hidden.docx) comes from the
`hidden-number-formatted` control. Its generated number and title
have separate bookmarks and both runs have `w:vanish`. The source
still contains the title. This [initial
recording](results/heading-hidden-before.json) uses the readers from
2972defd0 with the probes from this change. A refusal is now a row
the comparator must evaluate. A bad package can no longer end the
measurement before the other inputs run.

Use the [fifty story controls](#word-heading-stories-without-layout-2628)
under `$d/main` and the [additional controls](#additional-logical-word-controls-2628)
under `$d/details`. Use the same producer directories for both runs,
including the expanded native writer that first passed the additional
controls. The reader and the writer can be built independently. From
`rust/`, set `office` to the LibreOffice executable. Use a fresh
absolute directory `d` without spaces, and the same environment as
the story controls.

~~~sh
for who in original direct
do
  from=wasm
  if [ "$who" = direct ]; then from=direct; fi
  a="$d/main/$from"
  b="$d/details/$from"
  mkdir -p "$d/saves/$who"
  "$office" "-env:UserInstallation=file://$d/profile-$who" --headless \
    --norestore --convert-to docx --outdir "$d/saves/$who" \
    "$a/hidden-formatted.docx" "$a/hidden-semantic.docx" \
    "$a/without-title-formatted.docx" "$a/cover-formatted.docx" \
    "$b/hidden-number-formatted.docx" "$b/hidden-number-semantic.docx"
done
cargo build --locked --release -p postext-engine --example title_review
cargo build --locked --release -p postext-engine --example title_review --target wasm32-unknown-unknown
python3 -B migration/openers/hidden.py "$d/edits" --prepare \
  "$d/main/wasm" "$d/main/direct" "$d/details/wasm" "$d/details/direct" --saved "$d/saves"
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/review.mjs "$d/edits" "$h" > "$d/edits/$h.jsonl"
done
env PATH="" "$t/release/examples/title_review" "$d/edits" > "$d/edits/direct.jsonl"
node migration/openers/review.mjs "$d/edits" bare "$t/wasm32-unknown-unknown/release/examples/title_review.wasm" > "$d/edits/bare.jsonl"
p=migration/results/heading-hidden
python3 -B migration/openers/hidden.py "$d/edits" --saved "$d/saves" --check "$p-before.json"
~~~

Out of 228 untouched packages per reader, the Rust preview lost
the title in 12. Both JS modes preserved all 228. Of 58 deliberate
variations the Rust readers failed 46 and the JS readers failed four.
The latter dropped an explicitly hidden title with its bookmark gone
or added invisible text from outside its bookmark. Of 60 returns
through LibreOffice 26.8.2.2, the Rust readers produced 32 wrong
chapters and refused 20 more. LibreOffice kept the text. In a numbered
heading it could start the next bookmark at the same text position
just before ending the previous one. All 60 office returns passed in
JS. The [test](openers/hidden.py) checks complete Markdown, edit
details, changes, errors, diagnostics and the two pairs of hosts. The
saved packages can acquire fresh dates and identifiers on a later save.

## Facsimile extents and duplicate fields across books (#2631, #2632)

Use the [whole-book procedure](#whole-book-review-after-protecting-heading-fields-2629-2630)
with two input roots. Keep `old` from a844ddd00. For `new`,
record the formatted variant with the JS writer from 479b3d0a8.
The semantic inputs are unchanged. Replay the new formatted
packages through the first reader and both current variants with
the 559cf88b9 reader, keeping each recording in a separate directory.
Run the following checks from `rust/`, using `repeat` for the second
reader's inputs and reports.

~~~sh
p=migration/results/heading-word
python3 -B migration/word-anchors.py "$old/formatted/wasm" "$new/formatted/wasm" \
  --check "$p-widths.json"
python3 -B migration/word-corpus.py --formatted "$new/formatted" --check "$p-corpus-fitted.json"
python3 -B migration/word-corpus.py --formatted "$repeat/formatted" --check "$p-corpus-copies-fitted.json"
python3 -B migration/word-corpus.py --semantic "$repeat/semantic" --check "$p-corpus-copies-semantic.json"
~~~

The [extent audit](results/heading-word-widths.json) found 160 wider
opener boxes in 44 of 664 original books. For each change it requires
a left-aligned frame without bidi paragraph direction and the same
positive increase at the anchor and shape. All other expanded bytes
must match, including images, unrelated geometry, bookmarks and
embedded source maps. The 620 other books retain all their parts.
The paired recordings check the current writer's packages on both JS backends through
the [first](results/heading-word-corpus-fitted.json) and
[second](results/heading-word-corpus-copies-fitted.json) readers.
Both readers accept the same 3,156 formatted returns. The additional
[3,172 semantic returns](results/heading-word-corpus-copies-semantic.json)
match the semantic evidence before #2632. These are native reader
checks against JS producers. The original host comparisons use the
same underlying JS writer. The test corpus still substitutes boxes
for equations and music where the integration suite requests them.

### Return hidden text without printing it (#2633)

Run the [same recordings](#keep-mapped-hidden-text-during-word-review-2633)
with the new readers. Use the same input directory for both
measurements when running `--before`. That option compares all 346
input hashes including office saves and preserves each previously
correct report. A fresh office profile can produce different archive
identifiers. The separate `--check` comparison allows this on saved
files while still requiring all document inputs and answers.

~~~sh
python3 -B migration/openers/hidden.py "$d/edits" --saved "$d/saves" \
  --before "$p-before.json" --require --check "$p-direct.json"
cargo test --locked --all-features -p postext-engine --test word_review --test word_heading
~~~

Both JS hosts, native Rust and bare WASM returned [346 correct
chapters each](results/heading-hidden-direct.json). This includes
all 228 untouched packages and all 60 returns involving LibreOffice.
The two missing-bookmark cases still produce `docxLostBookmarks`
in Rust. JS has no corresponding diagnostic in this projection.
Both retain the text. A surviving empty bookmark records a real
deletion. Both Rust targets refuse malformed overlaps. The Rust
integration test checks duplicate identities, an intervening run,
a missing bookmark with a separate body edit and the visible import.
The [JS controls](../../packages/postext/src/word/roundtrip/headingMap.test.ts)
also try stray hidden runs on both sides of the title.

## Expanded styled and neutral Word stories (#2628)

The [64 additional cases](results/heading-flow-details-direct.json)
now match the original hosts in all twelve inspected groups. The
first fifty packages also retain their recorded hashes. The native
writer shares numbering, attribute selection and chapter fields with
the layout engine. It orders independent text columns before emitting
Word paragraphs, distinguishes hidden text from visible titles that are
absent from the outline, and honours picture proportions and alternative
text. A logical Word export remains editable after a recipient changes
the typeface. That application controls the resulting line breaks.

Repeat [the expanded procedure](#additional-logical-word-controls-2628)
with the following check. Use a separate directory for the [two-page
publication](#editable-heading-controls-2628), where `d` contains
`wasm`, `native`, `direct` and `bare`. Repeat the [office rendering
and saves](#check-free-space-and-return-a-saved-word-document-2631),
including `book.docx` and `manuscript.docx` for each span. Run the
four review commands in the editable heading procedure on each of
`edits`, `plates` and `saved-edits` after preparing the directories.

~~~sh
p=migration/results/heading
python3 -B migration/openers/flow.py "$details" "$details/direct" --details --require \
  --before "$p-flow-details-before.json" --check "$p-flow-details-direct.json"
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" --plates \
  --before "$p-exchange-fitted.json" --check "$p-exchange-flow.json"
python3 -B migration/openers/office.py --version "$("$soffice" --version)" --flow \
  --writer reference "$d/wasm" "$d/ref-pdf" --writer separated "$d/direct" "$d/native-pdf" \
  --before "$p-office-before.json" --check "$p-office-flow.json"
python3 -B migration/openers/review.py "$d" "$d/direct" "$d/edits"
python3 -B migration/openers/field-review.py "$d/plates" --plates --both --prepare "$d" "$d/direct"
python3 -B migration/openers/office-review.py "$d/saved-edits" --flow --prepare "$d/saves"
# Apply all three batches with the four readers before checking.
python3 -B migration/openers/review-evidence.py "$d/edits" --exchange --require \
  --check "$p-review-exchange-flow.json"
python3 -B migration/openers/field-review.py "$d/plates" --plates --both --require \
  --before "$p-field-review-fitted.json" --check "$p-field-review-flow.json"
python3 -B migration/openers/office-review.py "$d/saved-edits" --flow --check "$p-office-review-flow.json"
~~~

* [Package inspection](results/heading-exchange-flow.json) checks both
  spans. The four logical DOCX projections match across writers. The
  four fixed files keep the more specific native source role. Direct
  and bare Rust produce the same bytes in all ten files.
* [Office inspection](results/heading-office-flow.json) checks all 16
  outputs with LibreOffice 26.8.2.2. The neutral files omit the
  generated label by design. [Saving and returning the
  files](results/heading-office-review-flow.json) passed 80 times
  per reader, covering both producers.
* [Direct submissions](results/heading-review-exchange-flow.json)
  produced 72 correct chapters per reader. Twelve reports distinguish
  an attempted generated-text edit by the Rust diagnostic
  `docxGeneratedReview` or the JS rejected edit with a synthetic
  address. All [208 field checks](results/heading-field-review-flow.json)
  agree including reports.
* This recording is also the IDML baseline before projecting native
  heading elements. In both positions the original produces four
  stories. The Rust writer joins three labels to the body and omits the
  plate and rule. Body frame metrics and links also differ.

### Reader replay after the hidden title fix (#2633)

The [direct reader replay](results/heading-word-corpus-hidden.json)
covers all 9,492 complete returns including 3,164 historical files.
Use the [current input roots](#facsimile-extents-and-duplicate-fields-across-books-2631-2632)
and rerun `word_corpus` for both variants with the f1006e6bc reader.
The current results agree with the 559cf88b9 recording for each input
and the historical results agree with a844ddd00. To verify only current
files, after both groups are ready run from `rust/`

~~~sh
p=migration/results/heading-word-corpus
python3 -B migration/word-corpus.py --formatted "$repeat/formatted" \
  --semantic "$repeat/semantic" --current-only --check "$p-hidden.json"
~~~

The private historical inputs use the same [extended limits and
replay](#whole-book-review-after-protecting-heading-fields-2629-2630)
as before. Recheck them with `--historical DIR --log NAME` in place of
`--current-only`. No change was required to the earlier evidence. The
corpus has separate original and returned chapter comparisons. It
does not emulate the hidden title mutations from the synthetic controls.

## Editable InDesign heading artwork (#2628)

Repeat the [publication setup](#expanded-styled-and-neutral-word-stories-2628)
with the same JS input and the two Rust targets. From `rust/`, run

~~~sh
p=migration/results/heading
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" --plates \
  --stories "$p-exchange-flow.json" --check "$p-exchange-idml.json"
cargo test --locked --all-features -p postext-engine --test idml_heading --test idml_write --test video
~~~

[Recorded projections](results/heading-exchange-idml.json) cover one
page-wide band and one in-column overlay. Each sheet retains three
label frames in design order, a plate with its exact PNG bytes, crop
transform and alternative, and a one-point rule. The body spans its
two linked frames in a fourth story. The two native outputs agree
byte for byte. The checker requires unchanged Word packages and
compares the IDML story contents, applied style names and all four
edges of every placed element against the original. It also checks
the designed links from the title to the second leaf and the lead to
the authored URL. These were absent from the JS output. The original
body link was split around a space with a literal `#light` URL.
Rust retains the clickable phrase as one link, including the final
punctuation, with the first leaf as its destination.

The native tests [read the packages back](../crates/engine/tests/idml_heading.rs)
in 16 combinations of span, threading, line breaks and companion
policy. The extra panel control checks linked rules, fills and a
resource link. All frame identifiers resolve inside the package.
The existing 19 display traces were replayed via Rust and read on
both JS backends, covering 3,394 stories and 6,618 pages on each.
All 28 native poster cases retain the earlier publication evidence.
The procedure for [style properties](#line-measure-and-paragraph-indents-2634)
measures a separate right-indent problem. InDesign desktop checks
remain part of #2471.

## Line measure and paragraph indents (#2634)

Inspect each [editable InDesign output](#editable-indesign-heading-artwork-2628)
again with the following command. The new comparison checks paragraph
style definitions, local overrides, font families, leading, effective
character properties on the ordered content nodes, frame preferences,
thread edges and resolved color values. Both host pairs must agree
on the complete archives. Set `p=migration/results/heading`.

~~~sh
python3 -B migration/openers/idml-measure.py "$d" "$d/direct" "$d/bare" \
  --check "$p-idml-measure-before.json"
~~~

The [initial measurements](results/heading-idml-measure-before.json)
expose three extra end indents in the native files for each span.
One body paragraph style has 83.7251 pt, a secondary heading has
133.4401 pt and a later paragraph has a 63.6721 pt override. The
outside edges of all five text frames still agree. Typography checks
are essential even where the XML package is readable and the story
order is correct.

The registered test library aliases a regular face for all weights.
The native document describes the actual registered Regular face and
retains a named Main Color swatch. The original does not receive font
files. It requests Bold for the second heading and gives that swatch
an RGB name. Both colors are RGB (41, 90, 163). The comparison
requires these differences explicitly and retains each font table.
The fixture is unsuitable for evaluating a real bold outline.

### The paragraph frame keeps its measure (#2634)

Use the same original book on both hosts. Rebuild the previous writer
from commit `55a762448` in a separate directory and preserve its
`direct` output as `$earlier`. The optional `--previous` check requires
the archived file hashes and compares every expanded package member.
The only permitted removals are one occurrence of each of the three
erroneous `RightIndent` attributes in each file.

~~~sh
cargo test --locked -p postext-engine --all-features --test idml_write --test idml_heading
python3 -B migration/openers/exchange.py "$d" "$d/direct" "$d/bare" \
  --plates --stories "$p-exchange-flow.json" --check "$p-exchange-measure.json"
python3 -B migration/openers/idml-measure.py "$d" "$d/direct" "$d/bare" \
  --before "$p-idml-measure-before.json" --previous "$earlier" \
  --require --check "$p-idml-measure-direct.json"
~~~

The [measured styles](results/heading-idml-measure-direct.json) and
[package comparison](results/heading-exchange-measure.json) retain the
expected font metadata, swatch naming and link differences. There are
no further indent differences. Native and bare Rust return identical
bytes per layout. The direct tests also register the real EB Garamond
Bold alongside Regular and require the matching font and style.

All four paragraph alignments retain a 12 pt first-line indent in
threaded and separate frames with fixed breaks or reflow. A paragraph
with 41 pt of trailing space and one beside a 134 pt exclusion retain
their actual measures. The vertical Japanese story measures from the
top. Kept Arabic lines measure from the right, with a first-line offset
relative to the following rows. As in the original writer, one kept
RTL row has only a right inset. A reflowing RTL paragraph delegates
line decisions to the InDesign composer. The checks cover archive
contents and native reads. The [desktop application
check](#optional-indesign-round-trip) remains independent.

The same projection repairs two unrelated-looking author paragraphs
above and below a poster. With the original [poster
controls](#editable-poster-geometry-in-idml-2600), pass
`--before rust/migration/results/idml-posters-placed.json --previous "$earlier"`
to `idml/posters.py`. Here `$earlier` is the direct poster capture
from `55a762448`. All 28 packages must lose exactly 119.338 pt
and 124.255 pt of unintended right indent and nothing else in
their expanded contents. The [new proofs](results/idml-posters-measure.json)
also work with the exact current-file check, using
`--before rust/migration/results/idml-posters-measure.json` alone.
Both runs require 14,966 dark runs and 24 links. The 19 prior
display-list inputs still produce 3,394 stories and 13,287
paragraphs on 6,618 pages. Both 1.x readers verify all 33,997,384
bytes of these packages.

## Explicit body space before physical placement (#2635)

The single-column [keep example](#title-keeps-inset-children-and-pending-figures-2626)
reports a five-line shift of the body after the opening title. Run
the [standalone cases](openers/space.mjs) using the same build and
measurement environment as that group. Use `--space` with the host
recorder on each backend and the checker. The native and bare runners
read the resulting `mixed-inputs.jsonl` as usual.

The [original placements](results/heading-space-before.json) cover
128 documents, each with a one-word insertion. Both 1.x hosts agree
in every state, and both direct builds agree with one another. Across
the pairs the first recording has 40/256 complete matches. All 496
body rows agree in text and source, but only 96/256 states agree in
line position and 48/256 in occupied column height. All warnings
match. There are four modes, with a single column, two columns,
vertical flow and a free top edge. A pair of successive spaces, a
trailing space, an explicit break, fractional or invalid inputs,
Arabic-Indic digits, a pending paragraph margin, a subheading and
a box are independent controls.

The [draft inputs](results/heading-space-invalid.json) used
`bodyText.snapToGrid` plus two unsupported margin keys for one case.
Use `--space --invalid` when recording those inputs and `--space` in
the checker. All 256 states retain a configuration diagnostic on both
direct paths that the JS builder omits. Keep this as separate evidence
for #2566. The valid inputs use `snapTopToGrid` and `paragraphSpacing`.

### The passes behind a closing band (#2637)

The existing JS benchmark hook also exposes the frame history.
Use `$d` from the [keeper capture](#title-keeps-inset-children-and-pending-figures-2626)
and the same compiled engine, fonts and addon. From `rust/`, run

~~~sh
for host in wasm native
do
  POSTEXT_ENGINE="$host" POSTEXT_THREADS=1 node migration/openers/passes.mjs \
    "$d/$host" migration/results/heading-passes.json --check
done
~~~

Both hosts record the same [714 passes](results/heading-passes.json)
for the 144 original chapters and their 144 edited versions. No
document needs more than six passes. The check compares the final
document with the untapped run in every case. The receipts cover
every cap, remaining frame, extra spacing and pass index. Detailed
traces include a 108 px remainder where the first pass suggested a
cut 25 lines down, but another cut moved the title to a different
band. The available trials then test 25, 26 and 27 lines, an
insufficient height. Another trial would wrongly accept a 28-line
frame. The existing [timing control](BENCHMARKS.md#the-paragraph-or-box-kept-below-a-later-title-2626)
does not enable the observation hook.

### Children and heading sequences after an opener (#2493, #2626, #2637)

Two independent matrices extend the [keeper controls](#title-keeps-inset-children-and-pending-figures-2626).
Run [the same driver](BENCHMARKS.md#mixed-sheets-recovery-and-designed-headings-before-native-changes-2614-2617-2618)
with `for group in runs panels`. The 1.x hosts compose every
original and edit independently. The Rust probe checks each edit
against a fresh composition. Preserve the two baseline files. Use
`--check` with the respective result for an unmodified build of
the earlier engine at 240e7b399. After a change, pass the same
path to `--before` to check that the source and 1.x projections
have stayed fixed. Use `--require` to require all four paths to agree.

Each group has 192 documents, tested before and after extending the
main title. The grid pitch is 12 pt. Vary one to three columns, a
title starting a page or closing a preceding band, and balancing
on or off. All fonts are provided. The two original hosts agree
in every state, as do the direct and bare Rust builds.

* [Runs](results/heading-runs-before.json) has two or four subsequent
  headings of either one or two levels. Four title depths include
  off-grid endings. The earlier engine matches 60 of 384 states.
  All 3,456 body lines retain their text and source. Only 64 states
  agree on their placement.
* [Panels](results/heading-panels-before.json) changes the shortest
  permitted part of a child, includes a 33-line paragraph, two
  sets of mixed paragraph lengths and a repeated title. The earlier
  engine preserves all 9,312 body lines and sources. None of the
  384 states agrees in full. Page counts alone would pass in
  380 states despite the differences in child coordinates.

### The first legal panel fragment and the last accepted cut (#2493, #2626, #2637)

At de77d1142, [all 384 states](results/heading-panels-direct.json)
agree across the original two hosts, Rust and bare WASM. The check
covers 524 pages, 1,364 column frames, all 9,312 body rows with their
sources, 384 heading bands, 384 title marks and every warning list.
Use `--panels --before results/heading-panels-before.json --check
results/heading-panels-direct.json --require` with the [driver](#children-and-heading-sequences-after-an-opener-2493-2626-2637).
The [native tests](../crates/engine/tests/heading_bands.rs) additionally
exercise a change inside a box and an undo.

The body size in a custom style is 10 pt. A missing title size
previously picked up 8 pt from the factory note, moving the first row
by 2.4 pt. The first legal cut now protects the unplaced part of each
child and the minimum on both sides of the box. In one two-column
test, a 33-line paragraph leaves three lines in a continuation. A cut
offered for this continuation still works after the previous band
changes, at 108 pt. An attempted reduction to 36 pt loses the content.
The last column stays at 108 pt. Under the deeper title the same first
proposal and all retries fail, leaving the full 460 pt column.

The broader 288-state keeper control at this revision improves from
92 to 260 matches, including all 72 panel states. The other failures
include later headings, explicit spaces and pending pictures. All 200
short-frame, 64 limit and 384 preceding-band controls still agree.

### Explicit space inside a callout (#2635)

Use `--inside` instead of `--space` with the [body
controls](#explicit-body-space-before-physical-placement-2635). The
[additional matrix](openers/space.mjs) covers a box with and without
a title, one or two columns, inner leading of 12, 16 or 19 pt,
paragraph spacing of 0 or 5 pt and a fixed outer leading of 12 pt.
Each of the eight arrangements has an insertion above the box. They
include an empty answer area, a long paragraph that can continue,
fractional Arabic-Indic and Persian counts, a trailing space and
two adjacent directives. A final paragraph outside the box exposes
changes in the extent of the frame.

At de77d1142 [120 of 384 states](results/heading-inside-before.json)
match across all four builds. Both historic hosts agree. Native and
bare Rust agree with one another. All 1,872 rows agree in text and
source. Only 120 states agree in placement and 168 agree on the
occupied part of each column. Use `--before` with the linked result to
pin inputs and both historic projections throughout the repair.

### A physical page anchor and an authored break (#2636)

[The recorder](openers/directives.mjs) opens the two shaped verse
projects as archives and adds 18 small Markdown controls. For each
source, retain the original and a revision that replaces a directive
or adds a break. Use the working tree at 67963e1cc for the earlier
session binaries and the 1.x reference. Build the JS packages, the
two session bindings and the original compute addon. Follow the
[host setup](BENCHMARKS.md#panel-placement-probes-2607) for
`POSTEXT_LETTER_DIST` and `POSTEXT_NATIVE_PATH`. Set `POSTEXT_PRIMER`
to a directory with `IMFeGPrm28P.ttf` and `IMFeGPit28P.ttf` from
[Google Fonts, IM Fell Great Primer](https://github.com/google/fonts/tree/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/imfellgreatprimer).
The [family metadata](https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/imfellgreatprimer/METADATA.pb)
identifies the OFL licence. The recorder verifies both font hashes
and pins all other faces, including the three IM Fell English files
already used by the Paradise Lost preset.

Set `sdk` to the directory containing the release session bindings.

```sh
out=$(mktemp -d)
export POSTEXT_THREADS=1
probe=rust/migration/openers/directives
for host in wasm native
do
  POSTEXT_ENGINE="$host" node "$probe.mjs" "$out/$host" reference --smoke
done
node "$probe.mjs" "$out/addon" "$sdk/postext-session.node" --smoke
node "$probe.mjs" "$out/bare" "$sdk/postext_session.wasm" --smoke
python3 -B "$probe.py" "$out" --smoke --check rust/migration/results/heading-directives-before.json
```

The [earlier run](results/heading-directives-before.json) has 40
states and 63 authored boundaries. The two original hosts produce
identical fixed HTML and reflowable EPUB bytes. Both engine bindings
also agree byte for byte on all three exports. The 1.x HTML export
used here is fixed. For the reading comparison, parse the EPUB
chapter and CSS in both implementations, and the standalone native
reflowable HTML. Require the latter to agree with the native EPUB
projection. The projection groups words by paragraph, list item
or heading, normalizes whitespace and counts explicit line breaks.
It records literal list labels, heading ranks, link extents, hrefs,
page markers, boundary classes and ordered style rules independently.

All 318 logical blocks and all link destinations agree. The earlier
direct reader forces 28 breaks at physical boundaries. Only two
states agree in all class positions. The original applies 61 marks,
omitting two list cases. The controls also show eight states with
different heading ranks, two with different list markers, two with a
period included in the original link and three with different page
anchors. Retain these checks across the spacing change. Use
`--before` to keep both original recordings fixed and `--details`
to see which elements differ.

### The heading at the start of the next column (#2626, #2637)

At f52190bcb [all 384 heading runs](results/heading-runs-direct.json)
agree across the original hosts, optimized native Rust and bare
WASM, up from 60 states. Check `--runs --require` with
`--before results/heading-runs-before.json` and `--check
results/heading-runs-direct.json` using the
[paired controls](#children-and-heading-sequences-after-an-opener-2493-2626-2637).
This includes 556 pages, 1,412 columns, 1,536 headings, 384 slots
and 3,456 body lines with their original source ranges.

The [tests](../crates/engine/tests/heading_bands.rs) isolate three
effects. A three-line paragraph can meet the requested two lines
after the heading and still fail the minimum of two lines on the
other side of the break. A heading at the start of column two
can sit 314.5 pt below the page content origin even though its
column starts at 300 pt. A whole extra line above the first of
four headings on the new page changes the remaining unpainted
space charged on the previous page from 40.5 to 52.5 pt.

The direct spacing adjustment here is limited to a continuous
one-column group under an opening design with a free foot. The
previous panel, preceding-band, short, limit and design runs all
remain exact. The broader keeper series matches 268 of 288. The
remaining controls contain explicit spaces or figures.

### The heading and the two edges of the grid (#2635, #2638)

Use `--grids` for both recorders and the checker in the
[explicit space procedure](#explicit-body-space-before-physical-placement-2635).
The [432 documents](openers/space.mjs) cover three layouts including
vertical RL, global, level and named declarations, the two states of
each body and heading top rule, and three treatments of the foot.
The foot can remain free, snap or pass the next grid line to the
following body. A first paragraph, a heading, and an edited word in
the final paragraph occur with and without fractional spacing, a
keep that relocates the heading, or another heading.

At f52190bcb, before changing physical space or the heading's top,
[152 of 864 states](results/heading-grids-before.json) agree. All
1,728 body rows have the correct text and source, but only 282
states agree in placement and 156 in heading lines. Both original
paths agree on every state, as do the optimized native and bare
engine probes with one another. Only 422 states agree after
correcting the explicit spacing alone in an intermediate debug run.

### Placing authored gaps on the active grid (#2635, #2638)

In the new [body](results/heading-space-direct.json),
[box](results/heading-inside-direct.json) and
[heading](results/heading-grids-direct.json) results the original
two hosts, native Rust and bare WASM agree on all 256, 384 and
864 states respectively. This covers the 496, 1,872 and 1,728 body
lines with their source ranges, the headings, the actual columns
and warning lists. Run the [driver](#explicit-body-space-before-physical-placement-2635)
with each of `--space`, `--inside` and `--grids`, the corresponding
unchanged `--before`, the new `--check` and `--require`. We also
rebuilt both original hosts using the newly packaged kernel and
repeated these and seven earlier groups with fresh inputs. The
original projections stayed fixed. No reference was regenerated.

The [tests](../crates/engine/tests/flow_spaces.rs) include moving
a paragraph to the next column by changing a localized line count
and then undoing the edit. The explicit space uses up to the
remaining column height, independently of pending paragraph
margins. In a box it uses the local line height and survives a
leading title. A final space contributes to the measured body
even with no child text. The print cursor discards an unused
remainder at a break. A heading can snap at the top, snap the
entire height or let the following text regain the grid.

After those rules matched, 72 vertical states still differed.
A 14.399999999999999 pt line was 14.400000000000006 pt in the
exchange frame. Taking a difference of two corners caused the
loss. Unit vertical transforms now exchange dimensions as stored
and only use the corners to find the start. The check still
compares unrounded numbers.

The wider [keeper comparison](results/heading-keepers-direct.json)
reaches 272/288 from 92/288. All the remaining differences are
in picture cases. This result excludes general fixed frame and
resource parity. The 112-state [nested control](openers/nested.py)
retains its two extra overflow and ragged-line diagnostics. In the
separate [invalid body settings](results/heading-space-unknown.json)
all 256 states retain the unknown
key warning. Eight still use the invalid top margin and move a
body row 6 pt. See #2566.
### Picture ownership beside a spanning title (#2626, #2640)

The [picture recorder](composed/float-growth.mjs) starts with
the figure from the [keeper controls](openers/cases.mjs). It keeps
the same input text and insertion, tests bitmap heights of 80 and 240,
one column, two columns or the page, one to three columns on the sheet,
and both balance settings. The unrecognised `inline` control is retained
separately from `here`. Comparing a column heading uses its ordinary
lines. An opener that only anchors a drawn slot contributes no visible
prose there. The existing keeper comparison continues to check the
hidden anchor and the separate title slot.

[The initial comparison](results/composed/float-growth-openers-before.json)
covers 458 sheets, 1,506 column frames, 2,080 visible text blocks and 360
pictures with captions. The two original hosts agree and settle every
time. Native and bare WASM agree, including ten unsettled states. Each
direct edit also matches fresh pages and diagnostics.

| Position | States | Exact | Text blocks | Columns | Entire picture | Settled |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| top | 72 | 36 | 38 | 36 | 36 | 68 |
| bottom | 72 | 4 | 64 | 56 | 6 | 70 |
| auto | 72 | 4 | 62 | 54 | 4 | 70 |
| here | 72 | 36 | 50 | 48 | 52 | 72 |
| inline (invalid) | 72 | 4 | 62 | 54 | 4 | 70 |

The 84 exact states include four invalid inputs. Another 114 differ
only in the column number on the picture. The 360 source windows and
270 picture frames agree. In `keepers/3/open/figure/top/2/240` the frame
is correct, but the picture is assigned to column four instead of one.
The subsequent text starts at 80 instead of 356. Changing the index
alone cannot fix the overlap. In `keepers/2/open/figure/bottom/2/240`
the picture stays on the correct sheet and column but starts at
216.5 instead of 176. See [the reproduction](BENCHMARKS.md#pictures-beside-spanning-titles-before-2640).
### Checking directive ownership without moving a line (#2566, #2636)

The sparse [boundary index](../crates/engine/src/markup/boundary.rs)
at 64b280d87 stores block numbers and effective lines on each parsed
chapter. Query `Snapshot::boundary_before` in source order or
`Snapshot::fragment_boundary` by location. Resolve the contributing
directives against the same snapshot. The [edit checks](../crates/engine/tests/boundaries.rs)
retain an earlier snapshot, move a boundary with non-ASCII input,
replace the space with a break and check a paragraph across sheets.
An unplaced source is still available in the logical index.

The [body](results/heading-space-boundaries.json),
[box](results/heading-inside-boundaries.json) and
[grid](results/heading-grids-boundaries.json) comparisons retain
all 1,504 exact states. The [invalid control](results/heading-space-unknown-direct.json)
keeps the previous [original and direct results](results/heading-space-unknown.json)
separate. At 7b56294f2 a top margin in `bodyText` no longer moves a
line. A valid style overlay still accepts the same property. Reuse
the `--space --invalid` recorder, then `--space` with the earlier
`--before` and the new `--check`. The 256 views agree on every field
except warnings. The native reader reports one `unknownConfigKey` in
248 and three in eight. The original build reports none. The
[edits test](../crates/engine/tests/edits.rs) checks that removing
the invalid property keeps every page unchanged before and after a
local edit. The discrepancy remains in the totals.
### Spacing and page anchors in reading editions (#2636)

The [direct result](results/heading-directives-direct.json) at
3d1edd4a7 reproduces all 61 original marks in the right place and
on the same words, with the same ordered CSS rules. The 318 blocks,
all URLs and page markers now match. The previous 28 forced physical
breaks are gone. The first child's boundary can move a whole callout.
A page mark at that title travels with its first child on the sheet.
Markup keeps a separator between the title and the first word for
plain text extraction. All 40 native EPUBs pass EPUBCheck 5.4.0
without errors or warnings. The two session builds and direct
Cargo agree byte for byte on all 120 files.

Eight states still differ in heading ranks. In two states, 1.x
links `chart.` including the glued punctuation per its
[measured segment contract](#adjacent-link-destinations-2453).
The native reading format links `chart` at the Markdown boundaries.
Both destinations are the same. In two, 1.x emits a literal bullet
on each list item. The Rust writer uses the native list marker.
Both keep the ordered words and omit the first list item's spacing
class, even though its boundary is queryable. Comparisons keep
all these differences visible.

### Comparing authored and exported heading levels (#2639)

[The outline cases](openers/outline.mjs) exercise six sequences
of ranks, plain and named titles, inline emphasis and links, page
and space directives, two-chapter projects and edits to the first
title. Some books extend the requested navigation depth to six.
Others explicitly omit a style from navigation. The
[checker](openers/outline.py) reads the actual XHTML and NCX, maps
every contents link to the corresponding chapter and heading or
chapter start and compares the nested trees. It also checks the
standalone HTML content for the same ranks, link text, margins
and style properties. Class order and source text are independent.
A missing declaration differs from an explicit value, even if a
particular reading system would default to that value.

The [pre-change result](results/heading-outline-before.json)
matches 480 blocks, 254 external anchors and the same page marker
positions in all 36 states. It agrees on the ranks of 126 of 240
headings, the full rank sequence of three states and 12 navigation
trees. The 114 differences are precisely the ranks reduced for
a continuous outline in 1.x. No complete visual tuple agrees.
Each lacks at least some emitted CSS, including the authored
margins and line-height. The full fixed HTML hash and native
heading IDs are retained for every state.

Use the [font and host setup](#a-physical-page-anchor-and-an-authored-break-2636)
with the probe from 85440a636 and the original 1.x builds. The engine
for both these results is 3d1edd4a7. Set `sdk` as before and `target`
to the Cargo build directory. Use a fresh directory per group.
The fixture files are local inputs and can include font bytes.
Only reports without those files are checked in.

```sh
(cd rust && cargo build --release --locked -p postext-engine --features raster,pdf --example reader_publication)
for group in directives outline
do
  d=$(mktemp -d)
  case "$group" in outline) flags=--outline; run=before ;; *) flags=; run=direct ;; esac
  driver=rust/migration/openers/directives.mjs
  for host in wasm native
  do
    POSTEXT_THREADS=1 POSTEXT_ENGINE="$host" node "$driver" "$d/$host" reference --smoke $flags
  done
  POSTEXT_ENGINE=wasm node "$driver" "$d/addon" "$sdk/postext-session.node" --reader-input --smoke $flags
  POSTEXT_ENGINE=wasm node "$driver" "$d/bare" "$sdk/postext_session.wasm" --smoke $flags
  env PATH="" "$target/release/examples/reader_publication" "$d/addon" --smoke > "$d/cargo.json"
  python3 -B "rust/migration/openers/$group.py" "$d" --rust "$d/cargo.json" --smoke \
    --check "rust/migration/results/heading-$group-$run.json"
done
```

The [native executable](../crates/engine/examples/reader_publication.rs)
directly registers fonts and opens the Markdown or ZIP in memory.
Its only file operations read the prepared fixtures. It checks every
byte of the three formats. A separate fresh composition of the edit
must match both the pages and diagnostics and all output files. This
covers 228 publications across the two probes.

### Reading ranks after the change (#2639)

At efaf80996 the [outline run](results/heading-outline-direct.json)
matches all 240 ranks, their source-level classes and all 240 sets
of visual properties. The 114 clamped headings keep their authored
typography. All 36 XHTML navigation trees match the original. Each
also agrees with its own NCX. The 480 blocks, 254 external anchors,
page marker positions, destinations and fixed HTML checks remain
intact. Generated IDs may differ across writers. Within each native
control the pre-change set of IDs and the link targets stay fixed.

Repeat [the original driver](#comparing-authored-and-exported-heading-levels-2639)
with the later build of the reader and session libraries. Replace
the check in the loop with these commands.

```sh
case "$group" in
  outline) run=direct ;;
  directives) run=outline ;;
esac
p="rust/migration/results/heading-$group"
python3 -B "rust/migration/openers/$group.py" "$d" --rust "$d/cargo.json" --smoke \
  --before "$p-before.json" --require --check "$p-$run.json"
```

The [earlier break cases](results/heading-directives-outline.json)
now have 40 matching rank sequences. The two punctuation and two
list-marker differences remain. Direct Rust with an empty executable
search path, the addon and session WASM agree on all 228 publications.
All 76 native EPUBs and the 36 original outline EPUBs passed EPUBCheck
5.4.0 with no warnings or errors.

The [reader tests](../crates/engine/tests/reader.rs) also cover a
chapter with only deep headings, named exclusions, an explicit depth
of six, light title text on a dark print page, CSS escaping and
quoted face names. The stylesheet uses the base family of an OpenType
feature name. That check does not establish support for arbitrary
variable-font instances or the behavior of any particular reading
system. A book without headings needs no generated title styles.

### The first reference to a paragraph picture (#2640, #2641)

The first [paragraph controls](results/composed/float-growth-paragraph-before.json)
keep an explicit placement as the first mention of the picture. Swap
`--openers` for `--paragraph` in [the picture replay](BENCHMARKS.md#pictures-beside-spanning-titles-before-2640)
and use the corresponding result file. The 72 states cover 90 sheets,
304 columns and 414 body blocks. All four builds agree on the picture
column, 64 of its frames, 52 complete pictures and 36 complete states.
The old `inline` case is a separate invalid input. The [older matrix
replayed without compilation](results/composed/float-growth-openers-idle.json)
retains its hashes and all differences.

Use `--cited` in both commands for [the second set](results/composed/float-growth-cited-before.json).
These [19 documents](composed/paragraph-pictures.mjs) distinguish a
directive before the first reference, immediately following it or
one paragraph later. They cover aliases, implicit placement, repeat
references, resource type defaults, a pair of pictures, lists, headings,
containers, a display continuation and notes. Inserting `Modèle ` moves
the anchors seven UTF-16 units and eight bytes. The original builders
emit the same anchor list, warnings and page geometry. The math case
compares placement beside the original placeholder, with no assertion
of formula fidelity.

Before the change only two states out of 38 match. Both are explicitly
placed before the first citation. Four anchor lists agree, including
the empty list in the note-only pair. The two missing warnings are
`paragraphCitedInNote`. In the two-resource case with the late first
directive, Rust puts the second picture first. For an implicit single
picture even correct geometry has the wrong range. In the unedited
case the original assigns [27, 27) while Rust assigns [7, 27).
The check reads `Snapshot::fragment_source`, the placed art, actual
captions, column frames, ordinary text and diagnostics. An extra
`--require-anchors` on the checker can gate logical placement and
warnings independently of the remaining physical differences.

### Pictures above and below a spanning title (#2615, #2626, #2640)

[Decision 273](DECISIONS.md#273--retain-the-column-that-accepted-a-float-2615-2626-2640) separates the physical position at
which a picture was accepted from the public column index. A spanning
heading closes a set of columns. Keep the reservation attached to
that set, including when a later heading is withdrawn or the text
returns to an earlier column. The next group starts with its own
available area. Finish the balance trial with the actual column
edges. If their union changes the measure, use the picture builder
again for the new slot. Captions and notes move with the object
through local placement, foot alignment and the final upward shift.

The [tests](../crates/engine/tests/heading_bands.rs) check both
directions of ownership. A fragment points to a single column and
that column lists the fragment exactly once. They exercise short
closing text, a waiting picture, a picture spanning adjacent columns,
the first heading after the break, and different caption measures.
Each edited document is compared with a new composition.

| Frozen control | Full matches before | Full matches now | Sheets | Columns | Visible text blocks |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Late title](results/composed/float-growth-openers-placed.json) | 84 | 360/360 | 458 | 1,506 | 2,080 |
| [Explicit paragraph placement](results/composed/float-growth-paragraph-placed.json) | 36 | 72/72 | 90 | 304 | 414 |
| [Successive titles](results/composed/float-growth-bands-placed.json) | 102 | 288/288 | 296 | 1,408 | 1,144 |

All 720 states settle on both Rust targets. The late-title matrix
retains 72 negative controls with the unrecognised value `inline`.
It remains invalid. The independent `--keepers` check agrees on
288/288 states, up from 272 just before this change. It includes
444 pages, 468 headings and 4,968 body lines with their original
ranges. All 384 runs, 384 panel continuations, 200 short openings,
64 edge cases, 384 mid-page openings, 84 design states, 256 spacing
controls, 384 internal controls and 864 grid cases still agree.
The separate label, title, explicit break, mixed, recovery and project
checks stay at 152/164, 152/176, 144/160, 28/38, 48/112 and 6/142.

On [the original short strips](results/composed/float-growth-legend-placed.json)
all 188 lines of captions and notes on wide pictures agree on both
origin and baseline, including the twelve upward shifts. The full
projection improves from 62 to 180 out of 182. Exactly two fields
remain different. Both 1.x hosts report non-convergence on the
unedited `multi-close` bottom and automatic cases. Both direct
targets settle with the same geometry. The [section control](results/composed/float-growth-legend-sections-placed.json)
still agrees on 16/16 states, including all 128 pictures. The
[first-mention control](results/composed/float-growth-cited-placed.json)
retains 2/38 complete matches. This isolates #2641 from the column
change. The checker verifies the original input and layout hashes,
and a separate untimed run repeats each result.

### Source placement and exchange order for a cited picture (#2641, #2642)

A paragraph picture has a citing run, an insertion point and
possibly a separate Markdown fence supplying its text. The
[order planner](../crates/engine/src/layout/outline/pictures.rs)
visits citations in logical order and steps out of the outermost
callout, paragraph group or columns. It follows the last heading
to its opening text, a list to its final item or a display to the
continuation of its paragraph. An earlier explicit placement wins.
The [exchange index](../crates/engine/src/layout/exchange.rs)
records changes in ordinals without replacing authored blocks. It
counts a page-wide wrapper, excludes separated definitions and
counts each inserted picture once, including when a later authored
placement is omitted. See [decisions 274](DECISIONS.md#274--give-a-cited-paragraph-picture-one-insertion-site-2641)
and [275](DECISIONS.md#275--keep-exchange-order-in-a-sparse-chapter-index-2641-2642).

Use [the first-mention cases](#the-first-reference-to-a-paragraph-picture-2640-2641).
Capture with `--cited` and again with `--cited --order`. Check each
against its own published `--before`. Use `--require-anchors` on
both, plus `--require-order` for the latter after the index change.
The index comparison reads `contentIndex` on the original hosts
and `Snapshot::interchange_index` in native reading order. Include
the text after the pictures in each case.

| Revision | Matching anchors | Matching warnings | Matching index sequences | Full projection with indices |
| --- | ---: | ---: | ---: | ---: |
| [Before](results/composed/float-growth-order-before.json) | 4 | 36 | 4 | 2 |
| [Placement only](results/composed/float-growth-order-anchored.json) | 38 | 38 | 2 | 2 |
| [With exchange order](results/composed/float-growth-order-indexed.json) | 38 | 38 | 38 | 34 |

In [the comparison without indices](results/composed/float-growth-cited-anchored.json)
the placement change alone improves full matches from 2 to 34/38.
[The index change](results/composed/float-growth-cited-indexed.json)
preserves every field of that projection. Both 1.x hosts agree
with one another, as do the direct native and bare Rust builds.
All 40 pictures have the expected identifiers and column numbers.
The two revisions with internal columns have the right anchors
but Rust puts the second child 12 px lower (#2622). In the
display-equation case 1.x in this probe uses a placeholder, while
the Rust composer sets the equation and its continuation begins
12 px higher. Keep these four cases and all 28 numerical
differences in the report.

[Integration tests](../crates/engine/tests/paragraph_pictures.rs)
check the logical group, both offset encodings, reference
destinations, reading order, point hits, selections, caption edits,
project reopening, list placement and both editable Word designs.
[Media review](../crates/engine/tests/media_notices.rs) checks
the space left in the original column against the insertion point
in the current revision. The Word tests in this control use
catalog words. The separate investigation of Markdown caption
ownership in Word returns is [#2643](https://github.com/drnachio/postext/issues/2643).

### Review a figure in its original chapter (#2643)

[Inspect all 48 packages](results/word/figure-fields-owners.json)
at `342de4bbd`. Both JS hosts pass 48/48 independent file checks,
up from 26/48. Both Rust targets pass 46/48, up from 10/48.
Cross-family agreement rises from 20/48 to 46/48. Every image,
styled span count and caption or note projection agrees. Only
the flowing `group` documents in Rust still print the surrounding
`:::callout` and `:::` as prose (#2644).

* [478 older reviews](results/word/figure-returns-legacy-owners.json)
  per reader share input hashes with the original measurements.
  The four readers preserve 96 unchanged sources, apply 214
  compatible changes, identify 20 concurrent edits and 20
  competing revisions, and refuse 128 ambiguous locations.
  Rust gives 168 extra `docxAmbiguousFigure` diagnostics.
  A file may include more than one affected fragment.
* [472 new reviews](results/word/figure-returns-owners.json)
  per reader preserve 96 unchanged sources, apply 296 changes and
  report 60 concurrent and 20 copy conflicts. All 472 meet the
  expected current Markdown, catalog and edit disposition. This
  test covers the same visible corrections on both sets of exports.
  The counts change because the printed words now agree.
* Test two chapters sharing one PNG with only one Markdown
  override in both orders. Edit both captions in one review.
  Preserve separate local occurrences for the flowing designs
  and the effective first occurrence for repeated page prints.
  See `tests/word_pages/figures.rs` and `word/formatted/figureWords.test.ts`.

[Reproduction and costs](BENCHMARKS.md#word-figure-fields-after-2643)
include an independent [syntax check](openers/figure_syntax.py)
before [ADR 277](DECISIONS.md#277--validate-the-enclosing-figure-before-merging-a-word-change-2645).
The correct address alone leaves 84/156 cases wrong. Six inserts
contain the closing quotation mark, 36 break attribute or line
syntax and 42 address a field whose owner, key or delimiter has
changed. The other 72 include a shifted chapter, legal punctuation
and brackets, empty edits and ordinary prose. Preserve this
baseline separately from the ownership test.

### Accept only a revision that still fits the figure (#2645)

The [156 returns](results/word/figure-syntax-protected.json) pass
on each of Cargo, bare WASM and both JS hosts. They include 78
accepted values, 36 `figure-syntax` rejections and 42
`changed-since-export` conflicts. Each reader still applies the
independent paragraph correction. The frozen 478 historical and
472 current outcomes for #2643 are unchanged, including diagnostic
counts. See the [measurements](BENCHMARKS.md#figure-delimiters-after-2645).

At `d41d2f923` both readers locate each property through the
chapter parser, compare resource, key and delimiter with the live
source, and test the complete proposed bracketed word with the
same escape and nesting rules used for opening the manuscript.
The merge accepts a moved field after an astral prefix. A
fragment that addresses prose under a caption role has no safe
owner. It is rejected with `ambiguous-figure-map`.

The integration tests reopen the returned manuscript and check
the actual word and adjacent field. They cover straight single
and double quotes, curly and Japanese closing delimiters,
unquoted deletion, complete quoted deletion, balanced punctuation
and a pair of brackets that closes early. The untouched catalog
remains absent from the JS resource update. For recovery of earlier
returns see the [SDK guidance](../crates/engine/README.md#review-a-word-return-against-an-existing-project).

### Distinguish a callout from the same words in a listing (#2644, #2646, #2647, #2648)

At `1cb90adfb` the [package check](openers/word_boxes.py)
opens the actual story, controls, media and style definitions.
It checks each source snapshot, bookmark, cell content, title
range, alias, resource order, external destination, nested width,
list structure and row keep decision. It records individual
differences in the controls, including borders, fills, margins
and style names, and in the surrounding sections and internal
anchors. A page projection uses printed text and the mapped
fields. A long page line can end just before a space so its
visible-text comparison ignores spaces. This is separate from
the per-run and editing tests.

* [Export](results/word/boxes-before.json) passes all 44 flowing
  and 22 fixed examples on both original hosts. Rust passes two
  flowing, the literal listings, and ten fixed. Of the 43 text
  differences, 42 are fallback markup and the remaining one is
  a missing label. Forty files differ on independent attributes.
  Both families retain the list levels, restarts, links and images
  checked by the logical tests. Additional internal anchors on
  Rust references are reported separately from external links.
* [459 returns](results/word/box-returns-before.json) include
  132 unchanged files, 236 compatible updates, 41 syntax
  violations, 44 concurrent edits and six changes to generated
  titles. They change only the contents of text runs. Every
  other package member is checked, including the snapshot.
  Unmapped native titles are counted by the file check. A
  fallback printing a complete directive has no independent
  property for the field trials. JS meets 326 expectations
  and Rust meets 363. Both allow the 41 destructive changes
  and the 44 stale targets. JS also damages the opening line
  when clearing a title. In the generated cases JS reports the
  rejection and Rust skips the generated fragment.
* In the separate [288 listing trials](results/word/listing-returns-before.json),
  all four readers receive the same input bytes. Rust passes
  288 and JS passes 112. In a formatted file a monospace or
  Courier face adds inline code marks to an intact listing.
  In all three designs the JS reader escapes literal punctuation.
  Applying the same return to an already updated source also
  produces spurious conflicts. The tests vary both fence kinds,
  face names, explicit and omitted language and an unrelated edit.

See [ADR 278](DECISIONS.md#278--preserve-the-structure-of-a-word-callout-2644-2646-2647),
[ADR 279](DECISIONS.md#279--treat-code-listings-as-literal-text-on-return-2648),
the [callout measurements](BENCHMARKS.md#word-callouts-before-2644-2646-and-2647)
and the [listing measurements](BENCHMARKS.md#literal-word-listings-before-2648).

### Return a literal Word listing (#2648)

The [288 archived results](results/word/listing-returns-literal.json)
now pass on both JS readers as well as native Rust and bare WASM.
There are 144 clean results, including second imports, and 144
successful edits. The JS path previously passed 112 in total.
All 132 unchanged files in the callout set also pass before any
callout-specific change. [Replay and costs](BENCHMARKS.md#literal-word-listings-after-2648).

The reader uses the explicit listing role to keep a monospace
face from becoming inline markup and to preserve typed punctuation
and line breaks. A monospaced word in ordinary prose can still
acquire an inline code span. The regression test exercises both
roles in the same file. Check listings in older imports for
unintended additional backticks or escapes, including documents
returned without a manual change.

### Return a callout property to its owner (#2646)

On the [same 459 inputs](results/word/box-returns-protected.json)
each reader meets 459 expectations, previously 326 for JS and
363 for Rust. There are 132 clean results, 236 accepted changes
including erasures and quotation fixes, 41 syntax rejections and
44 conflicts with changed source. In the remaining six cases the
title comes from a style. JS reports a generated edit and Rust
ignores the generated fragment. Both preserve the source.
The two JS hosts agree and the two Rust targets agree, including
the results of a second, untimed run. See [measurements and replay](BENCHMARKS.md#word-callout-property-returns-after-2646).

The parser gives the word's range in the opening block. Use it
for each titled or labelled fragment in the Word map. Compare the
kind, property, id, type and quotation in the live chapter before
merging the complete proposed value. Repeated properties refer
to the final value. Literal punctuation and a surviving empty
bookmark belong to that property. Keep the closing delimiter,
brace and line ending. A missing address protects the original
source. In Rust, inspect `docxAmbiguousCallout` when the historical
map cannot be validated.

The [title](openers/preview/callout-title.docx) and [label](openers/preview/callout-label.docx)
are archived packages from the original WASM host. Regression
tests also reparse properties written with fullwidth equals signs
and Japanese quotes. The earlier JS reader could join the first
body line to the opening directive on deletion. Check both lines
in previously merged files. A review of a renamed field may also
have changed the label in place of the title.

The existing 478 legacy and 472 current figure returns, 156
figure syntax checks and 288 literal listing cases still match
their recorded results on each reader. These checks cover readers
independently of the flowing and fixed writers in #2644 and #2647.

### Editable Word callouts (#2644)

[6a7d3b758](https://github.com/drnachio/postext/commit/6a7d3b758)
writes the controls directly from the manuscript. A second path
uses a composed snapshot. Each box holds a single cell, limited
to the width of its parent. The style and list settings come from
the same Rust resolvers used in layout. Matched fences consume
neither review text nor a separate paragraph. A synthetic closure
at end of file does not convert an unmatched fence. A styled
label and an explicit title have independent verification. A name
inherited from the style has a generated target. Numbering restarts
are scoped to the list, even on either side of a nested box.

* [All 44 editable documents](results/word/boxes-flow.json) pass
  in each implementation. Rust previously passed two. The checks
  compare the actual controls, aliases, paragraph style identifiers,
  text, title and label maps, cell insets, borders, shading, widths,
  nested lists and media. Both Rust designs also carry an internal
  figure destination for the group. One book has different section
  boundaries around the designed headings (#2649). The facsimile
  still passes ten of 22. Twelve outputs need a title address and
  one of them also needs a tab label (#2647).
* [597 returns](results/word/box-returns-flow.json) now include
  138 additional cases from the new native properties. All four
  readers meet 132 clean, 308 edited, 69 syntax, 76 concurrent
  and 12 generated expectations. A generated change is still
  skipped in Rust and reported in JS. The old 459 cases have a
  separate [record](results/word/box-returns-protected.json).
* The external check reads all 88 editable files, validates the
  package relationships, checks 540 XML parts for property order
  and passes isolated copies through LibreOffice 26.8.2.2. All
  44 pairs match the expected text after stripping whitespace and
  accounting for manuscript folios and list markers. This checks
  visible content independently of bitmap and typography parity.
  A long row divides differently. On the first page there are
  786 normalized UTF-16 units in the original book and 757 in
  the native book. Both retain all 1,290 units. LibreOffice adds
  an empty third page to the original. Neither result predicts
  Microsoft Word pagination.
* After another save from LibreOffice, every compressed source map
  survives. Each reader meets 452 expectations, comprising 88 clean,
  232 applicable, 56 syntax, 64 concurrent and 12 generated cases.
  The unit tests additionally check a malformed fence, a colliding
  style name, inline colour inside and outside a list, reviewing a
  caption and its surrounding paragraphs together, title erasure,
  a paired nested box and literal fences.

See [costs and replay](BENCHMARKS.md#editable-word-callouts-after-2644)
and [ADR 278](DECISIONS.md#278--preserve-the-structure-of-a-word-callout-2644-2646-2647).

The [separate figure check](results/word/figure-fields-boxes.json)
now passes 48/48 for every writer, up from 46/48 for Rust. The
group with a paragraph-positioned picture no longer exposes
either fence. All readers match [472 new returns](results/word/figure-returns-boxes.json)
and [478 original returns](results/word/figure-returns-legacy-boxes.json),
including the 128 ambiguous old facsimiles. This validates the
outside picture together with the text of the citing group.

#### Save and print the two editable designs in LibreOffice

The optional independent check needs LibreOffice, PyMuPDF and
the existing TypeScript property-order helper. Use the same `D`
as for the exports, a fresh absolute `L` and the full path to
the LibreOffice executable in `SOFFICE`. Only the test invokes
these external tools. Run from `rust`.

```sh
p=migration/results/word
o=migration/openers
python3 -B "$o/office_boxes.py" "$L" --prepare "$D/wasm" "$D/direct"
bun "$o/office-order.mjs" < "$L/parts"
profile=$(python3 -c 'from pathlib import Path;import sys;print(Path(sys.argv[1]).resolve().as_uri())' "$L/profile")
for fmt in pdf docx
do
  "$SOFFICE" -env:UserInstallation="$profile" --headless --norestore \
    --convert-to "$fmt" --outdir "$L/$fmt" "$L"/in/*.docx
done
python3 -B "$o/office_boxes.py" "$L" --version "$("$SOFFICE" --version)" --check "$p/boxes-office.json"
r="$L/returns"
python3 -B "$o/box_returns.py" "$D" "$D/direct" "$r" --saved "$L/docx"
for h in wasm native bare
do
  POSTEXT_ENGINE="$h" node "$o/review.mjs" "$r" "$h" "$w/title_review.wasm" --smoke > "$r/test-$h.jsonl"
done
env PATH="" "$n/title_review" "$r" --smoke > "$r/test-direct.jsonl"
python3 -B "$o/box_checks.py" "$r" "$r/test" --require
```

The [page record](results/word/boxes-office.json) captures
the Office build, extractor version, input hashes and normalized
text per PDF page. Match the environment and installed fonts for
an exact check. Omit `--check` to verify the text in another
environment and see the observed page divisions. The saved files
can contain fresh timestamps and identifiers. Verify the original
review payload and every revision against the live sources.

### Word section boundaries before #2649

The [independent projection](openers/word_sections.py) follows
relationships to actual running parts, groups words by the
section ending after them, and checks column widths, gutter,
page area, breaks, numbering, field instructions, notes and
first-page behavior. It rejects a section inside a table. The
[33 inputs](openers/word-sections.json) exercise parity, design,
hidden and named headings, trailing tables, manual breaks,
balancing and first-page suppression.

In the [baseline](results/word/sections-before.json), the
reference pair and the native pair each agree byte for byte
on 99 files. Across implementations, no book matches every
projected property. All 33 differ in header and footer parts,
24 in starts, 22 in column counts. In `pair` the original
alternates 1, 2, 1, 1, 2, 1 columns with the fourth section on
an odd page. Native writes just 2, 1. Two redundant break
controls account for the two differences among 33 neutral
manuscripts. Only one fixed control differs. `inside` omits
the artwork and generated words on headings inside a box.

The [return test](openers/section_returns.py) independently
locates the marked words, including when a heading repeats in
a field. All [390 outcomes](results/word/section-returns-before.json)
per reader already match. They cover 198 clean documents and
192 edits, with no change to unrelated source.

### Source settings for Word sections (#2649)

There are two distinct calls into the 1.x writer.
`SemanticDocxOptions.config` takes the source `PostextConfig`.
The earlier experiment passed the resolved page tree's
`doc.config`. That moves the named style's `span` into
`overrides`. Resolving a second time keeps the page break but
loses the page-wide band in `named/book.docx`. The
[source-input baseline](results/word/sections-source.json)
checks the previous projection's hash before comparing.
Exactly one of the 99 projections changes. The reference now
puts Dusk in one column and After in two. The original Rust
binary, its projection and the fixed control are held constant.
Column counts now differ in 23 of the 33 styled stories.
All [390 returns](results/word/section-returns-source.json)
still pass on each path. The historical results remain available
with their original call shape.

### Independent Word section replay before #2649

The [printed record](results/word/sections-office-before.json)
uses the two source-configured reference and native stories per
input from `7128a92a3`. Follow the
[callout office procedure](#save-and-print-the-two-editable-designs-in-libreoffice)
with `--sections` on both invocations of `office_boxes.py` and
`section_returns.py` in place of `box_returns.py`. Change the
report to `sections-office-before.json`. The order check on
these original files identifies one `keepNext` after
`pageBreakBefore` in the hidden native manuscript. Retain the
file as written to observe how the reader handles it.

LibreOffice printed and saved all 132 copies. Sixty of 66 pairs
agree on the sequence of pages with whitespace removed, including
fields. A stray blank sheet opens `first` in the manuscript and
closes `end` in the book. In `column` and `named`, Dusk stays on
the first page. In `furniture`, Dawn and folio 2 appear instead of
Dusk and folio 3. In `opener` the new opening label is missing.
The 132 unchanged saves and 128 edits of saved copies already
produce the expected sources on all four readers.

### Editable Word sections after 92c69bad0 (#2649)

[All 33 books and 33 neutral manuscripts](results/word/sections-bands.json)
now match the source-configured reference projection, including
the section starts, per-section story, running parts, field
instructions, folios, chapter note restarts, column widths and
break controls. Both Rust targets produce identical files. Both
original hosts also agree. Each reader handles all
[390 returns](results/word/section-returns-bands.json). The
independent package checker and property-order scan pass across
198 files and 1,078 parts, including the hidden title. The
fixed control remains unchanged. It still differs from the
reference in the two designed titles in `inside`.

Use the [same independent save and print procedure](#independent-word-section-replay-before-2649)
with `sections-office-bands.json`. Require a clean order check.
All [66 pairs](results/word/sections-office-bands.json) match
page by page in LibreOffice 26.8.2.2 with PyMuPDF 1.27.2.3.
All 132 saves preserve the review map. Each of the four readers
recovers the exact Markdown in 132 unchanged files and 128
edits to the saved copies. These are page transcripts. They do
not establish pixel equivalence, or behavior in Microsoft Word.

Also replay the [22 callout inputs](openers/word-boxes.json)
using the historical call shape. Compare the
[outputs](results/word/boxes-bands.json) with
`--require --require-sections`. Both logical designs match all
44 controls. This includes the previously different sequence
in `headings/book.docx`. The extra native destination on the
grouped figure citation remains. All
[597 returns](results/word/box-returns-bands.json) pass, as do
the earlier 459 and 597 inputs, 452 saved-box returns, 950
figure controls and 818 title checks. These replays retain the
previously documented differences in diagnostic reports.

### Run-in statements and placed callout labels before #2650 and #2647

The [printed cases](openers/word-tabs.json) start from the Markdown
and author settings. The [Word checker](openers/word_tabs.py) reads
the XML, joins its painted text, verifies a bookmark per recorded
fragment, compares the stored Markdown and inspects every map run.
Both JavaScript hosts agree byte for byte, as do the Rust targets.
The writers agree on all 70 editable projections and 4 of 35
fixed projections. The latter have 16 title differences, 12
visible text differences and 14 different paragraph maps. The
original has 17 fixed title fields, Rust has none. Some titles
are repeated without a second field. Positions, appearance and
editability require separate checks.

In a copy of the original facsimile, changing the generated
`Lemma 1` to `Lemma 9` rewrites `Inside.` as `9nside.` in the
original reader. Dropping the proof mark after `Inside 🦉` leaves
an unmatched high surrogate. The development Rust reader refuses
that old atom even on a clean return. An insertion before the
label reaches the paragraph on both readers. Compare old returns
with the pre-review source, including the first and last characters
of every affected paragraph and adjacent list markers.

[Alter just the Word runs](openers/run_returns.py), leaving the map
and snapshot bytes in place. The [checker](openers/run_checks.py)
requires the entire resulting chapter, unchanged catalog values,
change flag and edit disposition. It separates changes to generated
text from independent corrections. A detached label with no
bookmark has no edit to report. Reproduce with the [measurement
procedure](BENCHMARKS.md#word-statements-before-2650). On these
456 inputs the original reader passes 373 and the Rust reader
317. There are 67 and 27 unwanted source changes respectively
from generated-only edits, five split surrogates on the original
and twelve unreadable files on Rust. These are counts of synthetic
trials across both writers.

The [position checker](openers/callout_pages.py) compares 80 open
and edited states, 92 pages, 94 frames, 82 title groups, 86 lines,
72 source ranges, 40 tabs and two rules. All page counts agree.
Six states agree completely. Frame geometry agrees in 62, title
lines in 64, source ownership in eight, labels in 40 and rules
in 78. All 40 positive tab states lack their native tab. The
first probe asks the old native line API for a title source,
which can yield the enclosing declaration. A header can own
only the specific attribute that it displays. See the [page
baseline](BENCHMARKS.md#callout-positions-before-2647).

### Statement corrections after #2650

Use [the recovery and export checks](BENCHMARKS.md#word-statements-with-protected-edges-2650).
Both original hosts with the compatibility fixes and both Rust
targets pass all [456 historical returns](results/word/statement-reviews-guarded.json)
and all [456 fresh returns](results/word/statement-reviews-fresh.json)
per reader. All five formerly broken surrogate pairs are intact.
The 90 unchanged controls, 194 body trials, 32 title trials and
two concurrent conflicts keep their expected outcomes. There
are 102 protected changes and 31 protected changes with a body
correction on the original mapped files. Another five trials
use a detached label without a bookmark on Rust output. It
provides no address or change to report.

In [new exports](results/word/statement-writers-guarded.json)
all 105 Rust files stay byte-identical on each target. On each
JavaScript host, exactly 14 fixed files change, exclusively
`customXml/item1.xml`. There are no repeated addresses in
these specimens. Compare the mapped UTF-16 sequence with every
authored body unit, excluding syntax. Of 456 returns, 119
archives change. The expected Markdown is identical for every
trial. For the five edits to a detached label with an explicit
generated target, JS returns a rejection at −1 and Rust emits
`docxGeneratedReview`. Require that signal separately from any
independent body edit. The historical targets still require
a rejection. The old files also cover a label before a list,
a note in parentheses and a check mark after an astral scalar.

The VDT keeps its proximity anchors. The optional
`statementEdges` counts on a block tell the display list which
leading and trailing units cannot own a source correction.
Existing producers can omit the member. Use a corrected reader
for old and new reviews. In particular, a generated map value
alone cannot prevent an old reader from routing an adjacent
insertion into the body. Seven remaining statement story
differences include a positioned tab versus a nonbreaking
space, continuation whitespace and the separate label before
a list. They stay visible in the report alongside the outstanding
title and tab work in #2647.

### Word corrections in capitals (#2651)

[Decision 283](DECISIONS.md#283--review-a-case-transform-against-its-source-2651)
covers fixed titles. A pre-fix 1.x reader changed **Straße** to
**STRAxE** in the source when a reviewer substituted x for ß in
the printed **STRAßE**. Check capitalization on earlier imports
against the authored title. An early Rust reader rejected valid
changes to other words at the same time. Neither issue requires
resaving a document to exercise the newer checks.

Use [the 443 frozen returns](BENCHMARKS.md#word-callout-title-returns-before-2651)
and the [same fields from both writers](BENCHMARKS.md#word-callout-title-returns-after-2651).
The inputs come from [tab_returns.py](openers/tab_returns.py).
Each copy preserves the original review map. Apart from the clean
cases every test includes an independent change in the following
paragraph. The checker compares the entire updated Markdown,
unchanged catalog, status and rejection or conflict category. These
are scripted edits to package XML. Office save tests are separate.

- The original 443 cases meet all expectations per reader, up from
  442 for each JS host and 430 for each Rust target.
- Including the new Rust writer gives 886 cases per reader. There
  are 120 clean documents, 514 successful edits, 150 unsafe values,
  74 stale fields and 28 protected decorations. The tests include
  leading text added after export, nested properties, repeated
  titles, soft wraps and an emoji. The native tests also read an
  [original fixed copy](openers/preview/callout-caps.docx).
- A deliberately mixed, inconsistent display map cannot establish
  a capital transform. JS reports `ambiguous-callout-map`. Rust
  checks individual addresses under the existing fixed-map rules.
  Both tests preserve the source on the attempted replacement.
  The four readers can report different reasons for unmapped or
  generated fields.

### Placed titles and labels (#2647)

[Placement and timing](BENCHMARKS.md#callout-positions-with-addressable-fields-2647)
compare both states of 40 documents against the original exchange,
including UTF-16 title addresses, repeated titles and collapsed
line separators. The 92 pages comprise 94 frames, 82 title groups
with 86 lines, 72 declared titles, 40 visible tabs and two rules.
The six fully matching states before this change rise to 80.
The reference omits an editable label address. The compatibility
probe retains that omission. The direct Rust API also exposes the
label, verified separately by [field tests](../crates/engine/tests/callouts/fields.rs).

[Query an authored field](../crates/engine/README.md#query-an-authored-callout-field)
through the current snapshot. The tests cover the last of duplicate
properties, selection across wraps, reassignment after a prefix
edit, the earlier immutable snapshot, continuation headings and
generated numbers. They also check region painting, fixed HTML
copy text, a low contrast diagnostic and IDML field counts.
[Fixed Word](BENCHMARKS.md#word-callout-title-returns-after-2651)
keeps the original title and an unowned printed label. A generated
title has no editable bookmark. The tests distinguish the space
carried at a soft wrap from the generated paragraph break.

This is a geometry and exchange comparison. Follow #2652 for
independent reader, PDF and IDML checks and #2653 for the punctuation
of a run-in statement before a list. A filled text tab and a rule
are covered. Icon positioning, a joined outline's curves and
custom-painted box designs require separate visual comparisons.

### Callout reading order before #2652

The [independent readers](openers/callout_publication.py) check
the [published files](BENCHMARKS.md#callout-publication-before-2652)
before placement and then with #2647. A match below means that the
sequence of non-whitespace characters agrees with the 1.x output.
Each row covers 35 documents. The files retain the separate
whitespace-sensitive and structural comparisons.

| Projection | Before placement | With placed fields |
| --- | --- | --- |
| PDF text via MuPDF | 16 | 27 |
| Fixed HTML copy | 21 | 32 |
| Fixed EPUB copy in spine order | 21 | 32 |
| Reflowable EPUB in spine order | 21 | 21 |
| IDML content in declared story order | 23 | 25 |

The original PDF structure matches physical marked-content order
in all controls. In the first Rust version 19 title groups follow
their children. With placement this grows to 20, including a tab
without a title. The original creates a paragraph inside the
group for the title and label. Rust appends their references
to the group after the paragraph children. For `both`, the
nominal ink origins agree at four decimals on both fields.
Neither text extraction nor visual comparison detects the wrong
order in the logical tree.

The 140 pre-placement EPUB packages from the two writers pass
EPUBCheck. Each PDF writer passes 28 of 35 files on each of UA-1
and A-2u. The seven failures are `emoji`, `mark`, `markBold`,
`markEmoji`, `markList`, `runEmoji` and `runProof`. The pinned
EB Garamond face lacks the owl or check mark. MuPDF reads a NUL
for the original and the intended character from Rust. Both use a
missing glyph. These seven files are unsuitable for production.
The proof checks the rule numbers in each report. It also checks
the association between each file and its validation job.

With placement, IDML writes the label story ahead of the title
in nine cases. The tenth difference, `runList`, omits the stop
between the statement and the first bullet (#2653). IDML uses
126 independent stories compared with 86 in the original. Fixed
readers retain list markers in the copy and line-end hyphens
in `runWide`. Reflowable readers retain list items but omit
10 labels and print two authored titles without their uppercase
transformation.

### Callout fields across the bindings (#2647, #2450)

The [session contract and examples](../crates/session/README.md#read-a-callout-title-or-label)
retain body line indices and the protocol 1 display-only heading.
The additional address space is advertised through `calloutFields`.
The [new transcript](openers/session-fields.mjs) queries the title
and label, their source ranges, carets, selection, readings and tab
stops, edits only the label and resolves both lines again. Its
6 pt tab rises 25 physical pixels on the default 300 dpi page.
The Python test also replaces the label with a string containing
a non-BMP character and checks hit testing.

At `a20d01fd2`, [session-diff](session-diff.mjs) compared 1,580
sessions, 14,475 replies and 3,959,242 binary bytes per host on
the Node addon, standalone WASM, Chromium, a Web Worker and Python
through the C library. No differences. All 66 Python tests passed.
A separate retained video replay covered 102 states and 55 exports
each on the addon and WASM. See [request cost and sizes](BENCHMARKS.md#callout-requests-on-a-retained-session-2647-2450).

### Callout reading fields after #2652

Repeat the [publication check](BENCHMARKS.md#callout-publication-with-ordered-fields-2652)
on the 35 retained documents. The checker opens all 175 files on
each host and requires exact bytes within each pair. The two
original host runs are pinned to the earlier measurement.

- The only 20 changed PDFs are the ones where the structure
  previously read a heading after its children. The final traversal
  encounters all marked-content references in paint order in this
  corpus. Page sizes, every recorded origin, extracted text and
  PyMuPDF page rasters are identical to the placed Rust files.
  Compare `repeat` across three pages. Both later headings still
  paint and now count as artifacts. The unit test covers UA-2 as
  well as UA-1.
- All 12 changed reflowable EPUBs correct a missing or misordered
  tab or an uppercase title. A dedicated test registers an
  embeddable face used only by the label. It checks the font bytes
  in the archive and the logical reading order of both the HTML
  and EPUB across a split.
- In fixed HTML and EPUB only `runWide` changes. The logical copy
  now spells `considerably`, `Inside.` and `follows.` as whole
  words. A new line flag records an actual inserted dash. It also
  distinguishes a wrap at a free joint without an inserted glyph.
  A literal dash stays in the word. The original HTML reader
  separates fragments in distinct block elements.
- The nine changed IDML files now list the title before the label.
  A second comparison interprets `Br` inside an IDML story, the
  Unicode line separator within a paragraph, and the boundary of
  a physical text frame as word separators. This gives 34 of 35
  matches. The old raw `Content` comparison remains in the report.

The [remaining differences](results/word/callout-publication-reading.json)
include the following.

- `runList` still needs the generated full stop (#2653). The
  reflowable reader retains real list items instead of repeating
  the bullet as text. The fixed copy includes explicit markers.
  Both affect `runList` and `markList`. The field check counts the
  list items and records the exact unmodified copy first.
- The PDF of `runQuote` lacks the additional paragraph inside
  BlockQuote in 1.x. There are different numbers of marked
  sequences in `joined`, `narrow` and `runWide`. Sixteen PDF
  rasters differ between writers, including the seven with
  missing characters, two tab designs and run-in statements.
  The rendering and semantic checks are independent.
- Rust retains 126 IDML stories against 86. Word order alone
  does not establish how a later edit will reflow in InDesign.

### Standalone run-ins before #2653

[31 inputs](openers/statement-pages.mjs) exercise prose, quotes,
explicit titles, lists, task states, nested frames, tables, display
math, code, headings, empty groups, spacing, continuation and
transitions between detached and attached placement. Compare both
sides of an edit, with an earlier paragraph inserted in one case.
The [control](openers/statement_pages.py) checks callout positions,
ordinary text rows, indices, markers, empty generated intervals,
line boxes, baselines, source offsets and warning codes. A table
or formula contributes to the containing frame's size. Its internal
cells or math drawing are outside this projection.

The [original result](results/word/statement-pages-before.json)
matches across both 1.x hosts. Both Rust targets agree with each
other. Across implementations, page counts, markers and warning
codes match in all 62 states, frames in 12, complete results in
10. The reference includes 54 detached paragraphs with 57 lines,
among 296 blocks and 299 lines on 66 pages. Treating a detached
lead as a title drops the suffix, changes the geometry and removes
the paragraph from the interchange stream.

### Standalone run-ins after #2653

The [page comparison](results/word/statement-pages-detached.json)
keeps the original inputs and both original outputs. All 62
states agree on headings, marker text, expanded order, UTF-16
source intervals, warning codes and pages. Complete matches rise
from 10 to 56. Both Rust targets agree on every state before
and after editing. The [test cases](../crates/engine/tests/callouts/fields.rs)
also switch placement in both directions in one session, compare
whole pages to fresh composition, click a label, visit the first
list item and cover nested and empty callouts.

- In `italic-body` the requested face differs. The reference
  lead is 101.4453125 px wide on open and the placed Rust lead
  is 95.791015625 px. Track face selection in #2654.
- In `end` the original hosts align the proof mark at the end
  of the measure. The Rust text still has a nonbreaking space
  and no stretch in this run. Track the terminal row in #2655.
- In `formula` both original hosts reserve a 16 px placeholder
  without `initMathEngine()`. The frame is 57 px tall against
  48.47864 px in Rust. Repeating both host runs with the math
  engine initialized gives the identical 48.47864 px frame and
  complete projection for each formula state. The checker requires
  that only this case change on the original hosts. Preserve the
  first hash and the initialized control separately.

The existing 80 callout projections and the separate spanning
title publication check pass unchanged. The Word check compares
every byte of the 105 files to the previous native writer. Only
`runList/facsimile.docx` changes. Its detached story, final stop,
zero extent and complete generated run now match 1.x. Its two
list items retain separate authored units. All 35 visible texts
and 29 complete facsimile projections match. Story segmentation
or mapping still differs on `runWide`, `runProof`, `mark`,
`markEmoji`, `markBold` and `markList`.

All four readers handle all 456 current returns and the earlier
456-return control. Eight current detached changes are reported
without altering any source, and two accompany a valid body
change. The Rust reader emits `docxGeneratedReview`. The existing
JavaScript API returns a generated rejection at the unmapped
position. The [review verifier](openers/run_checks.py) requires
these outcomes as well as exact chapter text and resource fields.

The [publication check](results/word/callout-publication-detached.json)
also compares all 175 Rust files to the previous native edition.
Only the five `runList` files change. All 35 IDML word sequences
now agree when reading paragraph breaks between Content elements.
The comparison retains each writer's segmentation. The 126 Rust
stories and 86 original stories still partition the text differently.
EPUBCheck passes 70/70 current Rust files. Both PDF profiles
remain at 28/35 for each writer. The seven missing-character
controls still fail. The [other physical and semantic differences](#callout-reading-fields-after-2652)
remain visible, including 16 cross-writer PDF raster differences.

### Emphasis before #2654

The [66 documents](openers/emphasis.mjs) include English and
Arabic, upright and italic frames, quotes, lists, run-ins, links,
wrapping, strong emphasis and all four emphasis modes. The
[checker](openers/emphasis.py) compares display requests on the
two original hosts to native and bare WASM. It records the actual
font weight and slant selected in Rust in addition to the request.
The exercise uses every non-space scalar in the placed runs. It
keeps the original line breaks, offsets, boxes, marks and warnings.

The [132 states](results/typography/emphasis-before.json) contain
3,164 such scalars and 51 emphasis rules. The two 1.x hosts agree
and the two Rust targets agree. Across implementations, complete
projections match in 18 states, slants in 52, ink in 58, weights
in 104 and line positions in 44. There are two differences in
line breaks and source intervals. The pinned library has an
upright 600 and a 700 italic for Open Sans. A request for 600
italic selects 700 italic for 27 scalars. The Arabic fixtures
request an italic face for 152 scalars in Rust, which selects the
regular face. Both supplied Arabic families include a bold face.

### Reflected lines before #2656

In [the second capture](results/typography/emphasis-reflected.json)
all 132 states now match the original text, line breaks, source
intervals, face requests and ink. Four scalars still use 700 italic
for a 600 italic request. All 51 rules are placed. Fourteen
have at least one different coordinate, by at most
2.842170943040401e−14 px. Keep these differences separately from
line frames. Complete projections agree in 114 states.

All 16 reflected lines have exactly the requested physical
width. After conversion back to flow coordinates only four
retain that width. The [rectangle tests](../crates/engine/tests/geometry.rs)
reproduce this independently of fonts and line breaking. Two of
three fail against `848ae029a`. A width of 78.29 becomes
78.29000000000002 and a width of 0.001 becomes 0.0009999999999994458.

### Emphasis and reflected lines after #2654 and #2656

In [the final projection](results/typography/emphasis-direct.json)
the line positions, source intervals, reading order, frames, text,
warnings and all 3,164 scalar requests agree with the 1.x hosts.
Both Rust targets agree exactly. All 16 widths survive the inverse
mapping. Three rectangle tests, including 160 combinations of
signed axes, dimensions and offsets, pass. The four physical
substitutions of 700 italic for the requested 600 italic remain.

Complete projections agree in 122 of 132 states, up from 18.
The 14 differing rules are the same as in the previous capture.
The original accumulates widths starting at the line's page
coordinate and subtracts page coordinates to get a length. Rust
uses local run positions so moving a line cannot change the
length. Offsets also go through the physical to logical axis
conversion. All strokes have the same colors, thicknesses and
baseline offsets. The checker retains all raw differences.
`--verify` tests exact agreement outside rules and a 1e−12 px
bound for their coordinates. `--require` still demands exact
agreement throughout.

The additional callout control remains at 80/80, designed
openings at 84/84, mixed pages at 28/38 and recovery at 48/112.
The detached statement control advances from 56 to 58 of 62
complete states. Its two unloaded formula controls still agree
when math is initialized on the original hosts. Two list
endings remain under #2655.

### Proof marks before #2655 and #2657

The [page checker](openers/closing.py) compares 63 statements
on opening and after a text edit. It measures the final token
from the actual display-list placement or the positioned glyphs.
It checks row order, generated paragraphs, UTF-16 boundaries,
text, measure, terminal pen, advance, face slant and warnings.
The [originals](results/typography/closing-before.json) agree
with one another, as do the Rust targets. Only the two controls
without a mark agree across pairs. The originals have 124 final
tokens, including 12 inline squares and 26 isolated marks. Rust
has 104, no isolated marks and no inline square outlines. The
test counts the last token of a phrase even when it remains at
natural width. The two display-tag states require separate checks
of the tag itself.

The [32 geometry controls](results/typography/closing-caret-before.json)
pair wrapping and single-line versions. They include lists,
quotes, front matter, astral letters, emoji, trailing spaces,
combining marks, escaped punctuation, links and inline formulas.
The generated suffix has no Word permission in all 32 controls.
On the original hosts, selecting the last authored unit also
selects the closing mark in every case. The caret at the end of
the source lands after the closing mark. Eight of the 16 wraps
and 32 of 128 hits fall inside a surrogate pair. At 143 pt,
`Inside🦉` spans 32..40 and the isolated mark is assigned 39..40.
The pen before the mark must be checked independently of its
own geometry. The [checker](openers/closing_caret.py) pins
printing, written end position and display-list map separately.

### Chapter-local Word section starts (#2649)

The wider workspace run exposed a disagreement with a pre-existing
five-chapter expectation in [design_roles](../crates/engine/tests/design_roles.rs).
The first chapter contains prose followed by `# Later`. The
older assertion expected one section per chapter. The default
level-one heading opens a new odd page. Verify independently with
[the original writer](openers/role-sections.mjs) and
[the package reader](openers/role_sections.py). From `rust` set
the modular build and named faces as in the opener controls, and
set `d` to an empty directory.

```sh
for h in wasm native
do
  POSTEXT_ENGINE="$h" node migration/openers/role-sections.mjs "$d/$h"
done
python3 -B migration/openers/role_sections.py "$d"
cargo test --locked -p postext-engine --all-features --test design_roles
```

Both original backends write six sections. The extra first-page
header says `Opening` above the title within chapter one. With
`breakBefore.enabled` explicitly false on level one and page span
retained, both originals give the five headers from the old test.
Both variants agree with Rust in modern and legacy first-page
mode. Keep the two contracts in the Rust suite. No writer change
or regenerated Word snapshot was needed.

### TeX proof signs before #2658

The [geometry sample](results/typography/proof-squares-before.json)
includes 30 formulas at 10, 13.5 and 24 px. The original pair
agrees. The two square commands fall through to visible command
names in native inspection. At 10 px `\square` has seven paths
and width 33.14116 px against one and 7.7792 px in 1.x.
The tags on the 13.5 px page even widen the display. Of 297
native and 81 original paths, only the six unrelated formulas
have the same paint. Five complete projections agree. At 24 px,
the depth of `a+1\tag{3}` differs by 1.78e−15 px and adding it
back to the ascent gives a different height.

The [logical controls](results/typography/proof-logical-before.json)
include 70 equations with relations, operators, numbers,
scripts, fractions, fences, adjacent symbols, side labels and
`\Box`. Eight have the same MathML and Braille. Their visible
side labels differ. None match in full. Retain all comparisons
including the TeX annotation, unknown commands, unsupported
elements, Nemeth and Braille ASCII. The geometry test uses
the existing [paint comparison](math-geometry-diff.py), reports
the largest matching path delta, and requires exact dimensions.

### Statement source anchors after #2657

On `834a2d6c6` [all 32 cases](results/typography/closing-caret-direct.json)
pass through each original backend. No line split or hit bisects
a surrogate pair. Every click on the mark resolves to the
exclusive end of the source. Selecting the final unit gives the
authored ink only. The line after `Inside🦉` covers 40..40 and
the preceding line reaches 40. The generated marker, gap and
lead remain excluded from a Word correction. The original
display-list permission maps and all printed positions are
unchanged.

[Comparing all 126 page states](openers/closing_edges.py)
finds exactly four changes. In the initial `wrap-142`,
`center-new-line`, `right-new-line` and `square-new-line`
the end of `Inside.` moves from 38 to 39, and the isolated
mark's source becomes 39..39. Keep the older controls in
[the original capture](results/typography/closing-before.json)
and use [the corrected controls](results/typography/closing-anchors.json)
for native comparisons.

Repeat the #2650, #2651 and #2653 statement writer and reader
checks with this built JavaScript package. All 105 Word writer
controls per backend and the pre-change, protected and detached
groups of 456 returns each still pass on all four readers.
The focused geometry and Word suites pass 37 tests per backend.
The full JavaScript package passes 12,333 per backend, with 12
skipped. Type checking, lint and the distribution build pass.

### TeX proof signs with native outlines (#2658)

[All 30 geometry cases](results/typography/proof-squares-direct.json)
agree across direct Rust and both original hosts. All 81 outlines
match with zero measured coordinate difference. Every dimension,
scale, view box and tag agrees. The [70 logical cases](results/typography/proof-logical-direct.json)
agree on MathML, labels, diagnostics, Nemeth and Braille ASCII.
Use [the release commands](BENCHMARKS.md#tex-proof-signs-with-native-outlines-2658)
and `cargo test --locked -p postext-engine --test proof_signs`.
The feature-free build tests the paths independently of Braille.

Replaying all 1,040 book pairs at three sizes against the hosts
with label isolation gives 1,040 matches at each size, including
17,910 objects per pass. The 429 structural cases agree across
2,355 objects. The archived small and print hosts without label
isolation still differ on the same two duplicate labels at
indices 256 and 257. Keep the two host generations separate.
Comparing the pre-change and updated native `math_probe` replies
on every book pair changes only `mathMs` and `brailleMs`.
All 1,040 book MathML results and 1,000 Nemeth results still
match. 968 use directly supported Nemeth. The strict comparison
still fails on 72 pairs under #2463.

### Native geometry at a statement end before #2655

The [direct check](openers/proof_caret.py) converts the authored
boundaries through the chapter UTF-16 index and samples the actual
terminal glyph on each layout. Each point goes through both
`caret_at` and `hit_test`. Compare the upstream caret and every
selection rectangle at full precision. Only the original manuscript,
settings and two authored offsets are required. The fixture retains
the original wrap flag for auditing.

[Before changing the native path](results/typography/proof-caret-before.json)
both Rust targets return 125 of 128 correct positions through each
API. One click in the bold case lands before the closing markup and
two clicks on a link return offset 40 instead of 56. The results
match on only one caret and three selection geometries. None of the
32 printed groups match the two hosts with #2657 applied.

### Inline object gaps before #2659 and #2660

[96 documents](openers/insets.mjs) cover an inline table, a
bitmap and adjacent objects, normal and nested body styles,
paragraph margins, page cuts, authored space, proof marks
and the four gap configurations. Each edit inserts a paragraph
directly before an object. Across 192 states the paired 1.x
hosts agree, and native Rust and bare WASM agree. Across pairs
[61 projections](results/typography/insets-before.json) agree.
Text and source intervals match on all 792 surrounding rows.
135 of 208 resource boxes match, and five states have a different
page count.

For the proof ending around a pipe table the native shape has
the same 39 px table at y=74 but the final mark is at 113
instead of 125. The missing lower gap is 12 px. A local
17 px leading should also change the cell metrics and shift
the table's top to 84. Both are still based on 12 px.
An opt-out must keep the authored 19 px paragraph margin.
For comparison the running table outside the box has a physical
height of 39 px in 1.x. Its native fragment currently includes
9 px of extra grid space. The following paragraph agrees.

The original page projection counts regular warnings only.
[Rechecking both channels](results/typography/insets-findings-before.json)
finds 104 GFM conversions, 104 caption warnings and two overflow
warnings in 1.x. Correction to the initial interpretation in
`dce82004a`. The Rust probe queried `diagnostics()` alone.
`content_notices()` already exposes 208 of the 210 records.
The full warning comparison is separate under #2660.

### Placed proof signs and native carets after #2655

[53c0cf7ef](../crates/engine/tests/callouts/proofs.rs) exercises
the last glyph, empty intervals, complete character selection,
linked text, equation aliases, numbered displays, nested and empty
boxes and retained edits. Both direct Rust builds agree across
[126 states](results/typography/closing-direct.json). All 483 line
texts and sources, all page counts, expanded indices, final token
classes, advances and slants match both original hosts. Rust now
places the same 124 end tokens, 26 isolated marks and 12 inline
math objects. The initialized original formula frames in the
previous standalone group also match, giving 62 of 62 there.

Complete agreement rises from two states to 116. Keep all ten
raw differences.

- In seven states the last pen differs by at most
  2.85e−14 px. The original sums absolute segment positions.
  The native pen is local to the line. This includes three
  tightly tracked lines and both revisions of the two RTL controls.
- The two table states need a 12 px gap under #2659.
- The historical comparison of `warnings` alone misses one
  `raggedLine`. [Checking both streams](results/typography/closing-findings.json)
  confirms a ratio of 6.815037593984963 in the original host and
  the same warning kind in Rust. The two `gfmConverted` findings
  omitted by this probe are available via `content_notices()`.
  See the structured comparison under #2660.

All 128 clicks through each of `caret_at` and `hit_test`
reach the authored end. [30 of 32 complete projections](results/typography/proof-caret-direct.json)
agree across direct and original builds. A generated mark no
longer extends the selection of an adjacent grapheme. At 400 pt
`Inside🦉` ends with a 6.0009765625 px selection. The two
remaining differences occur only on narrow lines. The original
ordered-list label leaves an empty line after its suffix, moving
the next paragraph down by 12 px. At 98 pt the direct line
breaks between `Inside` and `👩‍🔬`, while 1.x moves the whole
word. The grapheme itself stays intact. The direct click resolves
to offset 43 on both layouts.

The [emphasis](results/typography/emphasis-direct.json) and
[tab](results/word/callout-pages-placed.json) controls retain
their hashes. The extra generated paragraph and its gap are
read-only. Publication output is checked separately.

### Inline object gaps in the enclosing style (#2659)

At `760f54241` the [original projection](results/typography/insets-direct.json)
matches on 182/192 states, up from 61. All 208 object indices and
pages match. 200 of 208 resource fragment bounds match, up from
135. The eight remaining differences are the four configurations
and two revisions of the same running table. `Table::bounds` is
the 39 px physical border. `Fragment::bounds` includes the grid
reservation of 48 px. The following text is at y=116 or 128 in
both. Keep those different measures explicit.

Two states with an image have an extra continuation and a different
warning. In a 135 px column with one line on each side of the
bitmap the reference retains a single 142.5 px box. The earlier
direct layout leaves one line in a continuation. Adding a second
line before the bitmap gives a legal cut and the two versions
agree. See #2660 for placement and structured evidence.

The [proof sample](results/typography/closing-insets.json)
now agrees on 118/126 states, up from 116. Both GFM table states
have the requested line of space before the separate proof mark.
All 126 positions of the surrounding text now agree. The seven
sub-pixel pen differences and the single-channel warning projection
remain visible. The 80 field states, 62 standalone states, 132
emphasis states and 32 caret controls reproduce their earlier
results. The paired compiled variants agree throughout.

### Structured content and minimum callout cuts before #2660

The first page probe missed the Rust content channel. The
[additional probe](openers/proof_quality.py) verifies both
`content_notices()` and `diagnostics()` and counts every
indexed diagnostic against the bulk view. It checks Unicode
offsets and page indices, the generated resource id and kind,
labels and the required space ratio. All 104 conversions and
104 empty captions match, including order. The 104 physical
table boxes match, including the eight rows where the outer
fragment reserves grid space. In the proof samples both GFM
conversions and the loose line match. Two image cases still
lack `calloutOverflow`.

[64 additional inputs](openers/box-cuts.mjs) test the cut with
both keep policies, text and atomic children, captions, empty
columns, continuations, title strips, a nested box, two columns
and a 0.01 px tolerance boundary. Only [58/128 complete states](results/typography/cuts-before.json)
match. The reference reports 70 callout overflows. Rust reports
42 generic frame overflows. 56 states differ in frame geometry
and 30 in page count. In an empty column the old emergency cut
can leave a one-line continuation even when the minimum is two.
An oversized first image followed by 17 repeated sentences can
also move text to later sheets while 1.x keeps the entire
remainder in the overflow area. Preserve the warning, its
location and the number of excess pixels in both cases.

### Query the final callout fragment (#2660, #2450)

The [cut corpus](results/typography/cuts-overflow.json) now
matches in 126/128 states, up from 58. All 402 sheets agree
in count. Two edited nested cases still have 37.65789473684211
px of excess in place of 1.6578947368421098. Their source
ranges agree at 8..118. The missing heads are 66 and 45 px
high. Follow #2662 for the remaining four frames.

All [192 inset states](results/typography/insets-quality-overflow.json)
agree on structured content and placement warnings. All 198
frames and 792 text rows in the [original projection](results/typography/insets-overflow.json)
match. That projection keeps two generic `[object Object]`
strings from 1.x and the eight grid reservations, leaving
182/192 exact. The separate 126 closing states agree on all
content notices. Use the typed counters for notice comparisons.

In `348207449` the [session replay](session-diff.mjs) opens
a [real overflow](openers/callout-warning.json), compares
the typed inventory, diagnostic index and preflight, inserts
a legal cut and checks the stale request and the fresh state.
All 1,581 sessions, 14,486 replies and 3,959,234 binary bytes
agree per host against the Node addon on WASM, Chromium, a
worker and Python. The Rust protocol suite passed 38 checks
and the Python client passed 67. Native tests cover removal,
restoration and index shifts across an earlier glyph warning.
The [SDK instructions](../crates/engine/README.md#check-a-callout-that-exceeds-its-column)
explain the warning code change and the risk of text outside
the printable area.

### Nested callout continuations before #2662

[32 fixtures](openers/nested-cuts.mjs) combine two independent
keep flags, multiple frame and child minima, different spacing,
titles, objects, multiple siblings, up to three levels, one
and two columns, and a line edit. The [baseline](results/typography/nested-cuts-before.json)
agrees on all 4,304 lines of text and their sources across
3,916 blocks. Only 52/256 states match completely and only 140
agree on page count. Rust produces 712 sheets against 840 and
220 excess notices against 78. Both runs identify 32 empty
captions. Only 54 states agree on all notices. A seven-line
child that permits a split should have heights 81 and 45 px
inside 102 and 66 px frames. Keeping it together should move
the whole 105 px child to the second sheet. A much longer
kept child may split until the remainder fits a full column.

### Nested callout continuations with local geometry (#2662, #2660)

At `e6124dd1b` both Rust targets match the two 1.x hosts in
[256/256 states](results/typography/nested-cuts-nested.json),
up from 52. This covers 840 physical pages, 1,470 frames, 40
objects and 4,304 lines, including origins and source ranges.
The 78 overflows and 32 empty captions match exactly. The
older [128 limit states](results/typography/cuts-nested.json)
now match too. In the two edited nested limits, overflow drops
from 37.65789473684211 to 1.6578947368421098 px with the same
source and the missing pieces restored. The preceding baseline
text originally transposed the counts of excess notices. The
[preserved receipt](results/typography/nested-cuts-before.json)
has 220 in the earlier Rust build and 78 in 1.x.

After an earlier run of 21 verses, subtracting two cumulative
heights lost 2.84e−14 px of a scaled picture. A continuation
starting with an object now takes its measured height, then
uses the prefix for the remaining siblings. All eight states
match without rounding the output. [Native tests](../crates/engine/tests/callouts/nested.rs)
check the parent chain, ranges, continuation flags, minima,
undo, retained snapshots and a footnote in the last piece
through three levels. See [SDK traversal](../crates/engine/README.md#follow-the-contents-of-a-split-box).

The two Rust targets reproduce the previous controls for 192
inset, 126 proof, 80 title and tab, 62 standalone statement,
132 emphasis and 234 isolated chapter states. The typed
inventories for insets and proof signs also pass. Earlier open
differences in those controls stay visible. This comparison
covers running boxes. It does not establish parity for the
separate threading rules of composed frames.

### Proof signs before the Word corrections (#2661, #2663)

Use the [43 sources](openers/word-proofs.json) and compare
every member of each pair of 129 Word packages and 215 page
exports across hosts. The [first Word run](results/word/proof-documents-before.json)
misses nine normalized facsimile strings. The [current Word run](results/word/proof-documents-placed.json)
matches all 43. There are still 30 different fixed stories
and 20 different face sequences. The reference has 28 tabs
and Rust has none. The two editable formats add a generated
square after `formulaEnd`. The equation atom stays intact.

[Before](results/word/proof-pages-before.json) and
[after proof placement](results/word/proof-pages-placed.json),
the two Rust targets agree byte for byte within a generation.
PDF text differences ignoring spaces drop from 13 to four.
Three are missing-glyph controls in `astral`, `joined` and
`wrapped`. 1.x also omits a task check. Four page renders
differ and three tag trees differ, including block quotes.
Both current writers pass 40/43 PDF/UA-1 checks and 40/43
PDF/A-2u checks. The old Rust writer failed `solid` too.
Do not publish the missing-glyph samples as conforming PDFs.
Each writer passes 86 EPUBCheck checks. Eight copy differences
remain in each HTML or EPUB projection, including list markers
and formula representations. IDML order differs in `table`,
where the generated sign follows the cell stories in Rust.

[LibreOffice 26.8.2.2](results/word/proof-office-before.json)
opened, printed and re-saved 129 facsimiles. The original
map survived in every archive. On the first prose control
1.x printed the sign at 386.5 pt. The old and current Rust
documents printed it at 128.2 and 128.166 pt. In `literal`
the authored x stayed at 125.867 pt while the generated one
moved from 386.5 to 134.007 pt. In `narrow` the desired x is
94.6 and Rust has 60.316. Printed text still differs in
`header` (a clipped title in 1.x) and `joined` (missing
glyphs and reordered text). The test machine substitutes
Linux Libertine and Frank Ruhl Hofshi. This does not establish
Microsoft Word behavior.

In the [802 returns](results/word/proof-reviews-before.json),
both JavaScript readers satisfy 774 complete expectations.
They produce 27 wrong sources, including eight unchanged
facsimiles from 1.x. A correction elsewhere can cause the
same problem. The 1.x writer marks `*Inside.*` as italic
in the map even when it prints upright in an italic box.
The compatibility reader applies an unwanted format edit to
32..41 and writes `Inside.`. Rust leaves that source intact
but skips eight genuine formatting changes. The test also
covers the two resource cells without a catalog address and
32 generated changes. [Saved copies](results/word/proof-saved-before.json)
reproduce the eight losses. Two more links gain unwanted
stars in the compatibility reader when a face style becomes
direct italic on save. All 129 saved sources survive the
Rust reader, which skips fixed format edits at this point.

### Direct and inherited italic in a Word return (#2663)

Use `d4ccc40d8` for the first protected reader and the writer
that records direct italic separately from the source. The
[fixed layout comparison](results/word/proof-documents-upright.json)
checks all 129 packages from each writer. The 1.x pair agrees
and so do the two Rust targets. Across implementations, the
number of different fixed face sequences falls from 20 to 13.
These 13 are detached bold statement labels using a character
style in Rust. The link still covers a space between two
words in Rust. Its two 1.x anchors leave the space out.
The [independent print](results/word/proof-office-upright.json)
now agrees on the face used for `coast` in every case.

All four readers satisfy all 802 expectations on the same
[previous files](results/word/proof-reviews-guarded.json),
up from 774 on either JS host and 794 on either Rust target.
This includes 260 unchanged results, 508 corrections, 32
protected generated edits and two unmapped resource cells.
The [new packages](results/word/proof-reviews-upright.json)
also pass 802/802 on every reader. Two cases change category.
Only new maps prove that an absent tag means the writer's
ordinary italic really was removed. A missing `w:i` in an
old file alone is ambiguous. Explicit `w:val="0"` can still
represent intentional removal. The optional `sourceItalic`
on a fixed format run distinguishes an authored italic from
one inherited from a style. It grants no source address.

The [tracked corrections](results/word/proof-tracked-before.json)
add 22 requests with `w:del`, `w:ins` and `w:rPrChange`.
The former JS reader can change `coast` to `shore` but also
turn `***Both***` into `**Both**`, removing emphasis from a
different word. Four source checks fail. The earlier Rust reader
misses six format corrections. Now both the [earlier](results/word/proof-tracked-guarded.json)
and [new files](results/word/proof-tracked-upright.json) give
18 corrections and four clean controls on all four readers.
The history inside `w:rPrChange` cannot apply itself.

The [129 earlier saves](results/word/proof-saved-guarded.json)
and [86 new saves](results/word/proof-saved-upright.json) from
LibreOffice 26.8.2.2 return without edits on all four readers.
The 5,299 earlier revisions of boxes, sections, figures, labels,
headings and listings replay with their original results on each.
For previous imports check the original Markdown even when the
reviewer edited only a different paragraph. This includes
italic links and a bold word nested in emphasis. Confirm a
deliberate removal manually when its only evidence is a deleted
tag in a legacy file. Reopening a saved manuscript cannot
recover delimiters removed by an earlier import.

### Position an inline sign in Word (#2661)

The [earlier Rust story](results/word/proof-documents-upright.json)
preserves visual emphasis but loses the unusually wide space
between text and its proof sign. Substituting spaces or adding
a stop at every run can both change the source delivered to a
reviewer. In `eb19c29f2` the native Word writer collects eligible
stops across a paragraph, checks that the first following
stop will be the intended one on every line, and records the
replacement tab as unowned. On a tight final line it preserves
the justified break, separating a preceding ragged paragraph
within the same bookmark where necessary. A detached number
uses its own face even when there is no corresponding source.

The [new projection](results/word/proof-documents-aligned.json)
compares both JS hosts and both Rust targets on the same
129 outputs. Among the 43 positioned files the unmatched
counts for stories, faces, stops and breaks fall from
30, 13, 28 and 30 to zero. One flag differs. The native
hyperlink includes the space between `the` and `coast`.
The JS writer uses separate links around the two words.
Preserve the single navigation target including its space.
Both editable designs still add a square to `formulaEnd`
in Rust. Their full story, color and break checks remain open.

| Printed origin in pt | Earlier Rust | Native with stops | 1.x |
| --- | ---: | ---: | ---: |
| Prose, closing x | 128.166 | 386.5 | 386.5 |
| Narrow, closing x | 60.316 | 94.6 | 94.6 |
| Literal, authored x | 125.867 | 125.867 | 125.867 |
| Literal, closing x | 134.007 | 386.5 | 386.5 |

The [earlier](results/word/proof-office-before.json) and
[later](results/word/proof-office-aligned.json) independent
prints use LibreOffice 26.8.2.2. Compare `firstn` to `gapped2`.
All 43 pairs give the same visible x positions in the latter
run. The two writers can still agree on a misplaced sign
on its own line (#2664). One header loses the end of
`Lemma 1 (Plan A)` in the JS output. Both can clip the end
of `wrapped` under font substitution. Inspect the printed
result before use. These are separate from recoverability
of the manuscript. All four readers recover the expected
source on the [802 revisions](results/word/proof-reviews-aligned.json)
and [86 saves](results/word/proof-saved-aligned.json). The
456 controls for longer numbered passages also pass.

Two points stayed open in the editable designs. Words in bold
and italics now take the ink of the bold, as the page paints
them (`words_in_bold_and_italic_take_the_ink_of_the_bold`).
The square after `formulaEnd` stays: the page has it after the
last display of a proof, 1.x leaves it out of the editable file
alone, and it is recorded as generated, so that a review gives
back the source without it.

### Replay the book corpus after direct emphasis (#2633, #2663)

Read the same 664 books in 1,664 chapters with no executable
search path. In each of two JS recordings and the earlier
private archive there are 1,578 positioned and 1,586 editable
returns. All 9,492 still satisfy the [recorded
source checks](results/heading-word-corpus-hidden.json) in the
native reader built with `eb19c29f2`. Every original ZIP is
identical across the two JS recordings. Each of the 914
positioned and 922 editable corrections matches on expanded
member names and contents, allowing different ZIP timestamps.
The private originals are checked against their own earlier
digests. Keep the existing opt-in limits for large trusted
documents. This replay exercises the reader with previously
exported inputs. It does not regenerate the books with a
different writer.

### A proof mark alone on its line in Word (#2664)

Both writers previously placed a generated letter at 44.75 pt
when the only thing preceding it was an advance with zero
text. The right edge of the measure was 391.75 pt, with a
4.73 pt glyph starting at 387.02 pt. See the [earlier
coordinates](results/word/proof-positions-before.json).
Matching the two writers alone had missed this error.

With `88924cff0`, the fixed Word export pins the isolated
sign to the end of the line, without adding a tab or any
new text. Rust uses the generated span and the actual pen.
The JS integration uses the empty leading run, the physical
end and a wholly unowned line. Neither change alters the VDT.
When the sign wraps off an authored line, the preceding line
keeps its own alignment and its source. Tests exercise a
rotated box, RTL and vertical exclusions in JS, and a real
two-line paragraph ending in `Inside🦉` in Rust.

The [package comparison](results/word/proof-positions-isolated.json)
identifies exactly eight changes in 129 outputs from each
writer. Only the alignment and the side of the two-point inset
change in one paragraph in `word/document.xml`. Bookmarks,
positions of all drawing anchors, hyperlinks, revision maps
and all other expanded bytes are unchanged. Of these eight
changes, one affects the unowned, nonbreaking placeholder
for a separate equation. The seven visible x signs are
in `code`, `table`, `heading`, `formula`, `both`, `nested` and
`emptyPlain`. The [full comparison](results/word/proof-documents-isolated.json)
includes both targets of each implementation.

In [LibreOffice 26.8.2.2](results/word/proof-office-isolated.json)
the seven signs move from 44.85 to 386.6 pt with Linux
Libertine G on both sides. The remaining 0.42 pt difference
from the composed origin includes substitution and office
rounding. The authored x in `literal` remains at 125.867 pt,
the inner sign in `both` at 378.25 pt. Each reader matches
[802 expected returns](results/word/proof-reviews-isolated.json)
and all [86 independent saves](results/word/proof-saved-isolated.json).
The 35 numbered examples retain their 105 packages and all
456 review outcomes. Font substitution can still hide text
in `wrapped` and `header` even after a successful review.
See [#2665](https://github.com/drnachio/postext/issues/2665).

### Substituted faces in callout boxes before #2665

The [21 controls](openers/word-fit.json) include one and two
columns, RTL and vertical titles, tabs, links and numbered
text on a very tight line. The first run measures all weights
with regular EB Garamond as in the earlier tests. The second
measures the bold face with the CLI's actual 700 file.
For each set, compare the ordinary fixed DOCX to an export
with those authorized faces embedded. All 42 packages in
each set agree within each of the two host pairs. The
[regular](results/word/fit-prints-before-regular.json) and
[bold](results/word/fit-prints-before-bold.json) results
include text and origin digests from 168 independent prints.
The same 168 files saved again with LibreOffice 26.8.2.2
passed the original map check. The four readers restored
all 168 originals and all 168 saves without edits.

With a 363.5 pt title slot, the original JS writer gives
`Lemma 1 (Plan A)` a box of 81.55 pt or 86.885 pt depending
on weight. Without embedding, the end of the label is
invisible on this machine in seven of the first set and
six of the second, including vertical and RTL controls.
The native box is 367.5 pt. In RTL the native title starts
near 28.15 pt. The composed origin is
314.2 pt for regular metrics. The neighboring RTL body
also loses its 16.5 pt indent (#2666). These are separate
alignment defects.

Both unembedded writers lose the second line of `wrapped`,
`ascii`, `plain` and `break` with regular metrics. In `ascii`
the reader prints only `In-` of `Inside!`. This reproduces
without a missing glyph. Embedding regular restores the
line. Providing the true bold metrics changes the first
break and restores the text even without embedding on this
machine. The manual check covers this renderer and its fonts.
It leaves Microsoft Word and other environments open.

### Callout titles and prefix fit on paper (#2665)

Repeat the [face substitution test](#substituted-faces-in-callout-boxes-before-2665)
using [the same controls](openers/word-fit.json). In the
[regular](results/word/fit-prints-pinned-regular.json) and
[bold](results/word/fit-prints-pinned-bold.json) runs, 84/84
pairs now have the same visible non-space text in LibreOffice
26.8.2.2. All thirteen clipped titles recover their final
characters. The RTL control starts at 303.35 pt in both
unembedded versions, up from 28.15 pt in Rust. With the
regular face embedded they both start at 314.25 pt, within
0.05 pt of the composed origin. This measures the title only.
Body indents in the same file remain open in #2666.

Of 84 packages per writer, 40 change in 1.x. Only title
width or vertical extent and, for RTL, the horizontal position
needed to retain the old right edge change. The 363.5 pt title
now has a 365.5 pt box and a 2 pt start inset. In Rust, four
packages change, all limited to the paragraph alignment and
indents of the RTL title. Retain the same run XML and review
maps. Both target pairs agree on bytes. The four readers
restore 168/168 originals and 168/168 re-saves each. Rechecking
the earlier 105 title and 129 proof files, Rust retains every
byte and 1.x changes 18 and one respectively. The 456 title
and 802 proof reviews all pass per reader.

**Text can still disappear on paper while remaining intact
in a saved DOCX.** For `wrapped`, `ascii`, `plain` and `break`
with regular metrics and substitution, the two writers now
raise `unfitted-line-prefix`. All four still clip on this
machine. The bare benchmark adapter only returns bytes. Test
the warning on the direct API and both JS hosts. With actual
bold metrics or with embedding, all four retain their final
lines and none raise the warning. The warning identifies a
risk. It cannot predict every substitution or office program.

In a separate 72-print experiment, increasing the width
by 8 pt restored one line but moved its closing mark by 8 pt.
An extra 15 pt of height put the new baseline at 93.5 pt,
below the box ending at 89.75 pt. Disabling wrapping pushed
a mark outside its slot and lost it on a narrower page.
`w:fitText` did not repair the print. Preserve the composed
positions. Supply the actual faces and check the final print.

### Word paragraph measures and continuations before #2666 and #2667

[Thirty-three inputs](openers/word-bidi.json) exercise
single lines, first and hanging indents, start, end,
justification and centring, hard breaks, a tab in prose,
a link, lists, quotes, callouts, pages and columns.
Arabic and Hebrew use the existing OFL IBM Plex Sans
fixtures. The mixed paragraphs contain digits and Latin text.
The tab in Markdown becomes a space in both exports.
Include an LTR paragraph, an LTR hanging indent and
vertical text. Use regular metrics and both embedding modes.
The Arabic and Hebrew packages with embedding also include
EB Garamond for the other configured styles.

The [original comparison](results/word/bidi-before.json)
checks 66 packages and 90 text boxes per host. Native and
bare Rust agree, as do the two original hosts. Across
writers, every box agrees on the visible story, role,
turn, tab and break counts. The packages differ in physical
boxes in 32 of 66 cases and in paragraph direction,
alignment or indentation in 28. With a 380 pt frame and
a 363.5 pt first line in RTL, the unembedded native file
prints the full stop at 369.5 pt while 1.x prints it at
353 pt in LibreOffice 26.8.2.2. A wrapped paragraph loses
its 540 twip first-line indent. A hanging paragraph loses
the corresponding displacement on the following lines.

Compare the PDF character origins separately from the Word
files. With embedded faces all 33 pairs have equal visible
non-space text, with different pen positions in 26.
With substitution, 27 pairs differ in positions and
six in text. In `many` the embedded files each print
83 non-space characters. The unembedded versions yield
57 in 1.x and 61 in Rust. Extracted Arabic and Hebrew
text order is specific to the reader. These comparisons
do not establish logical reading order or Microsoft Word
behavior.

### A closing break removed in an independent save before #2667

[Import checks](results/word/bidi-reviews-before.json)
use the same 132 DOCX files. Preserve the map through the
independent save and test originals, re-saves and real
edits separately. The four readers restore all 132 originals
and apply the expected 132 corrections, including changes
in Arabic, Hebrew and at the end of multi-page paragraphs.
Only 128 of the 132 independent saves return the exact
source. The older 1.x JS readers reproduce the same four
failures.

In `continued` the first part ends at UTF-16 195 and the
next begins at 196. A generated line break justifies the
last line. LibreOffice drops the final `w:br` while keeping
the words. In both embedding modes and for both writers
the readers then report deletion of the space at 195..196
as an applied correction. `the headland` becomes
`theheadland`. The next column in `columns` retains its
preceding break in this reader.

In a [second experiment](results/word/bidi-reviews-edges-before.json)
remove that one break explicitly on both layouts when still
present, using both the originals and saved copies. Preserve
the map. Correct either word, both words or neither. All 64
trials per reader lose the space, including `overthat` for
the intended `over that`. This simulated loss concerns a
separator at the end of a fragment. A join inside a single
text box is tested separately.

### Protecting a continued Word paragraph (#2667)

The same [396 returns](results/word/bidi-reviews-retained.json)
now give 264 clean imports and 132 intended edits in **each**
reader. The [64 independent boundary cases](results/word/bidi-reviews-edges-retained.json)
give 16 clean imports and 48 intended edits. This includes
corrections to the first word on the next page, both embedding
choices and both writers. Every changed source is checked as
a complete string. The 1.x JS readers use the two original hosts.
Rust runs with an empty executable path and in a WASM instance
without imports. The input and request digests agree with the
[two prior results](#a-closing-break-removed-in-an-independent-save-before-2667).

When two returned parts of a block are present and in source
order, the review readers recognize a generated closing break
by its unmapped position outside any atom. They restore a
missing break in the comparison buffer. They match corrections
on either side independently so that a letter common to both
corrections cannot be matched across the separator. Newline
restoration also shifts the positions of later comments,
tracked changes, equations and character styles. This leaves
the source, saved Word file and map untouched.

An absent generated closing break alone cannot express a request
to join the two words across boxes. Make such a change in the
source. A deliberate join inside a single box is still an edit.
Code blocks, authored breaks, missing parts, an explicit space
and overlapping ranges stay on their existing paths. Targeted
tests also cover a generated hyphen, a supplementary character,
comments and an edit following a split. The four readers replayed
7,954 earlier review requests apiece with no changed results.
This covers previously recorded approvals and conflicts as well
as edits. It does not characterize arbitrary DOCX editors.

### Proof signs on lines with a different base direction before #2655

The right-to-left callout in the Word trials exposed an earlier difference in the composed line. In a
right-to-left frame containing the Latin line `Inside. x`,
the host widens the separator before the sign to fill the
measure. The native line kept the natural width. In the
[direction cases](results/typography/closing-direction-before.json)
this gives 342 px against 38.408203125 px with 10 pt Open Sans
at 72 dpi. The final glyph already starts at 29 px in **flow**
coordinates in both versions. Comparing only the sign misses
the displaced body.

Run 64 original and 64 edited states. Cross both directions
with physical and logical alignments, numbered and plain
paragraphs, a titled box, a quote, a list, italic text, math,
no mark, six measures, Arabic text and mixed digits. The
line text, closing token, source intervals, widths of signs and
slants agree in all 128. Line boxes and baselines agree in
76. Of 18 differences in sign position, four are isolated
Arabic signs in left-to-right frames and 14 are below
6e−14 px. Two states also differ in the title origin and
four in a word division warning. The complete comparison
passes in 60 states. All recorded differences are retained.

### Right-to-left measures on paper after #2666

A [language control](results/word/bidi-locale-before.json)
separates the choice of proofing language from the position
of the paragraph. This corrects the native test setup. The
older English override is still reproducible. Matching
language first changes three parts of each of twelve native
packages (`docProps/core.xml`, `word/document.xml` and
`word/styles.xml`). With substituted faces this changes pen
origins and fonts in three Arabic controls and the extracted
text in one. All embedded print measurements and all 1.x
files are unchanged. The two sets have the same aggregate
counts of layout disagreements.

[After placement](results/word/bidi-placed.json), compute the
right edge as the line origin before alignment plus the
available measure. Derive a first or hanging indent from the
difference with the next line. Logical end and center account
for the physical edges they use. A reflected list marker
sits in a separate right-aligned paragraph, with direction on
the run. 1.x now updates the left coordinate when the actual
marker advance becomes available. The former 12.1 pt estimate
for `1.` became 7.81 pt, moving the printed number 4.3 pt
left when its right edge should have stayed fixed.

Only the main story changed in 54 of 66 native packages and
two embedded JS packages. The scope check accounts for all
72 and four changed shapes respectively, including splitting
or merging the numeral and dot. The review maps and all other
parts stay byte-identical after decompression. No differences
remain in paragraph direction, alignment or indentation across
writers. Two physical box comparisons still differ, both from
the additional left inset on the callout title (#2665).
The body in the same example has a separate pen difference
on its proof line (#2655). The 1.x hosts match each
other byte for byte, as do the native and bare Rust runs.
Another 318 earlier documents per host retain every byte
except four native `rightToLeft` documents where only placement
outside the title changed.

With LibreOffice 26.8.2.2 all 66 pairs agree on non-space
text, faces and page count. In `single` the final stop now
prints at 353.0 pt without embedding and 354.65 pt with
embedding on both writers, recovering the 16.5 pt indent.
Pen differences fall from 27 to three without embedding
(`startHang`, `endHang` and `centredHang`, letter spacing
on blanks) and from 26 to one with embedding (`title`).
[The original review procedure](#protecting-a-continued-word-paragraph-2667)
passes on both groups of new saves in each reader, 396 and
64 inputs per group.

**Print risk.** Physical edges can match even where a
substitute hides more text. The `many` example loses a further
four characters on the native path, falling from 61 to 57.
The embedded pair prints 83. Eleven of 33 controls yield
fewer non-space characters without embedding. This includes
a left-to-right example, an Arabic paragraph, a split across
columns and a page continuation (#2668). Exact agreement
between the writers can reproduce a defect. Re-importing all
the text does not establish that it was visible on paper.

### Book review after restoring closing breaks (#2633, #2667)

All 9,492 recorded returns pass `word-corpus.py` against
[the existing verification data](results/heading-word-corpus-hidden.json).
Each of the two original JS recordings and the earlier archive
covers 664 books, 1,664 chapters, 1,578 positioned returns and
1,586 editable returns. All 664 untouched archives in each
design are identical between JS recordings. The 914 and 922
corrected copies respectively agree in every expanded member.
The [slowest correction](BENCHMARKS.md#book-review-after-retaining-continued-gaps-2633-2667)
and its original were then read 12 times each by both native
versions. No reference or manuscript was rewritten.

### Visual order and closing gaps after #2655

The updated [direction corpus](results/typography/closing-direction-visual.json)
has identical line boxes and baselines on all 128 states
(previously 76). The first and last source offsets, closing
tokens, widths of signs, slants, generated text, markers, page
frames and logical order still agree. Strict comparisons of
all fields pass in 108 states, up from 60. The 14 remaining
pen differences are below 6e−14 px when translating local
positions through the reflected frame. Two states retain a
different title origin, and four have a native word division
notice absent from the reference channel. The 126 previous
closing states are unchanged on both Rust targets.

The Latin line now uses the full width in a mirrored frame.
An isolated Arabic sign also receives the initial gap when
its run order permits it. In a 24 px line starting at 29 px,
the pen in flow coordinates moves from 29 to 42.87 px for
a 10.13 px isolated sign in a left-to-right frame. Reordered
text retains the natural separator. Tests cover clicks,
selection of an astral letter, the uneditable sign and
equality of a new composition with the edited snapshot.

### Printed spaces and title edges after #2655 and #2666

The [spacing check](openers/bidi_spacing.py) expands runs
to compare each character, all its properties and all other
markup. Exactly 52 blank advances changed in four of the 66
native documents. In the embedded `title` case the space
before the closing sign now carries 6,237 twips. Without
embedding, three hanging paragraphs stop applying the
letter adjustment of −2 twips to each of 17 spaces. The
justification allowance is separate. All 1.x packages are
untouched. No review map changed.

A correction to the earlier explanation matters for this
comparison. The two remaining package differences in the
`box` field are in the **title** of the callout. They arise
from the extra 2 pt of left room in the native title box
(#2665). Both writers pin the same right edge. The earlier
difference in the body pen was in the spacing of the text
inside equally sized boxes. Verify both observations
separately. The 66 pairs now have matching non-space text,
glyph origins to four decimal places, faces and page counts
on LibreOffice 26.8.2.2. The 396 independent reviews and
64 modified gaps again pass in each of the four readers.
The print result still includes the shared substitution
problem in #2668.

### Substitution in multi-line Word text boxes before #2668

The [independent print](results/word/body-substitution.json)
covers all 15 of the 33 documents containing a multi-line
body or list. Repeat both original exports and the office
run. The test compares character **counts by code point**
between Word text boxes and the PDF after NFKC and removal
of whitespace, allowing changes in extraction order. It also
hashes the pixels at 144 dpi and counts dark RGB components
below or to the right of the original enclosing boxes with
half a point of tolerance. These pages have white margins
and no running text. The counts apply only to these controls.
Generated hyphens are part of the comparison. A complete
count alone is insufficient to prove spelling, visibility
or reading order.

Try one change at a time in copies of the 15 unembedded
documents from both writers. Verify the modified XML and
all other members before reading each print. There are 120
experimental copies. The table counts examples per writer.
Both writers yield identical results on this set.

| Treatment | Incomplete text | Ink below | Ink beyond right edge |
| --- | ---: | ---: | ---: |
| Original without embedding | 11 | 0 | 0 |
| Embedded | 0 | 0 | 0 |
| Disable automatic wrapping | 6 | 0 | 6 |
| Add one 15 pt line of height | 4 | 11 | 0 |
| Add 12 pt of width | 3 | 0 | 13 |
| Ask the reader for normal autofit | 11 | 0 | 0 |

All eleven affected cases reveal ink below the original
frame when granted one more line. In `many` the added height
recovers only four of 26 missing characters. Turning wrapping
off recovers all 26 but exceeds the original right edge.
Extending the width moves even the short `hardBreak` control.
The embedded versions use the measured faces and fit here.
These are LibreOffice 26.8.2.2 observations. The same font
policy in another application may give different results.

Use the `--bidi --source-locale` outputs and office directory
`R` from [the mirrored paragraph check](BENCHMARKS.md#word-paragraph-measures-on-mirrored-pages-after-2666)
with the corrected proof sign and blank spacing. Set `T` to
a fresh temporary directory. Convert the copies under `T/in`
with the same private office profile and fonts.

```sh
o=migration/openers
python3 -B "$o/body_substitution.py" "$R" "$T" --prepare
mkdir "$T/pdf"
"$soffice" "-env:UserInstallation=$profile" --headless --convert-to pdf --outdir "$T/pdf" "$T/in/"*.docx
python3 -B "$o/body_substitution.py" "$R" "$T" --check migration/results/word/body-substitution.json
```

### Flowing columns before #2622

[64 documents](openers/columns.mjs) each run under current
rules and the historical opt-out. Insert a paragraph at
the start of the group and recompose. The two 1.x hosts
agree over all 256 states. Optimized native and bare Rust
also agree with one another, including retained versus
fresh layout. [The cross-engine comparison](results/typography/columns-before.json)
matches only 108 complete states, **all** in the historical
opt-out. The reference places 196 frames, 3,137 blocks of
ordinary text, headings, quotes and list entries, 3,852
lines and 16 markers on 384 pages. Rust places 68 frames on
438 pages. Page labels agree in 227 states, line positions
in 114, source intervals in 230 and frame geometry in 116.

For `plain`, six one-line paragraphs fit three to each side
of a 13 px gap at x = 20 and 206.5. “After.” should begin at
y = 72. Rust placed that paragraph at y = 111. In `manual`
the explicit starts 5 and 9 put four paragraphs in each of
three 111⅓ px slots. The original issue also affects real
specimen and drill books. Controls include cuts inside a
paragraph, streams of unequal length, a rule, body or page
span, lists, titles, a nested box, a picture, notes and
unknown flow. The projection checks body positions and the
effect of a note on flow. Check the note's own geometry and
the style and paint of each rule separately in native tests.

### Principal page columns before #2669

[Five layouts, six lengths and two settings](openers/principal.mjs)
yield 120 states after including an insertion. The Markdown
contains **no fences**. Both original hosts are invariant
under `layout.flowColumns`. Verify both pairs of targets
and [record all differences](results/typography/principal-before.json).
The native preview matches text and source offsets in all
120 states, body placement in 84, page sequences in 93 and
every field in 54. At 44 paragraphs of one line the opt-out
yields five pages in Rust versus three in the two-column
original and two in the three-column original.

18 states use ordinary equal-width frames and differ only
under the opt-out. The other 48 differences involve
`oneAndHalf` (#2670). A 33% side frame at 500 px with a
12 px gap measures 165 px at x = 355 in the original and
161.04 px at x = 358.96 in the native preview. A float-only
frame remains in the original VDT when empty. These checks
use short lines so they cannot establish wrapping parity
between unequal measures.

### Fixed body warning after #2668

The [independent print](#substitution-in-multi-line-word-text-boxes-before-2668)
shows why a successful Word round trip can still conceal
missing lines on paper. In the fixed writer, check
`unfitted-body-lines` before delivering a document. It
flags a horizontal multi-line body, quote or list box
with a separate space run, an internal space and a word
whose advances are unavailable. A generated prefix with
the more specific risk keeps `unfitted-line-prefix` on
that box. Both warnings are advisory. Each code is emitted
at most once per export. Rust records the first affected
page and source in these controls. JS delivers the warning
to `onWarning`. The bare test adapter returns the recorded
diagnostics separately from the archive.

[Repeat the check](BENCHMARKS.md#fixed-body-warning-after-2668).
On all four targets the new warning identifies 14 of 33
unembedded documents, including all eleven incomplete
prints and three that print fully here. No embedded control
triggers it. The adjacent 318 cases per writer check the
two weights, the prefix, ordinary text, links and tabbed
boxes. All 384 archives per target retain their previous
bytes. This preserves existing import evidence, including
the [continued paragraphs](#protecting-a-continued-word-paragraph-2667).
There is no general guarantee of visibility with substituted
fonts. Embed the actual measured faces where licensed and
inspect the last lines on the destination system. The check
does not simulate Microsoft Word.

### Principal page columns after #2669

[Repeat the opt-out comparison](BENCHMARKS.md#principal-page-columns-after-2669).
Both Rust builds preserve all 60 pairs of original and
modified layouts when toggling `layout.flowColumns` without
a fence. In the 44-paragraph example the single, double
and triple layouts use five, three and two sheets. Native
agrees with both 1.x hosts on all 120 page sequences, all
2440 rows of text and their sources, 102 body placements
and 72 complete states, up from 54. All 48 residuals use
a side frame (#2670). The [separate fence set](#flowing-columns-before-2622)
gains four matches, to 112 of 256, before any changes to
the group layout itself. The native tests also check that
a note anchored in the second column stays there and the
45 existing retained-edit tests pass.

### The citing index on a column note before #2671

The original #2622 probe counts paragraph-like fragments
in Rust, including notes, while reading the 1.x body from
the principal columns. A separate [note probe](openers/column-notes.mjs)
reads each note from the page's floats and checks its
source, placement and occupied area separately. The
`flow/note` and `legacy/note` documents retain their
original source and insertion.

Compare the first placed inline segment carrying the
note ID with the note's exchange index. Both 1.x hosts
give the wrong index to [122 of 200 notes in 74 of 116
states](results/typography/note-anchors-before.json).
`Shore[^n].` cites the note at index 3. The note takes
index 12 from `After.`, which follows the group. After
insertion it takes 13 instead of 4. The control with the
historical opt-out has the correct 2 and 3. Vertical
spreads can assign every note the index of the first
paragraph on the receiving page. The difference concerns
reading order. The note's source still addresses its
definition.

The [independent check](openers/note_anchors.py) computes
a second hash at baseline, replacing only those 122
indices with the first citing indices. It keeps both
initial hashes. Repeating the control with the 1.x
modules rebuilt at 12682f782 gives the same record.

### Horizontal and vertical note settings before #2672

The [96 documents](openers/note-modes.mjs) exercise two writing
directions, column and spread placement, implicit numbering and
all five explicit scopes. Each has a second state with either
an extra paragraph or a digit inserted directly before the
call. The marker cases compare one and ten calls at normal
size and as superscripts, requesting 0, 1 or 2 upright digits.
In 1.x a value of 1 resolves to 2. Compare the resolved placement
and numbering as well as configuration warnings, independently
of placement warnings.

In the [baseline](results/typography/note-modes-before.json)
both 1.x hosts agree. Both Rust targets agree. All 864 first
callers match and all 336 pages are present. Only 64 of the
192 complete states match between implementations.

* All 48 horizontal spread requests miss `unknownConfigValue`
  at `footnotes.placement` in Rust. Twelve reserve the notes
  on a different page. Six also change the call text.
* In 80 vertical states the body width differs. With one
  superscript after `Shore` at 10 px, 1.x advances 5.83 px
  for the digit. The native line uses 3.3334619140625 px.
  Disabling upright digits makes both use the latter width.
  Eight of the 80 also differ on the note beginning with 10.

The [probe](openers/note_modes.py) counts configuration findings
separately. The original Rust engine has no structured note
settings warnings. The recorder asserts that it has no
`unknownConfigValue` diagnostic before recording the empty list.
Two direct tests first reproduced the horizontal placement
error and the missing upright superscript.

### First visible caller on each reserved note (#2671)

Keep one caller per note ID, including those held across a page
or spread. The [updated 1.x result](results/typography/column-notes-indexed.json)
on each host matches the independent transformation made before
changing the pipeline. Only 122 indices change. Both native and
bare Rust already return all 200 first callers. All four hosts
now agree on every note's ordinal. This includes the old
`columns/flow/note` and `columns/legacy/note` controls and their
edited versions. Both bodies, areas and sets of note lines match
when extracted independently.

The complete [earlier comparison](results/typography/column-notes-before.json)
matched 36 of 116 states. This correction raises that to 82.
Of the other 34, 20 are valid vertical spreads with different
call widths and 12 defer notes in a horizontal book (#2672).
Two relate to the cuts of a long group (#2622). One of those
two produces a Rust `float-convergence` warning. The distinct
control sets let us check placement separately from caller identity.

Run `column_notes.py` as [documented](BENCHMARKS.md#caller-identity-and-note-areas-after-2671) with `--check` and both records,
adding `--verify` for the corrected writer. The full TypeScript
suite at this step passes 12,369 tests with 12 skipped in each
host. All four targeted assertions failed before the change.

### Read and edit an authored column group (#2622)

[The independent replay](results/typography/columns-groups.json)
matches 252 of the 256 original and edited states, up from 108.
All 384 pages and all 196 frames agree across both 1.x hosts
and both Rust builds. Count 3,137 body blocks, 3,852 lines,
16 list markers and four pictures in the reference. All the
placement and content payloads agree, including two narrow
groups, four unsupported flow values, four empty captions and
four callout overflows. For every retained edit the native and
bare probes also check a fresh composition. Test the fixed
frames separately. They share the legal cuts and balancing
solver. Their geometry still comes from the template.

The original probe counts four states with a footnote differently
because it reads the 1.x body and omits the page's floats. The
Rust side reads all paragraph fragments including notes. Keep
that discrepancy in the record. The [note comparison](openers/column_notes.py)
checks those same four states with both surfaces, including
the authoring ranges and the position in reading order (#2671).

On the native side, `Fragment::column_group` identifies the
outer transparent frame. An inner group lives on the enclosing
`Callout::groups`. A slot can be empty in a parallel continuation.
Check the children through their half-open ranges, including
nested boxes. Test the parent, the line, the caret, the selection
and the divider rectangles. Use `Snapshot::column_notices` to
inspect fences independently of resource warnings.

The [session control](openers/session-columns.mjs) starts with
six 22.5 px slots and five dividers. Changing the attributes
reduces this to two groups of three children, one divider and
no notices. The UTF-8 start of the fence is one beyond the
UTF-16 start. Check `columnGroups` before reading the frame and
calling `columnNotices`. The Rust protocol and Python tests
reject stale revisions. With IDML import and raster enabled the
addon, bare module hosted in Node, Chrome, a Web Worker and
Python agree over 1,582 sessions, 14,503 replies and 3,959,234
binary bytes each. A separate 102 retained states and 55
publications pass in each of the two Node hosts.

### Pending calls at a cut before #2622 and #2673

[Notes across cuts](openers/note-cuts.mjs) expands the 191 pt
case with a following line. The first 130 px piece of the
group starts at y = 33. At the column foot, y = 171, just
8 px remain. The notes require 29.5 px. In 1.x the two
definitions appear on page 2. In Rust they force the group
to 104 px and move four paragraphs forward. Inserting a
paragraph in the group produces a `float-convergence` warning.

The [192 states](results/typography/note-cuts-before.json)
contain 384 notes. 1.x places 250 away from the calling
column and native Rust 58. There are 44 native convergence
warnings. Both Rust targets agree on 323 pages and both
1.x hosts on 322 pages. 60 complete states coincide.
All first callers are present. An order difference in four
states still affects the ordered sequence of indices.

[The terminal set](openers/last-notes.mjs) omits the next
paragraph in the affected examples. In 1.x, 49 of 128 states
have lines or frames in the note area, including 37 with
intersecting body and note line rectangles. The simplest
full group puts two lines at x = 20 with baselines 160.4
and 159. The engine reports convergence. The exact-fit
case has neither overlap before insertion. The 0.02 px
shortfall reaches into the separator zone. These are
rectangle checks with a 0.01 px tolerance, independent
of a particular rasterizer.

The [original recording](results/typography/last-notes-before.json)
retains 256 notes, 225 reference pages and 261 Rust pages.
No native note overlaps the tested lines. There are 27
native convergence warnings and 24 states match in full.
Check both comparisons against these records before changes.

### Resolved note placement and vertical calls (#2672)

All [192 open and edited states](results/typography/note-modes-resolved.json)
now match on both 1.x hosts, native Rust and bare WASM. Check
336 pages, 816 body lines, 864 callers and definitions. The
48 horizontal requests for spread placement each produce
one configuration warning with the fallback. The other
48 spread requests remain vertical. Read the finding through
`Styles::footnote_placement_issue`. The Rust probe checks
the composition diagnostic and projects the typed setting
alongside its 1.x counterpart. A configuration issue stays
separate from a page layout warning.

The [second recording](results/typography/column-notes-resolved.json)
has 114 complete matches of 116, up from 82. The two remaining
differences involve only the long group in #2622. Another
704 controls retain their previous native output in both
builds, covering nested boxes, cuts, mixed direction and
resource notices. The 256 original column states still give
the same control hash as 1f11d798e.

The focused suites pass 436 tests across minimal and full
features. A horizontal request for spread placement and an
explicit request for column placement with per-page numbering
produce identical PDF bytes for UA-1 with A-2u and UA-2 with
A-4, plus identical fixed and reflowable HTML and EPUB. Both
vertical and horizontal PDFs have two note structures in each
profile. The newer profile labels each as a footnote. These
are in-process structure checks. There was no external profile
validation for this particular fixture.

### Terminal groups clear of their notes in 1.x (#2673)

On the [same two 1.x hosts](openers/last_compare.py) all
49 frame and 37 line collisions disappear. The [movement
record](results/typography/last-notes-moved.json) retains
before and after areas. In 128 states every body line,
group rectangle, caller and definition source stays the
same. All 256 notes are present with their original text
and first citation index. 53 states change. 40 add a page.
The others use a free principal column or share a page
already required by the facing spread.

The four changes outside the original collisions are edited
nested boxes, one per layout. At 72 dpi the last one starts
at y = 20, ends at 132, has 6 px bottom margin and consumes
to 150 after the 13 px grid snap. Only 21 px of the column
remain. The original 29.5 px note area starts at 141.5.
Keeping the same available-height test as for a stranded
note (#1369) protects the post-box grid and margin. The
separate test of an exact fit keeps the notes in place.
A 0.02 px shortfall moves them. The placement tolerance is
0.01 px.

[The 192 states with cuts](results/typography/note-cuts-before.json),
192 writing-mode states and 116 earlier note states all keep
their original 1.x projections on both hosts. This tests
terminal collections which fit in a fresh body column.
It does not establish how to divide a single definition
taller than an empty column.

### Native pending notes at chosen cuts (#2622, #2671, #2673)

The [cut run](results/typography/note-cuts-reserved.json)
now agrees for 192/192 open and edited states, up from
60. The [terminal run](results/typography/last-notes-reserved.json)
agrees for 128/128, up from 24. Both comparisons check the
two compiled 1.x clients, the direct Rust executable with
no search path, and the standalone module without imports.
The two runs cover 587 pages, 537 frames, 8,144 body lines
and 640 notes. Of these, 448 move beyond the column or
page of the call. The 44 and 27 convergence warnings are
gone. No line box intersects a tested area.

Preserve [the corrected 1.x reference against the prior
native binary](results/typography/last-notes-moved-reference.json)
alongside [the first capture](results/typography/last-notes-before.json).
The 53 changes to the terminal reference are identified
[separately](results/typography/last-notes-moved.json). The
cut reference, including its body after the group, did
not change.

The [reservation pass](../crates/engine/src/layout/flow/floats/notes.rs)
tracks the particular slice that first calls each note. It
tries the origin after the last cut there, then the receiving
frame. If a body row would fit alone and its pending calls
would not, both move. A free column can take terminal calls
without a body row. Grid steps are charged before testing
fit. Column baselines on vertical pages translate in logical
axes. The second stack in `last/vertical/full` starts at
43.30000000000001 in exchange coordinates, with native
glyphs still centred on their physical line.

The [caller set](results/typography/column-notes-reserved.json)
advances from 114 to 116/116 and all 192 writing-mode
states still agree. Check the original 704 box, nested,
closing-direction and inset states against their retained
native and bare results. The older 256-state column projection
still treats notes asymmetrically in four states. Keep that
record too. These checks cover short notes. Oversized
definitions have their own run in #2674.

### Long definitions before #2674

[Sixteen cases](openers/tall-notes.mjs) in four writing and
placement modes give 128 original and edited states. Use
[the source and geometry checks](openers/tall_notes.py)
with [the original recording](results/typography/tall-notes-before.json).
Each host has 256 definitions and 3,608 lines. The two 1.x
hosts put 1,772 lines beyond a text margin, including 1,568
that start above the sheet. In 114 areas the separator zone
starts above the top margin. Sixteen areas contain at least
one intersection between body and note lines. In
`tall/single/first` the first note starts at y = −79 on
the second sheet. Its area begins at −88.5.

Rust already produces 186 continuations. All lines are in
bounds, and the original source ranges and first callers
are intact on all four hosts. The printed definition differs
in 12 states. A later note starts a fresh spread in Rust
and takes a new number. Only eight states agree in full.
Rust has 493 sheets, compared with 344 in the 1.x run.
In `tall/single/almost` the current Rust solver holds back
13 px for a paragraph on the final note-only sheet, so it
sends the last 10 px line to a third sheet.

[Eight separate publication inputs](openers/note-publications.json)
use EB Garamond at 72 dpi. Inspect 40 files per host across
tagged PDF, fixed HTML, fixed and reflowable EPUB, and IDML.
[Check the numbered words](openers/tall_publications.py)
in sequence, both inside the PDF page and without clipping.
The [original files by digest](results/typography/tall-publications-before.json)
agree byte for byte within each pair of hosts. On both 1.x
clients `both` starts the visible note at Cape067 and `double`
at Cape076. The programs emit Cape001 through Cape150 but
141 words are outside the PDF page. Two of 16 links land
above the sheet at y = −71 and −170 pt. All 16 Note tags are
present. Rust keeps all words visible and all 16 links on the
target page. In both sets veraPDF accepts 8/8 for UA-1 and
8/8 for A-2u, and EPUBCheck accepts 16/16. The counted tokens
are present in all other tested formats. The check of editable
IDML concerns story text, without a desktop layout pass.

### Continuing oversized notes (#2674)

The [comparison of original and updated 1.x output](results/typography/tall-notes-moved.json)
checks both engines in the host, identical input, individual
caller indices and every text range. Of 128 states, 14 stay
identical. The other 114 now fit the notes. 103 change page
count, adding 143 pages across the run. 110 body rows change
column or page. For 11 states the second note starts on a new
vertical spread. Its number restarts at 1 on that spread.
The earlier note continues without a second number. The
corresponding references change with the definitions. The
[checker](openers/tall_compare.py) rejects any other change
in authored text or source offsets.

The [updated 1.x output against the previous native implementation](results/typography/tall-notes-split-reference.json)
matches in 17/128 states. Keeping that intermediate comparison
separates the two migrations. The [updated native and bare
results](results/typography/tall-notes-placed.json) agree with
both 1.x hosts on all 128. The four paths produce 487 pages,
187 boxes, 2,880 body lines and 256 definitions. All 3,608
definition lines fall inside the text area. There are 438 pieces,
182 of them continuations. No body intersection, lost source
interval or incorrect caller remains in this set. Replaying
the separate 628 shorter note states and the 704 earlier
inset, proof and resource controls preserves their recorded
results.

A terminal column with no receiving paragraph can spend
its full depth. If a long direct note needs a fresh frame,
the earlier text stays and the call moves with its first
lines. A second call that cannot share a continuation waits.
Both host paths and the standalone library reject a separator
that cannot fit with a single note line. The host checks for
cancellation when consuming queued pieces. The 2,000-word
regression also exercises a final call that arrives while a
previous definition is still being set. Queuing that call
must not open an empty page.

The [publication check](results/typography/tall-publications-placed.json)
counts printed words, destinations and logical notes. All
141 previously clipped words are visible. All 16 links on
each host land within the destination page. A continuation
keeps one logical Note and has no second HTML anchor.
All four hosts retain the numbered words in the five formats.
Within each implementation all 40 files are byte-identical
across its two hosts. veraPDF accepts 8/8 for UA-1 and 8/8
for A-2u for each writer. EPUBCheck accepts 16/16 for each.

Check each title separately. Seven of eight agree on page
count and the first note target. The two-column example
still takes three sheets through 1.x and two in Rust. 1.x
balances the final group after the first paragraph. Rust
starts it under that paragraph and uses the free column for
the note. Track this independently with #2622. Preserve these
files when rechecking the closing band.

### A final inset following ordinary text before #2622

The [closing-band cases](openers/closing-insets.mjs) use a
two-column page, zero, one, three or seven preceding paragraphs
and a final authored box or column group. Edit the start of the
group and test the original again with balancing disabled.
Keep explicit margins, a parallel stream, three inner columns,
notes and continuation pages. The [comparison](openers/closing_insets.py)
checks the last band and the visible rows independently.

All 128 unbalanced states agree in the
[initial comparison](results/typography/closing-insets-before.json).
With balancing enabled, 42 of 128 agree on the visible frames
and rows, and only 39 of 128 also have the same column bounds.
In `tailbands/balanced/1/pair` one short paragraph precedes
two lines in a local group. 1.x caps the principal columns at
13 px and uses both. Rust spends 26 px in column zero and
leaves both limits at 151 px. Three further differences affect
only the available bounds. Six of the long-note cases gain
one page each through 1.x. Across the two modes Rust places
351 frames on 289 pages and 1.x places 376 on 295. Visible
text and source order differ twice within parallel groups.
All 96 note pieces keep their text, first caller and source
ranges. Note position differs in 12 states.

### A varied prefix before the final inset (#2622, #2637)

The [second closing-band set](openers/closing-prose.mjs)
combines wrapped paragraphs, lists, headings, a previous group,
a note in an earlier paragraph, manual breaks, vertical text
and three principal columns. The inputs have the same schema
as the preceding run. [The baseline](results/typography/closing-prose-before.json)
uses its unmodified Rust binaries. In all 256 states the
four targets agree on page count, diagnostics and the 16
notes. All 128 open bands agree. With balancing enabled only
21/128 states match. The full run has 648 columns and 5,120
body lines. Rust uses 396 frames where the clients use 414.

Inspect the space after the last item of a short list
separately. In `tailbands/balanced/numbered/pair` the first
column has 52 px of ink-bearing rows and a 26 px gap after
the last one. 1.x reports a 52 px frame with −26 px still
available. Rust reports a 78 px frame with nothing left.
Check the bounds and used depth separately from printed text.

### Fit the prefix and closing inset together (#2622, #2637, #2674)

The [first set after fitting](results/typography/closing-insets-fitted.json)
agrees on all 256 states through both 1.x clients and both
Rust builds, up from 167. This covers 295 pages, 590 principal
columns, 376 frames, 3,296 lines and 96 note pieces. Disabled
balancing retains the existing cuts. In particular a nine-row
group with two short notes occupies 117 px when balancing is
off. With the default settings the pieces occupy 52 and 65 px
on the same sheet. The notes still start at 141.5 px.

In [the second set](results/typography/closing-prose-fitted.json),
234/256 match, up from 149. All former matches survive. A
previous group and an earlier caller account for eight
differences each, a numbered list for four differences in
column limits only, and the heading before a parallel group
for two. Both clients and the native and bare Rust builds
agree on all page counts, all 16 notes and all warnings.
The original 256 column cases retain their 252 complete
matches. The 756 note states and 704 independent probes
retain their projections.

The [eight publication controls](results/typography/tall-publications-balanced.json)
now have the same individual page counts and the same 16
first-piece link targets to 0.001 pt. Only `double` changes
in Rust, in all five exports. Its two PDF destinations move
from column two on pages 1 and 2 at x = 220.63 pt to column
one on pages 2 and 3 at x = 20 pt. The paragraphs remain on
page 1. Both writers now use 22 pages in all. All the words
are present, including the first 75 words of the long note
lost from the visible page in the original 1.x output.
Each writer again passes 8/8 PDF/UA-1 checks, 8/8 PDF/A-2u
checks and 16/16 EPUBCheck runs. The page and destination
test is independent of these validators.

### Consecutive groups before #2622 and #2637

The [third set](openers/closing-sequences.mjs) ends the page
with two or three frames, sometimes after ordinary text. It
varies the preceding group independently of the final one.
Cover explicit stream starts, a bottom margin, continuation
from a previous sheet, vertical writing, a three-column page,
an earlier note, a kept heading, a box and manual boundaries.
[Before carrying the cursor between groups](results/typography/closing-sequences-before.json)
Rust matches 30/128 balanced and 128/128 open states on
d3f11e1ca. The 1.x clients agree with each other, as do
Cargo and bare WASM. The clients use 760 frames and Rust
uses 730. All four place the same 16 notes. All page counts
and diagnostic payloads agree. In 17 states line order and
source intervals differ. Check the full stream projection
even when all paragraphs stay on the same page.

### Unequal page columns before #2670

The [side column cases](openers/side-columns.mjs) use 16
page settings, two roles and four stories, with and without
an insertion. [Compare](openers/side_columns.py) all columns
in order, their occupied depths, the reading sequence, line
geometry and source intervals, notes and warnings. On the
[initial comparison](results/typography/side-columns-before.json)
the two historical hosts agree and the native and bare Rust
builds agree. Between pairs only 7/256 states match. Page
counts match in 228. The 1.x clients place 5,231 lines on
577 pages with 1,154 columns. Rust emits 608 pages with 888
columns. None of the 128 float-only cases exposes both frames
in Rust. Both writers keep text out of the reserved column.

The default text role is correctly supplied before Rust
reads the layout. Omitting it is equivalent to an explicit
right-hand text column in both implementations. At 72 dpi
on a 500 pt measure with a 12 pt gutter the default share
gives 323 and 165 px. Rust gives 326.96 and 161.04 px.
A left side moves logical column zero to x = 197 px in
1.x. Rust sends the opening paragraph to x = 20 px in the
narrow column. The numeric string `"27.5"` gives widths
350.5 and 137.5 px in 1.x and the default widths in Rust.
The discrepancy includes 63 states with different text
breaks or source ranges. All 64 notes have the right caller,
but only 196/256 layouts also agree on note placement.

### Shares at the edge of a usable measure (#2670)

Exercise [32 inputs](openers/side-shares.mjs) with each
side role on a 400 pt content area. Use `--side-shares` on
the mixed host and `--smoke` on each engine. A single
`i` fits even in the 4 pt minimum. Insert a second one as
a separate paragraph. Inspect both slots, order, reservation
kind and depth, the exact typed warning including its path
and the English message. Check the named section's settings
without requiring it to occur in the body. The main and
section warnings can coexist.

On the [first capture](results/typography/side-shares-before.json)
both 1.x clients accept all 64 inputs. They emit 40 warnings
across 36 inputs, counted once at open. At a gutter of 30 pt
the usable range is 1% to 91.5%. A nonnumeric string uses
33%. A numeric string including an exponent or unsigned
hexadecimal notation reads as a number. Settings on single
and double layouts have no effect. Both Rust builds reject
14 inputs before composition. Of 100 remaining states, 16
agree on geometry and 12 on all fields. The initial Rust
probe has no typed side diagnostics. Treat their absence
as an empty list when comparing, retain the original digest
and record an opening error once without inventing an edit.

Use the [checker](openers/side_shares.py) separately from
the timed `--side-columns` series, which has no rejected inputs.

```sh
p=migration/results/typography
python3 -B migration/openers/side_shares.py "$d" "$native" "$bare" --check "$p/side-shares-before.json"
```

### Fit consecutive groups on the closing sheet (#2622, #2637)

Carry an item's cursor, charged depth, visible depth and
pending margin to the next item. A move to an empty column
discards the preceding margin. Keep the final list debit
even when only its ink needs to fit and check a heading's
required space when a splittable group follows it. A common
trial depth above all reserved footers remains usable when
an earlier paragraph owns the note. Forced boundaries, a
span, or the end of the bounded run stop the search.

| Cases | Previous complete states | Current | Pages | Columns | Frames | Lines | Note pieces |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Single inset](results/typography/closing-insets-together.json) | 256 | 256 | 295 | 590 | 376 | 3,296 | 96 |
| [Preceding prose](results/typography/closing-prose-together.json) | 234 | 256 | 316 | 648 | 414 | 5,120 | 16 |
| [Consecutive groups](results/typography/closing-sequences-together.json) | 158 | 256 | 288 | 592 | 760 | 5,344 | 16 |

Each row covers 128 opening and 128 edited states.
The 1.x WASM and Node clients and optimized Cargo and bare
WASM now agree in all 768 cases, including all 384 controls
with balancing disabled. The 17 differing source projections
in the third set now agree. Run `closing_insets.py` with
`--require` and each `-together.json` as `--check`. The 756
note states and 704 independent cases retain their control
digests. The distinct `--columns` probe still has four
differences in the projection of notes.

The [overlap check](openers/column_overlap.py) isolates those
four rows without changing either capture. Compare the
`--columns` and `--column-notes` inputs after excluding only
the probe keys and choices of output fields. In the first
probe the 1.x clients traverse text columns, while Rust
traverses all page fragments, including the final note. The
second probe separates placed notes from the body on all
four hosts. Require the complete extra Rust row to match the
note's caller, sheet, column and every line, including source,
text, baseline and bounds. Then compare every body field
between the probes and every field of the second capture
across the four hosts.

[All four states](results/typography/columns-overlap.json)
agree under that test. The definition starts at y = 270 px.
The area starts at 260.5 px. The original flag still scores
252/256. Those differences are confined to the inclusion
of that row in the body projection. Keep both receipts.

```sh
python3 -B migration/openers/column_overlap.py "$columns" "$notes" \
  "$native_file_name" "$bare_file_name" --check migration/results/typography/columns-overlap.json
```

The eight long-note publications retain the
[previous results](results/typography/tall-publications-balanced.json)
and all 16 PDF links across 22 pages. On a fresh validation
the native writer passes all eight checks per PDF profile
and all 16 EPUBCheck runs. The two engine builds agree on
all 40 publications.

### Direct notes before #2676

The [eight layouts](openers/direct-notes.mjs) combine
one, two and three columns, horizontal and vertical text
and two balanced endings. Vary the position of a direct
caller, a repeated reference, the closing paragraph,
multiple definitions, a hard or soft break and the length
of a definition. Insert a paragraph at the beginning.
[Compare the prefix as well as the note](openers/direct_notes.py).

All four paths agree on 490 pages, 304 definitions, their
callers, text, source, geometry and occupied areas. All 5,540
lines in the ordinary flow agree on text and source too.
The [original comparison](results/typography/direct-notes-before.json)
matches in 167/256 complete states. The delivered body
sequence and occupied depths differ in 68, and the column
bounds differ in 33. These sets overlap. With 122 px
available and eight single-line paragraphs before a
ninth calling `Road`, 1.x leaves 104 px of body in the
first column. Both Rust builds leave 91 px. Both deliver
the 19.5 px note area in the next column. The difference
also occurs in single-column text with no local group.

### Expose both physical slots on a side layout (#2670)

[Page capacity](results/typography/principal-slots.json)
now agrees for 120/120 states, up from 72. This includes
454 columns on 244 pages with either value of `flowColumns`.
[Share boundaries](results/typography/side-shares-slots.json)
now agree in 128/128 states on geometry, roles, typed issues
and messages, including the 14 formerly rejected documents.
An indexed query returns the same issue as a direct lookup
on the resolved style. Native inputs remain unmodified.
Use `side_shares.py --require` with the original input and
reference hashes and check `-slots.json`.

In the [longer side stories](results/typography/side-columns-slots.json)
whole-state agreement rises from 7 to 164 of 256. The 64
short stories and all note positions and first callers
agree. Cargo and bare WASM always agree. Both now include
the reserved side frame in the VDT with no ordinary text
in it. The main slot comes first even if the side frame
comes first physically. All 252 states with equal page
counts also agree on column positions. There are 584 pages
in Rust and 577 on the original hosts.

Of the remaining 92 differences, 32 have the earlier body
cut from #2676, 28 involve moving a paragraph at a new
width, 28 involve a split across unequal widths and four
are vertical continuations with identical line boxes but
a different order of additions for the exchange baseline.
One such baseline is 30.3 in Rust and 30.299999999999997
in 1.x. A reader of the preview API constructing a page
style or VDT column directly needs the new fields described
in the [engine guide](../crates/engine/README.md#page-slots-and-text-columns).

### Inspect a reserved side column (#2670, #2450)

The [session fixture](openers/session-side.mjs) puts the narrow
slot on the left and reserves it for floats. At 72 dpi the main
column begins at x = 197 and spans 323 px. The side slot spans
165 px from x = 20. Both are present before and after a UTF-16
insertion. Text depth increases from 26 to 39 px in column zero.
The other slot remains empty. Only that slot reports
`reservedForFloats`. Consumers should check
[`sideColumns`](../crates/session/README.md#reserved-side-slots)
on older builds.

The invalid percentage `wide` gives `sideColumnPercentClamped`.
The path, received value and applied value agree across the
indexed lookup, complete diagnostics and preflight with content.
The same indexed diagnostic remains available after editing.
An out-of-range lookup gives null. The Rust protocol tests
also check the percentage in a heading style.

At 8a953ebef, `session-diff.mjs` compares 1,583 sessions,
14,519 replies and 3,959,234 binary bytes per host. The Node
addon agrees with WASM, Chrome, a Web Worker and Python.
All 40 Rust protocol tests and 69 Python tests pass. Both
1.x hosts pass the eight TypeScript session tests. This
checks the transport and published geometry. Different
text measures still require their own layout comparison.

### Preserve the text before a direct note (#2676)

[The same 128 books](results/typography/direct-notes-prefix.json)
now agree in 256/256 states, up from 167. This covers all 490
pages, 892 columns, 5,540 body lines and 304 notes. The eight
earlier paragraphs occupy 104 px and the ninth moves with
its definition. A direct, unsplit note restricts the height
of its own column in the closing trial. The trial can still
reach 104 px in the two outer columns with a 102.5 px limit
over a note in the middle one. The regression checks both
the occupied depth and the available height.

When resetting a vertical continuation, the exchange baseline
retains the original row's addition and subtraction order.
The difference for the affected line is one floating-point
rounding step. An initial fix ran only on a full layout.
An insertion before a vertical cut caught a different result
on the local edit path. Both now place the row through the
same function. The test compares every edited page against
fresh composition and checks the reported baseline.

[Unequal columns](results/typography/side-columns-prefix.json)
improve from 164 to 200 of 256 states. Every short story
and every story with a note now agrees. The remaining 28
whole-block moves and 28 splits concern the text measure.
All 128 share and 120 capacity checks pass. The 1,524 states
for modes, callers, deferred cuts, final and long notes,
closing frames, prose and adjacent sequences retain their
prior results. Rechecking the original four mixed continuations
with both projections confirms their full note and body rows.

The optimized replay, the independent smoke run, 1,010
minimal and 1,402 all-feature Rust tests pass, including
the doctest in each suite. The separate IDML check passes
against 433 captured operations. Both feature sets pass
Clippy on all targets with warnings denied. Formatting and
all-feature rustdoc with warnings denied pass.

### Paragraphs crossing unequal measures before reflow (#2670)

[These additional stories](openers/column-turns.mjs) exercise
a single long paragraph, a start in column two, a whole
move, an adjacent paragraph, quotes, numbered and bulleted
lists, links, accents, a heading, first-line indentation,
short rows, a footnote, hard breaks, an orphan rule and
italics. The eight settings include right-ragged and
justified text with both breaking modes, a wider side,
equal measures, vertical text and balancing. Insert four
UTF-16 units before the first `bay.` or at the start.

In the [baseline](results/typography/column-turns-before.json)
on engine 4ef579cc2 both pairs agree internally. The 1.x
hosts emit 4,829 lines on 425 pages with 850 columns.
Rust emits 458 pages with 916 columns. Of 256 states, 70
match completely, 74 agree on text and intervals and 223
agree on page count. Content and placement reports agree
in 247 states. All 16 notes have the same first caller.
Four differences remain even on equal columns, all in
numbered or bulleted lists. Distinguish those in the
follow-up from changes caused by switching width.

In the longer default `split` control from the preceding
side comparison, the first nine lines at 323 px consume
UTF-16 0..619. Nine lines in the 165 px side slot consume
620..952. The next main column finishes the paragraph in
four more lines. Rust uses the 165 px measure throughout,
reaching only 332 at the first cut and taking 32 lines
instead of 22. Check each range independently of the
unchanged page count.

### Visible side-column text before #2677

Run [the paper fixture](openers/side-pages.mjs) with the
same real Open Sans face and environment as the
[unequal-column cases](#unequal-page-columns-before-2670).
At c2e64868c the original WASM and Node writers generate
eight identical pairs. The printed sheets also match the
earlier 1.x builds from #2674 byte for byte. Check the
[receipt](results/typography/side-paper-before.json) using
[the independent reader](openers/side_paper.py) with
PyMuPDF 1.27.2.3 and veraPDF 1.28.0.

```sh
# In rust/migration/openers, with both release packages built.
for host in wasm native
do
  POSTEXT_ENGINE="$host" node side-pages.mjs "$d/$host" --modules
done
mkdir -p "$d/wasm-validation"
for profile in ua1 2u
do
  verapdf --format xml --flavour "$profile" "$d"/wasm/*.pdf > "$d/wasm-validation/$profile.xml"
done
python3 -B side_paper.py "$d" --check ../results/typography/side-paper-before.json
```

Seven PDFs retain all words within their page bounds. In
`small-1` insert `New context. ` after six of 32 repetitions
of `The last light shone across the bay. ` before trimming
the final space. The accepted prefix occupies nine lines
in a 398 px column. The next measurement proposes −0.05 px
letter spacing to remove a short final line. This switches
from plain to rich breaks and changes the fifth line. The
guard rejects that result. The old 398 px lines then run
into a 90 px slot starting at x = 430. All five extend past
the right edge of the page at 540 pt. The painted trace
reaches 821.926 pt.

With normal clipping only 722 of 971 non-space characters
are visible. Fully 52 word boxes start beyond the sheet.
Reading the stream with both an unbounded rectangle and
`TEXT_MEDIABOX_CLIP` disabled retrieves every character in
order. All eight PDFs pass PDF/UA-1 and PDF/A-2u. Validation
alone misses this print defect. Compare older one-and-a-half
column publications with the original text at each change
of width. The Markdown is unchanged.

The independent [side timings](BENCHMARKS.md#preserve-the-text-before-a-direct-note-2676)
and [additional paragraph timings](BENCHMARKS.md#paragraphs-crossing-unequal-measures-before-reflow-2670)
pin the preceding layout costs. The print fixture checks
page contents separately from those timings.

### Paragraphs crossing unequal measures (#2670, #2677, #2678)

[The same 128 stories](results/typography/column-turns-reflow.json)
now agree in 254 of 256 states, up from 70, on 428 pages, 856
columns and 4,841 lines. [Side layouts](results/typography/side-columns-reflow.json)
agree in 256 of 256, up from 200. Both 1.x hosts agree with each
other, and native Rust with bare WASM, in every state.

The two remaining states are `turns/tight/text/bullet`, opened
and edited. Their lines, sources and geometry are equal. The 1.x
`raggedLine` warning quotes the line with a space at its end and
Rust quotes it without one. Neither side has been changed.

The 1.x reference moves in 13 states because of #2677: twelve of
these stories and `side/small/text/split` after its insertion.
Compare them with the digest in the earlier receipts, which stay
as they were recorded. `--before` therefore stops at `reference`
for these two sets.

[Every PDF of the side-column fixture](results/typography/side-paper-placed.json)
now prints all its characters inside the sheet and the column.
Run `side_paper.py` with `--before` on the earlier receipt and
`--verify`. The seven sheets that were complete are unchanged.

A control build of 6a79e1838 replayed 35 sets of `mixed.mjs`
against this revision. Besides these two sets no state changes,
in Rust or in 1.x. In them 244 states become equal and none that
was equal stops being so. The differences already present in
`--insets`, `--emphasis`, `--statements`, `--columns`, `--breaks`,
`--labels`, `--titles` and `--recover` are the same before and
after. The 63 stories of `--closing --math` are unchanged too.

### Designed chapters of the public books (#2679)

`mixed.mjs --projects` composes the 71 ordinary chapters with a
designed heading from the public books, and each one again after an
insertion. Build the probe with `--features csl`, since 1.x formats
the citations. Every field agrees to 1e-6 px in 96 of 142 states,
up from 8, and 16 of them to the last digit. The addresses of printed
exercises are compared as ADR 316 describes. By field:

| Pages | Columns | Headings | Text lines | Design slots | Warnings |
| --- | --- | --- | --- | --- | --- |
| 132 | 112 | 114 | 108 | 136 | 138 |

The other states are open. [The issue](https://github.com/drnachio/postext/issues/2679)
lists each cause, among them side floats and generated lists. Do not read this table as support
for those features.

[187 reduced chapters](openers/chapter-rules.json) hold the rules
that do agree, set in the two faces of the command-line package.
`openers/chapter-rules.mjs` writes the reference from 1.x and
`crates/engine/tests/chapter_rules.rs` composes the same input. At
4431dd49f 50 of the first 110 differ. The comparison leaves out the
`missing-glyphs` notice, which only the native engine reports, and
loose lines, which 1.x lists with its content findings.

The stored replay sets agree in 7,434 of 7,700 states, as before,
and none that agreed stopped doing so. Bare WASM returns the same
result as native Rust for the 71 chapters and for 1,813 reductions,
opened and edited.

In 1.x the source range of a heading ends one code unit short for
each run of spaces that its text collapses. The two chapters of the
APA thesis differ only in this, on four headings. Rust keeps the
complete range, since an editor needs the last letter.

A named character style (`:span[…]{style=id}`) sets the family, size,
weight, slant, capitals, colour and spacing of its run. A paragraph can
hold fifteen styles that change its type. Three parts are open: the
band of a style's `mark`, which no mark paints natively yet, tracking in
joining scripts, which Rust leaves out on purpose since it breaks the
joins, and the look of the run in reflowable HTML, Word and JATS.

A heading inside a box or a group of columns takes the design of its
level and keeps the depth that design needs. A box is cut by the same
rules as a composed frame: never after a heading, and with two items of
a list on each side. Three differences remain:

- 1.x takes a boxed heading whose level is page-wide for the opener of
  the page and draws its design across the content area, over the text
  around the box. Rust draws it in the box, as 1.x says it should.
- 1.x levels the columns of a last page that opens with the end of a cut
  box and goes on with text. Rust leaves them as they fell.
- A designed heading inside a frame of a composed page is set as plain
  text.

A section or a chapter in a style of its own changes margins, columns,
text and colours (ADR 319). One case is open: a section that changes the
margins without a page break takes them at the next break, and in 1.x at
the next page.

Exercises print their number, instruction, options, gaps, areas and
grids, with the answers in a teacher's edition and the solutions after
the exercise, turned at the foot or at the end. Three parts are open:

- The icons of an exercise and the `:icon` symbol of captions, notes and
  labels are read but not drawn.
- A reading over a word that is printed as a label is not set.
- `puzzle-page-upside-down-answers` places every line as 1.x does. The
  recorded height of three columns differs, by 3.17 px on its first page
  and by whole lines on its second, since 1.x keeps the last cut it tried.

The side column (ADR 320) is replayed with 12 written cases, which are
among the 208 stored chapters, and with 120 random ones made of notes,
figures, page-wide boxes and headings. All 12 agree and 83 of the random
ones do. The other 37 have not been reduced to a cause yet. #2680 lists the causes that keep chapters of the public books and
recipes apart.

Verse (ADR 321), the space above a block and the measures of styled
headings are replayed with 53 new cases, 261 in all. In the last replay
of the public books and recipes, 208 of 431 chapters place everything as
1.x does, up from 188, and 132 of those also give the same notices.
41 chapters differ in the number of pages. The bare WebAssembly build
gives the native result in all 431. Three parts of verse are open:
`keepSpaces`, the numbers of its lines, and a poem that goes on in a
column of another width.

Benchmark `balance_cost` in 320 pages of two columns, builds alternated
three times: the medians of a composition go from 399 to 461 ms before
and from 401 to 453 ms after, with 3,947,448 and 3,947,463 allocations.

Floated boxes (ADR 322) are replayed with 16 new cases, 277 in all. Of the
431 public chapters, 217 place everything as 1.x does, up from 208, and 37
differ in the number of pages. None that agreed before differs now. The
stored regressions and the rule corpus give the same counts as before. The
bare WebAssembly build gives the native result in the new cases and in the
71 book chapters. A box with `placement: fixed` and one with `width: auto`
are still set in the text.

Fastened boxes and boxes as wide as their title (ADR 323) are replayed
with 28 new cases, 305 in all. 220 of the 431 public chapters now place
everything as 1.x does and 35 differ in the number of pages. None that
agreed before differs now.

Word files without their export map (#2713, ADR 393). The 248 sample books are
exported by both writers, saved as Google Docs saves them by the helper of the
1.x tests, and read by the native command. Native files: 248 of 248 without an
edit, formatted and semantic, with and without their map. 1.x files, formatted:
247 with their map (one book was not written) and 205 without it. The rest are
listed in #2718.

Containers and labels in Word (#2718, ADR 394). The passages of the native
export and of 1.x were compared in 247 sample books. They agree in 97, against 5
before. What is still printed as source is contents, indexes, bibliographies,
exercises, composed frames and scores. The 248 books come back into the native
engine without an edit, formatted and semantic, as written and as Google Docs
saves them.

Lists of a book in Word (#2718, ADR 395). The passages now agree with 1.x in 149
of the 247 books. Pictures declared by their `file` are placed; they were printed
as their directive before. In the files checked, every field that opens closes, every link
has its bookmark and every style exists. In a glossary 1.x prints the directive
as text and the native writer lists the terms, which is kept. Exercises, composed
frames and scores are still printed as source.

Exercises in Word (#2718, ADR 396). Kept differences with 1.x: true and false
print as on the page, a match is a table with one cell for each side, and the
grids of crosswords and word searches are real tables. Overlay exercises on
composed frames are not written yet.

Composed pages and comics in Word (#2718, ADR 397). The passages agree with 1.x
in 167 of 247 books. Kept differences: the label plate of a box stands at the
right in right-to-left books and their tables run from the right, as on the page
(1.x writes both from the left); narrow strips are divided into rows; sound
effects follow the capitals of the book, not always capitals. Headings with
bands, code by lines and running heads in zones are still simpler than in 1.x.

Designs of headings and parts in Word (#2718, ADR 398). The passages agree with
1.x in 212 of 247 books. Kept differences: a band that 1.x loses when it
runs into the bleed is drawn, and the title of a box takes the colours of the part
that the box stands in, as on the page.

Listings, tables, pictures, diagrams, scores and poems of the text in Word (#2718,
ADR 399). The passages agree with 1.x in 213 of 247 books, and the first-line
indent of 25,774 of 25,876 shared paragraphs. Kept differences: 1.x prints Mermaid
fences, tables in Markdown and references to them as source; callouts of a listing
are numbers in Word, not their marks in the code; the text after a figure or a box
that left the column is flush, as on the page; a hanging body hangs. The styles
of single chapters are not applied yet.

### Running heads in Word (#2718)

Over 248 books the words of 4,317 headers and footers are those of 1.x and 130 differ. The differences are texts that 1.x sets in
the header although they hang from the foot of the page, texts over the body (now in a frame), covers with heads of their own that
1.x gives those of the book, and `STYLEREF` to the style of a designed title, where native prints the title. Boxes and pictures
of a running head are left out in both. `tests/word_heads.rs` holds the placement.

### Chapter styles and boxes at the foot in Word (#2718)

`appendices-in-two-columns`, the one book of the corpus with chapter styles, has the pages of 1.x in LibreOffice, and
`newspaper-front-page` those of 1.x but for the balance of two columns. The passages agree in 213 of 247 books and 4,412 running
heads have the words of 1.x. `tests/word_chapter_styles.rs` and `tests/word_foot_boxes.rs` hold both, with their round trip.
Diagrams are drawn with the settings of the book in every chapter.

### Files that 1.x wrote (#2718)

A Word file of 1.x with its map comes back without edits in every book. Saved by Google Docs, without its map, 234 of 247 do. The
map is then written again by the native writer, and in eight books it prints something that 1.x prints in another way: the
callouts of a listing, the gaps and numbers of an exercise, references of Markdown, the full stop after a citation. Those show
as edits under the note `writer-changed`. Dropping them would drop edits of the same kind that a person made. A review by way
of Google Docs should start from a file of the engine that will read it.

Constructs still printed as source, as in 1.x: scores without an engraving from the host (ADR 329) and alignments with several
equation labels.

### Paragraphs changed in Word (#2719)

`tests/word_paragraphs.rs` holds the cases of 1.x (`added.test.ts`, `paragraphs.test.ts`) and those of deleted, joined, divided
and moved paragraphs, notes, boxes and rows. Each is read with the map of the file and with one written again, and applied twice:
the second time gives nothing new. The Markdown is that of 1.x but for the differences listed in ADR 403.

The 248 books of the corpus come back without edits, with their map and as Google Docs saves them, and so do the 248 files that
1.x wrote. A note typed in Word comes back as in 1.x: `[^w7]` at its mark, with its definition at the end of the chapter.

One random edit was also made in the file that 1.x wrote of each of 230 books, and both importers wrote the result into a copy of
the book. The table counts the books whose text and settings are then the same.

| Edit | Same |
| --- | --- |
| two paragraphs joined (185 books) | 185 |
| a paragraph emptied | 193 |
| a paragraph deleted | 192 |
| two paragraphs typed | 190 |
| three paragraphs in a row deleted | 152 |

The differences read one by one are those of ADR 403: containers that go with what they held, headings deleted with their
attributes, text typed after a closing fence, and stanzas. When the first line of a stanza is deleted with its bookmark, 1.x sets
the other lines as paragraphs outside it and loses their notes and indents. When neighbours are deleted together, 1.x reports an
`overlap` conflict with itself for some and leaves them.

### Places asked for a figure (#2722)

`chapter-rules.json` has 81 more chapters, and the references keep the `floatPinMissed` and `floatCropped` findings of 1.x with their
reasons, pages, shares and sources. They cover pins (22), heads of the page that names a figure (28), rows at the foot (10), figures
set level (11) and figures brought back to their page (10).

Outside the stored set, both engines set 6,239 chapters, about half of them the same chapter without the setting. 3,600 had random
paragraphs. Where the settings act, every line of text is on the page and in the column where 1.x has it. What differs:

- The share of a crop that the balance gave a line back to, as ADR 404 explains, with the height of that picture.
- `frame-overflow`, which 1.x does not tell, on a picture taller than its page.
- Chapters with a page-wide box over a figure, and one with notes over a figure at the foot. They differ in the same way without
  the settings.

`tests/float_edits.rs` edits these chapters in ten places each and compares every result with a new composition. It was also run on the
186 chapters of the first survey and on the 98 where the pull acts: 2,840 edits, 1,623 of them local, no difference.

### Figures around openers, page-wide boxes and closing columns (#2723)

The chapters come from a generator that mixes titles, page-wide boxes, sections and figures of every position, in one, two and one
and a half columns. `chapter-rules.json` keeps 93 of them.

| Chapters | Same as 1.x |
| --- | --- |
| mixed, `openerFloats: avoid` | 233 of 240 |
| mixed, `openerFloats: warn` | 239 of 240 |
| a figure that waits at the end of the chapter, a box or a break | 96 of 96 |
| figures set close to the closing text | 160 of 160 |

The eight chapters that differ are the cases that ADR 405 lists. `tests/float_edits.rs` also edited the 240 chapters with
`avoid` in ten places each. The 2,400 results are those of a new composition.

### Repeated hyphens and references (#2723)

| Cases | Compared | Same as 1.x |
| --- | --- | --- |
| compounds with `repeatHyphen`, in several widths, styles and languages | document trees | 270 of 270 |
| the same without the setting | document trees | 270 of 270 |
| slashes, U+200B and soft hyphens | document trees | 60 of 60 |
| `compounds: false` | chapters | 20 of 20 |

The words of one book were also compared in the PDF, IDML and Word files of both engines, and they are the same. In the HTML and
EPUB of 1.x a word divided between two lines is copied with the repeated hyphen. Here it is copied as it was written.

`chapter-rules.json` keeps 65 of these cases. `tests/repeated_hyphen.rs` checks the outputs, and `tests/document_tree.rs` the named
places. The differences that remain in the tree are in ADR 406.

### Justified texts of a design (#2724)

138 chapters with a designed title, in four widths, with and without hyphenation, drop cap, tracking and capitals. The
comparison covers the places and not the reports of divided words. The chapters that differ are those with a compound wider than its line, which ADR 407 explains.
`chapter-rules.json` keeps 20 of the others. The 162 designed openers of the survey before it are now all the same as in 1.x.

### The document tree of a native book (#2702)

2,136 of the 2,209 stored chapters give the same tree as 1.x, field by field: pages, lines, segments, designs, boxes, tables, notes,
marks, comics, exercises and warnings. ADR 408 explains the differences that are kept. `migration/tree/reference.mjs` writes the trees of
1.x, the
`document_tree` example those of the engine, and `compare.py` compares them. `tests/document_tree.rs` keeps ordinary chapters,
composed ones (91 on 27 December) and others with notes, marks, comics and objects beside the text.

The comparison also found faults of the layout, now corrected:

- the room after the number of a note was stretched with the spaces of a justified line, when the line breaker sets one line at a time;
- a justified line of Latin text with a folded note or kanbun marks was not filled;
- the rule under the tab of a composed frame was not drawn;
- a chapter that opens in a box did not give the running title;
- no warning told that a picture, a table or a box cannot have text beside it. 24 chapters give the reasons of 1.x (`tooNarrow`,
  `fewLines`, `moved`, `verticalText`, `noContour`). A figure at the foot of the last page of a section is reported here when it is too
  short, and 1.x says nothing.

### The document trees of the public chapters (#2702)

| Cases | Same tree as 1.x |
| --- | --- |
| stored chapters | 2,136 of 2,209 |
| chapters of the published books, with their faces, pictures and music | 392 of 431 |
| the same for the Spanish editions of the cookbook | 194 of 222 |
| the guide in twelve languages | 172 of 252 |

`tree/public.py` makes the comparison again for the chapters of the published recipes in all their languages, and fails when a chapter
that was equal with an earlier build is not equal any more. On 29 December it found 566 of 630 equal and 32 more that looked the same.
The [31 December review](REVIEW.md#published-chapters) records 570 equal and 31 more with the same look.
For the five chapters with missing supplementary faces it also records a separate comparison with the same fonts on each side.
That pass gives 573 equal, 33 with the same look and 24 different, including the two corrected Thai line breaks.
It supersedes the earlier open entries below for the same published inputs. The earlier results stay in place.

    export POSTEXT_ENGINE=native POSTEXT_LETTER_DIST=DIST POSTEXT_NAMED_FONTS=FONTS
    python3 rust/migration/tree/public.py faces
    python3 rust/migration/tree/public.py run WORK document_tree EARLIER_document_tree

ADR 409 has the differences that are kept. The others are listed in #2702. The comparison found these faults of the layout, now corrected:

- the space between two scripts was stretched like a word space in justified lines of ideographs;
- the column rule of a section with a style of its own was painted with the one of the book;
- the steps of stepped verse did not count in the numbers of the lines;
- a centred line wider than its cell began outside of it;
- the caption band of a table left half of the outer line uncovered;
- the fonts and the colour of a score did not follow the text when its style leaves them out;
- the pages of a part did not take all the fields of their design, and the order of a word bank was not the one of the language;
- panels of a comic that are too full made only their text smaller;
- a passage with a language of its own (`:ltr[…]{lang=tr}`) had the letter forms of the language of the book;
- a Chinese paragraph whose web address passes the end of a line was set word by word, without the spacing of its ideographs;
- the readings of a verse line stood over the words of another line in the outputs that ask for them by word;
- kashida could be added inside the label of a reference or a note call;
- the word bank of a Japanese exercise was not in the order of JIS X 0208.

The causes of the 39 of the first comparison were checked one by one on 27 December (ADR 456). No line of text stands elsewhere, except
where the table says so. "Open" marks a cause that is not proven yet. On 28 December `katakana-majiri-proclamation` became equal, and
`tahqiq-critical-edition` has a design text with the room of its Latin parentheses. The guide, the Spanish editions and the published books
are [listed chapter by chapter](#the-chapters-that-still-differ-one-by-one).

| Chapter | What differs | Cause |
| --- | --- | --- |
| guide, chapter 5 | the text of one line | a code span that holds a grave accent, a fault of 1.x (#2743) |
| guide, chapter 8; `die-cut-window-cover` (en) | 2 px in the height of a column | 1.x loses the closing cut |
| guide, chapter 11 | at most 1.64 px in round dots | 1.x draws them as ellipses |
| `thai-declaration-word-breaks` (en) | one line break | 1.x breaks inside a word (#2747) |
| `children-textbook-pages` (ar, ja, zh) | labels, at most 5 px | a fault of 1.x (ADR 409) |
| `amendment-redline`, `colour-coded-study-highlights`, `clinical-paper-line-edges` (en) | edges of highlights | 1.x includes the hyphen of a divided word in some and not in others |
| `self-checking-course-module` (en) | 4 anchors | the link of 1.x leads to the next exercise |
| `handwriting-workbook` (ar) | about 1 px in a word | 1.x measures bold letters and paints regular ones |
| `arabic-novel-right-bound` (en) | the ink of 2 lines | HarfBuzz gives the native values |
| `stepped-verse-lesenka` (en, ru) | 9 names of styles | 1.x gives two passages the same one |
| `proper-name-marks`, `vertical-notes-and-sidenotes` (en) | marks, at most 0.5 px | 1.x places them from a fixed 0.38 em and not from the face |
| `balloon-kinds`, `comic-epub-guided-view`, `comic-page-splitters`, `tebeo-album-page` (ja) | how a line is cut in pieces | the native tree names the face that lends a glyph |
| `bulaq-framed-page`, `arabic-research-article` (en), the shared design in Arabic | one notice | 1.x compares whole words, and the native engine their ink |
| `variable-font-axes` (en) | 8 widths | the replay of 1.x lacks one instance of the face |
| `ai-preprint-prompt-exemplars` (en) | how three lines are cut in pieces | the lines have the same width |
| `korean-essay-word-breaks`, `primary-workbook-activities`, `thesis-abbreviations-and-glossary` (en) | widths, at most 1.3 px | open: kerning beside a space or a quotation mark |
| `chinese-exercise-book` (zh) | a bullet, 1.9 px | open |
| `manual-see-page-references`, `proof-sheet-diagnostics` (en) | the source of one block | open |
| `nights-ordinal-headings`, `haiku-and-tanka`, `kanbun-kundoku`, `zhuyin-vertical-reader` (en), `markdown-from-other-tools` (ar) | 1 to 6 recorded values | open |

`HeldTree` is compared with the tree written whole: 60 edits at places all over the text of each of the 431 chapters, with 0 differences.
Three of every four pages are not written again.

#### The chapters that still differ, one by one

The guide in twelve languages, the Spanish editions of the Cookbook and the published books were compared again on 28 December, after ADR 467.

| Set | Before | Now |
| --- | ---: | ---: |
| 252 chapters of the guide | 172 | 172 |
| 222 Spanish chapters of the Cookbook | 194 | 194 |
| 147 chapters of the published books | 106 | 109 |
| 431 chapters of the first comparison | 392 | 392 |
| 2,209 stored chapters | 2,146 | 2,148, and 2,136 since [decision 471](DECISIONS.md#471-blocks-keep-clear-of-holes-and-jumps-templates-spreads-and-modules-go-on-together) |

"Before" is the engine of ADR 467 with the tools of today. The 171 of the guide counted a value that only 1.x writes (`editionLocale`), and
the 198 of the Spanish editions counted three recipes that need faces the replay does not have. In the Spanish editions
`katakana-majiri-proclamation` is equal now, and `tahqiq-critical-edition` differs on purpose. Many corrections change letters in chapters
that differ for another reason too, so the counts move less than the pages.

The comparison found these faults of the native engine, now corrected:

- a word with a hyphen that divides no line lost the kerning across it when the paragraph had a link or a style (`BY-SA`);
- the words of justified Thai text were measured letter by letter where a style begins;
- the page of a part ignored the margins that the character grid gives to the page;
- in vertical text a short number among Latin words stood upright. It lies on its side with its sentence, as
  `configuration-east-asian-en.mdx` says, and the tree records it. The sign of `4×3` and such numbers were painted up to 8 pt off;
- two digits set in one square were wider than the square in a line that is full;
- ideographs lay on their side in inline code and in labels of vertical text;
- the calls of notes and raised words of vertical text stood about 4 pt on the wrong side of the line;
- the tone marks of vertical zhuyin stood 0.8 em too low;
- a formula of its own on a vertical page was painted beside its line, up to 25 px off, and the tree gave it another baseline;
- a design text of Latin words in an Arabic face had a gap after a number in parentheses. The room came from the wide Arabic parentheses and
  the painted ones are the narrow Latin ones. 1.x has the same wrong width and does not centre the line. The native width is now that of
  the painted letters.

A second review took the causes one by one, with reduced documents, 1,090 random ones and the widths of HarfBuzz. It found these faults,
also corrected:

- digits and Latin letters of a vertical line took emphasis dots (clreq 5.3.1 gives them none);
- in a vertical line that is full, words with a number and a letter or a sign (`F-16`, `A4×3`) were painted beside their place;
- a short number beside a Latin letter of another style stood upright;
- a design text with `direction: "auto"` took the direction of the document, and not that of its first letter;
- the ink of an Arabic word in two styles (`markInk`) counted only the first part;
- the full stop after an address of a reference list lost its kerning with `citations.bibliography.doi: "text"`;
- the IEEE style left out `[Online]` before the address of a work without a date of access. A group that prints text counts as a variable for
  the group around it (CSL 1.0.2). In 43,916 citations and entries of 22 styles, 264 more are those of 1.x, and none was lost.

`python3 chapters.py REFERENCE NATIVE --fields 6` writes the first columns of these tables. "Values" counts the values that differ. A line
stands elsewhere when it is broken at another word or is on another page or column. The pixels are those of a page at 300 dpi.

The guide. In Japanese and Chinese the big number of the opening page also stands 48 px away, for the same cause.

| Chapter | First value that differs (1.x → native) | Values | A line of text elsewhere | Cause | Decision or issue |
| --- | --- | ---: | --- | --- | --- |
| en/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| en/8 | `page.columns[].bbox.height` 2537.01 → 2535 | 2 | no | 1.x loses the closing cut of the column | 456 |
| en/11 | `block.design.bbox.x` 1683.89 → 1684.12 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| es/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| es/11 | `block.design.bbox.x` 635.66 → 635.89 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| ca/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| ca/8 | `block.line.passages[][]` 45 → 46 | 3 | no | highlight that ends with the hyphen of a divided word | 409 |
| ca/11 | `block.design.bbox.x` 635.66 → 635.89 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| fr/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| fr/11 | `block.design.bbox.x` 1683.89 → 1684.12 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| it/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| it/8 | `block.line.passages[][]` 45 → 46 | 3 | no | highlight that ends with the hyphen of a divided word | 409 |
| it/11 | `block.design.bbox.x` 635.66 → 635.89 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| pt-BR/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| pt-BR/11 | `block.design.bbox.x` 635.66 → 635.89 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| de/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| de/8 | `block.line.passages[][]` 45 → 46 | 6 | no | highlight that ends with the hyphen of a divided word; 1.x loses the closing cut of the column | 409, 456 |
| de/11 | `block.line.piece.width` 34.58 → 34.22 | 8 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off; a last line of words with a frame is wider than its column in 1.x, and the native engine narrows its em spaces | 456 |
| de/13 | `block.line.piece.width` 61.6 → 60.93 | 2 | no | the kerning of `I,` is counted on the other side of a cut; the line has the same width, and HarfBuzz gives the native pieces | 433 |
| el/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| el/8 | `block.line.passages[][]` 41 → 42 | 5 | no | highlight that ends with the hyphen of a divided word | 409 |
| el/11 | `block.design.bbox.x` 635.66 → 635.89 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| ru/5 | `float.table.cells[].line.text` | 11 | no | a code span that holds a grave accent; fault of 1.x | #2743 |
| ru/8 | `block.line.passages[][]` 41 → 42 | 1 | no | highlight that ends with the hyphen of a divided word | 409 |
| ru/11 | `block.design.bbox.x` 1683.89 → 1684.12 | 4 | no | round dots are circles; those of 1.x are 0.2 to 1.6 px off | 456 |
| ar/2 | `block.line.linkUnderlines[].x` 0 → 199.35 | 6 | no | order of two link underlines; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461 |
| ar/3 | `block.line.bbox.width` 811.65 → 810.63 | 3 | no | words with a change of style, shaped in two faces; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, #2795 |
| ar/4 | `block.line.markInk.below` 13.45 → 17.45 | 2 | no | the ink of Arabic marks, which HarfBuzz confirms, or their notice | 409, 413 |
| ar/5 | `float.table.cells[].line.order` | 16 | no | order in which the pieces of framed code are recorded; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, 409 |
| ar/6 | `block.line.markInk.below` 11.9 → 11.2 | 4 | no | words with a change of style, shaped in two faces; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, #2795 |
| ar/7 | `block.line.markInk.below` 13.45 → 17.45 | 2 | no | the ink of Arabic marks, which HarfBuzz confirms, or their notice | 409, 413 |
| ar/8 | `block.line.bbox.width` 924.45 → 929.55 | 16 | no | words with a change of style, shaped in two faces; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, #2795 |
| ar/9 | `block.line.order` | 2 | no | order in which the pieces of framed code are recorded; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, 409 |
| ar/10 | `block.line.order` | 2 | no | order in which the pieces of framed code are recorded; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, 409 |
| ar/11 | `block.line.bbox.width` 852.48 → 849.8 | 38 | no | `●○○` in another fallback face; round dots of 1.x are ellipses; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 409, 456 |
| ar/12 | `block.line.markInk.below` 15.1 → 17.45 | 4 | no | words with a change of style, shaped in two faces; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, #2795 |
| ar/13 | `block.line.bbox.width` 928.5 → 933.95 | 10 | no | words with a change of style, shaped in two faces; the ink of Arabic marks, which HarfBuzz confirms, or their notice | 461, #2795 |
| ar/14 | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| ar/15 | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| ar/16 | `block.line.markInk.below` 14.15 → 17.45 | 1 | no | the ink of Arabic marks, which HarfBuzz confirms, or their notice | 409, 413 |
| ar/17 | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| ar/19 | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| ja/0 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 2 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/2 | `page.flow.centralBaselines.Geist Mono` 0.33 → 0.38 | 1 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/3 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 4 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/4 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 20 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/5 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 43 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/6 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 7 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/7 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 12 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/8 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 8 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/9 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 12 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/10 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 21 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph; `dashAdvances` too | 456 |
| ja/11 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 28 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/12 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 24 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/13 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 20 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/14 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 15 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/15 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 24 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/16 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 59 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/17 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 23 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| ja/19 | `page.flow.centralBaselines.Geist Mono` 0.33 → 0.38 | 4 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph; `dashAdvances` too | 456 |
| ja/20 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 2 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/0 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 2 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/2 | `page.flow.centralBaselines.Geist Mono` 0.33 → 0.38 | 1 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/3 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 4 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/4 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 16 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/5 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 30 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/6 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 7 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/7 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 12 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/8 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 6 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/9 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 12 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/10 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 21 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph; `dashAdvances` too | 456 |
| zh-Hans/11 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 32 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/12 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 24 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/13 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 20 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/14 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 15 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/15 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 25 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/16 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 56 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/17 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 23 | no (1.70 px) | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |
| zh-Hans/19 | `page.flow.centralBaselines.Geist Mono` 0.33 → 0.38 | 4 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph; `dashAdvances` too | 456 |
| zh-Hans/20 | `page.flow.centralBaselines.Fraunces` 0.27 → 0.38 | 2 | no | centre line of a face without 中: 0.38 em; 1.x measures the box of the missing glyph | 456 |

The Spanish editions of the Cookbook.

| Chapter | First value that differs (1.x → native) | Values | A line of text elsewhere | Cause | Decision or issue |
| --- | --- | ---: | --- | --- | --- |
| `accessible-tagged-pdf` | `block.line.bbox.width` 693.75 → 574.69 | 196 | yes, 4 | a face that the replay lacks | — |
| `amendment-redline` | `block.line.passages[][]` 61 → 62 | 8 | no | edge of a highlight at the hyphen of a divided word | 409 |
| `arabic-novel-right-bound` | `block.line.markInk.above` 14.94 → 25.93 | 2 | no | the ink of Arabic marks, which HarfBuzz confirms, or their notice | 409, 413 |
| `arabic-research-article` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `bilingual-metascience-essay` | `block.line.segments` 18 → 17 | 36 | no | the sign after a citation is a piece of its own in 1.x | 409 |
| `boxes-split-float-pin` | `.pages` 5 → 4 | 5328 | yes, 221 | a face that the replay lacks | — |
| `bulaq-framed-page` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `clinical-paper-line-edges` | `block.line.highlights[].width` 41.94 → 40.36 | 5 | no | edge of a highlight at the hyphen of a divided word | 409 |
| `colour-coded-study-highlights` | `block.line.highlights[].width` 183.14 → 182.7 | 9 | no | edge of a highlight at the hyphen of a divided word | 409 |
| `die-cut-window-cover` | `page.columns[].availableHeight` 438.78 → 1045.28 | 1 | no | 1.x loses the closing cut | 456 |
| `haiku-and-tanka` | `block.line.piece.ruby.jukugo` missing | 6 | no | the record `jukugo` of a reading | 409 |
| `kanbun-kundoku` | `page.header.blocks[].clip` True → False | 4 | no | `clip` of a header text that nothing cuts | 408 |
| `korean-essay-word-breaks` | `block.line.piece.width` 265.72 → 266.3 | 42 | no | **open**: kerning of a quotation mark beside Hangul | #2790 |
| `nights-ordinal-headings` | `block.line.order` missing | 4 | no | order recorded for an address read from the left | 456 |
| `primary-workbook-activities` | `block.line.bbox.width` 681.57 → 682.33 | 2 | no | **open**: kerning beside an em space, 0.75 px | #2790 |
| `print-ready-pdf` | `.pages` 5 → 4 | 1838 | yes, 70 | a face that the replay lacks | — |
| `proof-sheet-diagnostics` | `block.sourceStart` 1381 → 1412 | 1 | no | source of a block after a fence: 1.x counts the line of the fence | 456 |
| `proper-name-marks` | `block.line.marks[].y` 4.38 → 4.88 | 23 | no | side marks stand from the centre of the face; 1.x uses a fixed 0.38 em (0.5 px) | 456 |
| `prose-without-stacks` | `block.line.passages[][]` 56 → 57 | 4 | no | edge of a highlight at the hyphen of a divided word | 409 |
| `puzzle-page-upside-down-answers` | `page.columns[].bbox.height` 1452.76 → 1291.67 | 4 | no | 1.x loses the closing cut | 456 |
| `self-checking-course-module` | `.anchors[].y` 304.49 → 159.82 | 4 | no | 4 anchors; the link of 1.x leads to the next exercise | 456 |
| `songbook-melody-words-chords` | `block.bbox.y` 742.42 → 713.25 | 18 | yes, a heading | 1.x leaves a heading alone at the foot of a page | #2766 |
| `stepped-verse-lesenka` | `block.line.piece.charStyle.id` 0 → 1 | 9 | no | number of the style of each passage; 1.x gives two passages the same one | 409 |
| `tahqiq-critical-edition` | `page.openerBand.blocks[].line.xOffset` 40.45 → 44.26 | 4 | no | a number among Latin words in a design text has the room of its Latin parentheses; 1.x measures the Arabic ones and paints the Latin | the last point above |
| `thai-declaration-word-breaks` | `block.line.text` | 12 | yes, 2 | 1.x breaks inside a word | #2747 |
| `variable-font-axes` | `block.line.bbox.width` 300 → 296.76 | 484 | yes, 11 | one instance of the variable face that the replay lacks | #2726 |
| `vertical-notes-and-sidenotes` | `block.line.marks[].y` -21.01 → -21.06 | 8 | no | side marks stand from the centre of the face; 1.x uses a fixed 0.38 em (0.06 px) | 456 |
| `zhuyin-vertical-reader` | `page.header.blocks[].clip` True → False | 4 | no | `clip` of a header text that nothing cuts | 408 |

The published books.

| Chapter | First value that differs (1.x → native) | Values | A line of text elsewhere | Cause | Decision or issue |
| --- | --- | ---: | --- | --- | --- |
| `alf-layla/101-frame` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/102-merchant-jinni` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/103-fisherman-jinni` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/104-porter-ladies` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/105-three-apples` | `.contentWarnings.arabicMarksExceedLeading` 3 → 1 | 5 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/106-hunchback` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/107-anis-al-jalis` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/108-ghanim` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/109-umar-numan` | `.contentWarnings.arabicMarksExceedLeading` 8 → 1 | 6 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/110-nuzhat-wedding` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/115-kan-ma-kan` | `.contentWarnings.arabicMarksExceedLeading` 7 → 1 | 5 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/120-alaeddin-shamat` | `.contentWarnings.arabicMarksExceedLeading` 3 → 2 | 7 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/125-yemeni-six-slave-girls` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/130-ali-misri` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/135-sindbad` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/140-g-utbah` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/150-ali-nur-maryam` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/155-abdallah-sea` | `.contentWarnings.arabicMarksExceedLeading` 3 → 1 | 2 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/160-abdallah-fadil` | `.contentWarnings` missing | 1 | no | 1.x warns where the marks of two words over each other could meet, and the native engine only where their ink does (a notice) | 409, 413 |
| `alf-layla/902-credits` | `block.line.bbox.width` 1419.15 → 1414.12 | 18 | no | `←` in another fallback face | 409 |
| `bioquimica-feduchi/01-las-bases-de-la-bioquimica` | `page.columns[].availableHeight` 1172.83 → 1173.23 | 49 | no | fallback faces of α, ⇌ and other signs | 409 |
| `deep-sky/03-solar` | `block.line.bbox.width` 1089.84 → 1088.96 | 3 | no | pieces cut at a dash or in an address; HarfBuzz gives the native widths | 433 |
| `deep-sky/05-galaxies` | `block.line.bbox.width` 1106.25 → 1105.32 | 5 | no | pieces cut at a dash or in an address; HarfBuzz gives the native widths | 433 |
| `deep-sky/06-cosmos` | `block.line.bbox.width` 1123.57 → 1122.13 | 6 | no | pieces cut at a dash or in an address; HarfBuzz gives the native widths | 433 |
| `don-quijote/06-capitulo-04` | `block.line.bbox.width` 942.99 → 942.11 | 15 | no | pieces cut at a dash or in an address; HarfBuzz gives the native widths | 433 |
| `don-quijote/13-capitulo-11` | `block.line.bbox.width` 980.39 → 979.52 | 3 | no | pieces cut at a dash or in an address; HarfBuzz gives the native widths | 433 |
| `don-quijote/17-creditos` | `block.line.bbox.width` 446.93 → 447.6 | 14 | no | pieces cut at a dash or in an address; HarfBuzz gives the native widths | 433 |
| `kokoro/01-kami` | `block.line.segments` 6 → 2 | 14 | no | pieces cut at the ideographic space | 409 |
| `kokoro/903-colophon` | `page.openerBand.blocks[].line.width` 685.06 → 684.56 | 1 | no | **open**: 0.5 px of kerning in a design text | #2790 |
| `openstax-fisica/03-02-vectores` | `page.columns[].availableHeight` 2704.72 → 1989.01 | 128 | no | a figure cited on page 38 stands in the free side column of that page; 1.x sets it a page later (first free place, `document-format-resources`) | 413 |
| `pintura-espanola/07-05-juan-de-pareja` | `float.sourceStart` 3398 → 3174 | 1 | no | place in the source of a printed address | 413 |
| `senales/02-editorial` | `page.columns[].bbox.height` 660 → 708.15 | 9 | no | empty columns at the end of a band are recorded or not | 413 |
| `senales/03-aire` | `block.sourceStart` 10686 → 10622 | 5 | no | place in the source of a printed address | 413 |
| `senales/04-agua` | `page.columns[].bbox.height` 550 → 598.15 | 15 | no | empty columns at the end of a band are recorded or not | 413 |
| `senales/05-suelo` | `block.line.sourceEnd` 8266 → 8404 | 2 | no | place in the source of a printed address | 413 |
| `senales/06-quimicos` | `page.columns` 6 → 8 | 6 | no | empty columns at the end of a band are recorded or not | 413 |
| `senales/08-industria` | `block.line.sourceEnd` 10018 → 10171 | 4 | no | place in the source of a printed address | 413 |
| `senales/09-ruido` | `page.columns` 3 → 5 | 2 | no | empty columns at the end of a band are recorded or not | 413 |

#### The letters that are painted

The trees have the places of lines and pieces, and not of letters. `glyphs.mjs` prints chapters with the PDF writer of 1.x, the example
`document_tree` with the native one, and `glyphs.py` compares the glyphs and the distance between their origins. A printed face numbers its
glyphs anew, so the script knows a glyph by its outline, and pairs it with the nearest one of the same outline and size on the page. It
needs PyMuPDF and fontTools.

```sh
cd rust/migration/tree
node chapters.mjs OUT guide                   # the cases: OUT/in0.jsonl
node glyphs.mjs CASES.jsonl ONE               # ONE/<n>.pdf, 1.x
document_tree CASES.jsonl TWO --pdf           # TWO/<n>.pdf, native
python3 glyphs.py CASES.jsonl ONE TWO --show 5
```

A sample of 49 public chapters in Latin, Greek, Cyrillic, Arabic, Chinese, Japanese, Korean, Thai and Devanagari letters. Distances are in
points. "Only" counts the glyphs without a partner within 3 pt.

| Chapter | Pages | Glyphs of 1.x | In both | Only in 1.x | Only in the native engine | Median | 99 % | Greatest | Over 0.05 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| guide/en/3 | 7 | 10527 | 10527 | 0 | 0 | 0.000 | 0.007 | 0.219 | 37 |
| guide/en/7 | 5 | 8986 | 8986 | 0 | 0 | 0.000 | 0.000 | 0.224 | 26 |
| guide/es/3 | 7 | 10431 | 10431 | 0 | 0 | 0.000 | 0.007 | 0.144 | 33 |
| guide/es/7 | 5 | 9096 | 9096 | 0 | 0 | 0.000 | 0.000 | 0.304 | 32 |
| guide/de/3 | 7 | 10627 | 10627 | 0 | 0 | 0.000 | 0.014 | 0.219 | 43 |
| guide/de/7 | 5 | 9459 | 9459 | 0 | 0 | 0.000 | 0.000 | 0.219 | 24 |
| guide/fr/3 | 7 | 10385 | 10385 | 0 | 0 | 0.000 | 0.007 | 0.176 | 31 |
| guide/fr/7 | 5 | 8950 | 8950 | 0 | 0 | 0.000 | 0.000 | 0.304 | 22 |
| guide/ca/3 | 7 | 10318 | 10318 | 0 | 0 | 0.000 | 0.007 | 0.208 | 29 |
| guide/ca/7 | 5 | 9141 | 9141 | 0 | 0 | 0.000 | 0.000 | 0.176 | 22 |
| guide/it/3 | 7 | 10508 | 10508 | 0 | 0 | 0.000 | 0.007 | 0.176 | 40 |
| guide/it/7 | 5 | 9506 | 9506 | 0 | 0 | 0.000 | 0.000 | 0.288 | 30 |
| guide/pt-BR/3 | 7 | 10133 | 10133 | 0 | 0 | 0.000 | 0.007 | 0.192 | 29 |
| guide/pt-BR/7 | 5 | 9148 | 9148 | 0 | 0 | 0.000 | 0.000 | 0.256 | 18 |
| guide/el/3 | 8 | 9833 | 9833 | 0 | 0 | 0.000 | 0.046 | 0.333 | 94 |
| guide/el/7 | 5 | 8989 | 8989 | 0 | 0 | 0.000 | 0.066 | 0.333 | 158 |
| guide/ru/3 | 7 | 9007 | 9007 | 0 | 0 | 0.000 | 0.050 | 0.190 | 91 |
| guide/ru/7 | 5 | 7803 | 7802 | 1 | 1 | 0.000 | 0.059 | 0.242 | 114 |
| guide/ar/3 | 7 | 8016 | 8012 | 4 | 4 | 0.000 | 0.002 | 0.246 | 5 |
| guide/ar/7 | 5 | 7192 | 7188 | 4 | 4 | 0.000 | 0.003 | 0.005 | 0 |
| guide/ja/3 | 7 | 4255 | 4254 | 1 | 1 | 0.000 | 0.001 | 0.760 | 28 |
| guide/ja/7 | 5 | 3656 | 3646 | 10 | 10 | 0.000 | 0.407 | 0.760 | 134 |
| guide/zh-Hans/3 | 7 | 4047 | 4046 | 1 | 1 | 0.000 | 0.001 | 0.001 | 0 |
| guide/zh-Hans/7 | 5 | 3586 | 3577 | 9 | 9 | 0.000 | 0.407 | 0.407 | 116 |
| bunko-novel-furigana | 9 | 3979 | 3979 | 0 | 0 | 0.000 | 0.000 | 0.000 | 0 |
| vertical-novel-right-bound | 11 | 5112 | 5112 | 0 | 0 | 0.000 | 0.002 | 0.002 | 0 |
| vertical-newspaper-tiers | 2 | 1868 | 1868 | 0 | 0 | 0.000 | 0.000 | 0.000 | 0 |
| japanese-technical-manual | 5 | 3059 | 3059 | 0 | 0 | 0.000 | 0.720 | 0.810 | 161 |
| genko-yoshi-manuscript | 3 | 1173 | 1173 | 0 | 0 | 0.000 | 0.000 | 0.000 | 0 |
| chinese-novel-horizontal | 7 | 3652 | 3652 | 0 | 0 | 0.000 | 0.000 | 0.000 | 0 |
| chinese-dictionary-page | 4 | 3099 | 3099 | 0 | 0 | 0.000 | 0.000 | 0.008 | 0 |
| tang-poems-facing-english | 10 | 3830 | 3830 | 0 | 0 | 0.000 | 0.000 | 0.100 | 1 |
| vocalised-classical-prose | 4 | 4120 | 4120 | 0 | 0 | 0.000 | 0.004 | 0.004 | 0 |
| bulaq-framed-page | 6 | 6541 | 6541 | 0 | 0 | 0.000 | 0.000 | 0.004 | 0 |
| qasida-diwan-page | 4 | 4221 | 4221 | 0 | 0 | 0.000 | 0.003 | 0.004 | 0 |
| arabic-newspaper-two-columns | 2 | 8182 | 8182 | 0 | 0 | 0.000 | 0.005 | 0.005 | 0 |
| greek-maths-textbook | 3 | 3143 | 3143 | 0 | 0 | 0.000 | 0.000 | 0.104 | 3 |
| homer-polytonic-facing-translation | 6 | 3662 | 3662 | 0 | 0 | 0.000 | 0.000 | 0.000 | 0 |
| monotonic-greek-novel | 7 | 6006 | 6006 | 0 | 0 | 0.000 | 0.000 | 0.341 | 3 |
| russian-physics-textbook | 4 | 3391 | 3391 | 0 | 0 | 0.000 | 0.000 | 0.291 | 4 |
| kobzar-ukrainian-poems | 6 | 1818 | 1818 | 0 | 0 | 0.000 | 0.000 | 0.000 | 0 |
| russian-novel-notes-by-page | 10 | 11071 | 11071 | 0 | 0 | 0.000 | 0.000 | 0.105 | 2 |
| spanish-pocket-novel | 5 | 5076 | 5076 | 0 | 0 | 0.001 | 0.020 | 0.061 | 11 |
| polish-novel-chapter | 9 | 8285 | 8285 | 0 | 0 | 0.000 | 0.000 | 0.189 | 33 |
| ieee-conference-paper | 2 | 8233 | 8233 | 0 | 0 | 0.000 | 0.000 | 0.200 | 4 |
| hindi-story-chapter | 10 | 9323 | 9323 | 0 | 0 | 0.000 | 0.000 | 0.004 | 0 |
| thai-declaration-word-breaks | 9 | 5772 | 5720 | 52 | 52 | 0.000 | 0.001 | 0.004 | 0 |
| korean-essay-word-breaks | 3 | 1869 | 1865 | 4 | 4 | 0.000 | 0.720 | 1.440 | 187 |
| justification-lab | 3 | 5364 | 5364 | 0 | 0 | 0.000 | 0.000 | 0.162 | 1 |
| all | | 325448 | 325362 | 86 | 86 | 0.000 | 0.013 | 1.440 | 1566 |

All 474 chapters of the guide and of the Spanish Cookbook were printed too, during the second review and before its last corrections:
2,809,025 glyphs of 1.x, 99.3 % with a partner, half of them at 0.000 pt, 99 % within 0.089 pt and the farthest at 2.99 pt. Most of those
without a partner are in the four recipes whose faces the replay lacks and in words inside pictures, which this print leaves out.

What the distances are:

- up to 0.3 pt along lines that are not justified: the PDF of 1.x writes rounded widths, and the error adds up;
- 0.2 to 0.5 pt in a hyphen at the end of a line: the native engine kerns it with its word, as HarfBuzz does;
- up to 2 pt in some words with signs and digits (`7,00` in Inria Serif): the PDF of 1.x applies the kerning of some pairs twice. HarfBuzz
  gives the native places, which are also those of the tree of 1.x;
- 0.4 pt in the code of vertical Chinese and Japanese pages, and 12 pt in their big numbers: the centre line of a face without 中 (ADR 456);
- about 2.5 pt in digits and `…` inside inline code of vertical text, when `codeStyle.inline` gives the code a look of its own: 1.x gives
  them a whole square and prints them over the next letter;
- `١.٢` in the label of a reference in Arabic (`شكل ١.٢`): 1.x paints `٢.١`. The native order is the one of the Unicode bidirectional algorithm;
- up to 2.8 pt in the joined letters of `handwriting-workbook`: 1.x moves the pen by the offset of the joining stroke;
- 0.5 to 2.2 pt after `。` and `、` beside kana, and beside Hangul: **open**, kerning in the text of ideographs (#2790);
- at most 0.5 pt in some letters of `recipe-card` and `reading-primer-syllables`: **open**.

`letters.py` keeps 19 small cases with the places of 1.x in `letters-sample.json`, and `tests/painted_letters.rs` checks them.

#### Whole books with their own faces

| Cases | Same tree as 1.x |
| --- | --- |
| 147 chapters of the eleven published books (`tree/presets.ts`) | 109 |
| the 21 chapters that isolated the faults then (`tree/book-sample.json` has more now) | 21 |

ADR 413 has the rules and the differences that are kept. The comparison found these faults, now corrected:

- a figure first cited inside a box was set inside it, with its caption in one line;
- a box across the page right under another one stood a line too low;
- a tall floated box that cannot be divided left the page before it nearly empty;
- pictures with a safe area did not grow to fill their column, and the white under a figure stayed when the text above it moved;
- a margin figure could stand before one with a lower number;
- columns that end in a box with a list were left short, and end notes stood under the levelled text and not at the foot of the page;
- printed web addresses were not divided, and tracked words were measured in pieces;
- the words of SVG pictures were set in another face, and the bold ones were outlined in the PDF;
- `**pOH\***` and `***x** y*` lost an asterisk or their emphasis;
- in the contents, a title cut between two ideographs lost its space, and the leader ran through a wide folio;
- a design text that asks to be cut at its box was painted whole.

The whole books that differed most were compared again on 27 December (ADR 453). `don-quijote#en` (148 pages) and
`corporate-fifth-ink-report` have no page that differs. The guide has the page counts of 1.x in every edition compared: 7 pages differ in
some value in Arabic, 3 in Russian, 3 in Greek, 22 in Japanese and 21 in Chinese.

#### Content in the frames of composed pages (#2786)

141 kinds of content were set in 27 kinds of frame: linked, turned, scaled, vertical, read from the right, in columns and with automatic
height. Of these 3,807 pages, 3,587 have the tree of 1.x, up from 2,817, and so have 1,224 of 1,400 frames with content chosen at random.
ADR 454 gives the causes of the others. Edits in these pages give the same pages as a new composition.

### Vector plates against librsvg (#2454)

`python3 rust/migration/pdf-plates.py OUT COMMAND...` prints the 20 drawings of `pdf-vector.mjs` as figures of a book and compares the page
with librsvg at 288 dpi. The PDF of the native engine agrees on all of them: at most 0.72 % of the pixels of a plate differ, in the crossings
of 250 thin lines, and none in 16 plates. The plate with a word is not judged, because librsvg takes the face from the machine.

1.x has other colours in four plates and in a gradient on a stroke (#2768). So the strict comparison of pixels between both writers
cannot be equal there, and the native writer keeps the colours of the drawing. The blur of the plate `filter` is drawn in pixels, with the
warning `pdfRasterizedSvg`.

### One setting at a time (#2727)

12,811 cases, each with one setting changed (`tree/settings.py`). On 27 December, 12,364 have the tree of 1.x, up from 12,019 earlier that
day. 309 differ, 92 are refused by 1.x only, 28 by the native engine only and 18 by both (#2792). ADR 415 and 460 have the faults that
were corrected and the kinds of difference that remain. The largest groups are the names and widths of fallback faces, number formats
whose letters the face
lacks, and closing pages that 1.x does not level.

### Variable fonts (#2726)

35 cases of a variable font with five axes (`opsz`, `wght`, `wdth`, `GRAD`, `slnt`) have the lines of 1.x: weights from 100 to 1000,
sizes from 7.5 to 30 pt at 96 and 150 dpi, single axes, named instances, figures, lists and notes. The differences are the kerning
beside a space, which each engine gives to another segment, and the height of a title divided inside a word, where 1.x reserves two
lines for four. The PDF has the same instances and the page looks the same. The reflowable EPUB sets the same axes. IDML and Word name the base family. IDML also names the
style of the nearest named instance (`ExtraBlack`), where 1.x writes the variation as a family that InDesign cannot find.

### Outlined, hollow and dotted letters (#2728)

Titles, running heads and chips with `stroke`, `hollow` and `dotted` look the same in the PDF of both engines. The outlines are the same
strokes. The dots have the same spacing and size, but not always the same place on a stroke: 1.x reads them off the canvas, which can
set a variable font at another optical size than the PDF.

The cases of `tree/settings.py` were also painted (`painted_pages`), and `tree/unpainted.py` lists the settings that change the tree and
leave the SVG pages alone. These letters were the only setting that no page showed. The rest of the list has no ink to change: a radius
on a box without a border, a weight that the family does not have, an indent on a line set to the right.

### Pictures, plates and special inks of a print PDF (#2729)

`pintura-espanola` (48 pages, colour paintings) was printed by both engines with six print settings, and Ghostscript separated pages of
each file (`tiffsep`, 36 dpi). The table gives the ink of each plate, from 0 to 255, as a mean of 12 pages.

| Print settings | Plate | Native | 1.x |
| --- | --- | ---: | ---: |
| PDF/X-4 and PDF/X-1a | Cyan | 49.0 | 49.6 |
| | Magenta | 41.8 | 42.4 |
| | Yellow | 37.0 | 37.4 |
| | Black | 39.9 | 40.7 |
| `convertImages: false` | Cyan | 48.0 | 48.5 |
| | Black | 37.7 | 38.4 |
| Two inks, `Black` and `Warm` | Black | 50.2 | 51.0 |
| | Warm | 37.8 | 38.6 |
| | Cyan, magenta, yellow | 0 | 0 |

The difference left is in the edges of the letters, and it goes away with the resolution: on a page of text only, black is 13.5 against
16.6 at 36 dpi and 7.34 against 7.33 at 1,200 dpi. With a white, a varnish and a spot colour in the running head, those three plates are
the same in both files.

The times of the whole command, one run each on the development computer, were 3.7 s (1.x: 9.3 s) for PDF/X-4, 2.1 s (7.9 s) for two
inks and 0.16 s (0.89 s) with the pictures left as they are. In PDFs without print settings, the only change in eight public books is
the order of the entries of the pictures.

### Printed pages of the public books (#2764)

`page-images.py` compares the PDF pages of the 591 public books that have chapters (3,144 pages), as ADR 424 describes.

The comparison ran in colour, and 406 books are the same. What is left in the other 185 (46 titles, 396 pages) was looked at, title by title:

| What differs | Titles | Cause |
| --- | --- | --- |
| A heading over a score | `songbook-melody-words-chords` in Spanish, page 3 | 1.x leaves the heading of a song alone at the foot of the page before (#2766), and fills page 3 from there |
| Words of a map or a chart | `magazine-three-column-feature`, `annual-report-flush-columns`, `research-poster`, `children-textbook-pages`, `figures-float-where-cited` | 1.x ignores letter spacing and draws spikes on outlines (ADR 424) |
| Words of a matching exercise | `puzzle-page-upside-down-answers`, `chinese-exercise-book` | 1.x prints them in black in a text of another colour (#2737) |
| Dotted letters to trace | `handwriting-workbook` | The dots start at another point of the outline |
| QR codes | `museum-guide-qr-link-notes`, `product-manual-warnings` | The same code (version, mask and address). The edges of its squares are smoothed otherwise |
| Pictures and fine lines | The other titles | No difference to the eye: smoothing of thin lines, pictures and hinted type at 72 dpi |

The 591 books take 45 s of the native command, added up, and more than 850 s of 1.x. The books with music, which it engraves itself
(ADR 425), are 5 titles of them. In `packages/postext-rust/tests/music.rs` a score is compared with the drawing of 1.x.

### Printed pages of composed pages (#2474)

Composed pages had been compared as trees. This run compares them as pictures. Both engines print the same request with the same font
files, and Poppler paints both PDFs at 144 dpi:

    POSTEXT_NAMED_FONTS=FACES POSTEXT_LETTER_DIST=packages/postext/dist \
      python3 rust/migration/page-images.py cases OUT [MORE]

Without `MORE` there are 150 requests: the 9 from InDesign files, the 91 of `tree/composed-sample.json`, the 23 inputs of
`composed/cases.mjs`, 2 school units and 25 chapters of public books that have composed pages. They have turned, scaled and vertical
frames, spreads, linked frames, labels, overlaps, repeated content, exercises and decorations. `MORE` is a file of
`tree/composed-cases.mjs`, or one of `random/documents.py` (`*.jsonl`). A picture that a case does not bring is replaced by a drawing with another mark in each corner, so that a turn
or a crop shows. Case text in an East Asian, Arabic or Hebrew script is set in a face that has it.

| Set, 27 December | Requests | That differ | Pages | That differ |
| --- | ---: | ---: | ---: | ---: |
| In the repository | 150 | 31 | 379 | 59 |
| With the 2,533 generated cases | 2,683 | 248 | 5,359 | 427 |

No request failed in either engine. The pages that differ were looked at by kind of case. They have these causes:

| What differs | Where | Cause |
| --- | --- | --- |
| Kana after `す。` or `れ、` moved by up to 0.08 em, and justified lines short by as much | `illustrated-timeline-spread` and `children-textbook-pages` in Japanese, `ribbons`, `initials` | Fault of the native engine, corrected: it kerned characters that had been measured one by one |
| Text or pictures below the foot of a short frame | 320 pages of 173 requests, `mixedfit`, `links`, `focused/fit` | On purpose: 1.x cuts them (ADR 454) |
| The rest of a story after a group of columns | `mixedfit/columns-next-page` | On purpose (ADR 392, 457) |
| Letter spacing of the part of a paragraph in the next frame | `splitwrap`, `links/narrow-justify` | On purpose (ADR 313) |
| `vertical-lr`, and the page number of a mark at the fold | `spreads/vertical-left`, `exclusions/vertical-lr`, `pagemarks/edge` | On purpose (ADR 391) |
| The line through a completed task | `tasks`, `framelists` | On purpose: at the height that the face asks for (ADR 337) |
| Letters that the face lacks | `idml-cjk-rtl` page 2, `scalars`, `symbols/arabic-chosen` | 1.x prints boxes, or nothing. The native engine takes the letter from another face of the document, and closes up the boxes |
| A yellow band under words | `idml-styles` | 1.x paints a mark whose colour is transparent (`#ffffff00`, as its own import of IDML writes it) in the usual yellow |
| Spikes on the outlines of labels | Maps of `children-textbook-pages`, `school-atlas-labelled-maps` | Fault of 1.x (ADR 424) |
| Width of the plates of Chinese labels | `children-textbook-pages` in Chinese | 1.x measures the letters of ZCOOL KuaiLe 1 em wide, and the face says 0.92 em |
| The gap beside a `:swatch` in a line from right to left | `school-atlas-labelled-maps` in Arabic | 1.x puts it on the outer side |
| Leaders and page numbers of vertical contents, 1 pt to one side | `children-textbook-pages` in Chinese and Japanese, `contents/frame-vertical` | 1.x does not centre them in the column if their face is not that of the entry (ADR 203) |
| A turned frame on a page read from the right | `autosize/rtl-turned`, `ribbons/r-rotated`, `ribbonfit/r-rotated` | 1.x turns it against the clock. Its documentation says clockwise, also on mirrored pages |
| Short lines of a frame read from the right on a vertical page | `ribbons/v-rtl-*`, `ribbonfit/v-rtl*` | The PDF of 1.x sets them at the foot. Its tree and its HTML set them at the head |
| The full stop that ends a Japanese line in a paragraph read from the right | `ribbons/r-lake`, `r-river` | 1.x leaves it at the right. The Unicode rules for direction put it at the left |
| The accent of a dropped initial | `initials/cluster`, `pair` | 1.x prints it beside the letter |
| Numbers of a list beside an obstacle | `exclusions/numbered` | 1.x leaves them on the obstacle |
| A few dozen pixels in the edges of letters and thin lines | `idml-anchored`, `idml-tables`, `magazine-threaded-frames`, `ribbonfit/r-ltr` and others | Noise of the raster: letters less than half a pixel apart |

A second run, on 28 December, took ordinary pages with random Japanese and Chinese lines: 300 documents of the kind `cjk-lines` of
[random](random/README.md), seed 1. Before the corrections 160 of them differed, on 328 pages. Now 75 differ, on 105 pages. The first run
gives the same 248 requests and 427 pages with these corrections. They are:

| What differed | Cause |
| --- | --- |
| Characters after a full stop or a comma moved, as in the first table | The native engine kerned them |
| Centred and right-aligned lines with a mark that hangs, moved by the width of the mark or half of it | The native engine counted the mark in the alignment |
| Justified lines with a space and a mark that hangs | The native engine took the width of the mark from the spaces, to none in a narrow line |
| `*…*` with a Korean letter outside and a punctuation mark inside | The native engine left the asterisks |
| Korean words divided in a paragraph that has a hyphen or a dash in a word, and hyphens in divided Korean and Japanese words | The native engine used the rules for Latin words |

What is left in those 75 documents:

- 1.x pads both ends of a highlight that goes on in another line (ADR 337). This is the most common difference.
- 1.x cuts text at the edge of the column, and the native engine shows it (ADR 454).
- 1.x prints a box title or a running head in one string, with the kerning of the face. The letters are up to 1 px apart.
- 7 documents break a justified paragraph at other places. Both results follow the rules for the ends of lines. The cause was not found.

In a line read from the right, 1.x counts a mark that hangs when it stands at the right. The documentation leaves such marks out of the
alignment, and the native engine does so on both sides.

In 200 random Korean documents, 101 have a line that breaks at another place than in 1.x (119 before). 1.x can part a word after a
closing quotation mark, and puts `…` at the start of a line, against its own rule for Korean. A native paragraph with a break inside a
word, as after a hyphen, still fills its lines one by one.

The cases print with the settings of screen PDFs. Special inks and die-cuts are not in this run.

### The native engine in the layout worker (#2725)

The documents that `NativeLayout` returns after 6 edits are those of a new layout in 423 of 423 public chapters. The other 8 stay with
the TypeScript engine, for the reasons that `nativeObstacle` gives.

## Files checked by outside tools

### Validators on the native outputs (#2448)

Executable built from 8243a84eb5 with `cd packages/postext-rust && cargo build --locked --offline --release --features cli`. veraPDF 1.28
(Homebrew; core 1.28.2), EPUBCheck 5.4.0, Poppler 26.10, LibreOffice 26.8.2.2, macOS. The [31 December results](results/validators/2026-12-31.json)
use the native command built with `node packages/postext-cli/scripts/build-bin.mjs --current` on macOS arm64,
with the tree changes of `a43cba4272` and the guide in `fb4a89f745`. All 591 books passed each check.
The command ran offline with three workers. No previous results were reused.

```sh
OFFLINE=1 JOBS=3 python3 rust/migration/native-validators.py "$(mktemp -d)" /path/to/postext-native
```

The script writes each of the 591 public books that have chapters four times and keeps one line for each book. Run it again to go on. `ONLY`, `EVERY`, `CHECK`, `OFFLINE` and `KEEP` are explained at its head. The full run takes much longer than a minute; eight books take about one.

| Check | Files | Pass, 26 December | Pass, 28 December | Pass, 31 December |
| --- | ---: | ---: | ---: | ---: |
| PDF/A-2u | 591 | 570 | 590 | 591 |
| PDF/UA-1 | 591 | 540 | 590 | 591 |
| PDF/A-4 | 591 | 590 | 590 | 591 |
| PDF/UA-2 | 591 | 538 | 590 | 591 |
| EPUB fixed, no error or warning | 591 | 557 | 591 | 591 |
| EPUB reflowable, no error or warning | 591 | 530 | 591 | 591 |

After #2776 (decisions 441 and 443), 590 books passed all six checks.
The guide used U+25CF and U+25CB in a face that lacked them. The 1.x
command had the same fault.

On 31 December the [guide](../../guide/build_preset.py) gained two original
marker faces for its exercise levels (#2809). The faces in
[build_levels.py](../../guide/build_levels.py) are generated once with
fontTools and Brotli. Their advances are 600 and 472 units per thousand
for the Latin and Arabic layouts respectively. Use the existing
`symbolFont` option in the document. No reader needs a system font for the
signs. Regenerating the font files is optional when building the book.

The downloadable guide and the Sandbox asset match, 1,386 bytes larger
including both font files. Its other 575 ZIP entries are unchanged. Compare
the two PDFs with `--offline --pdfx none --pdfa 2u --pdfua 1` and
`--set pdfGeneration.archive.onConflict=fix`, once per `--locale`.
In the twelve editions the glyph origins and page counts were unchanged.
The English edition has 207,444 glyphs. Nine missing glyphs became the
two distinct signs in the three level indicators. Only pages 60 and 61
changed when rendered at 144 dpi. The updated guide passed all four PDF
and both EPUB checks in isolation.

```sh
ONLY=postext-guide OFFLINE=1 python3 rust/migration/native-validators.py "$(mktemp -d)" /path/to/postext-native
```

The same validators passed a picture in the guide in which every Han
character was a rectangle (#2810). Export the guide with `--locale es
--offline --cache-dir <empty-directory>` and inspect figure 4.3 on page
30. Both the 1.149.1 command and the native writer reproduced the loss.
A webfont embedded in the SVG helped only the native command. Adding a
book-wide font containing just the 17 characters also affected unrelated
pages in the absence of the full CJK fonts.

The [source drawing](../../guide/cjk-composition.source.svg) retains the
text. [build_cjk_sample.py](../../guide/build_cjk_sample.py) uses the
existing Noto Serif SC file in the Chinese novel to outline just the
sample. The SVG title, accessible name and labels retain its reading.
Run the script before rebuilding the guide if the drawing changes. Only
this SVG changed among the 578 entries in the book. Its archive grew by
6,864 bytes. Both copies contain identical bytes.

Across the twelve editions on each of the two commands, an offline
before/after comparison at 144 dpi found exactly one changed page per
edition and command, 24 of 2,824 pages in all. All 57 cells of each
drawing refer to real paths. Text and geometry on the other pages were
unchanged. Check that the Han characters appear in both rows and both
vertical columns. The offline checks do not imply that every translated
label in other pictures has its requested face. The updated book
passed the four PDF and two EPUB checks again.

On 26 December 485 books passed. The other 106 were written with the 1.x command and validated in the same way ([counts](results/validators/1.x-same-books.json)). These were the faults:

| Fault | Books | Of them, only in the native output |
| --- | ---: | ---: |
| A mark glyph has no Unicode value (2u 6.2.11.7.2, UA-1 7.21.7, UA-2 8.4.5.8) | 20 | 20 |
| Figure without alternate text, UA-1 7.3 | 30 | 27 |
| The same, UA-2 8.2.5.28.2 | 30 | 30 |
| Entry of a list of figures without Ref (UA-2 8.2.5.8) | 2 | 2 |
| .notdef glyph (the guide, signs that Geist lacks) | 1 | 0 |
| EPUB date not in W3C form (OPF-053, a warning), in both layouts | 34 | 34 |
| Reflowable EPUB: `svg` not declared for a chapter (OPF-014) | 23 | 23 |
| Reflowable EPUB: page break inside `<ruby>` (RSC-005) | 4 | 4 |

The fixed EPUBs have warnings and no errors. On these 106 books 1.x has faults that the native output does not: ActualText with private code points in 4 PDF/A-4 files, untagged content in school-atlas-labelled-maps (ar), glyph widths, a glyph without Unicode and a misplaced Caption in the guide, a table of contents out of reading order (NAV-011) in 2 books, and parse errors (RSC-005) in 3 fixed EPUBs. The 1.x command was not run on the 485 books that pass. The recipe `thesis-deposit-pdfa` attaches its source and refuses conflicts, so the run writes it with `onConflict=fix`. With its own targets it passes PDF/A-3u and PDF/UA-1 in both languages.

The jobs `epubcheck` and `verapdf` of ci.yml now check nine recipes written by the native command. Eight of them (48 checks) pass locally
with `OFFLINE=1`. The job `native` builds the command only when the hash of its sources changes. The ninth, `arabic-workbook-rtl`, is in
Arabic. It downloads its faces, since the command has none of its own for that script.

### Mixed directions in the native PDF (#2417)

```sh
bun=packages/postext-cli/node_modules/.bin/bun
$bun rust/migration/bidi-publication.ts write "$out/books"
# for each of the four books, with both commands: pdf BOOK --offline --pdfua 1 -o DIR/NAME.pdf
$bun rust/migration/bidi-publication.ts compare "$out/1.x" "$out/rust"
```

The specimens are the texts of the 1.x suite `bidiTagging.test.ts`, in Amiri and IBM Plex Sans Arabic, in an English and in an Arabic book. The Hebrew letters are merged into the Arabic face, so that the choice of faces plays no part. They are not the file of the reporter.

On 28 December 2026 the four native files give their paragraphs and cells as written, with the language of each run. Poppler finds every
right-to-left word, also those of the vocalised paragraph, and veraPDF accepts PDF/UA-1. The files of 1.x do the same. Two things differ
([results](results/validators/bidi.ndjson)): the lengthening stroke of Amiri has one entry in the native character map and two in that of
1.x, and a paragraph with its own language has it on the paragraph in the native tree and on a span of each run in that of 1.x.

The same files were read with the engines of two common readers:

| Engine | Used by | Native against 1.x |
| --- | --- | --- |
| PDFKit of macOS 27.2.1 | Preview | The same text. In the Arabic book the number of the caption of the table comes on lines of its own |
| PDFium 161 | Chrome and Edge | The same text in the English book. In the Arabic book PDFium reads the English paragraph backwards from 1.x and in order from the native file |

Neither engine gives the vocalised Arabic words whole, from either writer.
These readers extract text. The [separate Acrobat run](desktop/README.md#adobe-acrobat-pro)
opened four native PDF files and checked syntax, PDF/X-4 and PDF/A-4.
It did not test Arabic speech. The readers of #2417 had files of 1.x.

On 31 December 2026 [Orca with Evince](desktop/README.md#orca-with-evince-on-linux)
announced parts of the English in reverse order and split vocalised
Arabic on both sets of files. The [speech samples](results/validators/desktop/orca.json)
include both faces and locales, with separate results for two accessible
proofs and the roles their viewer exposed. See [#2832](https://github.com/drnachio/postext/issues/2832).

### JATS, BITS, PEF and Word

`postext-native jats` on `packages/postext/src/jats/__fixtures__/article.md` in the tag sets publishing, archiving and authoring, and `bits` on the fixture book, are valid with `xmllint --noout --nonet --dtdvalid` against the JATS 1.4 (MathML 3) and BITS 2.2 DTDs that the CI job uses. The four files equal those of the 1.x command byte for byte.

[Microsoft Word for Windows](desktop/README.md#microsoft-word-for-windows)
opened, saved and reopened five native documents. The story text and
counts persisted. A separate copy returned a tracked replacement and a
comment. Applying it with the native command changed only the intended
word. A second application left the source byte-identical.

The Word file of `history-essay-chicago-notes` (en) was saved again by LibreOffice headless (1,127,660 to 24,021 bytes) and read with `import-docx FILE BOOK --dry-run`: 0 applied, 0 in conflict, 0 rejected. After one word was changed in the saved file, the import gave exactly that edit, in the right paragraph.

In a separate offline check on 30 December (`1f0d60a990`), all 591
public books passed JATS Archiving 1.4 and BITS 2.2. Eight also passed
JATS Publishing 1.4. The other 583 failed its required `journal-meta`
element. No journal was invented for those books. To include all three
DTDs in the next check, set `DTDS` to the parent of the unpacked
MathML 3 DTD folders in the native command below. Any DTD failure makes
the command fail, even if a different tag set accepts the same book.

### PEF schema and page limits

On 30 December 2026 the native command on macOS arm64 (`1f0d60a990`,
offline) wrote all 591 public books. All 591 passed RELAX NG and both
size rules, including inherited dimensions and row gaps. The installed
WebAssembly package passed RELAX NG on all 67 recorded editions and
the direct PEF matched the PEF from their editable pages. The two
downloads from the Spanish process handbook in the Sandbox had the
same seven pages when the BRF was reconstructed from PEF. Both
reported two omitted middle dots. Structural validation does not
resolve [transcription review](https://github.com/drnachio/postext/issues/2773).

Use the externally supplied [PEF 2008-1 validation files](https://github.com/braillespecs/pef/tree/589cf1f1cb9e4a56f2fe4ccf85c6a86fb0ceb0a6/src/validation).
The schema stays outside the repository. Set `PEF` to the folder
holding `pef-2008-1.rng` (SHA-256
`42530b9834f5fc03968cf00ded306f6fa780b14732e9a135d8aca6b31072f6d0`).
The native check also implements the two rules of `pef-2008-1.sch`
in Python. Use an empty results directory and the native executable
for the host. For the package comparison, first
[record the Sandbox editions](sandbox/README.md).

```sh
export PEF=/path/to/validation
OFFLINE=1 JOBS=2 python3 rust/migration/native-schemas.py /tmp/check-pef postext-native
node rust/migration/package-check.mjs --all --braille-report
```

### What is checked of PDF/X

**veraPDF does not validate PDF/X.** The profiles offered are PDF/X-1a:2003 and PDF/X-4. `press-check.ts --books FOLDER postext-native`
writes the 591 books in both and reads them back: 591 of 591 pass in each ([counts](results/validators/press.json)). This is our own
reading of the rules, not a certificate. That run did not check that each file is of the standard asked for. The script does now, and 10
of 10 books pass in each. The 591 books have to be read again with it, and no outside PDF/X tool has read any.

- Checked by the preflight of the engine, on the pages and not on the file: resolution of pictures, RGB pictures and whether they are converted, CMYK pictures of another profile (X-1a), total ink, thin rules, small text in several inks, spot inks (names, alternates, conflicts, white, order), white that overprints, plates of the job, safe zone, trim, mixed page sizes, die-cuts.
- Checked by `press-check.ts`, on the file: header version, Info and XMP identification, Trapped, file identifier, no encryption, one GTS_PDFX output intent with a CMYK output profile of an allowed version, TrimBox, BleedBox and MediaBox inside each other, no ArtBox, fonts embedded, no RGB without a profile (X-1a: no RGB at all), no transparency in X-1a, a blending space for the pages of X-4, no annotation inside the bleed, no form or action, filters, no OPI, alternate pictures or outside files, no PostScript, no transfer curves, no layers in X-1a, the layer configuration of X-4, one alternate for each ink.
- Left to a press preflight tool: the colour of every operator in the nested contents, overprint and rendering intents as the RIP sees them, the font programs (glyphs, widths, CMaps) in these files, the ICC data beyond its header, the JPEG and JPEG 2000 streams, whether the profile and the named printing condition are the right ones for the press, and every rule not named above.

### The staged Cargo package (2026-12-26, #2449)

The package that `postext-package-sdk` stages from f877ce3f70 did not compile. `src/font_cache.rs`, `src/music.rs` and `src/music/text.rs` named the engine `postext_engine`, and the stager replaces that name only in `src/lib.rs`, where the engine becomes the module `engine`. The three files now use `crate::engine`.

```sh
(cd rust && cargo run --offline -p postext-package-sdk -- "$out/sdk")
cd "$out/sdk"
cargo check --offline --no-default-features --features cli \
  --config "patch.crates-io.postext-verovio.path=\"$root/packages/postext-verovio\""
```

Before the change it gives 3 errors E0432. After it, the staged source compiles with `--features cli`, without features and with `--all-features`. `cargo package` and `sdk-check.py` were not run again.

## Annotations, sequences of edits and damaged inputs

### Annotations (#2445)

`migration/annotations.mjs` asks 1.x for the pieces, marks and carets of 7
documents (text of marks.test.ts, a mark across two pages, two columns, chips,
Arabic, vertical Japanese, text of anchors.test.ts) and for the anchors that
208 edits carry (the cases of anchors.test.ts, Chinese, Arabic, astral
characters and 200 random rounds). `crates/engine/tests/annotation_ranges.rs`
compares them within 0.011 px: the pages, the interval of each index mark, the
ink of each range, and the ranges after each edit are equal. Two differences
are known. The stroke of a caret in vertical text begins at the other end. A
downstream caret at the first byte of an `:index[` mark that opens a wrapped
line stands at the end of the line above, and in 1.x at the mark. 1.x cannot
nest a chip in an index mark, and the Rust engine reads such a text in the
same way. The engine gives ranges, ink and the spans of each edit. It has no
counterpart of `resolveAnchor` or `layoutAnnotations`.

```sh
POSTEXT_NAMED_FONTS=DIR POSTEXT_LETTER_DIST=DIST POSTEXT_ENGINE=wasm node rust/migration/annotations.mjs rust/migration/annotations.json
cargo test -p postext-engine --test annotation_ranges
cargo test -p postext-session --test annotations
```

### Sequences of edits (#2446)

`crates/engine/tests/edit_sequences.rs` makes edits from a seed and compares
the pages, findings, destinations, sources and places with a clean
composition. One test makes 24 edits with 1 and with 5 workers on a text of
more than 24,000 units, with a text of that size written and removed again in
one round of eight, and also compares the damage. One makes 16 changes for
each number of workers, among captions, notes, alternative texts, table cells
and text edits, and saves and reopens the book after each change of a
resource. One makes 40 edits for each number of workers with cancelled, stale
and out-of-range edits among them. `POSTEXT_SEQUENCES=n` multiplies the edits
and `POSTEXT_SEED=n` changes the places.

### Replays of ADR 361 and 363 (#2446)

`migration/edit-replay.mjs` writes the rows from the public books with 1.x:
399 archives, without the Spanish editions, give 431 rows of single chapters
(24 edits asked of each) and 390 rows of books (12 of each). On the tree of 26
December 2026 the chapters give 9,019 edits with 5 unlike a clean composition,
and the books give 4,026 edits with 4 unlike it. The totals of the ADRs were
9,043 and 4,019; they depend on the blocks that the engine finds. The 9 edits
were one fault, all in the school atlas (English and Arabic): the retained
sheet of a composed page was set again without the labels of its pictures.
Since 27 December such a page takes the usual way, and both replays have no
difference. They have 14,840 edits now, because one in eight writes a space and
a letter at the end of a block, as a writer does. That space used to cost a
layout of the chapter: only two spaces can be a line break, so one is read with
its paragraph (0.3 ms at the median, `trailing_space.rs`). `a_text_beside_the_picture_keeps_its_labels` in
`figure_labels.rs` covers the fault.

```sh
node rust/migration/edit-replay.mjs rows chapters.jsonl
node rust/migration/edit-replay.mjs rows books.jsonl --books
cargo build --release --no-default-features --features csl -p postext-engine --example comic_dialogue
node rust/migration/edit-replay.mjs check chapters.jsonl target/release/examples/comic_dialogue --workers 4
```

A sample of 60 rows (`--sample 60`) has 1,299 edits and takes about 25 s. It
does not reach that fault, so the full run, of some ten minutes, is the check
to use.

### Damaged inputs (#2451)

`hostile_inputs.rs` (engine) and `hostile_commands.rs` (session) read copies
of valid files that a seed has changed, cut, repeated or truncated. ZIP
members are damaged inside a valid archive. A panic, an input of more than 60
s or a heap above the limit of its reader fails the test and leaves the input
in the temporary folder of the target. Each reader has 12 s. One run in debug
read 13,562 PVDT documents, 184 projects, 123 manuscripts, 400 Word files and
200 InDesign files. Most damaged PVDT documents are refused at once: 1,011 of
18,963 were decoded in another run. The other readers go deeper: 106 of 229
projects opened and were composed, 327 of 800 Word imports and 41 of 200
InDesign imports ended, and every manuscript was composed. Another run read 97
scripts of the session protocol. The slowest input of all the runs took 3.1 s,
a manuscript with the load average near 45. The largest heap of one input was
3.9 MiB. `POSTEXT_HOSTILE_SECONDS` sets the time of each reader and
`POSTEXT_HOSTILE_SEED` the first copy.

### CI

The job `engine` of `rust.yml` runs `cargo test --locked -p postext-engine
--all-features`, where the comparisons of the renderer are, and the damaged
files for 30 s a reader, first with the fixed seeds and then with those of the
run.

## Trees and closed documents on every host (#2450)

[session-diff.mjs](session-diff.mjs) now asks for `documentTree`, `pageTree`, `treeChanges` and `closeDocument`, with their failures: before a composition, a page that does not exist, an old revision and a closed document. It also takes the tree of 141 other books of the suite. A Rust program without a foreign interface (`examples/replay.rs`, flag `--rust`) answers the same requests.

All hosts were built from the sources of the commit that adds this section, on 27 December 2026. Node 24.22.1, Chrome 159, Python 3.14.3, Apple M4.

| Host | Sessions | Replies | Binary bytes | Replies that differ from the addon |
| --- | ---: | ---: | ---: | ---: |
| Rust | 1,726 | 15,837 | 5,300,040 | 0 |
| Python | 1,726 | 15,837 | 5,300,040 | 0 |
| WASM in Node | 1,726 | 15,837 | 5,300,040 | 0 |
| Chrome | 1,726 | 15,837 | 5,300,040 | 0 |
| Web Worker | 1,726 | 15,837 | 5,300,040 | 0 |

An earlier run had 19 different replies on WebAssembly, only in `statistics.measured` and `statistics.reusedParagraphs`. When several threads set a book and one of them has to walk it again to report a finding, the second walk counted those paragraphs as reused. It now counts as one worker does, and `workers.rs` compares the counters of one worker and of five. Three replies differed from 1.x, in the two spaces after a heading number in Amiri. They are equal since e0ca8e5314.

Two checks followed accepted changes of the engine: the path of a setting is written as in 1.x (`calloutStyles[1].extends`), and a joined tab is read from the outline of its box (ADR 353). The stored references of 1.x are not changed.

**JavaScript codec.** The same run decodes 143 books composed in it with `decodeCompactValue` (1,128 blocks, 896,685 bytes). For each book, the page of `pageTree` is the one of the tree, and what the JavaScript encoder writes decodes to the same value. A tree put together from `treeChanges` is equal to the new `documentTree`. `NativeLayout`, which keeps its pages, gives the document of a new `NativeLayout` after each of three edits, on the addon and on WASM.

```sh
node rust/scripts/session-wasm.mjs session.wasm --features idml-import --repeat
cd rust
cargo build --locked --release -p postext-session -p postext-native \
  --features postext-session/idml-import,postext-native/session-idml --lib --example replay
cd ..
node rust/migration/session-diff.mjs session.wasm session.node "$(which python3)" libpostext_session.dylib \
  --rust replay --browser --idml-import
```

`POSTEXT_LETTER_DIST` can name another build of `packages/postext`. For this run the programs had no link-time optimization. The 47 tests of the session pass.

### Press checks on the placed revision (#2448)

On 31 December 2026 the added `checked` case put a two-page chapter
after nine physical pages with printed numbers starting at 12. It
requested office, press and CMYK findings from revision 1. The native
Rust example, WASM in Node, Python 3.14.3, a browser window and a
module worker each matched the native Node 24.22.1 add-on across 1,727
sessions, 15,852 replies and 5,323,229 binary bytes. The browser test
ran `session-cases.mjs` in the window and in a new module worker with
the same compiled WebAssembly module and compared the responses with
the same `compare` function. The three-step commands above include
the new case. The WebAssembly variant had `idml-import` enabled.

The separate Python binding suite (39 tests) starts with an empty PATH
and rejects requests to start subprocesses. In particular it checks that
`placeInBook` updates the revision used by `page_tree` and `print_checks`.
Before the fix, the Python object still reported revision 0 after the
session had moved to revision 1.

### Named colours in SVG artwork (#2448)

Use a native CLI and an unpacked installation of the same revision. The
test needs PyMuPDF, Ghostscript with the TIFF separation device, and
Pillow. These readers are test tools only.

```sh
python3 -B rust/migration/sandbox/ink-drawing.py \
  --cli /path/to/postext-native --installed /path/to/postext
```

On 31 December 2026 both charts passed with the macOS ARM64 command
(offline, empty font cache) and the npm package. Before the fix two of
the eight swatches on the first chart were black on screen. Both named
plates were absent. The second chart checks CSS precedence and hollow
rectangles. A stroke on a shape that inherits an empty fill must leave
its centre bare.

The test reads the eight paths in each screen PDF and samples the actual
colours. It then separates each FOGRA39 PDF/X-4 at 144 dpi. The red
swatches print at 100% and 25% on one plate, including an alias with a
comma. The blue swatches print at 60% and 15% on another. An unmarked
copy of the same red and a blue assigned to process stay on CMYK. An
unused definition adds no plate. The command and WebAssembly agreed
exactly on all 16 samples on all six channels. The named plates were
within one level of the expected 8-bit tint. See also the stroke, restricted-plate, PNG and
source preservation cases in [pdf_art.rs](../crates/engine/tests/pdf_art.rs).

A separate run of the Windows x64 GNU and macOS ARM64 executables with
the same projects and available fonts gave four identical files by byte
comparison. This checks named solid vector paints. An image that must be
rasterised still carries its screen colours and a diagnostic. The
original drawing in the book is unchanged.

## Untidy manuscripts and MathML

```sh
cd rust
cargo test --locked -p postext-engine --all-features --test stray_spaces --test marks_side_by_side --test mathml --test note_calls
cd ..
node rust/migration/parse-host.mjs < CASES > "$out/1.x"
rust/target/release/examples/parse_probe < CASES > "$out/rust"
python3 rust/migration/parse-diff.py "$out/1.x" "$out/rust"
```

| Manuscripts | Cases | Read as 1.x reads them |
| --- | ---: | ---: |
| One odd space beside a mark ([stray-spaces.json](stray-spaces.json), #2787) | 414 | 412 |
| Damaged at random (`damaged-cases.py`, #2787) | 5,000 | 4,709 |
| MathML, stored ([cases.json](mathml/cases.json), #2788) | 260 | 260 |

None stops the book. Decisions 446, 449 and 450 have the kept differences. `mathml/cases.ts` writes the stored cases from 1.x.

## The findings of whole books and of small ones (#2680)

[findings/replay.mjs](findings/replay.mjs) asks 1.x for the findings of each public book, whole and by chapter, and [replay.py](findings/replay.py) compares them with those that `document_tree` writes. The small layouts come from the unit tests of 1.x, with [small.py](findings/small.py), and the random ones from [random](random) with seed 2680. On 28 December 2026:

| Set | Cases | Same findings | Different |
| --- | ---: | ---: | ---: |
| Cookbook, documentation and guide | 952 | 913 | 39 |
| Showcase | 617 | 597 | 20 |
| Small layouts | 1,223 | 1,179 | 44 |
| Random: formulas, parts and foot boxes | 120 | 120 | 0 |
| Random: exercises | 40 | 36 | 4 |
| Random: long tables | 40 | 39 | 1 |
| Random: content of frames | 40 | 39 | 1 |

The first set had 1,032 cases. 80 of them hold only a design, with no text to compose, and are no longer counted. The set of 973 small layouts was made again, larger, because its first list was not kept.

Before the changes of this round 1,168 of the small layouts, 230 of the random documents and the same 913 and 597 books had the same findings. No case was lost. The findings also have the same order in all the 234 random documents.

Every case that differs was read. Some have more than one cause.

| Finding | Cases | Cause | Right |
| --- | --- | --- | --- |
| `unknownResourceId` | technical book with cross-references | The range of `@id` without brackets goes on to the next reference or the end of the paragraph in 1.x | Native |
| `gfmConverted` | Markdown from other tools, ten languages | 1.x gives the page of the block after the table, and the table is on the next one | Native |
| `glyphFallback`, `glyphFallbackAt` | Guide in Arabic and Japanese, three Japanese comics | 1.x does not read chips and comics | Native |
| `arabicMarksExceedLeading` | Guide in Arabic, 20 of the showcase, small 102 and 774 | Two faults of 1.x: it compares each word at its mirrored place with ink that it does not mirror, and it paints the words with their stops at the left, so it compares other letters. With both corrected, every report of 1.x has one here. Six reports more are left here, near the limit: outlines against pixels | Native |
| `glyphFallback`, `glyphFallbackAt`, also the style of the face | Small 251, 303, 360, 384, 482, 483, 489, 490, 888 and 1145 | 1.x does not check chips, list marks and the marks of long tables. In 1145 it slants the mark in Arabic of a frame that goes on, and Arabic has no slanted letters | Native |
| `emptyCaption` | Small 103 and 147 | The native engine points at the line that places the figure | Both |
| Page of a finding | Small 496 and 691 | 1.x gives no page | Native |
| Wording of a syntax error | Small 17 | Each engine has its own YAML reader | Both |
| Words that are too wide | Small 95, 96, 97 and 341 | 1.x tells of a page-wide title twice: for its design, and for the lines of the heading that it does not print | Native |
| `numberOverflow` | Small 178 and 179 | 1.x misses it in a narrow column | Native |
| Place where a word is divided | Small 255 and 282 | 1.x adds the hyphen without its kerning | Native |
| `imageScale` of a frame | Small 809 and 817, random content of frames 17 | 1.x gives a scale to a picture that it prints at full size | Native |
| Findings of a side box | Small 956 | 1.x loses the box. The native engine prints it on an added page | Native |
| Findings of a running head | Small 970 | 1.x prints the text over a title that is deeper than the page | Native |
| `frameCovered` | Small 1045, 1067, 1097 and 1161 | 1.x measures the natural width of the line or its last space | Native |
| `calloutOverflow` | Small 1172, 1173 and 1211 | After many figures that wait, 1.x prints a box past the foot, or prints it one page later | Native |
| No list | Small 49 | The resource has no type. The native engine refuses the project, and 1.x reads it | Both |
| Changes that a frame needs | Small 1144 and 1163 | 1.x does not let a linked frame of automatic height grow, and leaves out the maximum height on a page that a story goes on to | Native |
| Room in whole millimetres | Small 1023, 1193 and 1195 | The room is a whole number, and the last bit of the sum decides if it is rounded down | Neither |
| `raggedLine` of an exercise | Random exercises 3, 11, 38 and 39 | The range starts at the fence in 1.x and at the text in the native engine | Native |
| `resourceMoved` | Random long tables 31 | 1.x does not tell of a table that it tried to divide and then moved whole | Native |
| `{breaks="…"}` | Small 145 | The native engine did not read this attribute. It does since [decision 472](DECISIONS.md#472-a-paragraph-keeps-the-lines-that-it-gives) | Corrected |
| Size of a photo in a frame | Small 1125 | The native engine reduces the photo to 0.875 where 0.95 fits | 1.x |

126 documents near the corrected rules, 36 kinds of titles and three pairs of an exercise were set with both engines, and 110, 34 and 2 have the same findings. Of the others, two differ in form: a hard break in a cut title, and a formula where only text can be. In a title in capitals, 1.x leaves the words of a reference in small letters. It loses the space in `:ref{text="the plan"}`. It leaves out the maximum height of a frame that goes on. It takes a figure that a long box holds out of the box.

After four edits each, 2,520 random documents with two seeds, the small layouts, the Cookbook, the documentation and the guide have the pages and findings of a new composition. `random/run.py --edits` compares both now; before, it only compared the tree with itself.

The numbers of the small layouts are their places in the list of `small.py`. The last two rows are open faults. The faults corrected in this round are in decision 468. `samples.json` and `layouts.json` are stored and tested, and cover 138 of the 140 kinds with `books.json`.

## A picture used twice in Markdown (#2819)

Use the reproduction in [#2819](https://github.com/drnachio/postext/issues/2819)
and the [session cases](session-scholarly.mjs). Both paths in Markdown
refer to the same chart. Each use has its own description. The 1.149.1
CLI lost both figures. Earlier native commands repeated the catalogue
description, and the installed host never received a request for the
source file.

On 31 December 2026 the article and book asked for one file each.
The XML retained two figure ids, two companion paths and the two
descriptions in order. Withholding the requested file still yielded
a missing-file finding. The tests cover the in-memory callback with
an opaque file handle and direct project files.

The production Sandbox showed each illustration with its own alt text
in both reading views. Its Books panel produced JATS Archiving 1.4
and BITS 2.2 archives. The XML (1,080 and 1,195 bytes) and both
850-byte SVG companions in each archive matched the macOS and Windows
CLI outputs byte for byte. Both documents passed local DTD validation
with `xmllint --nonet`. The sample lacks the journal metadata for the
Publishing profile. That warning remains visible in the preview.

The two new session cases ran with the existing corpus on Rust, Node,
Python, WASM, a browser window and its worker. All 1,729 sessions agreed
on 15,870 replies and 5,323,497 bytes of binary data. The five-book
comparison kept all 90 previous writer outputs byte-identical.

## Printed symbols in six public editions (#2818)

The 1.149.1 CLI reported 57 missing glyphs across the Arabic credits of
*Alf layla*, the English and Spanish *Bioquímica* chapter and the
English credits of *Hongloumeng*. A clean web recording also found the
four double bars in the Spanish physics book and three arrows in the
Russian guide. Reading the glyph indices from the six printed PDFs
gave 64 occurrences of glyph zero across 4,088 pages.

The Arabic credits and the guide now carry original arrows. The reaction
signs in the biochemistry chapter share a small font with four letters
from the bundled italic Open Sans. Its OFL text is in the font. The other
two editions select a second face already in each book. No chapter text
changed. The four generated WOFF2 files reproduce byte for byte with
fontTools 4.63.0 and Brotli. Both guide archives changed only in the
regular Guide Levels face, which grew from 484 to 560 bytes.

Run the recording in a fresh directory, with a staged npm installation
in `$installed`. Keep earlier recordings for comparison.

```sh
export POSTEXT_SANDBOX_WORK="$(mktemp -d)"
node rust/migration/sandbox/run.mjs --only-record --jobs 2
node --max-old-space-size=8000 rust/migration/sandbox/print.mjs \
  --installed "$installed" --live --strict --save "$POSTEXT_SANDBOX_WORK/pdf"
for profile in office press cmyk
do
  node --max-old-space-size=8000 rust/migration/sandbox/print.mjs \
    --installed "$installed" --checks "$profile" --strict
done
```

All six PDFs kept their page counts and had zero missing glyphs. The
glyph traces changed on 14 pages, including pages 46 and 68 of the
Russian guide where the arrow already had a fallback. The production
Sandbox loaded Postext Reactions and downloaded the same 2,886,016-byte
PDF as the installed package for the Spanish chapter. The 1.149.1 CLI
also printed the updated sources without missing glyphs.

Across all 67 editions and 10,380 pages, the chapter and whole-book
page counts agreed. All three profiles reported zero missing images and
zero missing glyphs. Comparing the complete sets of print findings with
the page-by-page checks found no differences (14,655 office, 15,580
press and 16,513 CMYK findings). Other editorial warnings remain visible.
An earlier recording with an absent sign now fails `--strict`.

## Checking the same session calls on a second machine (#2451)

The Linux ARM64 run on 31 December 2026 used a Debian 13 guest on a
Mac, with two virtual CPUs, 3 GiB of RAM, no mounted host directory
and no Node installation. The macOS reference was the 2.0.0 Node
binding with IDML import. The same 1,729 sessions made 15,870 requests.
Both the Rust example and the Python binding on Linux gave the same
replies as on the Mac, including all 5,323,950 bytes of binary replies.
The comparator omits the build name, reports statistical differences
as failures, and compares binary values byte for byte. It checks the
input files as well. A partial response, surplus data or an unexpected
status fails the test.

The Python package also passed 74 tests under Python 3.13.5 with
pytest 8.3.5. Run them with the fixtures in the checkout. The first
attempt with the Python package alone missed the test data, including
the open bundle, two font families, the reading project, an IDML file
and the stored VDT. The 42,278,000-byte ARM64 CLI regenerated all nine
[desktop inputs](desktop/README.md) with the recorded digests. This
tests a glibc build targeting 2.28. The musl build needs its own run.

The second replay on 31 December used Windows x86-64, Python 3.14.11
and pytest 9.2.0. Both clients matched the same 15,870 replies, including
all 5,323,950 bytes of binary data. Python passed all 74 tests. The
48,995,840-byte 2.0.0 command ran with an empty executable search path.
It reproduced the five DOCX and four PDF files byte for byte. The checks
allow the CLI to resolve missing fonts. The command and session DLL in
this run target `x86_64-pc-windows-gnu`. Test the Windows MSVC release
build separately.

The replay on the host also ran in a browser window and a Web Worker.
Both matched the same requests. These comparisons concern the native
implementations. The [1.x review](REVIEW.md) is a separate check.

On the first machine, use the same builds as for the local session test.
Give `--write-requests` a new directory. It will refuse to overwrite one.

```sh
node --test rust/migration/session-rust.test.mjs
node rust/migration/session-diff.mjs session.wasm session.node "$(command -v python3)" \
  libpostext_session.dylib --idml-import --rust replay --write-requests arm64
```

Transfer `cases.json` and `requests.bin` to an `arm64` directory in
another copy of this revision. Build for the second host there or
cross-compile and copy the library, executable and example. On Linux
the replay and the Python binding can run with an empty executable
search path. The Python replay uses the local SDK and the standard library.

```sh
cargo build --manifest-path rust/Cargo.toml --release --locked \
  -p postext-session --features idml-import --lib --example replay
cargo build --manifest-path packages/postext-rust/Cargo.toml --release --locked \
  --features cli --bin postext-native
export POSTEXT_SESSION_LIBRARY="$PWD/rust/target/release/libpostext_session.so"
export POSTEXT_BIN="$PWD/packages/postext-rust/target/release/postext-native"
export PYTHONPATH="$PWD/packages/postext-python/src"
python=$(command -v python3)
PATH='' rust/target/release/examples/replay <arm64/requests.bin >arm64/rust.out
PATH='' "$python" rust/migration/session-ffi.py "$POSTEXT_SESSION_LIBRARY" \
  <arm64/cases.json >arm64/python.json
PATH='' "$python" rust/migration/desktop/replay.py "$POSTEXT_BIN" checks
"$python" -m pytest -q packages/postext-python/tests
```

For Windows, copy the same two input files into a fresh `win64` directory.
Give the example and library their actual paths. The helper opens both
streams in binary mode, runs the two clients with an empty executable
search path and refuses to replace replies from another run. This also
avoids PowerShell converting a binary pipe to text.

```powershell
py -3 -B -X utf8 rust/migration/session-transfer.py win64 .\replay.exe .\postext_session.dll
$env:POSTEXT_BIN = (Resolve-Path .\postext-native.exe).Path
$env:POSTEXT_SESSION_LIBRARY = (Resolve-Path .\postext_session.dll).Path
$env:PYTHONPATH = (Resolve-Path .\packages\postext-python\src).Path
py -3 -B -X utf8 rust/migration/desktop/replay.py $env:POSTEXT_BIN checks
py -3 -B -X utf8 -m pytest -q packages/postext-python/tests
```

Return all four files from each directory together. The original host repeats
its own checks and compares both sets of results. Extra
`--check-replay` directories add other machines to the comparison.

```sh
node rust/migration/session-diff.mjs session.wasm session.node "$(command -v python3)" \
  libpostext_session.dylib --idml-import --rust replay --check-replay arm64 --check-replay win64
```

## Display equations in a column or frame (#2781)

The default two-column PDF of `$$\begin{multline}a\\b\\c\end{multline}$$`
placed the first paths of the rows at 50.8, 361.1 and 671.3 pt from
the left on a 481.9 pt page. The column clips the two later rows.
With decision 557, all three appear in the first column at 50.8, 135.0
and 219.1 pt. Render the page as well as reading its vector paths.
Clipped letters can still appear in the list of paths.

The native `math_geometry` example ran on all 1,142 stored formulas,
the six `math-rows.ndjson` inputs and eleven controls at each of the
three sizes in `math-geometry-cases.py`. Of 3,477 pairs of results,
30 changed. At each size these are the stored `multline` and nine
full-width controls including `flalign`, `xalignat` and `xxalignat`.
Only the path coordinates, view box and width changed. The ordinary
`alignat` and a row wider than either measure keep their geometry.

In the web session, the eleven controls were composed and edited in
one and two columns, inside a callout, and in 206 and 260 px frames.
All 55 edits matched opening the changed project afresh. Undo restored
each original tree. At 33⅓ px per em the tagged `flalign` control
needs 229.236 px. It keeps all 15 paths in the narrower frame and fills
the wider frame. A Markdown pipe cell containing literal `$$` is not
a display block and is outside this count.

```sh
cd rust
cargo test --locked -p postext-engine --all-features --test math_geometry \
  --test math_reference --test equations --test math --test mathml --test math_proofs
printf '%s\n' '$$\begin{multline}a\\b\\c\end{multline}$$' > "$work/rows.md"
"$cli" pdf "$work/rows.md" -o "$work/rows.pdf"
pdftoppm -r 105 -W 710 -H 252 -singlefile -png "$work/rows.pdf" "$work/rows"
```
