// ═══ Postext Cookbook · Nº 219 · Search results drawn on the pages ═══════════════════
// https://postext.dev/en/cookbook/search-results-on-pages
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Libre Caslon Text, Libre Franklin (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A chapter of a history of timekeeping in postext-viewer, with a search box over it. The
// query is looked for in the Markdown, every match becomes a highlight on the pages, and the
// previous and next buttons box one match and scroll it into view with revealAnnotation.
import { buildDocumentWithFonts, rangeRects } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'search-results-on-pages';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#211d1a', // text: warm near-black
  accent: '#7a2e2a', // oxblood: kicker, title, subheads, rule and folios
  muted: '#6e665f', // running heads
  rule: '#d8cfc4', // hairline under running heads
  paper: '#faf6ee', // warm uncoated book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [OUTER, LEAD] = [15, 13.1]; // mm from outer edge to folios; pt of body leading

// #region heads: sunk chapter opener, running heads by parity and an opener drop folio
const opener = { enabled: true, minHeight: mm(26), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: 'Libre Franklin',
    fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('accent'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(2) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Libre Caslon Text',
    fontSize: pt(24), lineHeight: 1.1, fontWeight: 400, color: col('accent'), align: 'left',
    overflow: 'wrap', placement: { anchor: { to: '#kicker', edge: 'below' },
      offset: { y: mm(2.5) }, size: { width: mm(108) } } },
  { kind: 'rule', id: 'opener-rule', direction: 'horizontal', thickness: pt(1.25),
    color: col('accent'), placement: { anchor: { to: '#title', edge: 'below' },
      offset: { y: mm(3.5) }, size: { width: mm(16) } } },
] } };
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Libre Franklin', fontSize: pt(7.5), fontWeight: 500,
  letterSpacing: pt(1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(10.5) } }, ...extra });
const folio = { fontWeight: 600, color: col('accent') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
  head('verso-title', '{title}', 'even', 'top-left', OUTER + 7.5),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 7.5)),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(15) }, size: { width: 'fill' } } },
] };
const footer = { elements: [
  { kind: 'text', id: 'opener-folio', content: '{pageNumber}', pages: 'opener',
    fontFamily: 'Libre Franklin', fontSize: pt(7.8), fontWeight: 600, color: col('accent'),
    align: 'center',
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-10.5) } } },
] };
// #endregion

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(140), height: mm(210), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(19), bottom: mm(20), left: mm(17), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Libre Caslon Text', fontSize: pt(9.3), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Libre Franklin', color: col('accent'), fontWeight: 600, levels: [
    { level: 1, fontFamily: 'Libre Caslon Text', fontSize: pt(24), advancedDesign: opener },
    { level: 2, fontSize: pt(9.5), lineHeight: pt(LEAD), letterSpacing: pt(0.25),
      marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Libre Caslon Text': ['400'],
  'Libre Franklin': ['500', '600'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Search the chapter', es: 'Busca en el capítulo' }));
const view = createViewer(document.getElementById('viewer'), { document: doc, markdown,
  zoom: 'fit-width', maxZoom: 1, gap: 20,
  labels: t({ en: { kinds: { highlight: 'Match', box: 'Current match' } },
    es: { viewer: 'Páginas del libro', page: 'Página {n} de {count}',
      kinds: { highlight: 'Resultado', box: 'Resultado actual' } } }) });
const $ = (id) => document.getElementById(id);

// #region answer: every match of the query as a mark, one of them boxed and in view
let matches = [];
let current = 0;
function search(query) {
  const escaped = query.trim().replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  // A regular expression over the Markdown itself, so each match index is already an offset.
  const found = escaped ? [...markdown.matchAll(new RegExp(escaped, 'giu'))] : [];
  // A match the pages do not paint (the front matter, a link's address) has no pieces.
  matches = found.map((m) => ({ start: m.index, end: m.index + m[0].length }))
    .filter((range) => rangeRects(doc, range).length > 0);
  show(0);
}
function show(index, behavior = 'auto') {
  current = matches.length ? (index + matches.length) % matches.length : 0;
  view.setAnnotations([
    ...matches.map((range, i) => ({ id: `m${i}`, kind: 'highlight', range })),
    ...matches.slice(current, current + 1).map((range) =>
      ({ id: 'current', kind: 'box', range, color: '#c0362c' })),
  ]);
  if (matches.length) view.revealAnnotation('current', { behavior });
  $('prev').disabled = $('next').disabled = matches.length === 0;
  $('count').textContent = matches.length
    ? t({ en: `${current + 1} of ${matches.length}`, es: `${current + 1} de ${matches.length}` })
    : t({ en: 'No matches', es: 'Sin resultados' });
}
$('prev').addEventListener('click', () => show(current - 1, 'smooth'));
$('next').addEventListener('click', () => show(current + 1, 'smooth'));
// #endregion

// #region keys: type to search, Enter for the next match, Shift + Enter for the previous one
$('query').addEventListener('input', (e) => search(e.target.value));
$('query').addEventListener('keydown', (e) => {
  if (e.key !== 'Enter') return;
  e.preventDefault();
  show(current + (e.shiftKey ? -1 : 1), 'smooth');
});
// A press on a highlight makes it the current match.
view.on('annotationclick', ({ id }) => {
  if (id.startsWith('m')) show(Number(id.slice(1)), 'smooth');
});
// #endregion

// The labels in the edition's language, and the query the card shows.
const labels = t({ en: ['Search', 'Previous match', 'Next match'],
  es: ['Buscar', 'Resultado anterior', 'Resultado siguiente'] });
['query', 'prev', 'next'].forEach((id, i) => $(id).setAttribute('aria-label', labels[i]));
$('query').placeholder = labels[0];
$('hint').textContent = t({ en: 'Enter · Shift + Enter', es: 'Intro · Mayús + Intro' });
$('query').value = t({ en: 'pendulum', es: 'péndulo' });
search($('query').value);
show(2); // the third match, half way down the first page

// The states the Cookbook photographs: another search.
kitShots({ other: () => { $('query').value = 'Huygens'; search('Huygens'); show(1); } });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
