// ═══ Postext Cookbook · Nº 250 · Colour emoji printed as vectors ═══════════════════
// https://postext.dev/en/cookbook/colour-emoji-in-print
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Fraunces, Nunito Sans, Noto Color Emoji (SIL OFL 1.1) · Needs postext ≥ 1.139.11
// An allotment society's monthly letter with emoji in its headings, lists and text.
// symbolFont names Noto Color Emoji, a COLRv1 colour font: the canvas draws it in colour,
// and the PDF paints each emoji as vector shapes and gradients over text that still reads.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'colour-emoji-in-print';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Leaf green and soft clay on warm off-white: a double-sided sheet pinned to the hut board.
const palette = {
  ink: '#1f2a1f', // text
  leaf: '#2f6b3a', // the title, the headings, the bullets
  clay: '#b4542f', // the kicker, the masthead rule
  tint: '#f3f1e5', // the masthead band
  rule: '#d8d4c3', // the running-head hairline
  muted: '#5c665c', // running head, sign-off, colophon, folio
  paper: '#fbfaf4',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'leaf (defaults)', value: { hex: palette.leaf, model: 'hex' } },
];
const [SERIF, SANS] = ['Fraunces', 'Nunito Sans'];
const [BODY, LEAD, MARGIN, BAND_H] = [9.5, 13.3, 14.5, 33]; // pt, pt, mm, mm

// #region page: A5, one column of 119 mm
const page = {
  width: mm(148), height: mm(210), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(16), bottom: mm(15.5), left: mm(MARGIN), right: mm(MARGIN) },
};
const bodyText = {
  fontFamily: SANS, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('leaf'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'left', firstLineIndent: pt(0), paragraphSpacing: pt(5.5),
  avoidWidows: true, avoidOrphans: true, avoidRunts: true,
};
// #endregion

// #region heads: a tinted masthead band, and headings led by an emoji
const opener = { enabled: true, minHeight: mm(BAND_H - 13), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('tint') },
    placement: { anchor: { to: 'page', edge: 'top-left' },
      size: { width: 'fill', height: mm(BAND_H) } } },
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS, fontWeight: 700,
    fontSize: pt(7.8), letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('clay'),
    align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(-7) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF, fontWeight: 700,
    fontSize: pt(28), lineHeight: 1.05, color: col('leaf'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(1.5) },
      size: { width: 'fill' } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.2), color: col('clay'),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { y: mm(BAND_H) },
      size: { width: 'fill' } } },
] } };
const headings = { fontFamily: SERIF, fontWeight: 600, color: col('leaf'), levels: [
  { level: 1, breakBefore: { enabled: false }, marginBottom: pt(5) },
  { level: 2, fontSize: pt(12), lineHeight: pt(15.5), marginTop: pt(10), marginBottom: pt(2.5) },
] };
const headingStyles = [{ id: 'letter', advancedDesign: opener }];
const paragraphStyles = [
  { id: 'signoff', fontSize: pt(8.5), lineHeight: pt(12.5), color: col('muted'),
    italic: true, marginTop: pt(10) },
  { id: 'colophon', fontSize: pt(7.2), lineHeight: pt(10), color: col('muted'),
    marginTop: pt(4) },
];
// #endregion

const header = { elements: [
  { kind: 'text', id: 'head-title', content: '{title}', parity: 'even', fontFamily: SANS,
    fontWeight: 700, fontSize: pt(7.2), letterSpacing: pt(1.1), textTransform: 'uppercase',
    color: col('muted'),
    placement: { anchor: { to: 'page', edge: 'top-left' },
      offset: { x: mm(MARGIN), y: mm(8) } } },
  { kind: 'text', id: 'head-issue', content: t({ en: 'May', es: 'Mayo' }), parity: 'even',
    fontFamily: SANS, fontWeight: 700, fontSize: pt(7.2), letterSpacing: pt(1.1),
    textTransform: 'uppercase', color: col('clay'), align: 'right',
    placement: { anchor: { to: 'page', edge: 'top-right' },
      offset: { x: mm(-MARGIN), y: mm(8) } } },
  { kind: 'rule', id: 'head-rule', parity: 'even', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'),
    placement: { anchor: { to: 'page', edge: 'top-left' },
      offset: { x: mm(MARGIN), y: mm(12) }, size: { width: mm(148 - 2 * MARGIN) } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: SANS, fontWeight: 700,
    fontSize: pt(8), color: col('muted'),
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-8.5) } } },
] };
// Reflowable HTML view: hide print running head and page folio on scrolling screens.
const htmlViewer = { overrides: { header: { elements: [] }, footer: { elements: [] } } };

// #region answer: a colour emoji font as the symbol font
// Neither Fraunces nor Nunito Sans has emoji. symbolFont lists Noto Color Emoji after every
// family, so each emoji is set from it at the size of its text. Since postext 1.134 the PDF
// draws a COLRv0 or COLRv1 glyph (and an SVG-in-OpenType one) as vectors: clips, fills and
// gradients from HarfBuzz's paint calls, over the glyph written invisible so it copies.
const EMOJI = 'Noto Color Emoji';
const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  symbolFont: EMOJI,
  colorPalette, page, bodyText, headings, headingStyles, paragraphStyles,
  header, footer, htmlViewer,
  layout: { layoutType: 'single' }, // the default is two columns
  unorderedLists: {
    color: col('leaf'), marginTop: pt(2), marginBottom: pt(2), itemSpacing: pt(1.5),
  },
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use
  Fraunces: ['600', '700'], // SERIF: the title and the headings
  'Nunito Sans': ['400', '400i', '700'], // SANS: the text, the kicker, the sign-off
  'Noto Color Emoji': ['400'], // the symbol font: one face for every weight and slant
};
// #region fonts: the COLRv1 emoji, cut to the twenty the letter uses
// Fontsource serves Noto Color Emoji as SVG-in-OpenType, which Chrome does not draw. The
// recipe carries a COLRv1 cut of it (Google's own colour format, which Chrome draws and
// postext-pdf paints), with only the emoji of this letter, 18 KB.
const EMOJI_FILE = asset('noto-color-emoji-garden.woff2');
const fonts = { ...kitFonts(FONTS), resolve: async (family, ...face) =>
  (family === EMOJI ? [{ source: EMOJI_FILE }] : fontsourceResolver(family, ...face)) };
const pdfFonts = async (family, ...face) => (family !== EMOJI
  ? fontsourceProvider(family, ...face)
  : (pdfFonts.emoji ??= fetch(EMOJI_FILE).then((r) => r.arrayBuffer())
    .then((buf) => decompressWoff2(new Uint8Array(buf)))));
// #endregion

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, fonts);
showPages(doc, { title: t({ en: 'The Plot Letter', es: 'La Hoja del Huerto' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: pdfFonts }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
