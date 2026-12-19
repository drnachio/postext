# Design Analysis: Source Pages → Postext Config

Measure first; store measured constants (with page citations) in `build_preset.py`.

## 1. Rasterise & Classify Pages

```bash
pdftoppm -r 50 -png book.pdf src/p && pdftoppm -r 150 -f 23 -l 26 -png book.pdf src/detail
magick montage src/p-0{20..35}.png -tile 8x2 -geometry +4+4 src/sheet.png
```

Catalog types (verso/recto, opener, part divider+blank verso, front/back, figure/table, boxes, chapter end) as **flow** or **composed** (fixed coords: textbooks, worksheets, infographics). On **Postext ≥1.35** (`python3 scripts/composed_check.py round`), port composed pages as `pageTemplates` (`composed-pages.md`: group layouts, measure `frameLooks`, frame `minHeight`=drawn height); <1.35 uses fixed callouts (`playbooks.md` §H). Never put book text in design elements.

## 2. Geometry (mm from Trim)

`python3 scripts/measure_layout.py book.pdf --pages <body pages>` against **TrimBox** (ignore bleed/slug).

|Fact|Measure|Config|
|---|---|---|
|Trim W×H|TrimBox|`page.sizePreset:"custom",width,height` (mm); news: `broadsheet` 375×597, `berliner` 315×470, `tabloid` 280×430, `compact` 297×420|
|Facing|Mirror|`page.margins.mirror:true`; `left`=inner, `right`=outer|
|Block|Top→bot|`page.margins.{top,bottom,left,right}` (mm)|
|Cols|x-clusters|`layout.layoutType`: `single,double` (**default!**), `oneAndHalf,multiple` (`columnCount` 3–8); `gutterWidth` (mm)|
|1.5-col|M,S,G|`sideColumnPercent=100·S/(M+S+G)`, `sideColumnRole:"floats"`, `sideColumnSide:"outer"`|
|Grid|Med Δy|`bodyText.lineHeight` (**pt**); `textHeight≈lines×leading`|
|Front|Own grid|`headingStyles[]` own `margins,layout,header,footer`|

## 3. Script-Specific Grids

- **Chinese (`clreq`)**: **body×chars/line×lines/page**+gap. Body=line÷chars (五号 10.5pt, 小五 9pt, 小四 12pt, 四号 14pt, 六号 7.5–8pt; TW 1Q=0.25mm, 13Q≈9.2pt). Pitch=`bodyText.lineHeight` (gap ≥½em marks/ruby, ⅝ both). `cjk.grid:{enabled:true,charsPerLine,linesPerPage}` (`page.margins`=mins). Corner (CN) vs centred (TW/HK) punct; Kaiming vs full-width (`punctuationWidth,compressAdjacent`); Han–Latin ¼em (`latinSpacing,latinSpacingEdge:'letters'` CN/`'western'` JP). Trims: 大32开 140×203 (28×28), 32开 130×184 (26×26), 16开 184×260 (39×37), TW 25開 148×210. Vertical (直排): `writingMode:"vertical-rl"`, right-bound (p.1=left), unbalanced tiers (`double`), taller head, horiz/fore-edge vert heads, upright figs+horiz captions, fore-edge 版心.
- **Japanese (`JLReq` 版面)**: **字詰め** (excl. hung `、。`)×**行数**, **size** (1Q=0.25mm: 12Q=8.5pt, 13Q=9.2pt), **行送り** (pt/H; bunko ~1.7–1.8em). Bunko A6 `105×148mm` (38–42×16–18), 四六判 `127×188mm` (42–43×17–18), horiz tech (35×28 @9pt). Foot hanmen: exact `bottom`, `top=pageH−bottom−(charsPerLine×fontSize)`. Headings: `lineSpan` (行取り), `indent` em (字下げ 4/6/8), `jidori`; `ja-very-strict/ja-strict`; `paragraphStartBracket:'half'`③/`'indent'`①/`'flush'`; `hangingPunctuation`; fore-edge head odd (left)+foot folios (or vert `cjk-decimal`).
- **Arabic (mirrored)**: `locale:"ar"` → RTL+right binding (p.1=left, col 1=right); `left`=inner (`mirror:true`), `sideColumnSide:"outer"`. Naskh 13–15pt (leading 1.55–1.7 unvoc, 1.7–1.85 part, 1.9–2.1 voc verse); Amiri (curved kashida) vs Noto Naskh; Kufi/Ruqʿa heads; `kashida:"auto"|"none"`; `:::verse{width gap}` (`||`); `({n})` notes; `numerals` (`arab` ٠–٩ vs `latn` 0–9).

## 4. Type, Colour, Boxes, Furniture & Placement

Run `pdf_extract.py roles` / `inventory.py` for `(font,size,colour)`.
- **Units**: geometry **mm**, type **pt**; never `em` for page/gutter/body/heading sizes or offsets.
- **Type**: `bodyText` (set `boldColor/italicColor`=ink — default `main-color`!), `headings.levels[n]` (**always H1 `breakBefore`**; >6→`###### **x**/*x*`), `headingStyles[],paragraphStyles[],unorderedLists/orderedLists` (`numberFormat:"arabic"`), `captionStyle,tableStyle(s),calloutStyles[],chipStyles[],markStyles[]`. Scaled→`fonts.py scale`; semibold→`boldFontWeight:600`; menus/casts→`tabStops`+`:tab`; CJK voices by face (Song/Ming, Hei, Kai, Fangsong; dots, no italic).
- **Palette**: sample PDF fills (skip bleed). Semantic `colorPalette` — **include `main-color`** (`ink,band,tint,rule,table-header,muted`), link via `paletteId`; `model:"cmyk"` for CMYK.
- **Boxes (`calloutStyles[]`)**: bg, border/radius, stripe, icon/external `marker`, numbered `label` tab (anchor=tab top if `offset>0`), title/body, width/span/placement, `keepTogether/splitMinLines`, `floatBarrier`; `padding.top=(firstBaseline−boxTop)−0.8×firstLineHeight`.
- **Furniture/openers**: `header,footer,advancedDesign,parts.design,parts.versoDesign,toc.parts.design` paint `elements[]` in order. Split `parity` (`odd/even`), `pages:"body"`, opener folios `pages:"opener"`, cap `size.maxWidth`, text top≈`baseline−0.8×size×lineHeight`. Openers: H1 `span:"page"`, `advancedDesign.minHeight`=top margin→first body line, `{titleText}`, `dropCap`. Line nums: `config.lineNumbers`. Screen: `htmlViewer.overrides` (arrays replace whole).
- **Placement & object**: col float (`auto/column`), page-top (`top/page`), inline (`here`+`::resource`/`paragraph`), margin (`span:"side"`/`captionSide:true`), inside (`captionSide:"inside",width:0.5`), `columns:N`, mm width, wrap (`left|right|start|end|contour`), `rotate:"ccw"`, plate (`true|"trim"|"bleed"`), `shrink:"page"|"slot",minScale:0.7`, `citingPage:true`. `config.folio`: stock, grammage, `bulk=spineUm/leaves/grammage`, binding, cover (`"pages"|"case"`), spine image, `:::paper`.

## 5. Spec Constants & Canonical Config (`configVersion: 29`)

```python
# Trim 210x280mm (TrimBox; 7.4mm slug); Book p.1=PDF p.13; Flow 142pp. Body: 24.5/21/20/18mm mirror, 2x83mm, 6mm gutter, 56x11.5pt.
PAGE_W, PAGE_H = 210, 280; BODY = ("Minion Pro", 9.5, 11.5); H1 = ("Myriad Pro", 24, "band") # 80g bookWove, sewn, 22mm spine
```

```json
{"locale":"es",
"colorPalette":[{"id":"main-color","name":"Accent","hex":"#1d4f91"},{"id":"ink","name":"Ink","hex":"#1a1a1a"},{"id":"band","name":"Band","hex":"#1d4f91"},{"id":"muted","name":"Muted","hex":"#5a6270"}],
"page":{"sizePreset":"custom","width":{"value":210,"unit":"mm"},"height":{"value":280,"unit":"mm"},"margins":{"top":{"value":24.5,"unit":"mm"},"bottom":{"value":21,"unit":"mm"},"left":{"value":20,"unit":"mm"},"right":{"value":18,"unit":"mm"},"mirror":true}},
"layout":{"layoutType":"double","gutterWidth":{"value":6,"unit":"mm"}},
"bodyText":{"fontFamily":"Minion Pro","fontSize":{"value":9.5,"unit":"pt"},"lineHeight":{"value":11.5,"unit":"pt"},"textAlign":"justify","firstLineIndent":{"value":1,"unit":"em"},"indentAfterHeading":false,"paragraphSpacing":false,"color":{"hex":"#1a1a1a","model":"hex","paletteId":"ink"},"boldColor":{"hex":"#1a1a1a","model":"hex","paletteId":"ink"},"italicColor":{"hex":"#1a1a1a","model":"hex","paletteId":"ink"},"hyphenation":{"enabled":true}},
"headings":{"fontFamily":"Myriad Pro","color":{"hex":"#1d4f91","model":"hex","paletteId":"band"},"levels":[{"level":1,"fontSize":{"value":24,"unit":"pt"},"span":"page","numberingTemplate":"Capítulo {1}","breakBefore":{"enabled":true,"parity":"odd"}},{"level":2,"fontSize":{"value":11,"unit":"pt"},"fontWeight":700,"marginTop":{"value":23,"unit":"pt"},"marginBottom":{"value":11.5,"unit":"pt"}}]},
"header":{"elements":[{"kind":"text","id":"rh-even","parity":"even","pages":"body","content":"{title}","fontFamily":"Myriad Pro","fontSize":{"value":8,"unit":"pt"},"align":"left","color":{"hex":"#5a6270","model":"hex","paletteId":"muted"},"placement":{"anchor":{"to":"page","edge":"top-left"},"offset":{"x":{"value":18,"unit":"mm"},"y":{"value":12,"unit":"mm"}},"size":{"maxWidth":{"value":120,"unit":"mm"}}}},{"kind":"text","id":"rh-odd","parity":"odd","pages":"body","content":"{chapterTitle}","fontFamily":"Myriad Pro","fontSize":{"value":8,"unit":"pt"},"align":"right","color":{"hex":"#5a6270","model":"hex","paletteId":"muted"},"placement":{"anchor":{"to":"page","edge":"top-right"},"offset":{"x":{"value":-18,"unit":"mm"},"y":{"value":12,"unit":"mm"}},"size":{"maxWidth":{"value":120,"unit":"mm"}}}}]},
"footer":{"elements":[{"kind":"text","id":"folio-odd","parity":"odd","content":"{pageNumber}","fontFamily":"Myriad Pro","fontSize":{"value":8.5,"unit":"pt"},"align":"right","color":{"hex":"#5a6270","model":"hex","paletteId":"muted"},"placement":{"anchor":{"to":"page","edge":"bottom-right"},"offset":{"x":{"value":-18,"unit":"mm"},"y":{"value":-11,"unit":"mm"}}}},{"kind":"text","id":"folio-even","parity":"even","content":"{pageNumber}","fontFamily":"Myriad Pro","fontSize":{"value":8.5,"unit":"pt"},"align":"left","color":{"hex":"#5a6270","model":"hex","paletteId":"muted"},"placement":{"anchor":{"to":"page","edge":"bottom-left"},"offset":{"x":{"value":18,"unit":"mm"},"y":{"value":-11,"unit":"mm"}}}}]},
"folio":{"paper":{"type":"bookWove","grammage":80},"binding":{"type":"sewn"}}}
```
