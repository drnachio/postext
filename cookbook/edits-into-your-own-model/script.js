// ═══ Postext Cookbook · Nº 228 · Edits of the page into your own model ════════════════
// https://postext.dev/en/cookbook/edits-into-your-own-model
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Newsreader, Barlow Condensed (SIL OFL 1.1) · Needs postext ≥ 1.139.5
//
// A chapter of a newspaper's stylebook that a CMS keeps as rows: an id, a kind and a text
// each. The viewer takes the keys and says what the person did; the pen turns each edit
// into an operation on the rows (a text changed, a row split, two rows joined), writes
// the Markdown from them and shows the new pages. The rows stay the truth.
import { buildDocument, buildDocumentWithFonts } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';
import { applyEdit } from 'https://esm.sh/postext-viewer/markdown';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'edits-into-your-own-model';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1b1a18', press: '#a3261c', // text; masthead red for kicker, heads, folios
  muted: '#6b6761', paper: '#f8f5ee', // running heads; warm uncoated stylebook paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'press (defaults)', value: { hex: palette.press, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [13, 14]; // mm from the outer edge to the folios; pt of body leading

const opener = { enabled: true, minHeight: mm(34), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Barlow Condensed',
    fontSize: pt(9), fontWeight: 600, letterSpacing: pt(1.4), textTransform: 'uppercase',
    color: col('press'), align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(4) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Newsreader',
    fontSize: pt(27), lineHeight: 1.05, fontWeight: 700, color: col('ink'), align: 'left',
    overflow: 'wrap', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(2.5) }, size: { width: mm(90) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(2), color: col('press'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4) },
      size: { width: mm(100) } } },
] } };
const running = (id, content, parity, edge, x) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Barlow Condensed', fontSize: pt(8), fontWeight: 600,
  letterSpacing: pt(1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(9) } } });
const header = { elements: [
  running('verso-title', '{title}', 'even', 'top-left', OUTER),
  running('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -OUTER),
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Barlow Condensed',
    fontSize: pt(9), fontWeight: 600, color: col('press'),
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-9) } } },
] };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }), colorPalette, header, footer,
  page: { sizePreset: 'custom', width: mm(130), height: mm(200), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(18), bottom: mm(20), left: mm(17), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Newsreader', fontSize: pt(10.4), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true, leftMin: 3, rightMin: 3 }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Barlow Condensed', color: col('ink'), fontWeight: 600, levels: [
    { level: 1, fontFamily: 'Newsreader', fontSize: pt(27), advancedDesign: opener },
    { level: 2, fontSize: pt(11), lineHeight: pt(LEAD), letterSpacing: pt(0.8),
      textTransform: 'uppercase', color: col('press'), marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i', '700', '700i'], 'Barlow Condensed': ['600'] };

const labels = t({
  en: { rows: 'The chapter’s rows', undo: 'Undo', cols: ['ID', 'Kind', 'Text', 'Len'],
    kinds: { title: 'title', section: 'section', rule: 'rule' },
    changed: (id) => `${id}: text changed`, split: (id, made) => `${id} split: ${made} is new`,
    joined: (id, gone) => `${gone} joined into ${id}`,
    locked: 'The title is the publisher’s: not changed',
    undone: 'One step undone', start: 'Click on the page and write',
    viewer: { input: 'The chapter’s text' } },
  es: { rows: 'Las filas del capítulo', undo: 'Deshacer', cols: ['ID', 'Tipo', 'Texto', 'Lon.'],
    kinds: { title: 'título', section: 'sección', rule: 'norma' },
    changed: (id) => `${id}: texto cambiado`,
    split: (id, made) => `${id} partida: ${made} es nueva`,
    joined: (id, gone) => `${gone} unida a ${id}`,
    locked: 'El título es de la editorial: no cambia',
    undone: 'Un paso deshecho', start: 'Haz clic en la página y escribe',
    viewer: { viewer: 'Páginas del capítulo', page: 'Página {n} de {count}',
      input: 'Texto del capítulo', selection: '{count} caracteres seleccionados',
      selectionCleared: 'Selección borrada' } },
});

// ─── 4 · Build & show ──────────────────────────────────────────────────────
// #region model: the host's rows, and the Markdown written from them
// What a CMS has in its database. Here the rows are read from the sample once; from then
// on the Markdown is only ever written from them.
const HEAD = { title: '# ', section: '## ', rule: '' };
const [, front, body] = markdown.match(/^(---[\s\S]*?\n---\n+)([\s\S]*)$/);
let serial = 0;
const row = (kind, text, kicker = '') => ({ id: `r${++serial}`, kind, text, kicker, at: 0 });
const rows = body.trim().split(/\n{2,}/).map((block) => {
  const kind = block.startsWith('## ') ? 'section' : block.startsWith('# ') ? 'title' : 'rule';
  const [, text, kicker = ''] = block.slice(HEAD[kind].length)
    .match(/^(.*?)(?:\s+\{kicker="([^"]+)"\})?$/);
  return row(kind, text, kicker);
});

/** The chapter as Markdown; each row notes where its text starts in it. */
function write() {
  let md = front;
  rows.forEach((r, i) => {
    r.at = md.length + HEAD[r.kind].length;
    const attr = r.kicker ? ` {kicker="${r.kicker}"}` : '';
    md += HEAD[r.kind] + r.text + attr + (i < rows.length - 1 ? '\n\n' : '');
  });
  return md;
}

/** A place of the Markdown as a row and a place in its text. */
function locate(offset) {
  const i = Math.max(0, rows.findLastIndex((r) => r.at <= offset));
  return { i, at: Math.min(Math.max(offset - rows[i].at, 0), rows[i].text.length) };
}
// #endregion

// #region pages: a viewer that takes text, and a layout after every operation
const first = write();
const view = createViewer(document.getElementById('viewer'), {
  document: await buildDocumentWithFonts({ markdown: first, editing: true }, config,
    kitFonts(FONTS)),
  markdown: first,
  editable: true, // a caret, the keys, the IME and the clipboard; the text stays the host's
  composition: 'commit', // an IME's word reaches the rows once, when it is finished
  zoom: 'fit-width', maxZoom: 0.7, gap: 38, labels: labels.viewer,
});

/** Lay the rows out and show them, with the caret where the operation left it. */
function show(anchor, focus = anchor, affinity = 'downstream') {
  const md = write();
  const doc = buildDocument({ markdown: md, editing: true }, config); // 20 ms for a chapter
  const offset = (place) => rows[place.i].at + place.at;
  view.setDocument(doc, { markdown: md,
    caret: { anchor: offset(anchor), focus: offset(focus), affinity }, reveal: 'caret' });
}
// #endregion

// ─── 5 · Edits ─────────────────────────────────────────────────────────────
// #region answer: an edit of the page becomes an operation on the rows
const past = []; // the host's own undo: the rows before each operation
function onEdit(e) {
  if (e.inputType === 'historyUndo') { e.preventDefault(); return undo(); }
  const [from, to] = [locate(e.range.start), locate(e.range.end)];
  if (rows[from.i].kind === 'title' || rows[to.i].kind === 'title') {
    e.preventDefault(); // who may change what is the host's to say
    return say(labels.locked, 'locked');
  }
  past.push({ rows: structuredClone(rows), caret: view.caret });
  const target = rows[from.i];
  const range = { start: from.at, end: to.at };
  const gone = rows.slice(from.i + 1, to.i + 1).map((r) => r.id);
  if (gone.length) { // the range runs over a row's end: those rows join the first
    const joined = rows.splice(from.i + 1, gone.length).map((r) => r.text);
    range.end += target.text.length + joined.slice(0, -1).reduce((n, s) => n + s.length, 0);
    target.text += joined.join('');
  }
  // Inside a row the text is Markdown; applyEdit writes the edit into it.
  const joinOnly = gone.length && range.start === range.end && e.inputType.startsWith('delete');
  const done = joinOnly ? null : applyEdit(target.text, { ...e, range });
  if (!done && !gone.length) return past.pop(); // nothing changed
  const text = done?.markdown ?? target.text;
  // A paragraph break in a row's text is two rows.
  const parts = text.split(/\n{2,}/);
  target.text = parts[0];
  const made = parts.slice(1).map((part) => row('rule', part));
  rows.splice(from.i + 1, 0, ...made);
  const place = (offset) => {
    const before = text.slice(0, offset).split(/\n{2,}/);
    return { i: from.i + before.length - 1, at: before.at(-1).length };
  };
  const caret = done?.selection ?? { anchor: range.start, focus: range.start };
  show(place(caret.anchor), place(caret.focus), caret.affinity);
  const note = made.length ? labels.split(target.id, made[0].id)
    : gone.length ? labels.joined(target.id, gone.join(', ')) : labels.changed(target.id);
  say(note, 'edited');
}
view.on('edit', onEdit);
// #endregion

// #region undo: the history is the host's, as the rows are
function undo() {
  const before = past.pop();
  if (!before) return;
  rows.splice(0, rows.length, ...before.rows);
  write();
  const caret = before.caret ?? { anchor: rows[0].at, focus: rows[0].at };
  show(locate(caret.anchor), locate(caret.focus), caret.affinity);
  say(labels.undone, 'edited');
}
// #endregion

// ─── 6 · The rows, beside the pages ────────────────────────────────────────
const $ = (id) => document.getElementById(id);
const span = (cls, text) => Object.assign(document.createElement('span'),
  { className: cls, textContent: text });
const LOCK = '<svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true">'
  + '<path d="M3.5 5.5V4a2.5 2.5 0 0 1 5 0v1.5M2.5 5.5h7v5h-7z" fill="none" '
  + 'stroke="currentColor" stroke-width="1.25" stroke-linejoin="round"/></svg>';
$('rows-title').textContent = labels.rows;
$('undo-label').textContent = labels.undo;
$('undo').title = `${labels.undo} (⌘Z)`;
$('undo').addEventListener('click', () => { undo(); view.element.focus(); });
$('cols').replaceChildren(...labels.cols.map((name) => span('', name)));

function say(message, state = '') {
  $('last').textContent = message; $('last').dataset.state = state; list();
}
/** The rows as the database holds them; the one the caret is in is marked. */
function list() {
  const current = view.caret ? rows[locate(view.caret.focus).i].id : null;
  $('rows-count').textContent = String(rows.length);
  $('undo').disabled = past.length === 0;
  $('rows').replaceChildren(...rows.map((r) => {
    const item = document.createElement('li');
    const go = Object.assign(document.createElement('button'), { type: 'button' });
    if (r.id === current) go.setAttribute('aria-current', 'true');
    const kind = span('kind', labels.kinds[r.kind]);
    kind.dataset.kind = r.kind;
    if (r.kind === 'title') kind.insertAdjacentHTML('afterbegin', LOCK);
    go.append(span('id', r.id), kind, span('text', r.text || '¶'),
      span('size', String(r.text.length)));
    go.addEventListener('click', () => {
      view.setCaret(r.at); view.revealOffset(r.at, { block: 'center' }); view.element.focus();
    });
    item.append(go); return item;
  }));
  $('rows').querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' });
}
view.on('caretchange', list); say(labels.start);
kitStatus(t({ en: 'The Harbour Gazette Stylebook · the rows follow what is written on the page',
  es: 'Libro de estilo de La Gaceta del Puerto · las filas siguen lo que se escribe' }));

// The states the Cookbook photographs: a clause typed into a rule, then Enter inside it.
const ADDED = t({ en: ', and 9 lighters', es: ' y 9 gabarras' });
const AFTER = t({ en: '120 boxes of hake', es: '120 cajas de merluza' });
const CUT = t({ en: ' A number that opens', es: ' El número que abre' });
const edit = (inputType, range, text) => onEdit({ inputType, range, text, composing: false,
  preventDefault() {} });
kitShots({
  typed: () => {
    const at = view.markdown.indexOf(AFTER) + AFTER.length;
    view.setCaret(at); edit('insertText', { start: at, end: at }, ADDED); view.element.focus();
  },
  split: () => {
    const at = view.markdown.indexOf(CUT); view.setSelection({ start: at, end: at + 1 });
    edit('insertParagraph', { start: at, end: at + 1 }); view.element.focus();
  },
});

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
