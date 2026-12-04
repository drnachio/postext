// ═══ Postext Cookbook · Nº 224 · A reader's notebook ═════════════════════════════════
// https://postext.dev/en/cookbook/reader-notebook
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.103.0
//
// A history textbook in a study app. Select a passage and write a note on it: the passage
// is tinted and a numbered flag goes in the margin. A flag opens its note over the page,
// and the notebook beside the pages lists every note with the words it is about. The notes
// are kept on this device as anchors, so a corrected edition of the book keeps them.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { textAnchor, resolveAnchor } from 'https://esm.sh/postext/annotate';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'reader-notebook';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1f2328', // text
  accent: '#24527a', // ink blue: chapter number, headings, folio
  muted: '#68707a', // running head
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion

// #region page: a textbook page with a wide outer margin, where the reader's flags go
const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(170), height: mm(240), dpi: 150,
    margins: { top: mm(22), bottom: mm(24), left: mm(20), right: mm(48) } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(10.5), lineHeight: pt(15),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'left', firstLineIndent: mm(5), indentAfterHeading: false,
    hyphenation: { enabled: true }, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Source Sans 3', color: col('accent'), fontWeight: 700, levels: [
    { level: 1, fontSize: pt(22), lineHeight: pt(26), marginTop: pt(0), marginBottom: pt(15) },
    { level: 2, fontSize: pt(11), lineHeight: pt(15), marginTop: pt(15), marginBottom: pt(4) },
  ] },
  header: { elements: [
    { kind: 'text', id: 'head', content: '{title}', fontFamily: 'Source Sans 3', fontSize: pt(7.5),
      fontWeight: 700, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
      align: 'left', placement: { anchor: { to: 'page', edge: 'top-left' },
        offset: { x: mm(20), y: mm(12) } } },
  ] },
  footer: { elements: [
    { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Source Sans 3',
      fontSize: pt(8.5), fontWeight: 700, color: col('accent'), align: 'left',
      placement: { anchor: { to: 'page', edge: 'bottom-left' }, offset: { x: mm(20), y: mm(-12) } } },
  ] },
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i'],
  'Source Sans 3': ['700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Reading Through Time · my notebook', es: 'Leer a través del tiempo · mi cuaderno' }));

const INK = '#0f766e'; // the reader's pen: the tint, the flags and the notebook
const L = t({
  en: { title: 'Notebook', count: (n) => `${n} note${n === 1 ? '' : 's'} on chapter 4`,
    page: (p) => `p. ${p}`, note: 'Note', save: 'Save note', cancel: 'Cancel', edit: 'Edit',
    remove: 'Delete', placeholder: 'What do you want to remember about this passage?', viewer: {} },
  es: { title: 'Cuaderno', count: (n) => `${n} ${n === 1 ? 'nota' : 'notas'} del capítulo 4`,
    page: (p) => `p. ${p}`, note: 'Nota', save: 'Guardar nota', cancel: 'Cancelar', edit: 'Editar',
    remove: 'Borrar', placeholder: '¿Qué quieres recordar de este pasaje?',
    viewer: { viewer: 'Páginas del libro', page: 'Página {n} de {count}',
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada',
      kinds: { note: 'Nota' } } },
});
const $ = (id) => document.getElementById(id);

// #region store: each note keeps an anchor of its words, found again in the edition at hand
const KEY = `${RECIPE}:${LANG}`;
const quote = (text) => {
  const start = markdown.indexOf(text);
  return { start, end: start + text.length };
};
const seed = t({
  en: [['the skins of some two hundred calves', 'A Bible cost a herd of calves. Compare with a house today.'],
    ['used again', 'Movable type: the letters are reused, not the page.'],
    ['Printing also fixed the text.', 'Key idea for the essay: printing made every copy the same.']],
  es: [['la piel de unos doscientos terneros', 'Una Biblia costaba un rebaño de terneros. Compararlo con una casa hoy.'],
    ['se volvían a usar', 'Tipos móviles: se reutilizan las letras, no la página.'],
    ['La imprenta también fijó el texto.', 'Idea clave para el trabajo: la imprenta hizo iguales todos los ejemplares.']],
}).map(([text, body], i) => ({ id: `n${i + 1}`, body, anchor: textAnchor(markdown, quote(text)) }));
const kept = JSON.parse(localStorage.getItem(KEY) ?? 'null') ?? seed;
let notes = kept.flatMap((n) => {
  const found = resolveAnchor(markdown, n.anchor);
  return found.status === 'exact' || found.status === 'moved'
    ? [{ ...n, range: { start: found.start, end: found.end } }] : [];
});
const nextId = () => `n${1 + Math.max(0, ...notes.map((n) => Number(n.id.slice(1)) || 0))}`;
const save = () => localStorage.setItem(KEY, JSON.stringify(
  notes.map(({ id, body, range }) => ({ id, body, anchor: textAnchor(markdown, range) }))));
// #endregion

// #region answer: a selection becomes a note, a numbered flag in the margin
const view = createViewer($('viewer'), {
  document: doc, markdown, zoom: 'fit-width', maxZoom: 0.85, labels: L.viewer,
  marks: { noteSide: 'end' }, // the flags in the wide outer margin
});
let card = null; // what the card over the page shows: { range } to write, { id } to read
view.on('select', ({ range }) => {
  const same = card?.range && card.range.start === range?.start && card.range.end === range?.end;
  if (range && range.end > range.start && !same) compose({ range });
});
view.on('annotationclick', ({ id }) => read(id));
function addNote(range, body) {
  notes = [...notes, { id: nextId(), body, range }];
  save();
  render();
}
function render() {
  notes.sort((a, b) => a.range.start - b.range.start);
  view.setAnnotations(notes.map(({ id, range }, i) => ({
    id, kind: 'note', range, label: String(i + 1), color: INK,
  })));
  renderNotebook();
}
// #endregion

// #region card: write or read a note, under its words, placed from page coordinates
function compose({ range, id }) {
  card = { range, id };
  $('card').dataset.mode = 'write';
  $('quote').textContent = plain(range);
  $('body').value = id ? notes.find((n) => n.id === id).body : '';
  show();
  $('body').focus({ preventScroll: true });
}
function read(id) {
  const note = notes.find((n) => n.id === id);
  card = { id, range: note.range };
  $('card').dataset.mode = 'read';
  $('number').textContent = `${L.note} ${notes.indexOf(note) + 1}`;
  $('quote').textContent = plain(note.range);
  $('text').textContent = note.body;
  show();
}
function show() {
  $('card').hidden = false;
  place();
  for (const item of $('list').children) item.setAttribute('aria-current', String(item.dataset.id === card.id));
}
function hide() {
  card = null;
  $('card').hidden = true;
  view.setSelection(null);
  for (const item of $('list').children) item.removeAttribute('aria-current');
}
// Under the last line of the words: page px turned into the window's px.
function place() {
  if (!card) return;
  const last = view.rangeRects(card.range).at(-1);
  const at = last && view.pageToClient(last.pageIndex, last.rect.x, last.rect.y + last.rect.height);
  if (at) Object.assign($('card').style, { left: `${at.x}px`, top: `${at.y + 10}px` });
}
$('save').addEventListener('click', () => {
  const body = $('body').value.trim();
  if (body && card.id) notes = notes.map((n) => (n.id === card.id ? { ...n, body } : n));
  else if (body) return void (addNote(card.range, body), hide());
  save();
  render();
  hide();
});
$('cancel').addEventListener('click', hide);
$('edit').addEventListener('click', () => compose(card));
$('remove').addEventListener('click', () => {
  notes = notes.filter((n) => n.id !== card.id);
  save();
  render();
  hide();
});
view.on('zoomchange', place);
view.element.addEventListener('scroll', place, { capture: true, passive: true });
addEventListener('keydown', (e) => e.key === 'Escape' && hide());
// #endregion

// #region notebook: every note with its words and page, in reading order
function renderNotebook() {
  $('count').textContent = L.count(notes.length);
  $('list').replaceChildren(...notes.map(({ id, body, range }, i) => {
    const item = document.createElement('button');
    item.type = 'button';
    item.dataset.id = id;
    item.innerHTML = '<span class="n"></span><q></q><p></p><small></small>';
    item.querySelector('.n').textContent = i + 1;
    item.querySelector('q').textContent = plain(range);
    item.querySelector('p').textContent = body;
    item.querySelector('small').textContent = L.page(view.rangeRects(range)[0].pageIndex + 1);
    item.addEventListener('click', () => { view.revealAnnotation(id); read(id); });
    return item;
  }));
}
// #endregion
const plain = ({ start, end }) => markdown.slice(start, end).replace(/[*_]/g, '');
$('title').textContent = L.title;
for (const id of ['save', 'cancel', 'edit', 'remove']) $(id).textContent = L[id];
$('body').placeholder = L.placeholder;
$('body').setAttribute('aria-label', L.placeholder);
render();

// The states the Cookbook photographs: a note being written, then one opened from its flag.
const [words, written] = t({
  en: ['some twenty million copies of books', 'Twenty million books in fifty years. How many before 1450?'],
  es: ['unos veinte millones de ejemplares', 'Veinte millones de libros en cincuenta años. ¿Cuántos había antes de 1450?'],
});
kitShots({
  write: () => {
    const range = quote(words);
    view.revealRange(range);
    view.setSelection(range);
    compose({ range });
    $('body').value = written;
  },
  open: () => {
    addNote(card.range, $('body').value);
    hide();
    view.revealAnnotation('n3');
    read('n3');
  },
});

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
