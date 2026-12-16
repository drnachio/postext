// ═══ Postext Cookbook · Nº 214 · Proofreading marks: strike, replace and insert ══════
// https://postext.dev/en/cookbook/proofreading-marks-on-pages
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Libre Caslon Text (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// The first page of a short story with an editor's corrections drawn on it, as a proofing
// tool shows them: struck words, a replacement written over the words it replaces, and a
// caret where a word goes in. The list beside the page is the same corrections; pressing a
// mark, with the pointer or the keyboard, picks its entry.
import { buildDocumentWithFonts } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'proofreading-marks-on-pages';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1d1b19', // text
  accent: '#5b4a8a', // a dusk violet: the story's title, rule and folio
  muted: '#6b6378', // the story kicker
  paper: '#faf7f2', // warm uncoated book paper for the first proof
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion

// #region page: a short-story page with generous leading, room for the marks between lines
const opener = { enabled: true, minHeight: mm(19), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{title}', fontFamily: 'Libre Caslon Text',
    fontSize: pt(7.5), letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('muted'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(0) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Libre Caslon Text',
    fontSize: pt(22), lineHeight: 1.1, italic: true, color: col('accent'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(1.5) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.9), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(3) },
      size: { width: mm(14) } } },
] } };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(130), height: mm(206), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(16), bottom: mm(19), left: mm(18), right: mm(18) } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Libre Caslon Text', fontSize: pt(10), lineHeight: pt(17),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Libre Caslon Text', color: col('accent'), fontWeight: 400, levels: [
    { level: 1, fontSize: pt(22), italic: true, marginBottom: pt(8), advancedDesign: opener },
  ] },
  header: { elements: [] },
  footer: { elements: [
    { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Libre Caslon Text',
      fontSize: pt(9), color: col('accent'), align: 'center',
      placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-11) } } },
  ] },
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Libre Caslon Text': ['400', '400i'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Night Service · first proof', es: 'Servicio nocturno · primeras pruebas' }));

// #region corrections: the editor's corrections, as a proofing tool stores them
// [kind, a quote that finds the place, the words marked in it, the new text]
// A tool stores the offsets; the pen finds them from quotes so that both editions run.
const edits = t({
  en: [['strike', 'for for forty', 'for '], ['replace', 'had lain her', 'lain', 'laid'],
    ['strike', 'the very last', 'very '], ['replace', 'had recieved a', 'recieved', 'received'],
    ['insert', 'nothing the dark', 'the dark', 'in ']],
  es: [['replace', 'habían dos faroles', 'habían', 'había'],
    ['replace', 'había recivido', 'recivido', 'recibido'], ['insert', 'segura que', 'que', 'de '],
    ['strike', 'todo el el valle', 'el '], ['strike', 'subió arriba', ' arriba']],
}).map(([kind, quote, words, text], i) => {
  const start = markdown.indexOf(quote) + quote.indexOf(words);
  // An insertion marks a point: the range is empty, before the words that follow it.
  const end = kind === 'insert' ? start : start + words.length;
  return { id: `e${i + 1}`, kind, range: { start, end }, text };
});
// #endregion

const L = t({
  en: { title: 'Corrections', count: (n) => `${n} marks`,
    strike: 'Delete', replace: 'Replace', insert: 'Insert', viewer: {} },
  es: { title: 'Correcciones', count: (n) => `${n} marcas`,
    strike: 'Suprimir', replace: 'Sustituir', insert: 'Insertar',
    viewer: { viewer: 'Páginas del cuento', page: 'Página {n} de {count}',
      kinds: { strike: 'Supresión', replace: 'Sustitución', insert: 'Inserción' } } },
});

// #region answer: the corrections drawn on the page, and a press on one picks its entry
const view = createViewer(document.getElementById('viewer'), {
  document: doc, markdown, zoom: 'fit-width', labels: L.viewer,
  marks: { paper: palette.paper }, // label backdrops match the warm proof paper
  annotations: edits, // strike, replace (text over the struck words) and insert (a caret)
});
const entries = new Map(edits.map((e, i) => [e.id, entry(e, i + 1)]));
const pick = (id) => {
  for (const [key, li] of entries) {
    li.classList.toggle('active', key === id);
    li.firstChild.ariaCurrent = key === id ? 'true' : null;
  }
};
view.on('annotationclick', ({ id }) => {
  pick(id);
  entries.get(id)?.scrollIntoView({ block: 'nearest' });
}); // pointer, Enter or Space
pick('e2');
// #endregion

// One row of the list: the kind, the words as they stand and what replaces them.
function entry({ id, kind, range, text }, n) {
  const li = document.createElement('li');
  li.dataset.kind = kind;
  li.innerHTML = '<button type="button"><span class="meta"><b></b><small></small></span>'
    + '<span class="change"><del></del>'
    + '<span class="arrow" aria-hidden="true"></span><ins></ins></span></button>';
  li.querySelector('b').textContent = L[kind];
  li.querySelector('small').textContent = `#${n}`;
  const removed = markdown.slice(range.start, range.end).trim();
  const added = text?.trim() ?? '';
  li.querySelector('del').textContent = removed;
  li.querySelector('.arrow').textContent = removed && added ? '→' : '';
  li.querySelector('ins').textContent = added;
  li.firstChild.addEventListener('click', () => { pick(id); view.revealAnnotation(id); });
  document.getElementById('edits').append(li);
  return li;
}
document.getElementById('heading').textContent = L.title;
document.getElementById('summary').textContent = L.count(edits.length);

// The states the Cookbook photographs: the last correction picked from the list.
kitShots({ last: () => {
  pick('e5');
  view.revealAnnotation('e5', { behavior: 'auto', block: 'center' });
} });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
