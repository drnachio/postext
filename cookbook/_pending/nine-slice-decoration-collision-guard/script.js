// ═══ Postext Cookbook · Nº 258 · Nine-slice bitmap frames and overlap guards ═══
// https://postext.dev/en/cookbook/nine-slice-decoration-collision-guard
// Code: MIT · Text: original (CC BY 4.0) · Artwork: procedural PNG assets (CC0 1.0)
// Fonts: Newsreader, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.140.0
import {
  buildDocumentWithFonts, renderPageToCanvas, registerResourceImage,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'nine-slice-decoration-collision-guard';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = {
  ink: '#1a252e', navy: '#1b3a4b', brass: '#b47b2b', sage: '#4a6b5d',
  cream: '#faf6ee', mist: '#eef3f2', muted: '#5a6a73',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'navy (defaults)', value: { hex: palette.navy, model: 'hex' } },
];
const SERIF = 'Newsreader';
const SANS = 'Archivo';
const at = (to, edge, x = 0, y = 0, size) => ({
  anchor: { to, edge }, offset: { x: mm(x), y: mm(y) }, ...(size ? { size } : {}),
});

// #region answer: nine-slice bitmap corners and opt-in decoration overlap guard
// One 160×160 bitmap serves both short and tall growing frames: its 15 pt
// corner medallions stay unstretched while only the straight borders grow.
const nineSliceFrame = (id, target, edges = 'stretch') => ({
  kind: 'image', id, resourceId: 'plaque-frame', decorative: true,
  fit: 'slice',
  slice: { top: pt(15), right: pt(15), bottom: pt(15), left: pt(15), edges, center: 'stretch' },
  placement: {
    anchor: { to: target, edge: 'top-left' },
    size: { width: { to: target, edge: 'right' }, height: { to: target, edge: 'bottom' } },
  },
});

// A moving illustration anchored below a growing text frame watches the fixed
// bottom footer band: if an edit pushes it down onto the footer, Postext emits
// `decorationPairOverlap` with the exact separation needed in mm and pt.
const guardedStamp = {
  kind: 'image', id: 'specimen-stamp', resourceId: 'botanical-stamp', decorative: true,
  fit: 'contain',
  avoidOverlapWith: ['footer-band'],
  placement: at('#entry', 'below', 0, 8, { width: mm(54), height: mm(36) }),
};
// #endregion

const footerBand = {
  kind: 'box', id: 'footer-band',
  style: {
    backgroundColor: col('navy'),
    borderRadius: mm(2),
  },
  placement: at('content', 'bottom-left', 0, 0, { width: 'fill', height: mm(11) }),
};

const footerCaption = {
  kind: 'text', id: 'footer-caption', content: '{attr.series} · {pageNumber}',
  fontFamily: SANS, fontSize: pt(7.5), fontWeight: 700, letterSpacing: pt(1.1),
  textTransform: 'uppercase', color: col('cream'), align: 'right',
  placement: at('#footer-band', 'middle-right', -4, 0),
};

const plaqueSheet = {
  id: 'plaque-sheet', name: 'Nine-slice frames', area: 'content', header: false, footer: false,
  decoration: {
    elements: [
      nineSliceFrame('short-plaque', '#summary', 'stretch'),
      nineSliceFrame('tall-plaque', '#notes', 'stretch'),
      nineSliceFrame('repeat-plaque', '#checklist', 'repeat'),
      footerBand,
      footerCaption,
    ],
  },
  frames: [
    { name: 'heading', takes: 'h1', placement: at('content', 'top-left', 0, 0), width: 'fill', height: 'auto' },
    { name: 'summary', placement: at('#heading', 'below', 0, 6), width: 'fill', height: 'auto', style: 'plaque-inner' },
    { name: 'notes', flow: true, placement: at('#summary', 'below', 0, 7), width: 'fill', height: 'auto', style: 'plaque-inner' },
    { name: 'checklist', placement: at('#notes', 'below', 0, 7), width: 'fill', height: 'auto', style: 'plaque-inner' },
  ],
};

const guardedSheet = {
  id: 'guarded-sheet', name: 'Overlap-guarded specimen', area: 'content', header: false, footer: false,
  decoration: {
    elements: [
      nineSliceFrame('entry-plaque', '#entry', 'stretch'),
      guardedStamp,
      footerBand,
      footerCaption,
    ],
  },
  frames: [
    { name: 'heading', takes: 'h1', placement: at('content', 'top-left', 0, 0), width: 'fill', height: 'auto' },
    { name: 'entry', flow: true, placement: at('#heading', 'below', 0, 6), width: 'fill', height: 'auto', style: 'plaque-inner' },
    { name: 'caption', placement: at('#entry', 'below', 60, 10), width: mm(72), height: 'auto', style: 'side-note' },
  ],
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(165), height: mm(235), dpi: 150,
    margins: { top: mm(17), bottom: mm(17), left: mm(16), right: mm(16) },
  },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10), lineHeight: pt(14.2), color: col('ink'),
    textAlign: 'left', firstLineIndent: mm(0), hyphenation: { enabled: true },
  },
  headings: {
    fontFamily: SANS, color: col('navy'), fontWeight: 700,
    levels: [
      { level: 1, fontSize: pt(19), lineHeight: pt(22), marginTop: pt(0), marginBottom: pt(2) },
      { level: 2, fontSize: pt(10), lineHeight: pt(13), color: col('brass'), textTransform: 'uppercase', letterSpacing: pt(0.9), marginTop: pt(0), marginBottom: pt(3) },
    ],
  },
  calloutStyles: [
    {
      id: 'plaque-inner', name: 'Plaque inset',
      background: { hex: '#00000000', model: 'hex' },
      padding: { top: mm(7), right: mm(8), bottom: mm(7), left: mm(8) },
      body: { fontFamily: SERIF, fontSize: pt(9.8), lineHeight: pt(14), color: col('ink') },
    },
    {
      id: 'side-note', name: 'Specimen note',
      background: col('mist'),
      border: { width: pt(0.6), color: col('sage'), radius: mm(2) },
      padding: { top: mm(4), right: mm(4.5), bottom: mm(4), left: mm(4.5) },
      body: { fontFamily: SERIF, fontSize: pt(9.2), lineHeight: pt(13), color: col('ink') },
    },
  ],
  pageTemplates: [plaqueSheet, guardedSheet],
};

// ─── 2 · Content & Artwork ──────────────────────────────────────────────────
const markdown = /* @content */ '';

const ALT = {
  'plaque-frame': t({
    en: 'Ornamental double-bordered corner frame scaled with nine-slice insets',
    es: 'Marco ornamental de doble filete escalado con recortes en nueve cortes',
  }),
  'botanical-stamp': t({
    en: 'Botanical field stamp positioned below the specimen notes',
    es: 'Sello botánico de campo situado bajo las notas del espécimen',
  }),
};

const resources = await Promise.all([
  ['plaque-frame', 'plaque-frame.png', 160, 160, 150],
  ['botanical-stamp', 'botanical-stamp.png', 180, 120, 150],
].map(async ([id, fileId, width, height, resolution]) => {
  await loadImage(fileId, asset(fileId));
  return {
    id, typeId: 'illustration', kind: 'bitmap', caption: '', altText: ALT[id],
    createdAt: 0, updatedAt: 0,
    bitmap: { fileId, format: 'png', width, height, resolution },
  };
}));

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i', '700'], Archivo: ['600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Herbarium Field Plates', es: 'Láminas de herbario' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
