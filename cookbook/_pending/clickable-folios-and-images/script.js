// ═══ Postext Cookbook · Nº 230 · Clickable folios, headers, and images ═══════════════
// https://postext.dev/en/cookbook/clickable-folios-and-images
// Code: MIT · Text: Postext Cookbook (CC BY 4.0)
// Fonts: Newsreader, Inter (SIL OFL 1.1) · Needs postext ≥ 1.118.0
// A digital handbook whose folio on every page jumps back to the table of contents (#toc),
// whose header emblem links to the publisher site, and whose figures carry clickable links.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'clickable-folios-and-images';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = {
  ink: '#1d242b',
  navy: '#1f3a52',
  muted: '#5c6b78',
  paper: '#f7f5ef',
  tint: '#e9eef2',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'navy', value: { hex: palette.navy, model: 'hex' } },
];

// Inline SVG compass emblem used both in the running head and as a body figure.
const EMBLEM_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <circle cx="32" cy="32" r="28" fill="none" stroke="#1f3a52" stroke-width="3"/>
  <polygon points="32,10 38,32 32,54 26,32" fill="#1f3a52"/>
  <polygon points="10,32 32,26 54,32 32,38" fill="#5c6b78" opacity="0.65"/>
  <circle cx="32" cy="32" r="4" fill="#f7f5ef"/>
</svg>`;
const emblemUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(EMBLEM_SVG)}`;
const emblemBytes = new TextEncoder().encode(EMBLEM_SVG);

// #region answer: clickable links on folios (#toc), header elements, and image resources
const resources = [
  {
    id: 'emblem',
    typeId: 'figure',
    kind: 'svg',
    altText: t({ en: 'Harbour Survey compass emblem', es: 'Emblema de brújula del Servicio Portuario' }),
    caption: t({ en: 'Click the emblem to open postext.dev.', es: 'Haz clic en el emblema para abrir postext.dev.' }),
    link: 'https://postext.dev', // inherited by DesignImageElement and applied on every figure
    svg: { fileId: 'emblem-svg', width: 64, height: 64 },
    placement: { position: 'here', width: 0.25, align: 'center' },
    createdAt: 0,
    updatedAt: 0,
  },
];

const header = {
  elements: [
    {
      kind: 'image',
      id: 'hdr-emblem',
      resourceId: 'emblem', // inherits Resource.link -> https://postext.dev
      pages: 'body',
      placement: { anchor: { to: 'container', edge: 'bottom-left' }, offset: { y: pt(-10) }, size: { width: mm(6), height: mm(6) } },
    },
    {
      kind: 'text',
      id: 'hdr-title',
      content: '{chapterTitle}',
      pages: 'body',
      link: '#toc', // jumps back to the table of contents from any body page
      fontFamily: 'Inter',
      fontSize: pt(7.5),
      fontWeight: 600,
      color: col('muted'),
      placement: { anchor: { to: 'container', edge: 'bottom-right' }, offset: { y: pt(-11) }, size: { width: 'auto', height: 'auto' } },
    },
    {
      kind: 'rule',
      id: 'hdr-rule',
      pages: 'body',
      direction: 'horizontal',
      color: col('tint'),
      thickness: pt(0.75),
      placement: { anchor: { to: 'container', edge: 'bottom-left' }, offset: { y: pt(-6) }, size: { width: 'fill' } },
    },
  ],
};

const footer = {
  elements: [
    {
      kind: 'text',
      id: 'folio',
      content: '{pageNumber}',
      link: '#toc', // every page number jumps directly to :::toc (or an explicit {#toc})
      fontFamily: 'Inter',
      fontSize: pt(8),
      fontWeight: 600,
      color: col('navy'),
      box: { backgroundColor: col('tint'), borderRadius: mm(1.5), padding: { top: pt(2), bottom: pt(2), left: pt(6), right: pt(6) } },
      placement: { anchor: { to: 'container', edge: 'top' }, offset: { y: pt(10) }, size: { width: 'auto', height: 'auto' } },
    },
  ],
};
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es-es' }),
  colorPalette,
  page: {
    width: mm(148),
    height: mm(210),
    dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(22), bottom: mm(22), left: mm(18), right: mm(18), mirror: true },
  },
  bodyText: { fontFamily: 'Newsreader', fontSize: pt(10.5), lineHeight: 1.45, color: col('ink') },
  headings: {
    levels: [
      { level: 1, fontFamily: 'Inter', fontSize: pt(18), fontWeight: 700, color: col('navy'), breakBefore: { enabled: true, parity: 'any' } },
      { level: 2, fontFamily: 'Inter', fontSize: pt(12), fontWeight: 600, color: col('navy') },
    ],
  },
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i', '700'], Inter: ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const fonts = kitFonts(FONTS);
const doc = await buildDocumentWithFonts({ markdown, resources }, config, fonts);
const pdfBytes = await renderToPdf(doc, {
  fontProvider: fonts.pdf,
  accessible: true,
  resourceBytes: (id) => (id === 'emblem-svg' ? emblemBytes : undefined),
});
showPages(doc, {
  title: t({ en: 'Clickable folios and images', es: 'Folios e imágenes clicables' }),
  resourceImageUrl: (id) => (id === 'emblem-svg' ? emblemUrl : undefined),
  pdf: pdfBytes,
});

// @kit
