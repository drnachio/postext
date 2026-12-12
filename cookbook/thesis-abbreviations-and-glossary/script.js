// ═══ Postext Cookbook · Nº 236 · A thesis's abbreviations, symbols and glossary ═══
// https://postext.dev/en/cookbook/thesis-abbreviations-and-glossary
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.123.0
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'thesis-abbreviations-and-glossary';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: ink, one leaf green for kickers and folios, a grey for heads
const palette = {
  ink: '#1d211c', // text: a green-tinted near-black
  leaf: '#2f6b3a', // the one accent
  muted: '#646b62', // running heads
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

// #region opener: the part of the thesis as a kicker, the title, a short rule
const opener = {
  enabled: true,
  minHeight: mm(46),
  slot: {
    elements: [
      { kind: 'text', id: 'kicker', content: '{attr.chapter}', fontFamily: SANS,
        fontSize: pt(8.5), fontWeight: 700, letterSpacing: pt(1.6), textTransform: 'uppercase',
        color: col('leaf'), align: 'left',
        placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(10) } } },
      { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
        fontSize: pt(24), lineHeight: 1.1, fontWeight: 600, color: col('ink'), align: 'left',
        placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
          size: { width: mm(110), height: 'auto' } } },
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('leaf'),
        placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(5) },
          size: { width: mm(14) } } },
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
  ],
};
const footer = {
  elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener',
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
  })],
};
// #endregion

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
    fontFamily: SERIF, fontSize: pt(10.5), lineHeight: pt(15), color: col('ink'),
    textAlign: 'justify', firstLineIndent: pt(12), paragraphSpacing: false, italicColor: col('ink'),
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: {
    fontFamily: SANS, color: col('ink'), fontWeight: 700,
    levels: [
      { level: 1, fontFamily: SERIF, fontSize: pt(24), breakBefore: { parity: 'odd' },
        advancedDesign: opener },
      { level: 2, fontSize: pt(11.5), lineHeight: pt(15), color: col('leaf'),
        marginTop: pt(15), marginBottom: pt(4) },
    ],
  },
  // #region entry: how each entry of a list is set
  paragraphStyles: [
    { id: 'entry', fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(13), color: col('ink'),
      textAlign: 'left', firstLineIndent: pt(0), hangingIndent: mm(6), spaceBetween: pt(4),
      boldColor: col('leaf'), hyphenation: false },
  ],
  // #endregion
  glossary,
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '600', '700'],
  'Source Sans 3': ['400', '600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
const title = t({ en: 'Light and leaf pigment', es: 'La luz y el pigmento de la hoja' });
showPages(doc, { title });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
