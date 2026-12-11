// ═══ Postext Cookbook · Nº 230 · Clickable folios, headers, and images ═══════════════
// https://postext.dev/en/cookbook/clickable-folios-and-images
// Code: MIT · Text: Postext Cookbook (CC BY 4.0)
// Fonts: Newsreader, Inter (SIL OFL 1.1) · Needs postext ≥ 1.119.0
//
// A digital harbour handbook whose folio on every page jumps back to the table of contents
// (#toc), whose header emblem links to postext.dev, and whose figures carry clickable links.
import { buildDocumentWithFonts, renderPageToCanvas,
  registerResourceImage } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'clickable-folios-and-images';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#1d242b', navy: '#1f3a52', muted: '#5c6b78',
  paper: '#f7f5ef', tint: '#e4ecf1', rule: '#c9d6df' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.navy })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [TEXT, SANS] = ['Newsreader', 'Inter'];
const LEAD = 14.5;

const EMBLEM_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <circle cx="32" cy="32" r="28" fill="none" stroke="#1f3a52" stroke-width="3"/>
  <polygon points="32,10 38,32 32,54 26,32" fill="#1f3a52"/>
  <polygon points="10,32 32,26 54,32 32,38" fill="#5c6b78" opacity="0.65"/>
  <circle cx="32" cy="32" r="4" fill="#f7f5ef"/>
</svg>`;

const at = (edge, y, size) => ({ anchor: { to: 'container', edge }, offset: { y: pt(y) }, size });

// #region answer: clickable links on folios (#toc), header elements, and image resources
const resources = [{
  id: 'emblem', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
  altText: t({ en: 'Harbour Survey compass emblem', es: 'Emblema del Servicio Portuario' }),
  caption: t({ en: 'Compass emblem linking to postext.dev (or #beacons below).',
    es: 'Emblema que enlaza con postext.dev (o con #beacons más adelante).' }),
  link: 'https://postext.dev', // inherited by DesignImageElement and every ::resource embed
  svg: { fileId: 'emblem.svg', width: 64, height: 64 },
  placement: { position: 'here', width: 0.24, align: 'center' },
}];

const header = { elements: [
  { kind: 'image', id: 'hdr-emblem', resourceId: 'emblem', pages: 'body', // inherits Resource.link
    placement: at('bottom-left', -10, { width: mm(6), height: mm(6) }) },
  { kind: 'text', id: 'hdr-title', content: '{chapterTitle}', pages: 'body', link: '#toc',
    fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, color: col('muted'),
    placement: at('bottom-right', -11, { width: 'auto', height: 'auto' }) },
  { kind: 'rule', id: 'hdr-rule', pages: 'body', direction: 'horizontal', color: col('rule'),
    thickness: pt(0.75), placement: at('bottom-left', -5, { width: 'fill' }) },
] };

const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', link: '#toc', // jumps to :::toc
    fontFamily: SANS, fontSize: pt(8), fontWeight: 600, color: col('navy'),
    box: { backgroundColor: col('tint'), borderRadius: mm(1.5),
      padding: { top: pt(2), bottom: pt(2), left: pt(6), right: pt(6) } },
    placement: at('top', 10, { width: 'auto', height: 'auto' }) },
] };
// #endregion

const toc = {
  levels: [
    { level: 1, fontFamily: SANS, fontSize: pt(10), fontWeight: 600, color: col('navy'),
      marginTop: pt(6) },
    { level: 2, fontFamily: TEXT, fontSize: pt(9.5), italic: true, indent: mm(6) },
  ],
  pageNumber: { fontFamily: SANS, fontSize: pt(8.5), fontWeight: 600, color: col('navy') },
  leader: { char: '. ', gap: mm(2), color: col('rule') },
};

const config = {
  locale: t({ en: 'en-us', es: 'es' }),
  colorPalette, toc, header, footer,
  page: { sizePreset: 'custom', width: mm(148), height: mm(210), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(22), bottom: mm(22), left: mm(18), right: mm(16), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: TEXT, fontSize: pt(10), lineHeight: pt(LEAD), color: col('ink'),
    firstLineIndent: mm(4), indentAfterHeading: false },
  headingStyles: [{ id: 'front', numbered: false, toc: false, fontFamily: SANS,
    fontSize: pt(17), fontWeight: 700, color: col('navy'), marginTop: pt(0), marginBottom: pt(10),
    header: { elements: [] }, footer: { elements: [] } }],
  headings: { fontFamily: SANS, fontWeight: 700, color: col('navy'), levels: [
    { level: 1, fontSize: pt(17), lineHeight: pt(21), breakBefore: { enabled: true, parity: 'any' },
      marginTop: pt(0), marginBottom: pt(10) },
    { level: 2, fontSize: pt(11.5), lineHeight: pt(LEAD), fontWeight: 600, color: col('muted'),
      marginTop: pt(LEAD), marginBottom: pt(4) },
  ] },
  captionStyle: { fontFamily: SANS, fontSize: pt(7.8), color: col('muted'), gap: mm(2),
    labelColor: col('navy') },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';
await loadSvg('emblem.svg', EMBLEM_SVG);

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i', '700'], Inter: ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config,
  { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'Clickable folios, headers, and images',
  es: 'Folios, encabezados e imágenes clicables' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, accessible: true,
  resourceBytes: imageBytes }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images
