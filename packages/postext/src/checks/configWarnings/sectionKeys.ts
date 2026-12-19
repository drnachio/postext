// The keys of the diagram settings and of the config's plain sections,
// checked against their types (#2427): a config written by hand or by an
// agent (`diagrams.fontFamily`, a class's flat `fill`) used to lose those
// keys without a word. And the curated hints for the slips such configs
// make most, where the key the engine reads lives elsewhere
// (`diagrams.fontFamily` → `font.family`, top-level `code` → `codeStyle`).
import type {
  PageConfig, LayoutConfig, BodyTextConfig, MarkdownConfig, MathConfig, FootnotesConfig, LinksConfig, TableStyleConfig, CaptionStyleConfig,
  DiagramsConfig, DiagramThemeConfig, DiagramStyleLayer, DiagramFontConfig, DiagramNodeConfig, DiagramEdgeConfig, DiagramGroupConfig,
  DiagramNoteConfig, DiagramSpacingConfig, DiagramClassConfig, DiagramTypeName, PostextConfig,
} from '../../types.js';
import type { ConfigWarning } from '../../vdt.js';
import { closestKey } from '../../util/closestKey.js';

const PAGE_KEYS = {
  backgroundColor: true, sizePreset: true, width: true, height: true, margins: true, dpi: true, cutLines: true,
  baselineGrid: true, pageNumbering: true, binding: true,
} satisfies Record<keyof PageConfig, true>;
const LAYOUT_KEYS = {
  layoutType: true, columnCount: true, gutterWidth: true, sideColumnPercent: true, sideColumnRole: true, sideColumnSide: true,
  columnRule: true, fitFiguresToPage: true, bitmapResolution: true, floatShrink: true, wrap: true, floatsAtCitingPage: true,
  maxTopFraction: true, hugClosingFloats: true, footFloatRow: true, alignFloatsAcrossColumns: true, pullFloatsToCitation: true,
  floatsUnderOpener: true, openerFloats: true, inlineResourceGap: true, inlineCaptionSide: true, inlineResourceGapInBoxes: true,
  flowColumns: true, boxChildSplitMinLines: true, writingMode: true,
} satisfies Record<keyof LayoutConfig, true>;
const BODY_TEXT_KEYS = {
  fontFamily: true, figureStyle: true, fontSize: true, lineHeight: true, paragraphSpacing: true, color: true, boldColor: true,
  italicColor: true, referenceColor: true, referenceBold: true, referenceItalic: true, textAlign: true, fontWeight: true,
  boldFontWeight: true, hyphenation: true, firstLineIndent: true, hangingIndent: true, indentAfterHeading: true,
  indentFirstInBox: true, maxWordSpacing: true, minWordSpacing: true, wordSpacing: true, maxJustifyTracking: true, kashida: true,
  kashidaPatterns: true, kashidaPerWord: true, kashidaMaxLength: true, optimalLineBreaking: true, optimalRagged: true,
  breakAfterDashes: true, breakAfterHyphens: true, breakAfterSlashes: true, hardLineBreaks: true, justifyHardBreaks: true,
  plusUnderline: true, sectionBreak: true, scriptContext: true, shapingLanguage: true, tabStops: true, tabInterval: true,
  repeatHyphen: true, blockquote: true, verse: true, avoidOrphans: true, orphanMinLines: true, orphanPenalty: true,
  avoidOrphansInLists: true, avoidWidows: true, widowMinLines: true, widowPenalty: true, avoidWidowsInLists: true,
  shortListSplit: true, shortListMaxItems: true, slackWeight: true, avoidRunts: true, runtMinCharacters: true, runtPenalty: true,
  gradedRuntPenalty: true, stacks: true, stackMinCharacters: true, stackPenalty: true, citationBreaks: true,
  citationBreakPenalty: true, operatorBreaks: true, operatorBreakPenalty: true, wordTies: true, wordTiePenalty: true,
  avoidRuntsInLists: true, tightenRunts: true, maxRuntTracking: true, keepColonWithList: true, colonListRoom: true,
  hyphenateAcrossColumns: true, snapTopToGrid: true, paragraphContainerSpacing: true, paragraphStylesInBoxes: true,
  emphasis: true, tashkil: true,
} satisfies Record<keyof BodyTextConfig, true>;
const MARKDOWN_KEYS = {
  compat: true, mathml: true, trailingSpaceBreaks: true, figurePlacement: true,
} satisfies Record<keyof MarkdownConfig, true>;
const MATH_KEYS = {
  enabled: true, fontSizeScale: true, color: true, marginTop: true, marginBottom: true, indentAfterDisplay: true,
  keepWithLeadIn: true, snapToGrid: true, snapTopToGrid: true, equationNumbering: true, macros: true, output: true,
  altText: true, speech: true,
} satisfies Record<keyof MathConfig, true>;
const FOOTNOTES_KEYS = {
  placement: true, numbering: true, numberFormat: true, symbols: true, markerPosition: true, markerSize: true,
  markerTemplate: true, noteNumberPosition: true, chapterEndAlign: true, fontSize: true, lineHeight: true, color: true,
  textAlign: true, wordBreak: true, hangingIndent: true, firstLineIndent: true, numberGap: true, spaceBetween: true,
  spaceAbove: true, spaceBelowRule: true, separator: true,
} satisfies Record<keyof FootnotesConfig, true>;
const LINKS_KEYS = {
  print: true, show: true, urlDisplay: true, repeat: true, visibleUrls: true, qr: true, style: true,
} satisfies Record<keyof LinksConfig, true>;
const TABLE_STYLE_KEYS = {
  bodyFontFamily: true, figureStyle: true, bodyFontSize: true, bodyColor: true, headerFontFamily: true, headerFontSize: true,
  headerColor: true, headerBold: true, headerItalic: true, headerLetterSpacing: true, headerTextTransform: true,
  headerBackgroundEnabled: true, headerBackground: true, bodyBackgroundEnabled: true, bodyBackground: true,
  bodyAlternateBackgroundEnabled: true, bodyAlternateBackground: true, borders: true, borderColor: true, borderWidth: true,
  cellPadding: true, rules: true, borderRadius: true, heavyRuleWidth: true, lightRuleWidth: true, spanRuleWidth: true,
  spanRules: true, spanRuleTrim: true, groupRules: true, continuedFootRule: true, overflow: true, splitInline: true,
  continuedSuffix: true, continuesMarkerEnabled: true, continuesMarker: true, hyphenation: true,
} satisfies Record<keyof TableStyleConfig, true>;
const CAPTION_STYLE_KEYS = {
  fontFamily: true, figureStyle: true, fontSize: true, color: true, align: true, hyphenation: true, lineHeight: true, gap: true,
  labelBold: true, labelItalic: true, labelColor: true, descriptionItalic: true, position: true, backgroundEnabled: true,
  background: true, padding: true, note: true, labelNumberGap: true, labelSeparator: true, labelLine: true, labelAlign: true,
} satisfies Record<keyof CaptionStyleConfig, true>;

const LAYER_KEYS = {
  font: true, node: true, edge: true, group: true, note: true, spacing: true, textColor: true, background: true, palette: true,
} satisfies Record<keyof DiagramStyleLayer, true>;
const DIAGRAMS_KEYS = {
  ...LAYER_KEYS, enabled: true, inputs: true, theme: true, resourceType: true, fit: true, minScale: true, align: true, classes: true,
  types: true, sourceStyles: true, print: true, stepReveal: true,
} satisfies Record<keyof DiagramsConfig, true>;
const DIAGRAM_THEME_KEYS = {
  ...LAYER_KEYS, id: true, name: true, extends: true, sketch: true, grid: true, classes: true, types: true, sourceStyles: true,
} satisfies Record<keyof DiagramThemeConfig, true>;
const DIAGRAM_FONT_KEYS = { family: true, size: true, labelSize: true, titleSize: true, weight: true, titleWeight: true } satisfies Record<keyof DiagramFontConfig, true>;
const DIAGRAM_NODE_KEYS = {
  fill: true, stroke: true, strokeWidth: true, radius: true, paddingX: true, paddingY: true, maxWidth: true, textColor: true, shadow: true, dash: true,
} satisfies Record<keyof DiagramNodeConfig, true>;
const DIAGRAM_EDGE_KEYS = {
  color: true, width: true, routing: true, cornerRadius: true, arrowHead: true, capSize: true, labelBackground: true, textColor: true,
} satisfies Record<keyof DiagramEdgeConfig, true>;
const DIAGRAM_GROUP_KEYS = {
  fill: true, stroke: true, strokeWidth: true, textColor: true, padding: true, radius: true, dash: true, titleAlign: true,
} satisfies Record<keyof DiagramGroupConfig, true>;
const DIAGRAM_NOTE_KEYS = { fill: true, stroke: true, textColor: true } satisfies Record<keyof DiagramNoteConfig, true>;
const DIAGRAM_SPACING_KEYS = { node: true, rank: true } satisfies Record<keyof DiagramSpacingConfig, true>;
const DIAGRAM_PRINT_KEYS = { minStrokeWidth: true, minTextSize: true, thickenStrokes: true } satisfies Record<keyof NonNullable<DiagramsConfig['print']>, true>;
const DIAGRAM_GRID_KEYS = { color: true, step: true } satisfies Record<keyof NonNullable<DiagramThemeConfig['grid']>, true>;
const DIAGRAM_CLASS_KEYS = { id: true, name: true, node: true, edge: true } satisfies Record<keyof DiagramClassConfig, true>;
const DIAGRAM_CLASS_NODE_KEYS = {
  fill: true, stroke: true, strokeWidth: true, textColor: true, dash: true, fontWeight: true,
} satisfies Record<keyof NonNullable<DiagramClassConfig['node']>, true>;
const DIAGRAM_CLASS_EDGE_KEYS = { color: true, width: true, dash: true } satisfies Record<keyof NonNullable<DiagramClassConfig['edge']>, true>;
const DIAGRAM_TYPE_KEYS = {
  flowchart: true, sequence: true, state: true, class: true, er: true, pie: true, xychart: true, quadrant: true, gantt: true,
  timeline: true, mindmap: true, gitgraph: true, journey: true,
} satisfies Record<DiagramTypeName, true>;

/** Where a key a section does not have lives, for the slips headless
 *  configs make most: the hint names the key's path in that section. */
export const TOP_LEVEL_HINTS: Readonly<Record<string, string>> = {
  code: 'codeStyle', codeBlocks: 'codeStyle', table: 'tableStyle', tables: 'tableStyle', caption: 'captionStyle', captions: 'captionStyle',
  diagram: 'diagrams', mermaid: 'diagrams', footnote: 'footnotes', font: 'customFonts', fonts: 'customFonts', heading: 'headings',
  body: 'bodyText', text: 'bodyText', palette: 'colorPalette', colors: 'colorPalette', link: 'links', callouts: 'calloutStyles',
};
const LAYER_HINTS: Readonly<Record<string, string>> = {
  fontFamily: 'font.family', fontSize: 'font.size', fontWeight: 'font.weight', labelSize: 'font.labelSize', titleSize: 'font.titleSize',
  strokeWidth: 'node.strokeWidth', stroke: 'node.stroke', fill: 'node.fill', radius: 'node.radius', borderRadius: 'node.radius',
  edgeColor: 'edge.color', lineColor: 'edge.color', edgeWidth: 'edge.width', lineWidth: 'edge.width', routing: 'edge.routing',
  nodeSpacing: 'spacing.node', rankSpacing: 'spacing.rank', color: 'textColor',
};
const CLASS_HINTS: Readonly<Record<string, string>> = {
  fill: 'node.fill', stroke: 'node.stroke', strokeWidth: 'node.strokeWidth', color: 'node.textColor', textColor: 'node.textColor',
  fontWeight: 'node.fontWeight', dash: 'node.dash', edgeColor: 'edge.color', lineColor: 'edge.color',
};

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

/** The unknown keys of `node` (a plain object): the closest known key, or
 *  the curated hint where the key lives elsewhere. */
function check(out: ConfigWarning[], node: unknown, known: Record<string, true>, path: string, hints: Readonly<Record<string, string>> = {}): void {
  if (!isRecord(node)) return;
  const names = Object.keys(known);
  for (const [key, value] of Object.entries(node)) {
    if (value === undefined || Object.prototype.hasOwnProperty.call(known, key)) continue;
    const suggestion = Object.prototype.hasOwnProperty.call(hints, key) ? hints[key] : closestKey(key, names);
    out.push({ kind: 'unknownConfigKey', path: `${path}.${key}`, value: key, used: '', ...(suggestion ? { suggestion } : {}) });
  }
}

/** A diagram style layer's own parts: font, node, edge, group, note, spacing. */
function checkLayer(out: ConfigWarning[], layer: unknown, path: string): void {
  if (!isRecord(layer)) return;
  check(out, layer.font, DIAGRAM_FONT_KEYS, `${path}.font`);
  check(out, layer.node, DIAGRAM_NODE_KEYS, `${path}.node`);
  check(out, layer.edge, DIAGRAM_EDGE_KEYS, `${path}.edge`);
  check(out, layer.group, DIAGRAM_GROUP_KEYS, `${path}.group`);
  check(out, layer.note, DIAGRAM_NOTE_KEYS, `${path}.note`);
  check(out, layer.spacing, DIAGRAM_SPACING_KEYS, `${path}.spacing`);
}

function checkClasses(out: ConfigWarning[], classes: unknown, path: string): void {
  if (!Array.isArray(classes)) return;
  classes.forEach((c: unknown, i) => {
    const at = `${path}[${i}]`;
    check(out, c, DIAGRAM_CLASS_KEYS, at, CLASS_HINTS);
    if (!isRecord(c)) return;
    check(out, c.node, DIAGRAM_CLASS_NODE_KEYS, `${at}.node`);
    check(out, c.edge, DIAGRAM_CLASS_EDGE_KEYS, `${at}.edge`);
  });
}

function checkTypes(out: ConfigWarning[], types: unknown, path: string): void {
  check(out, types, DIAGRAM_TYPE_KEYS, path);
  if (!isRecord(types)) return;
  for (const [name, layer] of Object.entries(types)) {
    if (!Object.prototype.hasOwnProperty.call(DIAGRAM_TYPE_KEYS, name)) continue;
    check(out, layer, LAYER_KEYS, `${path}.${name}`, LAYER_HINTS);
    checkLayer(out, layer, `${path}.${name}`);
  }
}

/**
 * Keys the diagram settings (`diagrams`, its classes and types, every
 * `diagramThemes` entry) and the plain sections (`page`, `layout`,
 * `bodyText`, `markdown`, `math`, `footnotes`, `links`, `tableStyle`,
 * `captionStyle`) do not have, in the config and in the HTML viewer's
 * overrides.
 */
export function collectSectionKeyWarnings(config: PostextConfig): ConfigWarning[] {
  const out: ConfigWarning[] = [];
  const level = (c: Partial<PostextConfig> | undefined, prefix: string): void => {
    if (!isRecord(c)) return;
    const diagrams = c.diagrams as unknown;
    if (isRecord(diagrams)) {
      check(out, diagrams, DIAGRAMS_KEYS, `${prefix}diagrams`, LAYER_HINTS);
      checkLayer(out, diagrams, `${prefix}diagrams`);
      check(out, diagrams.print, DIAGRAM_PRINT_KEYS, `${prefix}diagrams.print`);
      checkClasses(out, diagrams.classes, `${prefix}diagrams.classes`);
      checkTypes(out, diagrams.types, `${prefix}diagrams.types`);
    }
    const themes = c.diagramThemes as unknown;
    if (Array.isArray(themes)) themes.forEach((t: unknown, i) => {
      const at = `${prefix}diagramThemes[${i}]`;
      check(out, t, DIAGRAM_THEME_KEYS, at, LAYER_HINTS);
      if (!isRecord(t)) return;
      checkLayer(out, t, at);
      check(out, t.grid, DIAGRAM_GRID_KEYS, `${at}.grid`);
      checkClasses(out, t.classes, `${at}.classes`);
      checkTypes(out, t.types, `${at}.types`);
    });
    check(out, c.page, PAGE_KEYS, `${prefix}page`);
    check(out, c.layout, LAYOUT_KEYS, `${prefix}layout`);
    check(out, c.bodyText, BODY_TEXT_KEYS, `${prefix}bodyText`);
    check(out, c.markdown, MARKDOWN_KEYS, `${prefix}markdown`);
    check(out, c.math, MATH_KEYS, `${prefix}math`);
    check(out, c.footnotes, FOOTNOTES_KEYS, `${prefix}footnotes`);
    check(out, c.links, LINKS_KEYS, `${prefix}links`);
    check(out, c.tableStyle, TABLE_STYLE_KEYS, `${prefix}tableStyle`);
    check(out, c.captionStyle, CAPTION_STYLE_KEYS, `${prefix}captionStyle`);
  };
  level(config, '');
  level(config.htmlViewer?.overrides, 'htmlViewer.overrides.');
  return out;
}
