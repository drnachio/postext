// ═══ Postext Cookbook · Nº 220 · Marks as SVG over page images ═════════════════════════
// https://postext.dev/en/cookbook/marks-as-svg-over-pages
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Newsreader, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A proof report with no viewer: each page of a local history bulletin as a plain image, the
// editor's marks laid over it as SVG, and the list of marks under the pages. A content system
// could send the same HTML in an e-mail or print it to a PDF of comments.
import { buildDocumentWithFonts, renderPage } from 'https://esm.sh/postext';
import { layoutAnnotations, annotationsSvg } from 'https://esm.sh/postext/annotate';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'marks-as-svg-over-pages';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1d1f22', // text
  accent: '#2d5e57', // a tram-livery green: kicker, rule, folios
  muted: '#61666a', // running heads
  paper: '#faf7f1', // warm uncoated paper for the bulletin proof
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const LEAD = 16; // pt of body leading: generous enough for interlinear proof marks

// #region bulletin: a society bulletin's page, a short opener and a running head
const opener = { enabled: true, minHeight: mm(30), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{title}', fontFamily: 'Archivo', fontSize: pt(7.5),
    fontWeight: 600, letterSpacing: pt(1.4), textTransform: 'uppercase', color: col('accent'),
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(2) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Newsreader', fontSize: pt(22),
    lineHeight: 1.1, fontWeight: 600, color: col('ink'), align: 'left', overflow: 'wrap',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(2) },
      size: { width: mm(86) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(3) },
      size: { width: mm(12) } } },
] } };
const head = { kind: 'text', pages: 'body', fontFamily: 'Archivo', fontSize: pt(7.5),
  fontWeight: 500, letterSpacing: pt(1), textTransform: 'uppercase', color: col('muted') };
const header = { elements: [
  { ...head, id: 'title', content: '{title}', placement: { anchor: { to: 'page', edge: 'top-left' },
    offset: { x: mm(16), y: mm(9.5) } } },
  { ...head, id: 'folio', content: '{pageNumber}', fontWeight: 600, color: col('accent'),
    placement: { anchor: { to: 'page', edge: 'top-right' }, offset: { x: mm(-16), y: mm(9.5) } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'opener-folio', pages: 'opener', content: '{pageNumber}',
    fontFamily: 'Archivo', fontSize: pt(7.5), fontWeight: 600, color: col('accent'),
    align: 'center', placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-9) } } },
] };
// #endregion

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(125), height: mm(190), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(17), bottom: mm(17), left: mm(16), right: mm(16) } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Newsreader', fontSize: pt(9.5), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(3.5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Archivo', color: col('ink'), fontWeight: 600, levels: [
    { level: 1, fontFamily: 'Newsreader', fontSize: pt(22), advancedDesign: opener },
    { level: 2, fontSize: pt(8.5), lineHeight: pt(LEAD), letterSpacing: pt(0.3),
      marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  header,
  footer,
  paragraphStyles: [{ id: 'colophon', fontFamily: 'Newsreader', fontSize: pt(7.8),
    lineHeight: pt(11), italic: true, color: col('muted'), textAlign: 'left',
    firstLineIndent: mm(0), marginTop: pt(LEAD * 0.75) }],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Newsreader: ['400', '400i', '600'],
  Archivo: ['500', '600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Proof report · marks as SVG', es: 'Informe de pruebas · marcas en SVG' }));

// #region marks: the editor's marks, as the content system stores them
// Ranges are offsets into the Markdown; `at` finds a phrase that occurs once in the text.
const at = (words) => {
  const start = markdown.indexOf(words);
  return { start, end: start + words.length };
};
const point = (words) => ({ start: at(words).end, end: at(words).end });
const marks = t({
  en: [
    { id: 'm1', kind: 'replace', range: at('two and a half'), text: 'three' },
    { id: 'm2', kind: 'strike', range: at('early') },
    { id: 'm3', kind: 'highlight', range: at('Edith Pearce'),
      comment: 'Check spelling (Pierce?)' },
    { id: 'm4', kind: 'note', range: at('number 9'), label: '1',
      comment: 'The council minutes say car 12.' },
    { id: 'm5', kind: 'insert', range: point('Bridge Street'), text: 'and Mill Lane' },
  ],
  es: [
    { id: 'm1', kind: 'replace', range: at('cuatro'), text: 'cinco' },
    { id: 'm2', kind: 'strike', range: at('primeros') },
    { id: 'm3', kind: 'highlight', range: at('Edith Pearce'), comment: '¿Se escribe Pierce?' },
    { id: 'm4', kind: 'note', range: at('número 9'), label: '1',
      comment: 'Las actas del ayuntamiento dicen coche 12.' },
    { id: 'm5', kind: 'insert', range: point('calle del Puente'), text: 'y del Molino' },
  ],
});
// #endregion

// #region answer: each page as an image, its marks as an SVG of the same size over it
const shapes = layoutAnnotations(doc, marks, { fontFamily: 'Archivo', paper: palette.paper });
const sheets = doc.pages.map((page, pageIndex) => {
  const figure = document.createElement('figure');
  const image = new Image(); // a PNG, as a page cache or `postext images` would keep it
  image.src = renderPage(page, doc, { scale: 2 }).toDataURL('image/png');
  image.alt = t({ en: `Page ${pageIndex + 1}`, es: `Página ${pageIndex + 1}` });
  // The SVG has the page's size in page px and a viewBox: it scales with the image.
  figure.innerHTML = annotationsSvg(shapes, page, { pageIndex });
  figure.prepend(image);
  return figure;
});
document.getElementById('sheets').replaceChildren(...sheets);
// #endregion

// The host's own list of the marks, keyed by the same ids as the SVG's <g> elements.
const kinds = t({
  en: { replace: 'Replace', highlight: 'Check', strike: 'Delete', note: 'Note', insert: 'Insert' },
  es: { replace: 'Sustituir', highlight: 'Revisar', strike: 'Suprimir', note: 'Nota',
    insert: 'Insertar' },
});
const quote = t({ en: (s) => `“${s}”`, es: (s) => `«${s}»` });
const items = marks.map((m) => {
  const li = document.createElement('li');
  const page = shapes.find((s) => s.id === m.id).pageIndex + 1;
  const quoted = markdown.slice(m.range.start, m.range.end).trim();
  const said = m.text ? ` → ${quote(m.text)}` : m.comment ? `: ${m.comment}` : '';
  li.innerHTML = '<b></b> <span></span>';
  li.firstChild.textContent = `${kinds[m.kind]} · p. ${page}`;
  li.lastChild.textContent = `${quoted ? quote(quoted) : ''}${said}`;
  li.dataset.kind = m.kind;
  li.dataset.annotation = m.id;
  return li;
});
const report = document.getElementById('report');
const listEl = document.getElementById('list');
listEl.replaceChildren(...items);
// Hovering or pressing a mark or its list entry highlights both via `data-annotation`.
const activate = (id) => {
  report.toggleAttribute('data-active', Boolean(id));
  for (const el of report.querySelectorAll('[data-annotation]')) {
    el.classList.toggle('active', el.dataset.annotation === id);
  }
};
for (const root of [document.getElementById('sheets'), listEl]) {
  root.addEventListener('pointerover', (e) => {
    const id = e.target.closest('[data-annotation]')?.dataset.annotation;
    if (id) activate(id);
  });
  root.addEventListener('pointerleave', () => activate(null));
}
document.getElementById('heading').textContent = t({
  en: `Proofs: ${doc.pages.length} pages, ${marks.length} marks`,
  es: `Pruebas: ${doc.pages.length} páginas, ${marks.length} marcas`,
});
document.getElementById('meta').textContent = markdown.match(/^# (.*)$/m)[1];

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
