// ═══ Postext Cookbook · Nº 207 · A section of a Russian physics textbook ═════════════════
// https://postext.dev/en/cookbook/russian-physics-textbook
// Code: MIT · Text: original (CC BY 4.0) · Diagram: drawn in code (CC BY 4.0)
// Fonts: PT Serif, Golos Text (SIL OFL 1.1) · Needs postext ≥ 1.139.1
import { buildDocumentWithFonts, renderPageToCanvas, registerResourceImage, initMathEngine,
  renderMath, defaultResourceTypes } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the colophon ('en' | 'es' | 'ru'); the page is Russian
const RECIPE = 'russian-physics-textbook';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Two inks on white, as a school press prints them: a blue for what is learnt, a brick red for
// what is asked.
const palette = {
  ink: '#1d2126', blue: '#1c4c86', mist: '#e8eef6', brick: '#b03a2a',
  sand: '#f6efe6', rule: '#bcc8d6', muted: '#586370', paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.blue })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['PT Serif', 'Golos Text']; // both with Cyrillic
const [BODY, LEAD] = [10, 13.6]; // pt
const [TOP, BOTTOM, INNER, OUTER] = [20, 19, 16, 18]; // mm, on a 145 × 215 page (111 mm measure)
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const sans = (size, weight, color, extra = {}) => ({ fontFamily: SANS, fontSize: pt(size),
  fontWeight: weight, color: col(color), ...extra });

// #region answer: one Russian locale: patterns, ties, notes by page, Рис. and Таблица
// locale 'ru' hyphenates by the Russian patterns, keeps a short preposition with its word and a
// number with its unit (9,8 м/с², 0,4 кг), counts the notes again on every page and indents
// them, and gives the resource types Рис. and Таблица.
const LOCALE = 'ru';
// A figure is «Рис. 1. …» under the drawing. A table has «Таблица 1» at the right on a line of
// its own and its title centred under it, which is how defaultResourceTypes('ru') comes. Both
// count through the book here ({n}, no chapter), and a reference in a sentence is «рис. 1».
const resourceTypes = [
  ...defaultResourceTypes(LOCALE).map((type) => ({ ...type, numberingTemplate: '{n}',
    resetOn: 'never' })),
  // «Дано | Решение» is a table without label or title.
  { id: 'given', name: 'Решение', shortLabel: '', captionPrefix: '', numberingTemplate: '{n}',
    resetOn: 'never', counterFormat: 'decimal', defaultPlacement: { position: 'here' } },
];
// Lists count 1) 2) and, inside, а) б) в): the Cyrillic series leaves out ё й ъ ы ь.
const orderedLists = { color: col('ink'), fontWeight: 400, separator: ')', marginTop: pt(0),
  marginBottom: pt(0), indent: em(1.5), separatorColor: col('brick'), levels: [
    { level: 1, numberFormat: 'decimal', separator: ')', color: col('brick'), fontWeight: 700 },
    { level: 2, numberFormat: 'lower-russian', separator: ')', color: col('brick') },
  ] };
// MathJax knows the operators of the Russian school: \tg, \ctg, \arctg. The decimal comma is
// written {,}: 9{,}8 sets without the space a comma takes in a list.
await initMathEngine();
const math = { fontSizeScale: 1.1, marginTop: em(0.7), marginBottom: em(0.7),
  keepWithLeadIn: true, indentAfterDisplay: true }; // PT Serif's x-height is 0.5 em, TeX's 0.44
// #endregion

// #region headings: «§ 14» in a blue tab, then subheads without numbers
// # Тело на наклонной плоскости {startAt=14 kicker="…"}: a section (параграф) is the H1.
const opener = [
  { kind: 'box', id: 'tab', style: { backgroundColor: col('blue') },
    placement: { ...at('page', 'top-left', 0, 0), size: { width: mm(INNER + 25),
      height: mm(TOP + 17) } } },
  { kind: 'text', id: 'number', content: '{number}', align: 'left', ...sans(27, 700, 'paper'),
    placement: at('container', 'top-left', 0, 3.5) },
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', align: 'left',
    ...sans(7.8, 500, 'muted'), placement: at('container', 'top-left', 31, -7) },
  { kind: 'text', id: 'title', content: '{titleText}', align: 'left', overflow: 'wrap',
    ...sans(21, 700, 'ink', { lineHeight: 1.12 }),
    placement: { ...at('container', 'top-left', 31, 0), size: { width: 'fill' } } },
];
const paragraph = { level: 1, numberingTemplate: '§ {1}', marginBottom: pt(0),
  advancedDesign: { enabled: true, minHeight: pt(5 * LEAD), slot: { elements: opener } } };
const subhead = { level: 2, numberingTemplate: '', fontFamily: SANS, fontWeight: 600,
  fontSize: pt(11.5), lineHeight: pt(LEAD), color: col('blue'), marginTop: pt(LEAD * 1.3),
  marginBottom: pt(LEAD * 0.5) };
// ## Вопросы {style="plain"}: what the pupil does, in red.
const headingStyles = [{ id: 'plain', color: col('brick') }];
// #endregion

// #region boxes: the rule on a tint behind a blue stripe, the problem behind a red one
const title = (color) => sans(8.2, 700, color, { gap: mm(1) });
const box = { body: { firstLineIndent: pt(0) }, marginTop: pt(LEAD / 2),
  marginBottom: pt(LEAD / 2) };
const calloutStyles = [
  { id: 'rule', ...box, background: col('mist'), backgroundEnabled: true, titleStyle: title('blue'),
    stripe: { enabled: true, width: pt(3), color: col('blue') },
    padding: { top: mm(3), right: mm(4), bottom: mm(2), left: mm(5) } },
  { id: 'problem', ...box, backgroundEnabled: false, titleStyle: title('brick'),
    stripe: { enabled: true, width: pt(2), color: col('brick') },
    padding: { top: mm(0.5), right: mm(0), bottom: mm(0.5), left: mm(4) } },
];
// #endregion

const captionStyle = { ...sans(8.6, 400, 'ink'), gap: mm(2), align: 'center', labelBold: true,
  labelColor: col('blue'), note: { fontFamily: SANS, fontSize: pt(7.6), color: col('muted') } };
const tableStyle = { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
  headerBackground: col('mist'), headerColor: col('blue'), headerFontFamily: SANS,
  headerFontSize: pt(8.4), bodyFontFamily: SANS, bodyFontSize: pt(8.8), bodyColor: col('ink'),
  figureStyle: 'tabular', cellPadding: mm(1.3) };
const tableStyles = [{ id: 'given', rules: 'none', borders: false, bodyFontFamily: SERIF,
  bodyFontSize: pt(BODY), cellPadding: mm(2.6) }];

// Running heads: the book on the verso, the section on the recto; folios at the foot.
const small = (id, parity, content, edge, x) => ({ kind: 'text', id, parity, content, pages: 'body',
  align: parity === 'odd' ? 'right' : 'left', ...sans(7.6, 500, 'muted'),
  placement: at('page', edge, x, 11) });
const header = { elements: [
  small('verso', 'even', '{title}', 'top-left', OUTER),
  small('recto', 'odd', '{chapterNumber}. {chapterTitle}', 'top-right', -OUTER),
  { kind: 'rule', id: 'line', direction: 'horizontal', thickness: pt(0.5), color: col('rule'),
    pages: 'body', placement: { ...at('container', 'top', 0, 15.5), size: { width: 'fill' } } },
] };
const folio = (parity, edge, x) => ({ kind: 'text', id: `folio-${parity}`, parity,
  content: '{pageNumber}', ...sans(8.8, 700, 'blue'), placement: at('page', edge, x, -10) });
const footer = { elements: [folio('even', 'bottom-left', OUTER),
  folio('odd', 'bottom-right', -OUTER)] };

// Screen edition (htmlViewer.overrides): continuous flow, screen-fitted opener, no print chrome.
const screen = {
  page: { margins: { top: mm(14), bottom: mm(16) } },
  layout: { layoutType: 'single', fitFiguresToPage: true },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false },
    advancedDesign: { enabled: true, minHeight: pt(5 * LEAD), slot: { elements: [
      { ...opener[0], placement: { ...at('page', 'top-left'),
        size: { width: mm(39), height: mm(31) } } }, ...opener.slice(1),
    ] } } }] },
  header: { elements: [] }, footer: { elements: [] },
};

const config = {
  locale: LOCALE, // written out, never LANG: the page is Russian in every edition
  resourceTypes, colorPalette, math, headingStyles, calloutStyles, captionStyle, tableStyle,
  tableStyles, orderedLists, header, footer, htmlViewer: { overrides: screen },
  page: { sizePreset: '60x90/16', dpi: 150, pageNumbering: { startAt: 71 },
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(INNER), right: mm(OUTER),
      mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: SERIF, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    referenceBold: false, firstLineIndent: em(1.5), indentAfterHeading: true, // all indented
    avoidRunts: true, minWordSpacing: 0.8, maxWordSpacing: 1.5, maxJustifyTracking: 10 },
  headings: { fontFamily: SANS, color: col('ink'), levels: [paragraph, subhead] },
  footnotes: { fontFamily: SERIF, fontSize: pt(8.2), lineHeight: pt(10.8),
    separator: { enabled: true, width: 0.25, lineWidth: pt(0.5), color: col('muted') } },
  paragraphStyles: [{ id: 'colophon', ...sans(7, 400, 'muted'), lineHeight: pt(9.4),
    textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD),
    hyphenation: false }],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The section (content.text.<lang>.md), then the colophon in the edition's language.
const markdown = [/* @content:text */ '', /* @content */ ''].join('\n\n');

// #region figure: the three forces on a slope of 25°, lettered by MathJax
// An SVG drawn as an image cannot use the page's fonts, so its letters are MathJax paths.
// Millimetres; the slope falls to the right, along x.
const [FIG_W, FIG_H] = [104, 58];
const A = (25 * Math.PI) / 180, R = (x) => Math.round(x * 100) / 100;
function tex(markup, x, y, size = 4.6, color = 'ink') { // centred on (x, y)
  const [r, k] = [renderMath(markup, false, 100), size / 1000];
  return `<g transform="translate(${R(x - (r.viewBox.width * k) / 2)} ${R(y + size * 0.33)}) `
    + `scale(${k})" fill="${palette[color]}">`
    + `${r.paths.map((p) => `<path d="${p.d}"/>`).join('')}</g>`;
}
function arrow([x, y], angle, length, color, width = 0.7) { // angle in radians, y down
  const [c, s, head, half] = [Math.cos(angle), Math.sin(angle), 2.6, 0.95];
  const p = (u, v) => `${R(x + u * c - v * s)} ${R(y + u * s + v * c)}`;
  return `<path d="M${p(0, 0)}L${p(length - head + 0.2, 0)}" stroke="${palette[color]}" `
    + `stroke-width="${width}"/><path d="M${p(length, 0)}L${p(length - head, half)}`
    + `L${p(length - head, -half)}Z" fill="${palette[color]}"/>`;
}
function slope() {
  const foot = [96, 55], run = 88, base = [foot[0] - run, foot[1]];
  const top = [base[0], base[1] - run * Math.tan(A)];
  const along = (d, out = 0) => [foot[0] - d * Math.cos(A) + out * Math.sin(A),
    foot[1] - d * Math.sin(A) - out * Math.cos(A)]; // d up the slope from its foot
  const poly = (pts, fill, stroke, w) => `<polygon points="${pts.map((p) => p.map(R).join(','))
    .join(' ')}" fill="${fill}" stroke="${stroke}" stroke-width="${w}" stroke-linejoin="round"/>`;
  const [bw, bh, d] = [17, 11, 55]; // the body, and how far up the slope it stands
  const [C, mid] = [along(d, bh / 2), bh / 2];
  const ray = (d1, o1, d2, o2, dash = '') => { const [p, q] = [along(d1, o1), along(d2, o2)];
    return `<path d="M${p.map(R).join(' ')}L${q.map(R).join(' ')}" stroke="${palette.muted}" `
      + `stroke-width="0.3"${dash}/>`; };
  let s = poly([base, foot, top], palette.mist, palette.ink, 0.45)
    + poly([along(d - bw / 2), along(d + bw / 2), along(d + bw / 2, bh), along(d - bw / 2, bh)],
      '#cdd9e8', palette.blue, 0.45);
  // The axes through the centre of the body: x down the slope, y away from it.
  s += ray(d + 22, mid, d - 34, mid) + ray(d, mid - 23, d, mid + 24);
  s += arrow(along(d - 31, mid), A, 4.5, 'muted', 0.3)
    + arrow(along(d, mid + 22), A - Math.PI / 2, 4.5, 'muted', 0.3);
  // mg and its components, dashed to the axes.
  const [G, dash] = [23, ' stroke-dasharray="1.2 0.9"']; // mm of arrow for mg; N follows
  const tip = [C[0], C[1] + G];
  s += [along(d - G * Math.sin(A), mid), along(d, mid - G * Math.cos(A))].map((p) =>
    `<path d="M${tip.map(R).join(' ')}L${p.map(R).join(' ')}" `
    + `stroke="${palette.muted}" stroke-width="0.3"${dash}/>`).join('');
  s += arrow(C, Math.PI / 2, G, 'brick') + arrow(C, A - Math.PI / 2, G * Math.cos(A), 'brick')
    + arrow(C, A + Math.PI, 15, 'brick')
    + `<circle cx="${R(C[0])}" cy="${R(C[1])}" r="0.8" fill="${palette.ink}"/>`;
  // The angle at the foot, and the equal one between mg and the normal.
  const arc = (o, r, from, to) => `<path d="M${R(o[0] + r * Math.cos(from))} `
    + `${R(o[1] + r * Math.sin(from))}A${r} ${r} 0 0 1 ${R(o[0] + r * Math.cos(to))} `
    + `${R(o[1] + r * Math.sin(to))}" stroke="${palette.ink}" stroke-width="0.3"/>`;
  s += arc(foot, 14, Math.PI, Math.PI + A) + arc(C, 11, Math.PI / 2, Math.PI / 2 + A);
  s += tex('\\alpha', foot[0] - 17.5, foot[1] - 3.8)
    + tex('\\alpha', C[0] - 2.9, C[1] + 13.6, 4)
    + tex('m\\vec{g}', C[0] + 5.6, C[1] + G - 3.6, 4.6, 'brick')
    + tex('\\vec{N}', ...along(d - 4.6, mid + 18), 4.6, 'brick')
    + tex('\\vec{F}_{\\text{тр}}', ...along(d + 14, mid + 5), 4.6, 'brick')
    + tex('x', ...along(d - 33.5, mid + 3.6), 4.2) + tex('y', ...along(d + 3.4, mid + 25), 4.2);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${FIG_W * 10}" height="${FIG_H * 10}" `
    + `viewBox="0 0 ${FIG_W} ${FIG_H}" fill="none">${s}</svg>`;
}
// #endregion

// #region tables: the limiting angles, computed, and «Дано | Решение» as two cells
const cell = (content, extra = {}) => ({ content, align: 'center', ...extra });
const PAIRS = [['Сталь по льду', 0.02], ['Лыжи по снегу', 0.05], ['Сталь по стали', 0.15],
  ['Дерево по дереву', 0.25], ['Резина по мокрому асфальту', 0.4],
  ['Резина по сухому асфальту', 0.7]];
const angles = { headerRowCount: 1, columnWidths: [2.2, 1, 1.2], rows: [
  [cell('Материалы', { align: 'left', isHeader: true }), cell('$\\mu$', { isHeader: true }),
    cell('$\\alpha_0$', { isHeader: true })],
  ...PAIRS.map(([name, mu]) => [cell(name, { align: 'left' }), cell(String(mu).replace('.', ',')),
    cell(`${Math.round((Math.atan(mu) * 180) / Math.PI)}°`)]),
] };
const given = { columnWidths: [1, 2.9], rows: [[
  { content: ['**Дано:**', '$\\alpha = 30^\\circ$', '$\\mu = 0{,}25$', '$l = 2$ м',
    '$v_0 = 0$', '**Найти:** $a$, $v$'].join('\n'), background: col('sand'), verticalAlign: 'top' },
  { content: ['**Решение**',
    'Так как $\\tg\\alpha \\approx 0{,}58 > \\mu$, ящик скользит:',
    '$a = g\\,(\\sin\\alpha - \\mu\\cos\\alpha)$,',
    '$a = 9{,}8 \\cdot (0{,}5 - 0{,}25 \\cdot 0{,}87) \\approx 2{,}8$ м/с^2^.',
    'Начальная скорость равна нулю, $v^2 = 2al$:',
    '$v = \\sqrt{2al} = \\sqrt{2 \\cdot 2{,}8 \\cdot 2} \\approx 3{,}3$ м/с.'].join('\n'),
  verticalAlign: 'top' },
]] };
// #endregion

const resources = [
  { id: 'sily', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
    svg: { fileId: 'slope.svg', width: FIG_W * 10, height: FIG_H * 10 },
    placement: { position: 'here', width: 0.86, align: 'center' },
    caption: 'Силы, действующие на тело на наклонной плоскости',
    altText: 'Брусок на наклонной плоскости с углом альфа. Из центра бруска: mg отвесно вниз, '
      + 'N по нормали к плоскости, Fтр вверх вдоль неё; оси x (вниз вдоль плоскости) и y.' },
  { id: 'ugly', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
    table: { model: angles }, placement: { position: 'here' },
    caption: 'Коэффициенты трения и предельные углы',
    note: 'Углы вычислены по формуле $\\alpha_0 = \\arctg\\mu$ и округлены до градуса.' },
  { id: 'reshenie', typeId: 'given', kind: 'table', createdAt: 0, updatedAt: 0,
    table: { model: given, styleId: 'given' }, placement: { position: 'here' },
    altText: 'Краткая запись условия и решение задачи' },
];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'PT Serif': ['400', '400i', '700'], 'Golos Text': ['400', '500', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await loadSvg('slope.svg', slope());
const doc = await buildDocumentWithFonts({ markdown, resources }, config,
  kitCyrillicFonts(FONTS));
showPages(doc, { title: 'Физика. 9 класс · § 14' });
offerPdf(() => renderToPdf(doc, { fontProvider: cyrillicPdfProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`); // text in the Fontsource faces; formulas and the figure as vector paths

// @kit core fonts viewer pdf images cyrillic · the Cookbook inlines cookbook/_kit/*.js here
