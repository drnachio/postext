// Generated from rust/crates/engine/src/config/vocabulary.rs.
// Run the config_keys example with --typescript. Preserve spelling order.
import type {
  PostextConfig, PageConfig, LayoutConfig, BodyTextConfig, MarkdownConfig, MathConfig, FootnotesConfig,
  LinksConfig, TableStyleConfig, CaptionStyleConfig, DiagramStyleLayer, DiagramsConfig, DiagramThemeConfig,
  DiagramFontConfig, DiagramNodeConfig, DiagramEdgeConfig, DiagramGroupConfig, DiagramNoteConfig,
  DiagramSpacingConfig, DiagramClassConfig, DiagramTypeName,
  HeadingsConfig, ColumnBalancingConfig, HeadingLevelConfig, HeadingStyleConfig, ParagraphStyleConfig,
  ParagraphDropCap, DropCapLeadIn, TabStop, CanvasViewerConfig, ChecksConfig, ContentInConfigCheckConfig,
  LineNumbersConfig, CodeStyleConfig, CodeCalloutsConfig, CodeCalloutListConfig, CodeTokenStyle,
  InlineCodeStyleConfig, ComicsConfig, PanelStyleConfig, NamedPanelStyleConfig, LetteringConfig,
  BalloonStyleConfig, ComicCastMember, CodeTokenKind,
} from '../../types.js';

export const CONFIG_KEYS = {
  page: true, layout: true, bodyText: true, headings: true, tableStyle: true, tableStyles: true, captionStyle: true,
  diagramStyle: true, diagrams: true, diagramThemes: true, scoreStyle: true, scoreStyles: true, videoStyle: true,
  paragraphStyles: true, calloutStyles: true, chipStyles: true, characterStyles: true, markStyles: true,
  parts: true, headingStyles: true, toc: true, index: true, unorderedLists: true, orderedLists: true, math: true,
  footnotes: true, crossRefs: true, citations: true, links: true, markdown: true, typography: true,
  conditions: true, variables: true, glossary: true, cjk: true, lineNumbers: true, codeStyle: true, header: true,
  footer: true, locale: true, direction: true, numerals: true, debug: true, htmlViewer: true, canvasViewer: true,
  folio: true, production: true, cover: true, dieCuts: true, comics: true, pageTemplates: true, chapterStyles: true,
  labelStyles: true, frameLooks: true, composedViewerLeaf: true, pdfGeneration: true, epubGeneration: true,
  braille: true, print: true, contrast: true, checks: true, colorPalette: true, customFonts: true,
  fontVariations: true, symbolFont: true, resourceTypes: true, numbering: true, exerciseStyles: true,
  exercises: true,
} satisfies Record<keyof PostextConfig, true>;

export const PAGE_KEYS = {
  backgroundColor: true, sizePreset: true, width: true, height: true, margins: true, dpi: true, cutLines: true,
  baselineGrid: true, pageNumbering: true, binding: true,
} satisfies Record<keyof PageConfig, true>;

export const LAYOUT_KEYS = {
  layoutType: true, columnCount: true, gutterWidth: true, sideColumnPercent: true, sideColumnRole: true,
  sideColumnSide: true, columnRule: true, fitFiguresToPage: true, bitmapResolution: true, floatShrink: true,
  wrap: true, floatsAtCitingPage: true, maxTopFraction: true, hugClosingFloats: true, footFloatRow: true,
  alignFloatsAcrossColumns: true, pullFloatsToCitation: true, floatsUnderOpener: true, openerFloats: true,
  inlineResourceGap: true, inlineCaptionSide: true, inlineResourceGapInBoxes: true, flowColumns: true,
  boxChildSplitMinLines: true, writingMode: true,
} satisfies Record<keyof LayoutConfig, true>;

export const BODY_TEXT_KEYS = {
  fontFamily: true, figureStyle: true, fontSize: true, lineHeight: true, paragraphSpacing: true, color: true,
  boldColor: true, italicColor: true, referenceColor: true, referenceBold: true, referenceItalic: true,
  textAlign: true, fontWeight: true, boldFontWeight: true, hyphenation: true, firstLineIndent: true,
  hangingIndent: true, indentAfterHeading: true, indentFirstInBox: true, maxWordSpacing: true, minWordSpacing: true,
  wordSpacing: true, maxJustifyTracking: true, kashida: true, kashidaPatterns: true, kashidaPerWord: true,
  kashidaMaxLength: true, optimalLineBreaking: true, optimalRagged: true, breakAfterDashes: true,
  breakAfterHyphens: true, breakAfterSlashes: true, hardLineBreaks: true, justifyHardBreaks: true,
  plusUnderline: true, sectionBreak: true, scriptContext: true, shapingLanguage: true, tabStops: true,
  tabInterval: true, repeatHyphen: true, blockquote: true, verse: true, avoidOrphans: true, orphanMinLines: true,
  orphanPenalty: true, avoidOrphansInLists: true, avoidWidows: true, widowMinLines: true, widowPenalty: true,
  avoidWidowsInLists: true, shortListSplit: true, shortListMaxItems: true, slackWeight: true, avoidRunts: true,
  runtMinCharacters: true, runtPenalty: true, gradedRuntPenalty: true, stacks: true, stackMinCharacters: true,
  stackPenalty: true, citationBreaks: true, citationBreakPenalty: true, operatorBreaks: true,
  operatorBreakPenalty: true, wordTies: true, wordTiePenalty: true, avoidRuntsInLists: true, tightenRunts: true,
  maxRuntTracking: true, keepColonWithList: true, colonListRoom: true, hyphenateAcrossColumns: true,
  snapTopToGrid: true, paragraphContainerSpacing: true, paragraphStylesInBoxes: true, emphasis: true, tashkil: true,
} satisfies Record<keyof BodyTextConfig, true>;

export const MARKDOWN_KEYS = {
  compat: true, mathml: true, trailingSpaceBreaks: true, figurePlacement: true,
} satisfies Record<keyof MarkdownConfig, true>;

export const MATH_KEYS = {
  enabled: true, fontSizeScale: true, color: true, marginTop: true, marginBottom: true, indentAfterDisplay: true,
  keepWithLeadIn: true, snapToGrid: true, snapTopToGrid: true, equationNumbering: true, macros: true, output: true,
  altText: true, speech: true,
} satisfies Record<keyof MathConfig, true>;

export const FOOTNOTES_KEYS = {
  placement: true, numbering: true, numberFormat: true, symbols: true, markerPosition: true, markerSize: true,
  markerTemplate: true, noteNumberPosition: true, chapterEndAlign: true, fontSize: true, lineHeight: true,
  color: true, textAlign: true, wordBreak: true, hangingIndent: true, firstLineIndent: true, numberGap: true,
  spaceBetween: true, spaceAbove: true, spaceBelowRule: true, separator: true,
} satisfies Record<keyof FootnotesConfig, true>;

export const LINKS_KEYS = {
  print: true, show: true, urlDisplay: true, repeat: true, visibleUrls: true, qr: true, style: true,
} satisfies Record<keyof LinksConfig, true>;

export const TABLE_STYLE_KEYS = {
  bodyFontFamily: true, figureStyle: true, bodyFontSize: true, bodyColor: true, headerFontFamily: true,
  headerFontSize: true, headerColor: true, headerBold: true, headerItalic: true, headerLetterSpacing: true,
  headerTextTransform: true, headerBackgroundEnabled: true, headerBackground: true, bodyBackgroundEnabled: true,
  bodyBackground: true, bodyAlternateBackgroundEnabled: true, bodyAlternateBackground: true, borders: true,
  borderColor: true, borderWidth: true, cellPadding: true, rules: true, borderRadius: true, heavyRuleWidth: true,
  lightRuleWidth: true, spanRuleWidth: true, spanRules: true, spanRuleTrim: true, groupRules: true,
  continuedFootRule: true, overflow: true, splitInline: true, continuedSuffix: true, continuesMarkerEnabled: true,
  continuesMarker: true, hyphenation: true,
} satisfies Record<keyof TableStyleConfig, true>;

export const CAPTION_STYLE_KEYS = {
  fontFamily: true, figureStyle: true, fontSize: true, color: true, align: true, hyphenation: true,
  lineHeight: true, gap: true, labelBold: true, labelItalic: true, labelColor: true, descriptionItalic: true,
  position: true, backgroundEnabled: true, background: true, padding: true, note: true, labelNumberGap: true,
  labelSeparator: true, labelLine: true, labelAlign: true,
} satisfies Record<keyof CaptionStyleConfig, true>;

export const LAYER_KEYS = {
  font: true, node: true, edge: true, group: true, note: true, spacing: true, textColor: true, background: true,
  palette: true,
} satisfies Record<keyof DiagramStyleLayer, true>;

export const DIAGRAMS_KEYS = {
  font: true, node: true, edge: true, group: true, note: true, spacing: true, textColor: true, background: true,
  palette: true, enabled: true, inputs: true, theme: true, resourceType: true, fit: true, minScale: true,
  align: true, classes: true, types: true, sourceStyles: true, print: true, stepReveal: true,
} satisfies Record<keyof DiagramsConfig, true>;

export const DIAGRAM_THEME_KEYS = {
  font: true, node: true, edge: true, group: true, note: true, spacing: true, textColor: true, background: true,
  palette: true, id: true, name: true, extends: true, sketch: true, grid: true, classes: true, types: true,
  sourceStyles: true,
} satisfies Record<keyof DiagramThemeConfig, true>;

export const DIAGRAM_FONT_KEYS = {
  family: true, size: true, labelSize: true, titleSize: true, weight: true, titleWeight: true,
} satisfies Record<keyof DiagramFontConfig, true>;

export const DIAGRAM_NODE_KEYS = {
  fill: true, stroke: true, strokeWidth: true, radius: true, paddingX: true, paddingY: true, maxWidth: true,
  textColor: true, shadow: true, dash: true,
} satisfies Record<keyof DiagramNodeConfig, true>;

export const DIAGRAM_EDGE_KEYS = {
  color: true, width: true, routing: true, cornerRadius: true, arrowHead: true, capSize: true,
  labelBackground: true, textColor: true,
} satisfies Record<keyof DiagramEdgeConfig, true>;

export const DIAGRAM_GROUP_KEYS = {
  fill: true, stroke: true, strokeWidth: true, textColor: true, padding: true, radius: true, dash: true,
  titleAlign: true,
} satisfies Record<keyof DiagramGroupConfig, true>;

export const DIAGRAM_NOTE_KEYS = {
  fill: true, stroke: true, textColor: true,
} satisfies Record<keyof DiagramNoteConfig, true>;

export const DIAGRAM_SPACING_KEYS = {
  node: true, rank: true,
} satisfies Record<keyof DiagramSpacingConfig, true>;

export const DIAGRAM_PRINT_KEYS = {
  minStrokeWidth: true, minTextSize: true, thickenStrokes: true,
} satisfies Record<keyof NonNullable<DiagramsConfig['print']>, true>;

export const DIAGRAM_GRID_KEYS = {
  color: true, step: true,
} satisfies Record<keyof NonNullable<DiagramThemeConfig['grid']>, true>;

export const DIAGRAM_CLASS_KEYS = {
  id: true, name: true, node: true, edge: true,
} satisfies Record<keyof DiagramClassConfig, true>;

export const DIAGRAM_CLASS_NODE_KEYS = {
  fill: true, stroke: true, strokeWidth: true, textColor: true, dash: true, fontWeight: true,
} satisfies Record<keyof NonNullable<DiagramClassConfig['node']>, true>;

export const DIAGRAM_CLASS_EDGE_KEYS = {
  color: true, width: true, dash: true,
} satisfies Record<keyof NonNullable<DiagramClassConfig['edge']>, true>;

export const DIAGRAM_TYPE_KEYS = {
  flowchart: true, sequence: true, state: true, class: true, er: true, pie: true, xychart: true, quadrant: true,
  gantt: true, timeline: true, mindmap: true, gitgraph: true, journey: true,
} satisfies Record<DiagramTypeName, true>;

export const HEADINGS_KEYS = {
  fontFamily: true, figureStyle: true, lineHeight: true, color: true, textAlign: true, fontWeight: true,
  marginTop: true, marginBottom: true, keepWithNext: true, keepWithNextSpread: true, keepWithNextSplit: true,
  snapToGrid: true, regainGrid: true, snapTopToGrid: true, columnHeadSpace: true, inlineMarks: true,
  balancing: true, levels: true,
} satisfies Record<keyof HeadingsConfig, true>;

export const BALANCING_KEYS = {
  enabled: true, maxLinesPerHeading: true, maxLinesBeforeLoose: true, stretchAfterLists: true,
  maxLinesAfterList: true, stretchAfterDisplays: true, stretchAfterFloats: true, maxLinesAfterFloat: true,
  stretchAfterWideFloats: true, looseParagraphs: true, maxLooseParagraphs: true, trackParagraphs: true,
  maxTracking: true, fillShortColumns: true, shrinkListSpacing: true, trailing: true, trailingStep: true,
  beforeSpan: true, closingBox: true, gridLines: true,
} satisfies Record<keyof ColumnBalancingConfig, true>;

export const HEADING_LEVEL_KEYS = {
  level: true, fontSize: true, lineHeight: true, fontFamily: true, figureStyle: true, color: true, fontWeight: true,
  marginTop: true, marginBottom: true, numberingTemplate: true, numberSeparator: true, numberPosition: true,
  italic: true, letterSpacing: true, wordSpacing: true, breakBefore: true, span: true, spanBreak: true,
  advancedDesign: true, textTransform: true, hidden: true, snapToGrid: true, regainGrid: true, snapTopToGrid: true,
  lineSpan: true, indent: true, firstLineIndent: true, jidori: true, dropCap: true,
} satisfies Record<keyof HeadingLevelConfig, true>;

export const HEADING_STYLE_KEYS = {
  id: true, name: true, numberingTemplate: true, numbered: true, toc: true, runningChapter: true, sectionEnd: true,
  header: true, footer: true, margins: true, layout: true, bodyStyle: true, palette: true, fontSize: true,
  lineHeight: true, fontFamily: true, figureStyle: true, color: true, fontWeight: true, marginTop: true,
  marginBottom: true, numberSeparator: true, numberPosition: true, italic: true, letterSpacing: true,
  wordSpacing: true, breakBefore: true, span: true, spanBreak: true, advancedDesign: true, textTransform: true,
  hidden: true, snapToGrid: true, regainGrid: true, snapTopToGrid: true, lineSpan: true, indent: true,
  firstLineIndent: true, jidori: true, dropCap: true,
} satisfies Record<keyof HeadingStyleConfig, true>;

export const PARAGRAPH_STYLE_KEYS = {
  id: true, name: true, fontFamily: true, figureStyle: true, fontSize: true, lineHeight: true, color: true,
  textAlign: true, boldColor: true, italicColor: true, fontWeight: true, boldFontWeight: true, italic: true,
  smallCaps: true, hyphenation: true, indent: true, endIndent: true, firstLineIndent: true, hangingIndent: true,
  spaceBetween: true, marginTop: true, marginBottom: true, snapToGrid: true, snapTopToGrid: true,
  containerSpacing: true, textTransform: true, letterSpacing: true, wordSpacing: true, minWordSpacing: true,
  maxWordSpacing: true, wordBreak: true, lineNumbers: true, tabStops: true, tabInterval: true, dropCap: true,
} satisfies Record<keyof ParagraphStyleConfig, true>;

export const DROP_CAP_KEYS = {
  lines: true, sink: true, characters: true, fontFamily: true, fontWeight: true, italic: true, fontSize: true,
  color: true, gap: true, punctuation: true, leadIn: true, shortParagraph: true, each: true,
} satisfies Record<keyof ParagraphDropCap, true>;

export const DROP_CAP_LEAD_IN_KEYS = {
  words: true, smallCaps: true, uppercase: true,
} satisfies Record<keyof DropCapLeadIn, true>;

export const TAB_STOP_KEYS = {
  position: true, align: true, leader: true, leaderGap: true, decimalChar: true,
} satisfies Record<keyof TabStop, true>;

export const CANVAS_VIEWER_KEYS = {
  pageGap: true, rowGap: true,
} satisfies Record<keyof CanvasViewerConfig, true>;

export const CHECKS_KEYS = {
  contentInConfig: true,
} satisfies Record<keyof ChecksConfig, true>;

export const CONTENT_IN_CONFIG_KEYS = {
  enabled: true, allow: true, maxWords: true, maxChars: true,
} satisfies Record<keyof ContentInConfigCheckConfig, true>;

export const LINE_NUMBERS_KEYS = {
  enabled: true, count: true, interval: true, numberFirst: true, restart: true, startAt: true, position: true,
  multiColumn: true, gap: true, align: true, fontFamily: true, fontSize: true, fontWeight: true, italic: true,
  color: true, format: true,
} satisfies Record<keyof LineNumbersConfig, true>;

export const CODE_STYLE_KEYS = {
  blocks: true, indentedCode: true, fontFamily: true, fontSize: true, fontWeight: true, boldFontWeight: true,
  lineHeight: true, snapToGrid: true, color: true, backgroundEnabled: true, background: true, padding: true,
  border: true, borderRadius: true, marginTop: true, marginBottom: true, span: true, tabSize: true, overflow: true,
  wrapIndent: true, wrapMarker: true, minFontScale: true, lineNumbers: true, lineNumberColor: true,
  lineNumberGap: true, highlightBackground: true, keepTogether: true, splitMinLines: true, repeatTitle: true,
  continuesMarkerEnabled: true, continuesMarker: true, titleStyle: true, label: true, highlight: true, tokens: true,
  inline: true, callouts: true,
} satisfies Record<keyof CodeStyleConfig, true>;

export const CODE_CALLOUTS_KEYS = {
  enabled: true, show: true, glyph: true, color: true, background: true, fontFamily: true, fontSize: true,
  fontWeight: true, align: true, gap: true, stripComment: true, list: true,
} satisfies Record<keyof CodeCalloutsConfig, true>;

export const CODE_CALLOUT_LIST_KEYS = {
  glyph: true, keepWithListing: true,
} satisfies Record<keyof CodeCalloutListConfig, true>;

export const CODE_TOKEN_STYLE_KEYS = {
  color: true, bold: true, italic: true,
} satisfies Record<keyof CodeTokenStyle, true>;

export const INLINE_CODE_KEYS = {
  fontFamily: true, fontSize: true, color: true, bold: true, italic: true, background: true, borderColor: true,
  borderWidth: true, borderRadius: true, paddingX: true, paddingY: true, otherScripts: true,
} satisfies Record<keyof InlineCodeStyleConfig, true>;

export const COMICS_KEYS = {
  readingDirection: true, artDirection: true, mirrorArt: true, frame: true, gutter: true, panel: true,
  panelStyles: true, lettering: true, balloonStyles: true, cast: true, runningHeads: true, viewerLeaf: true,
} satisfies Record<keyof ComicsConfig, true>;

export const COMICS_FRAME_KEYS = {
  margins: true,
} satisfies Record<keyof NonNullable<ComicsConfig['frame']>, true>;

export const COMICS_GUTTER_KEYS = {
  horizontal: true, vertical: true,
} satisfies Record<keyof NonNullable<ComicsConfig['gutter']>, true>;

export const PANEL_STYLE_KEYS = {
  borderWidth: true, borderColor: true, borderRadius: true, borderStyle: true, background: true, fit: true,
  bleed: true,
} satisfies Record<keyof PanelStyleConfig, true>;

export const NAMED_PANEL_STYLE_KEYS = {
  borderWidth: true, borderColor: true, borderRadius: true, borderStyle: true, background: true, fit: true,
  bleed: true, id: true, name: true,
} satisfies Record<keyof NamedPanelStyleConfig, true>;

export const LETTERING_KEYS = {
  fontFamily: true, fontSize: true, lineHeight: true, color: true, bold: true, italic: true, letterSpacing: true,
  writingMode: true, textTransform: true, dropFinalStop: true, doubleDash: true, inset: true, joinSameSpeaker: true,
  maxColumnChars: true, strictPlacement: true,
} satisfies Record<keyof LetteringConfig, true>;

export const BALLOON_STYLE_KEYS = {
  id: true, name: true, shape: true, fill: true, stroke: true, strokeWidth: true, dash: true, double: true,
  wobble: true, roundness: true, burstPoints: true, burstDepth: true, padding: true, aspect: true, tail: true,
  tailWidth: true, tailReach: true, target: true, position: true, butt: true, fontFamily: true, fontScale: true,
  bold: true, italic: true, color: true, textTransform: true, letterSpacing: true, align: true, halo: true,
  haloColor: true, rotate: true, skew: true,
} satisfies Record<keyof BalloonStyleConfig, true>;

export const CAST_KEYS = {
  id: true, name: true, balloonStyle: true, color: true, fill: true, fontFamily: true,
} satisfies Record<keyof ComicCastMember, true>;

export const CODE_TOKEN_KIND_KEYS = {
  keyword: true, string: true, number: true, comment: true, function: true, type: true, operator: true,
  punctuation: true, variable: true, meta: true, prompt: true, output: true,
} satisfies Record<CodeTokenKind, true>;

export const TOP_LEVEL_HINTS: Readonly<Record<string, string>> = {
  code: 'codeStyle', codeBlocks: 'codeStyle', table: 'tableStyle', tables: 'tableStyle', caption: 'captionStyle',
  captions: 'captionStyle', diagram: 'diagrams', mermaid: 'diagrams', footnote: 'footnotes', font: 'customFonts',
  fonts: 'customFonts', heading: 'headings', body: 'bodyText', text: 'bodyText', palette: 'colorPalette',
  colors: 'colorPalette', link: 'links', callouts: 'calloutStyles',
};

export const LAYER_HINTS: Readonly<Record<string, string>> = {
  fontFamily: 'font.family', fontSize: 'font.size', fontWeight: 'font.weight', labelSize: 'font.labelSize',
  titleSize: 'font.titleSize', strokeWidth: 'node.strokeWidth', stroke: 'node.stroke', fill: 'node.fill',
  radius: 'node.radius', borderRadius: 'node.radius', edgeColor: 'edge.color', lineColor: 'edge.color',
  edgeWidth: 'edge.width', lineWidth: 'edge.width', routing: 'edge.routing', nodeSpacing: 'spacing.node',
  rankSpacing: 'spacing.rank', color: 'textColor',
};

export const CLASS_HINTS: Readonly<Record<string, string>> = {
  fill: 'node.fill', stroke: 'node.stroke', strokeWidth: 'node.strokeWidth', color: 'node.textColor',
  textColor: 'node.textColor', fontWeight: 'node.fontWeight', dash: 'node.dash', edgeColor: 'edge.color',
  lineColor: 'edge.color',
};
