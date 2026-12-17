// ═══ Postext Cookbook · Nº 244 · JATS and PDF galleys for an OJS issue ═════════════════
// https://postext.dev/en/cookbook/ojs-galley-from-postext
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Spectral, Public Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.9
// Three research notes of one journal issue, each written once in Markdown and laid out on
// its own page: each becomes a JATS galley and a PDF galley for Open Journal Systems, and
// the three DOIs go to Crossref in one deposit file.
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
import { jatsDocument, jatsChecks, crossrefDeposit } from 'https://esm.sh/postext/jats';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'ojs-galley-from-postext';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#22201e', brick: '#8c3b2e', slate: '#56606a', rule: '#cfc6bd',
  tint: '#f4eee8', paper: '#ffffff' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.brick })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['Spectral', 'Public Sans'];
const [TRIM_W, TRIM_H, TOP, BOTTOM, M] = [168, 238, 19, 20, 21];
const LEAD = 12.7; // pt: 9.5 pt Spectral on one column of 126 mm

// #region opener: each note opens on its page with the journal's block, from its metadata
const text = (id, content, family, size, extra) => ({ kind: 'text', id, content,
  fontFamily: family, fontSize: pt(size), color: col('ink'), align: 'left', overflow: 'wrap',
  ...extra });
const below = (to, y) => ({ anchor: { to, edge: 'below' }, offset: { x: mm(0), y: mm(y) },
  size: { width: 'fill', height: 'auto' } });
const small = (id, content, to, y) => text(id, content, SANS, 7.1, { color: col('slate'),
  lineHeight: 1.38, ...(to && { placement: below(to, y) }) });
const box = (id, y, h, style) => ({ kind: 'box', id, reserve: false, style, placement:
  { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(0), y: mm(y) },
    size: { width: 'fill', height: mm(h) } } });
const band = (id, content, size, edge, x, y, w, extra) => text(id, content, SANS, size, {
  fontWeight: 600, letterSpacing: pt(0.8), textTransform: 'uppercase', color: col('paper'),
  overflow: 'clip', reserve: false, placement: { anchor: { to: 'page', edge },
    offset: { x: mm(x), y: mm(y) }, size: { width: mm(w) } }, ...extra });
const LABEL = t({
  en: ['Received', 'Accepted', 'Published', 'Abstract', 'Keywords'],
  es: ['Recibido', 'Aceptado', 'Publicado', 'Resumen', 'Palabras clave'],
});
const opener = { enabled: true, minHeight: mm(40), slot: { elements: [
  box('band', 0, 10.5, { backgroundColor: col('brick') }),
  box('panel', 10.5, 45.5, { backgroundColor: col('tint'),
    borderSides: { bottom: { width: pt(0.6), color: col('rule') } } }),
  band('journal', '{journal}', 7.1, 'top-left', M, 3.6, 80),
  band('citation', '{citation}', 6.6, 'top-right', -M, 3.8, 52, { align: 'right',
    letterSpacing: pt(0.4), textTransform: 'none' }),
  text('title', '{titleText}', SERIF, 16.5, { fontWeight: 600, lineHeight: 1.14,
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: mm(0), y: mm(-4.5) },
      size: { width: 'fill', height: 'auto' } } }),
  text('authors', '{authors}', SANS, 9, { fontWeight: 500, placement: below('#title', 2.8) }),
  small('affiliations', '{affiliations} · * {correspondence}', '#authors', 1.1),
  // The three dates on one line, each as wide as its text
  ...['received', 'accepted', 'published'].map((date, i) => ({ ...small(`d-${date}`,
    `${LABEL[i]} {${date}}`), placement: { anchor: i ? { to: `#d-${i > 1 ? 'accepted'
      : 'received'}`, edge: 'right-of' } : { to: '#affiliations', edge: 'below' },
    offset: { x: mm(i ? 4 : 0), y: mm(i ? 0 : 1.3) }, size: { width: 'auto', height: 'auto' } } })),
  small('keywords', `${LABEL[4]}: {keywords}`, '#d-received', 1.2),
] } };
const foot = (id, content, edge, x, extra) => text(id, content, SANS, 6.8, {
  color: col('slate'), overflow: 'clip', align: edge.endsWith('right') ? 'right' : 'left',
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(-10.5) },
    size: { width: mm(TRIM_W - 2 * M - 12), height: 'auto' } }, ...extra });
const footer = { elements: [
  { kind: 'rule', id: 'f-rule', color: col('rule'), thickness: pt(0.5),
    placement: { anchor: { to: 'page', edge: 'bottom-left' }, offset: { x: mm(M), y: mm(-14.5) },
      size: { width: mm(TRIM_W - 2 * M), height: 'auto' } } },
  foot('licence', '{doiUrl}', 'bottom-left', M),
  foot('folio', '{pageNumber}', 'bottom-right', -M, { fontWeight: 700, color: col('brick') }),
] };
// #endregion

const calloutStyles = [{ id: 'abstract', title: LABEL[3], background: col('tint'),
  stripe: { enabled: true, side: 'left', width: pt(2.2), color: col('brick') },
  padding: { top: mm(2.2), right: mm(3.6), bottom: mm(2.6), left: mm(4.2) },
  titleStyle: { fontFamily: SANS, fontSize: pt(7), fontWeight: 700, color: col('brick'),
    textTransform: 'uppercase', letterSpacing: pt(1), gap: mm(0.9) },
  marginTop: pt(0), marginBottom: pt(LEAD * 0.6),
  body: { fontFamily: SANS, fontSize: pt(8.1), lineHeight: pt(11.5), color: col('slate'),
    textAlign: 'left' } }];

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette, header: { elements: [] }, footer, calloutStyles,
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(M), right: mm(M), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(LEAD), color: col('ink'),
    boldFontWeight: 600, boldColor: col('ink'), italicColor: col('ink'),
    referenceColor: col('ink'), textAlign: 'justify', firstLineIndent: mm(4.5),
    indentAfterHeading: false, hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { levels: [{ level: 1, fontFamily: SERIF, color: col('ink'),
    breakBefore: { parity: 'any' }, advancedDesign: opener }] },
  paragraphStyles: [{ id: 'back', fontFamily: SANS, fontSize: pt(7.3), lineHeight: pt(10.4),
    color: col('slate'), boldFontWeight: 600, boldColor: col('ink'), italicColor: col('slate'),
    textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD * 0.55) }],
  htmlViewer: { overrides: { header: { elements: [] }, footer: { elements: [] } } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The issue's three notes, one Markdown file each, with its own `article` front matter
const notes = [/* @content */ '', /* @content:kilns */ '', /* @content:tower */ ''];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Spectral: ['400', '400i', '600'],
  'Public Sans': ['400', '400i', '500', '600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region answer: each note becomes two galleys, the JATS XML and the PDF of its pages
// The layout numbers each note from the fpage of its front matter; jatsDocument reads the
// same front matter, whose journal id, volume and issue name the galley files as OJS lists them.
const jats = { tagSet: 'publishing', version: '1.4', references: 'both' };
const galleys = [];
for (const markdown of notes) {
  const result = await jatsDocument({ chapters: [{ id: 'note', markdown }], config, jats });
  const { fpage, volume, issue, journal } = result.article;
  const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
  const pdf = await renderToPdf(doc, { fontProvider: fontsourceProvider });
  const name = `${journal.ids['publisher-id']}-${volume}-${issue}-${fpage.padStart(3, '0')}`;
  galleys.push({ doc, result, pdf, name, checks: jatsChecks(result.xml) });
}
showPages(galleys.map((g) => g.doc), { title: t({ en: 'An OJS issue in galleys',
  es: 'Un número de OJS en galeradas' }) });
// #endregion

// #region deposit: one Crossref file for the issue's three DOIs
// crossrefDeposit takes the issue's articles as a list: one journal_issue, a journal_article each
const DEPOSIT = { depositor: { name: t({ en: 'Ribera Heritage Press', es: 'Ediciones Ribera' }),
  email: 'doi@example.org' }, registrant: t({ en: 'Ribera Heritage Press',
  es: 'Ediciones Ribera' }), batchId: 'sihn-7-2', timestamp: '20260630090000' };
const issueDeposit = crossrefDeposit(galleys.map(({ result, name }) => ({ article: result.article,
  // The landing page each DOI resolves to: in OJS, the article's page (…/article/view/41)
  resourceUrl: `https://postext.dev/${LANG}/cookbook/${RECIPE}#${name}`,
  references: result.references, abstract: result.abstract })), DEPOSIT);
// #endregion

// #region desk: the galley files with their sizes, a link for each, and the deposit
const SAY = t({
  en: { heading: 'OJS · galleys', checks: 'JATS checks', ok: 'pass', get: 'Download' },
  es: { heading: 'OJS · galeradas', checks: 'comprobaciones JATS', ok: 'superadas',
    get: 'Descargar' },
});
const $ = (id) => document.getElementById(id);
$('heading').textContent = SAY.heading;
const kb = (bytes) => `${(bytes / 1024).toFixed(1)} KB`;
const file = (label, filename, bytes, type) => {
  const row = document.createElement('tr');
  const link = Object.assign(document.createElement('a'), { textContent: SAY.get,
    download: filename, href: URL.createObjectURL(new Blob([bytes], { type })) });
  for (const cell of [label, filename, kb(bytes.length)]) {
    row.append(Object.assign(document.createElement('td'), { textContent: cell }));
  }
  row.append(document.createElement('td'));
  row.lastChild.append(link);
  return row;
};
const utf8 = (s) => new TextEncoder().encode(s);
for (const { result, pdf, name, checks } of galleys) {
  const head = Object.assign(document.createElement('tr'), { className: 'article' });
  head.append(Object.assign(document.createElement('th'), { colSpan: 4, textContent:
    `${result.article.fpage} · ${result.article.title} · ${SAY.checks}: `
    + (checks.length ? checks.map((c) => c.code).join(', ') : SAY.ok) }));
  $('galleys').append(head, file('XML (JATS)', `${name}.xml`, utf8(result.xml),
    'application/xml'), file('PDF', `${name}.pdf`, pdf, 'application/pdf'));
}
$('deposit').append(file('Crossref', 'crossref-sihn-7-2.xml', utf8(issueDeposit),
  'application/xml'));
let depth = 0; // the deposit is written on one line: one element per line, indented
$('xml').textContent = issueDeposit.replace(/></g, '>\n<').split('\n').map((line) => {
  if (line.startsWith('</')) depth--;
  const out = '  '.repeat(Math.max(depth, 0)) + line;
  if (!/^<[?/]|<\/|\/>$/.test(line)) depth++;
  return out;
}).join('\n');
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
