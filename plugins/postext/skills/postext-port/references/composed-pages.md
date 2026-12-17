# Composed pages: fixed layouts with page templates (round 2)

A **composed page** separates form from words: `pageTemplates[]` defines frames, groups, and decoration; Markdown inside `::::page{template="…"}` pours content by **slot** in reading order. Geometry stays in config, words stay in Markdown — translations reuse one template while copy grows, reflows, scales, or continues cleanly.

## 1. Engine round & milestones (`composed_check.py round`)

```bash
python3 scripts/composed_check.py round [--version 1.139.10]
```

| Postext | Capabilities | Round |
|---|---|---|
| ≤ 1.34.1 | Unsupported or non-reflowing frames only | **1** (`playbooks.md` J) |
| 1.35–1.43 | Stack/row groups, spreads, `fit`/`preferContinue`, contour wrap, `continueIn`/`page:<id>` (cross-ch ≥1.41), `{page}` marks, `rules`, `{ to, edge }`, `fit: "cover"`, `::label` + vertical labels + `avoid` + `gutter: "cross"`, `calloutStyles[].extends`, frame `writingMode`/`direction`, `look`+`palette`, `width: "auto"`, `takes: "toc"`, `moveTextToMarkdown` | **2** |
| 1.48–1.52 | `connector`/`path`, `labelAt`+`leader`, `kind: "legend"`+`:::label`+`:icon`, per-corner `borderRadius`, `border.sides`, joined tabs, repeating `grid`, `role: "module"`+`within`, `when`/`unless`, `frameLooks`, `growWith`, `frameCovered`/`frameOutsideArea` | **2** |
| **1.139.0–2** | Styled-chain resumption; `decorationOverlap` (`overlap: "allow"`); frame/float PDF bookmarks + `{#id}`; `PageTemplate.page` (`mixedPageSizes`); `::::page` `id`/`label` (`/PageLabels`, `duplicatePageId`/`duplicatePageLabel`/`pageLabelOutOfSequence`); linear/radial `PaintFill` gradients; `opacity`/`blendMode`/`rotate`/`clip`/`mask`/`image.crop`/`pathGroup`; `:::exercise{overlay}` + `exercises.digital.keys: "omit"` + `exerciseAnswerKey()`; `{breaks="…"}` & `wordSpacing`/`minWordSpacing`/`maxWordSpacing`; nine-slice `DesignImageElement` (`fit: "slice"`, `slice`, `imageSliceClamped`); opt-in `avoidOverlapWith` (`decorationPairOverlap`) | **2** |

## 2. Config schemas (`pageTemplates`, `frames`, `groups`, `frameLooks`, `labelStyles`)

### `PageTemplate`, `PageTemplatePatch`, `PageTemplatePageConfig`, `PageTemplateGrid`, `TemplateDecoration`, `DecorationRemoval`, `ComposedViewerLeafConfig`

- **`PageTemplate` (`config.pageTemplates[]`, extends `PageTemplatePatch`):** `id`, `name?`, `extends?`, `spread?`, `gutter?` (def `0`), `variants?` (`{ recto?: PageTemplatePatch; verso?: PageTemplatePatch }`, unused on spreads), `role?` (def `'composed'`; `'module'` omits `area`/`header`/`footer`/`variants`/`spread`/`overflowTemplate`), `width?` (`ModuleWidth`: `Dimension | { percent: number } | 'fill'`), `grow?` (def `0`/`1` for `'fill'`), `shrink?` (def `0`).
- **`PageTemplatePatch`:** `page?` (`PageTemplatePageConfig`: `sizePreset?`, `width?`, `height?`, `margins?` → `mixedPageSizes`), `area?` (`'content' | 'trim' | 'bleed'`, def `'content'`), `grid?` (`PageTemplateGrid`: `columns`, `rows`, `columnGap?`, `rowGap?`), `frames?` (`FrameConfig[]`, merged by `name`; `remove: true` drops), `groups?` (`FrameGroupConfig[]`, merged by `name`; `remove: true` drops), `decoration?` (`TemplateDecoration`: `{ elements: (DesignElement | DecorationRemoval)[] }`, merged by `id`; `DecorationRemoval` = `{ id, remove: true }`), `header?` (`DesignSlot | false`), `footer?` (`DesignSlot | false`), `overflowTemplate?`, `bodyStyle?` (reserved), `palette?`.
- **`ComposedViewerLeafConfig` (`config.composedViewerLeaf`):** `width`, `height`, `margins?` — **host-only** HTML viewer hint; never write in `preset.json`.

### `FrameConfig`, `FrameGridCell`, `FrameSize`, `FrameFitConfig`, `FrameOverflowConfig`, `FrameRulesConfig`

- **`FrameConfig` (`frames[]`):**
  - Geometry: `name`, `placement?` (`ElementPlacement`; `anchor.to`: `container`/`page`/`bleed`/`#frame`/`#group`), `grid?` (`FrameGridCell`: `col`, `row`, `cols?`, `rows?`; beats `placement`), `width?` (`FrameSize`: `Dimension | { percent: number } | 'auto' | 'fill'`), `height?` (`FrameSize`, def `'auto'`), `minWidth?`, `maxWidth?`, `minHeight?`, `maxHeight?`.
  - Dress & layout: `style?` (`calloutStyles` id), `look?` (`FrameLook`), `layer?` (def `1`; decoration `0`; `< 0` under decoration), `rotate?`, `verticalAlign?` (`'top' | 'middle' | 'bottom' | 'justify'`), `columns?`, `columnGap?`, `padding?` (`CalloutPaddingConfig`), `rules?` (`FrameRulesConfig`).
  - Routing & flow: `flow?`, `next?` (same-page chain), `takes?` (`'h1' | 'h2' | 'h3' | 'h4' | 'h5' | 'h6' | 'toc'`), `optional?` (silences `slotEmpty`), `crossGutter?`, `writingMode?` (`'horizontal-tb' | 'vertical-rl'`), `direction?` (`'ltr' | 'rtl'`).
  - Reflow & overlap: `exclude?` (`'none' | 'push'`), `wrap?` (`'box' | 'contour'`), `pin?`, `grow?`, `shrink?`, `priority?` (lower yields first), `growWith?` (`'children' | string[]`), `fit?` (`FrameFitConfig`), `overflow?` (`FrameOverflowConfig`), `overlap?` (`'check' | 'allow'`), `remove?`.
- **`FrameFitConfig` (`fit`):** `shrinkText?` (`true`), `minScale?` (`0.9`), `scaleImages?` (`true`), `imageMinScale?` (`0.8`), `preferContinue?` (`true`).
- **`FrameOverflowConfig` (`overflow`):** `continueIn?` (`'#frame' | 'next-page' | 'template:<id>' | 'page:<id>' | 'page:<id>#<frame>'`; `{attr.x}` ok), `mark?` (`string | false`, `{page}`), `fromMark?` (`string`, `{page}`).
- **`FrameRulesConfig` (`rules`):** `every?` (`'line' | Dimension`), `color?`, `width?` (`0.5pt`), `inset?` (`Dimension | { left?: Dimension; right?: Dimension }`).

### `FrameLook` & `FrameLookEntry` (`config.frameLooks[]`)

- **`FrameLook` (`frame.look`) & `FrameLookEntry` (`frameLooks[]` adds `id`, `name?`):** `background?` (`PaintFill`), `border?` (`{ color? }`), `stripe?` (`{ color? }`), `icon?` (`{ color? }`), `marker?` (`{ color?, rule?: { color? } }`), `titleStyle?` (`{ color? }`), `body?` (`{ color?, boldColor?, italicColor?, letterSpacing?, wordSpacing?, minWordSpacing?, maxWordSpacing? }`), `label?` (`{ color?, background?: PaintFill, rule?: { color? } }`). Explicit `look` colours bypass page palette; `:::frame{look="<id>"}` layers a `frameLooks` entry.

### `FrameGroupConfig` (`groups[]`) & `FrameRepeatConfig`

- **`FrameGroupConfig`:** `name` (unique across frames & groups), `kind?` (`'stack' | 'row' | 'grid'`, def `'stack'`), `frames?`, `columns?`, `columnGap?`, `rowGap?`, `rowAlign?` (`'start' | 'center' | 'end' | 'stretch'`), `repeat?` (`FrameRepeatConfig`: `{ frames: string[]; max?: number }`), `modules?`, `within?`, `templates?`, `overflow?` (`{ continueIn?: string }`), `gap?`, `placement?`, `grid?` (`FrameGridCell`), `align?` (`'start' | 'center' | 'end' | 'space-between'`), `remove?`.

### `LabelStyle` (`config.labelStyles[]`) & `LeaderStyle`

- **`LabelStyle`:** `id`, `name?`, `paragraphStyle?`, `fontFamily?`, `fontSize?`, `fontWeight?`, `fontStyle?` (`'normal' | 'italic'`), `color?`, `textTransform?` (`'none' | 'uppercase'`), `letterSpacing?` (em; `0` for Arabic), `halo?` (`{ color, width }`), `background?`, `padding?`, `minScale?` (`0.85`), `writingMode?` (`'horizontal-tb' | 'vertical-rl'`), `overlap?` (`'check' | 'allow'`), `align?` (`'start' | 'center' | 'end'`), `border?` (`{ color, width }`), `radius?`, `kind?` (`'legend'`), `leader?` (`LeaderStyle`: `color?`, `opacity?`, `width?`, `dash?`, `startCap?`, `endCap?`, `capSize?`, `routing?` `'straight' | 'elbow'`).

## 3. Worked example & critical traps

```json
{ "frameLooks": [{ "id": "sky", "background": "#edf5fc", "border": { "color": "#2b6cb0" } }],
  "pageTemplates": [{
    "id": "unit-card",
    "page": { "width": { "value": 210, "unit": "mm" }, "height": { "value": 270, "unit": "mm" },
              "margins": { "top": { "value": 16, "unit": "mm" }, "bottom": { "value": 16, "unit": "mm" } } },
    "decoration": { "elements": [{ "kind": "box", "id": "band", "over": false,
      "placement": { "anchor": { "to": "page", "edge": "top-left" }, "size": { "width": "fill", "height": { "value": 42, "unit": "mm" } } },
      "style": { "backgroundColor": { "kind": "linear", "angle": 180,
        "stops": [{ "offset": 0, "color": "#dcebfb" }, { "offset": 1, "color": "#ffffff" }] } } }] },
    "frames": [
      { "name": "main", "flow": true, "style": "card", "width": "fill", "height": "auto" },
      { "name": "map", "width": { "percent": 60 }, "height": { "value": 75, "unit": "mm" } },
      { "name": "note", "style": "card", "width": { "percent": 36 }, "height": "auto" }
    ],
    "groups": [
      { "name": "col", "kind": "stack", "frames": ["main"], "gap": { "value": 4, "unit": "mm" },
        "placement": { "anchor": { "to": "container", "edge": "top-left" }, "size": { "width": "fill", "height": { "value": 60, "unit": "mm" } } } },
      { "name": "bottom", "kind": "row", "frames": ["map", "note"], "gap": { "value": 5, "unit": "mm" },
        "placement": { "anchor": { "to": "#col", "edge": "below" }, "offset": { "y": { "value": 4, "unit": "mm" } },
                       "size": { "width": "fill", "height": { "value": 80, "unit": "mm" } } } }
    ]
  }] }
```

```markdown
::::page{template="unit-card" id="u1-p12" label="12"}
# River basins
Main text lands in `main` (`flow: true`).
:::frame{slot="note" look="sky"}
Key fact with :mark[watershed]{style="hl"}.
:::
:::figure{resource="river-map" slot="map" alt="River basin map"}
::caption[Main river basin]{short="River basin"}
::label[Green Lake]{at="lake" style="water"}
:::
:::exercise{overlay type=gaps}
Capital: [[Madrid]]{at="#main"} · River: [[Tagus|Douro]]{rect="125mm 95mm 32mm 6mm"}
:::
::::
```

**Three traps to avoid:**
1. **`groups[].frames` takes frame names only** — never pass another group's name (emits `groupFrameUnknown`; anchor sibling groups via `placement.anchor.to: "#otherGroup"` instead).
2. **`FrameGroupConfig` sizes via `placement.size.width`/`height`** — no top-level `width` on a group; give `row` groups an explicit `placement.size.height` (and explicit `%`/`mm` widths on every `row` frame — avoid `"fill"` beside a `%` frame, which can overflow `frameOutsideArea`), and give `stack` groups anchored above siblings an explicit height.
3. **Decorations use `over: true`, NOT `layer`** — `layer` is for `FrameConfig` only; `DesignBoxElement`/`DesignTextElement` paint above frames via `over: true`. Anchor `:::exercise{overlay}` items to populated frames or explicit `rect` (an empty dedicated frame fails `emptyFrame`).

## 4. Markdown syntax (`::::page`, `:::frame`, `:::module`, `:::figure`, `:::exercise{overlay}`)

Write slots in **source reading order** (title → body → boxes + photos → captions → activities) so HTML/EPUB/tagged PDF match.

- **`::::page{…}`:** `template`, `spread`, `id` (`page:<id>` target & HTML `data-page-id`; `duplicatePageId`), `label` (PDF `/PageLabels`, `data-page-label`; `duplicatePageLabel`/`pageLabelOutOfSequence`), `palette`, plus custom attrs (`{attr.x}`, `when`/`unless`).
- **`:::frame{slot label title look}`:** Routes Markdown to `slot` (single blocks also accept `slot="…"`). Unslotted content → `flow: true`; first unslotted heading → `takes: "hN"`; unslotted `:::toc` → `takes: "toc"`.
- **`:::module{template name …}`:** Places a `role: "module"` template into `modules: true` (`<name>.<frame>` or `<template>[n].<frame>`). Module `{attr.x}`/`when`/`unless` read `:::module` first, then `::::page`; module `text` elements paint `over: true` by default.
- **`:::figure{resource slot alt listCaption}`:** Holds `::label[…]{at style leader}`, multi-line `:::label{at style}`…`:::`, `::caption[…]{short="…"}`, `::note[…]`, `::alt[…]`. `:icon[alt]{resource|glyph|line color size font}` works in labels, captions, notes, cells.
- **Overlay exercises (`:::exercise{overlay}`, ≥ 1.139.1):** Zero print blocks inside `::::page`; interactive HTML/EPUB widgets via `at="#frame"` or `rect="x y w h"` (`mm/cm/in/pt/px/em/%`, optional `lines=N`, optional fence `bar="…"`). Supports `choice`, `truefalse` (`trueAt`/`falseAt`), `gaps` (every `[[ans]]` needs its own `at`/`rect`), `mark`, `order`, `open`. Use `exercises.digital.keys: "omit"` + `exerciseAnswerKey()` for keyless builds. Warnings: `overlayOutsideComposedPage`, `overlayFrameUnknown`, `overlayRegionMissing`, `overlayRegionOutOfBounds`, `overlayRegionOverlap`.

## 5. PDF drafting & curation workflow

```bash
python3 scripts/pdf_regions.py extract source.pdf --pages 4-28 --out work/regions --lang es --fonts my-book/fonts [--font-map map.json] --overlay
python3 scripts/pdf_regions.py manifest work/regions --fonts my-book/fonts
node scripts/render.mjs work/regions --frames work/laid.json
python3 scripts/template_dedupe.py work/regions --laid work/laid.json      # + anchors.py, legends.py
python3 scripts/pdf_regions.py manifest work/regions --fonts my-book/fonts
python3 scripts/lint_project.py work/regions --quiet
python3 scripts/composed_check.py check work/regions --stress 1.3 --json-out work/check.json
node scripts/render.mjs work/regions --frames work/folded.json --jpeg work/pages
python3 scripts/template_dedupe.py work/regions --compare-boxes work/laid.json work/folded.json
python3 scripts/compare_pages.py source.pdf work/pages --source-pages 4-28 --render-pages 1-25 --out work/compare --dpi 60 --score work/score.json --check work/check.json
```

- **Never hand-edit `preset.json`:** `manifest` rebuilds it from `library.json`. Put overrides in `work/regions/curation.json` (each needs `reason`): `framePatch` (`null` deletes), `frameDrop`, `frameAdd`, `decorationDrop`, `overlapAllow`, `styles`, `resources`.
- **Extractor habits:** `template_dedupe.py` renames frames by role, builds `page-base`, folds lattices into grids and bands into modules (≤0.5 mm drift). Flow box-internal photos/captions inside Markdown; ≥2×2 ruled grids → tables (`extract_tables.py`); charts with ≥6 axis ticks keep baked text; map keys → `:::label` + `:icon` (`legends.py`); `--wrap-slack` (3%, max 4 mm) prevents premature `fit.minScale`. Translate map labels via `anchors.py relabel`.

## 6. Design rules & core recipes

- **Styles, tints & spacing:** Keep one `calloutStyles` entry per box shape; vary colours via `frame.look`, `paletteId` + `palette`, `frameLooks[]` + `:::frame{look}`, or thin `extends`. Tighten copy with `body.letterSpacing`/`wordSpacing`/`minWordSpacing`/`maxWordSpacing` (never letter-space Arabic) instead of `fit.minScale`.
- **Shells, RTL & foot-hold:** Share one shell via `when`/`unless` and `{ "id": "…", "remove": true }`; use `top-start`/`end`/`align-start` for LTR/RTL parity. Hold a card's lower frame at the foot across translations with one fixed-height `stack` (`grow: 1, shrink: 1` above, `minHeight` below). Frames set `writingMode`/`direction` independently; headings inside frames emit PDF bookmarks, EPUB nav, `{#id}` links, and `{headingNumber}`/`{headingNumber.<frame>}`.
- **Tabs, corners, paths & connectors:** Plain/pill tabs via callout `label` (`offset`, `height`, `paddingX`, `borderRadius`, `label.icon`); joined tabs via `label.joined: true`, `offset: 0`, `fillet`, `label.borderRadius`, `label.ownBackground: true`. Use per-corner `borderRadius`, `border.sides`, `path`/`pathGroup` + `anchor.at` + `size: { to, edge: "center" }`. Decoration `kind: "connector"` (`straight|elbow|tree`, `trunk: 0`, `radius`, `from`/`to` `#frame`/`#group`/`#elem`/`#foto[*]`/`{ to, anchor, gap }`, caps `none|dot|arrow|ring|bar`) follows growth and RTL.
- **Spreads, timelines & maps:** `spread: true`, `gutter`, `crossGutter: true`; spread figure labels clear the spine unless anchor sets `gutter: "cross"`. Redact map text (`PDF_REDACT_TEXT_REMOVE`), store shared `anchors[]` (`x`, `y`, `width` ≈1.25× line, `rotate`, `style`, `writingMode`, `labelAt`+`leader`, `overlap: "allow"`), extract `avoid[]` symbols (`pdf_figures.py symbols`/`svgSymbols` → `labelOverlap` `withSymbol`), style keys via `LabelStyle.kind: "legend"`. Keep per-edition `alt`/`caption`/`note` in `:::figure` (duplicate resource on same `fileId` if text differs → `figureWordsShared`).
- **Photos inside boxes & contour wrap:** Put photos + captions inside the box's `:::frame` using `:::columns{count=N breaks="…"}` + `layout.inlineResourceGapInBoxes: false` (prevents `frameCovered`/`emptyFrame` under `--stress 1.3`); if external, hang captions `below` and set `growWith: "children"` or `string[]`. Contour wrap: `contour: { threshold: 0.5, margin: mm(2) }` (or `points` polygon; never `contour.traced`) + `layer: 2, exclude: "push", wrap: "contour"`.
- **Continuation, rules & TOC:** `next` chains on-page columns (outside `stack` groups; supports differing styles). `overflow: { continueIn: "next-page"|"template:<id>"|"page:<id>"|"page:<id>#<frame>"|"page:{attr.x}", mark, fromMark }` + `overflowTemplate` (max 16 pages; `fit.preferContinue: true`; `continueTargetMissing`). Ruled answer lines: `rules: { every: "line", color, width, inset }` + `minHeight = height` (or `:::space{lines=N}` in `auto` frame). Contents page: `takes: "toc"` + `# Title {toc="false"}` + `:::toc` + `toc.parts.breakBefore`.
- **Nine-slice, compositing, grids & modules:** `fit: "cover"` + `focus` + `size: { height: { to: "bleed", edge: "bottom" } }` for photo bands; `fit: "slice"` + `slice: { top, right, bottom, left, edges?, center? }` (`imageSliceClamped`) for stretchable plaques; `PaintFill` gradients + `opacity`/`blendMode`/`rotate`/`clip`/`mask`/`image.crop`. Repeating `kind: "grid"` + `repeat: { frames, max? }` (`repeatOverflow`); `role: "module"` in `modules: true` + nested `within: "<parent>"`.
- **Overlaps & `composed-check.json`:** Four checks: `frameCovered`, `frameOutsideArea`, `decorationOverlap`, opt-in `decorationPairOverlap` (`avoidOverlapWith: ["footer-band"]`). Fix geometry/proposals first; intentional overlaps use `overlap: "allow"` or scoped `composed-check.json` (`frame` + `reason`, wildcards `[*]`/`*`, narrowed by `kind`/`template`/`coveredBy`/`past`/`target`/`element`/`locale`/`page`; stale entries flagged).

## 7. Verification, multilingual bundle & migration

```bash
python3 scripts/lint_project.py my-book --quiet
python3 scripts/preset_kit.py lint my-book
python3 scripts/composed_check.py check my-book --stress 1.3 --json-out work/check.json
```

- **Gate:** `frameOverflow=0`, `frameContinuationLimit=0`, `continueTargetMissing=0`, `contentInConfig=0`, `overlaps=0`, `emptyFrame=0`, `frameScaled=0` (`debug.fitMarks` defaults `"problems"`), zero template/slot/label/module/look/folio/config warnings (`templateUnknown`, `slotUnknown`, `figureWordsShared`, `labelOverflow`, `labelOverlap`, `headingClaimsColumn`→`reserve: false`, `wordDividedByCharacter`, `duplicatePageId`/`duplicatePageLabel`/`pageLabelOutOfSequence`, `unknownConfigKey`/`unknownConfigValue`). `--stress 1.3` expands copy 30%; fix templates, never the factor. Sandbox: `sandbox_get_warnings(scope="editions")`, `sandbox_edit_layout(action="apply_proposal")`.
- **Multilingual bundle:** One `preset.json` (shared `pageTemplates`, `labelStyles`, `frameLooks`, `anchors`); `chapters.<lang>` with identical `::::page`/slots; `localized.<lang>.config` (field-merged at `configVersion ≥ 21`). Never pack `layouts*.json`. Pack via `preset_kit.py pack my-book --manifest-only`, then re-run `postext check --locale <lang>` and `composed_check.py check`.
- **Migration & limits:** Legacy 1.33 → `moveTextToMarkdown(…, { shareTemplates: true, highlightsToChips: true, unusedStyles: 'remove', labelsOnPictures: true })`, review `report.differences`/`report.left[]`. Round-1 (`playbooks.md` J) → `::::page`+`:::frame{slot}`+`look`/`palette`+`:::figure`/`::label`. Limits: corner tabs only (joined needs `offset: 0`); connectors never end on label boxes; rows run LTR; `bodyStyle` unused; `page:<id>` jumps forward only; `:::figure` inline captions un-source-mapped; reflowable EPUB drops decoration and lists complex labels.
