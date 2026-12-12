// ═══ Postext Cookbook · Nº 240 · A journal article ready for PubMed Central ══════════
// https://postext.dev/en/cookbook/pmc-ready-article
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: IBM Plex Serif, IBM Plex Sans (SIL OFL 1.1) · Needs postext ≥ 1.126.0
// A pharmacology article written once in Markdown: laid out in two columns, written as JATS
// with PubMed Central's rules, checked, and packed with its PDF as PMC asks for it.
import {
  buildDocumentWithFonts, renderPageToCanvas, registerCitationEngine, defaultResourceTypes,
  initMathEngine, parseTSV,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
import { createCiteprocEngine, STYLES, LOCALES } from 'https://esm.sh/postext-citeproc';
import { jatsDocument, jatsChecks, jatsPackage } from 'https://esm.sh/postext/jats';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'pmc-ready-article';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#16202a', teal: '#0b5d6b', muted: '#5b6670', tint: '#e6f0f1' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.teal })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['IBM Plex Serif', 'IBM Plex Sans'];
const [TRIM_W, TRIM_H, TOP, BOTTOM, M, GUTTER] = [210, 297, 22, 22, 17, 6];
const LEAD = 12.6; // pt: 9.2 pt type in two columns of A4

// #region title: the title block across the page, every value from the `article` metadata
const text = (id, content, family, size, extra) => ({ kind: 'text', id, content,
  fontFamily: family, fontSize: pt(size), color: col('ink'), align: 'left', overflow: 'wrap',
  ...extra });
const below = (to, y, width = 'fill') => ({ anchor: { to, edge: 'below' },
  offset: { x: mm(0), y: mm(y) }, size: { width, height: 'auto' } });
const small = (id, content, to, y, extra) => text(id, content, SANS, 7.2, { color: col('muted'),
  lineHeight: 1.4, placement: below(to, y), ...extra });
const LABEL = t({ en: ['Received', 'Accepted', 'Published'],
  es: ['Recibido', 'Aceptado', 'Publicado'] }); // the design's labels, like "Chapter"
const titleBlock = { enabled: true, minHeight: mm(64), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('teal') },
    placement: { anchor: { to: 'page', edge: 'top-left' },
      size: { width: 'fill', height: mm(14) } } },
  text('journal', '{journal}', SANS, 9, { fontWeight: 600, color: { hex: '#ffffff', model: 'hex' },
    overflow: 'clip', placement: { anchor: { to: 'page', edge: 'top-left' },
      offset: { x: mm(M), y: mm(5.5) }, size: { width: mm(110) } } }),
  small('citation', '{citation} · {doiUrl}', 'container', 0, { placement: { anchor: { to:
    'container', edge: 'top-left' }, size: { width: 'fill', height: 'auto' } } }),
  text('title', '{titleText}', SANS, 18, { fontWeight: 600, lineHeight: 1.15,
    placement: below('#citation', 4, mm(150)) }),
  text('authors', '{authors}', SERIF, 10.5, { placement: below('#title', 4) }),
  small('affiliations', '{affiliations}', '#authors', 1.5),
  small('correspondence', '* {correspondence}', '#affiliations', 0.5),
  ...['received', 'accepted', 'published'].map((date, i) => small(`d-${date}`,
    `${LABEL[i]} {${date}}`, '', 0, { placement: { anchor: i ? { to: `#d-${i > 1 ? 'accepted'
      : 'received'}`, edge: 'right-of' } : { to: '#correspondence', edge: 'below' },
    offset: { x: mm(i ? 5 : 0), y: mm(i ? 0 : 2.5) }, size: { width: 'auto', height: 'auto' } } })),
] } };
// #endregion

const head = (id, content, edge, x, extra) => text(id, content, SANS, 7, { color: col('muted'),
  overflow: 'clip', align: edge.endsWith('right') ? 'right' : 'left', placement: { anchor:
    { to: 'page', edge }, offset: { x: mm(x), y: mm(edge.startsWith('top') ? 12 : -12) },
  size: { width: mm(TRIM_W - 2 * M - 10), height: 'auto' } }, ...extra });
const folio = { fontWeight: 600, color: col('teal') };
const header = { elements: [
  head('v-folio', '{pageNumber}', 'top-left', M, { ...folio, parity: 'even' }),
  head('v-head', '{citation}', 'top-left', M + 9, { parity: 'even' }),
  head('r-head', '{journal}', 'top-right', -M - 9, { parity: 'odd' }),
  head('r-folio', '{pageNumber}', 'top-right', -M, { ...folio, parity: 'odd' }),
].map((e) => ({ ...e, pages: 'body' })) };
const footer = { elements: [
  head('licence', '{license}', 'bottom-left', M, { pages: 'opener' }),
  head('drop-folio', '{pageNumber}', 'bottom-right', -M, { ...folio, pages: 'opener' }),
] };

registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
await initMathEngine(); // the formulas are laid out on this page, before the build
const sans = (size, weight) => ({ fontFamily: SANS, fontSize: pt(size), fontWeight: weight });
const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette, header, footer,
  // AMA: raised numbers in order of citation, as medical journals print them
  citations: { style: 'american-medical-association', bibliography: { fontSize: em(0.86),
    lineHeight: pt(10.6) } },
  resourceTypes: defaultResourceTypes(LANG).map((type) => ({ ...type, shortLabel: type.name,
    numberingTemplate: '{n}', resetOn: 'never',
    ...(type.id === 'table' && { captionStyle: { position: 'above' } }) })),
  headingStyles: [{ id: 'article', numbered: false, span: 'page', advancedDesign: titleBlock }],
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    pageNumbering: { startAt: 412 }, // fpage in the front matter
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(M), right: mm(M), mirror: true } },
  layout: { layoutType: 'double', gutterWidth: mm(GUTTER) },
  bodyText: { fontFamily: SERIF, fontSize: pt(9.2), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  math: { marginTop: pt(LEAD / 2), marginBottom: pt(LEAD / 2) },
  headings: { fontFamily: SANS, color: col('teal'), fontWeight: 600, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'any' } },
    { level: 2, ...sans(10.5, 600), lineHeight: pt(LEAD), marginTop: pt(LEAD),
      marginBottom: pt(LEAD / 3) },
    { level: 3, ...sans(9.2, 600), color: col('ink'), lineHeight: pt(LEAD),
      marginTop: pt(LEAD / 2), marginBottom: pt(0) },
  ] },
  paragraphStyles: [
    { id: 'abstract', ...sans(8.4, 400), lineHeight: pt(11.6), textAlign: 'left',
      firstLineIndent: pt(0), spaceBetween: pt(4), boldColor: col('teal'), marginBottom: pt(LEAD) },
    { id: 'back', ...sans(7.6, 400), lineHeight: pt(10.4), color: col('muted'),
      textAlign: 'left', firstLineIndent: pt(0), spaceBetween: pt(3), marginTop: pt(LEAD) },
  ],
  tableStyle: { rules: 'horizontal', borderColor: col('muted'), borderWidth: pt(0.4),
    headerBackground: col('tint'), headerColor: col('ink'), headerBold: true,
    headerFontFamily: SANS, headerFontSize: pt(7.4), bodyFontFamily: SANS,
    bodyFontSize: pt(7.6), cellPadding: mm(1), figureStyle: 'tabular' },
  captionStyle: { fontFamily: SANS, fontSize: pt(7.8), labelColor: col('teal'), gap: mm(2) },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const intervals = /* @content:intervals */ ''; // TSV: Table 1, computed from Eqs. 2 and 4

const resources = [{ id: 'tbl-intervals', typeId: 'table', kind: 'table', createdAt: 0,
  updatedAt: 0, placement: { position: 'top' },
  caption: t({ en: 'Elimination, half-life and dosing interval by creatinine clearance.',
    es: 'Eliminación, semivida e intervalo de dosis según el aclaramiento de creatinina.' }),
  altText: t({ en: 'The interval is 24 hours from 60 to 120 mL/min, 36 at 40, 48 at 30, '
    + 'and set by serum levels at 20 mL/min.', es: 'El intervalo es de 24 horas de 60 a '
    + '120 mL/min, de 36 a 40, de 48 a 30, y según niveles séricos a 20 mL/min.' }),
  table: { model: { headerRowCount: 1, rows: parseTSV(intervals).rows.map((row, r) =>
    row.map(({ content }, c) => ({ content, ...(r === 0 && { isHeader: true }),
      ...(c > 0 && { align: 'right' }) }))) } } }];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'IBM Plex Serif': ['400', '400i', '600'], 'IBM Plex Sans': ['400', '400i', '600'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'A journal article ready for PubMed Central',
  es: 'Un artículo de revista listo para PubMed Central' }) });

// #region answer: JATS with PubMed Central's rules, checked from the XML it wrote
// The `pmc` profile adds PMC's rules to the general ones: an article-type, a pub-date,
// a licence, a DOI, a journal ISSN, a country on every affiliation, given names and a
// surname on every author, figures as TIFF, JPEG, PNG or EPS. Formulas are written as
// MathML with their TeX beside them in <alternatives>, which PMC asks for; each reference
// as element-citation (from the BibTeX) and mixed-citation (as the AMA style prints it).
const jats = { tagSet: 'publishing', version: '1.4', profile: 'pmc', math: 'mathml+tex',
  references: 'both' };
const write = (md) => jatsDocument({ chapters: [{ id: 'article', markdown: md }], config,
  resources, jats });
const result = await write(markdown);
const checks = jatsChecks(result.xml, 'pmc'); // [] when PMC's rules all pass
// The same article without its licence: PMC takes no article it may not redistribute.
const unlicensed = await write(markdown.replace(/^ {2}license:.*\n/m, ''));
const unlicensedChecks = jatsChecks(unlicensed.xml, 'pmc');
// #endregion

// #region package: PMC's flat zip: name.xml, name.pdf and the figures, side by side
const NAME = 'abp-2026-0412'; // the journal's id and the article's
async function buildPackage() {
  const pdf = await renderToPdf(doc, { fontProvider: fontsourceProvider });
  return jatsPackage(result, { kind: 'pmc', name: NAME, pdf });
}
// #endregion

// #region entries: the files in the zip, read from its central directory
function zipEntries(zip) {
  const view = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  let end = zip.length - 22; // the end-of-central-directory record, PK 05 06
  while (view.getUint32(end, true) !== 0x06054b50) end--;
  const files = [];
  for (let at = view.getUint32(end + 16, true), n = view.getUint16(end + 10, true); n--;) {
    const nameLength = view.getUint16(at + 28, true);
    files.push({ name: new TextDecoder().decode(zip.subarray(at + 46, at + 46 + nameLength)),
      size: view.getUint32(at + 24, true) });
    at += 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
  }
  return files;
}
// #endregion

// #region panel: both check lists, the XML, and the package built on demand
const SAY = t({ en: { ok: 'No problems: PubMed Central\'s rules and the general ones all pass.',
  pack: 'Build the PMC package', busy: 'Building the PDF and the zip…', get: 'Download' },
es: { ok: 'Sin problemas: pasan las reglas de PubMed Central y las generales.',
  pack: 'Construir el paquete PMC', busy: 'Construyendo el PDF y el zip…', get: 'Descargar' } });
const $ = (id) => document.getElementById(id);
const item = (textContent, className = '') => Object.assign(document.createElement('li'),
  { textContent, className });
const list = (id, found) => $(id).replaceChildren(...(found.length
  ? found.map((w) => item(`${w.code} · ${w.message}${w.path ? ` (${w.path})` : ''}`, w.code))
  : [item(SAY.ok, 'ok')]));
list('checks', checks);
list('unlicensed', unlicensedChecks);
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
$('xml').innerHTML = esc(result.xml).replace(/(&lt;\/?)([\w:.-]+)/g, '$1<b>$2</b>');
const button = Object.assign(document.createElement('button'), { type: 'button',
  textContent: SAY.pack });
button.addEventListener('click', async () => {
  Object.assign(button, { disabled: true, textContent: SAY.busy });
  const zip = await buildPackage();
  const kb = (bytes) => `${Math.max(1, Math.round(bytes / 1024))} KB`;
  $('entries').replaceChildren(...zipEntries(zip).map((f) => item(`${f.name} · ${kb(f.size)}`)));
  button.replaceWith(Object.assign(document.createElement('a'), { download: `${NAME}.zip`,
    textContent: `${SAY.get} ${NAME}.zip · ${kb(zip.length)}`,
    href: URL.createObjectURL(new Blob([zip], { type: 'application/zip' })) }));
});
$('package').append(button);
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
