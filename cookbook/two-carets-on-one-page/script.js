// ═══ Postext Cookbook · Nº 229 · Two carets on one page ═══════════════════════════════
// https://postext.dev/en/cookbook/two-carets-on-one-page
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Crimson Pro, DM Sans (SIL OFL 1.1) · Needs postext ≥ 1.106.0
//
// A chapter two naturalists write together. One of them is you, in a page editor; the
// other one's caret is drawn by a layer of the host, with her name on a flag. Each change
// of the text comes with a map from the old offsets to the new, and mapOffset carries her
// caret through your edits; her own edits arrive as ranges and go in with setMarkdown.
import { createPageEditor } from 'https://esm.sh/postext-viewer/editor';
import { applyEdits, mapOffset } from 'https://esm.sh/postext/annotate';
import { caretRect } from 'https://esm.sh/postext/geometry';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'two-carets-on-one-page';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1a1c1b', // text
  reed: '#1d6b4f', // kicker, section heads, folios, and this writer's caret
  muted: '#646a66', // running heads
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'reed (defaults)', value: { hex: palette.reed, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [14, 15]; // mm from the outer edge to the folios; pt of body leading

const opener = { enabled: true, minHeight: mm(36), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'DM Sans',
    fontSize: pt(7.5), fontWeight: 500, letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('reed'), align: 'center', placement: { anchor: { to: 'container', edge: 'top' },
      offset: { y: mm(6) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Crimson Pro',
    fontSize: pt(30), lineHeight: 1.05, fontWeight: 400, italic: true, color: col('ink'),
    align: 'center', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(3) } } },
] } };
const running = (id, content, parity, edge, x) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'DM Sans', fontSize: pt(7), fontWeight: 500,
  letterSpacing: pt(1.1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(10) } } });
const header = { elements: [
  running('verso-title', '{title}', 'even', 'top-left', OUTER),
  running('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -OUTER),
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'DM Sans', fontSize: pt(8),
    fontWeight: 500, color: col('reed'),
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-10) } } },
] };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(128), height: mm(198), dpi: 150,
    margins: { top: mm(20), bottom: mm(23), left: mm(18), right: mm(15), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Crimson Pro', fontSize: pt(11.5), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'DM Sans', color: col('ink'), fontWeight: 500, levels: [
    { level: 1, fontFamily: 'Crimson Pro', fontSize: pt(30), advancedDesign: opener },
    { level: 2, fontSize: pt(8.5), lineHeight: pt(LEAD), letterSpacing: pt(1.1),
      textTransform: 'uppercase', color: col('reed'), marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Crimson Pro': ['400', '400i', '700'],
  'DM Sans': ['500', '700'],
};

const labels = t({
  en: { me: 'You', them: 'Inés', play: 'Let Inés write', pause: 'Pause Inés',
    where: (page) => `Inés is on page ${page}`,
    viewer: { input: 'The chapter’s text' } },
  es: { me: 'Tú', them: 'Inés', play: 'Que escriba Inés', pause: 'Pausar a Inés',
    where: (page) => `Inés está en la página ${page}`,
    viewer: { viewer: 'Páginas del capítulo', page: 'Página {n} de {count}',
      input: 'Texto del capítulo', selection: '{count} caracteres seleccionados',
      selectionCleared: 'Selección borrada' } },
});

// ─── 4 · Build & show ──────────────────────────────────────────────────────
// #region editor: the page editor, for the writer at this keyboard
const editor = await createPageEditor(document.getElementById('viewer'), {
  markdown,
  config,
  fonts: kitFonts(FONTS),
  viewer: { zoom: 'fit-width', maxZoom: 0.95, gap: 24, labels: labels.viewer },
});
const view = editor.viewer;
// #endregion

// ─── 5 · Her caret ─────────────────────────────────────────────────────────
// Where the other writer is when the chapter opens: the end of a paragraph.
const HER_PLACE = t({ en: 'across the dyke on the twelfth.', es: 'del canal el doce.' });
const HER_COLOUR = '#c2571a';

// #region answer: another writer's caret, carried through every change of the text
let theirs = markdown.indexOf(HER_PLACE) + HER_PLACE.length; // an offset of the text as it is now
let drawn = theirs; // the same place in the text the pages show

// Each change tells how the offsets moved: yours, an undo, or an edit of hers.
editor.on('change', ({ map }) => {
  theirs = mapOffset(map, theirs);
});
// The pages have caught up with the text: her caret is drawn where it now stands.
editor.on('layout', () => {
  drawn = theirs;
  view.refreshLayers();
  tell();
});

// A layer paints in page px, over the text, on the pages in view.
view.addLayer({
  id: 'her-caret',
  paint(ctx, { pageIndex, document: doc }) {
    const line = caretRect(doc, drawn);
    if (line?.pageIndex !== pageIndex) return;
    ctx.strokeStyle = ctx.fillStyle = HER_COLOUR;
    ctx.lineWidth = 2;
    ctx.stroke(new Path2D(`M${line.from.x} ${line.from.y}L${line.to.x} ${line.to.y}`));
    // Her name on a flag over the caret.
    ctx.font = '700 13px "DM Sans"';
    const width = ctx.measureText(labels.them).width + 10;
    ctx.fillRect(line.from.x - 1, line.from.y - 17, width, 17);
    ctx.fillStyle = '#fff';
    ctx.fillText(labels.them, line.from.x + 4, line.from.y - 4.5);
  },
});

/** An edit of hers, as the network brings it: a range of the text and what replaces it. */
function receive(edit) {
  const { markdown: next } = applyEdits(editor.markdown, [edit]);
  editor.setMarkdown(next, { history: 'keep' }); // your caret is carried across her edit
  theirs = edit.start + edit.text.length; // and hers stands after what she wrote
}
// #endregion

// ─── 6 · The other writer, played by the pen ────────────────────────────────
const $ = (id) => document.getElementById(id);
$('me').textContent = labels.me;
$('them').textContent = labels.them;
function tell() {
  const line = caretRect(view.document, drawn);
  $('where').textContent = line ? labels.where(line.pageIndex + 1) : '';
}
tell();

// What she writes: a sentence at the end of her paragraph, a letter at a time.
const HERS = t({ en: ' By the weekend there were five along the dyke.',
  es: ' El fin de semana ya eran cinco a lo largo del canal.' });
let sent = 0;
let timer = 0;
const type = () => receive({ start: theirs, end: theirs, text: HERS[sent++] });
function play(on) {
  clearInterval(timer);
  timer = on && sent < HERS.length ? setInterval(() => {
    type();
    if (sent >= HERS.length) play(false);
  }, 140) : 0;
  $('play').textContent = timer ? labels.pause : labels.play;
  $('play').hidden = sent >= HERS.length;
}
$('play').addEventListener('click', () => play(!timer));
play(false);
kitStatus(t({ en: 'The Tidal Year · click on the page and write while Inés does',
  es: 'El año de las mareas · haz clic en la página y escribe mientras Inés escribe' }));

// The states the Cookbook photographs: her sentence written, then a sentence of yours in
// the paragraph above hers, which moves her text and her caret down the page.
const MINE = t({ en: ' A heron stood at the sluice the whole time and never moved.',
  es: ' Una garza estuvo en la compuerta todo el rato, sin moverse.' });
const MY_PLACE = t({ en: 'They will be gone before the month is out.',
  es: 'Se habrán ido antes de que acabe el mes.' });
kitShots({
  hers: async () => {
    while (sent < HERS.length) type();
    play(false);
    await editor.settled();
    view.revealOffset(theirs, { block: 'center' });
  },
  mine: async () => {
    view.setCaret(editor.markdown.indexOf(MY_PLACE) + MY_PLACE.length);
    for (const ch of MINE) editor.apply({ inputType: 'insertText', text: ch });
    await editor.settled();
    view.element.focus();
    view.revealOffset(editor.selection.focus, { block: 'start' });
  },
});

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
