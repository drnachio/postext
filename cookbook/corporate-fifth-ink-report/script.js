// ═══ Postext Cookbook · Nº 189 · A fifth ink for the corporate colour ═══════════════════
// https://postext.dev/en/cookbook/corporate-fifth-ink-report
// Code: MIT · Text: original (CC BY 4.0) · Photographs: diffusion models
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.138.5
import { buildDocumentWithFonts, renderPageToCanvas, registerResourceImage, parseTSV,
  setCellBackground, setAlignment, inlineSvgFonts } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'corporate-fifth-ink-report';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region answer: one spot ink, three names: the ink table puts them on one plate
// Three sources name the corporate blue differently; the ink table gathers them on one plate.
const BLUE = { c: 100, m: 75, y: 0, k: 0 }; // alternate CMYK for proofs
const spot = (hex, name, tint) => ({ hex, model: 'spot', spot: { name, cmyk: BLUE, tint } });
const palette = {
  ink: { hex: '#1c2129', model: 'hex' }, muted: { hex: '#5d6573', model: 'hex' },
  blue: spot('#0033a0', 'Brand Blue'), blue40: spot('#99add9', 'Pantone 286C', 40),
  blue12: spot('#e0e6f3', 'Brand Blue', 12), paper: { hex: '#ffffff', model: 'hex' },
};
const PRINT = { standard: 'pdfx4', outputProfile: 'fogra51', convertImages: false,
  inks: [{ name: 'PANTONE 286 C', aliases: ['Brand Blue', 'Pantone 286C', 'Azul Cauce'],
    cmyk: BLUE }] };
// #endregion
const col = (id) => ({ ...palette[id], paletteId: id });
const colorPalette = [...Object.entries(palette).map(([id, value]) => ({ id, name: id, value })),
  { id: 'main-color', name: 'blue (defaults)', value: palette.blue }];

const [TRIM_W, TRIM_H, LEAD, SANS, SERIF] = [210, 297, 13.2, 'Source Sans 3', 'Source Serif 4'];
const M = { top: 24, bottom: 24, inner: 20, outer: 16 };
const at = (to, edge, x = 0, y = 0, size) => ({ anchor: { to, edge },
  offset: { x: mm(x), y: mm(y) }, ...(size && { size }) });
const text = (id, content, look, placement) => ({ kind: 'text', id, content, align: 'left',
  overflow: 'wrap', placement, ...look });
const box = (id, bg, placement) => ({ kind: 'box', id, style: { backgroundColor: bg }, placement });
const rule = (id, th, color, placement, extra) => ({ kind: 'rule', id, direction: 'horizontal',
  thickness: pt(th), color, placement, ...extra });
const sans = (size, color, weight = 400, extra) => ({ fontFamily: SANS, fontWeight: weight,
  fontSize: pt(size), color, ...extra });
const label = (size, color) => sans(size, color, 700, { letterSpacing: pt(size * 0.14),
  textTransform: 'uppercase' });
const ital = (size, color) => ({ fontFamily: SERIF, italic: true, fontSize: pt(size),
  lineHeight: 1.3, color });
const noHF = { numbered: false, toc: false, span: 'page', header: { elements: [] },
  footer: { elements: [] } };
const fillH = (h) => ({ width: 'fill', height: typeof h === 'number' ? mm(h) : h });
const wMm = (w) => ({ width: mm(w) });
const below = (id, y, w) => at(id, 'below', 0, y, w ? (w === 'fill' ? { width: w } : wMm(w)) : 0);
const slot = (h, elements) => ({ enabled: true, minHeight: mm(h), slot: { elements } });

// #region cover: the river from the air over a band of the corporate blue
const BAND = 172; // mm from the top of the bleed to the top of the blue band
const cover = { id: 'cover', ...noHF,
  margins: { top: mm(0), bottom: mm(0), left: mm(0), right: mm(0) },
  advancedDesign: slot(TRIM_H, [
    { kind: 'image', id: 'photo', resourceId: 'meander', fit: 'cover',
      placement: at('bleed', 'top-left', 0, 0, fillH(BAND + 1)) },
    box('band', col('blue'), at('bleed', 'top-left', 0, BAND, fillH(TRIM_H))),
    text('name', '{author}', label(10, col('paper')), at('page', 'top-left', 20, BAND + 14)),
    text('title', '{titleText}', sans(46, col('paper'), 800, { lineHeight: 1 }),
      below('#name', 6, 170)),
    rule('rule', 3, col('blue40'), below('#title', 7, 24)),
    text('strap', '{attr.strap}', ital(15, col('paper')), below('#rule', 6, 120)),
    text('credit', '{attr.credit}', sans(7, col('blue40')),
      at('page', 'bottom-left', 20, -14, wMm(170))),
  ]) };
// #endregion

const opener = slot(51, [box('bar', col('blue'), at('container', 'top-left', 0, 0, fillH(9))),
  text('kicker', '{attr.kicker}', label(8, col('paper')), at('container', 'top-left', 4, 2.4)),
  text('title', '{titleText}', sans(30, col('blue'), 800, { lineHeight: 1.04 }),
    below('#bar', 9, 'fill')),
  text('lead', '{attr.lead}', ital(12.5, col('ink')), below('#title', 4, 'fill'))]);

const foot = (id, content, parity, edge, x, look) => text(id, content, { ...label(7, col('muted')),
  parity, align: edge.endsWith('left') ? 'left' : 'right', ...look }, at('page', edge, x, -12));
const fRule = (id, parity, edge, x) => rule(id, 2, col('blue'),
  at('page', edge, x, -18, wMm(10)), { parity });
const footer = { elements: [fRule('rule-v', 'even', 'bottom-left', M.outer),
  fRule('rule-r', 'odd', 'bottom-right', -M.outer),
  foot('folio-v', '{pageNumber}', 'even', 'bottom-left', M.outer, { color: col('blue') }),
  foot('title-v', '{title}', 'even', 'bottom-left', M.outer + 9),
  foot('part-r', '{chapterTitle}', 'odd', 'bottom-right', -(M.outer + 9)),
  foot('folio-r', '{pageNumber}', 'odd', 'bottom-right', -M.outer, { color: col('blue') })] };

const PHOTO = 168;
const plate = { id: 'plate', ...noHF, advancedDesign: slot(TRIM_H - 48, [
  { kind: 'image', id: 'photo', resourceId: 'volunteers', fit: 'cover',
    placement: at('bleed', 'top-left', 0, 0, fillH(PHOTO)) },
  box('field', col('blue12'), at('bleed', 'top-left', 0, PHOTO, fillH(TRIM_H))),
  text('caption', '{attr.caption}', sans(8, col('muted')),
    at('page', 'top-left', 20, PHOTO + 2, wMm(170))),
  text('quote', t({ en: '“{attr.quote}”', es: '«{attr.quote}»' }), ital(20, col('blue')),
    at('page', 'top-left', 20, PHOTO + 22, wMm(150))),
  rule('rule', 3, col('blue'), below('#quote', 8, 24)),
  text('who', '{attr.who}', label(8, col('blue')), below('#rule', 4))]) };

const back = { id: 'back', ...noHF, breakBefore: { enabled: true, parity: 'even' },
  advancedDesign: slot(TRIM_H - 48, [
    box('field', col('blue'), at('bleed', 'top-left', 0, 0, fillH('fill'))),
    text('name', '{titleText}', sans(22, col('paper'), 800), at('page', 'top-left', 20, 210)),
    text('address', '{attr.address}', sans(9, col('paper'), 400, { lineHeight: 1.4 }),
      below('#name', 4, 90)),
    text('inks', '{attr.inks}', sans(7.5, col('blue40'), 400, { lineHeight: 1.4 }),
      below('#address', 8, 120))]) };

const rType = (id, name) => ({ id, name, captionPrefix: name, resetOn: 'never',
  numberingTemplate: name ? '{n}' : '', counterFormat: 'decimal',
  defaultPlacement: { position: 'top' } });
const resourceTypes = [rType('figure', t({ en: 'Figure', es: 'Figura' })),
  rType('table', t({ en: 'Table', es: 'Tabla' })), rType('photo', '')];

// Reflowing HTML (htmlViewer.overrides): inline cards and figures, no print breaks or folios.
const inBox = (x, y, size) => at('container', 'top-left', x, y, size);
const card = (src, h, edits, extra) => ({ id: src.id, numbered: false, toc: false, span: 'column',
  breakBefore: { enabled: false }, ...extra, advancedDesign: slot(h, src.advancedDesign.slot
    .elements.slice(0, edits.length).map((e, i) => ({ ...e, ...edits[i] }))) });
const put = (placement, size) => ({ placement, ...(size && { fontSize: pt(size) }) });
const screen = { footer: { elements: [] },
  resourceTypes: resourceTypes.map((r) => ({ ...r,
    defaultPlacement: { position: r.id === 'photo' ? 'here' : 'paragraph' } })),
  headings: { levels: [{ level: 1, span: 'column', breakBefore: { enabled: false },
    marginTop: pt(20), advancedDesign: { ...opener, minHeight: mm(46) } }] },
  headingStyles: [
    card(cover, 132, [put(inBox(0, 0, fillH(68))), put(inBox(0, 68, fillH(64))), put(inBox(8, 76)),
      put(below('#name', 4, 120), 34), put(below('#title', 5, 20)),
      put(below('#rule', 4, 120), 12.5)], { marginBottom: mm(8) }),
    card(plate, 118, [put(inBox(0, 0, fillH(64))), put(inBox(0, 64, fillH(54))),
      put(inBox(8, 68, wMm(120)), 7.5), put(inBox(8, 78, wMm(120)), 15),
      put(below('#quote', 5, 20)), put(below('#rule', 3))], { marginTop: mm(8) }),
    card(back, 44, [put(inBox(0, 0, fillH(44))), put(inBox(8, 9), 18),
      put(below('#name', 3, 120)), put(below('#address', 4, 120))], { marginTop: mm(10) })] };

const flush = { textAlign: 'left', firstLineIndent: pt(0) };
const config = { locale: t({ en: 'en-gb', es: 'es' }), colorPalette, resourceTypes,
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    backgroundColor: col('paper'), margins: { top: mm(M.top), bottom: mm(M.bottom),
      left: mm(M.inner), right: mm(M.outer), mirror: true } },
  layout: { layoutType: 'double', gutterWidth: mm(7), inlineResourceGap: 'above' },
  bodyText: { fontFamily: SERIF, fontSize: pt(9.6), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('blue'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true, avoidWidows: true,
    avoidOrphans: true, avoidRunts: true, hyphenateAcrossColumns: false },
  headings: { fontFamily: SANS, fontWeight: 700, color: col('blue'), levels: [
    { level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' },
      advancedDesign: opener },
    { level: 2, fontSize: pt(11), lineHeight: pt(LEAD), marginTop: pt(LEAD), marginBottom: pt(0) },
  ] }, headingStyles: [cover, plate, back],
  unorderedLists: { bulletChar: '•', color: col('blue'), marginTop: pt(0), marginBottom: pt(0) },
  calloutStyles: [{ id: 'figures', background: col('blue12'), columnGap: mm(7),
    padding: { top: mm(4), right: mm(5), bottom: mm(4), left: mm(5) }, marginTop: pt(LEAD),
    marginBottom: pt(LEAD), titleStyle: { ...label(7.5, col('blue')), gap: mm(2.5) },
    body: { ...sans(8.8, col('ink')), lineHeight: pt(12), ...flush } }],
  paragraphStyles: [{ id: 'figure', ...sans(24, col('blue'), 800), lineHeight: pt(28),
    boldColor: col('blue'), ...flush }, { id: 'signoff', ...sans(8.5, col('muted')), ...flush }],
  tableStyle: { rules: 'horizontal', borderColor: col('blue40'), borderWidth: pt(0.5),
    headerBackground: col('blue'), headerColor: col('paper'), headerFontFamily: SANS,
    headerFontSize: pt(8), bodyFontFamily: SANS, bodyFontSize: pt(8.4), bodyColor: col('ink'),
    cellPadding: mm(1.3), figureStyle: 'tabular' },
  captionStyle: { fontFamily: SANS, fontSize: pt(8), color: col('ink'), gap: mm(2),
    labelBold: true, labelColor: col('blue'), note: { fontSize: pt(7), color: col('muted') } },
  print: PRINT, header: { elements: [] }, footer, htmlViewer: { overrides: screen } };

// ─── 2 · Content ────────────────────────────────────────────────────────────
const [markdown, projects, accounts, water] = [/* @content */ '', /* @content:projects */ '',
  /* @content:accounts */ '', /* @content:water */ ''];

// #region tables: the header in the blue, the totals on its 12 % tint
function tsvTable(tsv, columnWidths) {
  let m = Object.assign(parseTSV(tsv, { headerRows: 1 }), { columnWidths });
  m.rows.forEach((row, r) => row.forEach((_, c) => {
    if (c > 0) m = setAlignment(m, { row: r, col: c }, 'right', 'middle');
    if (r && row[0].content.startsWith('**')) m = setCellBackground(m, { row: r, col: c },
      col('blue12'));
  }));
  return m;
}
// #endregion

// #region chart: the SVG names its ink in Spanish, and the ink table merges it
const YEARS = [[2021, 3.1, 4], [2022, 4.6, 5], [2023, 6.2, 6], [2024, 7.4, 8], [2025, 9.8, 9]];
const svgWrap = (w, h, body) => `<svg xmlns="http://www.w3.org/2000/svg" width="${w * 10}" `
  + `height="${h * 10}" viewBox="0 0 ${w} ${h}" font-family="'Source Sans 3'">${body}</svg>`;
function chartArt() {
  const [W, H, BASE, LEFT, MAX] = [84, 56, 46, 8, 12];
  const y = (v) => BASE - (v / MAX) * (BASE - 4);
  const lines = [0, 4, 8, 12].map((v) => `<path d="M${LEFT} ${y(v)}H${W}" stroke="#c4cad4" `
    + `stroke-width="0.2"/><text x="${LEFT - 1.5}" y="${y(v) + 1}" font-size="2.6" `
    + `text-anchor="end" fill="#5d6573">${v}</text>`).join('');
  const bars = YEARS.map(([yr, done, plan], i) => {
    const x = LEFT + 3 + i * 15;
    return `<rect x="${x}" y="${y(plan)}" width="5" height="${BASE - y(plan)}" fill="#99add9" `
      + `data-spot="Azul Cauce" data-spot-tint="40"/><rect x="${x + 5.6}" y="${y(done)}" `
      + `width="5" height="${BASE - y(done)}" fill="#0033a0" data-spot="Azul Cauce"/>`
      + `<text x="${x + 5.3}" y="${BASE + 5}" font-size="2.8" text-anchor="middle" `
      + `fill="#1c2129">${yr}</text>`;
  }).join('');
  return svgWrap(W, H, lines + bars);
}
const SPENT = [[1520, '#0033a0', 100, t({ en: 'Work on the river', es: 'Obras en el río' })],
  [320, '#99add9', 40, t({ en: 'Schools', es: 'Escuelas' })],
  [160, '#9aa1ad', 0, t({ en: 'Running costs', es: 'Funcionamiento' })]];
function euroArt() {
  const [W, H, total] = [174, 22, SPENT.reduce((sum, [v]) => sum + v, 0)];
  let x = 0;
  return svgWrap(W, H, SPENT.map(([v, hex, tint, name], i) => {
    const [w, pct] = [(v / total) * W, Math.round((v / total) * 100)];
    const ink = tint ? ` data-spot="Azul Cauce" data-spot-tint="${tint}"` : '';
    const tx = `x="${i === 2 ? W : x}" text-anchor="${i === 2 ? 'end' : 'start'}"`;
    const part = `<rect x="${x}" y="0" width="${w - 0.6}" height="10" fill="${hex}"${ink}/>`
      + `<text ${tx} y="15.5" font-size="3.2" font-weight="700" fill="#1c2129">`
      + `${t({ en: `${pct}%`, es: `${pct} %` })}</text><text ${tx} y="20" font-size="2.8" `
      + `fill="#5d6573">${name}</text>`;
    x += w;
    return part;
  }).join(''));
}
// #endregion

const res = (id, typeId, kind, payload, extra) => ({ id, typeId, kind, createdAt: 0, updatedAt: 0,
  [kind]: payload, ...extra });
const photo = (id, [width, height], altText, caption, placement) => res(id, 'photo', 'bitmap',
  { fileId: `${id}.jpg`, format: 'jpeg', width, height },
  { altText, ...(caption && { caption }), ...(placement && { placement }) });
const tbl = (id, tsv, w, caption, placement) => res(id, 'table', 'table',
  { model: tsvTable(tsv, w) }, { caption, ...(placement && { placement }) });
const WIDE = { position: 'here', span: 'page' };
const resources = [
  photo('meander', [1120, 853], t({ en: 'Aerial river meander.', es: 'Meandro desde el aire.' })),
  photo('director', [800, 1000], t({ en: 'Director on the bank.', es: 'Directora en la orilla.' }),
    t({ en: 'Inés Barrera, director', es: 'Inés Barrera, directora' })),
  photo('volunteers', [1200, 800], t({ en: 'Volunteers planting.', es: 'Voluntarios plantando.' })),
  photo('sample', [900, 900], t({ en: 'Water sample bottle.', es: 'Frasco de muestra.' }),
    t({ en: 'A monthly water sample at Fuentelsaz.', es: 'Muestra mensual en Fuentelsaz.' }),
    { width: 0.62, captionSide: 'inside' }),
  photo('kingfisher', [1050, 700], t({ en: 'Kingfisher on willow.', es: 'Martín pescador.' }),
    t({ en: 'A kingfisher on a willow at Valtierra, planted in 2019.',
      es: 'Un martín pescador en un sauce de Valtierra, plantado en 2019.' }), WIDE),
  res('banks', 'figure', 'svg', { fileId: 'banks.svg', width: 840, height: 560 }, {
    caption: t({ en: 'Restored (km): :swatch{color="blue40"} planned, :swatch{color="blue"} done.',
      es: 'Restaurada (km): :swatch{color="blue40"} prevista, :swatch{color="blue"} hecha.' }),
    altText: YEARS.map(([yr, done]) => `${yr}: ${done} km`).join(', ') }),
  res('euro', 'figure', 'svg', { fileId: 'euro.svg', width: 1740, height: 220 }, { placement: WIDE,
    caption: t({ en: 'Where each euro we spent went in 2025.', es: 'A qué fue cada euro.' }),
    altText: SPENT.map(([v, , , name]) => `${name}: ${v}`).join(', ') }),
  tbl('projects', projects, [5, 1.4, 1.6, 1.6], t({ en: 'The year’s projects.',
    es: 'Los proyectos del año.' }), WIDE),
  tbl('water', water, [3, 1.4, 1.4, 1.8], t({ en: 'Nitrate and oxygen at nine stations (mg/l).',
    es: 'Nitrato y oxígeno en nueve estaciones (mg/l).' }), WIDE),
  tbl('accounts', accounts, [4, 1.3, 1.3], t({ en: 'Income and spending (€ thousand).',
    es: 'Ingresos y gastos (miles de euros).' })),
];

await Promise.all([loadImage('meander.jpg', asset('meander-1120.jpg')),
  loadImage('director.jpg', asset('director-800.jpg')), loadSvg('banks.svg', chartArt()),
  loadImage('volunteers.jpg', asset('volunteers-1200.jpg')), loadSvg('euro.svg', euroArt()),
  loadImage('sample.jpg', asset('sample-900.jpg')),
  loadImage('kingfisher.jpg', asset('kingfisher-1050.jpg'))]);

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '700'], 'Source Sans 3': ['400', '700', '800'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Cauce Foundation · annual report in a fifth ink',
  es: 'Fundación Cauce · memoria anual con una quinta tinta' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, resourceBytes: imageBytes,
  profileBaseUrl: 'https://postext.dev/icc/' }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
