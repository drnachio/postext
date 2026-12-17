# Comics, manga, BD, webtoons & newspaper strips

Postext typesets comics from Markdown: a split expression cuts the frame into panels, each panel crops a text-free picture resource, and balloons/captions/SFX build deterministically around each language's measured text. Geometry is shared across languages; text is never shrunk to fit a balloon (overflowing balloons reshape, move, break borders if allowed, or warn `comicBalloonOverflow`).

## 1. `:::page`, `:::strip` & spreads

```markdown
:::page{split="30 [55 | *] / 35 / * [40~55 | *]"}
::panel{art=st-cliff}
caption: Porthcove, the night of the storm.
maya: Grandpa! The light's gone out!
::panel{art=st-radio focus="30% 40%"}
tomas: I see it. Get the spare bulbs.
tomas: The big box, under the stairs.
::panel{art=st-stairs}
sfx{at="70% 30%" rotate=-8}: KRAK
maya{whisper}: Biscuit? Is that you?
::panel{art=st-beam bleed="bottom end"}
caption{at=bottom-end}: By midnight the light turned again.
:::
```

- **`:::page{…}`** owns a full page (breaks before/after; hides running heads unless `comics.runningHeads: true`; folios count). Raw body to first bare `:::`; `<!-- comments -->` ignored; text before first `::panel` becomes panel-1 caption (`comicStrayText`). **Note:** a Ch.1 `# H1` prints on its own page before `:::page` if present — omit it or use `{hidden=true}` when page 1 must open directly on the comic.
  - Attrs: `split` (def equal tiers `* / * / …`), `gutter` (`4mm` or `"5mm 2mm"` = tier/side; bare = mm), `style`, `bleed`, `direction`/`dir` (`ltr|rtl`), `spread`.
- **Spreads (`:::page{spread …}`):** One split across two facing pages (outer margins only), starting on verso (blank inserted if needed; page 1 is lone recto). Right-bound (`page.binding: 'right'`) puts verso on right. **8 mm spine band** rejects all lettering.
- **`:::strip{…}`:** Unbreakable comic block in running text (top-level only; def `split`: `* | * | …`; no bleed). Extra attrs: `span=column|page`, `placement=here|top|bottom|auto`, `width` (`60%`/length/mm), `align=center|start|end`, `height`, `aspect` (`3`, `4/1`, `4:1`), `caption`, `type=<resourceTypeId>`, `id`, plus `gutter`, `style`, `bleed`, `direction`.

## 2. Split grammar

```text
list := item (SEP item)*      SEP: '/' rows (top→bottom) | '|' columns (start→end)
item := size [ '[' list ']' ]  brackets switch axis
size := number['%'] ['~' number['%']] | '*' | (empty)
```

- Numbers are % of parent cell; `*` splits remaining space equally (use `*` last). Mixing `/` and `|` or repeating parent axis → `comicSplitSyntax`; sums >100% scale down keeping 5% per `*` (`comicSplitOverflow`).
- **Slants:** `40~55` runs the far edge from 40% to 55%.
- **Order & RTL:** Tree order (rows top→bottom, columns start→end). On `rtl` pages columns and slants auto-mirror — never hand-reverse splits. Panel count ≠ cells → `comicPanelCount`. Non-guillotine layouts use `inset`.
- **Patterns:** splash `*`; 3 tiers `* / * / *`; 2+3 `50 [* | *] / 50 [* | * | *]`; big start col `60 | * [50 / *]`; slanted `* [40~55 | *] / 35`; double yonkoma `* [* / * / * / *] | * [* / * / * / *]`; 4-panel strip `* | * | * | *`.

## 3. `::panel` & text panels

Each `::panel{…}` runs to next `::panel` or `:::`. Stable frame IDs: `cm<n>:<id or pK>`, balloons `cm<n>:<frame>:b<k>`.

- `art`: bitmap/SVG resource id (never cited via `:ref`/`::resource`; absent = empty/text panel). `fit`: `cover` (def, respects `safeArea`) | `contain`. `focus`: `"x% y%"`.
- `style` (`panelStyles` id), `border` (`none` or dim), `bg` (`#hex`/palette/`none`), `bleed` (flag or `"top bottom start end left right"`), `mirror` (`true|false`, protects text/handedness under `comics.mirrorArt`).
- `pop`: cut-out resource drawn over border (same pixel size as `art`). `inset`: `"x y w h"` (% of previous panel; takes no split cell). `pad`: 1–4 dims/`%`. `alt`, `#id`/`id=` (frame id, not `:ref`).
- **Text panels (`text`):** Body is Markdown prose (no `:::` fences) set over ground/art, under balloons. `box=<calloutStyleId>` wraps in callout box (suppresses panel border/bg). `valign=middle|bottom` (def top). `shrink` (flag=`50%`, `0.7`, `70%`, clamped 25–100%; unset=`90%`) shrinks before clipping (`comicPanelFrame` `textOverflow`).

## 4. Script lines (lettering)

One balloon/line: `speaker{attrs}: text` (`：` ok). Indent ≥2 spaces/tab to continue; trailing `\` forces break. Reserved: `caption`, `sfx`, `note`. Stray lines → `comicStrayText`. Inline: `*italic*`, `**bold**`, `:tcy[12]`, `:ruby[…]` (dropped RTL), `:ltr[…]`, `:rtl[…]` (no footnotes/`:ref`/math). Consecutive lines of one speaker join per `joinSameSpeaker` (`join=false` splits).

- `{styleId}`/`style=`: `speech`, `thought`, `whisper`, `shout`, `radio`, `caption`, `inner`, `note`, `sfx`, or custom `balloonStyles` (`comicUnknownBalloonStyle`).
- `at`: `"x% y%"` or `top-start|top-end|bottom-start|bottom-end|top|bottom`. `to`: `"x% y%"` tail tip.
- `tail`: `none|auto|top|bottom|start|end|left|right` (`start`/`end` follow reading dir; `left`/`right` follow stored art and flip with `mirror`).
- `join`/`join=false`, `break` (cross panel border inside trim), `rotate`/`skew` (`skew` before `rotate`), `size`, `color`, `font`, `vertical`/`horizontal` (`mode=`).
- Unpinned balloons place high near speaker mouth avoiding faces/avoid/insets/crossing tails. Preserve Sandbox-written `at=`/`to=`.

## 5. Picture resources: `safeArea`, `anchors`, `avoid`, `faces`

All coords are 0–1 fractions of stored picture (top-left origin), shared across editions:

```json
{ "id": "st-radio", "typeId": "figure", "kind": "bitmap", "file": "resources/st-radio.jpg",
  "width": 1400, "height": 933, "altText": "Keeper bending over a radio.",
  "safeArea": { "x": 0.05, "y": 0.2, "width": 0.6, "height": 0.75 },
  "anchors": [{ "id": "tomas", "x": 0.34, "y": 0.52, "head": { "x": 0.36, "y": 0.42 },
                "face": { "x": 0.28, "y": 0.38, "width": 0.15, "height": 0.2 } }],
  "avoid": [{ "x": 0.0, "y": 0.45, "width": 0.2, "height": 0.25 }],
  "faces": [{ "x": 0.78, "y": 0.3, "width": 0.1, "height": 0.16 }] }
```

- `anchors`: mouth (`x, y`; outside 0–1 = off-panel), `head` (thoughts), `face` rect (always add on close-ups); keep inside `safeArea` (`comicAnchorOutsideSafeArea`).
- `faces` (bystanders): never covered (`comicBalloonOverflow` `face`). `avoid`: last-resort coverable.
- `safeArea`: cell ratio must lie in `[sw·W/H, W/(sh·H)]` under `cover`, else letterboxes (`comicPanelLetterbox`). `x = (px − cut_x0) / cut_width`.

## 6. Configuration: `ComicsConfig` (`config.comics`)

All keys optional. **Units:** `lettering.fontSize`, `lettering.inset`, `gutter.*`, `frame.margins.*`, `borderWidth`, `borderRadius` require `mm`/`pt` (`em` throws); balloon `padding`, `tailWidth`, `letterSpacing`, `halo`, `strokeWidth` accept `em`.

- **`ComicsConfig` (`comics`):** `readingDirection` (`'auto'|'ltr'|'rtl'`), `artDirection` (`'ltr'|'rtl'`), `mirrorArt` (`false`), `frame` (`{ margins?: PageMargins }` — omitted sides default `0mm` & `mirror: false`, write all four), `gutter` (`{ horizontal?: 4mm; vertical?: 2mm }`), `runningHeads` (`false`).
- **`PanelStyleConfig` (`panel`) & `NamedPanelStyleConfig` (`panelStyles[]` adds `id`, `name?`):** `borderWidth` (`1pt`), `borderColor`, `borderRadius` (`0`), `borderStyle` (`'solid'|'none'|'rough'`), `background`, `fit` (`'cover'|'contain'`), `bleed`.
- **`LetteringConfig` (`lettering`):** `fontFamily` (def `Comic Neue`; ja `Zen Antique`; zh-Hans `Noto Sans SC`; zh-Hant `LXGW WenKai TC`; ar `Playpen Sans Arabic`), `fontSize` (`7.5pt`; albums 9–10pt), `lineHeight` (`1.15`; 1.5 CJK, 1.45 Arabic), `color`, `bold`, `italic` (ignored CJK/Arabic), `letterSpacing`, `writingMode` (`'auto'|'horizontal'|'vertical'`), `textTransform` (`'none'|'uppercase'`), `dropFinalStop` (`'auto'|boolean`), `doubleDash`, `inset` (`1.5mm`), `joinSameSpeaker` (`'butt'|'connector'|'none'`), `maxColumnChars` (`8`), `strictPlacement` (`true`).
- **`BalloonStyleConfig` (`balloonStyles[]`):** `id`, `name?`, `shape` (`'oval'|'rounded'|'rectangle'|'cloud'|'burst'|'wavy'|'electric'|'none'`), `fill`, `stroke`, `strokeWidth` (`0.6pt`), `dash`, `double`, `wobble` (`0–1`), `roundness` (`2.2`), `burstPoints` (`14`), `burstDepth` (`0.22`), `padding` (`0.55em`), `aspect` (`1.6`), `tail` (`'curved'|'wedge'|'bubbles'|'zigzag'|'none'`), `tailWidth` (`0.9em`), `tailReach` (`0.55`), `target` (`'mouth'|'head'`), `position` (`'auto'|'top-start'|'top-end'|'bottom-start'|'bottom-end'|'top'|'bottom'`), `butt`, `fontFamily`, `fontScale` (`1`), `bold`, `italic`, `color`, `textTransform`, `letterSpacing`, `align` (`'center'|'start'`), `halo`, `haloColor`, `rotate`, `skew`.
- **`ComicCastMember` (`cast[]`):** `id`, `name?`, `balloonStyle?`, `color?`, `fill?`, `fontFamily?`.
- **`ComicViewerLeafConfig` (`viewerLeaf`):** `width`, `height`, `margins?`, `fitWidth`, `fitHeight?` — **host-only**; never write in `preset.json`.

**Built-in `balloonStyles`** (custom ids inherit `speech`): `speech`, `thought`, `whisper`, `shout`, `radio`, `caption`, `inner`, `note`, `sfx` (`shape:'none'`, ×2.4, 1.5pt halo; faces `Bangers`/`Dela Gothic One`/`ZCOOL KuaiLe`/`LXGW WenKai TC`/`Lalezar`). For perspective signs, define `shape:'none', tail:'none'` + plate-coloured `halo` and place with `sfx{plate at="…" rotate=… skew=…}`.

## 7. Manga, Arabic, multilingual, scripts & warnings

- **Direction:** `readingDirection: 'auto'` resolves `rtl` for Arabic/RTL, vertical docs, `ja*`/`zh-Hant`/`zh-TW`/`zh-HK`/`zh-MO`; else `artDirection`. `page.binding: 'auto'` binds RTL comics right automatically.
- **Manga (`ja`):** `artDirection: 'rtl'`, vertical lettering (`:tcy[12]`, `……`, `！？`). Translated manga keeps `artDirection: 'rtl'` + horizontal lettering unless `mirrorArt: true` (`mirror=false` on text/handedness panels). Keep Japanese SFX via `sfx{vertical}` or small `sfx{size=0.5}` subtitles.
- **Arabic (`ar`):** Auto-RTL + right-bound, `Playpen Sans Arabic` + `Lalezar`, no italic/letter-spacing; wrap Latin in `:ltr[…]`.
- **Multilingual:** Identical `:::page`/`split`/`::panel`/`art=` across `chapters/<lang>/` (`lint_project.py` checks parity). `localized.<lang>.config.comics` merges field-by-field (`writingMode: 'horizontal'` for ja in Western balloons).
- **Measuring (`comic_panels.py`):**
  ```bash
  python3 scripts/comic_panels.py detect src/pages/p*.jpg --out work/panels --page-mm 170x240 --prefix ep01p [--direction rtl] [--tolerance 0.03]
  python3 scripts/comic_panels.py grid work/panels/ep01p*.jpg --out work/grid
  python3 scripts/comic_panels.py check preset.json --out work/check
  ```
  Inspect every debug sheet (`--paper '#000000'`, `--frame x0,y0,x1,y1`, `contact`).
- **Playbooks:** *P1 Clean art + transcripts:* `detect` → extend tail tips ~0.6× for mouths → match translations by geometry. *P2 Scans:* request clean art; else blank balloons (pin `at=` + paper `fill`) or inpaint; OCR (`tesseract --psm 6`/`jpn_vert`). *P3 Generated:* plan splits, prompt quiet top third, JPEG 1100–1600 px (PNG for `pop`). *P4–P6:* Manga (yonkoma `gutter="3mm 8mm"`), Arabic, Strips (`:::strip{span=page placement=top aspect=4/1.15}`, `border=none` title; folded newsprint `folio.binding.type: 'folded'`).
- **Fonts, outputs, warnings & limits:** Bundle all lettering/SFX/cast fonts (400/700/italic). Tagged PDF: `Div`→`Figure`→`P`/`Span` (`/ActualText`); EPUB: fixed-layout panel nav + reflowable `Speaker: words`. Warnings: `comicSplitSyntax`, `comicSplitOverflow`, `comicPanelCount`, `comicStrayText`, `comicUnknownBalloonStyle`, `comicUnknownArt`, `comicPanelLetterbox`, `comicBalloonOverflow` (`face`/`balloon`/`outside`/`avoid`/`anchor`), `comicPanelFrame` (`unknownBox`/`textOverflow`), `comicUnknownSpeaker`, `comicAnchorOutsideSafeArea`, `unknownConfigValue`. Limits: guillotine splits only (`inset`/`pop`); no cross-panel balloons; no scroll webtoon mode; tails aren't routed around balloons.
