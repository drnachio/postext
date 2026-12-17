// ═══ Postext Cookbook · Nº 236 · A thesis's abbreviations, symbols and glossary ═══
// https://postext.dev/en/cookbook/thesis-abbreviations-and-glossary
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.6
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'thesis-abbreviations-and-glossary';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: deep charcoal ink, botanical forest green, pale sage and hairline rules
const palette = {
  ink: '#1c221d', // body text: a dark botanical charcoal
  leaf: '#1e4d2b', // primary accent & opener header band
  sage: '#d6e3d8', // kickers and subtitles reversed on the forest band
  muted: '#5f6860', // running heads and colophon
  rule: '#cdd6ce', // fine horizontal hairlines
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'leaf (defaults)', value: { hex: palette.leaf, model: 'hex' } },
];
// #endregion
const SERIF = 'Source Serif 4';
const SANS = 'Source Sans 3';
const BAND = 56; // mm from top trim edge: the botanical-green opener band

// #region answer: the glossary's form; its entries are in the Markdown
// The entries are content: a :::terms block in the Markdown defines each abbreviation,
// term and symbol once, and the text cites them with :gls{id}. The first use of an
// abbreviation prints "photosynthetically active radiation (PAR)", later ones "PAR".
// :::glossary{list=…} prints a list where it stands, with the pages of the uses.
// The config only says how the uses read and how the lists are set.
const glossary = {
  firstUse: { scope: 'book', form: 'long-short' },
  link: 'first', // the first use links to its entry
  onlyUsed: true, // a list holds the entries the text uses
  lists: {
    symbols: { sort: 'definition', pages: false }, // symbols in the order they are defined
  },
  paragraphStyle: 'entry',
};
// #endregion

// #region opener: full-bleed forest band with kicker, display title and thesis subtitle
const opener = {
  enabled: true,
  minHeight: mm(42),
  slot: {
    elements: [
      { kind: 'box', id: 'band', style: { backgroundColor: col('leaf') },
        placement: { anchor: { to: 'page', edge: 'top-left' },
          size: { width: 'fill', height: mm(BAND) } } },
      { kind: 'text', id: 'kicker', content: '{attr.chapter}', fontFamily: SANS,
        fontSize: pt(8), fontWeight: 700, letterSpacing: pt(1.8), textTransform: 'uppercase',
        color: col('sage'), align: 'left',
        placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(-5) } } },
      { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
        fontSize: pt(24), lineHeight: 1.08, fontWeight: 600, color: col('paper'), align: 'left',
        placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(2.5) },
          size: { width: mm(120), height: 'auto' } } },
      { kind: 'text', id: 'subtitle', content: '{attr.subtitle}', fontFamily: SERIF,
        fontSize: pt(10), lineHeight: 1.25, italic: true, color: col('sage'), align: 'left',
        placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(2.5) },
          size: { width: mm(120), height: 'auto' } } },
    ],
  },
};
// #endregion

// #region running-heads: the part on the verso, the chapter title on the recto
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body',
  fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.2),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12) } },
  ...extra,
});
const folio = { fontWeight: 700, color: col('leaf') };
const header = {
  elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', 18, folio),
    head('verso-title', '{attr.chapter}', 'even', 'top-left', 26),
    head('recto-title', '{chapterTitle}', 'odd', 'top-right', -26),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -18, folio),
    { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
      color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
        offset: { y: mm(16.5) }, size: { width: 'fill' } } },
  ],
};
const footer = {
  elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener', fontSize: pt(8.5), align: 'center',
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
  })],
};
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow without print breaks or folios.
const screen = {
  header: { elements: [] },
  footer: { elements: [] },
  headings: {
    levels: [
      { level: 1, fontFamily: SERIF, fontSize: pt(22), lineHeight: pt(26), fontWeight: 600,
        color: col('ink'), marginTop: pt(20), marginBottom: pt(6),
        breakBefore: { enabled: false }, advancedDesign: { enabled: false } },
    ],
  },
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  resourceTypes: defaultResourceTypes(LANG),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(160), height: mm(240), dpi: 150,
    margins: { top: mm(22), bottom: mm(24), left: mm(22), right: mm(18), mirror: true },
  },
  layout: { layoutType: 'single' },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10.2), lineHeight: pt(14.5), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'),
    referenceColor: col('ink'), referenceBold: false,
    textAlign: 'justify', firstLineIndent: mm(4.5),
    indentAfterHeading: false, paragraphSpacing: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: {
    fontFamily: SANS, color: col('ink'), fontWeight: 700,
    levels: [
      { level: 1, fontFamily: SERIF, fontSize: pt(24), lineHeight: pt(27), fontWeight: 600,
        marginBottom: pt(0), breakBefore: { enabled: true, parity: 'any' },
        advancedDesign: opener },
      { level: 2, fontSize: pt(11), lineHeight: pt(14.5), color: col('leaf'),
        marginTop: pt(13), marginBottom: pt(3.5) },
    ],
  },
  // #region entry: how each entry of a list is set
  paragraphStyles: [
    { id: 'entry', fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(13.2), color: col('ink'),
      textAlign: 'left', firstLineIndent: pt(0), hangingIndent: mm(6), spaceBetween: pt(4),
      boldColor: col('leaf'), italicColor: col('ink'), hyphenation: false },
  ],
  // #endregion
  calloutStyles: [
    { id: 'colophon', marginTop: pt(16), backgroundEnabled: false,
      stripe: { enabled: true, side: 'top', width: pt(0.5), color: col('rule') },
      padding: { top: mm(3), right: mm(0), bottom: mm(0), left: mm(0) },
      body: { fontFamily: SANS, fontSize: pt(7.8), lineHeight: pt(10.5), color: col('muted'),
        firstLineIndent: pt(0), textAlign: 'left' } },
  ],
  glossary,
  header,
  footer,
  htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '600', '700', '700i'],
  'Source Sans 3': ['400', '600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
const title = t({
  en: 'Light acclimation and foliar pigment partitioning',
  es: 'Aclimatación lumínica y reparto de pigmentos foliares',
});
showPages(doc, { title });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
