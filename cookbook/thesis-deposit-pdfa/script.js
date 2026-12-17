// ═══ Postext Cookbook · Nº 237 · A thesis deposited as PDF/A with its source inside ═══
// https://postext.dev/en/cookbook/thesis-deposit-pdfa
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.6
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'thesis-deposit-pdfa';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: archival charcoal ink, spruce band, mist type, pale tint and hairlines
const palette = {
  ink: '#1a2220', spruce: '#1b4036', mist: '#d5e4de', moss: '#6b9484',
  tint: '#f2f6f4', muted: '#586460', rule: '#c9d4cf', paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'spruce (defaults)', value: { hex: palette.spruce, model: 'hex' } },
];
// #endregion
const [SERIF, SANS, BAND] = ['Source Serif 4', 'Source Sans 3', 56];

// #region answer: the deposit copy: PDF/A-3u, tagged as PDF/UA-1, its source attached
// The library asks for PDF/A, the archival form of PDF: the file declares it, carries an
// output intent and its metadata, and leaves out what PDF/A forbids. PDF/A-3 may carry
// other files: the Markdown and these settings go in, so the thesis can be rebuilt.
// The XMP metadata (title, author, abstract, keywords, publisher, rights, DOI) comes
// from the front matter of the Markdown.
const pdfGeneration = {
  conformance: ['pdfa-3u', 'pdfua-1'],
  archive: {
    onConflict: 'error', // stop the export rather than drop anything PDF/A forbids
    attach: ['source', 'config'],
  },
};
// #endregion

// #region opener: full-bleed spruce band with kicker, display title, subtitle and moss rule
const opener = {
  enabled: true, minHeight: mm(42),
  slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('spruce') },
      placement: { anchor: { to: 'page', edge: 'top-left' },
        size: { width: 'fill', height: mm(BAND) } } },
    { kind: 'rule', id: 'band-rule', direction: 'horizontal', thickness: pt(1.5),
      color: col('moss'), placement: { anchor: { to: 'page', edge: 'top-left' },
        offset: { x: mm(0), y: mm(BAND) }, size: { width: 'fill' } } },
    { kind: 'text', id: 'kicker', content: '{attr.chapter}', fontFamily: SANS, fontSize: pt(8),
      fontWeight: 700, letterSpacing: pt(1.8), textTransform: 'uppercase', color: col('mist'),
      align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' },
        offset: { x: mm(0), y: mm(-4) } } },
    { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF, fontSize: pt(25),
      lineHeight: 1.08, fontWeight: 600, color: col('paper'), align: 'left',
      placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(2.5) },
        size: { width: mm(120), height: 'auto' } } },
    { kind: 'text', id: 'subtitle', content: '{attr.subtitle}', fontFamily: SERIF,
      fontSize: pt(10), lineHeight: 1.25, italic: true, color: col('mist'), align: 'left',
      placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
        size: { width: mm(120), height: 'auto' } } },
  ] },
};
// #endregion

// #region running-heads: the part on the verso, the chapter title on the recto
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: SANS, fontSize: pt(7.5),
  fontWeight: 600, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12) } }, ...extra,
});
const folio = { fontWeight: 700, color: col('spruce') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', 18, folio),
  head('verso-title', '{attr.chapter}', 'even', 'top-left', 26),
  head('recto-title', '{chapterTitle}', 'odd', 'top-right', -26),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -18, folio),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(16.5) }, size: { width: 'fill' } } },
] };
const footer = { elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
  ...folio, pages: 'opener', fontSize: pt(8.5), align: 'center',
  placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
})] };
// #endregion

const resourceTypes = defaultResourceTypes(LANG).map((rt) => (rt.id === 'table'
  ? { ...rt, numberingTemplate: '{n}', resetOn: 'never',
      defaultPlacement: { position: 'paragraph' } }
  : rt));
const screen = { // reflowable HTML: continuous reading without print breaks or folios
  header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, fontFamily: SERIF, fontSize: pt(22), lineHeight: pt(26),
    fontWeight: 600, color: col('ink'), marginTop: pt(20), marginBottom: pt(6),
    breakBefore: { enabled: false }, advancedDesign: { enabled: false } }] },
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  resourceTypes, colorPalette, pdfGeneration, header, footer, htmlViewer: { overrides: screen },
  page: { sizePreset: 'custom', width: mm(160), height: mm(240), dpi: 150,
    margins: { top: mm(22), bottom: mm(24), left: mm(22), right: mm(18), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: SERIF, fontSize: pt(10.2), lineHeight: pt(14.6), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    referenceBold: false, textAlign: 'justify', firstLineIndent: mm(4.5),
    indentAfterHeading: false, paragraphSpacing: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('ink'), fontWeight: 700, levels: [
    { level: 1, fontFamily: SERIF, fontSize: pt(25), lineHeight: pt(27), fontWeight: 600,
      marginBottom: pt(0), breakBefore: { enabled: true, parity: 'any' }, advancedDesign: opener },
    { level: 2, fontSize: pt(11), lineHeight: pt(14.6), color: col('spruce'),
      marginTop: pt(13), marginBottom: pt(3.5) },
  ] },
  orderedLists: { color: col('ink'), fontWeight: 700, marginTop: pt(4), marginBottom: pt(8) },
  paragraphStyles: [
    { id: 'keywords', fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(13.8),
      color: col('ink'), boldColor: col('spruce'), italicColor: col('ink'),
      textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(10), hyphenation: false },
    { id: 'citation', fontFamily: SANS, fontSize: pt(8.2), lineHeight: pt(11.8),
      color: col('muted'), italicColor: col('muted'),
      textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(12), hyphenation: false },
  ],
  calloutStyles: [
    { id: 'colophon', marginTop: pt(10), backgroundEnabled: false,
      stripe: { enabled: true, side: 'top', width: pt(0.5), color: col('rule') },
      padding: { top: mm(3), right: mm(0), bottom: mm(0), left: mm(0) },
      body: { fontFamily: SANS, fontSize: pt(7.8), lineHeight: pt(10.8), color: col('muted'),
        firstLineIndent: pt(0), textAlign: 'left' } },
  ],
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    headerBackgroundEnabled: true, headerBackground: col('spruce'), headerFontFamily: SANS,
    headerFontSize: pt(7.8), headerColor: col('paper'), headerBold: true,
    headerTextTransform: 'uppercase', headerLetterSpacing: pt(0.6), bodyFontFamily: SANS,
    bodyFontSize: pt(8.6), bodyColor: col('ink'), bodyAlternateBackgroundEnabled: true,
    bodyAlternateBackground: col('tint'), figureStyle: 'tabular', cellPadding: mm(1.25) },
  captionStyle: { fontFamily: SANS, fontSize: pt(8.4), lineHeight: pt(11.5), color: col('ink'),
    position: 'above', gap: pt(4), label: { fontWeight: 700, color: col('spruce') },
    note: { fontFamily: SANS, fontSize: pt(7.6), lineHeight: pt(10.5), color: col('muted') } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const [depositTsv, traitsTsv] = (/* @content:tables */ '').trim().split(/\n\n+/);
const table = (id, caption, note, widths, aligns, tsv) => ({
  id, typeId: 'table', kind: 'table', caption, note, createdAt: 0, updatedAt: 0,
  table: { model: { headerRowCount: 1, columnWidths: widths, rows: tsv.split('\n')
    .map((r, i) => r.split('\t').map((content, c) => ({
      content, isHeader: i === 0, align: aligns[c] === 'r' ? 'right' : 'left',
    }))) } },
});
const resources = [
  table('deposit-record',
    t({ en: 'Archival deposit specification and embedded files',
        es: 'Ficha de depósito archivístico y archivos adjuntos' }),
    t({ en: 'Metadata fields map to the PDF XMP packet and Info dictionary at export.',
        es: 'Los campos pasan al paquete XMP y al diccionario Info al exportar.' }),
    [2.3, 5.2], 'll', depositTsv),
  table('treatments',
    t({ en: 'Chamber light regimes and summary foliar traits at day 28',
        es: 'Regímenes de luz en cámara y rasgos foliares al día 28' }),
    t({ en: 'Means ± SD for n = 20 plants per cabinet (Phaseolus vulgaris cv. Contender).',
        es: 'Medias ± DE para n = 20 plantas por cámara (Phaseolus vulgaris cv. Contender).' }),
    [3.2, 1.8, 1.8, 1.3], 'lrrr', traitsTsv),
];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '600', '700'],
  'Source Sans 3': ['400', '600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
const title = t({ en: 'Leaf pigment under low light', es: 'El pigmento de la hoja con poca luz' });
showPages(doc, { title });
// #region attach: what the deposit copy carries: the Markdown and the config as written
const archiveSources = { markdown: [{ name: `thesis.${LANG}.md`, text: markdown }], config };
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, archiveSources }),
  `${RECIPE}.pdf`);
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
