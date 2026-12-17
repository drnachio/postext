// ═══ Postext Cookbook · Nº 224 · A reader's notebook ═════════════════════════════════
// https://postext.dev/en/cookbook/reader-notebook
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.3
import { buildDocumentWithFonts } from 'https://esm.sh/postext';
import { textAnchor, resolveAnchor } from 'https://esm.sh/postext/annotate';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'reader-notebook';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const pal = { paper: '#faf7f2', ink: '#1f2328', accent: '#24527a', muted: '#5e6670',
  rule: '#d7d1c6', tint: '#f1eee6' };
const col = (id) => ({ hex: pal[id], model: 'hex', paletteId: id });
const colorPalette = [...Object.entries(pal), ['main-color', pal.accent]]
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const pos = (to, edge, x, y, w, h) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) },
  ...(w && { size: { width: mm(w), ...(h && { height: h }) } }) });
const sans = { fontFamily: 'Source Sans 3', fontWeight: 700 }, ink = col('ink');
const acc = col('accent'), caps = (ls) => ({ letterSpacing: pt(ls), textTransform: 'uppercase' });
const tx = (id, content, sz, color, placement, ex) => (
  { kind: 'text', id, content, ...sans, fontSize: pt(sz), color, align: 'left', placement, ...ex });
const rule = (id, th, color, placement) => (
  { kind: 'rule', id, direction: 'horizontal', thickness: pt(th), color, placement });
const opener = { enabled: true, minHeight: mm(38), slot: { elements: [
  tx('kicker', '{attr.kicker}', 8, acc, pos('container', 'top-left', 0, 5), caps(1.5)),
  tx('title', '{titleText}', 20.5, acc, pos('#kicker', 'below', 0, 2, 106, 'auto'),
    { lineHeight: 1.12 }),
  rule('rule', 1.5, acc, pos('#title', 'below', 0, 4.5, 16))] } };
const config = {
  locale: t({ en: 'en-gb', es: 'es' }), colorPalette, layout: { layoutType: 'single' },
  page: { sizePreset: 'custom', width: mm(170), height: mm(240), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(22), bottom: mm(23), left: mm(19), right: mm(45) } },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(9.8), lineHeight: pt(14.3), color: ink,
    boldColor: ink, italicColor: ink, referenceColor: ink, textAlign: 'justify',
    firstLineIndent: mm(4.5), indentAfterHeading: false, hyphenation: { enabled: true },
    optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { ...sans, color: acc,
    levels: [{ level: 1, fontSize: pt(20.5), marginBottom: pt(6), advancedDesign: opener }] },
  orderedLists: { numberFormat: 'arabic', color: acc, fontWeight: 700, marginTop: pt(1) },
  calloutStyles: [{ id: 'review', background: col('tint'),
    stripe: { enabled: true, side: 'left', width: pt(2.5), color: acc },
    padding: { top: mm(3), right: mm(4), bottom: mm(3), left: mm(4.5) },
    titleStyle: { ...sans, fontSize: pt(7.5), ...caps(1.2), color: acc },
    body: { fontSize: pt(9.1), lineHeight: pt(13), color: ink, firstLineIndent: pt(0),
      boldColor: ink, italicColor: ink } }],
  header: { elements: [tx('head', '{title}', 7.5, col('muted'), pos('page', 'top-left', 19, 11),
    { pages: 'body', ...caps(1.2) })] },
  footer: { elements: [
    rule('frule', 0.5, col('rule'), pos('page', 'bottom-left', 19, -15.5, 106)),
    tx('folio', '{pageNumber}', 8.5, acc, pos('page', 'bottom-left', 19, -10)),
    tx('chap', '{chapterTitle}', 7.5, col('muted'), pos('page', 'bottom-right', -45, -10),
      { fontWeight: 600, letterSpacing: pt(0.4), align: 'right' })] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '700'], 'Source Sans 3': ['600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Reading Through Time · notebook', es: 'Leer a través del tiempo · cuaderno' }));
const INK = '#0f766e', $ = (id) => document.getElementById(id);
const L = t({
  en: { title: 'Notebook', count: (n) => `${n} note${n === 1 ? '' : 's'} on chapter 4`,
    empty: 'Select a passage to write a note.', note: 'Note', fresh: 'New note',
    editing: (n) => `Edit note ${n}`, close: 'Close note', save: 'Save note', cancel: 'Cancel',
    edit: 'Edit', remove: 'Delete', placeholder: 'What do you want to remember here?', viewer: {} },
  es: { title: 'Cuaderno', count: (n) => `${n} ${n === 1 ? 'nota' : 'notas'} del capítulo 4`,
    empty: 'Selecciona un pasaje para escribir una nota.', note: 'Nota', fresh: 'Nueva nota',
    editing: (n) => `Editar nota ${n}`, close: 'Cerrar nota', save: 'Guardar nota',
    cancel: 'Cancelar', edit: 'Editar', remove: 'Borrar',
    placeholder: '¿Qué quieres recordar de este pasaje?',
    viewer: { viewer: 'Páginas del libro', page: 'Página {n} de {count}', kinds: { note: 'Nota' },
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada' } },
});

// #region store: each note keeps an anchor of its words, found again in the edition at hand
const KEY = `${RECIPE}:${LANG}`;
const quote = (s) => { const i = markdown.indexOf(s); return { start: i, end: i + s.length }; };
const seed = t({
  en: [['the skins of some two hundred calves', 'A Bible cost a herd of calves. Compare a house.'],
    ['used again', 'Movable type: the letters are reused, not the page.'],
    ['Printing also fixed the text.', 'Key idea for the essay: every copy printed alike.']],
  es: [['la piel de unos doscientos terneros', 'Una Biblia costaba un rebaño. Como una casa.'],
    ['se volvían a usar', 'Tipos móviles: se reutilizan las letras, no la página.'],
    ['La imprenta también fijó el texto.', 'Idea clave: todos los ejemplares dicen lo mismo.']],
}).map(([s, body], i) => ({ id: `n${i + 1}`, body, anchor: textAnchor(markdown, quote(s)) }));
let notes = (JSON.parse(localStorage.getItem(KEY) ?? 'null') ?? seed).flatMap((n) => {
  const { status, start, end } = resolveAnchor(markdown, n.anchor);
  return status === 'exact' || status === 'moved' ? [{ ...n, range: { start, end } }] : [];
});
const nextId = () => `n${1 + Math.max(0, ...notes.map((n) => +n.id.slice(1) || 0))}`;
const save = () => localStorage.setItem(KEY, JSON.stringify(
  notes.map(({ id, body, range }) => ({ id, body, anchor: textAnchor(markdown, range) }))));
// #endregion

// #region answer: a selection becomes a note, a numbered flag in the margin
const view = createViewer($('viewer'), { document: doc, markdown, zoom: 'fit-width', maxZoom: 0.85,
  labels: L.viewer, marks: { noteSide: 'end' } });
let card = null; // what the card over the page shows: { range } to write, { id } to read
view.on('select', ({ range }) => {
  if (!range || range.end <= range.start) return;
  if (card?.range?.start !== range.start || card?.range?.end !== range.end) compose({ range });
});
view.on('annotationclick', ({ id }) => read(id));
const addNote = (range, body) => update([...notes, { id: nextId(), body, range }]);
function render() {
  notes.sort((a, b) => a.range.start - b.range.start);
  view.setAnnotations(notes.map(({ id, range }, i) => (
    { id, kind: 'note', range, label: String(i + 1), color: INK })));
  renderNotebook();
}
// #endregion

// #region card: write or read a note, placed from page coordinates and clamped in the viewer
const sync = () => [...$('list').children].forEach((e) => (e.dataset.id === card?.id
  ? e.setAttribute('aria-current', 'true') : e.removeAttribute('aria-current')));
const hide = () => { card = null; $('card').hidden = true; view.setSelection(null); sync(); };
const update = (next) => { notes = next; save(); render(); hide(); };
function openCard(mode, label, range, text) {
  Object.assign($('card'), { hidden: false }).dataset.mode = mode;
  $('number').textContent = label; $('quote').textContent = plain(range);
  $('text').textContent = $('body').value = text; sync(); place();
}
function compose({ range, id }) {
  card = { range, id }; const i = id ? notes.findIndex((n) => n.id === id) : -1;
  openCard('write', i >= 0 ? L.editing(i + 1) : L.fresh, range, i >= 0 ? notes[i].body : '');
  $('body').focus({ preventScroll: true });
}
function read(id) {
  const n = notes.find((x) => x.id === id); card = { id, range: n.range };
  openCard('read', `${L.note} ${notes.indexOf(n) + 1}`, n.range, n.body);
}
function place() {
  if (!card) return;
  const el = $('card'), rs = view.rangeRects(card.range), last = rs.at(-1), first = rs[0];
  const at = last && view.pageToClient(last.pageIndex, last.rect.x, last.rect.y + last.rect.height);
  const box = $('viewer').getBoundingClientRect();
  if ((el.hidden = !(at && at.y >= box.top && at.y <= box.bottom))) return;
  const w = el.offsetWidth || 320, h = el.offsetHeight || 180;
  const topAt = at.y + h + 18 > box.bottom && first
    && view.pageToClient(first.pageIndex, first.rect.x, first.rect.y);
  const left = Math.max(box.left + 12, Math.min(at.x - 20, box.right - w - 12));
  el.classList.toggle('above', Boolean(topAt));
  el.style.setProperty('--tip', `${Math.max(16, Math.min(at.x - left, w - 24))}px`);
  Object.assign(el.style, { left: `${left}px`, top: `${topAt ? topAt.y - h - 10 : at.y + 10}px` });
}
const commit = () => {
  const body = $('body').value.trim(); if (!body) return;
  if (card.id) update(notes.map((n) => (n.id === card.id ? { ...n, body } : n)));
  else addNote(card.range, body);
};
$('save').onclick = commit; $('cancel').onclick = $('close').onclick = hide;
$('edit').onclick = () => compose(card);
$('remove').onclick = () => update(notes.filter((n) => n.id !== card.id));
$('body').onkeydown = (e) => (e.metaKey || e.ctrlKey) && e.key === 'Enter' && commit();
view.on('zoomchange', place); addEventListener('resize', place);
view.element.addEventListener('scroll', place, { capture: true, passive: true });
addEventListener('keydown', (e) => e.key === 'Escape' && hide());
// #endregion

// #region notebook: every note with its words and page, in reading order
function renderNotebook() {
  $('count').textContent = notes.length ? L.count(notes.length) : L.empty;
  $('list').replaceChildren(...notes.map(({ id, body, range }, i) => {
    const el = Object.assign(document.createElement('button'), { type: 'button',
      innerHTML: '<span class="n"></span><q></q><p></p><small></small>',
      onclick: () => { view.revealAnnotation(id); read(id); } });
    el.dataset.id = id;
    [i + 1, plain(range), body, `p. ${view.rangeRects(range)[0].pageIndex + 1}`]
      .forEach((v, k) => { el.children[k].textContent = v; });
    return el;
  })); sync();
}
// #endregion
const plain = ({ start, end }) => markdown.slice(start, end).replace(/[*_]/g, '');
for (const id of ['title', 'save', 'cancel', 'edit', 'remove']) $(id).textContent = L[id];
$('close').ariaLabel = L.close; $('body').placeholder = $('body').ariaLabel = L.placeholder;
render();
const [sq, sn] = t({
  en: ['some twenty million copies of books', 'Twenty million in 50 years. How many before 1450?'],
  es: ['unos veinte millones de ejemplares', 'Veinte millones en 50 años. ¿Y antes de 1450?'] });
kitShots({ write: () => { const r = quote(sq); view.revealRange(r); view.setSelection(r);
  compose({ range: r }); $('body').value = sn; },
open: () => { addNote(card.range, $('body').value); view.revealAnnotation('n3'); read('n3'); } });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
