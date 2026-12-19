# Postext Config (`PostextConfig`, v1.149.0 / `configVersion: 29`)
Schema, defaults, units & traps for `preset.json→config`. Unknown keys ignored (`scripts/lint_project.py`); write overrides only. Canonical machine-readable schema: `postext config --json-schema [--section <key>]` (hosted `https://postext.dev/schemas/postext-config.schema.json`, Draft 2020-12, `x-postext-configVersion`); resolved values: `postext config --effective <book> [--section <key>]`.
**Notation**: `D`=Dimension, `C`=ColorValue, `PF`=PaintFill, `b`=boolean, `n`=number, `s`=string; optional unless `!`; `=v` default (`T`/`F`=true/false; primitive type omitted when inferred from default); `a,b:T` shared type/default; `A<B` extends `B`; bare lowercase/kebab union tokens=string literals (quotes for empty/punct/caps).
**Order**: palette→bodyText(locale)→headings→lists→page→layout→tables/captions/diagrams→paragraphStyles→calloutStyles→chips/marks/chars→math→header/footer→parts→headingStyles→toc. **Grid pitch**=bodyText.fontSize×lineHeight (em) or abs lineHeight.

## Primitives & Layers
```
Dimension {value!:n;unit!:cm|mm|in|pt|px|em|rem}
CmykPercent {c!,m!,y!,k!:n}
InkFinish {kind!:metallic|foil|fluorescent|white|varnish;sheen:gloss|satin|matte|softTouch}
SpotColor {name!:s;cmyk!:CmykPercent;tint:n;overprint:b;finish:InkFinish}
ColorValue {hex!:s;model!:hex|rgb|cmyk|hsl|spot;cmyk:CmykPercent;spot:SpotColor;overprint:b;tint:n;paletteId:s}
ColorPaletteEntry {id!,name!:s;value!:C}
ConfigOverride = {[key:s]:unknown} //localized.<lang>.config & chapterStyles[].config
TextAlignKeyword (TA) = left|justify|center|right|start|end
FigureStyle (FS) = default|oldstyle|lining|tabular|proportional|oldstyle-tabular|oldstyle-proportional|lining-tabular|lining-proportional
CompositionRule (CR) = allow|warn|avoid
```
- **Units**: `px`=device px at `page.dpi` (def 300, avoid); `rem`=`em`. **Trap (`em`/`rem` throws w/o font context)**: use abs units (`mm` geometry, `pt` type/hairlines) in `page.{width,height,margins}, cutLines.*, baselineGrid.lineWidth, layout.gutterWidth, columnRule.lineWidth, bodyText.fontSize, headings.levels[].fontSize, advancedDesign.minHeight, rule.thickness`, design `fontSize`/`placement.offset` (except `DesignTextElement`: `em`=element size). **`em` bases**: `bodyText.{lineHeight,firstLineIndent}` & lists→body; heading `{lineHeight,marginTop,marginBottom}`→heading; `math` margins→body×`fontSizeScale`; callouts→callout body; chips→chip (`chip.fontSize`→surrounding); `paragraphStyles`/`toc`→own; `codeStyle`→code (`codeStyle.fontSize`→body); design text `{letterSpacing,paragraphIndent,dropCap.gap,box.padding}`→element.
- **Colors**: `hex`=`#rgb/#rrggbb/#rgba/#rrggbbaa/rgb()/rgba()/transparent`; always give valid `hex` w/ `paletteId`. `tint` (0–100 w/ `paletteId`) scales CMYK/spot or mixes over `page.backgroundColor`. `overprint:T` overprints (never on white). Put `cmyk/spot/overprint` on palette entries so linked uses inherit. **Def**: `main-color`=`#295AA3` (`paletteId:'main-color'`, inherited by headings/bold/italic/ref/lists/callouts/chips/captions/diagrams — **always include `id:'main-color'` in `colorPalette`**); body=`#000000` (`cmyk`).
- **Merge**: field-by-field; atoms (`ColorValue,Dimension`) replace whole; keyed arrays (`id`, `level` on `levels`, `name` on `customFonts`) merge by key (`{id,$remove:T}` removes); unkeyed arrays replace whole; `null` resets.
- **`BOOK_WIDE_KEYS`** (ignored in `chapterStyles[].config`): `locale,direction,numerals,customFonts,symbolFont,resourceTypes,numbering,print,pdfGeneration,epubGeneration,braille,htmlViewer,canvasViewer,folio,production,cover,dieCuts,debug,checks,contrast,chapterStyles,composedViewerLeaf,markdown,conditions,variables,glossary`. **`BOOK_PAGE_KEYS`** (`page` book-wide): `sizePreset,width,height,dpi,cutLines,binding`. **`BOOK_OWN_KEYS`** (off templates): `BOOK_WIDE_KEYS` minus fonts, print/output, viewers, `cover,dieCuts,contrast,chapterStyles`.

## Top Level — PostextConfig
69 keys: **Here**: `page,layout,bodyText,headings,headingStyles,chapterStyles,header,footer,parts,toc,unorderedLists,orderedLists,paragraphStyles,calloutStyles,codeStyle,chipStyles,markStyles,characterStyles,lineNumbers,checks,typography,markdown,colorPalette`. **config-specialized.md**: `tableStyle,tableStyles,captionStyle,resourceTypes,diagramStyle,diagrams,diagramThemes`(+diagrams.md), `scoreStyle,scoreStyles`(+music.md), `videoStyle,exerciseStyles,exercises,math,footnotes,crossRefs,numbering,citations,links,index,conditions,variables,glossary`. **config-print.md**: `print,contrast,pdfGeneration,epubGeneration,braille,htmlViewer,canvasViewer,folio,production,cover,dieCuts,debug`. **config-scripts.md**: `locale,direction,numerals,cjk,symbolFont,customFonts,fontVariations`. **composed-pages.md**: `pageTemplates,labelStyles,frameLooks,composedViewerLeaf`. **comics.md**: `comics`.

## Fills & Compositing
```
PaintFill = C|GradientFill
GradientFill = LinearGradientFill|RadialGradientFill
GradientStop {offset!:n;color!:C} //0..1
LinearGradientFill {kind!:linear;angle=180;from,to:[n,n];stops!:GradientStop[]} //CSS deg; ignored if from/to 0..1
RadialGradientFill {kind!:radial;center,focal:[n,n];radius:n;stops!:GradientStop[]} //center [0.5,0.5], focal=center, radius 0.5×max(w,h)
DesignBlendMode = normal|multiply|screen|overlay|darken|lighten|color-dodge|color-burn|hard-light|soft-light|difference|exclusion|hue|saturation|color|luminosity
DesignClip = {kind!:rect;rect:[n,n,n,n];radius:n}|{kind!:path;d!:s;viewBox:[n,n];fillRule:nonzero|evenodd} //rect 0..1, radius px/0..0.5; viewBox [1,1]
DesignMask {kind!:gradient;gradient!:GradientFill}
DesignCompositing {opacity=1;blendMode:DesignBlendMode=normal;rotate=0;clip:DesignClip;mask:DesignMask;avoidOverlapWith:s[]} //CW; avoidOverlapWith=composed sibling ids
```

## Design Slots & Elements
Slots: `header, footer, headings.levels[].advancedDesign.slot, parts.{design,versoDesign}, toc.parts.design, calloutStyles[].design.slot, pageTemplates[].decoration`. Paint=array order (first=back). **Trap**: decoration elements use `over:true` (**NOT** `layer`, composed frames only).
```
DesignSlot (DS) {elements!:DesignElement[]}
PageParity (PP) = all|odd|even
PageRoleFilter (PRF) = all|body|opener|part|blank|comic|composed|plate //all skips plate; name plate explicitly
SidePosition (SP) = start|center|end|n //0..1
AnchorEdge = top-left|top|top-right|left|center|right|bottom-left|bottom|bottom-right|top-start|start|bottom-start|top-end|end|bottom-end|right-of|left-of|below|above|align-top|align-bottom|align-left|align-right|align-start|align-end //start/end=RTL/vert; right-of..align-end for to:'#id'
ElementAnchor {to!:container|page|bleed|outer|`#${s}`;edge!:AnchorEdge;at:SP} //outer=fore-edge margin (header/footer only)
ElementSizeTo {to!:ElementAnchor['to'];edge!:top|bottom|left|right|center}
ElementSize = auto|fill|D|ElementSizeTo
ElementPlacement (EP) {anchor!:ElementAnchor;offset:{x,y:D};size:{width,height,maxWidth,minHeight:ElementSize}}
ElementBoxStyle (EBS) {backgroundColor:PF;borderColor:C;borderWidth:D;borderRadius:CornerRadius;borderSides:BorderSides;padding:{top,right,bottom,left:D}}
DesignTextStroke {width!:D;color:C;hollow:b}
TextDotsStyle {spacing,size:D}
DesignTextRepeat {gap:D;count:n}
DesignBase (DB) < DesignCompositing {id!:s;parity:PP;pages:PRF;when,unless,link:s;pin,over,reserve:b;placement!:EP}
DesignElement = DesignTextElement|DesignRuleElement|DesignBoxElement|DesignImageElement|DesignPathElement|DesignPathGroupElement|DesignConnectorElement|DesignCutElement
DesignTextElement < DB {kind!:text;overlap:check|allow;content!:s;fontSize!:D;fontFamily:s;figureStyle:FS;fontWeight:n;italic,hyphenate,inlineMarks:b;color:C;align:TA;direction:ltr|rtl|auto;verticalAlign:top|middle|bottom;lineHeight:n|D;letterSpacing,paragraphIndent:D;overflow:wrap|ellipsis-start|ellipsis-end|ellipsis-middle|clip;textTransform:none|uppercase;box:EBS;dropCap:{lines,fontWeight:n;fontFamily:s;fontSize,gap:D;color:C};stroke:DesignTextStroke;dotted:TextDotsStyle;repeat:DesignTextRepeat;writingMode:horizontal-tb|vertical-rl}
DesignRuleElement < Omit<DB,'over'> {kind!:rule;direction!:horizontal|vertical;color!:C;thickness!:D}
DesignBoxElement < DB {kind!:box;style!:EBS}
DesignImageSlice {top!,right!,bottom!,left!:D;edges:stretch|repeat;center:stretch|repeat|none}
DesignImageElement < DB {kind!:image;resourceId!:s;decorative:b;fit:contain|cover|slice;slice:DesignImageSlice;focus:{x!,y!:n};crop:{x!,y!,width!,height!:n}}
DesignPathElement < DB {kind!:path;d!:s;viewBox:[n,n];fill:PF;fillOpacity,strokeOpacity:n;fillRule:nonzero|evenodd;stroke:C;width:D;dash:D[];cap:butt|round|square;join:miter|round|bevel;preserveAspectRatio:none|meet}
DesignPathGroupItem < Omit<DesignPathElement,keyof DB|'kind'|'viewBox'|'preserveAspectRatio'> {opacity:n;blendMode:DesignBlendMode}
DesignPathGroupElement < DB {kind!:pathGroup;viewBox:[n,n];preserveAspectRatio:none|meet;paths!:DesignPathGroupItem[]}
LineCap = none|dot|arrow|ring|bar
ConnectorEnd {to!:`#${s}`;side:top|bottom|left|right|start|end;at:SP;gap:D;anchor:s}
LeaderStyle {color:C;opacity:n;width,capSize:D;dash:D[];startCap,endCap:LineCap;routing:straight|elbow}
DesignConnectorElement {kind!:connector;id!:s;parity:PP;pages:PRF;when,unless:s;pin,over:b;from!:ConnectorEnd;to!:ConnectorEnd|ConnectorEnd[];routing:straight|elbow|tree=elbow;radius,capSize:D;trunk=0.5;color:C;opacity:n;width=0.75pt;dash:D[];startCap,endCap:LineCap} //over=T if anchor; capSize=3×width
DesignCutElement {kind!:cut;id!:s;parity:PP;pages:PRF;when,unless:s;pin:b;placement!:EP;die,d:s;viewBox:[n,n];preserveAspectRatio:none|meet;leaves:n;wrap:F|{gap:D};process:cut|emboss|deboss=cut} //gap 3mm; emboss/deboss ignore leaves/wrap
```
**Def `overflow`**: `wrap`(heading/part/box); `ellipsis-end`(header/footer/toc.parts.design). `when`/`unless` read composed fence attrs.
**Placeholders**: `{title} {subtitle} {author} {publishDate} {chapterTitle} {chapterNumber} {partTitle} {partNumber} {pageNumber} {totalPages} {bookTotalPages} {attr.<k>} {firstMark.<k>} {lastMark.<k>} {var.<k>}`; heading/part/box/toc + `{titleText} {number} {numberDecimal} {numberRoman[Lower]} {numberAlpha[Lower]} {numberWords[Lower]} {numberOrdinalWords[Lower]} {numberHan} {boxText} {boxText.<n>} {leader}`.

## page
```
PageSizePreset = '11x17'|'12x19'|'17x24'|'21x28'|broadsheet|berliner|tabloid|compact|'70x90/32'|'84x108/32'|'60x90/16'|'70x108/16'|'84x108/16'|'60x84/8'|custom //broadsheet 375×597, berliner 315×470, tabloid 280×430, compact 297×420 mm
PageMargins {top,bottom,left,right:D;mirror=F} //mirror=T: left=spine(recto)/outer-swap(verso), right=fore-edge
PageNumberingConfig {format:decimal|lower-roman|upper-roman|lower-alpha|upper-alpha|EastAsianNumeralStyle|ArabicNumeralStyle|CyrillicNumeralStyle=decimal;startAt=1;fromArticle=T}
BaselineGridConfig {enabled!=F;color=#cccccc;lineWidth=0.5pt}
CutLinesConfig {enabled!=F;bleed,markOffset=3mm;markLength=5mm;markWidth=0.25pt;color=#000000;foldMarks:D[]}
PageConfig {backgroundColor:C=transparent;sizePreset:PageSizePreset='17x24';width,height:D;margins:PageMargins;dpi=300;cutLines:CutLinesConfig;baselineGrid:BaselineGridConfig;pageNumbering:PageNumberingConfig;binding:auto|left|right=auto} //explicit w/h win; margins 2cm/1.5cm; binding auto→right for vertical-rl/rtl/rtl comics
```

## layout
```
ColumnRuleConfig {enabled=F;color=#cccccc;lineWidth=0.5pt}
FloatShrinkConfig {mode:never|page|slot=never;minScale=0.7}
TextWrapConfig {gap:D;minTextWidth:D|n=12em;minLinesBeside=2;defaultWidth=0.45} //gap=1 line
LayoutConfig {
layoutType:single|double|oneAndHalf|multiple=double;columnCount=3;gutterWidth=0.75cm; //TRAP def double! set single for 1-col; cols 3..8; gutter abs
sideColumnPercent=33;sideColumnRole:text|floats=text;sideColumnSide:right|left|outer|inner=right;columnRule:ColumnRuleConfig;floatShrink:FloatShrinkConfig;wrap:TextWrapConfig;
bitmapResolution:document|file|n=document;maxTopFraction=0.7;openerFloats:CR=allow;inlineResourceGap:around|above=around;boxChildSplitMinLines=2;writingMode:horizontal-tb|vertical-rl=horizontal-tb;
fitFiguresToPage,floatsAtCitingPage,footFloatRow,alignFloatsAcrossColumns,pullFloatsToCitation=F;hugClosingFloats,floatsUnderOpener,inlineCaptionSide,inlineResourceGapInBoxes,flowColumns=T;
}
```

## bodyText
```
SectionBreakConfig {design:space|ornament;lines:n;ornament:s}
BlockquoteConfig {color=#666666;italic=T;indent=0em;firstLineIndent:D} //firstLineIndent=body
HyphenationConfig {
enabled,compounds,capitalized=T;ragged=F;locale:LocaleTag=en-us;zone=3em;exceptions:s[];exceptionsByLanguage:Record<s,s[]>;
minWordLength,leftMin,rightMin:n;fewerHyphens=0;maxConsecutive=1;ladders,lastWord:CR=allow;ladderPenalty,lastWordPenalty=30000; //min/left/right=lang defs
}
VerseConfig {layout:auto|bayt=auto;indentStep=0.5em;turnover:hang|right=hang;hang=2em;turnoverMark='[';stanzaSpace=1;keepStanzas=0;tighten=T}
BodyTextConfig {
fontFamily='EB Garamond';figureStyle:FS=default;fontSize=8pt;lineHeight=1.5em;paragraphSpacing:b|D=F; //TRAPS: 8pt, bold/italic=main-color, indent 1.5em, indentAfterHeading=T
color=#000000;boldColor,italicColor,referenceColor=main-color;referenceBold=T;referenceItalic=F;
textAlign:TA=justify;fontWeight=400;boldFontWeight=700;hyphenation:HyphenationConfig;
firstLineIndent=1.5em;hangingIndent=F;indentAfterHeading,indentFirstInBox=T;
wordSpacing:D;minWordSpacing=0.6;maxWordSpacing=2;maxJustifyTracking=0;
kashida:auto|none;kashidaPatterns:auto|naskh|simple|nastaliq;kashidaPerWord,kashidaMaxLength:n;
optimalLineBreaking,optimalRagged,breakAfterDashes,breakAfterHyphens,hardLineBreaks,keepColonWithList=T;breakAfterSlashes,justifyHardBreaks,plusUnderline,snapTopToGrid=F;
sectionBreak:SectionBreakConfig;scriptContext,repeatHyphen:b;shapingLanguage:document|host;tabStops:TabStop[];tabInterval:D;blockquote:BlockquoteConfig;verse:VerseConfig;
avoidOrphans,avoidOrphansInLists,avoidWidows,avoidWidowsInLists,avoidRunts,avoidRuntsInLists,tightenRunts=T;gradedRuntPenalty=F; //orphans off JP grid; widows off CJK grid
orphanMinLines,widowMinLines=2;orphanPenalty,widowPenalty,runtPenalty=1000;runtMinCharacters=20;slackWeight,maxRuntTracking=10;
shortListSplit,stacks,citationBreaks,operatorBreaks,wordTies:CR=allow;shortListMaxItems,stackMinCharacters=3;stackPenalty=3000;citationBreakPenalty,operatorBreakPenalty=10000;wordTiePenalty=50000;
colonListRoom:item|line=item;hyphenateAcrossColumns:b|withinPage=T;paragraphContainerSpacing:collapse|add=collapse;paragraphStylesInBoxes:box|document=box;emphasis:auto|italic|bold|color|overline=auto;tashkil:keep|strip|strip-vowels=keep;
}
```

## typography & markdown
```
QuotePairsConfig {primary!,secondary!:[s,s];spaceInside:none|thin|nbsp}
TypographyConfig {quotes:keep|auto|QuotePairsConfig=keep} //auto=locale CLDR pairs (fr gets thin)
MarkdownConfig {compat:gfm|none=gfm;mathml=T;trailingSpaceBreaks=T (gfm: 2+ end spaces break the line; v<=28 pinned F);figurePlacement:here|auto|top|bottom=here (untitled GFM images & caption-less diagram fences; titled images float anyway)}
```

## headings
```
HeadingBreakParity (HBP) = any|odd|even|always-odd|always-even
HeadingBreakBeforeConfig {enabled:b;parity:HBP}
HeadingAdvancedDesignConfig {enabled!:b;slot!:DS;minHeight:D}
HeadingLevelConfig {
level!:n; //1..6; def 18,15,12,10,9,8pt; TRAP H1 breakBefore:{enabled:T,parity:always-odd} (blank verso), H2..6 off
fontSize,lineHeight,marginTop,marginBottom,letterSpacing,wordSpacing,indent,firstLineIndent:D;fontFamily:s;figureStyle:FS;color:C;fontWeight,lineSpan,jidori:n;
numberingTemplate='';numberSeparator=' ';numberPosition:before|replace=before;italic,spanBreak,hidden,snapToGrid,regainGrid,snapTopToGrid:b;
breakBefore:HeadingBreakBeforeConfig;span:column|page;advancedDesign:HeadingAdvancedDesignConfig;textTransform:none|uppercase;dropCap:ParagraphDropCap|F;
}
ColumnBalancingConfig {
enabled,stretchAfterLists,stretchAfterDisplays,stretchAfterFloats,looseParagraphs,trackParagraphs,trailing,beforeSpan=T;fillShortColumns,shrinkListSpacing=F; //enabled F vertical-rl/cjk.grid
maxLinesPerHeading=4;maxLinesBeforeLoose,maxLooseParagraphs=2;maxLinesAfterList,maxLinesAfterFloat=1;maxTracking=10;
stretchAfterWideFloats:flush|always=flush;trailingStep:lines|grid=lines;closingBox:first|last|off=first;gridLines:allow|off=allow;
}
HeadingsConfig {
fontFamily='Open Sans';figureStyle:FS;lineHeight=1.2em;color=main-color;textAlign:TA=left;fontWeight=700;
marginTop=1.5em;marginBottom=0.5em;keepWithNext,snapToGrid,inlineMarks=T;keepWithNextSpread,regainGrid,snapTopToGrid=F;
keepWithNextSplit:rules|fill=rules;columnHeadSpace:remainder|none=none;balancing:ColumnBalancingConfig;levels:HeadingLevelConfig[];
}
```

## header, footer, headingStyles, chapterStyles
```
HeaderFooterSlot (HFS) = DS //omit=built-in running head/centred folio; {elements:[]}=none (silences doc header/footer in headingStyles[])
SectionBodyStyleConfig = PartsBodyStyleConfig
HeadingStyleConfig < Omit<HeadingLevelConfig,'level'|'numberingTemplate'> {id!:s;name,numberingTemplate:s;numbered,toc,runningChapter=T;sectionEnd:level|heading=level;header,footer:HFS;margins:PageMargins;layout:LayoutConfig;bodyStyle:SectionBodyStyleConfig;palette:Record<s,s>} //sectionEnd: level=next<=same, heading=any next
ChapterStyleConfig {id!:s;name:s;config!:ConfigOverride}
```

## parts
```
PartsBreakBeforeConfig {parity:HBP=odd}
PartsBreakAfterConfig {enabled=T;parity:HBP=any}
PartsBodyStyleConfig {fontFamily:s;fontSize,lineHeight:D;color,bulletColor,numberColor:C;textAlign:TA;unorderedLists:UnorderedListsConfig;orderedLists:OrderedListsConfig}
PartsConfig {page=T;breakBefore:PartsBreakBeforeConfig;breakAfter:PartsBreakAfterConfig;margins:PageMargins;design,versoDesign:DS;bodyStyle:PartsBodyStyleConfig}
```

## toc
```
TocLeaderFaceConfig (TLF) {color:C;fontFamily:s;fontSize:D;fontWeight:n}
TocEntryStyleConfig (TES) {fontFamily,numberFontFamily:s;fontSize,lineHeight,indent,numberFontSize,marginTop,marginBottom:D;numberWidth=2em;numberGap=0.5em;fontWeight,numberFontWeight:n;italic:b;color,numberColor:C} //lists numberWidth 2.5em
TocLevelConfig < TES {level!:n}
TocGroupsConfig {keepTogether=F;head:part|1|2|3|4|5|6=part;minEntriesAfterHead=2;continuation:{enabled=T;mark:s}}
TocListConfig < TES {label:number|prefixed=number;caption:full|sentence=full}
TocConfig {
levels:TocLevelConfig[];unnumbered:TES;groups:TocGroupsConfig;lists:Record<s,TocListConfig>; //TRAP: levels def [{level:1}] only!
pageNumber:{fontFamily:s;fontSize:D;fontWeight:n;italic:b;color:C;width=2em};
leader:TLF & {enabled=T;char='.';gap=0.5em};
subtitle:{attr:s=author;enabled=F;fontFamily:s;fontSize,indent:D;fontWeight:n;italic:b;color:C};
parts:{enabled=T;breakBefore=F;design:DS;leader:TLF;height=2em;marginTop,marginBottom:D};
}
```

## unorderedLists & orderedLists
```
UnorderedListLevelConfig {level!:n;bulletChar,fontFamily:s;fontSize,indent,verticalOffset:D;color:C;fontWeight:n;italic:b}
UnorderedListsConfig {
fontFamily:s=body;color=main-color;fontWeight=700;italic,snapTopToGrid=F;hangingIndent,taskCompletedStrikethrough=T;bulletChar='•';bulletFontSize=1em;
gap=0.5em;indent,bulletVerticalOffset,itemSpacing:D=0;marginTop,marginBottom=1.5em;levels:UnorderedListLevelConfig[];taskCheckboxChar='☐';taskCheckedChar='☑';taskBox:drawn|character=drawn;taskCompletedColor:C; //levels 1..5
}
OrderedListNumberFormat (OLNF) = arabic|lower-alpha|upper-alpha|lower-roman|upper-roman|EastAsianNumeralStyle|ArabicNumeralStyle|CyrillicNumeralStyle
OrderedListLevelConfig {level!:n;numberFormat:OLNF;prefix,separator,fontFamily,separatorFontFamily:s;fontSize,indent,verticalOffset,separatorGap:D;color,separatorColor:C;fontWeight,separatorFontWeight:n;italic,separatorItalic:b}
OrderedListsConfig {
fontFamily:s=body;color=main-color;fontWeight=700;italic,snapTopToGrid=F;hangingIndent=T;numberFormat:OLNF=arabic;prefix='';separator='.';numberFontSize=1em;
gap=0.5em;indent,numberVerticalOffset,itemSpacing:D=0;marginTop,marginBottom=1.5em;numberWidth:run|level|item=run;numberAlign:end|start=end;levels:OrderedListLevelConfig[];
separatorFontFamily:s;separatorFontWeight:n;separatorItalic:b;separatorColor:C;separatorGap=0em; //separator* inherits number
}
```

## paragraphStyles
`:::paragraphs{style="id"}` (def `[]`); in boxes inherits box (`bodyText.paragraphStylesInBoxes:box`) or `bodyText` (`document`). **Traps**: `TabStop` uses **`position`** (`:tab{at=…}` uses `at`); `ParagraphDropCap` has **no `enabled`** boolean (presence activates; `false` disables on headings).
```
DropCapLeadIn {words:n|line;smallCaps,uppercase:b}
ParagraphDropCap {lines=3;sink:n;characters=1;fontFamily:s;fontWeight:n;italic,each:b;fontSize:D;color:C;gap=0.15em;punctuation:with-cap|hang|text;leadIn:DropCapLeadIn;shortParagraph:reserve|shrink|skip} //sink=lines
TabStop {position!:D|end|`${n}%`;align:start|end|center|decimal;leader,decimalChar:s;leaderGap:D}
ParagraphStyleConfig {
id!:s;name,fontFamily:s;figureStyle:FS;fontSize,lineHeight,indent,endIndent,firstLineIndent,hangingIndent,spaceBetween,marginTop,marginBottom,letterSpacing,wordSpacing,tabInterval:D;
color,boldColor,italicColor:C;textAlign:TA;fontWeight,boldFontWeight,minWordSpacing,maxWordSpacing:n;italic,smallCaps,hyphenation,snapToGrid,snapTopToGrid,lineNumbers:b;
containerSpacing:collapse|add;textTransform:none|uppercase;wordBreak:normal|keep-all;tabStops:TabStop[];dropCap:ParagraphDropCap;
}
```

## codeStyle
```
CodeTokenKind = keyword|string|number|comment|function|type|operator|punctuation|variable|meta|prompt|output
CodeTokenStyle {color:C;bold,italic:b}
CodeCalloutGlyph (CCG) = circled|circledFilled|square|squareFilled|parenthesised|bracketed|plain
CodeCalloutListConfig {glyph:CCG;keepWithListing=T} //inherits glyph
CodeCalloutsConfig {enabled=F;show:markers|lines|none=markers;glyph:CCG=circledFilled;color:C;background=#3a3f47;fontFamily:s;fontSize=0.75em;fontWeight=700;align:column|afterCode=column;gap=1em;stripComment=T;list:CodeCalloutListConfig} //color white on filled else lineNumberColor (#8a8a8a)
InlineCodeStyleConfig {fontFamily:s;fontSize=0.9em;color:C;bold,italic:b;background,borderColor:C;borderWidth:D;borderRadius=0.2em;paddingX:D;paddingY=0.1em;otherScripts:text|code=text} //fontFamily=codeStyle.fontFamily, color=text, borderWidth 0.5pt if border, paddingX 0.2em if framed else 0
CodeStyleConfig {
blocks,snapToGrid,backgroundEnabled=T;indentedCode,lineNumbers,keepTogether,repeatTitle,continuesMarkerEnabled=F;fontFamily='Source Code Pro';fontSize=0.85em;fontWeight=400;boldFontWeight=700;lineHeight:D;color:C=body; //lineHeight=grid
background=#f4f4f4;padding:CalloutPaddingConfig;border:CalloutBorderConfig;borderRadius=0pt;marginTop,marginBottom=0.75em;span:column|page=column;tabSize=4;overflow:wrap|shrink|clip=wrap; //padding 0.6em, border off
wrapIndent,splitMinLines=2;wrapMarker='»';minFontScale=0.8;lineNumberColor=#666666 (v<=28 pinned #8a8a8a);lineNumberGap=1em;highlightBackground=#fff4c2;continuesMarker:s;
titleStyle:CalloutTitleStyleConfig;label:CalloutLabelConfig;highlight:builtin|none;tokens:Partial<Record<CodeTokenKind,CodeTokenStyle>>;inline:InlineCodeStyleConfig;callouts:CodeCalloutsConfig; //titleStyle: code 0.85×(0.9× layout), bold, gap 0.4×
}
```
- **Font traps**: `boldFontWeight` & `callouts.fontWeight` def `700` — set `boldFontWeight:400`/`callouts.fontWeight:400` w/ single-weight mono font to avoid `fontFallback`; set `codeStyle.fontFamily` to avoid embedding def `Source Code Pro` in EPUB.
- **Inline code**: unset `codeStyle.inline` keeps `` `code` `` in body face; set breaks at spaces & letter/digit-hyphen-letter (box cut, nothing added, code-face space kept).

## chipStyles, markStyles, characterStyles, lineNumbers, checks
```
ChipStyleConfig {id!:s;name,fontFamily:s;backgroundEnabled=T;background=#e8eef7;borderColor=main-color;borderWidth=0.5pt;borderRadius,paddingX=0.3em;paddingY=0.1em;paddingTop,paddingBottom,fontSize,minWidth:D;color:C;bold,italic:b;gap=0.25em;dotted:TextDotsStyle;underline:solid|dotted|dashed} //def [{id:'chip',name:'Chip'}]
MarkLineConfig {position:under|through;style:solid|double|dotted|dashed|wavy;color:C;thickness:D}
MarkStyleConfig {id!:s;name:s;background=#fff0a0;color:C;borderRadius=0em;paddingX=0.15em;paddingY=0.05em;paddingTop,paddingBottom:D;backgroundEnabled=T;opacity=100;rough=0;line:MarkLineConfig;decorationBreak:slice|clone=slice} //def [{id:'mark',name:'Mark'}]
CharacterStyleConfig {id!:s;name,fontFamily,mark:s;fontSize,letterSpacing,wordSpacing:D;fontWeight:n;italic,smallCaps:b;color:C;textTransform:none|uppercase} //def []; :span[text]{style="id"}
LineNumbersConfig {enabled,numberFirst,italic=F;count:verse|all=verse;interval=5;restart:document|chapter|section|page|poem;startAt=1;position:outer|inner|left|right|start|end|side=outer;multiColumn:each|gutter|outer-edges=outer-edges;gap=1em;align:auto|left|right=auto;fontFamily:s=body;fontSize=0.8em;fontWeight:n;color:C=body;format:s=decimal} //restart=poem/page, fontWeight=body
ContentInConfigCheckConfig {enabled=T;allow:s[]=[];maxWords=2;maxChars=24}
ChecksConfig {contentInConfig:ContentInConfigCheckConfig}
```

## calloutStyles
`:::callout{type="id"}`. Def `[{id:'note',name:'Note'}]` (**replaces default**); `extends:s`; `em` uses **callout body size**.
```
BorderSide {enabled:b;color:C;width:D}
BorderSides {top,right,bottom,left:BorderSide}
CornerRadius (CRd) = D|{topLeft,topRight,bottomRight,bottomLeft:D}
CalloutPaddingConfig {top,right,bottom,left:D}
CalloutBorderConfig {enabled:b;color:C;width:D;sides:BorderSides} //sides overrides edges
CalloutFixedConfig {anchor:ElementAnchor;offset:{x,y:D}}
CalloutStripeConfig {enabled=F;side:left|right|top|start|end=left;width=1.5em;color=main-color}
CalloutIconConfig {kind:none|glyph|resource|shape;glyph,resourceId,fontFamily:s;fontWeight:n;size,width,strokeWidth:D;color:C;align:top|center;position:inline|corner;cornerSide:right|left|outer|inner|start|end;shape:ring|dot;tint:b|C}
CalloutMarkerRuleConfig {enabled:b;color:C;width,length:D}
CalloutMarkerConfig < Omit<CalloutIconConfig,'position'|'cornerSide'|'width'> {gap:D;rule:CalloutMarkerRuleConfig}
CalloutLabelIconConfig {kind:resource|glyph|shape;resourceId,glyph,fontFamily:s;width,gap,strokeWidth:D;placement:beside|inside;tint:b|C;shape:ring|dot;fontWeight,scale:n;color:C}
CalloutLabelConfig {fontFamily:s=headings;fontSize:D=body;fontWeight=700;color=#fff;background:PF=main-color;position:top-right|top-left|top-start|top-end|bottom-right|bottom-left|bottom-start|bottom-end=top-right;height=1.4em;paddingX=0.6em;offset,inset:D=0;icon:CalloutLabelIconConfig;rule:{enabled:b;color:C;width:D};joined,ownBackground=F;fillet:D;borderRadius:CRd}
CalloutTitleStyleConfig {fontFamily:s=headings;fontSize:D=body;fontWeight=700;italic=F;color=main-color;textTransform:none|uppercase=none;gap=0.5em;letterSpacing,wordSpacing,indent:D;lineHeight=1.2em}
CalloutBodyStyleConfig {fontFamily:s;fontSize,lineHeight,letterSpacing,wordSpacing,firstLineIndent,tabInterval:D;color,boldColor,italicColor:C;fontWeight,boldFontWeight,minWordSpacing,maxWordSpacing:n;italic,smallCaps,hyphenation:b;textAlign:left|justify|start;paragraphSpacing,hangingIndent:b|D;tabStops:TabStop[]}
CalloutListStyleConfig {bulletChar,bulletFontFamily:s;color:C;indent,gap,itemSpacing,bulletFontSize,marginTop,marginBottom:D;bulletFontWeight:n}
CalloutNumberingConfig {label!:s;counter:s|F;numberingTemplate,suffix:s;resetOn:ResourceCounterReset;counterFormat:ResourceCounterFormat;placement:runIn|title;bold,italic:b}
CalloutDesignConfig {enabled,setsContent:b;slot!:DS;minHeight:D}
CalloutStyleConfig {
id!:s;name,extends,title,continuedSuffix,endMark,continuesMarker:s;span:column|page|side=column;columns=1;placement:here|auto|top|bottom|fixed=here;sideAtColumnEnd:before|after=before;fixed:CalloutFixedConfig;width:fill|auto=fill;
backgroundEnabled,snapToGrid,keepTogether,continuesMarkerItalic=T;floatBarrier,snapTopToGrid,repeatTitle,continuesMarkerEnabled=F; //TRAP keepTogether=T (F to split)!
background:PF=#f4f4f4;border:CalloutBorderConfig;borderRadius:CRd=0em;padding:CalloutPaddingConfig;columnGap=1.5em;marginTop,marginBottom=0.75em;splitMinLines=2; //border off, padding 0.75em; background & label.background accept PF gradients
stripe:CalloutStripeConfig;icon:CalloutIconConfig;label:CalloutLabelConfig;marker:CalloutMarkerConfig;titleStyle:CalloutTitleStyleConfig;body:CalloutBodyStyleConfig;lists:CalloutListStyleConfig;
continuesMarkerAlign:left|center|right=right;numbering:CalloutNumberingConfig;design:CalloutDesignConfig; //continuesMarker localized
}
```
