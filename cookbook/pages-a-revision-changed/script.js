// ═══ Postext Cookbook · Nº 238 · The pages a revision changed ═════════════════════════
// https://postext.dev/en/cookbook/pages-a-revision-changed
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Literata, Work Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.6
// The draft and the revision of a handbook compared page by page, as `postext diff` does in CI:
// the pages that changed, moved, came or went, painted before | after | difference.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'pages-a-revision-changed';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Ink, a heather accent for kickers and folios, a soft tint band for openers, and warm greys.
const palette = {
  ink: '#1f1d1a', heather: '#7a3f5e', muted: '#6d6760', tint: '#f3edf0', rule: '#d8ccd2',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'heather (defaults)', value: { hex: palette.heather, model: 'hex' } },
];
const [LEAD, SANS, folio] = [13.5, 'Work Sans', { fontWeight: 600, color: col('heather') }];
const bandBox = (id, y, height, fill) => ({ kind: 'box', id, style: { backgroundColor: col(fill) },
  placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(0), y },
    size: { width: 'fill', height } } });

const opener = { enabled: true, minHeight: mm(44), slot: { elements: [
  bandBox('band', mm(0), mm(52), 'tint'), bandBox('bar', mm(0), mm(2), 'heather'),
  bandBox('seam', mm(52), pt(0.5), 'rule'),
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS, fontSize: pt(7.5),
    fontWeight: 600, letterSpacing: pt(1.4), textTransform: 'uppercase', color: col('heather'),
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: mm(0), y: mm(4) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Literata', fontSize: pt(24),
    lineHeight: 1.1, fontWeight: 600, color: col('ink'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(2.5) },
      size: { width: mm(92), height: 'auto' } } },
] } };
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: SANS, fontSize: pt(6.5), fontWeight: 500, letterSpacing: pt(1),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(10) } }, ...extra });

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(128), height: mm(198), dpi: 150,
    margins: { top: mm(18), bottom: mm(20), left: mm(18), right: mm(14), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Literata', fontSize: pt(9.5), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('ink'), fontWeight: 600, levels: [
    { level: 1, fontFamily: 'Literata', fontSize: pt(24), breakBefore: { parity: 'odd' },
      advancedDesign: opener },
    { level: 2, fontSize: pt(10.5), lineHeight: pt(LEAD), color: col('heather'),
      marginTop: pt(LEAD), marginBottom: pt(LEAD / 3) },
    { level: 3, fontSize: pt(9), marginTop: pt(LEAD / 2), marginBottom: pt(0) },
  ] },
  unorderedLists: { bulletChar: '–', color: col('heather'), marginTop: pt(0), marginBottom: pt(0) },
  paragraphStyles: [{ id: 'colophon', fontFamily: SANS, fontSize: pt(6.5), lineHeight: pt(9),
    fontWeight: 500, color: col('muted'), firstLineIndent: pt(0), marginTop: pt(LEAD * 2) }],
  header: { elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', 14, folio),
    head('verso-title', '{title}', 'even', 'top-left', 21),
    head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -21),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -14, folio),
  ] },
  footer: { elements: [] },
  htmlViewer: { overrides: {
    headings: { levels: [{ level: 1, breakBefore: { parity: 'any' } }] } } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The pull request's base and head: two sentences added on page 2, a heading promoted in ch. 2.
const DRAFT = [/* @content:earlier */ '', /* @content:chapter-2-earlier */ ''];
const REVISION = [/* @content */ '', /* @content:chapter-2 */ ''];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '600'], 'Work Sans': ['500', '600'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region book: one document per chapter, laid on after the pages before it, as the CLI lays a book
async function layOutBook(chapters) {
  const docs = [];
  let pages = 0; // an H1 opens on a recto, so a chapter may start with a blank verso
  for (const markdown of chapters) {
    const continuation = { pageIndexOffset: pages, pageNumbering: { startAt: pages + 1 } };
    const doc = await buildDocumentWithFonts({ markdown, continuation }, config, kitFonts(FONTS));
    docs.push(doc);
    pages += doc.pages.length;
  }
  return docs;
}
const [before, after] = [await layOutBook(DRAFT), await layOutBook(REVISION)];
// #endregion

// #region digests: two keys a page, from its blocks and lines, as layoutDigest.ts makes them
// `read` is what a reader reads there; `places` adds where every block and line stands, to a
// hundredth of a pixel. The CLI hashes both; plain strings compare the same way.
const r2 = (n) => Math.round(n * 100) / 100;
function pageKeys(docs) {
  const out = [];
  docs.forEach((doc, c) => {
    const [read, places] = [doc.pages.map(() => []), doc.pages.map(() => [])];
    for (const b of doc.blocks) {
      const box = [b.bbox.x, b.bbox.y, b.bbox.width, b.bbox.height].map(r2);
      places[b.pageIndex].push(`${b.type} ${b.columnIndex} ${box}`);
      for (const l of b.lines) {
        const hyphen = l.hyphenated ? 1 : 0;
        read[b.pageIndex].push(`${l.text}|${hyphen}`);
        places[b.pageIndex].push(` ${l.text}|${r2(l.bbox.x)},${r2(l.bbox.y)},${r2(l.bbox.width)}`
          + `|${r2(l.baseline)}|${hyphen}`);
      }
    }
    doc.pages.forEach((page, i) => out.push({ doc, page, chapter: c + 1,
      label: String(page.pageLabel || page.pageNumberValue || out.length + 1),
      read: read[i].join('\n'), places: places[i].join('\n') }));
  });
  return out;
}
// #endregion

// #region answer: match the pages that did not move, then name what lies between the matches
const key = (p) => `${p.chapter}|${p.places}`;
function matchPages(a, b) {
  let head = 0; // the pages before the first edit
  while (head < a.length && head < b.length && key(a[head]) === key(b[head])) head++;
  let tail = 0; // and after the last one, counted from the end
  while (tail < a.length - head && tail < b.length - head
    && key(a[a.length - 1 - tail]) === key(b[b.length - 1 - tail])) tail++;
  // The middle: the longest run of pages both builds share, in order (LCS).
  const [midA, midB] = [a.slice(head, a.length - tail), b.slice(head, b.length - tail)];
  const len = Array.from({ length: midA.length + 1 }, () => new Array(midB.length + 1).fill(0));
  for (let i = midA.length - 1; i >= 0; i--) {
    for (let j = midB.length - 1; j >= 0; j--) {
      len[i][j] = key(midA[i]) === key(midB[j]) ? len[i + 1][j + 1] + 1
        : Math.max(len[i + 1][j], len[i][j + 1]);
    }
  }
  const pairs = Array.from({ length: head }, (_, k) => [k, k]);
  for (let i = 0, j = 0; i < midA.length && j < midB.length;) {
    if (key(midA[i]) === key(midB[j])) pairs.push([head + i++, head + j++]);
    else if (len[i + 1][j] >= len[i][j + 1]) i++;
    else j++;
  }
  for (let k = tail; k > 0; k--) pairs.push([a.length - k, b.length - k]);
  return pairs;
}
// #endregion

// #region kinds: between two matches, pages pair up in order; the same words elsewhere `moved`
function diffPages(a, b) {
  const pairs = matchPages(a, b);
  const changes = [];
  let [i, j] = [0, 0];
  const gap = (iEnd, jEnd) => {
    for (; i < iEnd && j < jEnd; i++, j++) {
      const kind = a[i].read === b[j].read ? 'moved' : 'changed';
      changes.push({ kind, before: a[i], after: b[j] });
    }
    for (; i < iEnd; i++) changes.push({ kind: 'removed', before: a[i] });
    for (; j < jEnd; j++) changes.push({ kind: 'added', after: b[j] });
  };
  for (const [mi, mj] of pairs) { gap(mi, mj); i = mi + 1; j = mj + 1; }
  gap(a.length, b.length);
  return { pagesBefore: a.length, pagesAfter: b.length, unchanged: pairs.length, changes };
}
const diff = diffPages(pageKeys(before), pageKeys(after));
// #endregion

// #region panels: before | after | the after page faded, with every pixel that differs in red
const WIDTH = 232; // CSS px a panel
const [RED, density] = [[220, 38, 38], Math.min(window.devicePixelRatio || 1, 2)];
function paint(p) {
  const canvas = document.createElement('canvas');
  if (p) renderPageToCanvas(p.page, p.doc, canvas, { scale: (WIDTH * density) / p.page.width });
  return canvas;
}
function overlay(a, b) {
  const out = document.createElement('canvas');
  if (!a.width || !b.width) return out; // added or removed: nothing to compare with
  Object.assign(out, { width: b.width, height: b.height });
  const pa = a.getContext('2d').getImageData(0, 0, a.width, a.height).data;
  const d = b.getContext('2d').getImageData(0, 0, b.width, b.height);
  const px = d.data;
  for (let k = 0; k < px.length; k += 4) {
    let delta = 0;
    for (let c = 0; c < 3; c++) delta += Math.abs(pa[k + c] - px[k + c]);
    // Unchanged: the page, faded to a quarter. Changed: the overlay's red.
    for (let c = 0; c < 3; c++) px[k + c] = delta < 24 ? 255 - (255 - px[k + c]) / 4 : RED[c];
  }
  out.getContext('2d').putImageData(d, 0, 0);
  return out;
}
// #endregion

// #region summary: the comment a pull request gets: totals, chapters, a row per page
const SAY = t({ // [one, more] where Spanish agrees in number
  en: { changed: ['changed'], moved: ['moved'], added: ['added'], removed: ['removed'],
    unchanged: ['unchanged'], pages: 'pages', head: ['Chapter', 'Pages before', 'Pages after',
      'Changed', 'Page', 'Change'], b: 'Before', a: 'After', d: 'Difference', none: 'no page',
    gone: 'gone', fresh: 'new', title: 'Page changes', kicker: 'postext diff · draft → revision' },
  es: { changed: ['cambiada', 'cambiadas'], moved: ['movida', 'movidas'], added: ['añadida',
    'añadidas'], removed: ['quitada', 'quitadas'], unchanged: ['sin cambios'], pages: 'páginas',
  head: ['Capítulo', 'Páginas antes', 'Páginas después', 'Cambiadas', 'Página', 'Cambio'],
  b: 'Antes', a: 'Después', d: 'Diferencia', none: 'sin página', gone: 'quitada', fresh: 'nueva',
  title: 'Cambios de página', kicker: 'postext diff · borrador → revisión' },
});
const word = (kind, n = 1) => SAY[kind][n === 1 ? 0 : SAY[kind].length - 1];
const count = (kind) => (kind === 'unchanged' ? diff.unchanged
  : diff.changes.filter((c) => c.kind === kind).length);
const where = (c) => (c.kind === 'added' ? `${SAY.fresh} ${c.after.label}`
  : c.kind === 'removed' ? `${c.before.label} (${SAY.gone})`
    : c.before.label === c.after.label ? c.after.label : `${c.before.label} → ${c.after.label}`);
const el = (tag, text = '', className = '', ...kids) => {
  const n = Object.assign(document.createElement(tag), { textContent: text, className });
  return (n.append(...kids), n);
};
const table = (heads, rows) => {
  const tbl = el('table');
  tbl.createTHead().insertRow().append(...heads.map((h) => el('th', h)));
  const body = tbl.createTBody();
  for (const row of rows) body.insertRow().append(...row.map((v) => el('td', v)));
  return tbl;
};
const perChapter = [1, 2].map((n) => [n, ...[before, after].map((d) => d[n - 1].pages.length),
  diff.changes.filter((c) => (c.after ?? c.before).chapter === n).length].map(String));
const totals = ['changed', 'moved', 'added', 'removed', 'unchanged']
  .map((k) => `${count(k)} ${word(k, count(k))}`).join(', ');
const $ = (id) => document.getElementById(id);
[$('kicker').textContent, $('headline').textContent, $('totals').textContent] = [
  SAY.kicker, SAY.title, `${diff.pagesBefore} → ${diff.pagesAfter} ${SAY.pages}: ${totals}.`];
$('tables').replaceChildren(table(SAY.head.slice(0, 4), perChapter),
  table(SAY.head.slice(4), diff.changes.map((c) => [where(c), word(c.kind)])));
$('changes').replaceChildren(...diff.changes.map((c) => {
  const [b, a] = [paint(c.before), paint(c.after)];
  const panels = [[b, `${SAY.b} · ${c.before?.label ?? SAY.none}`],
    [a, `${SAY.a} · ${c.after?.label ?? SAY.none}`], [overlay(b, a), SAY.d]];
  return el('figure', '', c.kind, el('figcaption', `${where(c)} · ${word(c.kind)}`),
    ...panels.map(([canvas, label]) =>
      el('div', '', canvas.width ? 'panel' : 'panel empty', canvas, el('span', label))));
}));
// #endregion

// #region ci: the same check on every pull request, and the command it runs
$('workflow').textContent = `# .github/workflows/book.yml
on: pull_request
permissions: { contents: read, pull-requests: write }
jobs:
  pages:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: drnachio/postext@v1.139.6
        with:
          book: book/
          command: check
          previews: changed`;
$('command').textContent = `# the same comparison in any shell
postext diff base/ head/ \\
  --summary changes.md --images previews/`;
// #endregion

showPages(after, { title: t({ en: 'The First Season', es: 'La primera temporada' }) });

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
