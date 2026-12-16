// ═══ Postext Cookbook · Nº 212 · Select on the page, read the Markdown range and text ═══
// https://postext.dev/en/cookbook/selection-as-markdown-range
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Newsreader, Archivo, Chivo (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// An article on lighthouse lenses in postext-viewer, with a panel beside it that a review
// tool would fill from the selection: the range in the Markdown, the Markdown it covers and
// the paragraph around it. The pen selects one sentence itself; drag over the page to change it.
import { buildDocumentWithFonts, rangeRects } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'selection-as-markdown-range';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1a2026', // text: a cool slate near-black
  accent: '#1d5c73', // harbour blue: kicker, headings, rule and folios
  muted: '#5c6670', // running heads
  rule: '#cfd6dc', // quiet horizontal hairline
  paper: '#f9f7f2', // warm uncoated magazine paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [17, 14]; // mm from the outer edge to running heads; pt of body leading

// #region page: a magazine feature page, sunk opener, running heads and drop folio
const opener = { enabled: true, minHeight: mm(34), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Chivo',
    fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('accent'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(4) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Archivo', fontSize: pt(21.5),
    lineHeight: 1.08, fontWeight: 700, color: col('accent'), align: 'left', overflow: 'wrap',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(2.5) },
      size: { width: mm(104) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4) },
      size: { width: mm(18) } } },
] } };
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Chivo', fontSize: pt(7), fontWeight: 600,
  letterSpacing: pt(1.1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(11) } }, ...extra });
const header = { elements: [
  head('verso-title', '{title}', 'even', 'top-left', OUTER),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -OUTER),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal',
    thickness: pt(0.5), color: col('rule'),
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(15.5) },
      size: { width: 'fill' } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Chivo', fontSize: pt(8),
    fontWeight: 600, color: col('accent'), align: 'center',
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-11) } } },
] };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  layout: { layoutType: 'single' },
  page: { sizePreset: 'custom', width: mm(140), height: mm(210), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(20), bottom: mm(22), left: mm(19), right: mm(OUTER), mirror: true } },
  bodyText: { fontFamily: 'Newsreader', fontSize: pt(9.8), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Archivo', color: col('accent'), fontWeight: 600,
    balancing: { enabled: false },
    levels: [
      { level: 1, fontSize: pt(21.5), advancedDesign: opener },
      { level: 2, fontSize: pt(10.8), lineHeight: pt(LEAD), marginTop: pt(LEAD),
        marginBottom: pt(0) },
    ] },
  header,
  footer,
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Newsreader: ['400', '400i'],
  Archivo: ['600', '700'],
  Chivo: ['600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Coastal Lights · a selection', es: 'Luces de costa · una selección' }));

const L = t({
  en: { none: 'Select some words on the page.',
    lines: (n, pages) => `${n} ${n === 1 ? 'line' : 'lines'} on ${pages.length === 1
      ? 'page' : 'pages'} ${pages.join(', ')}`,
    viewer: {} },
  es: { none: 'Selecciona unas palabras en la página.',
    lines: (n, pages) => `${n} ${n === 1 ? 'línea' : 'líneas'} en ${pages.length === 1
      ? 'la página' : 'las páginas'} ${pages.join(', ')}`,
    viewer: { viewer: 'Páginas del artículo', page: 'Página {n} de {count}',
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada' } },
});
const $ = (id) => document.getElementById(id);

// #region answer: the selection as a range of the Markdown, its source and its lines
const view = createViewer($('viewer'), {
  document: doc,
  markdown, // with it, each selection event carries the Markdown it covers
  gap: 24,
  zoom: 'fit-page', labels: L.viewer,
});
view.on('selectionchange', ({ range, text }) => {
  $('panel').classList.toggle('empty', !range);
  if (!range) return void ($('range').textContent = L.none);
  $('range').textContent = `{ start: ${range.start}, end: ${range.end} }`;
  $('text').textContent = text; // the Markdown, emphasis marks included
  // The range is a plain value: the core API places it too, one piece per line, in page px.
  const rects = rangeRects(doc, range);
  const pages = [...new Set(rects.map((r) => r.pageIndex + 1))];
  $('lines').textContent = L.lines(rects.length, pages);
  // The paragraph around it: offsets count in the Markdown file, front matter included.
  const prev = markdown.lastIndexOf('\n\n', range.start);
  const from = prev < 0 ? 0 : prev + 2;
  let to = markdown.indexOf('\n\n', range.end);
  if (to < 0) to = markdown.length; // the last paragraph
  const mark = Object.assign(document.createElement('mark'), { textContent: text });
  const [before, after] = [markdown.slice(from, range.start), markdown.slice(range.end, to)];
  $('source').replaceChildren(before, mark, after);
});
// #endregion

// #region restore: a selection made from code, as a tool reopening a saved range does
const quote = t({ en: 'The first *lentille à échelons* was lit in July 1823',
  es: 'La primera *lentille à échelons* se encendió en julio de 1823' });
const start = markdown.indexOf(quote);
view.setSelection({ start, end: start + quote.length });
// #endregion

// The panel's captions in the edition's language.
for (const el of document.querySelectorAll('[data-en]')) el.textContent = t(el.dataset);

// The states the Cookbook photographs: the whole paragraph around the quote selected.
kitShots({ paragraph: () => {
  const prev = markdown.lastIndexOf('\n\n', start);
  const from = prev < 0 ? 0 : prev + 2;
  const to = markdown.indexOf('\n\n', start);
  view.setSelection({ start: from, end: to < 0 ? markdown.length : to });
} });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
