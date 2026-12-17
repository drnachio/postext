# Playbooks: Porting Patterns Cookbook

Case → Postext technique (**1.139.10**, `configVersion: 27`). Keep readable text in Markdown/resources, form in `config`; report real gaps rather than faking with text images or design-element text.

## A. Book Structure

- **A1. Cover, half title, title page, colophon**: H1 `headingStyles[]` (`numbered:false, toc:false`, own header/footer/margins/layout, `advancedDesign` with `{title}/{subtitle}/{author}/{attr.key}/image`). Front matter in ch. 1 only; escape `"` as `”` (`postext_md.attr_value`); `\n\n` breaks attr paras.
- **A2. Roman front → Arabic body**: `page.pageNumbering:{format:"lower-roman"}`; before ch. 1 (and any `:::part`): `:::pagebreak{parity="odd"}` + `:::numbering{format="decimal" startAt=1}`.
- **A3. TOC, LOF/LOT & Composed TOC**: `# Contents {style="contents" toc="false"}` + `:::toc` (`toc.levels/subtitle/parts/groups`, `keep="part"`). LOF/LOT: `:::toc{of="figure"}` (`listCaption` / `::caption[…]{short="…"}`). Composed TOC: `:::toc` in a `takes:"toc"` frame (`composed-pages.md`). Never retype page numbers.
- **A4. Parts & per-section palettes**: `:::part{number="II" title="…" palette="band=#f9ba96; band-tint=#fde6d6"}` at start of part's first chapter re-themes palette-linked colours until next part. Style via `parts.{design, versoDesign, breakBefore:{parity:"always-odd"}, breakAfter, bodyStyle}`; facing blank verso via header `pages:"blank", parity:"even"`; screen `htmlViewer.overrides.parts.page:false`.
- **A5. Chapter openers**: H1 `span:"page"`, `breakBefore`, `advancedDesign` (`minHeight`=top margin→first body line, `{chapterNumber}`, `{titleText}`, `{attr.*}`). First para stays in MD (`dropCap`/`leadIn`). `\\` in H1 breaks designed title only; `resourceId:"{attr.vignette}"` shares one style (`{number}` is empty in openers — use `{attr.cat}`).
- **A6–A9. Magazine, Catalogue, Blanks, Credits**: Magazine = `:::part` + H2 openers (`parity:"even"` facing hero) or H1/article + `::resource{id}`. Catalogue = H1 `parity:"even"`, plate `top/page`, `shrink:"page"`, `minScale:0.7`, `captionMeasure:"body"` cited on verso → facing recto. Blank leaf = `:::pagebreak{parity="always-odd"}`. Credits = para style + resource `note`.
- **A10. Back-of-book index**: never copy printed page numbers. Word XE/LaTeX → `pandoc_to_postext.py`; IDML → `idml_extract.py`; PDF:
  ```
  python3 scripts/index_marks.py parse book.pdf --pages 410-422 > index.json
  python3 scripts/index_marks.py place index.json book.pdf my-book/chapters/es/*.md --in-place --page-fallback --crossrefs xrefs.md --report index-report.md
  ```
  Paste `xrefs.md` above `:::index` in `# Index {style="index"}` (2-col style; `config.index`; separate `index="names"`).
- **A11. Printed object (`config.folio`)**: `paper.{type, grammage, bulk}` (`bulk=spineUm/leaves/grammage`), `binding.{type, cover, spineImage, coverColor, coverMaterial}` (`cover:"pages"` if first/last pages are covers), `:::paper{…}` inserts ([config-print.md](config-print.md) §6).

## B. Text

- **B1. Verse & line numbers**: `:::verse{style="verse"}` ([document-format.md](document-format.md)); `config.lineNumbers` (`count, interval, restart, position, multiColumn`); overrides `lineStart=N`, `numbered=false`, para `lineNumbers:false`. Strip PDF line numbers on extraction.
- **B2–B4. Glosses, Footnotes, Signatures**: Margin glosses = `oneAndHalf` (`sideColumnRole:"floats"`, `sideColumnSide:"outer"`) + `span:"side"` callout after para (fix `afterText` by moving up/shortening). Footnotes = `[^n]`/`[^n]: text` in same chapter (never in headings/captions/cells; `placement:"chapterEnd"` for long notes). Epigraphs/signatures = `paragraphStyles[]` + trailing `\`.
- **B5. Equations & chemistry**: `$…$`/`$$…$$` (`math.enabled`, `\ce{H2O}`) or native `<math>` MathML; simple chem `H~2~O ⇌ H~3~O^+^ + OH^−^`. Inline `$…$` works in captions/cells/notes (not heading attrs/chips); escape literal `\$`.
- **B6–B9. Levels > 6, escaping, small caps, copy-fit**: H6/H7 → `###### **x**`/`*x*`; dialogue `—` (not `- `); prefix line-start `1998. ` with U+2060; escape `* _ ^ ~ $`; never nest bold/italic (`**a** ***b***`); small caps lowercase `:smallcaps[xviii]` (`smallCaps:true` for para); copy-fit via `compact` style (±1 page/chapter).
- **B10–B12. Chips, marks, swatches, lists, bibliography**: `:chip[Ctrl]{style="key"}` (1–2 words, unbreakable); `:mark[…]{style="hl"}` for wrapping highlights (`decorationBreak:"clone"`); `:swatch{color="band" …}`. Restate `marginTop/marginBottom/itemSpacing/indent` on BOTH `unorderedLists` and `orderedLists`. Bibliography: hanging-indent style with negative `marginTop`.
- **B13. Tab stops (`:tab`)**: `tabStops` on `paragraphStyles[]`/`bodyText`/callout `body` (never tables/NBSPs) for menus (`position:"end", align:"end", leader:". "`), prices (`78%`), cast lists, exam marks (`… :tab :chip[1 mark]{style="marks"}`), ruled forms (`leader:"rule"`), decimal accounts (`align:"decimal"`). **Put one item per paragraph (blank line) or end lines with `\`**, since consecutive Markdown lines join. Set `textAlign:"left"`; unsupported in vertical text (`tabInVerticalText`).
- **B14. Code & callouts**: ```` ```lang file.sh lineNumbers start=1 highlight="3,5-7" span=page callouts ```` via `codeStyle`; markers (`// <1>`, `# <1>`) or `callouts="2,5"` + ordered list after; cite `:conum[2]`.
- **B15. Conditions & glossaries**: `conditions.{axes, variants}` + `variables` (`$by`); mark `:::when`, `:when`, `:var`; verify `--all-variants` & `--review-conditions`. Glossaries: declare in `:::terms` (or `config.glossary`), mark `:gls{…}` (opt `glossary.margin`), print via `:::glossary`.

## C. Boxes (Callouts) & Exercises

- **C1–C5. Callouts**: one `calloutStyles[]` per family (`extends`), using `stripe, border, borderRadius, icon, marker, label` (`fillet/joined`), `titleStyle, body.boldColor`, internal `:::columns` (frameless: `:::columns{count=3 span="page" rule}`). Placement: `span:"column|page|side"`, `wrap:"left|right" width=0.4`, floated `placement:"top|bottom|auto"` (right after citing para), `floatBarrier:true`. Split: `keepTogether:false, splitMinLines:2, layout.boxChildSplitMinLines:2`, `snapToGrid:false` for stacked cards. Nesting works.
- **C6. Repeating worksheet shapes**: callout `design:{setsContent:true, minHeight, slot:{elements:[...]}}` reading `{boxText}`/`{boxText.1}…`/`{attr.p1}…` + `dotted:{}, repeat:{gap}` trace lines. Keep lessons as `##` headings and words in MD.
- **C7. Exercises (`:::exercise`)**: 12 types (`choice, truefalse, gaps, match, order, scramble, sort, mark, open, wordsearch, crossword, arithmetic`) with authored answers (`- [x]`, `[[ans | alt]]`, `Left -> Right`, `::bank[…]`, `:::solution`, `:::hint`), `exerciseStyles[]`, keys via `exercises.solutions.placement` + `:::solutions`, teacher cut via `exercises.edition:"teacher"`. Never type `______` or `☐`.

## D. Figures, Tables, Diagrams & Music

- **D1–D3. Numbering, ornaments, floats**: slug ids; `:ref{id="…"}`. Unnumbered ornaments: `numberingTemplate:"", position:"here", ::resource{id}`. Float by aspect (wide >2.2→`page`, tall/small→`side`, hero→`here/page`); `citingPage:true` (`layout.floatsAtCitingPage`) for LaTeX `[t]` instead of moving citations earlier.
- **D4–D6. Print masters, PDF cuts, live-text SVGs**: keep single-page `.pdf/.ai` as `pdfFile` (strip XMP/thumbs/ICC if large) beside `.svg` preview (`pdftocairo -svg` or `pdf_figures.py crop … --format both`). Flatten >~20 nested SVG filters (`gs -dCompatibilityLevel=1.3`). Translated art: keep SVG `<text>` with `font-family` (auto-inlines bundled/Google/Fontsource), swap via `localized.<lang>.resources[].file`.
- **D7–D8. Photos & single-ink**: CMYK JPEGs→sRGB (`images.py prep`); keep CMYK TIFF/PSD in `printFile`; ~300 dpi JPEG q80–85; declare real `width/height` + `resolution:300` (or `layout.bitmapResolution:'file'`). `images.py join|cutout|crop`. Narrow photo + side caption: `placement:{captionSide:"inside", width:0.5}`. Monochrome spot: `diagramStyle.singleInk:true` (disables `pdfFile`).
- **D9–D12. Tables**: `TableModel` (`extract_tables.py`/IDML/Pandoc); `rules:"booktabs"`; palette cell `background` + `:swatch` in `note`; cell pics `image:{resourceId, width}` (redact text, 300 dpi, trim); landscape `span:"page", rotate:"ccw"`; long tables `tableStyle.overflow:"split"` + `splitInline:true`.
- **D13–D15. Diagrams, music, replacements**: ```` ```mermaid|dot|d2|plantuml ```` / `kind:"diagram"` ([diagrams.md](diagrams.md)); `score` resources/fences ([music.md](music.md)); replace only unlicensed third-party photos with CC0/PD + credits.

## E. Fonts

- **E1. Variable & colour**: ≥1.134 supports variable fonts natively (`config.fontVariations`); slice via `fonts.py instance` only for <1.134 or huge CJK variables. Colour fonts (`COLRv0/v1/SVG/CBDT/sbix`) work natively.
- **E2–E5. Licensed, weights, scaling, collections**: `fonts.py info`, subset (`fonts.py subset FONT… --out fonts/ --text-from . --woff2`), mark `"redistributable":false`, measure open `fallback` ≤~2% (`fonts.py width`), pack `preset_kit.py pack --fallback "Licensed=Open"`. Semibold→`boldFontWeight:600`; horiz scale→`fonts.py scale --factor 1.10`; `.ttc`→`fonts.py split`.
- **E6. Code-free EPUB trim**: with no code blocks, set `codeStyle.fontFamily` to a bundled font (or `codeStyle.blocks:false`) to avoid embedding default `Source Code Pro` (~240 KB) in EPUBs.
- **E7. Non-Latin faces**: [config-scripts.md](config-scripts.md) §4–6 & §8 (`--ranges`). CJK/JP: TrueType only (never CFF `.otf`, never SC/TC for JP; **subset before instancing**). Arabic: keep `GSUB/GPOS` + `U+0640` tatweel + digits/Latin.

## F. Languages & Scripts

- **F1–F4. Multilingual**: one manifest (`configVersion: 27`); share layout in `config`, diff overrides via `preset_kit.diff_config_layers`, translate captions/tables/art in `localized.<lang>.resources[]`. Separate per-locale books: prefix resource ids (`es-…`, `en-…`). Keep locale decimals (`{,}` in LaTeX).
- **F5–F11. Scripts**: full rules in [config-scripts.md](config-scripts.md) §3–7. Essentials: Chinese (`zh-Hans-CN`/`zh-Hant-TW|HK`) `2em` indent, `cjk.grid`, `vertical-rl` + `page.binding:"auto"`; Japanese (`ja`) `1em` indent, `yomi="…"` on kanji `:index`, bunko/tankōbon grids, Aozora `styles.json`; Arabic (`ar`/`ar-EG`/`ar-MA`) no manual `direction`/`letterSpacing`, `labelSeparator:": "`, `1.9–2.1em` vocalised `:::verse`; `ko`/Cyrillic/Indic/SEA auto-configure from `locale`.

## G. Screen, EPUB & Comics

- **HTML**: `htmlViewer.overrides` simplifies openers (`width:"fill"`, no bleed), `parts.page:false`, inline side boxes, `auto` floats (arrays replace whole; `headings.levels` merge by level).
- **EPUB 3**: `--layout fixed` (composed/comics) vs `reflowable` (prose); tune `epubGeneration.images` (`--optimize-images --max-image-side 2048 --image-quality 82 --convert-webp --marketplace`). Set `codeStyle.fontFamily` to a bundled font (or `codeStyle.blocks:false`) when unused to drop ~240 KB (`Source Code Pro`).
- **Comics/manga/strips**: [comics.md](comics.md) (P1–P6, `comic_panels.py`).

## H. Legacy Fixed-Page Ladder (Engines < 1.35 Only)

On **≥1.35**, use `pageTemplates` ([composed-pages.md](composed-pages.md)). On <1.35 only: (1) classify flow vs composed (confirm if >⅓ composed); (2) `calloutStyles[]` `placement:"fixed"` (`extends`, opposite-edge `top-left`/`top-right`, inspect every page — no collision warnings); (3) text-free grounds as `image` elements (`resourceId:"{attr.fondo}", decorative:true, reserve:false`) in non-hidden opener design (never `header`/`footer`); (4) live-text SVGs for maps; (5) zero book text in config, <1 MB, report gaps.
