// ═══ Postext Cookbook · Nº 123 · A Japanese technical manual: kana, kanji and Latin ═══════════
// https://postext.dev/en/cookbook/japanese-technical-manual
// Code: MIT · Text: original (CC BY 4.0) · Pictures: drawn in code
// Fonts: Noto Serif JP, Noto Sans JP, BIZ UDGothic (SIL OFL 1.1) · Needs postext ≥ 1.137.9
import { buildDocument, withLoadedFonts, renderPageToCanvas, defaultResourceTypes,
  parseTSV, registerResourceImage, inlineSvgFonts } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the frame; the chapter is Japanese in both
const RECIPE = 'japanese-technical-manual';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#1d2327', teal: '#0e5a6e', tint: '#e7f0f2', rule: '#b9c6cc',
  muted: '#5b666d', paper: '#ffffff' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.teal })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [MINCHO, GOTHIC, CODE] = ['Noto Serif JP', 'Noto Sans JP', 'BIZ UDGothic'];
const [BODY, PITCH, CHARS, LINES] = [9, 16, 36, 29]; // 9 pt on 16 pt; 36 × 29 grid
const MEASURE = CHARS * BODY * 25.4 / 72; // mm: 114.3

// #region answer: Japanese rules from the tag, written out; the quarter-em Latin space
// locale 'ja' turns on JLReq composition: strictest kinsoku, full-width yakumono squeezed
// where two meet (」、 takes one em), hanging 、。 only when needed, 「 in the indent's
// second half. The values below are the ones 'auto' picks for 'ja', spelled out to be seen.
const cjk = {
  lineBreak: 'ja-very-strict', // no line starts with ー, small kana, 々, 」、。？・ or ：
  punctuationWidth: 'fullwidth', // 、。「」 keep their em inside the line (JLReq §3.1.2)
  hangingPunctuation: 'allow', // 、。 hang only when the line would otherwise break before them
  paragraphStartBracket: 'half', // 「 at a paragraph start sits in the indent's second half
  latinSpacing: em(0.25), // 四分アキ between kana or kanji and Latin letters or digits
  grid: { enabled: true, charsPerLine: CHARS, linesPerPage: LINES }, // whole ems, whole lines
};
const bodyText = {
  fontFamily: MINCHO, fontSize: pt(BODY), lineHeight: pt(PITCH), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'justify', firstLineIndent: em(1), indentAfterHeading: true, // 1 字下げ
  referenceBold: false, hyphenation: { enabled: false }, avoidRunts: true,
  shortListSplit: 'avoid', shortListMaxItems: 4, // keep the four forms in one piece
};
// #endregion

// #region listing: a fenced block is a code listing in a tinted box
// A ``` fence sets line by line in codeStyle's monospaced face (which carries kana and kanji,
// so full-width characters take two cells); inline `code` uses the same face in the accent.
const codeStyle = {
  fontFamily: CODE, fontSize: pt(8), lineHeight: pt(12), color: col('ink'),
  background: col('tint'), snapToGrid: false, highlight: 'none', // one ink, as in print
  padding: { top: mm(2.5), right: mm(4), bottom: mm(3), left: mm(4) },
  marginTop: mm(2), marginBottom: mm(2),
  titleStyle: { fontFamily: CODE, fontSize: pt(7), fontWeight: 400, color: col('teal') },
  inline: { fontSize: pt(8.5), color: col('teal') },
};
// #endregion

// #region opener: a tinted band, the chapter number large in the accent, the title under it
const band = (h) => ({ kind: 'box', id: 'band', reserve: false,
  style: { backgroundColor: col('tint') }, placement: { anchor: { to: 'page', edge: 'top-left' },
    size: { width: 'fill', height: mm(h) } } });
const label = (id, content, size, c, placement, extra) => ({ kind: 'text', id, content,
  fontFamily: GOTHIC, fontSize: pt(size), fontWeight: 700, color: col(c), align: 'left',
  placement, ...extra });
const opener = { enabled: true, minHeight: pt(PITCH * 10), slot: { elements: [ // text: line 11
  band(74),
  label('kicker', 'CHAPTER', 8, 'teal', { anchor: { to: 'container', edge: 'top-left' } },
    { letterSpacing: pt(1.6) }),
  label('number', '{numberDecimal}', 64, 'teal',
    { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(1) } }, { lineHeight: 1 }),
  label('title', '{titleText}', 20, 'ink', { anchor: { to: '#number', edge: 'below' },
    offset: { y: mm(5) }, size: { width: mm(MEASURE) } }, { overflow: 'wrap' }),
] } };
// #endregion

// Running heads: book on verso, chapter on recto, folios outside (aligned to the measure).
const head = (id, content, parity, edge, x, extra) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: GOTHIC, fontSize: pt(7.5), color: col('muted'),
  align: edge.endsWith('left') ? 'left' : 'right',
  placement: { anchor: { to: 'container', edge }, offset: { x: mm(x), y: mm(13) } }, ...extra });
const folio = { fontWeight: 700, color: col('teal') };
const header = { elements: [
  head('v-folio', '{pageNumber}', 'even', 'top-left', 0, folio),
  head('v-title', '{title}', 'even', 'top-left', 8),
  head('r-title', '{chapterNumber}　{chapterTitle}', 'odd', 'top-right', -8),
  head('r-folio', '{pageNumber}', 'odd', 'top-right', 0, folio)] };

// Screen edition (htmlViewer.overrides): continuous flow without fixed grid or print heads.
const screen = {
  page: { margins: { top: mm(14), bottom: mm(14), left: mm(14), right: mm(14), mirror: false } },
  cjk: { grid: { enabled: false } }, header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [
    { level: 1, breakBefore: { enabled: false }, advancedDesign: { enabled: true, minHeight: mm(30),
      slot: { elements: [band(40),
        { ...opener.slot.elements[1], content: 'CHAPTER {numberDecimal}' },
        { ...opener.slot.elements[3], placement: { anchor: { to: '#kicker', edge: 'below' },
          offset: { y: mm(3) }, size: { width: 'fill' } } }] } } },
    { level: 2, lineSpan: 0, marginTop: pt(20), marginBottom: pt(8) }] },
};

const config = {
  locale: 'ja', // written out, never LANG (gotcha: ja-locale-tag)
  resourceTypes: defaultResourceTypes('ja'), // 図 and 表, numbered by chapter: 図3-1
  colorPalette, layout: { layoutType: 'single' }, cjk, bodyText, codeStyle, header,
  page: { sizePreset: 'custom', width: mm(148), height: mm(210), dpi: 150, // A5
    margins: { top: mm(23), bottom: mm(19), left: mm(17), right: mm(14), mirror: true } },
  headings: { fontFamily: GOTHIC, fontWeight: 700, color: col('ink'),
    balancing: { enabled: false }, levels: [
    { level: 1, numberingTemplate: '第{1}章', breakBefore: { enabled: true, parity: 'odd' },
      advancedDesign: opener },
    { level: 2, numberingTemplate: '{1}.{2}', numberSeparator: '　', fontSize: pt(11),
      lineSpan: 3 }] }, // 3行取り: three body lines so the grid holds across headings
  // #region notes: only their size and colour; placement and numbering are the 'ja' defaults
  footnotes: { fontSize: pt(7.5), lineHeight: pt(12), color: col('ink'),
    separator: { color: col('rule') } }, // at the column foot, 1 on each page, superscript
  links: { print: 'inline', urlDisplay: 'short' }, // prints address in (), drops https://
  // #endregion
  unorderedLists: { bulletChar: '・', color: col('teal'), fontWeight: 400, marginTop: pt(0),
    marginBottom: pt(0) },
  calloutStyles: [{ id: 'point', backgroundEnabled: false, marginTop: pt(PITCH),
    marginBottom: pt(PITCH), padding: { top: mm(0), right: mm(0), bottom: mm(0), left: mm(5) },
    stripe: { enabled: true, side: 'left', width: pt(3), color: col('teal') },
    titleStyle: { fontFamily: GOTHIC, fontSize: pt(8), fontWeight: 700, color: col('teal') },
    body: { fontFamily: GOTHIC, fontSize: pt(BODY), lineHeight: pt(PITCH), color: col('ink'),
      firstLineIndent: pt(0), textAlign: 'justify' } }],
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    headerBackground: col('teal'), headerColor: col('paper'), headerFontFamily: GOTHIC,
    bodyFontFamily: MINCHO, bodyFontSize: pt(8), bodyColor: col('ink'), cellPadding: mm(1.2) },
  captionStyle: { fontFamily: GOTHIC, fontSize: pt(8), color: col('ink'), labelBold: true,
    labelColor: col('teal') },
  paragraphStyles: [
    { id: 'lead', fontFamily: GOTHIC, fontSize: pt(BODY), lineHeight: pt(PITCH), color: col('ink'),
      firstLineIndent: pt(0), marginBottom: pt(PITCH) },
    { id: 'colophon', fontFamily: GOTHIC, fontSize: pt(6.5), lineHeight: pt(9), color: col('muted'),
      firstLineIndent: pt(0), textAlign: 'left', marginTop: pt(PITCH) }],
  footer: { elements: [label('drop-folio', '{pageNumber}', 7.5, 'teal',
    { anchor: { to: 'container', edge: 'bottom' }, offset: { y: mm(-10) } },
    { pages: 'opener', align: 'center' })] },
  htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md: the same Japanese chapter in both

// #region resources: the table of forms, and the bytes of が drawn in code
const FORMS = `入力\tNFC\tNFD\tNFKC
が（U+304C）\tU+304C\tU+304B U+3099\tU+304C
ｶﾞ（U+FF76 U+FF9E）\tそのまま\tそのまま\tガ（U+30AC）
ＡＢＣ（全角）\tそのまま\tそのまま\tABC
①\tそのまま\tそのまま\t1
㍻\tそのまま\tそのまま\t平成`;
const resources = [
  { id: 'tbl:forms', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
    placement: { position: 'here' },
    caption: '日本語の文字と四つの正規化形式（NFKDは、NFKCで合成された文字を分解した形になる）',
    table: { model: { ...parseTSV(FORMS), headerRowCount: 1, columnWidths: [34, 18, 26, 22] } } },
  { id: 'fig:bytes', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
    placement: { position: 'here' },
    caption: '「が」の二つの表し方。上段が符号位置、下段がUTF-8のバイト列',
    altText: 'が as U+304C (3 UTF-8 bytes E3 81 8C) and as U+304B + U+3099 (6 bytes).',
    svg: { fileId: 'bytes.svg', width: 1175, height: 400 } }];
// #endregion

function bytesArt() {
  const p = palette;
  const css = `text{font-family:"${CODE}";font-size:3.2px;text-anchor:middle;fill:${p.ink}}`
    + `.s{font-size:3.6px;fill:${p.teal}}.m{font-size:3.6px;fill:${p.muted}}`;
  const box = (x, y, w, f, s, t) => `<rect x="${x}" y="${y}" width="${w}" height="7" fill="${p[f]}"`
    + ` stroke="${p[s]}" stroke-width=".3"/><text x="${x + w / 2}" y="${y + 4.6}">${t}</text>`;
  const row = (y, lbl, pts, bs) => `<text x="14" y="${y + 9}" class="s">${lbl}</text>`
    + pts.map((q, i) => box(26 + i * 31, y, 30, 'tint', 'teal', q)).join('')
    + bs.map((b, i) => box(26 + i * 10 + (i > 2 ? 1 : 0), y + 9, 9.5, 'paper', 'rule', b)).join('')
    + `<text x="103" y="${y + 9}" class="m">${bs.length} bytes</text>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1175" height="400" viewBox="0 0 117.5 40">`
    + `<style>${css}</style>${row(3, 'NFC', ['U+304C'], ['E3', '81', '8C'])}`
    + `${row(22, 'NFD', ['U+304B', 'U+3099'], ['E3', '81', '8B', 'E3', '82', '99'])}</svg>`;
}

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Noto Serif JP': ['400'], 'Noto Sans JP': ['400', '700'], 'BIZ UDGothic': ['400'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const all = (re) => (markdown.match(re) ?? []).join('');
const gothic = `${all(/^#+ .*$/gm)}${all(/:::(?:paragraphs|callout)[\s\S]*?\n:::/g)}`
  + `${resources.map((r) => r.caption).join('')}入力NFCDK第章実践日本語テキスト処理CHAPTER0123456789`;
await loadFonts(FONTS, markdown); // gotcha: cjk-fonts-slices
await Promise.all([loadCjkFonts({ [MINCHO]: FONTS[MINCHO] }, `${markdown}${FORMS}`),
  loadCjkFonts({ [GOTHIC]: FONTS[GOTHIC] }, gothic),
  loadCjkFonts({ [CODE]: FONTS[CODE] }, all(/^```[\s\S]*?^```$|`[^`\n]+`/gm))]);
await loadSvg('bytes.svg', bytesArt());
const doc = await withLoadedFonts(() => buildDocument({ markdown, resources,
  continuation: { pageIndexOffset: 40, pageNumbering: { startAt: 41 }, headings: { h1: 2 } } },
  config), { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'Japanese technical manual', es: 'Manual técnico japonés' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: cjkPdfProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images cjk
