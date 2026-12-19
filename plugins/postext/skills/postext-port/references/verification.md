# Verification: Checks, Diagnostics, Comparison & Delivery

Verify cheap → expensive; fix root causes before advancing.

## 1. Static Checks

```bash
python3 scripts/lint_project.py my-book --quiet
python3 scripts/preset_kit.py lint my-book --max-size 1   # contentInConfig + <1 MB
postext check my-book --all-variants --json && postext pdf my-book --review-conditions -o /tmp/review.pdf
```
Fix **ERROR**, audit **WARN**: `contentInConfig` (text→MD; house labels `checks.contentInConfig.allow`), unresolved `[^n]`, heading footnotes, broken `:index`, glued `::resource`/lists/`$$`, unknown ids, missing bitmap `width/height`, `em` in geometry/size/offset, `config.customFonts`, missing glyphs, kana in `zh-*`, Aozora remnants, fullwidth IME (`：：：,＃,＊＊`), `designMarksLiteral` (`inlineMarks:true`), `fixedSpacePlusSpace`, `smallCapsByHand` (`:smallcaps[…]`), non-redistributable `fallback`, comic errors.
**Misspelt keys**: `postext check` (and `postext diagram` for `diagrams*`) flags `unknownConfigKey` (+`suggestion`, incl. relocation hints since 1.146: `code`→`codeStyle`, `diagrams.fontFamily`→`font.family`, `classes[].fill`→`node.fill`; `$schema` accepted) on top-level, `diagrams` (all parts, `classes[]`, `types`), `diagramThemes[]`, `page,layout,bodyText,markdown,math,footnotes,links,tableStyle,captionStyle`, `htmlViewer.overrides,headings,headingStyles,paragraphStyles`, tab stops, drop caps, `lineNumbers,canvasViewer,checks,codeStyle,comics,pageTemplates,labelStyles,cover,dieCuts,production`, design elements (`kind`), connectors, placements, decorations (`lint_project.py` adds `folio`). Audit `tableStyles,diagramStyle,videoStyle,calloutStyles,chipStyles,markStyles,parts,toc,index`, lists, `crossRefs,citations,cjk,print,contrast,colorPalette,resourceTypes` manually. **Lists must be arrays** (`diagrams.classes`, every `*Styles`, `colorPalette`, `resourceTypes`, `customFonts`, `headings.levels`…): an object map is ignored with `configTypeMismatch` (1.146).
**Ported cross-refs & EPUB order** (1.142): `crossRef.numberMismatch|typeMismatch` = hand-typed `[Figure 4.2](#id)`/`text="…"` disagrees with the target → prefer a bare `:ref{id=…}`; `readingOrder.interruptedParagraph` = box/figure/table/margin note between two halves of one sentence (move after the paragraph); `readingOrder.headingSkip` = h1→h3. Stable EPUB id: `identifier` in `preset.json` (`localized.<lang>.identifier` per edition) or ch. 1 `isbn`; `postext epub --identifier`.
**Font fallbacks in CI** (1.143): `postext check --json` → `fonts.fallbacks[]` `{kind:missingFamily|faceNotLoaded|glyph|faceSubstituted|bookFallback, expected, requested{family,weight,style}, resolved{family,weight,style,source}, at, page}`; unexpected ones are `missingFont|fontFallback|glyphFallback(At)` warnings → `--strict` exits 3. Fix with `--font-dir`/book fonts, not by dropping `--strict`.

## 2. Headless Loop, CLI Checks & `render.mjs`

```bash
# Watch (~1s; stop: pkill -f "postext build my-book") & CLI
postext build my-book --locale es --images /tmp/pages --pages 12-15 -f jpeg --dpi 100 --watch > /tmp/watch.log 2>&1 &
postext check my-book --locale es --strict --json                    # exit 3 on warn/err
postext images my-book --locale es --pages 12-15 -f jpeg --dpi 100 -o /tmp/pages
postext image my-book --page 12 --print-preview -o /tmp/p12-print.png
postext pdf my-book --locale es -o /tmp/my-book.pdf                  # --pdfx x4 --profile fogra51
postext info my-book --pages && postext diagram my-book --id fig:flow --json --check-only
postext diff base/ my-book/ --images /tmp/diff --summary /tmp/diff.md --fail-on-change # +--all-variants
```
Tweaks: `-s/--set PATH=VAL,--config,--font-dir,--system-fonts,--offline,--preset article,--threads auto`; `POSTEXT_LAYOUT_DUMP=<file>` diffs lines.
**Composed gate**: `python3 scripts/composed_check.py check my-book --stress 1.3 --json-out work/check.json` (editions+HTML+`+30%`; `overlaps: 0`; intentional via `overlap:"allow"`/`composed-check.json`; `pack` refuses on fail).
**`render.mjs` (Node)**: `mkdir -p ~/.cache/postext-tools && cd ~/.cache/postext-tools && npm init -y >/dev/null && npm i postext postext-pdf postext-citeproc @pdf-lib/fontkit @napi-rs/canvas`, then `node scripts/render.mjs my-book --lang es --jpeg /tmp/pages --pages 12-15` (or `--out /tmp/my-book.pdf --preflight`). `configVersion:29` clears 1.4 pins; no font fetch/`fonts[].fallback`; `--repo` adds `SANDBOX-WARN`.

## 3. Complete Warning & Preflight Code → Fix Table

|Code|Fix|
|---|---|
|**Layout & Flow**||
|`calloutOverflow`|`keepTogether:false`, shorten, or widen span|
|`afterText / unplaced`|Move earlier, shorten, or fix `span/layoutType`|
|`resourceMoved / floatPinMissed`|Float (`auto`)/narrow/move `::resource`; adjust/drop `pin`|
|`floatShrunk / floatCropped / pictureBelowPrintSize`|Verify crop/scale; widen slot (`span:'page'/single`/frame) if <50%|
|`textWrap / shortListSplit / openerFloat / tocGroupSplit`|Alpha/`contour.points`/narrow; `"avoid"` or accept split|
|`dropCap (inBox\|split) / lineNumberOverlap / glossaryMarginUnplaced`|Move out of box/raise frame; widen margin/gutter/shorten gloss|
|`columnsTooNarrow / codeOverflow / exerciseOverflow / designTextTruncated`|Fewer cols/pad; `codeStyle.overflow:'wrap'\|'shrink'`; widen slot/`size.width`/`overflow:'wrap'`|
|`emptyCaption / hereNotEmbedded / paragraphCitedInNote`|Add caption, add `::resource`, or float note-cited fig|
|`fontFallback / glyphFallback / glyphFallbackAt`|Bundle face, open `fallback`, or graft/replace glyphs|
|**Composed Pages, Overlays & Identity**||
|`frameOverflow / frameContinuationLimit`|Apply `proposals` (`raiseMax/lowerMin/allowShrink/continueNextPage`); >16-p→flow|
|`frameCovered / frameOutsideArea`|Reorder layers, `exclude:'push'`, cap `maxHeight`/`continueNextPage`, `overlap:'allow'`|
|`decorationOverlap`|Frame hit decoration → move decoration, cap `maxHeight`, or `overlap:'allow'`|
|`decorationPairOverlap`|Opt-in: 2 decorations collide → adjust offsets/sizes or `overlap:'allow'`|
|`imageSliceClamped`|9-slice inset > box → reduce insets or enlarge box|
|`duplicatePageId / duplicatePageLabel`|Duplicate composed `id`/`pageLabel` → make unique|
|`pageLabelOutOfSequence`|Numeric/Roman `pageLabel` out of order → fix typo/restart|
|`continueTargetMissing / spreadMismatch / templateUnknown / slotUnknown / slotEmpty / pageFenceLength`|Fix `page:<id>`, spread, template/slot id, `optional:true`, or `::::page`|
|`folioMissing`|Pass `{attr.…}` on fence, or `when`/`unless` for bare pages|
|`overlayOutsideComposedPage`|Overlay outside `::::page` → move inside fence|
|`overlayFrameUnknown`|Unknown overlay frame → fix against `known`|
|`overlayRegionMissing`|Slot lacks region/anchor → define or fix slot|
|`overlayRegionOutOfBounds`|Exceeds bounds (`excessMm`) → shrink/reposition|
|`overlayRegionOverlap`|Regions collide (`overlapMm2`) → separate `slot`/`withSlot`|
|`labelAnchorUnknown / anchorUnlabelled / labelOverflow / labelOverlap`|Fix anchor id, translate, widen `width`, move anchor, `overlap:'allow'`|
|`givenBreaksStale`|Stale `{breaks="…"}` → update/remove|
|**Text, Composition, CJK, Arabic & Markup**||
|`wordTie`|Tied word at edge (`wordTies`) → keep `warn`, NBSP, or `"avoid"`|
|`stack / citationBreak / operatorBreak / hyphenLadder / lastWordDivided`|Keep `warn/allow` on ports; `"avoid"` for house|
|`raggedLine / cjkLooseLine / unbreakableWordOverflow / numberOverflow / wordDividedByCharacter / wordDividedBySyllable`|Reword, U+00AD/U+200B, or widen col/cell|
|`joiningScriptLetterSpacing / cjkMarksExceedLeading / rubyExceedsLeading / kuntenExceedsLeading / arabicMarksExceedLeading`|Drop AR `letterSpacing`; raise `lineHeight` (≥1.7em JP, 1.85–2.1em AR)|
|`fullwidthMarkup / attributeKeyInvalid / rotateIgnoredVertical / tabInVerticalText`|ASCII keys; drop `rotate`/replace `:tab` in vert|
|`codeCallout / diagram / math`|Match code/`callouts`; fix diagram (`syntaxError/scaled/hairline/textTooSmall/staleHint`) or MathML (`mathmlInvalid/mathmlContentOnly/mathmlElement`)|
|`condition / glossary / glossaryUnmarkedUse / articleMetadata`|Fix axes/`refToExcluded`/`variableUndefined`, glossary, ORCID/ISSN/DOI/CRediT/dates|
|`figureWordsShared / listCaptionMissing / listCaptionLonger`|Separate resource on `fileId`; add/shorten `listCaption`|
|`chapterStyleUnknown / partStyleMidChapter / chapterStyleBookSetting`|Fix id, `:::part{style}` above H1, book/trim keys out of `chapterStyles`|
|`gfmImageUnresolved / gfmInlineImage / unknownResourceId / unknown*Style / raggedTableGrid / undefinedFootnote / indexReadingMissing / videoWithout* / comic* / exercise*`|Register resource/style, fix `hiddenBy`, footnote, JP `yomi`, video poster/URL (`comics.md` §14, `playbooks.md` C7)|
|**Config, Contrast, Conformance & Print Preflight**||
|`contentInConfig / unknownConfigKey / unknownConfigValue / template* / frameDuplicate / frameStyleUnknown / frameAnchorUnknown / frameMinMax / groupFrame* / frameChainLoop / overflowTargetUnknown / labelStyleUnknown / calloutStyleExtends*`|Text→MD; fix typos, cycles, ids, `minHeight≤maxHeight`|
|`cjkGridClamped / fontFamilyStack / sideColumnPercentClamped / columnCountClamped / unknownNumberFormat / unknownNumerals`|Fit grid; single family; valid col/percent/format/numeral|
|`lowContrast / reversedText`|Raise contrast (composed checks decoration paint order)|
|`mixedPageSizes`|Pages ≠ `documentSizeMm` (ok for foldouts; else unify)|
|`reliefTrim / reliefFold`|Emboss/deboss past/near trim/fold (**critical/warning**) → inset/clear|
|`foldText`|Text crosses/nears fold/score → shift clear|
|`dieCutTrim / dieCutGutter / dieCutText / dieCutUnknown`|Clear trim/spine/cuts; define die in `dieCuts.shapes`|
|`lowImageResolution / declaredPixelsMismatch / rgbImage / cmykImageForeign / thinRule / smallProcessText / inkLimit / safeZone / nearTrim / overprintWhite`|Fix dpi/px/ICC, rules, 100%K small text, TAC, safe zone/bleed, no white overprint|
|`spotInk* / inkPressOrder / whiteInkOnWhite / platesJob / offPlate* / plateUndefined`|Define spot in palette/`print.inks`, align SVG spot names & plates|
|`pdfConformanceConflict / pdfaFormScript / pdfaTransparency / pdfaPlacedPdf / verapdf.* / missingGlyph / variableFontDefaultInstance / cffEmbeddedWhole`|Fix PDF/A+UA+X flags, transparency, embedded fonts in placed PDFs/SVG, subset, TrueType CJK|

## 4. Page-by-Page, Attribute & Print/Archival Checks

```bash
python3 scripts/compare_pages.py source.pdf /tmp/my-book.pdf --source-pages 23-40 --render-pages 1-18 --out /tmp/cmp --sheet --score /tmp/score.json --check
python3 scripts/compare_pages.py source.pdf --watch /tmp/pages --source-pages 23-26 --render-pages 12-15 --out /tmp/cmp --score /tmp/score.json > /tmp/cmp.log 2>&1 &
python3 scripts/port_audit.py source.pdf /tmp/port.pdf --source-pages 23-40 --port-pages 1-18 --json /tmp/audit.json --md /tmp/audit.md [--strict]
```
Inspect every page type (**every** composed ≥80 dpi): opener, heads/folios, margins/cols/grid, body/ink bold-italic, boxes, floats/tables, breaks (±1 p/ch); CJK/JP (kinsoku, punct, no 1-char runt, right-bound p.1=left, vert/furigana/bōten); comics (`comic_panels.py contact` + `check preset.json` + all editions @150 dpi).
- **Print/Archival**: `postext check my-book --preflight --json`; `inspectPrintPdf(bytes)` (`postext-pdf`) / `sandbox_run_viewer` `check`; `pdffonts out.pdf` (embedded; CFF=`CID Type 0C`; TrueType CJK), `pdfimages -list`, PyMuPDF `get_xobjects()`, 600 dpi crops. Archival: `postext pdf book --pdfa 2u --pdfua 1 --validate --json` (or `--pdfa 4 --pdfua 2 --formula-mathml associated --validate`; `verapdf`).

## 5. Sandbox WebMCP Catalog (27 Sandbox + 8 Site Tools)

`https://postext.dev/en/sandbox` exposes **27 consolidated `sandbox_*` tools** (+ **8 `site_*` tools** on every page) via `document.modelContext` & `window.postextWebMcp`:
```js
await page.waitForFunction(async () => (await window.postextWebMcp?.executeTool('sandbox_get_state', {}))?.ready);
const run = (n, a) => page.evaluate(([n, a]) => window.postextWebMcp.executeTool(n, a), [n, a]);
await run('sandbox_import', { format: 'postext', file: { base64: b64, fileName: 'my-book.postext' }, language: 'es' });
await run('sandbox_get_warnings', { scope: 'book' }); await run('sandbox_get_warnings', { scope: 'editions' });
await run('sandbox_render_page', { chapter: 3, page: 41, count: 2, width: 1200, format: 'jpeg' });
await run('sandbox_export', { format: 'pdf', scope: 'book', deliver: 'data' });
```
- **`sandbox_export` (15)**: `pdf,epub,html` (`htmlVersions`), `scorm,jats,bits,brf,pef,postext,docx` (`formatted|semantic|facsimile`, `embedFonts`), `idml` (`lines|spreads|images|fonts|text`), `cover` (`pdf|jpeg|png|webp|proof`), `ci,markdown,config` (`deliver:"data"`→base64; `book:{kind,id,language}`). **`sandbox_run_viewer` (6)**: `regenerate,print,check,download` (`pdf|epub|scorm|jats`), `play_video,stop_video`.
- **Multilingual / Safety tiers**: `sandbox_get_config/set_config` `scope:"all"|"edition"` + `layerOp` (`useGeneral|promote|useGeneralIn`); sync to `build_preset.py`.
- **Read-only (`readOnlyHint`, 9)**: `sandbox_get_state`, `sandbox_render_page`, `sandbox_render_diagram` (`png|svg`), `sandbox_inspect` (`pages|point|comic|formula`), `sandbox_read_text` (`read|search|article`), `sandbox_get_config` (`get|find|chapter_styles|language_defaults`), `sandbox_get_warnings` (`chapter|book|editions`), `sandbox_list_assets` (`resources|fonts|frame_styles|modules|glossary|cover`), `sandbox_list_books` (`books|designs|word_templates|preview_import`).
- **Reversible mutating (16)**: `sandbox_edit_text` (`edit|write|replace|select|set_article|normalize_gfm|move_text_to_markdown`), `sandbox_manage_chapters`, `sandbox_set_config`, `sandbox_manage_design` (`save|try|end_trial|apply|import|export|*_chapter_style|rename_item|remove_item|language_defaults|print_profile|save_layout_as_template`), `sandbox_edit_layout` (`merge_styles|*_module|frames_to_grid|edit_labels|apply_proposal`), `sandbox_undo` (`redo,textOnly`), `sandbox_set_view` (`viewer|panel|guides|finishes|configScope|goTo`), `sandbox_run_viewer`, `sandbox_save_resource` (`image|svg|table|video|score|diagram`), `sandbox_save_font` (`add|update_face|rename_family|set_metadata`), `sandbox_edit_glossary` (`save|delete|insert|import`), `sandbox_edit_cover` (`write_text|sheet_design|set_collection|text_box|*_profiles`), `sandbox_edit_comic`, `sandbox_manage_books`, `sandbox_export`, `sandbox_import` (`postext|idml|word_edits`).
- **Consequential (`consequentialHint`, 2)**: `sandbox_delete` (`chapter|resource|book|design|font|word_template`), `sandbox_replace_book` (`reset_to_original|import_word|import_chapters|replace_copy`).
- **Site (8)**: `site_get_context,site_search,site_read_page,site_open_page,site_list_recipes,site_open_recipe_in_sandbox,site_lookup_term,site_set_preferences`.

No browser? State so; deliver `.postext` + page images.

## 6. CI, JATS & BITS Verification

- **CI**: `postext check book/ --strict --offline` (`postext fonts book/` warms cache; commit open fonts), then GitHub Actions (or Sandbox *Export CI workflow…*):
  ```yaml
  - uses: drnachio/postext@v1.139.10   # pin exact version (@v1 = latest 1.x)
    with: { book: book/, command: check, args: --strict }
  - uses: drnachio/postext@v1.139.10
    with: { book: book/, command: build, args: --pdf out/book.pdf, previews: none }
  ```
  GitLab/Bitbucket/Azure: `ghcr.io/drnachio/postext:<version>-fonts`, `--report-format gitlab,junit --report-file a.json,b.xml --path-prefix book/`, `postext diff base/ book/ --images diff/pages --image-url "…" --comment gitlab|bitbucket|azure`.
- **JATS**: `postext check book/ --strict` → `postext jats book/ --profile pmc|scielo -o out/article.xml` (`--package pmc --with-pdf`; fix `jats.*`) → `xmllint --noout --dtdvalid "$(find jats-dtd -name 'JATS-journalpublishing1-4-mathml3.dtd')" out/article.xml` → PMC Style Checker + `--crossref deposit.xml`.
- **BITS**: ch.1 YAML (`isbn/eisbn,publisher,publishDate,edition,copyright,license`) + `:::part/bibliography/glossary/index` → `postext bits book/ -o out/book.xml` (`--package zip`; fix `bits.*`) → `xmllint --noout --dtdvalid bits-dtd/BITS-2-2-DTD/BITS-book2-2.dtd out/book.xml`.
