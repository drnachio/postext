// ═══ Postext Cookbook · Nº 216 · Click on the page to find the source ═════════════════
// https://postext.dev/en/cookbook/click-to-markdown-source
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, IBM Plex Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A chapter of a workshop manual in postext-viewer, with its Markdown beside it. A click on a
// page asks the layout which character and which block lie under the point, and the source
// panel scrolls to that line with the block marked and a caret at the character, the way a
// CMS jumps from a proof to the text an author has to change.
import { buildDocumentWithFonts, sourceAt, caretAt, rangeRects }
  from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'click-to-markdown-source';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1d2125', // text
  accent: '#1f6f78', // workshop teal: chapter title, opener rule, folios
  muted: '#636c75', // running heads
  rule: '#cfd9dc', // quiet running-head hairline
  paper: '#f9f7f2', // warm uncoated workshop paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const LEAD = 13.5; // pt of body leading

// #region book: a manual's page with a ruled chapter opener and running heads by parity
const opener = { enabled: true, minHeight: mm(22), slot: { elements: [
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'IBM Plex Sans',
    fontSize: pt(22), lineHeight: 1.12, fontWeight: 600, color: col('accent'), align: 'left',
    overflow: 'wrap',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(4) },
      size: { width: mm(114) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(3.5) },
      size: { width: mm(18) } } },
] } };
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'IBM Plex Sans', fontSize: pt(7), fontWeight: 500,
  letterSpacing: pt(0.6), color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(10) } }, ...extra });
const folio = { fontWeight: 600, color: col('accent') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', 16, folio),
  head('verso-title', '{title}', 'even', 'top-left', 24),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -24),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -16, folio),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal',
    thickness: pt(0.5), color: col('rule'),
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(14.5) },
      size: { width: 'fill' } } },
] };
// #endregion

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(148), height: mm(210), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(20), bottom: mm(20), left: mm(18), right: mm(16), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(9.5), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'IBM Plex Sans', color: col('ink'), fontWeight: 600,
    balancing: { enabled: false }, levels: [
    { level: 1, fontSize: pt(22), marginTop: pt(0), marginBottom: mm(4),
      advancedDesign: opener },
    { level: 2, fontSize: pt(9.5), lineHeight: pt(LEAD), marginTop: pt(LEAD),
      marginBottom: pt(0) },
  ] },
  header,
  footer: { elements: [] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400'],
  'IBM Plex Sans': ['500', '600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Click a page to see its source',
  es: 'Haz clic en una página para ver su original' }));

const view = createViewer(document.getElementById('viewer'), { document: doc, markdown,
  zoom: 'fit-width', maxZoom: 1.3, gap: 20, labels: t({ en: {},
    es: { viewer: 'Páginas del libro', page: 'Página {n} de {count}',
      selection: '{count} caracteres seleccionados', selectionCleared: 'Selección borrada' } }) });
const $ = (id) => document.getElementById(id);

// #region answer: a point on a page, back to a line of the Markdown
const span = ({ level, source: s }) => `${level} ${s.kind === 'config' ? s.path
  : s.start === undefined ? s.resourceId : `[${s.start}, ${s.end})`}`;
function pick(pageIndex, x, y) {
  // What is painted there, innermost first: a glyph, its line, its paragraph, a box round
  // it; a running head answers with the config entry that set it.
  const chain = sourceAt(doc, pageIndex, x, y);
  $('chain').textContent = chain.map(span).join(' › ');
  const block = chain.find((e) => e.level === 'block' && e.source.kind === 'markdown')?.source;
  const hit = caretAt(doc, pageIndex, x, y); // the character boundary nearest the point
  if (!block || !hit) {
    $('where').textContent = chain.length
      ? t({ en: 'From config — not in the Markdown',
          es: 'De la configuración — no está en el Markdown' })
      : t({ en: 'Page margin — click on text', es: 'Margen de página — haz clic en el texto' });
    showSource(null, -1, 0);
    return view.setAnnotations([]);
  }
  // Offsets count UTF-16 units of the whole file, front matter included, so the line and
  // column come from the Markdown itself.
  const before = markdown.slice(0, hit.offset).split('\n');
  const [line, column] = [before.length, before.at(-1).length + 1];
  $('where').textContent = t({ en: `Line ${line}, column ${column} · offset ${hit.offset}`,
    es: `Línea ${line}, columna ${column} · posición ${hit.offset}` });
  showSource(block, hit.offset, line);
  // The same ranges, drawn back on the page.
  view.setAnnotations([
    { id: 'block', kind: 'highlight', range: block, color: '#2a9aa6' },
    { id: 'caret', kind: 'insert', range: { start: hit.offset, end: hit.offset } },
  ]);
}
view.on('click', ({ pageIndex, x, y }) => pick(pageIndex, x, y));
// #endregion

// #region source: the Markdown, one numbered line per row, the block marked
function showSource(block, offset, line) {
  const rows = [];
  let at = 0;
  for (const [i, text] of markdown.split('\n').entries()) {
    const row = document.createElement('div');
    row.className = i + 1 === line ? 'row active' : 'row';
    row.dataset.n = String(i + 1);
    const body = row.appendChild(document.createElement('span')); // one grid cell
    // Cut the line where the block starts and ends and where the caret is.
    const cuts = [at, at + text.length];
    const points = block ? [block.start, block.end, offset] : [];
    for (const c of points) if (c > at && c < cuts[1]) cuts.push(c);
    cuts.sort((a, b) => a - b);
    for (let k = 0; k < cuts.length - 1; k++) {
      const [from, to] = [cuts[k], cuts[k + 1]];
      if (from === offset) body.append(Object.assign(document.createElement('span'),
        { className: 'caret' }));
      const inBlock = block && from >= block.start && to <= block.end;
      body.append(inBlock ? Object.assign(document.createElement('mark'),
        { textContent: markdown.slice(from, to) }) : markdown.slice(from, to));
    }
    if (offset === cuts.at(-1) && offset > at) body.append(Object.assign(
      document.createElement('span'), { className: 'caret' })); // a caret at the line's end
    rows.push(row);
    at += text.length + 1;
  }
  $('lines').replaceChildren(...rows);
  const target = rows[line - 1];
  if (target) $('lines').scrollTop = target.offsetTop - $('lines').clientHeight / 3;
}
// #endregion

// For the card: a click in the middle of a phrase of the third section, as a reader would make.
const phrase = t({ en: 'a large correction', es: 'una corrección grande' });
const start = markdown.indexOf(phrase);
const [piece] = rangeRects(doc, { start, end: start + phrase.length });
pick(piece.pageIndex, piece.rect.x + piece.rect.width / 2, piece.rect.y + piece.rect.height / 2);
view.revealRange({ start, end: start });
$('title').textContent = t({ en: 'Markdown source', es: 'Original en Markdown' });

// The states the Cookbook photographs: a click further on in the chapter, on line 26.
kitShots({ later: () => {
  const later = t({ en: 'the twist springs back', es: 'la torsión se suelta' });
  const at = markdown.indexOf(later);
  const [hit] = rangeRects(doc, { start: at, end: at + later.length });
  pick(hit.pageIndex, hit.rect.x + hit.rect.width / 2, hit.rect.y + hit.rect.height / 2);
  view.revealRange({ start: at, end: at + later.length });
} });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
