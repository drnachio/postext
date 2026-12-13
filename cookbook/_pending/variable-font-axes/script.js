// ═══ Postext Cookbook · Nº 249 · One variable font, five styles from its axes ═════════
// https://postext.dev/en/cookbook/variable-font-axes
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Roboto Flex (SIL OFL 1.1) · Needs postext ≥ 1.135.0
// A magazine feature set in one file: Roboto Flex, a variable font with axes for weight,
// width, optical size, slant and grade. fontVariations names a style at chosen axes; the
// layout measures it at those axes and the PDF embeds a static instance of each.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'variable-font-axes';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Graphite on white, one signal orange for the kicker, the rules and the folios.
const palette = {
  ink: '#1d1f22', // text
  accent: '#d4521c', // kicker, rules, folios
  muted: '#5f646b', // standfirst, captions, running heads
  tint: '#f2efe9', // the pull quote's panel
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
const FLEX = 'Roboto Flex';
const [TRIM_W, TRIM_H, MARGIN, LEAD] = [200, 260, 16, 12.5]; // mm, mm, mm, pt

// #region answer: name each style a point of the font's design space
// A variation family is a name for the variable font at chosen axes. `wght` follows the
// text's weight and `opsz` its size (in CSS px, as a browser sets it) unless a style names
// them; a named instance ("Italic") brings every axis it sets but those two.
const fontVariations = [
  { name: 'Flex Headline', family: FLEX, axes: { wdth: 25, wght: 1000 } },
  { name: 'Flex Standfirst', family: FLEX, axes: { wdth: 151, wght: 300 } },
  { name: 'Flex Quote', family: FLEX, instance: 'Italic', axes: { wdth: 112 } },
  { name: 'Flex Kicker', family: FLEX, axes: { wdth: 50, GRAD: 150 } },
];
// #endregion

// #region page: 200 × 260 mm, two columns of 81 mm on a 12.5 pt grid
const page = {
  width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(MARGIN + 6), bottom: mm(MARGIN + 4), left: mm(MARGIN), right: mm(MARGIN) },
};
const layout = { layoutType: 'double', gutterWidth: mm(6) };
// Body text at the font's own default width, with no axes named: its weight and its
// optical size come from the text itself, 9 pt regular, bold at 700, from the same file.
const bodyText = {
  fontFamily: FLEX, fontSize: pt(9), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), textAlign: 'justify', firstLineIndent: em(1),
  indentAfterHeading: false,
};
// #endregion

// #region styles: a condensed headline, a wide standfirst, an italic quote
const opener = { enabled: true, minHeight: mm(64), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Flex Kicker',
    fontSize: pt(9), fontWeight: 700, letterSpacing: pt(1.4), textTransform: 'uppercase',
    color: col('accent'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(4) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Flex Headline',
    fontSize: pt(96), lineHeight: 0.92, color: col('ink'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(3) },
      size: { width: 'fill' } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(2), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(5) },
      size: { width: mm(24) } } },
] } };
const headingStyles = [{ id: 'feature', span: 'page', marginBottom: pt(LEAD),
  advancedDesign: opener }];
const paragraphStyles = [
  { id: 'standfirst', fontFamily: 'Flex Standfirst', fontSize: pt(13), lineHeight: pt(19),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginBottom: pt(LEAD) },
  { id: 'quote', fontFamily: 'Flex Quote', fontSize: pt(15), lineHeight: pt(2 * LEAD),
    color: col('accent'), textAlign: 'left', firstLineIndent: pt(0),
    marginTop: pt(LEAD / 2), marginBottom: pt(LEAD / 2) },
];
const headings = { fontFamily: 'Flex Kicker', color: col('ink'), levels: [
  { level: 2, fontSize: pt(11), lineHeight: pt(LEAD), fontWeight: 700,
    marginTop: pt(LEAD), marginBottom: pt(0) },
] };
// #endregion

const header = { elements: [
  { kind: 'text', id: 'head', content: '{title}', pages: 'body', fontFamily: 'Flex Kicker',
    fontSize: pt(7.5), letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(MARGIN), y: mm(11) } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: FLEX, fontWeight: 700,
    fontSize: pt(8), color: col('accent'),
    placement: { anchor: { to: 'page', edge: 'bottom-right' },
      offset: { x: mm(-MARGIN), y: mm(-10) } } },
] };

const config = {
  locale: LANG, colorPalette, page, layout, bodyText, fontVariations, headingStyles,
  paragraphStyles, headings, header, footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
// #region fonts: the variable file, the same for every weight and style
// Fontsource ships Roboto Flex's variable font in its @fontsource-variable package: "full"
// holds every axis. The screen and the PDF take that one file for every face.
const VF = 'https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto-flex@5/files/'
  + 'roboto-flex-latin-full-normal.woff2';
const FONTS = { 'Roboto Flex': ['300', '400', '700', '1000'] }; // the weights the styles set
const fonts = { ...kitFonts(FONTS),
  resolve: async () => [{ source: VF, unicodeRange: kitRanges().latin }] };
// The PDF is handed the variable file as TrueType; postext-pdf writes a static instance
// per style, weight and size with HarfBuzz, so any viewer draws it.
const pdfFonts = async () => (pdfFonts.file ??= fetch(VF).then((r) => r.arrayBuffer())
  .then((buffer) => decompressWoff2(new Uint8Array(buffer))));
// #endregion

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, fonts);
showPages(doc, { title: 'Roboto Flex' });
offerPdf(() => renderToPdf(doc, { fontProvider: pdfFonts }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
