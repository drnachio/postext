# Postext Project Format, CLI & Programmatic API

Postext **project**: book (or chapterless design bundle) as folder or `.postext` zip (**Postext 1.149.0**, `configVersion: 29`).
**Layout**: `preset.json` (from `build_preset.py`), `chapters/<lang>/NN-slug.md` (book order), `cover.md` (or `localized.<lang>.coverMarkdown`), `resources/` (`.svg/.png/.jpg/.jpeg/.webp/.gif`, `.pdf/.ai` masters, `.tif/.tiff/.psd` `printFile`, `.mp4/.webm/.ogv/.mov`+poster, `.abc/.musicxml/.mei/.krn`), `fonts/` (`.ttf/.otf/.woff2` single faces; `.woff/.ttc` unsupported), `thumbnail.jpg`, `fingerprint.json` (`{"fingerprint":"<sha1>"}`). Ignored: `layouts*.json` (never edit), `build_preset.py`, `source/`, `work/`, `resources.json`.

## 1. `preset.json` (Manifest v2) & `preset_kit.py`

```jsonc
{"version":2,"configVersion":29,"id":"my-book","name":"My Book","description":"…",
 "locale":"es","locales":["es","en"],"openLocale":"es","default":false,"binding":"right",
 "thumbnail":"thumbnail.jpg","license":"CC BY 4.0","credits":"…","tags":["book"],"coverMarkdown":"cover.md",
 "design":{"parts":["page","text"]}, // ONLY in design bundles (chapters: []; §5)
 "view":{"canvasScope":"book"},      // "book"|"chapter" (>200 chapters force "chapter")
 "start":{"pageIndexOffset":57,"pageNumbering":{"startAt":58},"headings":{"h1":3}},
 "chapters":{"es":[{"title":"Luz","file":"chapters/es/01-luz.md"}]}, // or plain array
 "config":{/* PostextConfig — NEVER customFonts */},"resources":[],"fonts":[],"localized":{}}
```

- **`configVersion` (`29`; older/missing gets `migrateConfig` pins)**: ≤20 1.4–1.57 compat pins (<21 replaces localized keys whole) · 21 field-merge `localized.<lang>.config` (`mergeConfigLayers`) · 22 HTML Knuth–Plass · 23 `markdown.compat:'gfm'` · 24 `mermaid` · 25 `dot/d2/plantuml` · 26 `boxFirstIndent` & `article.fpage` · 27 `<math>` (`markdown.mathml`) · 28 diagram strokes · 29 trailing-space breaks (`markdown.trailingSpaceBreaks`) & `codeStyle.lineNumberColor` #666666.
- **Loader**: checks `version,id,name,chapters`, resource `id+typeId`, font `name+variants[{weight,file}]`, file existence (missing chapter/resource aborts; missing font→`fallback`; missing `pdfFile` drops master). Run `lint_project.py` for `kind/typeId/config`.
- **Chapters & front matter**: array order = book order; `title` UI-only (H1); breaks via `headings.levels[0].breakBefore`/heading style. Only ch.1 YAML (`title,subtitle,author,publishDate`, BITS, journal `article`) feeds placeholders/XMP/EPUB/HTML/JATS/BITS; later YAML warns.
- **Journal `article` YAML**: `type,journal{title,abbrev,issn{print,electronic},publisher,ids},volume,issue,fpage/elocation,lpage,doi,dates{received,revised,accepted,published},license,copyright,keywords,subjects,funding[],authors[{name,collab?,orcid,affiliations,corresponding,email,roles}]` (14 CRediT), `affiliations[{id,department,institution,city,country,ror}],translations{<lang>{title,abstract,keywords}}`. Placeholders: `{authors,affiliations,correspondence,doi,doiUrl,journal,journalAbbrev,volume,issue,pages,citation,received,accepted,published,license,keywords,articleType,translatedTitle.<lang>,translatedAbstract.<lang>,translatedKeywords.<lang>}`. Containers: `:::abstract,:::acknowledgments,:::data-availability,:::conflict,:::supplementary{href title}`. `numbering.scope:'auto'` numbers through article.
- **Partial ports & `start`**: name by layout (`00-cover.md`), `{startAt=N}` on first H1, unique ids (`fig-9-1`), merge via `postext join book/ part.postext --dry-run` (`joinBundleFiles`). `start` = `LayoutContinuation` minus `bookPageCount` (`pageIndexOffset` odd=verso, `pageNumbering,headings,part`, counters).

**`preset_kit.py` helpers**:
```python
mm(v) | pt(v) | em(v) | color(hex, palette_id=None, model="hex") | palette({id:(name,hex)})
place(anchor="page", edge="top-left", x=0, y=0, width?, height?, max_width?, unit="mm")
text_el(id_, content, placement, *, font, size, weight=400, italic=False, fill?, align?, valign?, overflow?, parity?, pages?, **extra)
rule_el(id_, placement, *, direction="horizontal", fill?, thickness=0.5) | box_el(id_, placement, *, fill?, border?, border_width?, radius?)
image_el(id_, resource_id, placement, *, fit?, slice_?, crop?, link?) | path_el(id_, d, placement, *, view_box?, fill?, stroke?, width?)
path_group_el(id_, view_box, paths, placement) | connector_el(id_, from_ref, to_ref, *, routing="straight", **extra) | cut_el(id_, die, placement?)
bitmap(project, id_, file, caption="", *, alt=None, **placement) | svg(project, id_, file, caption="", *, pdf_file?, alt?, **placement)  # project 1st; dims auto-read!
table(id_, rows, caption="", *, header_rows=1, **placement) | video/score/diagram(...) | chapters_from_dir(project,lang) | font_families(project) | diff_config_layers(a,b) | write_manifest(project,manifest)
```

## 2. Languages (`localized.<lang>`)

Lookup: exact → lang+script (`zh-TW`→`zh-Hant`; `zh-Hans`≠`zh-Hant`) → base → `manifest.locale` → first. Keep all editions in one manifest. Regional locale tags (e.g. `"ar-EG"`) go in `config.locale`; manifest `locales[]` keys match `chapters/<lang>/` folder names (e.g. `"ar"` or `"ar-EG"`).
- **`localized.<lang>.config`** (`≥21`): field-by-field merge (`defaults←config←override`); objects merge per key; `ColorValue/Dimension` replace whole; keyed arrays merge by `id` (`calloutStyles,headingStyles,chipStyles,colorPalette,resourceTypes`, template `frames`, `comics.cast`), `level` (`levels`), `name` (`customFonts`); `{"id":"x","$remove":true}` drops entry; other arrays replace whole; `null` restores default. Keep shared geometry/styles/logical sides (`start/end`) in `config`; override `locale`, script faces/sizes, hyphenation, labels, physical sides. Build via `preset_kit.diff_config_layers(config(primary), config(lang))` (JS: `mergeConfigLayers,diffConfigLayers,commonConfig,overridePaths`).
- **Other fields**: `name,description,coverMarkdown,view,start` (`{}` resets p.1), `resources[]` (merges by `id`: `caption,note,altText,table,file,pdfFile,printFile,poster,video,width,height,resolution,fileResolution`; changing `file/poster` drops shared `width/height/pdfFile/fileResolution` unless restated).

## 3. Resources (`resources[]`)

Cite `:ref{id="…"}` (float) or embed `::resource{id="…"}` (`here`). Common: `id,typeId` (`figure,table,video,example`), `kind,caption?,listCaption?` (`:::toc{of="…"}`), `note?` (`\\/\` breaks, `$math$`), `altText?,link?` (URL/`#anchor`), `printColor?,safeArea?,crop?` (`{x,y,width,height}` 0–1), `contour?` (`{threshold?,margin?,points?}`), `placement?,anchors?,avoid?,faces?`.

|Kind|Fields|
|---|---|
|`bitmap`|`file` (.png/.jpg/.jpeg/.webp/.gif), `width,height` (px, required), `resolution?` (ppi), `fileResolution?,printFile?` (.tif/.tiff/.psd PDF master)|
|`svg`|`file,width?,height?,pdfFile?` (1-p `.pdf`/PDF-compat `.ai` verbatim in PDF), `inlineFonts?:false`; live `<text>` auto-inlines `@font-face`|
|`table`|`table:{model:{headerRowCount,columnWidths,rows[][]},styleId?,direction?:'ltr'\|'rtl'}` (no `file`); cells: `content` (marks/`$math$`/`\n`/lists), `isHeader,align,verticalAlign,colSpan/rowSpan`+`hiddenBy:{row,col}`, `background,image:{resourceId,width}`|
|`video`|`poster,width,height`, `file?` (.mp4/.webm/.ogv/.mov), `video:{source:'youtube'\|'vimeo'\|'file',url?,format?,start?,end?,width?,height?,duration?,posterTime?,player?}` (poster+`videoStyle` QR in PDF; plays in HTML/Folio/EPUB; HLS `.m3u8`=poster+URL)|
|`score`|`file?` (.abc/.musicxml/.mei/.krn) or `score:{format,source,styleId?}`|
|`diagram`|`diagram:{format:'mermaid'\|'dot'\|'d2'\|'plantuml',source,theme?,nudge?:{[id]:{x,y}},reveal?:'steps'\|'none'}`|

- **`placement`**: `position:'auto'|'top'|'bottom'|'here'|'paragraph', span:'column'|'page'|'side', plate:bool|'content'|'trim'|'bleed'` (`trim/bleed`→`'plate'` suppresses headers), `pin:{page,column?,slot:'top'|'bottom'}` (`floatPinMissed`), `width` (0–1/Dim), `align:'left'|'center'|'right'|'start'|'end', columns` (≥1), `captionSide:true|'inside', rotate:'ccw'|'cw', shrink:'never'|'page'|'slot', minScale` (0.7), `captionMeasure:'slot'|'body', wrap:'none'|'left'|'right'|'start'|'end'|'contour', wrapGap, citingPage:bool`.
- **`ResourceAnchor`** (0–1): comics `id,x,y,head?:{x,y},face?:ResourceSafeArea`; `::label` `width?,align?:'start'|'center'|'end',verticalAlign?:'top'|'middle'|'bottom',rotate?,style?,writingMode?:'horizontal-tb'|'vertical-rl',overlap?:'check'|'allow',gutter?:'keep'|'cross',labelAt?:{x,y},leader?:bool|LeaderStyle`.

## 4. Fonts (`fonts[]`)

`{"name":"Adobe Garamond Pro","redistributable":false,"fallback":"EB Garamond","variants":[{"weight":400,"style":"normal","file":"fonts/AGaramondPro-Regular.woff2"}]}`
- Single faces only (`.ttf/.otf/.woff2`; split `.ttc` via `fonts.py split`). Never write `config.customFonts`.
- **Variable & colour**: variable TTF/OTF/WOFF2 work across canvas/HarfBuzz/HTML/PDF (`postext-pdf` embeds static instances); named presets via `config.fontVariations:[{name,family,instance?,axes?}]` (`fonts.py instance` only <1.134/large CJK). Colour fonts (`COLRv0/COLRv1/SVG/CBDT/sbix`) render natively.
- **Licensed & chain**: `redistributable:false` + open `fallback` ≤2% width (`fonts.py width`, `preset_kit.py pack --fallback "Licensed=Open"`; `pack/createBundle` strip files; `lint_project.py` rejects non-redistributable fallbacks). Chain: bundle `fonts[]`→`--font-dir`→cache→Google/Fontsource (`render.mjs` never fetches).

## 5. Design Files (`DESIGN_PARTS` & `BOOK_OWN_KEYS`)

Design bundle (`postext design book/ -o house.postext`): `chapters:[]`, `design:{parts:[...]}` + open fonts & ICC.
- **17 `DESIGN_PARTS`**: `page` (`page*,layout*,pageTemplates,dieCuts`), `writing` (`cjk,layout.writingMode,page.binding`), `colors` (`colorPalette,contrast`), `text` (`bodyText*,paragraphStyles,chipStyles,characterStyles,markStyles,codeStyle,math,footnotes,links,lineNumbers,citations,symbolFont,fontVariations`), `composition` (`bodyText.hyphenation.{minWordLength,leftMin,rightMin,capitalized,fewerHyphens,ladders,maxConsecutive,ladderPenalty,lastWord,lastWordPenalty},bodyText.hyphenateAcrossColumns,bodyText.{stacks,stackMinCharacters,stackPenalty,citationBreaks,citationBreakPenalty,operatorBreaks,operatorBreakPenalty,wordTies,wordTiePenalty},typography`), `headings` (`headings,headingStyles,toc,index,crossRefs`), `lists` (`unorderedLists,orderedLists`), `figures` (`captionStyle,tableStyle,tableStyles,diagramStyle,diagrams,diagramThemes,scoreStyle,scoreStyles,videoStyle,labelStyles`), `callouts` (`calloutStyles,frameLooks`), `exercises` (`exerciseStyles,exercises`), `comics` (`comics`), `running` (`header,footer`), `parts` (`parts`), `output` (`print,pdfGeneration,epubGeneration,braille,htmlViewer,canvasViewer,page.cutLines`), `folio` (`folio`), `cover` (`cover`), `advanced` (`page.baselineGrid`).
- **13 `BOOK_OWN_KEYS`** (never saved/applied): `locale,direction,numerals,resourceTypes,numbering,debug,checks,composedViewerLeaf,production,markdown,conditions,variables,glossary`.
- **Carried**: `customFonts,chapterStyles` (filtered to selected parts; cannot alter `BOOK_WIDE_KEYS`/`BOOK_PAGE_KEYS`: `sizePreset,width,height,dpi,cutLines,binding`). `--composition es|en-US|en-GB|fr|de|auto` (`COMPOSITION_CONVENTIONS,compositionConventionDesign`; omit on ports unless asked).

## 6. Opening, Serving & Git

- **Sandbox**: `preset_kit.py pack my-book --manifest-only` (<1 MB config); permalink `/<ui-locale>/sandbox#preset=<id>&lang=<locale>&view=canvas|pdf|folio|html|epub&chapter=<1-based>&page=<printed>`.
- **Dev/Git**: `preset_kit.py index <root>` + `POSTEXT_PRIVATE_PRESETS_DIR=/abs/root` (`apps/web/.env.local`). Commit `preset.json,chapters/,resources/`, open `fonts/`, CI; ignore `source/,work/,out/`, caches (`postext unpack book.postext -o book/`).

## 7. `postext` CLI Reference (24 Subcommands)

Inputs: `book.postext`, folder, `.md`. Exits: `0` ok, `1` err, `2` usage, `3` check/diff/Word-edit/diagram fail, or `pdf|html|epub|build` under `--strict`/`--fail-on` (outputs still written). Hash prefix `--page '#1'` / `--pages '#1'` is required for article-numbered or custom-labelled (`::::page{label=…}`) pages.
- **Global**: `--json --report-format json|github|sarif|gitlab|junit --report-file --path-prefix -q/--quiet --verbose --[no-]color -h/--help -v/--version`
- **Book opts** (all 20 except `import-docx,import-idml,join,unpack`): `-l/--locale -c/--chapters -s/--set PATH=VAL --preset article|whitepaper|paper|rfc|spec --design --design-parts --composition TAG|auto --config --markdown gfm|none --variant --when AXIS=VAL --var NAME=VAL --hyphenation-exceptions [LANG=]FILE --resources --fonts --name --font-dir --system-fonts --offline --cache-dir --threads N|auto`
- **Groups**: *F* (Fail, 1.146): `--strict` (exit 3 on any warning) `--fail-on LIST` (diagram problems `syntaxError,typeUnsupported,hairline…` or `diagram.syntaxError`, or any warning kind `unknownResourceId,missingFont,contrast.lowContrast…`); *V* (Variants): `--all-variants --variants --out-pattern -j/--jobs`; *P* (PDF): `--accessible --color-space rgb|cmyk|grayscale --pdfx none|x1a|x4 --pdfa none|1b|1a|2b|2u|2a|3b|3u|3a|4|4f --pdfua none|1|2 --formula-mathml auto|associated|structure|none --validate --profile --die-line page|none --[no-]outlines --page-negative`; *H* (HTML): `--mode single|multi --assets embed|folder`; *E* (EPUB): `--layout fixed|reflowable --cover --optimize-images --max-image-side --image-quality 1-100 --convert-webp --marketplace com|co.uk|de|…`; *K* (Keys): `--exercise-keys embed|omit --answer-key`; *I* (Img): `-f/--format png|jpeg|webp --dpi --quality 1-100 --print-preview`.

|Cmd|Own Options|
|---|---|
|`pdf`|`-o --review-conditions`, *P,V,F*|
|`html`|`-o --switcher --review-conditions`, *H,K,V,F*|
|`epub`|`-o`, *E,K,V,F*|
|`cover`|`-o --print-version --sheet cover\|jacket\|endpaper-front\|endpaper-back --zone front\|back\|spine\|flapFront\|flapBack\|sheet --guides --bleed-guide`, *P,I*|
|`image`|`-p/--page N\|#N -o`, *I*|
|`images`|`-o -p/--pages LIST --pattern -j/--jobs`, *I*|
|`diagram`|`-o -f svg\|pdf\|png\|webp\|jpeg --id --index --all --lang mermaid\|dot\|d2\|plantuml --width column\|page\|LEN\|N% --fit column\|natural --theme --nudge ID:X,Y --pad --background transparent\|paper\|COLOR --svg-fonts embed\|none --dpi --quality 1-100 --pattern --check-only --strict --fail-on -w/--watch --color-space --profile --accessible`|
|`docx`|`-o --variant semantic\|formatted\|facsimile --[no-]embed-fonts`|
|`jats`|`-o --tag-set publishing\|archiving\|authoring --jats-version 1.4\|1.3 --profile none\|pmc\|scielo --math mathml+tex\|mathml\|tex --references both\|element\|mixed --figures original\|png\|tiff --package zip\|pmc\|meca --with-pdf --crossref --depositor-name --depositor-email --registrant --resource-url`, *V*|
|`bits`|`-o --bits-version 2.2\|2.1 --math --references --figures --package zip --with-pdf`, *V*|
|`brf`|`-o --code auto\|ueb\|es\|fr --grade 1\|2 --cells --lines --math-code nemeth\|latex --format brf\|pef`|
|`idml`|`-o --images embed\|link --lines keep\|reflow --text thread\|frames --spreads facing\|single --fonts --conditions all\|active`|
|`import-docx`|`-n/--dry-run --resources -o -t/--template --[no-]split -l/--locale --config --name --report --[no-]auto-thumbnail`|
|`import-idml`|`-o --document --layout auto\|pages\|flow --links --name -l/--locale --hidden --pasteboard --non-printing --conditions when\|visible\|all --changes accept\|reject --[no-]masters --report --[no-]auto-thumbnail --font-dir --offline --cache-dir`|
|`join`|`--chapters` (`add[:N\|@K],replace[:N\|@K],skip`) `--rename OLD=NEW -l/--locale -n/--dry-run -o`|
|`pack`|`-o --id --description --thumbnail --[no-]auto-thumbnail` *(keeps all fonts; use `preset_kit.py pack` to omit non-redistributable)*|
|`design`|`-o --parts --design-name --id --description`|
|`unpack`|`-o --force`|
|`config`|`--json-schema` (no input) or `--effective [book]` (book opts; none = defaults + `--config`/`--set`), `--section KEY[.path] -o` — schema/resolved settings as JSON|
|`info`|`--pages`|
|`check`|`--strict --fail-on --preflight --all-variants`|
|`fonts`|`--weights --cache-dir`|
|`diff`|`--images --max-images --summary --image-url --title --comment gitlab\|bitbucket\|azure --artifacts-url --fail-on-change --all-variants --variants`, *I* (72 dpi)|
|`build`|`--pdf --html --epub --images --docx --docx-variant --[no-]docx-fonts --idml --idml-{images,lines,text,spreads,fonts,conditions} --jats --jats-{tag-set,version,profile,math,references,figures,package} --bits --bits-{version,math,references,figures,package} --brf --braille-{code,grade,cells,lines,math} -p/--pages --pattern -j/--jobs -w/--watch`, *V,P,H,E,K,I,F*|

## 8. Programmatic APIs & Ecosystem

- **`postext/bundle`**: `openBundle,createBundle,buildBundle,buildBundleParallel,layOutChapter,createBundleLayoutCache,loadBundleFonts,registerBundleImages,bundleImageUrl,bundleVideoUrl,bundleResourceBytes,bundlePreviewBytes,bundleFontProvider,bundleSvgFontProvider,createDesignBundle,openDesignBundle,joinBundleFiles`. Flow: `b = await openBundle(bytes,{locale:'es'})` → `loadBundleFonts(b,{measure:'harfbuzz',harfbuzzWasm,fallback})` → `registerBundleImages(b)` → `renderToPdf(buildBundle(b,{layoutCache:createBundleLayoutCache()}), {fontProvider:bundleFontProvider(b,{decodeWoff2:decompressWoff2,fallback}), resourceBytes:bundleResourceBytes(b)})`.
- **`createBundle`**: `name,locale,chapters,config,resources,files,localized?,sharedConfig?,coverMarkdown?,design?,start?,canvasScope?,thumbnail?,mtime:new Date(1980,0,1)`; strips `redistributable:false`.
- **`postext` subpaths**: `postext` (`buildDocument,renderPage,renderPageToCanvas,renderToHtml,prepareFonts,extractDesign,applyDesign,mergeConfigLayers,diffConfigLayers,commonConfig,overridePaths,mathMLToTex,normalizeGfm,COMPOSITION_CONVENTIONS,crossrefDeposit`), `postext/schema` (`CONFIG_SCHEMA,CONFIG_SCHEMA_VERSION,CONFIG_SECTIONS,effectiveConfig,configSchemaUrl`), `postext/{bundle,braille,jats,word,annotate,review,production,shaping,geometry,writer,react,worker}` (+`worker/entry`).
- **Ecosystem**: `postext-pdf` (`renderToPdf,decompressWoff2,inspectPrintPdf`, PDF/X/A/UA, CMYK, spots, die-lines, colour/var fonts, `/worker`), `postext-epub` (EPUB 3 fixed/reflow, image opt, KDP, `/worker`), `postext-scorm` (1.2/2004 — `exercises.digital.keys:"omit"` warns `unsupported`, LMS needs keys), `postext-idml` (`./export,./import,./read`), `postext-folio` (3D), `postext-viewer` (`./react,./markdown,./editor,./editor/react,./styles.css`), `postext-citeproc/register` (CSL/BibTeX), `postext-python` (`pip install postext`), `postext-rust` (`cargo add postext`).
