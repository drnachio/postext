// ═══ Postext Cookbook · Nº 250 · Colour emoji printed as vectors ═══════════════════
// https://postext.dev/en/cookbook/colour-emoji-in-print
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Fraunces, Nunito Sans, Noto Color Emoji (SIL OFL 1.1) · Needs postext ≥ 1.135.0
// An allotment society's monthly letter with emoji in its headings, lists and text.
// symbolFont names Noto Color Emoji, a COLRv1 colour font: the canvas draws it in colour,
// and the PDF paints each emoji as vector shapes and gradients over text that still reads.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'colour-emoji-in-print';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Leaf green and a soft clay on off-white: a letter pinned to the board in the hut.
const palette = {
  ink: '#1f2a1f', // text
  leaf: '#2f6b3a', // the title, the headings, the bullets
  clay: '#b4542f', // the kicker, the rule
  muted: '#5c665c', // the sign-off, the folio
  paper: '#fbfaf4',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'leaf (defaults)', value: { hex: palette.leaf, model: 'hex' } },
];
const [SERIF, SANS] = ['Fraunces', 'Nunito Sans'];
const [BODY, LEAD, MARGIN] = [10, 15, 16]; // pt, pt, mm

// #region answer: a colour emoji font as the symbol font
// Neither Fraunces nor Nunito Sans has emoji. symbolFont lists Noto Color Emoji after every
// family, so each emoji is set from it at the size of its text. Since postext 1.135 the PDF
// draws a COLRv0 or COLRv1 glyph (and an SVG-in-OpenType one) as vectors: clips, fills and
// gradients from HarfBuzz's paint calls, over the glyph written invisible so it copies.
const EMOJI = 'Noto Color Emoji';
// #endregion

// #region page: A5, one column of 116 mm
const page = {
  width: mm(148), height: mm(210), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(MARGIN + 4), bottom: mm(MARGIN + 6), left: mm(MARGIN), right: mm(MARGIN) },
};
const bodyText = {
  fontFamily: SANS, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('leaf'), textAlign: 'left', firstLineIndent: pt(0),
  paragraphSpacing: pt(LEAD / 2),
};
// #endregion

// #region heads: a serif title with its kicker, and headings led by an emoji
const opener = { enabled: true, minHeight: mm(28), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS, fontWeight: 700,
    fontSize: pt(8), letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('clay'),
    align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF, fontWeight: 700,
    fontSize: pt(32), lineHeight: 1.05, color: col('leaf'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(2) },
      size: { width: 'fill' } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.2), color: col('clay'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4) },
      size: { width: 'fill' } } },
] } };
const headings = { fontFamily: SERIF, fontWeight: 600, color: col('leaf'), levels: [
  { level: 1, breakBefore: { enabled: false }, marginBottom: pt(LEAD / 2) },
  { level: 2, fontSize: pt(13), lineHeight: pt(LEAD + 3), marginTop: pt(LEAD),
    marginBottom: pt(4) },
] };
const headingStyles = [{ id: 'letter', advancedDesign: opener }];
const paragraphStyles = [
  { id: 'signoff', fontSize: pt(8.5), lineHeight: pt(13), color: col('muted'),
    italic: true, marginTop: pt(LEAD) },
];
// #endregion

const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: SANS, fontWeight: 700,
    fontSize: pt(8), color: col('muted'),
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-10) } } },
] };

const config = {
  locale: LANG, colorPalette, page, bodyText, headings, headingStyles, paragraphStyles,
  symbolFont: EMOJI, header: { elements: [] }, footer,
  layout: { layoutType: 'single' }, // the default is two columns
  unorderedLists: { color: col('leaf') },
};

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
  : decompressWoff2(new Uint8Array(await (await fetch(EMOJI_FILE)).arrayBuffer())));
// #endregion

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, fonts);
showPages(doc, { title: 'Emoji in print' });
offerPdf(() => renderToPdf(doc, { fontProvider: pdfFonts }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
