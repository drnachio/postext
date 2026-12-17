// ═══ Postext Cookbook · Nº 230 · Clickable folios, headers, and images ═══════════════
// https://postext.dev/en/cookbook/clickable-folios-and-images
// Code: MIT · Text: Postext Cookbook (CC BY 4.0) · Art: original
// Fonts: Newsreader, Inter (SIL OFL 1.1) · Needs postext ≥ 1.139.5
//
// A digital harbour handbook whose folio pills and running titles jump back to the
// table of contents (#toc), whose compass emblem and plates inherit Resource.link,
// and whose second figure overrides its link per placement (#beacons).
import { buildDocumentWithFonts, renderPageToCanvas,
  registerResourceImage } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'clickable-folios-and-images';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = {
  ink: '#1c242c', navy: '#1b3850', ochre: '#8f4c12', muted: '#4d5e6d',
  paper: '#f5f1e6', tint: '#e4ecf0', rule: '#c4d1da',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.navy })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [TEXT, SANS] = ['Newsreader', 'Inter'];
const LEAD = 14.2;

// #region art: crisp vector hydrographic compass rose for running heads and frontispiece
const EMBLEM_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <circle cx="32" cy="32" r="28" fill="none" stroke="#1b3850" stroke-width="2.2"/>
  <circle cx="32" cy="32" r="23.5" fill="none" stroke="#c4d1da" stroke-width="1"/>
  <polygon points="32,12 36.5,27.5 52,32 36.5,36.5 32,52 27.5,36.5 12,32 27.5,27.5"
    fill="#4d5e6d" opacity="0.4"/>
  <polygon points="32,7 36,32 32,57 28,32" fill="#1b3850"/>
  <polygon points="7,32 32,28 57,32 32,36" fill="#4d5e6d"/>
  <circle cx="32" cy="32" r="4.2" fill="#f5f1e6" stroke="#1b3850" stroke-width="1.6"/>
  <circle cx="32" cy="32" r="1.6" fill="#8f4c12"/>
</svg>`;
// #endregion

const at = (edge, y, size) => ({ anchor: { to: 'container', edge }, offset: { y: pt(y) }, size });
const plate = (id, fileId, altText, caption) => ({
  id, typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, altText, caption,
  link: 'https://postext.dev', // inherited by ::resource unless overridden per placement
  bitmap: { fileId, format: 'jpeg', width: 1248, height: 832 },
  placement: { position: 'here', width: 0.9, align: 'center' },
});

// #region answer: clickable links on folios (#toc), header elements, and image resources
const resources = [
  { id: 'emblem', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
    altText: t({ en: 'Harbour Survey compass rose', es: 'Rosa de los vientos portuaria' }),
    link: 'https://postext.dev', // inherited by DesignImageElement in headers & frontispiece
    svg: { fileId: 'emblem.svg', width: 64, height: 64 } },
  plate('beacon', 'beacon-approach-1248.jpg',
    t({ en: 'Stone breakwater lighthouse overlooking harbour channel buoys',
      es: 'Faro de piedra en el espigón frente a las boyas de la canal' }),
    t({ en: 'West Mole lantern and buoys. Select for Notices (postext.dev).',
      es: 'Fanal del dique oeste y boyas. Pulsa para abrir Avisos (postext.dev).' })),
  plate('station', 'tide-station-1248.jpg',
    t({ en: 'Stone harbour tide-gauge pavilion on a granite quay with copper stilling well',
      es: 'Caseta mareográfica de piedra en muelle de granito con pozo de calma' }),
    t({ en: 'Custom-House Quay tide pavilion. Select plate to jump back to Coastal Beacons.',
      es: 'Caseta mareográfica del Muelle de la Aduana. Pulsa para volver a Balizas costeras.' })),
];

const header = { elements: [
  { kind: 'image', id: 'hdr-emblem', resourceId: 'emblem', pages: 'body', // inherits Resource.link
    placement: at('bottom-left', -10, { width: mm(6.2), height: mm(6.2) }) },
  { kind: 'text', id: 'hdr-title', content: '{chapterTitle}', pages: 'body', link: '#toc',
    fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(0.25),
    color: col('muted'), placement: at('bottom-right', -11, { width: 'auto', height: 'auto' }) },
  { kind: 'rule', id: 'hdr-rule', pages: 'body', direction: 'horizontal', color: col('rule'),
    thickness: pt(0.5), placement: at('bottom-left', -5, { width: 'fill' }) },
] };

const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', link: '#toc', // jumps to :::toc
    fontFamily: SANS, fontSize: pt(8), fontWeight: 600, color: col('navy'),
    box: { backgroundColor: col('tint'), borderColor: col('rule'), borderWidth: pt(0.5),
      borderRadius: mm(1.8),
      padding: { top: pt(2), bottom: pt(2), left: pt(6.5), right: pt(6.5) } },
    placement: at('top', 10, { width: 'auto', height: 'auto' }) },
] };
// #endregion

const stationRows = t({
  en: [['Station', 'Light character', 'Elevation', 'Range'],
    ['West Mole Head', 'Fl(2) W 10s', '18.4 m', '14 M'],
    ['Outer Spit', 'Oc WRG 6s', '11.2 m', '10 M'],
    ['East Skerry Buoy', 'Q(3) G 10s', '4.6 m', '6 M'],
    ['Fairway Leading', 'Iso W 4s', '22.0 m', '16 M']],
  es: [['Estación', 'Apariencia', 'Elevación', 'Alcance'],
    ['Morro Dique Oeste', 'GpD(2) B 10s', '18,4 m', '14 M'],
    ['Punta Exterior', 'Oc BVR 6s', '11,2 m', '10 M'],
    ['Boya Bajo del Este', 'GpCt(3) V 10s', '4,6 m', '6 M'],
    ['Enfilación Canal', 'Iso B 4s', '22,0 m', '16 M']],
});
resources.push({
  id: 'stations', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
  altText: t({ en: 'Approach beacon light characters, elevations, and nominal ranges',
    es: 'Apariencias, elevaciones y alcances nominales de las balizas de aproximación' }),
  caption: t({ en: 'Primary approach beacons and nominal ranges in clear visibility.',
    es: 'Balizas de aproximación y alcances nominales en tiempo claro.' }),
  placement: { position: 'here', width: 1, align: 'center' },
  table: { model: { headerRowCount: 1, columnWidths: [3.4, 2.8, 1.9, 1.9],
    rows: stationRows.map((r) => r.map((content, c) => ({ content,
      ...(c >= 2 && { align: 'right' }) }))) } },
});

// #region opener: maritime chapter opener and clickable frontispiece
const rule = (id, edge, thickness, color, width = 'fill') => ({
  kind: 'rule', id, direction: 'horizontal', thickness: pt(thickness), color: col(color),
  placement: { anchor: { to: 'container', edge }, size: { width } },
});
const tx = (id, content, anchor, y, w, style) => ({ kind: 'text', id, content, align: 'left',
  ...style, placement: { anchor, offset: { y: mm(y) }, size: { width: w } } });
const KICK = { fontFamily: SANS, fontSize: pt(7.4), fontWeight: 700, letterSpacing: pt(1.1),
  textTransform: 'uppercase', color: col('ochre') };
const HEAD = { fontFamily: SANS, fontSize: pt(21), fontWeight: 700, lineHeight: 1.1,
  color: col('navy') };
const DECK = { fontFamily: TEXT, italic: true, fontSize: pt(9.8), color: col('muted') };

const frontOpener = { enabled: true, minHeight: mm(35), slot: { elements: [
  rule('f-top', 'top-left', 2.2, 'navy'),
  { kind: 'image', id: 'f-emblem', resourceId: 'emblem', // inherits Resource.link
    placement: { anchor: { to: 'container', edge: 'top-right' }, offset: { y: mm(4.5) },
      size: { width: mm(13), height: mm(13) } } },
  tx('f-kicker', '{attr.kicker}', { to: 'container', edge: 'top-left' }, 4.5, mm(95), KICK),
  tx('f-title', '{titleText}', { to: '#f-kicker', edge: 'below' }, 2, mm(95), HEAD),
  tx('f-sub', '{attr.subtitle}', { to: '#f-title', edge: 'below' }, 1.8, mm(95), DECK),
  rule('f-bot', 'bottom-left', 0.5, 'rule'),
] } };

const chapterOpener = { enabled: true, minHeight: mm(24), slot: { elements: [
  rule('c-bar', 'top-left', 2, 'ochre', mm(16)),
  tx('c-kicker', '{attr.kicker}', { to: '#c-bar', edge: 'below' }, 2.2, 'fill', KICK),
  tx('c-title', '{titleText}', { to: '#c-kicker', edge: 'below' }, 1.5, 'fill',
    { ...HEAD, fontSize: pt(22) }),
  tx('c-deck', '{attr.deck}', { to: '#c-title', edge: 'below' }, 1.4, 'fill', DECK),
  rule('c-rule', 'bottom-left', 0.5, 'rule'),
] } };
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es' }), colorPalette, header, footer,
  page: { sizePreset: 'custom', width: mm(148), height: mm(210), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(22), bottom: mm(22), left: mm(18), right: mm(16), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: TEXT, fontSize: pt(9.8), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('navy'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: true, optimalLineBreaking: true, avoidRunts: true, widows: 2, orphans: 2 },
  toc: {
    levels: [
      { level: 1, fontFamily: SANS, fontSize: pt(10), fontWeight: 600, color: col('navy'),
        marginTop: pt(7) },
      { level: 2, fontFamily: TEXT, fontSize: pt(9.5), italic: true, color: col('ink'),
        indent: mm(6) },
    ],
    pageNumber: { fontFamily: SANS, fontSize: pt(8.5), fontWeight: 600, color: col('navy') },
    leader: { char: '. ', gap: mm(2), color: col('rule') },
  },
  headingStyles: [{ id: 'front', numbered: false, toc: false, fontFamily: SANS,
    fontSize: pt(21), fontWeight: 700, color: col('navy'), marginTop: pt(0), marginBottom: pt(12),
    advancedDesign: frontOpener, header: { elements: [] }, footer: { elements: [] } }],
  headings: { fontFamily: SANS, fontWeight: 700, color: col('navy'), levels: [
    { level: 1, fontSize: pt(22), lineHeight: pt(25), breakBefore: { enabled: true, parity: 'any' },
      marginTop: pt(0), marginBottom: pt(12), advancedDesign: chapterOpener },
    { level: 2, fontSize: pt(11), lineHeight: pt(LEAD), fontWeight: 700, color: col('navy'),
      marginTop: pt(LEAD * 0.85), marginBottom: pt(3.5) },
  ] },
  calloutStyles: [{ id: 'nav', background: col('tint'), borderRadius: mm(1),
    stripe: { enabled: true, side: 'left', width: pt(2.5), color: col('navy') },
    padding: { top: mm(3), right: mm(4), bottom: mm(3), left: mm(4) },
    marginTop: pt(12), marginBottom: pt(10),
    titleStyle: { fontFamily: SANS, fontSize: pt(7.6), fontWeight: 700,
      textTransform: 'uppercase', letterSpacing: pt(1), color: col('navy') },
    body: { fontFamily: TEXT, fontSize: pt(9.2), lineHeight: pt(13.2), color: col('ink'),
      firstLineIndent: pt(0), boldColor: col('ink'), italicColor: col('ink') } }],
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    headerBackground: col('navy'), headerColor: col('paper'), headerFontFamily: SANS,
    headerFontSize: pt(7.8), headerFontWeight: 600, bodyFontFamily: SANS, bodyFontSize: pt(8),
    bodyColor: col('ink'), cellPadding: mm(1.3) },
  captionStyle: { fontFamily: SANS, fontSize: pt(7.8), lineHeight: pt(11), color: col('muted'),
    gap: mm(2), labelColor: col('navy') },
  paragraphStyles: [{ id: 'colophon', fontFamily: SANS, fontSize: pt(7.4), lineHeight: pt(11),
    color: col('muted'), firstLineIndent: pt(0), marginTop: pt(10), hyphenation: false }],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i'], Inter: ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region build: load art in parallel, build, and export an accessible PDF
await Promise.all([loadSvg('emblem.svg', EMBLEM_SVG),
  loadImage('beacon-approach-1248.jpg', asset('beacon-approach-1248.jpg')),
  loadImage('tide-station-1248.jpg', asset('tide-station-1248.jpg'))]);
const doc = await buildDocumentWithFonts({ markdown, resources }, config,
  { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'Clickable folios, headers, and images',
  es: 'Folios, encabezados e imágenes clicables' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, accessible: true,
  resourceBytes: imageBytes }), `${RECIPE}.pdf`);
// #endregion

// @kit core fonts viewer pdf images
