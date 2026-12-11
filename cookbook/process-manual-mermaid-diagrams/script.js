// ═══ Postext Cookbook · Nº 233 · A process handbook with its diagrams written as text ═══
// https://postext.dev/en/cookbook/process-manual-mermaid-diagrams
// Code: MIT · Text: original (CC BY 4.0) · Diagrams: drawn from Mermaid by Postext
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.120.1
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
} from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'process-manual-mermaid-diagrams';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1c2226', // text and the lines of every diagram: a cool near-black
  accent: '#1f5c63', // the one accent: kickers, rules, the boxes a reader acts on
  tint: '#e9f1f0', // box backgrounds, the fill of a diagram's action steps
  alert: '#a8431c', // the steps that need a librarian: one warm colour, used sparingly
  rule: '#bfcacb', // hairlines, the boxes' outlines
  muted: '#5d676b', // running heads, notes, credits
  paper: '#ffffff',
};
// Every colour links to its palette entry, so a reader can retint the whole book.
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  // The engine's defaults link to main-color: point it at the accent, so any default
  // this config does not restate follows the design instead of printing blue.
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const SERIF = 'Source Serif 4';
const SANS = 'Source Sans 3';
const OUTER = 17; // outer margin in mm: the running heads and folios align to it
const LEAD = 14.5; // body leading in pt: the baseline grid

// #region opener: a quiet chapter opener: kicker, title and a short rule, sunk 52 mm
const opener = {
  enabled: true,
  minHeight: mm(52), // the sink: the body starts this far below the top margin
  slot: {
    elements: [
      { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Source Sans 3',
        fontSize: pt(8), fontWeight: 700, letterSpacing: pt(1.6), textTransform: 'uppercase',
        color: col('accent'), align: 'left',
        placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(12) } } },
      { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Source Serif 4',
        fontSize: pt(27), lineHeight: 1.08, fontWeight: 700, color: col('ink'), align: 'left',
        placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
          size: { width: mm(96), height: 'auto' } } },
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('accent'),
        placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(5) },
          size: { width: mm(14) } } },
    ],
  },
};
// #endregion

// #region answer: one look for every diagram, set by the book and coloured by meaning
// The Markdown holds plain ```mermaid fences. The book draws them: in its own sans, at its
// own sizes, with fills and colours named by meaning (classes), never by the diagram.
const diagrams = {
  theme: 'handbook', // the book's own theme, below
  font: { family: SANS, size: pt(8.5), labelSize: pt(7.5), titleSize: pt(9.5), titleWeight: 600 },
  node: { stroke: col('rule'), strokeWidth: pt(0.75), radius: pt(2.5),
    paddingX: mm(2.6), paddingY: mm(1.5), maxWidth: mm(38), textColor: col('ink') },
  edge: { color: col('ink'), width: pt(0.6), routing: 'orthogonal', cornerRadius: pt(3),
    arrowHead: 'filled', textColor: col('muted') },
  spacing: { node: mm(5), rank: mm(7) },
  palette: [col('accent'), col('alert'), col('rule'), col('muted')], // slices and series
  classes: [
    { id: 'action', name: 'What the reader does',
      node: { fill: col('tint'), stroke: col('accent'), textColor: col('ink') } },
    { id: 'staff', name: 'Needs a librarian',
      node: { stroke: col('alert'), strokeWidth: pt(1.1), textColor: col('alert'),
        fontWeight: 600 } },
  ],
  types: {
    sequence: { edge: { routing: 'straight' }, note: { fill: col('tint'), stroke: col('rule') } },
    xychart: { palette: [col('accent'), col('alert')] },
  },
  print: { minStrokeWidth: pt(0.3), minTextSize: pt(6.5) },
};
// A theme of the book's own: it starts from 'book' (no fills, the body's colours) and sets
// what this handbook changes. One fence can still ask for another: {theme=blueprint}.
const diagramThemes = [
  { id: 'handbook', name: t({ en: 'Handbook', es: 'Manual' }), extends: 'book',
    group: { fill: col('paper'), stroke: col('rule'), dash: true, textColor: col('muted'),
      titleAlign: 'left' } },
];
// #endregion

// #region running-heads: book title on the verso, chapter on the recto, folios outside
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', // never on openers or blank pages
  fontFamily: 'Source Sans 3', fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.2),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(13) } },
  ...extra,
});
const folio = { fontWeight: 700, color: col('ink') };
const header = {
  elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
    head('verso-title', '{title}', 'even', 'top-left', OUTER + 9),
    head('recto-title', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 9)),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
  ],
};
// Openers carry a drop folio instead, centred 9 mm under the text block.
const footer = {
  elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener',
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
  })],
};
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es' }), // the language the text is hyphenated in
  resourceTypes: defaultResourceTypes(LANG), // "Figura" in Spanish
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(156), height: mm(234), dpi: 150,
    margins: { top: mm(22), bottom: mm(26), left: mm(20), right: mm(OUTER), mirror: true },
  },
  layout: { layoutType: 'single' },
  bodyText: {
    fontFamily: 'Source Serif 4', fontSize: pt(10.5), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: {
    fontFamily: 'Source Serif 4', color: col('ink'), fontWeight: 700,
    levels: [
      // An H1 opens on a recto by default, after a blank verso when it must ('always-odd');
      // 'odd' keeps the recto and forces no blank page before it.
      { level: 1, fontSize: pt(27), breakBefore: { parity: 'odd' }, advancedDesign: opener },
      { level: 2, fontSize: pt(12.5), lineHeight: pt(LEAD), fontWeight: 400, italic: true,
        color: col('accent'), marginTop: pt(LEAD), marginBottom: pt(0) },
      { level: 3, fontFamily: 'Source Sans 3', fontSize: pt(8.5), lineHeight: pt(LEAD),
        textTransform: 'uppercase', marginTop: pt(LEAD), marginBottom: pt(0) },
    ],
  },
  // Lists sit on the grid with no extra space.
  unorderedLists: { bulletChar: '–', color: col('accent'), fontWeight: 400,
    marginTop: pt(0), marginBottom: pt(0) },
  orderedLists: { numberFormat: 'arabic', color: col('accent'), fontWeight: 700,
    marginTop: pt(0), marginBottom: pt(0) },
  paragraphStyles: [
    { id: 'colophon', fontFamily: 'Source Sans 3', fontSize: pt(7.5), lineHeight: pt(10),
      color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD) },
  ],
  // Captions in the book's voice, so no figure falls back to the default skin.
  diagrams,
  diagramThemes,
  captionStyle: { fontFamily: 'Source Serif 4', fontSize: pt(8.5), color: col('ink'),
    labelBold: true, labelColor: col('accent'), descriptionItalic: true,
    note: { color: col('muted') } },
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
// Every face the design uses. The engine loads them, and any face the config
// names, from Fontsource before the first build (kitFonts, buildDocumentWithFonts).
const FONTS = {
  'Source Serif 4': ['400', '400i', '700', '700i'],
  'Source Sans 3': ['400', '600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Lending Desk Handbook', es: 'Manual del mostrador de préstamo' }) });

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
