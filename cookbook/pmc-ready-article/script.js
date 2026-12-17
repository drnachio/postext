// ═══ Postext Cookbook · Nº 240 · A journal article ready for PubMed Central ══════════
// https://postext.dev/en/cookbook/pmc-ready-article
// Code: MIT · Text: original (CC BY 4.0) · Pictures: original SVG (MIT)
// Fonts: IBM Plex Serif, IBM Plex Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.7
// A pharmacology article written once in Markdown: laid out in two columns, written as JATS
// with PubMed Central's rules, checked, and packed with its PDF and PNG figure for PMC.
import {
  buildDocumentWithFonts, renderPageToCanvas, registerCitationEngine, defaultResourceTypes,
  initMathEngine, parseTSV, registerResourceImage, inlineSvgFonts,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
import { createCiteprocEngine, STYLES, LOCALES } from 'https://esm.sh/postext-citeproc';
import { jatsDocument, jatsChecks, jatsPackage } from 'https://esm.sh/postext/jats';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'pmc-ready-article';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#16202a', teal: '#0b5d6b', muted: '#54616c', rule: '#c2d3d6',
  tint: '#edf4f5', paper: '#ffffff' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.teal })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['IBM Plex Serif', 'IBM Plex Sans'];
const [TRIM_W, TRIM_H, TOP, BOTTOM, M, GUTTER, LEAD] = [210, 297, 18, 19, 16, 6, 12.2];

// #region title: the title block across the page, every value from the `article` metadata
const text = (id, content, family, size, extra) => ({ kind: 'text', id, content, fontFamily: family,
  fontSize: pt(size), color: col('ink'), align: 'left', overflow: 'wrap', ...extra });
const below = (to, y, width = 'fill') => ({ anchor: { to, edge: 'below' },
  offset: { x: mm(0), y: mm(y) }, size: { width, height: 'auto' } });
const small = (id, content, to, y, extra) => text(id, content, SANS, 7,
  { color: col('muted'), lineHeight: 1.38, placement: below(to, y), ...extra });
const box = (id, y, h, style) => ({ kind: 'box', id, reserve: false, style, placement:
  { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(0), y: mm(y) },
    size: { width: 'fill', height: mm(h) } } });
const LABEL = t({ en: ['Received', 'Accepted', 'Published', 'Original Research'],
  es: ['Recibido', 'Aceptado', 'Publicado', 'Investigación original'] });
const band = (id, content, size, edge, x, y, w, extra) => text(id, content, SANS, size, {
  fontWeight: 600, letterSpacing: pt(1), textTransform: 'uppercase', color: col('paper'),
  overflow: 'clip', reserve: false, placement: { anchor: { to: 'page', edge },
    offset: { x: mm(x), y: mm(y) }, size: { width: mm(w) } }, ...extra });
const titleBlock = { enabled: true, minHeight: mm(52), slot: { elements: [
  box('band', 0, 11, { backgroundColor: col('teal') }),
  box('panel', 11, 54, { backgroundColor: col('tint'),
    borderSides: { bottom: { width: pt(0.5), color: col('rule') } } }),
  band('journal', '{journal}', 7.8, 'top-left', M, 3.9, 115),
  band('subject', LABEL[3], 7.2, 'top-right', -M, 4.1, 60, { align: 'right' }),
  small('citation', '{citation} · {doiUrl}', '', 0, { placement: { anchor: { to: 'container',
    edge: 'top-left' }, offset: { x: mm(0), y: mm(-3.4) }, size: { width: 'fill' } } }),
  text('title', '{titleText}', SANS, 17,
    { fontWeight: 600, lineHeight: 1.14, placement: below('#citation', 2.8) }),
  text('authors', '{authors}', SERIF, 10, { placement: below('#title', 2.8) }),
  small('affiliations', '{affiliations}', '#authors', 1.2),
  small('correspondence', '* {correspondence}', '#affiliations', 0.4),
  ...['received', 'accepted', 'published'].map((d, i) => small(`d-${d}`, `${LABEL[i]} {${d}}`,
    '', 0, { placement: { anchor: i ? { to: `#d-${i > 1 ? 'accepted' : 'received'}`,
      edge: 'right-of' } : { to: '#correspondence', edge: 'below' },
    offset: { x: mm(i ? 5 : 0), y: mm(i ? 0 : 1.8) }, size: { width: 'auto', height: 'auto' } } })),
] } };
// #endregion

const head = (id, content, edge, x, extra) => text(id, content, SANS, 7, { color: col('muted'),
  overflow: 'clip', align: edge.endsWith('right') ? 'right' : 'left', placement: { anchor:
    { to: 'page', edge }, offset: { x: mm(x), y: mm(edge.startsWith('top') ? 10 : -11) },
  size: { width: mm(TRIM_W - 2 * M - 10), height: 'auto' } }, ...extra });
const folio = { fontWeight: 600, color: col('teal') };
const header = { elements: [
  head('v-folio', '{pageNumber}', 'top-left', M, { ...folio, parity: 'even' }),
  head('v-head', '{citation}', 'top-left', M + 9, { parity: 'even' }),
  head('r-head', '{journal}', 'top-right', -M - 9, { parity: 'odd' }),
  head('r-folio', '{pageNumber}', 'top-right', -M, { ...folio, parity: 'odd' }),
].map((e) => ({ ...e, pages: 'body' })) };
const footer = { elements: [head('licence', '{license}', 'bottom-left', M, { pages: 'opener' }),
  head('drop-folio', '{pageNumber}', 'bottom-right', -M, { ...folio, pages: 'opener' })] };

registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
await initMathEngine(); // the formulas are laid out on this page, before the build
const sans = (size, weight) => ({ fontFamily: SANS, fontSize: pt(size), fontWeight: weight });
const config = {
  locale: t({ en: 'en-gb', es: 'es' }), colorPalette, header, footer,
  // AMA: raised numbers in order of citation, as medical journals print them
  citations: { style: 'american-medical-association', hyphenateNames: false,
    bibliography: { title: '', fontSize: em(0.85), lineHeight: pt(10.6), labelWidth: mm(5),
      labelAlign: 'right' } },
  resourceTypes: defaultResourceTypes(LANG).map((type) => ({ ...type, shortLabel: type.name,
    ...(type.id === 'table' && { captionStyle: { position: 'above' } }) })),
  headingStyles: [{ id: 'article', numbered: false, span: 'page', advancedDesign: titleBlock }],
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    // Starting page number (412) is read automatically from `article.fpage` in front matter.
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(M), right: mm(M), mirror: true } },
  layout: { layoutType: 'double', gutterWidth: mm(GUTTER) },
  bodyText: { fontFamily: SERIF, fontSize: pt(9), lineHeight: pt(LEAD), color: col('ink'),
    boldFontWeight: 600, boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  math: { marginTop: pt(LEAD * 0.42), marginBottom: pt(LEAD * 0.42) },
  headings: { fontFamily: SANS, color: col('teal'), fontWeight: 600, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'any' } },
    { level: 2, ...sans(10, 600), lineHeight: pt(LEAD), marginTop: pt(LEAD * 0.9),
      marginBottom: pt(LEAD * 0.28) },
    { level: 3, ...sans(9, 600), color: col('ink'), lineHeight: pt(LEAD),
      marginTop: pt(LEAD * 0.45), marginBottom: pt(0) }] },
  paragraphStyles: [
    { id: 'abstract', ...sans(8.2, 400), lineHeight: pt(11.2), textAlign: 'left',
      firstLineIndent: pt(0), spaceBetween: pt(3.5), boldFontWeight: 600, boldColor: col('teal'),
      marginBottom: pt(LEAD * 0.85) },
    { id: 'back', ...sans(7.4, 400), lineHeight: pt(10.2), color: col('muted'), textAlign: 'left',
      firstLineIndent: pt(0), spaceBetween: pt(2.6), marginTop: pt(LEAD * 0.75) }],
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    headerBackground: col('tint'), headerColor: col('ink'), headerBold: true,
    headerFontFamily: SANS, headerFontSize: pt(7.2), bodyFontFamily: SANS, bodyFontSize: pt(7.4),
    cellPadding: mm(0.95), figureStyle: 'tabular', splitInline: false },
  captionStyle: { fontFamily: SANS, fontSize: pt(7.6), labelColor: col('teal'), gap: mm(1.8) },
  htmlViewer: { overrides: { header: { elements: [] }, footer: { elements: [] } } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const intervals = /* @content:intervals */ ''; // TSV: Table 1, computed from Eqs. 2 and 4

// Figure 1: serum concentration decay C(t) = 20 exp(-k_e t) from Eqs. 2 and 3.
function decayChartSvg() {
  const [W, H, x0, x1, y0, y1] = [360, 224, 40, 344, 18, 186];
  const [X, Y] = [(t) => +(x0 + t * 304 / 54).toFixed(1), (c) => +(y1 - c * 168 / 20).toFixed(1)];
  const curves = [[100, '#0b5d6b', '24 h'], [60, '#2b8290', '24 h'], [40, '#64a2ad', '36 h'],
    [30, '#c46c1c', '48 h'], [20, '#a83232', '>48 h']];
  const ui = t({ en: ['Time after infusion (h)', 'Serum gentamicin (mg/L)', 'Trough 1 mg/L',
    'CrCl (mL/min)'], es: ['Tiempo tras la infusión (h)', 'Gentamicina sérica (mg/L)',
    'Valle 1 mg/L', 'ClCr (mL/min)'] });
  const ln = (a, b, c, d, s, w = 0.8, ex = '') =>
    `<line x1="${a}" y1="${b}" x2="${c}" y2="${d}" stroke="${s}" stroke-width="${w}"${ex}/>`;
  const tx = (x, y, s, ex = '') => `<text x="${x}" y="${y}"${ex}>${s}</text>`;
  const g = [
    ...[5, 10, 15, 20].map((v) => ln(x0, Y(v), x1, Y(v), '#e3ecee', 0.7)),
    ...[24, 36, 48].map((h) => ln(X(h), y0, X(h), y1, '#9db2b6', 0.8, ' stroke-dasharray="2.5 2.5"')
      + tx(X(h), y0 - 4, `${h} h`, ' text-anchor="middle" font-size="7.5" fill="#54616c"')),
    ...[0, 12, 24, 36, 48].map((h) => ln(X(h), y1, X(h), y1 + 3, '#54616c')
      + tx(X(h), y1 + 12, h, ' text-anchor="middle" font-size="8" fill="#54616c"')),
    ...[0, 5, 10, 15, 20].map((v) => ln(x0 - 3, Y(v), x0, Y(v), '#54616c')
      + tx(x0 - 6, Y(v) + 2.8, v, ' text-anchor="end" font-size="8" fill="#54616c"')),
    ...curves.map(([cl, c]) => `<path d="${Array.from({ length: 55 }, (_, t) => `${t ? 'L' : 'M'}`
      + `${X(t)},${Y(20 * Math.exp(-(0.0024 * cl + 0.01) * t))}`).join(' ')}" fill="none" `
      + `stroke="${c}" stroke-width="1.65"/>`),
    '<rect x="230" y="24" width="108" height="90" rx="3" fill="#fff" fill-opacity=".94" '
      + 'stroke="#d5e2e4" stroke-width="0.7"/>'
      + tx(238, 36, ui[3], ' font-size="7.5" font-weight="600"'),
    ...curves.map(([cl, c, b], i) => ln(238, 46 + i * 11, 252, 46 + i * 11, c, 1.8)
      + tx(257, 48.6 + i * 11, `${cl} · ${b}`, ' font-size="7.5"')),
    ln(238, 103, 252, 103, '#0b5d6b', 1, ' stroke-dasharray="3 2"')
      + tx(257, 105.6, ui[2], ' font-size="7.3" font-weight="600" fill="#0b5d6b"'),
  ].join('');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}">`
    + '<style>text{font-family:"IBM Plex Sans",sans-serif;fill:#16202a}</style>'
    + `<rect width="${W}" height="${H}" fill="#fff"/>`
    + `<rect x="${x0}" y="${Y(1)}" width="${x1 - x0}" height="${y1 - Y(1)}" fill="#edf4f5"/>`
    + ln(x0, Y(1), x1, Y(1), '#0b5d6b', 0.9, ' stroke-dasharray="4 2.5"')
    + `<path d="M${x0},${y0} V${y1} H${x1}" fill="none" stroke="#54616c" stroke-width="0.9"/>${g}`
    + tx((x0 + x1) / 2, H - 6, ui[0], ' text-anchor="middle" font-size="8.4" font-weight="600"')
    + tx(0, 0, ui[1], ` transform="translate(12 ${(y0 + y1) / 2}) rotate(-90)" `
      + 'text-anchor="middle" font-size="8.4" font-weight="600"') + '</svg>';
}
await loadSvg('fig-decay.svg', decayChartSvg());

const resources = [
  { id: 'tbl-intervals', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
    placement: { position: 'here' }, caption: t({ en: 'Elimination, half-life and dosing '
      + 'interval by creatinine clearance.', es: 'Eliminación, semivida e intervalo de dosis '
      + 'según el aclaramiento de creatinina.' }),
    altText: t({ en: '24 h at 60–120 mL/min, 36 at 40, 48 at 30, by levels at 20 mL/min.',
      es: '24 h a 60–120 mL/min, 36 a 40, 48 a 30, según niveles a 20 mL/min.' }),
    table: { model: { headerRowCount: 1, columnWidths: [0.95, 0.85, 0.9, 1.05, 1.25],
      rows: parseTSV(intervals).rows.map((row, r) => row.map(({ content }, c) => ({ content,
        ...(r === 0 && { isHeader: true }), ...(c > 0 && { align: 'right' }) }))) } } },
  { id: 'fig-decay', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
    placement: { position: 'here' }, caption: t({ en: 'Simulated gentamicin decay after a 20 mg/L '
      + 'peak across five clearances, against the 1 mg/L trough limit (dashed).',
    es: 'Descenso simulado de gentamicina tras un pico de 20 mg/L en cinco aclaramientos, '
      + 'frente al límite valle de 1 mg/L (discontinua).' }),
    altText: t({ en: 'Decay curves for 100, 60, 40, 30 and 20 mL/min against the 1 mg/L limit.',
      es: 'Curvas para 100, 60, 40, 30 y 20 mL/min frente al límite de 1 mg/L.' }),
    svg: { fileId: 'fig-decay.svg', width: 360, height: 224 } },
];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'IBM Plex Serif': ['400', '400i', '600'], 'IBM Plex Sans': ['400', '600', '600i'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'A journal article ready for PubMed Central',
  es: 'Un artículo de revista listo para PubMed Central' }) });

// #region answer: JATS with PubMed Central's rules, checked from the XML it wrote
// The `pmc` profile checks article-type, pub-date, licence, DOI, journal ISSN, country per
// affiliation, author names, and figures as TIFF, JPEG, PNG or EPS (rasterised from SVG).
const rasterize = async (bytes, _format, w = 360, h = 224) => {
  const [W, H, img] = [w * 3, h * 3, new Image()];
  img.src = URL.createObjectURL(new Blob([bytes], { type: 'image/svg+xml' }));
  await img.decode(); URL.revokeObjectURL(img.src);
  const ctx = Object.assign(document.createElement('canvas'), { width: W, height: H })
    .getContext('2d');
  ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, W, H); ctx.drawImage(img, 0, 0, W, H);
  return { width: W, height: H, rgba: new Uint8Array(ctx.getImageData(0, 0, W, H).data) };
};
const jats = { tagSet: 'publishing', version: '1.4', profile: 'pmc', math: 'mathml+tex',
  references: 'both', figureFormat: 'png' };
const write = (md) => jatsDocument({ chapters: [{ id: 'article', markdown: md }], config,
  resources, resourceBytes: imageBytes, rasterize, jats });
const result = await write(markdown);
const checks = jatsChecks(result.xml, 'pmc'); // [] when PMC's rules all pass
const unlicensed = await write(markdown.replace(/^ {2}license:.*\n/m, ''));
const unlicensedChecks = jatsChecks(unlicensed.xml, 'pmc');
// #endregion

// #region package: PMC's flat zip: name.xml, name.pdf and the PNG figure, side by side
const NAME = 'abp-2026-0412'; // the journal's id and the article's
async function buildPackage() {
  const pdf = await renderToPdf(doc, { fontProvider: fontsourceProvider,
    resourceBytes: imageBytes });
  return jatsPackage(result, { kind: 'pmc', name: NAME, pdf });
}
// #endregion

// #region entries: the files in the zip, read from its central directory
function zipEntries(zip) {
  const v = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  let end = zip.length - 22; // end-of-central-directory record, PK 05 06
  while (v.getUint32(end, true) !== 0x06054b50) end--;
  const files = [];
  for (let at = v.getUint32(end + 16, true), n = v.getUint16(end + 10, true); n--;) {
    const len = v.getUint16(at + 28, true);
    files.push({ name: new TextDecoder().decode(zip.subarray(at + 46, at + 46 + len)),
      size: v.getUint32(at + 24, true) });
    at += 46 + len + v.getUint16(at + 30, true) + v.getUint16(at + 32, true);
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
const item = (textContent, className = '') =>
  Object.assign(document.createElement('li'), { textContent, className });
const list = (id, found) => $(id).replaceChildren(...(found.length ? found.map((w) =>
  item(`${w.code} · ${w.message}${w.path ? ` (${w.path})` : ''}`, w.code))
  : [item(SAY.ok, 'ok')]));
list('checks', checks); list('unlicensed', unlicensedChecks);
$('xml').innerHTML = result.xml.replace(/&/g, '&amp;').replace(/</g, '&lt;')
  .replace(/(&lt;\/?)([\w:.-]+)/g, '$1<b>$2</b>');
const btn = Object.assign(document.createElement('button'), { type: 'button',
  textContent: SAY.pack });
btn.onclick = async () => {
  Object.assign(btn, { disabled: true, textContent: SAY.busy });
  const zip = await buildPackage(), kb = (b) => `${Math.max(1, Math.round(b / 1024))} KB`;
  $('entries').replaceChildren(...zipEntries(zip).map((f) => item(`${f.name} · ${kb(f.size)}`)));
  btn.replaceWith(Object.assign(document.createElement('a'), { download: `${NAME}.zip`,
    textContent: `${SAY.get} ${NAME}.zip · ${kb(zip.length)}`,
    href: URL.createObjectURL(new Blob([zip], { type: 'application/zip' })) }));
};
$('package').append(btn);
// #endregion

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
