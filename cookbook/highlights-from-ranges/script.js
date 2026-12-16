// ═══ Postext Cookbook · Nº 213 · Highlights from a list of ranges ═══════════════════
// https://postext.dev/en/cookbook/highlights-from-ranges
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A newsletter article on the London plane, as a fact-checker sees it in a review tool: the
// claims the desk has looked at are highlighted in three colours, one per verdict, and the
// list beside the page filters and reveals each record.
import { buildDocumentWithFonts } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'highlights-from-ranges';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1f231e', // text: a quiet botanical near-black
  accent: '#2f5d34', // leaf green: kicker, headings, rule and folios
  muted: '#5e665c', // running heads
  rule: '#cfd5cc', // hairline under running heads
  paper: '#f9f7f1', // warm uncoated newsletter stock
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [17, 14]; // mm from outer edge to running heads; pt of body leading

// #region page: a newsletter page with a sunk opener, running heads and drop folio
const opener = { enabled: true, minHeight: mm(34), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Source Sans 3',
    fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.4), textTransform: 'uppercase',
    color: col('accent'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(4) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Source Sans 3',
    fontSize: pt(22), lineHeight: 1.08, fontWeight: 700, color: col('accent'), align: 'left',
    overflow: 'wrap', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(2.5) }, size: { width: mm(109) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4) },
      size: { width: mm(18) } } },
] } };
const head = (id, content, parity, edge, x) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Source Sans 3', fontSize: pt(7), fontWeight: 600,
  letterSpacing: pt(1.1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(11) } } });
const header = { elements: [
  head('verso-title', '{title}', 'even', 'top-left', OUTER),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -OUTER),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(15.5) }, size: { width: 'fill' } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Source Sans 3',
    fontSize: pt(8), fontWeight: 600, color: col('accent'), align: 'center',
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-11) } } },
] };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }), colorPalette, layout: { layoutType: 'single' },
  page: { sizePreset: 'custom', width: mm(145), height: mm(215), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(20), bottom: mm(22), left: mm(19), right: mm(OUTER), mirror: true } },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(9.8), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Source Sans 3', color: col('accent'), fontWeight: 700,
    balancing: { enabled: false }, levels: [
      { level: 1, fontSize: pt(22), advancedDesign: opener },
      { level: 2, fontSize: pt(11.5), lineHeight: pt(LEAD), marginTop: pt(LEAD),
        marginBottom: pt(0) },
    ] },
  header, footer,
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i'], 'Source Sans 3': ['600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Street Trees · checked claims', es: 'Árboles de calle · datos revisados' }));

// #region records: the desk's records, as a content system keeps them
// A CMS stores the offsets; the pen finds them from quotes so that both editions run.
const VERDICTS = {
  checked: { color: '#d39b00', name: t({ en: 'Checked', es: 'Comprobado' }) },
  source: { color: '#2f7fd6', name: t({ en: 'Needs a source', es: 'Falta la fuente' }) },
  query: { color: '#d64c86', name: t({ en: 'Query the author', es: 'Preguntar al autor' }) },
};
const claims = t({
  en: [['source', 'reached England from Virginia'],
    ['query', 'perhaps in Spain, perhaps in an English garden'], ['checked', 'set out in 1789'],
    ['source', 'it became the commonest street tree'],
    ['checked', 'first recorded in London in 2008'],
    ['query', 'no single genus should exceed twenty per cent']],
  es: [['source', 'llegó a Inglaterra desde Virginia'],
    ['query', 'quizá en España, quizá en un jardín inglés'], ['checked', 'plantados en 1789'],
    ['source', 'llegó a ser el árbol de calle más común'],
    ['checked', 'detectada por primera vez en Londres en 2008'],
    ['query', 'ningún género debería superar el veinte por ciento']],
}).map(([verdict, quote], i) => {
  const start = markdown.indexOf(quote);
  return { id: `c${i + 1}`, verdict, range: { start, end: start + quote.length } };
});
// #endregion

// #region labels: each mark is a button for the keyboard, named "Highlight: set out in 1789"
const labels = t({ en: {}, es: { viewer: 'Páginas del boletín', page: 'Página {n} de {count}',
  kinds: { highlight: 'Resaltado' } } });
// #endregion

const $ = (id) => document.getElementById(id);
const UI = t({
  en: { heading: 'Claims', all: 'All', filter: 'Filter by verdict', page: (n) => `p. ${n}`,
    count: (n, total) => (n === total ? `${total} records` : `${n} of ${total}`) },
  es: { heading: 'Afirmaciones', all: 'Todas', filter: 'Filtrar por veredicto',
    page: (n) => `pág. ${n}`,
    count: (n, total) => (n === total ? `${total} registros` : `${n} de ${total}`) },
});

// #region answer: highlights coloured by verdict, filterable, and synced with the list
const view = createViewer($('viewer'), {
  document: doc, markdown, zoom: 'fit-page', gap: 32, labels,
});
let activeVerdict = 'all';
const buttons = new Map();

function apply(verdict = activeVerdict) {
  activeVerdict = verdict;
  const shown = verdict === 'all' ? claims : claims.filter((c) => c.verdict === verdict);
  // setAnnotations replaces the marks; the viewer repaints only the pages in view.
  view.setAnnotations(shown.map(({ id, verdict: v, range }) => ({
    id, kind: 'highlight', range, color: VERDICTS[v].color, // 35 % over the text
  })));
  $('summary').textContent = UI.count(shown.length, claims.length);
  for (const b of buttons.values()) b.hidden = verdict !== 'all' && b.dataset.verdict !== verdict;
  for (const btn of $('filters').children) {
    btn.setAttribute('aria-pressed', String(btn.dataset.filter === verdict));
  }
}

function select(id, behavior = 'smooth') {
  for (const [key, btn] of buttons) {
    btn.classList.toggle('active', key === id);
    btn.ariaCurrent = key === id ? 'true' : null;
  }
  if (id) view.revealAnnotation(id, { behavior, block: 'center' });
}
view.on('annotationclick', ({ id }) => {
  select(id);
  buttons.get(id)?.scrollIntoView({ block: 'nearest' });
});
// #endregion

$('heading').textContent = UI.heading;
$('filters').setAttribute('aria-label', UI.filter);
for (const [key, name, color] of [['all', UI.all, null],
  ...Object.entries(VERDICTS).map(([k, v]) => [k, v.name, v.color])]) {
  const pill = Object.assign(document.createElement('button'), { type: 'button' });
  pill.dataset.filter = key;
  if (color) {
    pill.style.setProperty('--tag', color);
    pill.innerHTML = '<span class="dot" aria-hidden="true"></span><span></span>';
    pill.lastChild.textContent = name;
  } else pill.textContent = name;
  pill.addEventListener('click', () => apply(key));
  $('filters').append(pill);
}
for (const { id, verdict, range } of claims) {
  const item = Object.assign(document.createElement('button'), { type: 'button' });
  item.dataset.verdict = verdict;
  item.style.setProperty('--tag', VERDICTS[verdict].color);
  item.innerHTML = '<span class="meta"><b></b><small></small></span><span class="quote"></span>';
  item.querySelector('b').textContent = VERDICTS[verdict].name;
  const page = view.rangeRects(range)[0]?.pageIndex;
  item.querySelector('small').textContent = page != null ? UI.page(page + 1) : '';
  item.querySelector('.quote').textContent = markdown.slice(range.start, range.end);
  item.addEventListener('click', () => select(id));
  buttons.set(id, item);
  $('claims').append(item);
}
apply('all');
kitShots({ page2: () => select('c5', 'auto') }); // Cookbook capture state: page-2 claim revealed

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
