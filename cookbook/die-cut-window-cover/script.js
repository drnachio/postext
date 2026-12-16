// ═══ Postext Cookbook · Nº 194 · A window cover that frames the title page ═══════════════
// https://postext.dev/en/cookbook/die-cut-window-cover
// Code: MIT · Text: Poe (PD) · Translation: CC BY 4.0 · Paintings: diffusion models
// Fonts: EB Garamond, Cormorant Garamond (SIL OFL 1.1) · Needs postext ≥ 1.138.5
//
// Poe's tale of a portrait in an oval frame, as a small hardback whose damask cover has an
// oval window cut through it. Closed, the book shows the face of the portrait on the title
// page through the window; the window's edge falls on the gilt of the painted frame.
import {
  buildDocumentWithFonts, renderPageToCanvas, registerResourceImage,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
import { createFolioFromDocument } from 'https://esm.sh/postext-folio';
const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'die-cut-window-cover';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: ink on cream inside; gold on a near-black for the cover and its plates
const palette = {
  ink: '#2b2320', paper: '#f6efe2', velvet: '#2a0d10', // text, cream wove, portrait wall
  plate: '#160c0b', gold: '#d9b36c', muted: '#6f6158', // cartouche, title & frame, colophon
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'gold (defaults)', value: { hex: palette.gold, model: 'hex' } }];
// #endregion
const [WIDTH, HEIGHT, BLEED, TOP, FOOT, INNER, OUTER] = [130, 195, 3, 18, 24, 16, 19]; // mm
const [TEXT, DISPLAY] = ['EB Garamond', 'Cormorant Garamond'];
const at = (to, edge, x = 0, y = 0, size) => ({ anchor: { to, edge },
  offset: { x: mm(x), y: mm(y) }, ...(size && { size }) });
// #region answer: one oval die through the cover, in register with the frame beneath
// The window is cut through the first leaf, so the closed book shows page 3 through it.
// Its size is measured on the title-page painting: a little wider than the frame's opening,
// so the cut edge falls on the gilt and the face sits in the middle of the hole.
const dieCuts = {
  shapes: [{
    id: 'window', name: t({ en: 'Oval window', es: 'Ventana oval' }),
    shape: 'ellipse', x: mm(26), y: mm(15.7), width: mm(78), height: mm(102),
  }],
  pages: [{ pages: '1', die: 'window' }], // page 1, the front board
};
// #endregion
// #region plates: the paintings hung from the trim, and the type set on them
// Both paintings are placed in trim millimetres, the same frame the die is measured in. The
// portrait is set a little larger than the page so the frame is centred on it (and on the
// window); the cover type sits on a dark cartouche below the window.
const bleed = (x, y, width, height) => ({ kind: 'image', id: 'painting',
  resourceId: '{attr.picture}', fit: 'cover',
  placement: at('page', 'top-left', x, y, { width: mm(width), height: mm(height) }) });
const sheet = bleed(-BLEED, -BLEED, WIDTH + 2 * BLEED, HEIGHT + 2 * BLEED);
const portrait = bleed(-3.6, -BLEED, 140, 210); // its oval centred at x = WIDTH / 2
const box = (id, y, h) => ({ kind: 'box', id, placement: at('page', 'top-left', 17, y,
  { width: mm(WIDTH - 34), height: mm(h) }), style: { backgroundColor: col('plate'),
  borderColor: col('gold'), borderWidth: pt(0.75) } });
const type = (id, content, y, size, extra = {}) => ({ kind: 'text', id, content,
  fontFamily: DISPLAY, fontSize: pt(size), lineHeight: 1.1, color: col('gold'), align: 'center',
  placement: at('page', 'top-left', 17, y, { width: mm(WIDTH - 34) }), ...extra });
const caps = { fontWeight: 600, textTransform: 'uppercase', letterSpacing: pt(2.2) };
const full = (elements) => ({ enabled: true, minHeight: mm(HEIGHT - TOP), slot: { elements } });
const bare = { numbered: false, toc: false, header: { elements: [] }, footer: { elements: [] } };
// A plate's section drops the foot margin, so its design reaches the foot of the page.
const flush = (top = TOP, left = INNER, right = OUTER) => ({
  margins: { top: mm(top), bottom: mm(0), left: mm(left), right: mm(right) } });
const dark = { palette: { paper: palette.velvet }, marginTop: pt(0), marginBottom: pt(0) };
const behind = (el) => ({ ...el, reserve: false }); // painted under the section's text
const dropCap = { lines: 3, fontFamily: DISPLAY, color: col('ink'), gap: mm(1.2) };
const titleIt = { italic: true, fontWeight: 500 };
const headingStyles = [
  { id: 'cover', ...bare, ...dark, ...flush(), advancedDesign: full([sheet, box('plate', 130, 44),
    type('title', '{title}', 138, 27, titleIt), type('author', '{author}', 159, 9.5, caps)]) },
  { id: 'titlepage', ...bare, ...dark, ...flush(), breakBefore: { enabled: true, parity: 'odd' },
    advancedDesign: full([portrait, type('title', '{title}', 146, 30, titleIt),
      type('author', '{author}', 166, 10, caps)]) },
  { id: 'colophon', ...bare, hidden: true, ...flush(118), breakBefore: { parity: 'any' } },
  { id: 'tale', numbered: false, toc: true, breakBefore: { enabled: true, parity: 'odd' },
    marginTop: mm(30), marginBottom: pt(28), dropCap },
  { id: 'back', ...bare, ...dark, ...flush(68, 27, 27), breakBefore: { enabled: true,
    parity: 'even' }, advancedDesign: { enabled: true, slot: { elements: [behind(sheet),
      behind(box('plate', 62, 78))] } } },
];
// #endregion
const note = { id: 'note', fontFamily: TEXT, fontSize: pt(9), lineHeight: pt(12.5),
  color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), spaceBetween: pt(5) };
const blurb = { id: 'blurb', fontFamily: DISPLAY, fontSize: pt(13), lineHeight: pt(17),
  color: col('gold'), textAlign: 'center', firstLineIndent: pt(0), hyphenation: false };
// Screen edition (htmlViewer.overrides): continuous single-column flow, no die-cuts or breaks.
const sEl = (el, x, y, w, h) => ({ ...el, placement: at('container', 'top-left', x, y,
  { width: mm(w), ...(h && { height: mm(h) }) }) });
const noBr = { breakBefore: { enabled: false } };
const screen = {
  page: { margins: { top: mm(14), bottom: mm(14) } }, dieCuts: { shapes: [], pages: [] },
  header: { elements: [] }, footer: { elements: [] }, headings: { levels: [{ level: 1, ...noBr }] },
  headingStyles: [
    { id: 'cover', ...bare, ...noBr, advancedDesign: { enabled: true, minHeight: mm(60),
      slot: { elements: [sEl(sheet, 0, 0, 137, 56), sEl(box('plate', 0, 0), 16.5, 9, 104, 38),
        sEl(type('title', '{title}', 0, 25, titleIt), 16.5, 15, 104),
        sEl(type('author', '{author}', 0, 9, caps), 16.5, 34, 104)] } } },
    { id: 'titlepage', ...bare, ...noBr, marginTop: mm(4), advancedDesign: { enabled: true,
      minHeight: mm(142), slot: { elements: [sEl(portrait, 22.5, 0, 92, 138)] } } },
    { id: 'colophon', ...bare, hidden: true, ...noBr, marginTop: mm(4) },
    { id: 'tale', numbered: false, toc: true, ...noBr, marginTop: mm(10), marginBottom: pt(16),
      dropCap },
    { id: 'back', ...bare, hidden: true, ...noBr, marginTop: mm(10) }],
  paragraphStyles: [note, { ...blurb, color: col('muted'), italic: true, fontSize: pt(11.5),
    lineHeight: pt(16), marginTop: pt(14) }],
};
const config = {
  locale: t({ en: 'en-gb', es: 'es' }), colorPalette,
  page: { sizePreset: 'custom', width: mm(WIDTH), height: mm(HEIGHT), dpi: 150,
    backgroundColor: col('paper'), cutLines: { enabled: false, bleed: mm(BLEED) },
    margins: { top: mm(TOP), bottom: mm(FOOT), left: mm(INNER), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' }, dieCuts,
  // #region die-line: the die line on its own plate, in a PDF/X-4 for the printer
  print: { standard: 'pdfx4', outputProfile: 'fogra51', convertImages: false,
    dieLine: { output: 'page', ink: 'Die', width: pt(0.5) } },
  // #endregion
  bodyText: { fontFamily: TEXT, fontSize: pt(10.5), lineHeight: pt(14), color: col('ink'),
    italicColor: col('ink'), boldColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: pt(12), paragraphSpacing: pt(0),
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: DISPLAY, color: col('ink'), textAlign: 'center', levels: [{ level: 1,
    fontSize: pt(20), lineHeight: pt(24), ...titleIt, marginTop: pt(0), marginBottom: pt(14) }] },
  headingStyles, paragraphStyles: [note, blurb],
  header: { elements: [['verso', 'even', '{author}'], ['recto', 'odd', '{title}']].map(
    ([id, parity, content]) => ({ kind: 'text', id, parity, content, fontFamily: TEXT,
      fontSize: pt(9), italic: true, color: col('muted'), align: 'center', pages: 'body',
      placement: at('page', 'top', 0, 10, { width: mm(80) }) })) },
  footer: { elements: [{ kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: TEXT,
    fontSize: pt(9), color: col('muted'), align: 'center',
    placement: at('page', 'bottom', 0, -12, { width: mm(20) }) }] },
  // #region folio: a small hardback with a printed cover, seen low across the window
  folio: { tilt: 34, yaw: 0, paper: { type: 'bookWove', shade: '#f6efe2' },
    binding: { type: 'hardcover', cover: 'pages', coverMaterial: 'paper' },
    surface: { type: 'walnut' }, lighting: { environment: 'lamp', intensity: 1.15 } },
  // #endregion
  htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const PICTURES = [
  ['damask', asset('damask.jpg'), { en: 'Gold pomegranates, lions and griffins on oxblood damask.',
    es: 'Damasco antiguo de granadas, leones y grifos dorados sobre rojo sangre.' }],
  ['portrait', asset('portrait.jpg'), { en: 'A young woman with dark curls in a gilded oval frame.',
    es: 'Una muchacha de rizos oscuros en un marco oval dorado sobre terciopelo.' }]];
const resources = PICTURES.map(([id, , alt]) => ({ id, typeId: 'figure', kind: 'bitmap',
  createdAt: 0, updatedAt: 0, altText: t(alt),
  bitmap: { fileId: `${id}.jpg`, format: 'jpeg', width: 1024, height: 1536 } }));
// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'EB Garamond': ['400', '400i'], 'Cormorant Garamond': ['500', '500i', '600'] };
// ─── 4 · Build & show ───────────────────────────────────────────────────────
await Promise.all(PICTURES.map(([id, url]) => loadImage(`${id}.jpg`, url)));
const pressConfig = { ...config, page: { ...config.page,
  cutLines: { ...config.page.cutLines, enabled: true } } };
const press = await buildDocumentWithFonts({ markdown, resources }, pressConfig, kitFonts(FONTS));
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
// #region folio-stage: the book closed on the desk, the face in the window
const stage = Object.assign(document.createElement('section'), { id: 'folio',
  ariaLabel: t({ en: 'The book in 3D', es: 'El libro en 3D' }) });
stage.style.cssText = 'height: min(78vh, 720px); margin: 0 auto; max-width: 1280px';
document.body.append(stage);
createFolioFromDocument(stage, doc, { at: 0,
  appearance: { textureBaseUrl: 'https://postext.dev/folio/textures' } });
// #endregion
// #region see-through: the flat cover shows the title page through its window
const under = new Map();
const beneath = (i) => {
  if (!under.has(i) && doc.pages[i]) {
    const c = document.createElement('canvas'); under.set(i, c);
    renderPageToCanvas(doc.pages[i], doc, c, { scale: 1, beneath });
  }
  return under.get(i);
};
// #endregion
showPages(doc, { title: t({ en: 'The Oval Portrait · a window cover',
  es: 'El retrato oval · una cubierta con ventana' }), beneath });
document.getElementById('pages').before(stage);
offerPdf(() => renderToPdf(press, { fontProvider: fontsourceProvider, resourceBytes: imageBytes,
  profileBaseUrl: 'https://postext.dev/icc/' }), `${RECIPE}.pdf`);
// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
