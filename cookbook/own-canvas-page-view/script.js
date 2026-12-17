// ═══ Postext Cookbook · Nº 221 · Your own canvas page view ═════════════════════════════
// https://postext.dev/en/cookbook/own-canvas-page-view
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.3
//
// A page view built by hand, without postext-viewer: each page painted once with renderPage,
// then a selection drawn from rangeRects and a caret from caretAt and caretRect, both following
// the pointer. The pen opens with a selection made and the caret in the next paragraph.
import {
  buildDocumentWithFonts, renderPage, rangeRects, caretAt, caretRect,
} from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'own-canvas-page-view';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1c1e21', // text
  accent: '#9a3b1f', // a lamp-room red: kicker, rule, folios
  muted: '#62676d', // running heads and colophon
  rule: '#d8d0c4', // quiet horizontal hairline
  paper: '#faf7f1', // warm uncoated book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [15, 13.5]; // mm from the outer edge to the folios; pt of body leading

// #region book: a chapter opener, drop folio and running heads that change side with the page
const opener = { enabled: true, minHeight: mm(34), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Source Sans 3',
    fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.4), textTransform: 'uppercase',
    color: col('accent'), placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(3) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Source Serif 4',
    fontSize: pt(22), lineHeight: 1.1, fontWeight: 600, color: col('ink'), align: 'left',
    overflow: 'wrap', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(2) }, size: { width: mm(90) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.25), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(3.5) },
      size: { width: mm(16) } } },
] } };
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Source Sans 3', fontSize: pt(7.5), fontWeight: 600,
  letterSpacing: pt(0.9), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(9.5) } }, ...extra });
const folio = { color: col('accent') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
  head('verso-title', '{title}', 'even', 'top-left', OUTER + 6.5),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 6.5)),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal',
    thickness: pt(0.5), color: col('rule'),
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(14) },
      size: { width: 'fill' } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'opener-folio', pages: 'opener', content: '{pageNumber}',
    fontFamily: 'Source Sans 3', fontSize: pt(8), fontWeight: 600, color: col('accent'),
    align: 'center', placement: { anchor: { to: 'page', edge: 'bottom' },
      offset: { y: mm(-10) } } },
] };
// #endregion

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(130), height: mm(195), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(18), bottom: mm(19), left: mm(17), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(9.5), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Source Sans 3', color: col('accent'), fontWeight: 600, levels: [
    { level: 1, fontFamily: 'Source Serif 4', fontSize: pt(22), color: col('ink'),
      advancedDesign: opener },
    { level: 2, fontSize: pt(10), lineHeight: pt(LEAD), letterSpacing: pt(0.2),
      marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  header,
  footer,
  paragraphStyles: [{ id: 'colophon', fontFamily: 'Source Serif 4', fontSize: pt(7.8),
    lineHeight: pt(11), italic: true, color: col('muted'), textAlign: 'left',
    firstLineIndent: mm(0), marginTop: pt(LEAD * 0.9) }],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '600'],
  'Source Sans 3': ['600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'The lamp room · a canvas of your own', es: 'La linterna · un canvas propio' }));

// Each page is painted once at the size it is shown; a repaint copies it and draws over it.
const SHOWN = 336; // CSS px per page
const density = Math.min(window.devicePixelRatio || 1, 2);
const views = doc.pages.map((page, pageIndex) => {
  const scale = (SHOWN * density) / page.width;
  const base = renderPage(page, doc, { scale });
  const canvas = Object.assign(document.createElement('canvas'),
    { width: base.width, height: base.height });
  canvas.style.width = `${SHOWN}px`;
  canvas.setAttribute('role', 'img');
  canvas.setAttribute('aria-label', t({ en: 'Page', es: 'Página' }) + ` ${pageIndex + 1}`);
  return { page, pageIndex, scale, base, canvas };
});
document.getElementById('sheets').replaceChildren(...views.map((v) => v.canvas));

// #region state: what the host keeps, Markdown offsets and never pixels
// The selection runs from `anchor` (where the press began) to `focus` (where the pointer is),
// in either order; the caret is one offset. A zoom or a new layout leaves them valid.
const at = (words, from = 0) => markdown.indexOf(words, from);
const [from, to, word] = t({
  en: ['The lens itself', 'twenty miles.', 'clockwork'],
  es: ['La propia lente', 'veinte millas.', 'mecanismo'],
});
const end = at(to) + to.length;
const state = { anchor: at(from), focus: end, drag: false, caret: at(word, end) + 5 };
// #endregion

// #region answer: paint the page, then the selection's pieces and the caret, in page px
function paint({ page, pageIndex, scale, base, canvas }) {
  const ctx = canvas.getContext('2d');
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(base, 0, 0);
  ctx.setTransform(scale, 0, 0, scale, 0, 0); // from here on, page px as the layout gives them
  const [start, end] = [state.anchor, state.focus].sort((a, b) => a - b);
  ctx.fillStyle = 'rgb(47 111 214 / 0.24)';
  for (const piece of rangeRects(doc, { start, end }).filter((p) => p.pageIndex === pageIndex)) {
    ctx.beginPath(); // a quad, not a rect: right for turned frames and vertical pages too
    piece.quad.forEach((p, i) => (i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)));
    ctx.fill();
  }
  const caret = caretRect(doc, state.caret); // a line from the text's top to its foot
  if (caret?.pageIndex !== pageIndex) return;
  Object.assign(ctx, { strokeStyle: '#d9480f', lineWidth: 2.5 });
  ctx.beginPath();
  ctx.moveTo(caret.from.x, caret.from.y);
  ctx.lineTo(caret.to.x, caret.to.y);
  ctx.stroke();
}
// The pointer in page px, and the character boundary nearest it.
const hitOf = ({ page, pageIndex, canvas }, e) => {
  const r = canvas.getBoundingClientRect();
  return caretAt(doc, pageIndex, (e.clientX - r.left) * (page.width / r.width),
    (e.clientY - r.top) * (page.height / r.height));
};
for (const view of views) {
  view.canvas.addEventListener('pointerdown', (e) => {
    const hit = hitOf(view, e); // a press starts a new selection where it lands
    if (!hit) return;
    Object.assign(state, { anchor: hit.offset, focus: hit.offset, caret: hit.offset, drag: true });
    update();
  });
  view.canvas.addEventListener('pointermove', (e) => {
    const hit = hitOf(view, e); // the caret follows the pointer; a drag moves the focus too
    if (!hit) return;
    Object.assign(state, { caret: hit.offset }, state.drag && { focus: hit.offset });
    update();
  });
}
// #endregion
addEventListener('pointerup', () => { state.drag = false; });

// The host's status line: what is selected, as Markdown, and where the caret stands.
const quote = t({ en: (s) => `“${s}”`, es: (s) => `«${s}»` });
function update() {
  views.forEach(paint);
  const [start, end] = [state.anchor, state.focus].sort((a, b) => a - b);
  const words = markdown.slice(start, end).replace(/\s+/g, ' ');
  const shown = words.length > 66 ? `${words.slice(0, 66).replace(/\s+\S*$/, '')}…` : words;
  $('selection').textContent = start === end
    ? t({ en: 'Nothing selected', es: 'Nada seleccionado' }) : quote(shown);
  $('range').textContent = `Markdown ${start}–${end}`;
  $('caret').textContent = t({ en: `caret ${state.caret}`, es: `cursor ${state.caret}` });
}
function $(id) { return document.getElementById(id); }
update();

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
