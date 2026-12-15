// ═══ Postext Cookbook · Nº 125 · A Japanese research paper cited to SIST 02 ═══════════
// https://postext.dev/en/cookbook/sist02-research-paper
// Code: MIT · Text: original (CC BY 4.0) · Pictures: drawn in code
// Fonts: Noto Serif JP, Noto Sans JP, Shippori Mincho B1 (SIL OFL 1.1) · Needs postext ≥ 1.137.9
import {
  buildDocument, withLoadedFonts, renderPageToCanvas, registerCitationEngine, defaultResourceTypes,
  parseTSV, registerResourceImage, inlineSvgFonts,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
import { createCiteprocEngine, STYLES, LOCALES } from 'https://esm.sh/postext-citeproc';

const LANG = 'en'; // @lang: the language of the frame; the paper is Japanese in both
const RECIPE = 'sist02-research-paper';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: black text, one deep green for the journal, its rules and its labels
const palette = {
  ink: '#1b1d1c', green: '#1f5a46', tint: '#f3f7f5', mist: '#cfe0d8', rule: '#a7b3ad',
  muted: '#5d6662', paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.green })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
// #endregion
const [MINCHO, GOTHIC, TITLE] = ['Noto Serif JP', 'Noto Sans JP', 'Shippori Mincho B1'];
const [BODY, PITCH, CHARS, LINES, PT, INK] = [9, 15.5, 25, 45, 25.4 / 72, col('ink')];
const AREA = (2 * CHARS + 2) * BODY * PT; // mm: two columns + 2-em gutter, 165.1
const MARGIN_X = (210 - AREA) / 2; // mm: horizontal margin of the centred character grid

// #region answer: SIST 02 in Japanese: numbered citations, the list under 参考文献
// Register the engine once, before the first build. SIST 02, the standard Japanese science
// and technology journals cite to, numbers works in the order they are first cited; the
// ja-JP locale writes the list's words and joins authors with と and ほか. The document's
// own locale 'ja' gives the notes their Japanese defaults: at the foot of the column,
// numbered per page, a superscript marker and a rule a third of the column.
registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
const citations = {
  style: 'sist02',
  locale: 'ja-JP',
  hyphenateNames: false, // keep Western author surnames intact at line ends
  bibliography: { fontSize: em(8 / BODY), lineHeight: pt(13), entrySpacing: pt(1.5),
    labelWidth: em(2.2) }, // turnovers under the text of the entry, past the (n)
};
const footnotes = { fontSize: pt(7.5), lineHeight: pt(11.5), color: col('ink'),
  separator: { color: col('rule') } }; // placement, numbering and marker: the 'ja' defaults
// #endregion

// #region masthead: the journal, the paper's kind, its title and English title on a band
const [JOURNAL, ISSUE] = ['活字と組版の研究', '第12巻 第2号（2026）'];
const makeMasthead = (w, bandH, bx, titlePt, minH, top = 13, kindY = 27) => {
  const TL = { to: 'page', edge: 'top-left' };
  const at = (to, edge, y, x = 0) => ({ anchor: { to, edge },
    offset: { x: mm(x), y: mm(y) }, size: { width: mm(w) } });
  const tx = (id, content, fontFamily, s, c, pl, ex) => ({ kind: 'text', id, content, fontFamily,
    fontSize: pt(s), color: col(c), align: 'center', overflow: 'wrap', placement: pl, ...ex });
  return { enabled: true, minHeight: minH, slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('green') },
      placement: { anchor: TL, size: { width: 'fill', height: mm(bandH) } } },
    { kind: 'rule', id: 'band-rule', thickness: pt(1), color: col('mist'),
      placement: { anchor: TL, offset: { y: mm(bandH) }, size: { width: 'fill' } } },
    tx('journal', JOURNAL, GOTHIC, 13, 'paper', at('page', 'top-left', top, bx),
      { fontWeight: 700, align: 'left', letterSpacing: pt(2) }),
    tx('issue', ISSUE, GOTHIC, 8, 'mist', at('page', 'top-left', top + 1.5, bx),
      { align: 'right' }),
    tx('kind', '{attr.kind}', GOTHIC, 8, 'mist', at('page', 'top-left', kindY, bx),
      { fontWeight: 700, letterSpacing: pt(2) }),
    tx('title', '{titleText}', TITLE, titlePt, 'paper', at('#kind', 'below', 3),
      { fontWeight: 700, lineHeight: 1.45 }),
    tx('english', '{attr.english}', MINCHO, 8.5, 'mist', at('#title', 'below', 3)),
    tx('author', '{attr.authors}', MINCHO, 11, 'ink', at('#band', 'below', 7.5, bx)),
    tx('affiliation', '{attr.affiliation}', MINCHO, 8, 'muted', at('#author', 'below', 1.5)),
  ] } };
};
const masthead = makeMasthead(AREA, 78, MARGIN_X, 20, pt(14 * PITCH));
// #endregion

// #region abstract: across both columns, its labels in gothic the colour of the journal
const calloutStyles = [{ id: 'abstract', span: 'page', backgroundEnabled: false,
  stripe: { enabled: true, side: 'top', width: pt(1.5), color: col('green') },
  padding: { top: mm(2.5), bottom: mm(2.5), left: em(2), right: em(2) }, marginTop: pt(0),
  marginBottom: pt(PITCH), body: { fontFamily: MINCHO, fontSize: pt(8.5), lineHeight: pt(14),
    firstLineIndent: pt(0), textAlign: 'justify' } }];
const chipStyles = [{ id: 'label', fontFamily: GOTHIC, bold: true, color: col('green'),
  backgroundEnabled: false, borderWidth: pt(0), paddingX: em(0), gap: em(1) }];
// #endregion

// Running heads on body pages: journal on the verso, author on the recto, over a hairline.
const head = (id, content, parity, edge, x, ex) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: GOTHIC, fontSize: pt(7.5), color: col('muted'), overflow: 'clip',
  align: edge, placement: { anchor: { to: 'page', edge: `top-${edge}` },
    offset: { x: mm(x), y: mm(14) } }, ...ex });
const folio = { fontWeight: 700, color: col('green') };
const header = { elements: [
  head('v-folio', '{pageNumber}', 'even', 'left', MARGIN_X, folio),
  head('v-head', `${JOURNAL}　第12巻 第2号`, 'even', 'left', MARGIN_X + 9),
  head('r-head', '森川：号数活字の三つの系列', 'odd', 'right', -(MARGIN_X + 9)),
  head('r-folio', '{pageNumber}', 'odd', 'right', -MARGIN_X, folio),
  { kind: 'rule', id: 'rule', pages: 'body', thickness: pt(0.5), color: col('rule'), placement: {
    anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(MARGIN_X), y: mm(18.5) },
    size: { width: mm(AREA) } } },
] };

// Screen edition (htmlViewer.overrides): continuous flow without print grid or running heads.
const REFS = { id: 'references', numbered: false };
const screen = {
  page: { margins: { top: mm(14), bottom: mm(14) } }, cjk: { grid: { enabled: false } },
  header: { elements: [] }, bodyText: { fontSize: pt(10.5), lineHeight: pt(18) },
  citations: { bibliography: { fontSize: em(9 / 10.5), lineHeight: pt(15), entrySpacing: pt(2.5),
    labelWidth: em(2.2) } },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false } }, { level: 2,
    numberingTemplate: '{2}.', numberSeparator: '　', fontSize: pt(12), lineHeight: pt(20),
    marginTop: pt(16), marginBottom: pt(4) }] },
  headingStyles: [{ id: 'article', numbered: false, span: 'page',
    advancedDesign: makeMasthead(137, 64, 14, 17, mm(73), 9, 20) }, REFS],
  calloutStyles: [{ ...calloutStyles[0], marginBottom: pt(14), padding: { top: mm(3),
    bottom: mm(3), left: em(1.2), right: em(1.2) }, body: { ...calloutStyles[0].body,
    fontSize: pt(9.5), lineHeight: pt(16.5) } }],
  paragraphStyles: [{ id: 'colophon', fontFamily: GOTHIC, fontSize: pt(8), lineHeight: pt(12.5),
    color: col('muted'), firstLineIndent: pt(0), textAlign: 'left', marginTop: pt(14) }],
};

const config = {
  locale: 'ja', // written out, never LANG (gotcha: ja-locale-tag)
  resourceTypes: defaultResourceTypes('ja').map((r) => ({ ...r, numberingTemplate: '{n}' })),
  colorPalette, citations, footnotes, calloutStyles, chipStyles, header, footer: { elements: [] },
  page: { width: mm(210), height: mm(297), dpi: 150, backgroundColor: col('paper'), // A4
    pageNumbering: { startAt: 23 },
    margins: { top: mm(24), bottom: mm(20), left: mm(18), right: mm(18), mirror: true } },
  layout: { layoutType: 'double', gutterWidth: pt(2 * BODY) },
  cjk: { grid: { enabled: true, charsPerLine: CHARS, linesPerPage: LINES } },
  bodyText: { fontFamily: MINCHO, fontSize: pt(BODY), lineHeight: pt(PITCH), color: INK,
    boldColor: INK, italicColor: INK, referenceColor: INK, referenceBold: false,
    textAlign: 'justify', firstLineIndent: em(1), indentAfterHeading: true },
  headings: { fontFamily: GOTHIC, fontWeight: 700, color: INK, balancing: { enabled: true },
    levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }, { level: 2,
      numberingTemplate: '{2}.', numberSeparator: '　', fontSize: pt(10), lineSpan: 2 }] },
  headingStyles: [{ id: 'article', numbered: false, span: 'page', advancedDesign: masthead }, REFS],
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    figureStyle: 'lining-tabular', headerBackground: col('green'), headerColor: col('paper'),
    headerFontFamily: GOTHIC, bodyFontFamily: MINCHO, bodyFontSize: pt(8), bodyColor: INK,
    bodyAlternateBackgroundEnabled: true, bodyAlternateBackground: col('tint'),
    cellPadding: mm(1.1) },
  captionStyle: { fontFamily: GOTHIC, fontSize: pt(7.5), color: INK, labelBold: true,
    labelColor: col('green') }, // 表1　…, the ja default
  paragraphStyles: [{ id: 'colophon', fontFamily: GOTHIC, fontSize: pt(6.5), lineHeight: pt(9),
    color: col('muted'), firstLineIndent: pt(0), textAlign: 'left', marginTop: pt(PITCH) }],
  htmlViewer: { overrides: screen },
  checks: { contentInConfig: { allow: [JOURNAL, ISSUE] } }, // the journal's furniture (#849)
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md: the same Japanese paper in both

// #region resources: the table of sizes, and the three series drawn to scale
const SIZES = ['号数\t旧号数（pt）\t新号数（pt）\t系列', '初号\t42\t42\t初号系',
  '一号\t27.5\t26.25\t一号系', '二号\t21\t21\t初号系', '三号\t16\t15.75\t三号系',
  '四号\t13.75\t13.125\t一号系', '五号\t10.5\t10.5\t初号系', '六号\t8\t7.875\t三号系',
  '七号\t5.25\t5.25\t初号系', '八号\t4\t3.9375\t三号系'].join('\n');
const sizesT = parseTSV(SIZES);
for (const r of sizesT.rows) [r[1].align, r[2].align, r[3].align] = ['right', 'right', 'center'];
const SERIES = [[42, 21, 10.5, 5.25], [27.5, 13.75], [16, 8, 4]]; // old values, pt
const resources = [
  { id: 'tbl:sizes', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
    placement: { position: 'here' }, caption: '号数活字の大きさ。新号数はJIS Z 8305（1962）による',
    table: { model: { ...sizesT, headerRowCount: 1, columnWidths: [16, 28, 28, 28] } } },
  { id: 'fig:series', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
    placement: { position: 'here' },
    caption: '号数活字の三つの系列。上から初号系、一号系、三号系。正方形は旧号数の大きさを実寸で示す',
    altText: 'Three rows of squares drawn to scale: 42, 21, 10.5 and 5.25 pt; 27.5 and 13.75 pt; '
      + '16, 8 and 4 pt. Each square is half the one before it.',
    svg: { fileId: 'series.svg', width: 790, height: 550 } },
];
// #endregion

// #region art: squares at their size in points; the labels name the gothic, loadSvg embeds it
const LABELS = `text{font-family:"${GOTHIC}";font-size:2.3px;text-anchor:middle}.s{font-size:2px}`
  + `text{fill:${palette.muted}}.b{font-weight:700;fill:${palette.green};text-anchor:start}`;
function seriesArt() {
  const [cols, bases, tags] = [[12, 33, 49, 62], [24.5, 39.8, 50.2], ['I', 'II', 'III']];
  const ln = (x1, y1, x2, y2, c, w) => `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" `
    + `stroke="${palette[c]}" stroke-width="${w}"/>`;
  const hdr = ['1', '1/2', '1/4', '1/8']
    .map((t, i) => `<text class="b s" x="${cols[i]}" y="5.1">${t}</text>`).join('');
  const rows = SERIES.map((row, r) => `<text class="b" x="3" y="${bases[r] - .8}">${tags[r]}</text>`
    + ln(10, bases[r], 76, bases[r], 'rule', 0.18) + row.map((size, c) => {
      const [s, x] = [size * PT, cols[c]];
      return `<rect x="${x}" y="${bases[r] - s}" width="${s}" height="${s}" fill="${palette.mist}" `
        + `stroke="${palette.green}" stroke-width=".28"/>`
        + `<text x="${x + s / 2}" y="${bases[r] + 3}">${size}</text>`;
    }).join('')).join('');
  const scale = ln(64, 49, 74, 49, 'green', 0.35) + ln(64, 48, 64, 50, 'green', 0.3)
    + ln(74, 48, 74, 50, 'green', 0.3) + '<text class="s" x="69" y="52.8">10 mm</text>';
  return `<svg xmlns="http://www.w3.org/2000/svg" width="790" height="550" viewBox="0 0 79 55">`
    + `<style>${LABELS}</style><rect width="79" height="55" fill="${palette.tint}"/>`
    + `${ln(0, 0.2, 79, 0.2, 'rule', 0.3)}${ln(0, 54.8, 79, 54.8, 'rule', 0.3)}`
    + `${ln(3, 7.2, 76, 7.2, 'rule', 0.2)}<text class="s" x="3" y="5.1" `
    + `style="text-anchor:start">pt</text>${hdr}${rows}${scale}</svg>`;
}
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Noto Serif JP': ['400'], 'Noto Sans JP': ['400', '700'],
  'Shippori Mincho B1': ['700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const all = (re) => (markdown.match(re) ?? []).join(''); // gotcha: cjk-fonts-slices
const gothic = `${all(/^#+ .*$/gm)}${all(/:chip\[[^\]]*\]/g)}${SIZES}`
  + `${resources.map((r) => r.caption).join('')}${JOURNAL}${ISSUE}森川：三つの系列0123456789`;
await loadFonts(FONTS, markdown);
await Promise.all([loadCjkFonts({ [MINCHO]: ['400'] }, `${markdown}${SIZES}ほかと編巻号頁`),
  loadCjkFonts({ [GOTHIC]: ['400', '700'] }, gothic),
  loadCjkFonts({ [TITLE]: ['700'] }, all(/^# .*$/gm))]);
await loadSvg('series.svg', seriesArt());
const doc = await withLoadedFonts(() => buildDocument({ markdown, resources }, config),
  { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'A Japanese paper cited to SIST 02',
  es: 'Un artículo japonés citado según SIST 02' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: cjkPdfProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images cjk
