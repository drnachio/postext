// ═══ Postext Cookbook · Nº 227 · Writing on the page ══════════════════════════════════
// https://postext.dev/en/cookbook/writing-on-the-page
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Jost (SIL OFL 1.1) · Needs postext ≥ 1.139.4
//
// A chapter of a book on revising, and a person who clicks into its page and writes there:
// letters, Enter, Backspace, accents, an IME. createPageEditor wires the viewer, a layout
// worker, the edits written into Markdown and an undo history; the host adds a toolbar.
import { createPageEditor } from 'https://esm.sh/postext-viewer/editor';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'writing-on-the-page';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1c1b19', // text
  pencil: '#1f5a6b', // an editor's blue pencil: kicker, rule, folios
  muted: '#6a6660', // running heads
  paper: '#f9f6ef', // warm uncoated book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'pencil (defaults)', value: { hex: palette.pencil, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [14, 14.5]; // mm from the outer edge to the folios; pt of body leading

// #region book: an essay's page, an opener with a kicker and a folio at the foot
const opener = { enabled: true, minHeight: mm(36), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Jost',
    fontSize: pt(7.5), fontWeight: 500, letterSpacing: pt(1.6), textTransform: 'uppercase',
    color: col('pencil'), align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(6) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Source Serif 4',
    fontSize: pt(24), lineHeight: 1.08, fontWeight: 600, italic: true, color: col('ink'),
    align: 'left', overflow: 'wrap', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(3) }, size: { width: mm(84) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1), color: col('pencil'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4) },
      size: { width: mm(10) } } },
] } };
const running = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Jost', fontSize: pt(7), fontWeight: 500, letterSpacing: pt(1.1),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(10) } }, ...extra });
const header = { elements: [
  running('verso-title', '{title}', 'even', 'top-left', OUTER),
  running('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -OUTER),
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Jost', fontSize: pt(8),
    fontWeight: 500, color: col('pencil'),
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-10) } } },
] };
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(125), height: mm(190), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(19), bottom: mm(22), left: mm(17), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(10), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true, leftMin: 3, rightMin: 3 }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Jost', color: col('ink'), fontWeight: 500, levels: [
    { level: 1, fontFamily: 'Source Serif 4', fontSize: pt(24), advancedDesign: opener },
    { level: 2, fontSize: pt(9), lineHeight: pt(LEAD), letterSpacing: pt(0.9),
      textTransform: 'uppercase', color: col('pencil'), marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '700', '600i'],
  Jost: ['500'],
};

// #region labels: the toolbar and the viewer's announcements in the edition's language
const labels = t({
  en: { bold: 'Bold', italic: 'Italic', undo: 'Undo', redo: 'Redo', tools: 'Writing',
    words: (n) => `${n} words`,
    viewer: { input: 'The chapter’s text' } }, // the viewer speaks English unless told otherwise
  es: { bold: 'Negrita', italic: 'Cursiva', undo: 'Deshacer', redo: 'Rehacer', tools: 'Escritura',
    words: (n) => `${n} palabras`,
    viewer: { viewer: 'Páginas del libro', page: 'Página {n} de {count}',
      input: 'Texto del capítulo', selection: '{count} caracteres seleccionados',
      selectionCleared: 'Selección borrada' } },
});
// #endregion

// ─── 4 · Build & show ──────────────────────────────────────────────────────
// #region answer: a page editor over the chapter's Markdown, and the host's toolbar
// The editor loads the fonts, lays the text out on a worker of its own and shows the pages
// in a viewer that takes text. From here on the Markdown is the editor's.
const editor = await createPageEditor(document.getElementById('viewer'), {
  markdown,
  config,
  fonts: kitFonts(FONTS), // where the faces' files are: for the page and for the worker
  // A page at reading size.
  viewer: { zoom: 'fit-width', maxZoom: 0.95, gap: 24, labels: labels.viewer },
});
kitStatus(t({ en: 'The Patient Sentence · click on the page and write',
  es: 'La frase paciente · haz clic en la página y escribe' }));

const $ = (id) => document.getElementById(id);
const count = (md) => (md.replace(/^---[\s\S]*?\n---/, '').match(/[\p{L}\p{N}]+/gu) ?? []).length;
// The host hears the text after each edit (`change`: save it, send it on) and writes to
// its own page when the pages show it (`layout`): a write on `change` would cost the
// pages part of a frame.
const show = () => {
  $('count').textContent = labels.words(count(editor.markdown));
  $('undo').disabled = !editor.canUndo;
  $('redo').disabled = !editor.canRedo;
  syncMarks();
};
editor.on('layout', show);
editor.viewer.on('caretchange', syncMarks);
show();

// A button is an edit like the ones the keys send, with the names the keys use.
const clicks = {
  bold: () => editor.apply({ inputType: 'formatBold' }), // the selection, as ⌘B or Ctrl+B
  italic: () => editor.apply({ inputType: 'formatItalic' }),
  undo: () => editor.undo(),
  redo: () => editor.redo(),
};
for (const [id, run] of Object.entries(clicks)) {
  $(id).addEventListener('click', () => {
    run();
    editor.viewer.element.focus(); // back to the page: the next key is text again
  });
}
// #endregion

// Active formatting state for the Bold and Italic buttons.
function syncMarks() {
  const { markdown: md, selection: s } = editor;
  const [a, b] = s ? (s.anchor <= s.focus ? [s.anchor, s.focus] : [s.focus, s.anchor]) : [0, 0];
  const p0 = md.lastIndexOf('\n\n', a), p1 = md.indexOf('\n\n', b);
  const pre = s ? md.slice(p0 < 0 ? 0 : p0 + 2, a) : '';
  const post = s ? md.slice(b, p1 < 0 ? md.length : p1) : '';
  const bold = ((pre.match(/\*\*/g) ?? []).length & 1) === 1 && post.includes('**');
  const italic = ((pre.replace(/\*\*/g, '').match(/\*/g) ?? []).length & 1) === 1
    && post.replace(/\*\*/g, '').includes('*');
  $('bold').setAttribute('aria-pressed', String(bold));
  $('italic').setAttribute('aria-pressed', String(italic));
}

// The buttons are named for screen readers and hover tooltips.
const tips = { bold: '⌘B', italic: '⌘I', undo: '⌘Z', redo: '⇧⌘Z' };
for (const id of Object.keys(clicks)) {
  $(id).setAttribute('aria-label', labels[id]);
  $(id).title = `${labels[id]} (${tips[id]})`;
}
$('tools').setAttribute('aria-label', labels.tools);

// The states the Cookbook photographs: a sentence typed at a paragraph's end, then a
// phrase of it set in bold from the toolbar's edit.
const SENTENCE = t({ en: ' Read it once more on the page before you send it.',
  es: ' Léelo una vez más en la página antes de enviarlo.' });
const PHRASE = t({ en: 'on the page', es: 'en la página' });
kitShots({
  typed: async () => {
    // The end of a paragraph.
    const at = editor.markdown.indexOf('\n\n## ', editor.markdown.indexOf('## ') + 4);
    editor.viewer.setCaret({ focus: at, affinity: 'upstream' });
    for (const ch of SENTENCE) editor.apply({ inputType: 'insertText', text: ch });
    await editor.settled();
    editor.viewer.element.focus();
    editor.viewer.revealOffset(at + SENTENCE.length, { block: 'center' });
  },
  bold: async () => {
    const start = editor.markdown.indexOf(PHRASE, editor.markdown.indexOf(SENTENCE.trim()));
    editor.viewer.setSelection({ start, end: start + PHRASE.length });
    editor.apply({ inputType: 'formatBold' });
    await editor.settled();
    editor.viewer.revealOffset(start, { block: 'center' });
  },
});

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
