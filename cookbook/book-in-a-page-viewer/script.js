// ═══ Postext Cookbook · Nº 211 · A book in a page viewer ══════════════════════════════
// https://postext.dev/en/cookbook/book-in-a-page-viewer
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Literata, Fraunces, Work Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A chapter of a baking manual, laid out once and shown in postext-viewer as a CMS would show
// it: a scrolling column of pages, zoom buttons, fit to the width or to the page, and a page
// counter. The toolbar is the host's own; the viewer only reports what changed.
import { buildDocumentWithFonts } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'book-in-a-page-viewer';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1f1c19', // text: a warm near-black
  accent: '#8a4b1f', // crust brown: kicker, rule, list numbers, folios
  muted: '#6f675e', // running heads
  paper: '#faf7f1', // warm uncoated book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [15, 14]; // mm from the outer edge to the folios; pt of body leading

// #region book: a manual's page, a sunk chapter opener and running heads by parity
const opener = { enabled: true, minHeight: mm(38), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Work Sans',
    fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('accent'), align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(6) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Fraunces', fontSize: pt(26),
    lineHeight: 1.05, fontWeight: 600, color: col('ink'), align: 'left', overflow: 'wrap',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(3) },
      size: { width: mm(107) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.25), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4.5) },
      size: { width: mm(16) } } },
] } };
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Work Sans', fontSize: pt(7), fontWeight: 500,
  letterSpacing: pt(1.1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(11) } }, ...extra });
const folio = { fontWeight: 600, color: col('accent') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
  head('verso-title', '{title}', 'even', 'top-left', OUTER + 8),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 8)),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
] };
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(140), height: mm(210), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(20), bottom: mm(22), left: mm(18), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Literata', fontSize: pt(9.8), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Work Sans', color: col('ink'), fontWeight: 600,
    balancing: { enabled: false },
    levels: [
    { level: 1, fontFamily: 'Fraunces', fontSize: pt(26), advancedDesign: opener },
    { level: 2, fontSize: pt(9.5), lineHeight: pt(LEAD), letterSpacing: pt(0.3),
      marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  orderedLists: { numberFormat: 'arabic', color: col('accent'), fontWeight: 600,
    marginTop: pt(LEAD / 2), marginBottom: pt(LEAD / 2) },
  header,
  footer: { elements: [] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Literata: ['400', '400i', '600'],
  Fraunces: ['600'],
  'Work Sans': ['500', '600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// The fonts load before the build, and the viewer paints with the same faces.
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Flour, Water, Salt · a page viewer', es: 'Harina, agua y sal · un visor' }));

// #region labels: the toolbar and the viewer's announcements in the edition's language
const labels = t({
  en: { prev: 'Previous page', next: 'Next page', 'zoom-out': 'Zoom out', 'zoom-in': 'Zoom in',
    'fit-width': 'Fit width', 'fit-page': 'Whole page', tools: 'Pages',
    viewer: {} }, // the viewer speaks English unless told otherwise
  es: { prev: 'Página anterior', next: 'Página siguiente', 'zoom-out': 'Reducir',
    'zoom-in': 'Ampliar', 'fit-width': 'Ajustar al ancho', 'fit-page': 'Página entera',
    tools: 'Páginas',
    viewer: { viewer: 'Páginas del libro', page: 'Página {n} de {count}',
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada' } },
});
// #endregion

// #region answer: the viewer in the host's container, and a toolbar it keeps up to date
// `view`, not `viewer`: the kit's viewer block declares a function of that name.
const view = createViewer(document.getElementById('viewer'), {
  document: doc,
  markdown, // the source: copying a selection gives the Markdown, not the painted text
  zoom: 'fit-page', // a whole page in view; a number is CSS px per page px
  minZoom: 0.4, maxZoom: 3, gap: 24,
  labels: labels.viewer, // what a screen reader hears: "Page 3 of 41", the selection's size
});
const $ = (id) => document.getElementById(id);
const setFit = (mode) => {
  $('fit-width').setAttribute('aria-pressed', String(mode === 'fit-width'));
  $('fit-page').setAttribute('aria-pressed', String(mode === 'fit-page'));
};
// The viewer says what changed; the host draws its own controls from that.
const showPage = (i) => {
  const folio = doc.pages[i].pageLabel || String(i + 1);
  $('counter').textContent = t({ en: `Page ${folio} of ${doc.pages.length}`,
    es: `Página ${folio} de ${doc.pages.length}` });
  $('prev').disabled = i === 0;
  $('next').disabled = i === doc.pages.length - 1;
};
view.on('pagechange', ({ pageIndex }) => showPage(pageIndex));
view.on('zoomchange', ({ zoom, source }) => {
  $('percent').textContent = `${Math.round(zoom * 100)} %`;
  $('zoom-out').disabled = zoom <= 0.401;
  $('zoom-in').disabled = zoom >= 2.999;
  if (source === 'keyboard' || source === 'wheel') setFit(null);
});
const clicks = {
  prev: () => view.goToPage(view.pageIndex - 1),
  next: () => view.goToPage(view.pageIndex + 1),
  'zoom-out': () => { setFit(null); view.setZoom(view.zoom / 1.25); }, // clamped to minZoom
  'zoom-in': () => { setFit(null); view.setZoom(view.zoom * 1.25); },
  'fit-width': () => { setFit('fit-width'); view.setZoom('fit-width'); }, // follows container
  'fit-page': () => { setFit('fit-page'); view.setZoom('fit-page'); },
};
for (const [id, run] of Object.entries(clicks)) $(id).addEventListener('click', run);
setFit('fit-page');
// #endregion

// The buttons are named for screen readers, and the two word buttons say it on screen.
for (const id of Object.keys(clicks)) $(id).setAttribute('aria-label', labels[id]);
$('fit-width').textContent = labels['fit-width'];
$('fit-page').textContent = labels['fit-page'];
$('tools').setAttribute('aria-label', labels.tools);

// The states the Cookbook photographs: the second page, fitted to the width.
kitShots({ reading: async () => {
  clicks['fit-width']();
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  view.goToPage(1);
} });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
