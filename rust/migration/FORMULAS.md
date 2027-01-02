# Standalone formulas in the 2.0 package

## Public calls

A client can ask for a drawing, accessible markup or editable Office Math
before opening a document. The [session command](../crates/session/README.md#standalone-formulas)
uses the Rust parser, TeX drawing tables and Word writer used by books.
Quotation marks, a label or a failed edit in one request do not change the
interpretation of another. The host can keep the conversion on its own
thread. Here is a complete Node example for the installed package.

```js
import { initMathEngine, renderMath, mathMLOf } from 'postext'
import { initTexToOmml, texToOmml } from 'postext/word'

await Promise.all([initMathEngine(), initTexToOmml()])
const tex = String.raw`x + \text{ecuación}`
const picture = renderMath(tex, false, 16, { color: '#8422aa' })
const accessible = mathMLOf(tex, false)
const office = texToOmml(tex, false, { size: 22 })
console.log(picture.svg, accessible.mathml, office)
```

Before initialization, `renderMath` gives a placeholder and the conversion
calls return `null`. The first call to `initMathEngine` loads the same
module as layout. Concurrent starts share it, and callers can retry a
failed fetch. `onMathReady` can be removed before the load finishes.
Neither a drawing nor an Office Math query needs the deferred publication
module. An explicit `setTexToOmmlConverter` still lets a host supply its
own conversion tree until it resets the converter. The package keeps the
adapter for such trees. Only the checkout builds the JavaScript TeX engine.

Check `error` on a failed drawing and `unknownMacros` and `unsupported`
on MathML. Blank input while typing has no ink. Malformed input can
produce a visible `merror`. Publication has stricter requirements. An
equation that cannot be represented in Office Math returns `null`. Leave
its source available or supply a drawing. A display number is not part
of the Office Math expression.

### Drawing a positioned character

With Cargo, visit the `MathPart` values of a `MathLayout` in order. With
the JavaScript interface, `drawing.svg` is self-contained. When painting
from `paths`, interleave the `fallbackText` records as described in the
[session contract](../crates/session/README.md#standalone-formulas).
An empty path array does not imply an empty formula. The drawing can
consist entirely of text. SVG and Canvas use the host's available serif
face for these characters. Two machines without the same fallback face
can paint a letter differently even when the origins and sizes agree.

The [browser test](formula-browser.mjs) uses a single `ó` without an
outline in an inline and a display equation. It reads pixels from the
standalone SVG and the actual page in both bitmap and direct drawing
modes. It accounts for antialiasing by testing the foreground blended
with white at 20% coverage or more, with a tolerance of three levels per
channel. A grey placeholder and a blank canvas both fail. Zoom goes from
3 to 1 to 1.5 and back to 3. The last measurement must match the first.
Before #2854 the text was recorded in the page but all four drawings
were blank. Both the T3 browser and the automated Chrome test painted
the corrected letters with one layout module and no extra writer fetch.

## Comparison with 1.149.1

The published npm package and a source checkout with the 1.x corrections
are separate controls. Run each in a fresh process. Preserve the order
of calls within a run to expose dependencies on earlier labels. The
[checker](review_formulas.py) compares TeX and settings, MathML and
metadata, three forms of Office Math, every drawing metric, path and
positioned letter. It parses the SVG independently and compares its paint
order, transforms and explicit fills to the drawing. It also checks MathML
source annotations and the structure of editable equations.

| Cases | Queries | Paths | Interleaved letters | Editable Office Math | No Office Math |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Books, structures, operators](results/validators/public-formulas-corpus.json) | 1,525 | 20,607 | 24 | 1,470 | 55 |
| [Books at small and print sizes](results/validators/public-formulas-scales.json) | 2,080 | 35,820 | 24 | 1,988 | 92 |

The first input has 1,040 distinct TeX and display pairs from 3,479
chapter records, 429 structures and 56 operators. All **3,605** queries
agree with the corrected reference with the same fills and path commands, coordinates within 1e-6 and
numeric metrics within 1e-8. XML syntax was checked
separately because an outline can replace a local SVG glyph reference.
All **3,458** editable cases agree with and without explicit font and size.
The other 147 are the same refusals as the control.

The differences from the registry build were reviewed separately.

- 3,479 calls agree on the compared fields. The SVG serialization itself
  differs. In 3,455 published SVGs, an `xlink` prefix is unbound when
  read as standalone XML. Flat SVG paths need no local reference (#2466).
- 99 calls encounter a duplicate label carried between conversions in
  1.149.1. Repeat those calls with a fresh process for the drawing and
  independent converters for the markup and Word queries. All agree
  with the corrected reference. Keep the failed calls in the report.
- 27 additional calls recover positioned characters in `fallbackText`
  that the published API omitted. The placement data and corresponding
  SVG text agree in both sizes and in the main corpus.

The SVG namespace count overlaps the other categories. The 3,479 comparable
results, 99 label failures and 27 missing placement fields account for all
3,605 calls. The [paragraph replay](PARAGRAPHS.md) and [full-book
review](REVIEW.md) exercise layout separately.

## Installed conversion time

On 1 January 2027 the [benchmark](public-formula-bench.mjs) ran each
package in a fresh Node 24.22.1 process on an Apple M4 with 32 GiB of
RAM, Darwin 27.3.0 arm64. The [21 runs](results/validators/public-formulas-bench.json)
cover all six orderings and repeat the first. The candidate is the npm
archive at `1f5f5ab3eb` with the Rust changes in `8ee0d01817`. No
manuscript, SVG or XML output is written in these runs.

Each cell gives the median of seven p50 / p95 / p99 observations, in
microseconds. The 1,525 queries run in corpus order after initialization.
Each asks for MathML, Office Math at size 22 and a drawing, then requests
the same drawing again. The last call must reuse the cached object.

| Public call | npm 1.149.1 | Corrected 1.x checkout | Rust via WASM |
| --- | ---: | ---: | ---: |
| MathML | 153.87 / 1,074.37 / 2,816.42 | 153.25 / 1,030.42 / 2,635.96 | 15.50 / 79.29 / 194.96 |
| Office Math | 140.37 / 984.54 / 2,681.38 | 139.17 / 941.54 / 2,618.33 | 14.12 / 71.67 / 162.04 |
| Drawing | 324.38 / 2,267.71 / 4,656.92 | 325.79 / 2,402.42 / 4,977.83 | 93.42 / 685.96 / 1,566.88 |
| Immediate reuse | 0.63 / 1.63 / 3.25 | 0.67 / 1.67 / 2.92 | 0.54 / 1.17 / 2.75 |

Median time from importing both entries to both converters being ready
was 147.87, 151.17 and 91.32 ms respectively. Median peak process RSS
was 624.61, 642.44 and 238.23 MiB. This measures a local install with
files already on disk. A browser also pays for network transfer.

## Cache and memory

A changed ink can reuse the same outlines. An inline fraction keeps its
width when the column changes. TeX can also open a numbered environment
inside an inline request. Rust uses the column width to place its label
before fitting the equation into the line box. Keep the last measure
for an inline request and share the drawing when its SVG is identical.
The [width tests](../../packages/postext/src/__tests__/math/mathSize.test.ts)
alternate two columns and then remove the constraint. A numbered
display keeps a separate result for each width. `clearMathCache` drops drawings
and `clearMathMLCache` drops markup. A cache holds at most 4,096 results.
The sum of key and SVG lengths is limited to 8,388,608 UTF-16 code units.
The corresponding MathML limit is 2,097,152. These limits apply to the
primary strings. The array of paths, objects and other fields also take
space. An oversized result is returned to its caller without being cached.
Canvas separately limits retained RGBA bitmaps to 32 MiB for all zoom
levels combined and draws larger formulas directly.

On the M4 with Node 24.22.1, the [memory probe](public-formula-memory.mjs)
called `mathMLOf` and `renderMath` on the 1,525 queries followed by both
sets of sizes in the same process. It dropped caller references and
requested garbage collection twice before and after clearing the two
caches. Three pairs of new processes used the same WASM module and the
same inputs. The only difference was the cache policy in the binding.
The measured reduction in JS heap after clearing the caches was
**106.25 MiB** with the count limit alone and **18.40 MiB** with both
limits (82.7% less). Peak process RSS had medians of 362.05 and 299.55
MiB. The heap measurement is specific to V8 and excludes WASM linear
memory. The two sets of full result captures were byte-identical.

On 2 January 2027 the installed 2.0.0 binding repeated the 3,605 requests
on the same machine. The medians over three new processes were 18.41 MiB
of retained JS heap and 297.89 MiB peak RSS. The comparison covered
56,427 paths. The separate width checks include inline requests for a
numbered environment that still needs the full supplied column width.

## Repeat from the repository root

Use an empty scratch directory, Node 24, Python 3 and the locked checkout.
Build and unpack the [native package](STATUS.md) in one directory and run
`pnpm --filter postext run build:reference` in a separate source copy.
Set `CANDIDATE` and `CHECKOUT` to their respective package directories
containing `dist/index.js` and `dist/word/index.js`. Keep the checkout
build out of the installation. For the input pass, use the public
1.149.1 package with the same relative module lookup as the CLI.

```sh
set -eu
out=$(mktemp -d)
mkdir -p "$out/rust/migration" "$out/packages/postext-cli"
cp rust/migration/project-host.mjs rust/migration/parse-host.mjs "$out/rust/migration/"
npm install --prefix "$out/packages/postext-cli" --ignore-scripts --no-audit --no-fund postext@1.149.1
published="$out/packages/postext-cli/node_modules/postext"
export POSTEXT_ENGINE=wasm POSTEXT_THREADS=1
python3 -B rust/migration/project-cases.py > "$out/projects"
node "$out/rust/migration/project-host.mjs" < "$out/projects" > "$out/opened"
node "$out/rust/migration/parse-host.mjs" < "$out/opened" > "$out/parsed"
python3 -B rust/migration/math-cases.py < "$out/parsed" > "$out/books"
cp "$out/books" "$out/corpus"
node rust/migration/math-structures.mjs >> "$out/corpus"
node rust/migration/math-operators.mjs >> "$out/corpus"
for size in small print
do
  python3 -B rust/migration/math-geometry-cases.py "$size" < "$out/books"
done > "$out/scales"
for set in corpus scales
do
  input="$out/$set"
  node rust/migration/public-formulas.mjs "$published" "$input" "$input.registry"
  node rust/migration/public-formulas.mjs "$CHECKOUT" "$input" "$input.checkout"
  node rust/migration/public-formulas.mjs "$CANDIDATE" "$input" "$input.candidate"
  node rust/migration/public-formula-labels.mjs "$published" "$input" "$input.fresh"
  python3 -B rust/migration/review_formulas.py "$input.registry" "$input.checkout" \
    "$input.candidate" "$input.fresh" \
    --against "rust/migration/results/validators/public-formulas-$set.json"
done
node rust/migration/formula-browser.mjs "$CANDIDATE"
node rust/migration/public-formula-bench.mjs "$published" "$CHECKOUT" "$CANDIDATE" "$out/corpus"
node --expose-gc rust/migration/public-formula-memory.mjs "$CANDIDATE" "$out/corpus" "$out/scales"
```
