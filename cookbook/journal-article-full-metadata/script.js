// ═══ Postext Cookbook · Nº 239 · A journal article drawn from its metadata ═══════════
// https://postext.dev/en/cookbook/journal-article-full-metadata
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Crimson Pro, Libre Franklin (SIL OFL 1.1) · Needs postext ≥ 1.139.6
// A field study in an invented journal: the title block, the running heads and the footer
// print the `article` front matter, and the same Markdown is written out as JATS XML.
import {
  buildDocumentWithFonts, renderPageToCanvas, registerCitationEngine, defaultResourceTypes,
  initMathEngine, parseTSV,
} from 'https://esm.sh/postext';
import { createCiteprocEngine, STYLES, LOCALES } from 'https://esm.sh/postext-citeproc';
import { jatsDocument, jatsChecks } from 'https://esm.sh/postext/jats';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'journal-article-full-metadata';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: ink, a heather accent for the journal's marks, a pale tint and rule
const palette = { ink: '#1e1b22', heather: '#6b3f6e', muted: '#59525e', rule: '#c9c0cb',
  tint: '#f3eef4', paper: '#ffffff' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.heather })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
// #endregion
const [SERIF, SANS] = ['Crimson Pro', 'Libre Franklin'];
const [TRIM_W, TRIM_H, TOP, BOTTOM, INNER, OUTER] = [170, 240, 19, 20, 20, 28];
const LEAD = 13.4; // pt: 10 pt type on a single column of 122 mm

// #region answer: the title block prints the article's metadata through placeholders
// Names, affiliations, dates, DOI and licence live in the `article` front matter; the design
// only says where each goes. {authors} adds raised affiliation numbers and the asterisk,
// {affiliations} numbers the lines in citation order, and dates print in the document language.
const text = (id, content, family, size, extra) => ({ kind: 'text', id, content,
  fontFamily: family, fontSize: pt(size), color: col('ink'), align: 'left', overflow: 'wrap',
  ...extra });
const below = (to, y) => ({ anchor: { to, edge: 'below' }, offset: { x: mm(0), y: mm(y) },
  size: { width: 'fill', height: 'auto' } });
const small = (id, content, to, y, at) => text(id, content, SANS, 7.1, { color: col('muted'),
  lineHeight: 1.38, placement: at ?? below(to, y) });
const LABEL = t({ en: ['Received', 'Accepted', 'Published', 'Abstract'],
  es: ['Recibido', 'Aceptado', 'Publicado', 'Resumen'] }); // the design's labels, like "Chapter"
const box = (id, y, h, style) => ({ kind: 'box', id, reserve: false, style,
  placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(0), y: mm(y) },
    size: { width: 'fill', height: mm(h) } } });
const titleBlock = { enabled: true, minHeight: mm(65), slot: { elements: [
  box('band', 0, 11.5, { backgroundColor: col('heather') }),
  box('panel', 11.5, 61.5, { backgroundColor: col('tint'),
    borderSides: { bottom: { width: pt(0.5), color: col('rule') } } }),
  text('journal', '{journal}', SANS, 7.6, { fontWeight: 600, letterSpacing: pt(1.3),
    textTransform: 'uppercase', color: col('paper'), overflow: 'clip', reserve: false,
    placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { x: mm(0), y: mm(-14.8) }, size: { width: 'fill' } } }),
  small('citation', '{citation} · {doiUrl}', '', 0, { anchor: { to: 'container', edge: 'top-left' },
    offset: { x: mm(0), y: mm(-3.8) }, size: { width: 'fill', height: 'auto' } }),
  text('title', '{titleText}', SERIF, 21, { fontWeight: 600, lineHeight: 1.1,
    placement: below('#citation', 3.2) }),
  text('authors', '{authors}', SANS, 9.4, { fontWeight: 500, placement: below('#title', 2.8) }),
  small('affiliations', '{affiliations}', '#authors', 1.2),
  small('correspondence', '* {correspondence}', '#affiliations', 0.4),
  ...['received', 'accepted', 'published'].map((date, i) => small(`d-${date}`,
    `${LABEL[i]} {${date}}`, '', 0, { anchor: i ? { to: `#d-${i > 1 ? 'accepted' : 'received'}`,
      edge: 'right-of' } : { to: '#correspondence', edge: 'below' },
    offset: { x: mm(i ? 3.5 : 0), y: mm(i ? 0 : 1.8) }, size: { width: 'auto', height: 'auto' } })),
  text('abstract', LABEL[3], SANS, 7.6, { fontWeight: 700, letterSpacing: pt(1.2),
    textTransform: 'uppercase', color: col('heather'), overflow: 'clip', placement: { anchor:
      { to: 'container', edge: 'bottom-left' }, offset: { x: mm(0), y: mm(-1.2) } } }),
] } };
// #endregion

// #region furniture: the citation and the journal in the heads, the licence at the foot
const furniture = (id, content, edge, x, y, extra) => text(id, content, SANS, 6.8, {
  color: col('muted'), overflow: 'clip', align: edge.endsWith('right') ? 'right' : 'left',
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(y) },
    size: { width: mm(TRIM_W - INNER - OUTER), height: 'auto' } }, ...extra });
const folio = { fontWeight: 700, color: col('heather') };
const header = { elements: [
  furniture('v-folio', '{pageNumber}', 'top-left', OUTER, 10.5, { ...folio, parity: 'even' }),
  furniture('v-head', '{citation}', 'top-left', OUTER + 8, 10.5, { parity: 'even' }),
  furniture('r-head', '{journal}', 'top-right', -OUTER - 8, 10.5, { parity: 'odd' }),
  furniture('r-folio', '{pageNumber}', 'top-right', -OUTER, 10.5, { ...folio, parity: 'odd' }),
].map((e) => ({ ...e, pages: 'body' })) };
const footer = { elements: [
  furniture('licence', '{license}', 'bottom-left', INNER, -11, { pages: 'opener' }),
  furniture('drop-folio', '{pageNumber}', 'bottom-right', -OUTER, -11,
    { ...folio, pages: 'opener' }),
] };
// #endregion

registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
await initMathEngine(); // the formulas are laid out on this page, before the build
const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette, header, footer,
  citations: { style: 'apa', hyphenateNames: false,
    bibliography: { title: '', fontSize: em(0.86), lineHeight: pt(11.4) } },
  resourceTypes: defaultResourceTypes(LANG).map((type) => ({ ...type, shortLabel: type.name,
    ...(type.id === 'table' && { captionStyle: { position: 'above' } }) })),
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    // Page numbering starts automatically at `article.fpage` (77) from the front matter.
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(INNER), right: mm(OUTER),
      mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: SERIF, fontSize: pt(10), lineHeight: pt(LEAD), color: col('ink'),
    boldFontWeight: 600, boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('heather'), fontWeight: 600, levels: [
    { level: 1, fontFamily: SERIF, breakBefore: { parity: 'any' }, advancedDesign: titleBlock },
    { level: 2, fontSize: pt(9.2), lineHeight: pt(LEAD), letterSpacing: pt(1),
      textTransform: 'uppercase', marginTop: pt(LEAD * 0.85), marginBottom: pt(LEAD * 0.35) },
    { level: 3, fontSize: pt(9.2), color: col('ink'), lineHeight: pt(LEAD),
      marginTop: pt(LEAD * 0.45), marginBottom: pt(0) },
  ] },
  paragraphStyles: [{ id: 'abstract', fontFamily: SANS, fontSize: pt(8.5), lineHeight: pt(12),
    textAlign: 'left', firstLineIndent: pt(0), marginBottom: pt(LEAD * 0.8) },
  { id: 'back', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(10.4), color: col('muted'),
    textAlign: 'left', firstLineIndent: pt(0), spaceBetween: pt(2.2), marginTop: pt(LEAD * 0.7) }],
  tableStyle: { rules: 'booktabs', borderColor: col('ink'), headerBackgroundEnabled: false,
    headerColor: col('heather'), headerFontFamily: SANS, headerFontSize: pt(7.6),
    bodyFontFamily: SANS, bodyFontSize: pt(7.9), cellPadding: mm(0.95), figureStyle: 'tabular',
    splitInline: false },
  captionStyle: { fontFamily: SANS, fontSize: pt(7.8), labelColor: col('heather'), gap: mm(1.8) },
  // Screen edition (htmlViewer.overrides): continuous flow without print running heads or folios.
  htmlViewer: { overrides: { header: { elements: [] }, footer: { elements: [] } } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const counts = /* @content:counts */ ''; // TSV: the half-hourly means of Table 1

// #region table: Table 1 from the TSV; in JATS it becomes a table-wrap with its caption
const resources = [{ id: 'tbl-counts', typeId: 'table', kind: 'table', createdAt: 0,
  updatedAt: 0, placement: { position: 'here' },
  caption: t({ en: 'Air temperature and bumblebees on the 24 transects, '
    + 'means of 18 mornings.', es: 'Temperatura del aire y abejorros en los 24 transectos, '
    + 'medias de 18 mañanas.' }),
  altText: t({ en: 'Bees per transect rise from 0.1 at 6.8 °C to 4.2 at 14.0 °C.',
    es: 'Los abejorros por transecto suben de 0,1 a 6,8 °C a 4,2 a 14,0 °C.' }),
  table: { model: { headerRowCount: 1, columnWidths: [0.8, 1.3, 1.2, 1.2],
    rows: parseTSV(counts).rows.map((row, r) => row.map(({ content }, c) => ({ content,
      ...(r === 0 && { isHeader: true }), ...(c > 0 && { align: 'right' }) }))) } } }];
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Crimson Pro': ['400', '400i', '600'], 'Libre Franklin': ['400', '500', '600',
  '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'A journal article drawn from its metadata',
  es: 'Un artículo de revista compuesto desde sus metadatos' }) });

// #region jats: the same Markdown, resources and config written out as JATS XML
// jatsDocument reads the front matter for the journal and article metadata, the text for
// the body, the table resource for table-wrap and the citation engine for the references.
const result = await jatsDocument({ chapters: [{ id: 'article', markdown }], config, resources,
  jats: { tagSet: 'publishing', version: '1.4', math: 'mathml+tex', references: 'both' } });
const checks = jatsChecks(result.xml); // what any JATS reader needs: ids, MathML, references
// #endregion

// #region panel: the XML, lightly coloured, its checks and a download link
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
const TAG = /(&lt;\/?)([\w:.-]+)((?:\s+[\w:.-]+="[^"]*")*)(\s*\/?>)/g; // < name attrs >
const highlight = (xml) => esc(xml).replace(TAG,
  (_, open, name, attrs, close) => `<i class="p">${open}</i><b>${name}</b>`
    + attrs.replace(/([\w:.-]+)=("[^"]*")/g, '<i class="a">$1</i>=<i class="v">$2</i>')
    + `<i class="p">${close}</i>`);
const SAY = t({ en: { ok: 'No problems: the XML is well formed, every id resolves, every '
  + 'formula has MathML beside its TeX and every reference is structured.', get: 'Download' },
es: { ok: 'Sin problemas: el XML está bien formado, cada id se resuelve, cada fórmula lleva '
  + 'MathML junto a su TeX y cada referencia está estructurada.', get: 'Descargar' } });
const $ = (id) => document.getElementById(id);
$('xml').innerHTML = highlight(result.xml);
const item = (className, textContent) => Object.assign(document.createElement('li'),
  { className, textContent });
$('checks').replaceChildren(...(checks.length ? checks.map(({ code, message, path }) =>
  item(code, `${code} · ${message}${path ? ` (${path})` : ''}`)) : [item('ok', SAY.ok)]));
const kb = Math.round(result.xml.length / 1024);
Object.assign($('download'), { textContent: `${SAY.get} ${RECIPE}.xml · ${kb} KB`,
  download: `${RECIPE}.xml`,
  href: URL.createObjectURL(new Blob([result.xml], { type: 'application/xml' })) });
// #endregion

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
