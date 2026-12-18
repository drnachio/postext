# Postext Config — Specialized Subsystems (`configVersion: 27`, v1.139.10)

Schema for specialized `PostextConfig` subsystems. **Notation**: `D`=Dimension, `C`=ColorValue, `b`=boolean, `n`=number, `s`=string; optional unless `!`; `=v` default (`T`/`F`=true/false); `a,b:T` shared type/default; bare lowercase/kebab union tokens = string literals (quotes for empty/punct/caps). Shared primitives (`Dimension`, `ColorValue`, `PageMargins`, `TextAlignKeyword`, `FigureStyle`, `CjkWordBreak`) live in core references.

## exercises & exerciseStyles
`exercises` & `exerciseStyles[]` (first=default; built-in `exercise` if omitted; `:::exercise{style="id"}`).
```ts
ExercisesConfig {
edition:student|teacher=student;solutions:ExerciseSolutionsConfig;seed:n=1; // teacher prints answers in slot in answers.color; solutions overridden by exerciseStyles[]; seed=shuffle PRNG
digital:ExerciseAssessmentConfig & {interactive,persist:b=T;check:button|instant=button;keys:embed|omit=embed;passingScore:n=0}; // persist=browser storage; instant ignores maxChecks; omit strips keys/solutions for server/LMS; passingScore=% SCORM pass/fail (0=none)
}
ExerciseAssessmentConfig {maxChecks,maxResets:n=0;reset:b=T;showSolution:always|afterCheck|noChecksLeft|never=always} // 0=unlimited; maxResets+1 attempts; showing ends attempt if maxChecks>0
ExerciseSolutionsConfig {placement:none|after|inverted|chapterEnd|directive=none;box,heading:s;layout:key|full=full} // digital keeps unless keys:omit; box=calloutStyles id; heading localized; key=answers only
ExerciseStyleConfig {
id!:s;name,extends,box:s; // box=calloutStyles id (def inline)
number:ExerciseNumberStyle;instruction:ExerciseInstructionStyle;options:ExerciseOptionsStyle;blank:ExerciseBlankStyle;trueFalse:ExerciseTrueFalseStyle;match:ExerciseMatchStyle;bank:ExerciseBankStyle;area:ExerciseAreaStyle;grid:ExerciseGridStyle;arithmetic:ExerciseArithmeticStyle;level:ExerciseLevelStyle;icons:Record<s,ExerciseIcon>; // fence icon="name"
answers:ExerciseAnswersStyle;solutions:ExerciseSolutionsConfig;digital:ExerciseDigitalStyle;marginTop,marginBottom:D=1em;itemSpacing:D=0.25em;
}
ExerciseNumberStyle {show:b=T;label:b|s=F;shape:none|disc|square|rounded=none;color,background:C;fontFamily:s;fontSize:D=1em;fontWeight:n=700;suffix:s='.';template:s='{n}';resetOn:ResourceCounterReset=h1;counter:s=exercise;format:ResourceCounterFormat=decimal} // label T=localized; color white on shape else main, bg=main; fontSize em of instruction; shaped has no suffix
ExerciseInstructionStyle {bold:b=T;italic:b;color:C;fontFamily:s;fontSize:D}
ExerciseOptionsStyle {labels:ResourceCounterFormat|none;prefix:s='';suffix:s=')';marker:none|box|circle=none;layout:stack|row=stack;columns:n;shuffle,bracket:b=F;indent:D=1em} // labels locale: alpha-lower (zh alpha-upper, ja katakana, ar abjad); suffix zh '.', ja ''; bracket=CJK stem （　）
ExerciseBlankStyle {look:line|dots|box|none=line;width:answer|longest|D=longest;extra:D=1.5em;minWidth:D=3em;color:C;weight:D=0.6pt}
ExerciseTrueFalseStyle {labels:[s,s];look:boxes|bracket=boxes;place:end|start=end}
ExerciseMatchStyle {look:dots|letters=dots;gap:D=4em;dotSize:D=0.35em;color:C}
ExerciseBankStyle {box:s;order:shuffle|alpha|written=shuffle;separator:s='    '}
ExerciseAreaStyle {kind:lines|dots|grid|seyes|tianzige|box|none=lines;lines:n=3;spacing:D;color:C;weight:D=0.5pt}
ExerciseGridStyle {cell:D=1.6em;fontFamily:s;fontSize,ruleWidth:D;color,rule,blocked:C;uppercase:b=T}
ExerciseArithmeticStyle {division:bracket|potence|inline;columns:n=4;partialProducts:b=T;working:products|remainders} // division locale: en/zh/ja/hi bracket, es/fr/it/pt potence, de inline; working es/ca/it remainders
ExerciseLevelStyle {glyph:s='●';empty:s='○';max:n=3;color:C}
ExerciseIcon {resourceId,glyph,fontFamily,alt:s;color:C;size:n=0.75} // em of instruction
ExerciseAnswersStyle {color:C;fontFamily:s;italic:b} // def magenta-red
ExerciseDigitalStyle extends ExerciseAssessmentConfig {correctColor,wrongColor:C} // green/red
```

## resourceTypes & numbering
`resourceTypes[]`, `numbering`, `layout.wrap` (`TextWrapConfig`).
```ts
NumberingConfig {scope:auto|chapter|document=auto} // auto: document if frontmatter has article else chapter
ResourceCounterFormat = decimal|roman-lower|roman-upper|alpha-lower|alpha-upper|EastAsianNumeralStyle|ArabicNumeralStyle|CyrillicNumeralStyle
ResourceCounterReset = never|h1|h2|h3|h4|h5|h6
ResourceType {id!,name!,shortLabel!,captionPrefix!,numberingTemplate!:s;namePlural:s;resetOn!:ResourceCounterReset;counterFormat!:ResourceCounterFormat;defaultPlacement:ResourcePlacement;captionStyle:CaptionStyleConfig;snapToGrid:b=T;snapTopToGrid:b=F} // numberingTemplate '{h1}.{n}','{h1:A}.{n}','{n:i}' or '' (unnumbered); counterFormat accepts list/page aliases; snap* inline (here) only
ResourcePlacement {
position:auto|top|bottom|here|paragraph=auto;span:column|page|side=column;rotate:ccw|cw;width:n|D; // here=at ::resource; paragraph=after first citing para; side needs layout.sideColumnRole:floats; rotate=page-span float (ignored here); width 0..1 or mm/cm/in/pt (px/em/rem ignored)
align:left|center|right|start|end=left;columns:n=1;captionSide:b|inside;plate:b|content|trim|bleed=F; // columns=multi-col span:column; captionSide T=side col, inside=beside picture (def width 0.5); plate T=content, trim/bleed use plate role
shrink:never|page|slot;minScale:n=0.7;captionMeasure:slot|body=slot;wrap:none|left|right|start|end|contour=none;wrapGap:D;citingPage:b=F;pin:ResourcePin; // shrink pictures only (type→layout.floatShrink→never); contour=Resource.contour, gap=layout.wrap.gap→1 lh; citingPage type→layout.floatsAtCitingPage; pin paged only
}
ResourcePin {page!:n;column:n;slot!:top|bottom} // page offset from citing page (0=same)
TextWrapConfig {gap:D;minTextWidth:D|n=12em;minLinesBeside:n=2;defaultWidth:n=0.45}
```
**Traps**: `numbering.scope` affects only built-in `{h1}.{n}`/`{h1}-{n}` (`resetOn:h1`). `plate:bleed` clamps to trim w/o `page.cutLines`. `wrap` ignored on page-span, multi-column, rotated, vertical-text layouts.

## tableStyle, tableStyles & captionStyle
`tableStyle`, `tableStyles[]` (`Resource.table.styleId`, inherits `tableStyle`), `captionStyle`.
```ts
TableStyleConfig {
bodyFontFamily,headerFontFamily,continuesMarker:s;figureStyle:FigureStyle;bodyFontSize,headerFontSize:D;bodyColor,headerColor,borderColor,headerBackground,bodyBackground,bodyAlternateBackground:C; // bg: light grey / white / zebra #f2f2f2
headerBold,headerBackgroundEnabled,borders,splitInline,continuesMarkerEnabled:b=T;headerItalic,bodyBackgroundEnabled,bodyAlternateBackgroundEnabled,groupRules,hyphenation:b=F; // splitInline applies overflow to position:here; hyphenation=optimal breaker in cells
headerLetterSpacing,borderRadius:D=0;headerTextTransform:none|uppercase=none;borderWidth:D=0.75pt;cellPadding:D=0.375em;rules:grid|horizontal|outer|none|booktabs=grid; // borderWidth ignored by booktabs
heavyRuleWidth:D=0.08em;lightRuleWidth:D=0.05em;spanRuleWidth:D=0.03em;spanRules:trimmed|full|none=trimmed;spanRuleTrim:D=0.5em; // booktabs em of body
continuedFootRule:bottom|light|none=light;overflow:split|clip|hide=split;continuedSuffix:s='(cont.)'; // continuesMarker localized
}
NamedTableStyleConfig extends TableStyleConfig {id!:s;name:s}
CaptionStyleConfig {
fontFamily:s;figureStyle:FigureStyle;fontSize,lineHeight:D;color,labelColor,background:C;align:TextAlignKeyword=left;hyphenation,labelItalic,descriptionItalic,backgroundEnabled:b=F;labelBold:b=T;
gap:D=0.75em;position:above|below=below;padding:D=0.35em;note:CaptionNoteStyleConfig;labelNumberGap:s='\u00A0';labelSeparator:s='. ';labelLine:inline|own=inline;labelAlign:left|center|right; // CJK ''/'　'; own=numbered label on own line (no separator); labelAlign def align
}
CaptionNoteStyleConfig {fontSize,lineHeight:D;color:C;italic,hyphenation:b=F;gap:D=0.35em;align:TextAlignKeyword=left} // size=0.85*caption
```

## diagramStyle, diagrams & diagramThemes
`diagramStyle` (`kind:svg`), `diagrams` (code fences & `kind:diagram`), `diagramThemes[]`.
```ts
DiagramStyleConfig {singleInk:b=F;inkColor:C;inlineFonts:b=T} // singleInk remaps SVG luminance; inlineFonts embeds @font-face
DiagramTypeName = flowchart|sequence|state|class|er|pie|xychart|quadrant|gantt|timeline|mindmap|gitgraph|journey
DiagramFontConfig {family:s;size,labelSize,titleSize:D;weight,titleWeight:n} // body|mono|name; size=em body
DiagramNodeConfig {fill:C|none;stroke,textColor:C;strokeWidth,radius,paddingX,paddingY,maxWidth:D;shadow,dash:b}
DiagramEdgeConfig {color,textColor:C;width,cornerRadius,capSize:D;routing:orthogonal|spline|straight;arrowHead:filled|open|line;labelBackground:C|none}
DiagramGroupConfig {fill:C|none;stroke,textColor:C;strokeWidth,padding,radius:D;dash:b;titleAlign:left|center}
DiagramNoteConfig {fill:C|none;stroke,textColor:C}
DiagramSpacingConfig {node,rank:D}
DiagramStyleLayer {font:DiagramFontConfig;node:DiagramNodeConfig;edge:DiagramEdgeConfig;group:DiagramGroupConfig;note:DiagramNoteConfig;spacing:DiagramSpacingConfig;textColor:C;background:C|none=none;palette:C[]}
DiagramClassConfig {id!:s;name:s;node:Pick<DiagramNodeConfig,'fill'|'stroke'|'strokeWidth'|'textColor'|'dash'> & {fontWeight:n};edge:Pick<DiagramEdgeConfig,'color'|'width'> & {dash:b}} // Mermaid classDef / :::name / class A name
DiagramThemeConfig extends DiagramStyleLayer {id!:s;name:s;extends:s=book;sketch:b;grid:{color:C;step:D};classes:DiagramClassConfig[];types:Partial<Record<DiagramTypeName,DiagramStyleLayer>>;sourceStyles:classes|ignore|honour} // book, classic, ink, blueprint, sketch, mermaid-default…
DiagramsConfig extends DiagramStyleLayer {
enabled:b=T;inputs:(mermaid|dot|d2|plantuml)[]=[mermaid,dot,d2,plantuml];theme:s=book;resourceType:s=figure; // dot=dot/graphviz; plantuml=plantuml/puml
fit:column|natural=column;minScale:n=0.75;align:left|center|right=center;classes:DiagramClassConfig[];types:Partial<Record<DiagramTypeName,DiagramStyleLayer>>;
sourceStyles:classes|ignore|honour=classes;print:{minStrokeWidth:D=0.25pt;minTextSize:D=6pt};stepReveal:b=F; // sourceStyles drops raw colors w/ warning; print=hairline/textTooSmall warnings; stepReveal=HTML sequence step-through (fence reveal=steps|none)
}
```
- **Traps (schema rejects)**: `diagrams.classes` and `diagramThemes` are ARRAYS of `{id,…}` (never `{name:{…}}` maps); font settings live under `diagrams.font.{family,size,…}` (no `diagrams.fontFamily`/`fontSize`); class colours go in `node`/`edge` (`{"id":"warn","node":{"fill":{"hex":"#fde2e2","model":"hex"},"stroke":{"hex":"#b42318","model":"hex"}},"edge":{"color":{"hex":"#b42318","model":"hex"},"dash":true}}`); colours are `ColorValue` objects or `"none"` where allowed.
- **Check**: `postext config --json-schema --section diagrams` (shapes incl. `$defs`), `postext config --effective my-book --section diagrams` (theme layer + defaults resolved: `font.family` body face, `node.strokeWidth` 0.6pt…).

## scoreStyle & scoreStyles
`scoreStyle` & `scoreStyles[]` (`style="id"` on `abc`/`musicxml`/`mei`/`humdrum` fences).
```ts
ScoreStyleConfig {enabled:b=T;staffSize:D=6mm;musicFont:'Bravura'|'Leland'|'Petaluma'|'Leipzig'|'Gootville'='Bravura';textFont:s;spacing,minSystemsAtBreak:n=1;barNumbers:none|system|every=system;systemGap:D=3mm;marginTop,marginBottom:D=6pt;color:C}
NamedScoreStyleConfig extends Omit<ScoreStyleConfig,'enabled'> {id!:s;name:s}
```

## videoStyle
`videoStyle` for `kind:video` (`youtube`, `vimeo`, self-hosted `file`/HLS). Overlay positions (`center|top-left|top|top-right|left|right|bottom-left|bottom|bottom-right`) are physical (never RTL-mirrored).
```ts
VideoStyleConfig {playMark:VideoPlayMarkConfig;qr:VideoQrConfig;linkPoster:b=T;html:player|poster=player;player:VideoPlayerOptions}
VideoPlayMarkConfig {enabled:b=T;shape:circle|rounded|triangle=circle;position:VideoOverlayPosition=center;size:D=12mm;inset:D=4mm;color,background:C;backgroundOpacity:n=0.9} // size<=40% shorter side
VideoQrConfig {enabled:b=T;position:VideoOverlayPosition=bottom-right;size:D=18mm;inset:D=3mm;errorCorrection:'L'|'M'|'Q'|'H'='M';quietZone:n=2;color,background:C;radius:D=1mm} // warns videoWithoutUrl if no url; size<=45% shorter side
VideoPlayerOptions {controls,download,fullscreen,playbackRate,pictureInPicture,remotePlayback,exclusive,privacy:b=T;autoplay,muted,loop:b=F;preload:none|metadata|auto=metadata} // download/preload HTML5 only; autoplay forces mute; exclusive=F concurrent living-page loops; privacy=youtube-nocookie/Vimeo dnt=1
```

## math
```ts
MathConfig {
enabled,indentAfterDisplay,snapToGrid:b=T;keepWithLeadIn,snapTopToGrid:b=F;fontSizeScale:n=1.0;color:C;marginTop,marginBottom:D=0.8em; // scale 0.5–2.0; margin=min gap when snapToGrid:T; in-para $$ always flush
equationNumbering:EquationNumberingConfig;macros:Record<s,s>;output:{html,epub:'mathml+svg'|mathml|svg='mathml+svg'};altText:speech|tex|none=tex;speech:MathSpeechConfig; // macros \newcommand (#1..#9)
}
EquationNumberingConfig {enabled:b=T;numberingTemplate:s='{n}';resetOn:ResourceCounterReset=never;counterFormat:ResourceCounterFormat=decimal;format:s='({n})'} // numbers \label{eq:x} (\tag{} uncounted; \nonumber/\notag skips); \ref bare
MathSpeechConfig {style:clearspeak|mathspeak=clearspeak;locale:s} // clearspeak en-only
```

## footnotes
```ts
FootnotesConfig {
placement:column|chapterEnd|spread=column;numbering:chapter|document|page|column|spread=chapter;numberFormat:s=decimal;symbols:s[]; // spread=vert JLReq sidenotes (warns→column horiz); page/col/spread→chapter w/ chapterEnd; symbols=['*','†','‡','§','‖','¶'] (ru:['*']) doubled/tripled
markerPosition,noteNumberPosition:auto|superscript|inline|side|right=auto;markerSize:D=1em;markerTemplate:s='{n}';chapterEndAlign:foot|text=foot; // auto=inline for circled-decimal else superscript; side 0.6em, right 0.7em; ignored by superscript
fontSize:D=0.8em;lineHeight:D=1.25em;color:C;textAlign:TextAlignKeyword;wordBreak:CjkWordBreak; // fontSize body em; lh note em
hangingIndent,firstLineIndent,spaceBetween:D=0;numberGap:en|em=en;spaceAbove:D=0.5em;spaceBelowRule:D=0.4em;separator:FootnoteSeparatorConfig; // hanging wins; ru firstLine=1.5em
}
FootnoteSeparatorConfig {enabled:b=T;width:n=0.3;lineWidth:D=0.5pt;color:C} // F keeps space
```
**Traps**: Many Google/Fontsource Latin fonts lack `‡`/`‖`. `ja` (vert: `chapterEnd`, `markerPosition:right`, `numberGap:em`) & Russian/East-Slavic Cyrillic (`page`, `['*']`, `firstLineIndent:1.5em`) supply locale defaults.

## crossRefs
```ts
CrossRefsConfig {chapter,section,page:s;defaultStyle:default|number|title|page=default;breakLabels:b=T} // :ref without style=; {n} templates localized ("chapter {n}","section {n}","p. {n}"); numbered→label+num, unnumbered→title, anchor→text; breakLabels word-only (numbered/page never break)
```

## citations
```ts
CitationsConfig {
style:s=apa;customStyle,locale:s;link,collapseRanges,hyphenateNames:b=T;marker:style|brackets|parentheses|superscript|corner=style;notes:footnote|warichu=footnote;numbering:book|chapter=book; // bundled CSL id or custom (XML in customStyle); corner=〔1〕; hyphenateNames=F keeps capitalized author names intact; warichu=CJK 夹注
bibliography:{title:s;scope:book|chapter=book;auto:b=T;fontSize:D=0.9em;lineHeight,labelWidth:D;hangingIndent:D=2em;entrySpacing:D=0.3em;labelAlign:left|right=left;doi:link|text|hide=link;includeUncited,groupByLanguage:b=F}; // title localized (''=none); groupByLanguage CJK first
}
```

## links
Print mode applies to `http:`/`https:` only (`mailto:`/`tel:`/internal unaffected); `style` is paint-only (no reflow; citations unstyled).
```ts
LinksConfig {print:none|inline|notes=none;show:url|qr|both=url;urlDisplay:full|short=full;repeat:every|first=every;visibleUrls:skip|note=skip;qr:LinkQrConfig;style:LinkStyleConfig} // visibleUrls noted when show:qr|both
LinkQrConfig {size:D=15mm;errorCorrection:'L'|'M'|'Q'|'H'='M';quietZone:n=1;color:C;side:start|end=end;gap:D=1em}
LinkStyleConfig {color,underlineColor:C;underline:none|solid|dotted|dashed=none;outputs:(canvas|folio|pdf|html|epub|scorm)[]=[html,epub,scorm]}
```

## index
```ts
IndexConfig { // :::index
fontFamily,locale:s;fontSize,lineHeight:D;fontWeight:n;color:C;indent:D=1em;turnoverIndent:D=2em;entrySpacing:D=0;
separator,locatorSeparator:s=', ';rangeSeparator:s='–';mergeRanges:b=T;rangeFormat:full|chicago=full; // ar '، '; 234–237 vs 234–37
main:{bold:b=T;italic:b};see:{label,alsoLabel,separator:s;italic:b};groupBy:auto|letter|pinyin|stroke|gojuon|kana|none=auto;groups:IndexGroupsConfig;ignoreArticle:b; // see localized (italic F in Arabic); zh-Hans→pinyin, zh-Hant→stroke, ja→gojuon; ignoreArticle=Arabic ال/ٱل (T in ar/ar-*)
}
IndexGroupsConfig {enabled:b=T;fontFamily,symbolsLabel:s;fontSize,marginTop:D;fontWeight:n=700;italic:b;color:C;splitMinEntries:n=2;numbersLabel:s='0–9'} // marginTop=1 body lh
```
**Trap**: Japanese (`gojuon`/`kana`) sorts by `yomi`/`reading`→kana ruby→`sort`; kanji w/o reading warns `indexReadingMissing`.

## conditions & variables
Drives `:::when`, `:when[…]{…}`, `when="…"`, `:var{name}`, `{var.name}`.
```ts
ConditionsConfig {axes:Record<s,ConditionAxisConfig>;variants:Record<s,Record<s,s>>;active:s|Record<s,s>;output:pdf|canvas|html|epub=pdf;review:b|plain=F} // output & locale built-in; canvas matches pdf+print, html/epub screen; review T=colored+struck, plain=unmarked (IDML)
ConditionAxisConfig {values!:s[];default,color,label:s;labels:Record<s,s>} // def=values[0], label=axis key
VariablesConfig = Record<s,s|VariableByAxis> // Markdown text values
VariableByAxis {$by!:s;$default:s;[value:s]:s|undefined}
```

## glossary
Entries in `:::terms`, uses `:gls{id}`, lists `:::glossary{list=…}`.
```ts
GlossaryConfig {firstUse:GlossaryFirstUseConfig;checks:GlossaryChecksConfig;margin:GlossaryMarginConfig;link:first|all|none=first;onlyUsed,boldHeadword:b=T;separator:s='\u2002';pagesSeparator:s=', ';paragraphStyle:s;lists:Record<s,GlossaryListConfig>} // lists: main, abbreviations, symbols, custom
GlossaryFirstUseConfig {scope:book|chapter|none=book;form:long-short|short-long|long|short=long-short;italic:b=F}
GlossaryChecksConfig {unmarkedUse:b=F} // warns glossaryUnmarkedUse
GlossaryMarginConfig {enabled:b=F;use:first|firstPerChapter|every=first;side:outer|inner|left|right=outer;paragraphStyle:s;headword:b=T;gap:D=4mm;width:D;spacing:D=0.5em;maxLines:n=8;fallback:footnote|none=footnote} // sideColumnRole:floats wins; def 80% body ragged bold headword; width=margin-2*gap; spacing note em; both fallbacks warn glossaryMarginUnplaced
GlossaryListConfig {sort:alphabetical|definition;pages:b=T} // symbols def definition
```

## customFonts & fontVariations
```ts
CustomFontFamily {name!:s;variants!:CustomFontVariant[];redistributable:b=T;fallback:s} // F drops binaries on export
CustomFontVariant {weight!:n;style!:normal|italic;fileId!:s;format!:woff2|woff|ttf|otf;fileName:s} // weight 100..900
FontVariationFamily {name!,family!:s;instance:s;axes:Record<s,n>} // variable-font alias; instance keeps wght/opsz dynamic, axes pins
```

## epubGeneration
Ignored by layout; read by `renderToEpub`.
```ts
EpubGenerationConfig {images:EpubImagesConfig;delivery:EpubDeliveryConfig}
EpubImagesConfig {optimize,convertWebp:b=F;maxLongSide:n=2048;quality:n=82} // keeps original if smaller; skips GIF/SVG; 0=no resize; convertWebp WebP→JPEG/PNG for Kindle (applies even if optimize:F)
EpubDeliveryConfig {report:b=T;marketplace:com|ca|'com.br'|'com.mx'|'co.uk'|de|fr|es|it|nl|in|'co.jp'|'com.au'=com;ratePerMb:n;royaltyRate:n=0.7;vatRate,warnAboveMb:n=0;listPrices:n[]=[2.99,4.99,9.99,12.99];heaviest:n=10} // $0.15/MB
```

## htmlViewer, canvasViewer & composedViewerLeaf
```ts
HtmlViewerConfig {maxCharsPerLine:n=70;columnGap:n=50;optimalLineBreaking:b=T;overrides:Omit<PostextConfig,'htmlViewer'>} // px; F=greedy; overrides=screen-only (objects recursive, levels[] by level, other arrays replace)
CanvasViewerConfig {pageGap,rowGap:n=24} // screen px 0..200 (0=touching)
ComposedViewerLeafConfig {width!,height!:D;margins:PageMargins} // host-injected only (never saved)
```

## debug
Editor/canvas aids only; never painted in outputs.
```ts
DebugConfig {cursorSync,selectionSync:SyncIndicatorConfig;looseLineHighlight:LooseLineHighlightConfig;pageNegative:{enabled!:b=F};warnings:WarningsToggleConfig;fitMarks:all|problems|none=problems;fitMarksMinScale:n=1} // cursorSync {enabled:T,color:#2563eb}; selectionSync {enabled:T,color:#fde04780}; looseLineHighlight {enabled:F,color:#ff000040,threshold:3}
SyncIndicatorConfig {enabled!:b;color:C}
LooseLineHighlightConfig {enabled!:b;color:C;threshold:n=3} // justified space multiplier
WarningsToggleConfig {missingFont,looseLines,headingHierarchy,designIssues:b=T;consecutiveHeadings,listAfterHeading:b=F}
```

## pdfGeneration Conformance & Archiving
Fields on `PdfGenerationConfig` (`pdfGeneration.conformance`, `pdfGeneration.archive`, `pdfGeneration.formulaMathML`), alongside `print.standard` (PDF/X).
```ts
PdfConformance = pdfa-1b|pdfa-1a|pdfa-2b|pdfa-2u|pdfa-2a|pdfa-3b|pdfa-3u|pdfa-3a|pdfa-4|pdfa-4f|pdfua-1|pdfua-2
PdfArchiveConfig {onConflict:fix|error=fix;attach:(source|config|data)[]=[]} // fix strips/flattens+warns; source=MD, config=JSON, data=CSVs
PdfFormulaMathML = auto|associated|structure|none // =auto
```
**Standards & traps**: `pdfa-1*`=PDF 1.4 (no transparency/attachments); `pdfa-2*`/`3*`=PDF 1.7 (`b` appearance, `u` Unicode, `a` tagged; `3*` attachments); `pdfa-4`/`4f`=PDF 2.0 (`4f` attachments); `pdfua-1`=PDF 1.7 tagged (`/Alt` only); `pdfua-2`=PDF 2.0 tagged (pairs w/ `pdfa-4`/`4f`). `conformance` def `[]`. `formulaMathML` (`pdfua-2` only): `auto` uses associated file except `pdfa-4`; `associated`/`structure` w/o `pdfua-2`, or `associated` w/ `pdfa-4`, warns `pdfConformanceConflict`.
