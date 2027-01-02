# Standalone paragraphs in the installed packages

The public calls in [#2847](https://github.com/drnachio/postext/issues/2847)
measure text before it has a frame or a page. A correct book does not
guarantee a correct result here. On 1 January 2027 the published
`postext@1.149.1` and the installed 2.0.0 web package returned the
same text, boxes and complete results in all **1,704** original
[controls](measure-paragraphs.mjs) (192, 768, 360 and 384). A larger
replay found additional differences. This page records both results.

## What changed

The earlier 2.0 candidate dropped the delimiters of the note in
`寶玉〔甲戌側批〕道` and the identity of a referenced figure. Rust now
measures the objects and preserves the relationship between the
source, the displayed characters and their annotations. The public
[package tests](../../packages/postext/scripts/packaged-paragraphs.test.ts)
exercise the installed entry points. The [session tests](../crates/session/tests/protocol/paragraphs.rs)
also exercise inputs without JavaScript.

A separate cache problem occurred on both 1.x and the initial 2.0
candidate. An identical formula at the same size could come back
with an earlier SVG. A page number was missing from some reference
keys and a suffix on a resource id could collide with an anchor.
[Decision 588](DECISIONS.md#588-measure-a-standalone-paragraph-with-the-books-type-and-objects-2847-2848)
covers the fix. In [#2848](https://github.com/drnachio/postext/issues/2848),
the tests alternate the two values and restore the first. They also
hold on to an earlier answer while reusing the cache.

## Review against the registry

The capture retained 49,401 rows in 61 files. Of these, 38 in
`hyphenation-passageLanguage` pass private callback placeholders
without CSS sizes. They remain in the checkout tests. After mapping
test names to real faces and deduplicating arguments and source state,
45,792 cases reached the two packages. Of these, 100 came from a
build with script inheritance off. Both public standalone APIs use
their ordinary setting for those cases. Dropping this private switch
leaves 45,766 distinct public inputs. Counts below are by source case.

On 280,643 candidate lines, 43,964 cases matched completely. The
remaining 1,828 include 62 with different line text at a boundary.
The [record](results/validators/public-paragraphs.json) pins inputs,
fonts, both answers to the differing cases, additional controls and
counts by suite. Each run also writes the full unmodified differences
locally. Classification keeps the original result, even when a second
call explains it. The [2 January supplement](results/validators/paragraph-runs.json)
keeps that file intact and pins the corrected addresses and Korean
widths separately. The replay verifies both digests. Account for the
one extra segmentation of a Korean word below and restore the 16
former terminal item numbers to recover the earlier comparison.

| First distinguishing control | Cases | Changed cuts | Finding |
| --- | ---: | ---: | --- |
| Edge soft hyphen | 1,211 | 52 | Removing the silent edge mark in a separate control accounts for each difference. |
| Overflow flags alone | 185 | 0 | Both added flags identify a protected amount exceeding the measure. |
| Explicit language | 183 | 4 | The alternate 1.x shaping path agrees with the unchanged 2.0 result. |
| Explicit language and overflow | 152 | 5 | The same check leaves just the two missing flags. |
| Segment differences | 63 | 0 | The text and line boxes agree. Check the positions inside the line below. |
| Advance or justification | 31 | 0 | Direct font measurement or an upright cell explains the width. |
| Vertical tail | 1 | 1 | The last two digits form one upright cell. |
| End item of a single line | 2 | 0 | Reusing the 1.x trace preserves all 90 tested placements, including the 16 corrected inputs. |

The replay fails if the visible text changes after joining the lines
and removing ordinary spaces and generated terminal hyphens. This
check alone cannot identify a whitespace error. The full diff and
specific tests for authored spaces, hard breaks, inline tabs, vertical
composition and cache hits cover those fields.

### How each decision was checked

- [#2849](https://github.com/drnachio/postext/issues/2849). In EB
  Garamond at 16 px, adding a leading U+00AD to `Alice` at 1 px
  tracking changed 36.264 px to 37.264 px in 1.x. A leading mark
  following an opening quote also interfered with kerning at zero
  tracking. Remove the edge mark only in a second call and keep the
  author's dictionary restriction (#700). Without that restriction,
  759 of the controls would change. Interior authored breaks remain.
- [#2850](https://github.com/drnachio/postext/issues/2850). With
  TestCells at 16 px, `甲¥5,999。乙` keeps four lines at 30 px.
  The number occupies 48 px. Only its line needs `wordOverflow` and
  `numberOverflow`. The two flags disappear at 48 px and above.
- For the 335 language controls, supplying `en-US` on both sides
  selects a second shaping path in 1.x (#770). Require the candidate
  to stay unchanged. Compare the alternate answer in full or validate
  each additional overflow flag against the amount and its box.
- [#2851](https://github.com/drnachio/postext/issues/2851). In Noto
  Serif JP at 16 px, justify `中文`, 32,000 consecutive x characters
  and `中文` in 160 px. In 1.x the last x is charged 137.536 px
  instead of 9.024 px. Rust sets 1,884 lines, ending the run with
  six x characters at 54.464 px. HarfBuzz and a new measurement of
  the fragment on its own and between two ideographs agree. The
  same check runs at 40 and 2,000 characters. Five URLs with 4 to
  800 components preserve every character and fit the measure.
- [#2852](https://github.com/drnachio/postext/issues/2852). Shape
  `كتاب` in Noto Naskh Arabic at weights 400 and 700. Assign the
  final beh to bold after shaping each whole word. The advance is
  29.344 px, including between Latin words. 1.x reported the regular
  28.800 px. For `كَتب` with the first cluster bold, the result is
  25.920 px versus 25.472 px. Keep the fatha with its base.
- [HarfBuzz checks](paragraph-evidence.mjs) verify 31 changed
  advances in 29 cases, including `120㎡` and `©2026` with their
  returned Latin script context. Three vertical cases check the
  one-em digit cell separately. At 80 px in the mainland setting,
  `99）《“。」】》` fits, leaving `（` for the next line. The other
  two settings add half an em of spacing to the cell.
- For the 62 segment and two trace cases compare the concatenated
  text, total width, attributes per character and pen positions at
  every common boundary. Ten justified lines have a changed internal
  position. Eight follow from the shaped fragment and the distributed
  space and two from upright digits. Three inserted Latin letters
  carry bidi level 2 and four middle dots carry their Latin script.
  The remaining changes split or join runs in the same line.
- Reuse the old single-line trace at the original width and at
  +3, −3, −5 and −16 px. All 90 results keep the old line text.
  The one-line shortcut now counts the same penalties as the full
  solver, moving 16 inputs from the trace group to the segment group.
  Of the 90 previous replays, 80 also retain their 1.x addresses.
  In the other ten (plain and rich `In 1998 … page 7. They left.`)
  1.x counts the `7` and the full stop as two items. Rust measures
  the indivisible word as one and separates the runs when painting.
  The last item is 22 instead of 23. Replaying all 90 with Rust's
  own addresses retains them and gives the same layout as reusing
  the corresponding 1.x trace. Store source offsets for durable
  positions. See decision 606.
- The initial four-face projection includes unsupported Hangul and
  Hebrew. Replay the 16 calls again with Noto Serif KR and Libertinus
  Serif. All line texts and breaks match. One Korean input groups
  characters differently. Six others have four changed widths.
  Another word, `그래――그리고`, now has three segments. HarfBuzz
  with Noto Serif KR at 20 px gives advances of 38.64, 40 and 57.96
  px. The pair shapes to one glyph. The total is still 136.6 px.
  The missing-glyph control stays at 130 px. Both answers are
  checked field by field against the previous undivided segment.
  With Noto Serif KR at 16 px and no tracking, `“안녕하세요”` now
  takes 92.160 px, `김철수·` and `정말로.` each 51.664 px, and
  `걸었다—` 63.824 px. Call HarfBuzz with `en` to reproduce the 1.x
  advances and `ko` for Rust. Apply the requested tracking to each
  run. Substituting these advances and the corresponding line
  widths into the 1.x result must explain every changed field.
  All six keep the earlier breaks at each of the five widths.

See [decision 589](DECISIONS.md#589-give-each-visible-fragment-its-own-advance-28492852).
The comparison is limited to the captured inputs. It does not claim
that private callbacks or all possible fonts have been checked.

### Paired punctuation and saved breaks

The [installed comparison](paragraph-pairs.mjs) uses the same Korean
paragraph and TestCells face as the [session test](session-paragraphs.mjs).
The two lines and the saved item numbers `[27, 30]` must survive a cold
measurement and a replay in each package. A break inside `……` or `⋯⋯`
would shift both numbers even when the visible lines were unchanged.

Vary the middle of `부산까지……오늘` across five marks, one to five copies
and 25 measures from 24 to 72 px. All 625 preserve the source text and
fit the requested width. Of these, 552 have the same lines as 1.149.1.
The other 73 have two specific causes.

- In 60 emergency breaks around an en dash (U+2013), 1.x moves the
  last Korean syllable `지` to the next line. Rust keeps all four
  syllables together when they fit. This dash is never paired.
- In 13 runs of three or five horizontal bars (U+2015), the final
  unpaired mark stays with the following text. For example, at 56 px,
  1.x sets `부산까지―――` then `오늘`. Rust sets `부산까지` then `―――오늘`.
  The test checks the affected widths and exact cuts for both runs.

## Repeat from the repository root

Use the repository dependencies, Node 22.24 or 24.22, `hb-shape`
(HarfBuzz 15.0.0 in the recorded run) and the [named fonts](composed/prepare-named.mjs).
Set `POSTEXT_NAMED_FONTS` to an absolute path. The default projection
uses EB Garamond from the CLI, Noto Serif JP or SC for CJK and Noto
Naskh Arabic for Arabic. The extra controls use the other two named
families above. The report lists each registered face and SHA-256.
Build the [native web distribution](STATUS.md) first.

```sh
set -eu
node rust/migration/composed/prepare-named.mjs "$POSTEXT_NAMED_FONTS" --verify-only
d=$(mktemp -d)
mkdir "$d/calls" "$d/old" "$d/new"
export POSTEXT_PARAGRAPH_CALLS="$d/calls"
(cd packages/postext && CI=1 pnpm exec vitest run \
  --config scripts/paragraph-calls.config.mjs --maxWorkers=1)
npm pack --ignore-scripts --pack-destination "$d" postext@1.149.1
(cd packages/postext && pnpm pack --pack-destination "$d")
for name in old new
do
  archive="$d/postext-2.0.0.tgz"
  if [ "$name" = old ]; then archive="$d/postext-1.149.1.tgz"; fi
  (cd "$d/$name" && echo '{"private":true}' >package.json && \
    npm install --offline --no-fund --no-audit --ignore-scripts \
      --no-save --package-lock=false --omit=peer "$archive")
done
old="$d/old/node_modules/postext"
new="$d/new/node_modules/postext"
export POSTEXT_ENGINE=wasm
node rust/migration/paragraph-pairs.mjs "$old" "$new"
node rust/migration/public-paragraphs.mjs "$d/calls" "$old" "$new" \
  "$d/replay" rust/migration/results/validators/public-paragraphs.json \
  rust/migration/results/validators/paragraph-runs.json
for group in "" --extended --settings --scripts
do
  node rust/migration/measure-paragraphs.mjs --reference --dist "$old/dist" \
    --rounds 10 --out "$d/first$group.json" $group
  node rust/migration/measure-paragraphs.mjs --dist "$new/dist" \
    --before "$d/first$group.json" --out "$d/second$group.json" --rounds 10 $group
done
```

The capture inserts a test-only call at entry to the checkout
measurement functions. All 993 tests must still pass.
Public replay imports only the installed files. It writes
`replay.ndjson` and `replay.json` with exclusive creation. Each
number in a result signature is rounded to a millionth of a pixel
and each object has sorted keys. The detail file retains the raw
numbers. Inspect a failure against the stored report and the original
1.x answers. Do not copy a new result over the comparison data.
