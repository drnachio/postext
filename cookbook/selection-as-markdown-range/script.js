// ═══ Postext Cookbook · Nº 212 · Select on the page, read the Markdown range and text ═══
// https://postext.dev/en/cookbook/selection-as-markdown-range
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Newsreader, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.103.0
//
// An article on lighthouse lenses in postext-viewer, with a panel beside it that a review
// tool would fill from the selection: the range in the Markdown, the Markdown it covers and
// the paragraph around it. The pen selects one sentence itself; drag over the page to change it.
import { buildDocumentWithFonts, renderPageToCanvas, rangeRects } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'selection-as-markdown-range';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1b1f24', // text: a cool near-black
  accent: '#1d5c73', // harbour blue: headings and folio
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion

// #region page: a magazine page, one column, a folio at the foot
const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  layout: { layoutType: 'single' },
  page: { sizePreset: 'custom', width: mm(140), height: mm(210), dpi: 150,
    margins: { top: mm(20), bottom: mm(24), left: mm(22), right: mm(22) } },
  bodyText: { fontFamily: 'Newsreader', fontSize: pt(10.5), lineHeight: pt(15),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Archivo', color: col('accent'), fontWeight: 600, levels: [
    { level: 1, fontSize: pt(22), lineHeight: pt(26), marginTop: pt(6), marginBottom: pt(15) },
    { level: 2, fontSize: pt(10), lineHeight: pt(15), marginTop: pt(15), marginBottom: pt(0) },
  ] },
  header: { elements: [] },
  footer: { elements: [
    { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Archivo', fontSize: pt(8),
      fontWeight: 600, color: col('accent'), align: 'center',
      placement: { anchor: { to: 'page', edge: 'bottom-center' }, offset: { y: mm(-12) } } },
  ] },
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Newsreader: ['400', '400i'],
  Archivo: ['600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Coastal Lights · a selection', es: 'Luces de costa · una selección' }));

const L = t({
  en: { none: 'Select some words on the page.',
    lines: (n, p) => `${n} line${n > 1 ? 's' : ''} on page ${p}`, viewer: {} },
  es: { none: 'Selecciona unas palabras en la página.',
    lines: (n, p) => `${n} ${n > 1 ? 'líneas' : 'línea'} en la página ${p}`,
    viewer: { viewer: 'Páginas del artículo', page: 'Página {n} de {count}',
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada' } },
});
const $ = (id) => document.getElementById(id);

// #region answer: the selection as a range of the Markdown, its source and its lines
const view = createViewer($('viewer'), {
  document: doc,
  markdown, // with it, each selection event carries the Markdown it covers
  zoom: 'fit-page', labels: L.viewer,
});
view.on('selectionchange', ({ range, text }) => {
  $('panel').classList.toggle('empty', !range);
  if (!range) return void ($('range').textContent = L.none);
  $('range').textContent = `{ start: ${range.start}, end: ${range.end} }`;
  $('text').textContent = text; // the Markdown, emphasis marks included
  // The range is a plain value: the core API places it too, one piece per line, in page px.
  const rects = rangeRects(doc, range);
  const pages = [...new Set(rects.map((r) => r.pageIndex + 1))].join(', ');
  $('lines').textContent = L.lines(rects.length, pages);
  // The paragraph around it: offsets count in the Markdown file, front matter included.
  const from = markdown.lastIndexOf('\n\n', range.start) + 2;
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
  const from = markdown.lastIndexOf('\n\n', start) + 2;
  const to = markdown.indexOf('\n\n', start);
  view.setSelection({ start: from, end: to < 0 ? markdown.length : to });
} });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
