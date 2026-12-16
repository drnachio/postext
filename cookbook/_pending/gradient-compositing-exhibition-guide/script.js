// ═══ Postext Cookbook · Nº 256 · Gradients, compositing and a landscape plate ═══
// https://postext.dev/en/cookbook/gradient-compositing-exhibition-guide
// Code: MIT · Text: original (CC BY 4.0) · Artwork: vector pathGroup in config
// Fonts: Newsreader, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.140.0
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'gradient-compositing-exhibition-guide';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = {
  ink: '#17202c', navy: '#1b3556', cobalt: '#2e649c', amber: '#d97b29',
  coral: '#c94c38', mist: '#eaf1f8', cream: '#fbf7f0', muted: '#5e6b7a',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const lin = (angle, stops) => ({ kind: 'linear', angle, stops });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'cobalt (defaults)', value: { hex: palette.cobalt, model: 'hex' } },
];
const SERIF = 'Newsreader';
const SANS = 'Archivo';
const atPage = (edge, x, y, size) => ({
  anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(y) }, ...(size ? { size } : {}),
});
const atContent = (edge, x, y, size) => ({
  anchor: { to: 'content', edge }, offset: { x: mm(x), y: mm(y) }, ...(size ? { size } : {}),
});

// #region answer: gradients, compositing, pathGroup and a landscape template
const prismItems = (ink, fill) => [
  { d: 'M 8 64 L 78 64', stroke: ink, width: pt(2.2), cap: 'round' },
  { d: 'M 74 96 L 112 24 L 150 96 Z', fill, fillOpacity: 0.78, stroke: ink, width: pt(1.4) },
  { d: 'M 131 60 L 212 36', stroke: col('amber'), width: pt(2.6), cap: 'round' },
  { d: 'M 135 66 L 212 64', stroke: col('coral'), width: pt(2.6), cap: 'round' },
  { d: 'M 139 72 L 212 92', stroke: col('mist'), width: pt(2.6), cap: 'round' },
];
const amberBand = {
  kind: 'box', id: 'amber-band', opacity: 0.65, blendMode: 'multiply', rotate: -12,
  mask: {
    kind: 'gradient',
    gradient: lin(90, [
      { offset: 0, color: { hex: '#ffffff', model: 'hex' } },
      { offset: 1, color: { hex: '#000000', model: 'hex' } },
    ]),
  },
  style: { backgroundColor: col('amber') },
  placement: atPage('top-left', -12, 92, { width: mm(190), height: mm(34) }),
};
const platePage = {
  sizePreset: 'custom', width: mm(260), height: mm(175),
  margins: { top: mm(16), bottom: mm(16), left: mm(18), right: mm(18) },
};
const platePrism = {
  kind: 'pathGroup', id: 'plate-spectrum', viewBox: [220, 120],
  paths: prismItems(col('navy'), {
    kind: 'radial', center: [0.5, 0.5], radius: 0.65,
    stops: [{ offset: 0, color: col('cream') }, { offset: 1, color: col('cobalt') }],
  }),
  placement: atContent('top-left', 10, 26, { width: mm(125), height: mm(60) }),
};
// #endregion

const foldoutPlate = {
  id: 'plate', name: 'Landscape gallery plate', area: 'content', header: false, footer: false,
  page: platePage,
  decoration: {
    elements: [
      {
        kind: 'box', id: 'plate-wash',
        style: {
          backgroundColor: lin(110, [{ offset: 0, color: col('mist') }, { offset: 1, color: col('cream') }]),
          borderRadius: mm(4),
        },
        placement: atContent('top-left', 0, 0, { width: 'fill', height: 'fill' }),
      },
      platePrism,
      {
        kind: 'text', id: 'plate-folio', content: '{pageNumber}', fontFamily: SANS,
        fontSize: pt(8), fontWeight: 700, letterSpacing: pt(1), color: col('cobalt'),
        align: 'right', placement: atPage('bottom-right', -18, -8),
      },
    ],
  },
  frames: [
    { name: 'heading', takes: 'h1', placement: atContent('top-left', 10, 8), width: mm(200), height: 'auto' },
    { name: 'notes', flow: true, placement: atContent('top-right', -10, 26), width: mm(74), height: mm(106), style: 'plate-card' },
    { name: 'legend', placement: atContent('bottom-left', 10, -8), width: mm(125), height: mm(44), style: 'curatorial-note' },
  ],
};

const coverTemplate = {
  id: 'cover', name: 'Exhibition cover', area: 'trim', header: false, footer: false,
  decoration: {
    elements: [
      {
        kind: 'box', id: 'cover-backdrop',
        style: {
          backgroundColor: lin(160, [
            { offset: 0, color: col('navy') },
            { offset: 0.6, color: col('cobalt') },
            { offset: 1, color: col('ink') },
          ]),
        },
        placement: atPage('top-left', 0, 0, { width: 'fill', height: 'fill' }),
      },
      amberBand,
      {
        kind: 'pathGroup', id: 'prism-diagram', viewBox: [220, 120],
        paths: prismItems(col('cream'), lin(135, [
          { offset: 0, color: col('mist') }, { offset: 1, color: col('cobalt') },
        ])),
        placement: atPage('top-left', 16, 44, { width: mm(133), height: mm(72) }),
      },
      {
        kind: 'text', id: 'cover-label', content: '{pageNumber}', fontFamily: SANS,
        fontSize: pt(7.5), fontWeight: 700, letterSpacing: pt(1.2), color: col('mist'),
        align: 'right', placement: atPage('bottom-right', -16, -12),
      },
    ],
  },
  frames: [
    { name: 'kicker', placement: atPage('top-left', 16, 18), width: mm(133), height: 'auto' },
    { name: 'title', takes: 'h1', placement: atPage('top-left', 16, 132), width: mm(133), height: 'auto' },
    { name: 'epigraph', flow: true, placement: atPage('bottom-left', 16, -24), width: mm(125), height: 'auto' },
  ],
};

const guideTemplate = {
  id: 'guide', name: 'Portrait guide page', area: 'content', header: false, footer: false,
  decoration: {
    elements: [{
      kind: 'text', id: 'guide-folio', content: '{pageNumber}', fontFamily: SANS,
      fontSize: pt(8), fontWeight: 700, color: col('cobalt'), align: 'right',
      placement: atPage('bottom-right', -16, -10),
    }],
  },
  frames: [
    { name: 'heading', takes: 'h1', placement: atContent('top-left', 0, 0), width: 'fill', height: 'auto' },
    { name: 'essay', flow: true, placement: { anchor: { to: '#heading', edge: 'below' }, offset: { y: mm(5) } }, width: 'fill', height: mm(92) },
    { name: 'highlight', placement: { anchor: { to: '#essay', edge: 'below' }, offset: { y: mm(6) } }, width: 'fill', height: 'auto', style: 'curatorial-note' },
  ],
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(165), height: mm(235), dpi: 150,
    margins: { top: mm(18), bottom: mm(20), left: mm(16), right: mm(16) },
  },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10.5), lineHeight: pt(15), color: col('ink'),
    textAlign: 'left', firstLineIndent: mm(0), hyphenation: { enabled: true },
  },
  headings: {
    fontFamily: SANS, color: col('navy'), fontWeight: 700,
    levels: [
      { level: 1, fontSize: pt(22), lineHeight: pt(25), wordSpacing: em(0.08), marginTop: pt(0), marginBottom: pt(4) },
      { level: 2, fontSize: pt(11), lineHeight: pt(14), color: col('cobalt'), textTransform: 'uppercase', letterSpacing: pt(0.8), marginTop: pt(8), marginBottom: pt(3) },
    ],
  },
  paragraphStyles: [
    { id: 'cover-kicker', fontFamily: SANS, fontSize: pt(8.5), lineHeight: pt(11), fontWeight: 700, letterSpacing: pt(1.5), wordSpacing: em(0.25), textTransform: 'uppercase', color: col('amber') },
    { id: 'cover-title', fontFamily: SANS, fontSize: pt(28), lineHeight: pt(31), fontWeight: 700, wordSpacing: em(0.1), color: col('cream') },
    { id: 'cover-epigraph', fontFamily: SERIF, fontSize: pt(11), lineHeight: pt(16), italic: true, color: col('mist') },
  ],
  calloutStyles: [
    {
      id: 'curatorial-note', name: 'Curatorial note',
      background: lin(135, [{ offset: 0, color: col('mist') }, { offset: 1, color: col('cream') }]),
      border: { width: pt(0.75), color: col('cobalt'), radius: mm(3) },
      padding: { top: mm(4.5), right: mm(5), bottom: mm(4.5), left: mm(5) },
      label: {
        position: 'top-left', color: col('cream'),
        background: lin(90, [{ offset: 0, color: col('navy') }, { offset: 1, color: col('cobalt') }]),
        fontFamily: SANS, fontSize: pt(7.5), fontWeight: 700,
      },
      body: { fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(13.5), color: col('ink') },
    },
    {
      id: 'plate-card', name: 'Plate notes card',
      background: {
        kind: 'radial', center: [0.2, 0.2], radius: 0.9,
        stops: [{ offset: 0, color: col('cream') }, { offset: 1, color: col('mist') }],
      },
      border: { width: pt(0.6), color: col('amber'), radius: mm(2.5) },
      padding: { top: mm(4), right: mm(4.5), bottom: mm(4), left: mm(4.5) },
      body: { fontFamily: SERIF, fontSize: pt(9.2), lineHeight: pt(13), color: col('ink') },
    },
  ],
  pageTemplates: [coverTemplate, guideTemplate, foldoutPlate],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i', '700'], Archivo: ['600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Light & Refraction', es: 'Luz y refracción' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
