// ═══ Postext Cookbook · Nº 229 · Two carets on one page ═══════════════════════════════
// https://postext.dev/en/cookbook/two-carets-on-one-page
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Crimson Pro, DM Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.5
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
  reed: '#1d6b4f', // kicker, rule, section heads, folios, and this writer's caret
  muted: '#646a66', // running heads
  paper: '#f8f6f0', // warm uncoated field-journal paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'reed (defaults)', value: { hex: palette.reed, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [14, 15]; // mm from the outer edge to the folios; pt of body leading

const opener = { enabled: true, minHeight: mm(28), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'DM Sans',
    fontSize: pt(7.5), fontWeight: 500, letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('reed'), align: 'center', placement: { anchor: { to: 'container', edge: 'top' },
      offset: { y: mm(4) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Crimson Pro',
    fontSize: pt(30), lineHeight: 1.05, fontWeight: 400, italic: true, color: col('ink'),
    align: 'center', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(2) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.75), color: col('reed'),
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { y: mm(22) },
      size: { width: mm(14) } } },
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
    backgroundColor: col('paper'),
    margins: { top: mm(18), bottom: mm(22), left: mm(18), right: mm(15), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Crimson Pro', fontSize: pt(11.5), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'DM Sans', color: col('ink'), fontWeight: 500,
    balancing: { enabled: false }, levels: [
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
  en: { me: 'You', them: 'Inés', tools: 'Collaborators',
    play: 'Let Inés write', pause: 'Pause Inés', done: 'Inés finished',
    where: (page) => `Inés · page ${page}`,
    viewer: { input: 'The chapter’s text' } },
  es: { me: 'Tú', them: 'Inés', tools: 'Colaboradores',
    play: 'Que escriba Inés', pause: 'Pausar a Inés', done: 'Inés terminó',
    where: (page) => `Inés · página ${page}`,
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
  viewer: { zoom: 'fit-width', maxZoom: 0.9, gap: 24, labels: labels.viewer },
});
const view = editor.viewer;
// #endregion

// ─── 5 · Her caret ─────────────────────────────────────────────────────────
// Where the other writer is when the chapter opens: the end of a paragraph on page 1.
const HER_PLACE = t({ en: 'twice in a twelvemonth.', es: 'dos veces en doce meses.' });
const HER_COLOUR = '#c2571a';

// #region answer: another writer's caret, carried through every change of the text
let theirs = markdown.indexOf(HER_PLACE) + HER_PLACE.length; // an offset of the text as it is now
let drawn = theirs; // the same place in the text the pages show

// Each change tells how the offsets moved: yours, an undo, or an edit of hers.
editor.on('change', ({ map }) => { theirs = mapOffset(map, theirs); });
// The pages have caught up with the text: her caret is drawn where it now stands.
editor.on('layout', () => { drawn = theirs; view.refreshLayers(); tell(); });

// A layer paints in page px, over the text, on the pages in view.
view.addLayer({
  id: 'her-caret',
  paint(ctx, { pageIndex, document: doc }) {
    const line = caretRect(doc, drawn);
    if (line?.pageIndex !== pageIndex) return;
    ctx.strokeStyle = ctx.fillStyle = HER_COLOUR;
    ctx.lineWidth = 2;
    ctx.stroke(new Path2D(`M${line.from.x} ${line.from.y}L${line.to.x} ${line.to.y}`));
    // Her name on a flag flying from the caret; flip left near the right margin.
    ctx.font = '700 11.5px "DM Sans"';
    const w = Math.ceil(ctx.measureText(labels.them).width) + 12;
    const flip = line.from.x + w > doc.pages[pageIndex].width - 14;
    const [x, y, h] = [flip ? line.from.x - w : line.from.x, line.from.y + 2, 16];
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, flip ? [4, 0, 0, 4] : [0, 4, 4, 0]);
    ctx.fill();
    ctx.fillStyle = '#fff';
    ctx.textBaseline = 'middle';
    ctx.fillText(labels.them, x + 6, y + h / 2 + 0.5);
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
$('tools').setAttribute('aria-label', labels.tools);
$('me').textContent = labels.me;
$('them').textContent = labels.them;
function tell() {
  const line = caretRect(view.document, drawn);
  $('where').textContent = line ? labels.where(line.pageIndex + 1) : '';
}
tell();

// What she writes: a sentence at the end of her paragraph, a letter at a time.
const HERS = t({ en: ' By low water her iron ribs stood dry above the channel.',
  es: ' Con la bajamar sus cuadernas de hierro quedaron al aire sobre el canal.' });
let sent = 0;
let timer = 0;
const type = () => receive({ start: theirs, end: theirs, text: HERS[sent++] });
function play(on) {
  clearInterval(timer);
  timer = on && sent < HERS.length ? setInterval(() => {
    type();
    if (sent >= HERS.length) play(false);
  }, 140) : 0;
  const done = sent >= HERS.length;
  $('play').textContent = done ? labels.done : timer ? labels.pause : labels.play;
  $('play').disabled = done;
}
$('play').addEventListener('click', () => play(!timer));
play(false);
kitStatus(t({ en: 'The Tidal Year · click on the page and write while Inés does',
  es: 'El año de las mareas · haz clic en la página y escribe mientras Inés escribe' }));

// The states the Cookbook photographs: her sentence written, then a sentence of yours in
// the paragraph above hers, which moves her text and her caret down the page.
const MINE = t({ en: ' Even the wind reads differently from the bank and from the reeds.',
  es: ' Hasta el viento parece distinto desde el talud y desde el juncal.' });
const MY_PLACE = t({ en: 'notebooks that seldom agree.', es: 'rara vez coinciden.' });
kitShots({
  hers: async () => {
    while (sent < HERS.length) type();
    play(false);
    await editor.settled();
  },
  mine: async () => {
    view.setCaret(editor.markdown.indexOf(MY_PLACE) + MY_PLACE.length);
    for (const ch of MINE) editor.apply({ inputType: 'insertText', text: ch });
    await editor.settled();
    view.element.focus();
  },
});

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
