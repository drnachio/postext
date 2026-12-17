// ═══ Postext Cookbook · Nº 223 · A reader's highlighter ══════════════════════════════
// https://postext.dev/en/cookbook/reader-highlighter
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Literata, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.3
import { buildDocumentWithFonts, wordRangeAt } from 'https://esm.sh/postext';
import { textAnchor, resolveAnchor } from 'https://esm.sh/postext/annotate';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'reader-highlighter';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const pal = { paper: '#faf7f0', ink: '#22201d', accent: '#7a3e2b', muted: '#77706a' };
const col = (id) => ({ hex: pal[id], model: 'hex', paletteId: id });
const colorPalette = [...Object.entries(pal), ['main-color', pal.accent]]
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const pos = (to, edge, x, y, size) => (
  { anchor: { to, edge }, offset: { x: mm(x), y: mm(y) }, ...(size && { size }) });
const ink = col('ink'), bold = { color: col('accent'), fontWeight: 700 };
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: 'Source Sans 3', fontSize: pt(7.5),
  fontWeight: 600, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
  placement: pos('page', edge, x, 11), ...extra,
});
const opener = { enabled: true, minHeight: mm(40), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Source Sans 3', ...bold,
    fontSize: pt(8), letterSpacing: pt(1.6), textTransform: 'uppercase', align: 'left',
    placement: pos('container', 'top-left', 0, 6) },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Literata', fontSize: pt(25),
    lineHeight: 1.1, fontWeight: 600, color: ink, align: 'left',
    placement: pos('#kicker', 'below', 0, 3, { width: mm(90), height: 'auto' }) },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('accent'),
    placement: pos('#title', 'below', 0, 5, { width: mm(12) }) },
] } };
const margins = { top: mm(19), bottom: mm(20), left: mm(18), right: mm(15), mirror: true };
const config = {
  locale: t({ en: 'en-gb', es: 'es' }), colorPalette, layout: { layoutType: 'single' },
  page: { sizePreset: 'custom', width: mm(129), height: mm(198), dpi: 150,
    backgroundColor: col('paper'), margins },
  bodyText: { fontFamily: 'Literata', fontSize: pt(10), lineHeight: pt(14.5), color: ink,
    boldColor: ink, italicColor: ink, referenceColor: ink, textAlign: 'justify',
    firstLineIndent: mm(4), indentAfterHeading: false, hyphenation: { enabled: true },
    optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Literata', color: ink, fontWeight: 600,
    levels: [{ level: 1, fontSize: pt(25), advancedDesign: opener }] },
  header: { elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', 15, bold),
    head('verso-title', '{title}', 'even', 'top-left', 23),
    head('recto-title', '{chapterTitle}', 'odd', 'top-right', -23),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -15, bold),
  ] },
  footer: { elements: [head('drop-folio', '{pageNumber}', 'all', 'bottom', 0, {
    pages: 'opener', ...bold, placement: pos('page', 'bottom', 0, -10) })] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '400i', '600'], 'Source Sans 3': ['600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'The Night Ferry · highlights', es: 'El ferri de la noche · resaltados' }));

const PENS = Object.fromEntries([
  ['yellow', '#e0a800', 'Yellow', 'Amarillo'], ['green', '#3c9a55', 'Green', 'Verde'],
  ['blue', '#2f7fd6', 'Blue', 'Azul'], ['pink', '#d64c86', 'Pink', 'Rosa'],
].map(([k, color, en, es]) => [k, { color, name: t({ en, es }) }]));
const L = t({
  en: { title: 'Highlights', page: (p) => `Page ${p}`, remove: 'Remove', viewer: {},
    count: (n) => `${n} passage${n === 1 ? '' : 's'} · saved on this device`,
    pen: (n) => `Highlight in ${n.toLowerCase()}`, empty: 'Select a passage to highlight it.' },
  es: { title: 'Resaltados', page: (p) => `Página ${p}`, remove: 'Quitar',
    count: (n) => `${n} ${n === 1 ? 'pasaje' : 'pasajes'} · guardados en este dispositivo`,
    pen: (n) => `Resaltar en ${n.toLowerCase()}`, empty: 'Selecciona un pasaje para resaltarlo.',
    viewer: { viewer: 'Páginas del libro', page: 'Página {n} de {count}',
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada',
      kinds: { highlight: 'Resaltado' } } },
});
const $ = (id) => document.getElementById(id), set = (e, k, v) => e.setAttribute(k, String(v));

// #region store: highlights kept as anchors, found again in the text the app has now
const KEY = `${RECIPE}:${LANG}`;
const quote = (s) => { const i = markdown.indexOf(s); return { start: i, end: i + s.length }; };
const seed = t({
  en: [['yellow', 'a good sailor reads the water the way a scholar reads a book'],
    ['blue', 'Some things, Tom said, a man only writes down in the water.'],
    ['pink', 'as if he had wanted them to last']],
  es: [['yellow', 'un buen marino lee el agua como un estudioso lee un libro'],
    ['blue', 'Hay cosas, dijo Tom, que un hombre solo escribe en el agua.'],
    ['pink', 'como si él hubiera querido que duraran']],
}).map(([pen, s], i) => ({ id: `h${i + 1}`, pen, anchor: textAnchor(markdown, quote(s)) }));
let highlights = (JSON.parse(localStorage.getItem(KEY) ?? 'null') ?? seed).flatMap((h) => {
  const { status, start, end } = resolveAnchor(markdown, h.anchor);
  return status === 'exact' || status === 'moved' ? [{ ...h, range: { start, end } }] : [];
});
const nextId = () => `h${1 + Math.max(0, ...highlights.map((h) => +h.id.slice(1) || 0))}`;
const save = () => localStorage.setItem(KEY, JSON.stringify(
  highlights.map(({ id, pen, range }) => ({ id, pen, anchor: textAnchor(markdown, range) }))));
// #endregion

// #region answer: a selection, snapped to whole words, offered the four pens
const opts = { document: doc, markdown, zoom: 'fit-page', labels: L.viewer };
const view = createViewer($('viewer'), opts);
const snap = ({ start, end }) => {
  const a = wordRangeAt(markdown, start, { locale: config.locale });
  const b = wordRangeAt(markdown, end, { locale: config.locale });
  return { start: a && a.start < start && start < a.end ? a.start : start,
    end: b && b.start < end && end < b.end ? b.end : end };
};
let pending = null; // { range } for a new highlight, { id } for one saved
const offer = (r) => { pending = { range: snap(r) }; view.setSelection(pending.range); openBar(); };
const pick = (pen) => {
  if (pending?.id) highlights = highlights.map((h) => (h.id === pending.id ? { ...h, pen } : h));
  else if (pending) highlights = [...highlights, { id: nextId(), pen, range: pending.range }];
  closeBar(); view.setSelection(null); save(); render();
};
const edit = (id) => { pending = { id }; openBar(); };
view.on('select', ({ range }) => {
  if (!range || range.end <= range.start) return closeBar();
  const { start, end } = pending?.range ?? {};
  if (range.start !== start || range.end !== end) offer(range); // ignore snapped echo
});
view.on('annotationclick', ({ id }) => edit(id));
// #endregion

// #region bar: the floating palette, placed over the passage and clamped inside the viewer
const bar = $('palette'), rem = $('remove');
const mk = (tag, props) => Object.assign(document.createElement(tag), props);
const pens = Object.entries(PENS).map(([pen, { color, name }]) => {
  const b = mk('button', { type: 'button', title: name, onclick: () => pick(pen) });
  b.dataset.pen = pen; b.style.setProperty('--pen', color);
  set(b, 'aria-label', L.pen(name)); return bar.insertBefore(b, rem);
});
Object.assign(rem, { textContent: L.remove, onclick: () => {
  highlights = highlights.filter((h) => h.id !== pending?.id); closeBar(); save(); render();
} });
const sync = () => [...$('list').children].forEach((e) =>
  set(e, 'aria-current', e.dataset.id === pending?.id));
function openBar() {
  const h = pending?.id ? highlights.find((x) => x.id === pending.id) : null;
  const r = h?.range ?? pending.range;
  pens.forEach((b) => set(b, 'aria-pressed', b.dataset.pen === h?.pen));
  rem.hidden = !h; bar.hidden = false; bar.dataset.range = `${r.start}-${r.end}`; sync(); place();
}
const closeBar = () => { pending = null; bar.hidden = true; sync(); };
function place() {
  if (bar.hidden) return;
  const [start, end] = bar.dataset.range.split('-').map(Number);
  const r = view.rangeRects({ start, end })[0];
  const at = r && view.pageToClient(r.pageIndex, r.rect.x + r.rect.width / 2, r.rect.y);
  if (!at) return void (bar.hidden = true);
  const box = $('viewer').getBoundingClientRect(), half = bar.offsetWidth / 2 + 8;
  const flip = at.y - bar.offsetHeight - 16 < box.top;
  const bot = view.pageToClient(r.pageIndex, r.rect.x, r.rect.y + r.rect.height);
  const x = Math.min(Math.max(at.x, box.left + half), box.right - half);
  bar.classList.toggle('below', flip); bar.style.setProperty('--tip', `${at.x - x}px`);
  Object.assign(bar.style, { left: `${x}px`, top: `${flip ? bot.y + 10 : at.y - 10}px` });
}
view.on('zoomchange', place);
view.element.addEventListener('scroll', place, { capture: true, passive: true });
addEventListener('keydown', (e) => e.key === 'Escape' && closeBar());
// #endregion

// #region list: every highlight in reading order, with its page; a press shows it
function render() {
  highlights.sort((a, b) => a.range.start - b.range.start);
  view.setAnnotations(highlights.map(({ id, pen, range }) => ({
    id, kind: 'highlight', range, color: PENS[pen].color,
  })));
  $('count').textContent = highlights.length ? L.count(highlights.length) : L.empty;
  $('list').replaceChildren(...highlights.map(({ id, pen, range }) => {
    const item = mk('button', { type: 'button', innerHTML: '<q></q><small></small>',
      onclick: () => view.revealAnnotation(id, { behavior: 'smooth' }) });
    item.dataset.id = id; item.style.setProperty('--pen', PENS[pen].color);
    item.firstChild.textContent = markdown.slice(range.start, range.end).replace(/[*_]/g, '');
    item.lastChild.textContent =
      `${PENS[pen].name} · ${L.page(view.rangeRects(range)[0]?.pageIndex + 1)}`;
    return item;
  }));
  sync();
}
$('title').textContent = L.title; render();
// #endregion

kitShots({
  select: () => { const r = quote(t({ en: 'three words in his careful capitals',
    es: 'tres palabras en sus mayúsculas cuidadosas' })); view.revealRange(r); offer(r); },
  change: () => { pick('green'); view.revealAnnotation('h1'); edit('h1'); },
});

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
