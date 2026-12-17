// ═══ Postext Cookbook · Nº 249 · One variable font, five styles from its axes ═════════
// https://postext.dev/en/cookbook/variable-font-axes
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Roboto Flex (SIL OFL 1.1) · Needs postext ≥ 1.139.11
// A magazine feature set in one file: Roboto Flex, a variable font with axes for weight,
// width, optical size, slant and grade. fontVariations names a style at chosen axes; the
// layout measures it at those axes and the PDF embeds a static instance of each.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'variable-font-axes';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Graphite on white, warm stone for the opener band and panels, signal orange for accents.
const palette = {
  ink: '#1d1f22', // text
  accent: '#d4521c', // kicker, rules, pull quotes, folios
  muted: '#5f646b', // standfirst, running heads, colophon
  tint: '#f2efe9', // opener band, specimen callout, table striping
  rule: '#d8d3c9', // hairlines and table rules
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
  { name: 'Flex Headline', family: FLEX,
    axes: { wdth: 25, wght: 1000 } }, // narrow black display headline
  { name: 'Flex Standfirst', family: FLEX,
    axes: { wdth: 151, wght: 300 } }, // wide light lead paragraph
  { name: 'Flex Quote', family: FLEX,
    instance: 'Italic', axes: { wdth: 112 } }, // Italic instance, slightly widened
  { name: 'Flex Kicker', family: FLEX,
    axes: { wdth: 50, GRAD: 150 } }, // condensed headings & kicker, darkened via grade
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
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'justify', firstLineIndent: em(1), indentAfterHeading: false,
  hyphenation: { enabled: true }, optimalLineBreaking: true,
  avoidWidows: true, avoidOrphans: true, avoidRunts: true,
};
// #endregion

// #region styles: a condensed headline, a wide standfirst, an italic quote
const BAND_H = t({ en: 74, es: 104 }); // mm from the trim top to the foot of the stone band
const opener = { enabled: true, minHeight: mm(BAND_H - MARGIN - 2), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('tint') },
    placement: { anchor: { to: 'page', edge: 'top-left' },
      size: { width: 'fill', height: mm(BAND_H) } } },
  { kind: 'rule', id: 'band-rule', direction: 'horizontal', thickness: pt(0.75), color: col('rule'),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { y: mm(BAND_H) },
      size: { width: 'fill' } } },
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Flex Kicker',
    fontSize: pt(9), fontWeight: 700, letterSpacing: pt(1.4), textTransform: 'uppercase',
    color: col('accent'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(-4) } } },
  { kind: 'text', id: 'axes', content: '{attr.axes}', fontFamily: 'Flex Kicker',
    fontSize: pt(7.5), fontWeight: 400, letterSpacing: pt(1), textTransform: 'uppercase',
    color: col('muted'), align: 'right',
    placement: { anchor: { to: 'container', edge: 'top-right' }, offset: { y: mm(-3.5) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Flex Headline',
    fontSize: pt(96), lineHeight: 0.92, color: col('ink'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(3) },
      size: { width: 'fill' } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(2.5), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(5) },
      size: { width: mm(26) } } },
] } };
const headingStyles = [{ id: 'feature', span: 'page', marginBottom: pt(LEAD),
  advancedDesign: opener }];
const paragraphStyles = [
  { id: 'standfirst', fontFamily: 'Flex Standfirst', fontSize: pt(13), lineHeight: pt(19),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginBottom: pt(LEAD) },
  { id: 'quote', fontFamily: 'Flex Quote', fontSize: pt(15), lineHeight: pt(2 * LEAD),
    color: col('accent'), textAlign: 'left', firstLineIndent: pt(0),
    marginTop: pt(LEAD / 2), marginBottom: pt(LEAD / 2) },
  { id: 'colophon', fontFamily: FLEX, fontSize: pt(7.5), lineHeight: pt(10.5),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD) },
];
const headings = { fontFamily: 'Flex Kicker', color: col('ink'), levels: [
  { level: 2, fontSize: pt(11), lineHeight: pt(LEAD), fontWeight: 700,
    marginTop: pt(LEAD), marginBottom: pt(0) },
] };
// #endregion

const calloutStyles = [{
  id: 'specimen', title: t({ en: 'Reading the axes', es: 'Cómo leer los ejes' }),
  background: col('tint'),
  stripe: { enabled: true, side: 'left', width: pt(2.5), color: col('accent') },
  padding: { top: mm(3.5), right: mm(4.5), bottom: mm(3.5), left: mm(4.5) },
  titleStyle: { fontFamily: 'Flex Kicker', fontSize: pt(8.5), fontWeight: 700,
    letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('accent') },
  body: { fontFamily: FLEX, fontSize: pt(8.5), lineHeight: pt(11.5), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), textAlign: 'left', firstLineIndent: pt(0) },
}];
const tableStyle = {
  rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
  headerBackground: col('ink'), headerColor: col('paper'),
  headerFontFamily: 'Flex Kicker', headerFontSize: pt(7.5),
  bodyFontFamily: FLEX, bodyFontSize: pt(7.5), bodyColor: col('ink'),
  bodyAlternateBackgroundEnabled: true, bodyAlternateBackground: col('tint'),
  cellPadding: mm(1.15),
};

const header = { elements: [
  { kind: 'text', id: 'head', content: '{title}', pages: 'body', fontFamily: 'Flex Kicker',
    fontSize: pt(7.5), letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(MARGIN), y: mm(11) } } },
  { kind: 'text', id: 'section', content: '{firstMark.h2}', pages: 'body',
    fontFamily: 'Flex Kicker', fontSize: pt(7.5), letterSpacing: pt(1.1),
    textTransform: 'uppercase', color: col('muted'), align: 'right',
    placement: { anchor: { to: 'page', edge: 'top-right' },
      offset: { x: mm(-MARGIN), y: mm(11) } } },
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'),
    placement: { anchor: { to: 'page', edge: 'top-left' },
      offset: { x: mm(MARGIN), y: mm(15.5) }, size: { width: mm(TRIM_W - 2 * MARGIN) } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: FLEX, fontWeight: 700,
    fontSize: pt(8.5), color: col('accent'),
    placement: { anchor: { to: 'page', edge: 'bottom-right' },
      offset: { x: mm(-MARGIN), y: mm(-10) } } },
] };
// Reflowable HTML view: keep the headline and axis strip clean on narrower screens.
const FLOW_BAND_H = t({ en: 64, es: 86 });
const flowEl = (el) => {
  if (el.id === 'band') return { ...el, placement: { ...el.placement,
    size: { width: 'fill', height: mm(FLOW_BAND_H) } } };
  if (el.id === 'band-rule') return { ...el, placement: { ...el.placement,
    offset: { y: mm(FLOW_BAND_H) } } };
  if (el.id === 'axes') return { ...el, fontSize: pt(6.5), letterSpacing: pt(0.5) };
  if (el.id === 'title') return { ...el, fontSize: pt(72) };
  return el;
};
const htmlViewer = { overrides: { headingStyles: [{
  id: 'feature', span: 'page', marginBottom: pt(LEAD),
  advancedDesign: { enabled: true, minHeight: mm(FLOW_BAND_H - MARGIN - 2),
    slot: { elements: opener.slot.elements.map(flowEl) } },
}] } };

const config = {
  locale: t({ en: 'en-us', es: 'es' }), colorPalette, page, layout, bodyText, fontVariations,
  headingStyles, paragraphStyles, headings, calloutStyles, tableStyle, header, footer, htmlViewer,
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
