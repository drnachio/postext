// Generated from rust/crates/engine/src/config/vocabulary.rs.
// Run the config_keys example with --typescript. Preserve spelling order.
import type {
  PostextConfig, PageConfig, LayoutConfig, BodyTextConfig, MarkdownConfig, MathConfig, FootnotesConfig,
  LinksConfig, TableStyleConfig, CaptionStyleConfig, DiagramStyleLayer, DiagramsConfig, DiagramThemeConfig,
  DiagramFontConfig, DiagramNodeConfig, DiagramEdgeConfig, DiagramGroupConfig, DiagramNoteConfig,
  DiagramSpacingConfig, DiagramClassConfig, DiagramTypeName,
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
