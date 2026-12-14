// ═══ Postext Cookbook · Nº 081 · Dates and acronyms upright in vertical text ═══════
// https://postext.dev/en/cookbook/chinese-dates-upright
// Code: MIT · Text: 1912 documents, zh.wikisource (CC BY-SA 4.0); notes (CC BY 4.0)
// Fonts: Noto Serif TC, Noto Sans TC, LXGW WenKai TC (SIL OFL 1.1) · Needs postext ≥ 1.137.1
// Two founding documents of the Republic of China, 1912, set vertically as a reader.
import {
  buildDocument, withLoadedFonts, renderPageToCanvas, loadVerticalAlternates,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'chinese-dates-upright';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: ink, the vermilion of a seal, and the paper of a gazette
const palette = {
  ink: '#1e1a17', seal: '#b1291f', tint: '#f6dccf', muted: '#6d645b', paper: '#fffdf8',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'seal (defaults)', value: { hex: palette.seal, model: 'hex' } },
];
// #endregion
const [SONG, HEI, KAI] = ['Noto Serif TC', 'Noto Sans TC', 'LXGW WenKai TC']; // 宋/明, 黑, 楷
const [BODY, LEAD, CHARS] = [12, 21, 44]; // pt 小四, 0.75 em gap, 44 chars per line
const LINE = (CHARS * BODY * 25.4) / 72; // mm: line length, 186.3
const TRIM = { w: 184, h: 260 }, MARGIN = { top: 30, bottom: 22, side: 20 }; // 16开; 天头 > 地脚
// #region answer: vertical text where numbers of one or two digits stand upright
const layout = { layoutType: 'single', writingMode: 'vertical-rl' }; // binding 'auto': right
const cjk = {
  // 10月10日: each number of up to two digits stands upright in one cell (tate-chu-yoko);
  // 1912 and Sun Yat-sen stay on their side, as clreq sets long numbers and Latin words.
  uprightDigits: 2,
  // The type area in characters: 44 down each line, 19 lines to the page.
  grid: { enabled: true, charsPerLine: CHARS, linesPerPage: 19 },
};
// By hand, in the Markdown: 民國:tcy[115]年 puts three digits in one cell, :upright[ROC]
// stands each letter of an acronym upright, :sideways[…] turns any run with the line.
// #endregion

// #region opener: a vermilion band down the right edge, where each document begins
// The grid centres 44 characters (186.3 mm) between margins; the band's title starts at HEAD.
const HEAD = MARGIN.top + (TRIM.h - MARGIN.top - MARGIN.bottom - LINE) / 2;
const BAND = 42; // mm from the right trim edge: where a reader of vertical text starts
const onBand = { fontFamily: HEI, color: col('paper'), align: 'left', overflow: 'wrap' };
// In the flow of a vertical page x runs down the sheet and y leftward from its right edge.
const at = (x, y, extra = {}) => ({ anchor: { to: 'page', edge: 'top-left' },
  offset: { x: mm(x), y: mm(y) }, ...extra });
const bandText = (id, content, size, extra) => ({ kind: 'text', id, content, ...onBand,
  fontSize: pt(size), ...extra });
const opener = {
  enabled: true, minHeight: mm(BAND - 15), // past side margin (21.6 mm), 6 mm before the text
  slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('seal') },
      placement: { anchor: { to: 'bleed', edge: 'top-left' }, size: { height: mm(BAND) } } },
    bandText('title', '{titleText}', 34, { fontWeight: 700, lineHeight: 1.2,
      letterSpacing: pt(4), placement: at(HEAD, 8) }),
    bandText('latin', '{attr.latin}', 9, { lineHeight: 1.6, placement: at(HEAD, 25) }),
    // The date ends where the lines of text end: align 'right' is the foot of a vertical line.
    bandText('date', '{attr.date}', 13, { fontWeight: 500, lineHeight: 1.2, align: 'right',
      placement: at(HEAD, 24, { size: { width: mm(LINE) } }) }),
  ] },
};
// #endregion

// #region heads: fore-edge heads, the folio in Chinese numerals
const foreEdge = (id, content, edge, y) => ({
  kind: 'text', id, content, writingMode: 'vertical-rl', pages: 'body', align: 'left',
  fontFamily: HEI, fontSize: pt(9.6), color: col('muted'), overflow: 'clip',
  placement: { anchor: { to: 'outer', edge }, offset: { y: em(y) } },
});
const header = { elements: [
  foreEdge('head', '{chapterTitle}', 'top', 4), // four characters below the type area
  foreEdge('folio', '{pageNumber}', 'bottom', -5), // ends five characters above its foot
] };
// #endregion

// #region cover: the title page, a vermilion field inside a double rule
const frame = (id, inset, width) => ({ kind: 'box', id,
  style: { borderColor: col('tint'), borderWidth: pt(width) },
  placement: at(inset, inset, { size: { width: mm(TRIM.h - 2 * inset),
    height: mm(TRIM.w - 2 * inset) } }) });
const coverLine = (id, content, y, align) => bandText(id, content, 18, { fontWeight: 500,
  lineHeight: 1.2, align, placement: at(HEAD, y, { size: { width: mm(LINE) } }) });
const cover = {
  id: 'cover', numbered: false, toc: false, runningChapter: false,
  span: 'page', // a page-wide design is not cut at the foot of the column: the field bleeds
  header: { elements: [] }, footer: { elements: [] },
  advancedDesign: { enabled: true, slot: { elements: [
    { kind: 'box', id: 'field', style: { backgroundColor: col('seal') },
      placement: { anchor: { to: 'bleed', edge: 'top-left' }, size: { height: mm(TRIM.w) } } },
    frame('rule-outer', 11, 1.6), frame('rule-inner', 13, 0.5), // 文武線: thick, then thin
    bandText('title', '{titleText}', 56, { fontWeight: 700, lineHeight: 1.1,
      letterSpacing: pt(5.6), placement: at(HEAD, 26) }),
    bandText('latin', '{attr.latin}', 11, { lineHeight: 1.4, placement: at(HEAD, 51) }),
    coverLine('first', '臨時大總統宣言書', 104, 'left'),
    coverLine('first-date', '1912年1月1日', 104, 'right'),
    coverLine('second', '中華民國臨時約法', 118, 'left'),
    coverLine('second-date', '1912年3月11日', 118, 'right'),
  ] } },
};
// #endregion

const [ink, z] = [col('ink'), pt(0)];
const kai = { fontFamily: KAI, fontSize: pt(10.5), lineHeight: pt(LEAD), color: ink };
const paraStyles = [
  // 低二格: the editor's Kai, two body cells lower (pt: the Kai's own em is off the grid).
  { id: 'headnote', ...kai, indent: pt(2 * BODY), firstLineIndent: pt(2 * BODY),
    marginBottom: pt(LEAD) },
  { id: 'note', ...kai, firstLineIndent: z, hangingIndent: em(1) },
  { id: 'order', firstLineIndent: em(2), marginTop: z },
  { id: 'dateline', textAlign: 'left', indent: em(12), firstLineIndent: z },
  // The seal notice starts 22 cells down, a cell past the end of 大中華民國元年元旦.
  { id: 'seal', fontFamily: HEI, fontSize: pt(10.5), color: col('seal'), textAlign: 'left',
    indent: pt(22 * BODY), firstLineIndent: z },
  { id: 'article', firstLineIndent: z, hangingIndent: em(2) },
  { id: 'item', indent: em(2), firstLineIndent: z, hangingIndent: em(2) },
  { id: 'colophon', fontFamily: HEI, fontSize: pt(7.5), lineHeight: pt(LEAD), color: col('muted'),
    textAlign: 'left', firstLineIndent: z, marginTop: pt(LEAD) },
];
// Screen edition (htmlViewer.overrides): horizontal flow with compact container-fitted bands.
const sText = (id, content, size, x, y, extra, edge = 'top-left') => bandText(id, content, size,
  { placement: { anchor: { to: 'container', edge }, offset: { x: mm(x), y: mm(y) } }, ...extra });
const sBox = (h, els) => ({ enabled: true, minHeight: mm(h + 4), slot: { elements: [{ kind: 'box',
  id: 'band', style: { backgroundColor: col('seal') }, placement: { anchor: { to: 'container',
    edge: 'top-left' }, size: { width: 'fill', height: mm(h) } } }, ...els] } });
const m14 = mm(14);
const screen = {
  page: { margins: { top: m14, bottom: m14, left: m14, right: m14, mirror: false } },
  layout: { layoutType: 'single', writingMode: 'horizontal-tb' }, cjk: { grid: { enabled: false } },
  header: { elements: [] },
  headingStyles: [{ ...cover, span: 'column', advancedDesign: sBox(28, [
    sText('title', '{titleText}', 24, 6, 5, { fontWeight: 700, letterSpacing: pt(2.4) }),
    sText('latin', '{attr.latin}', 9.5, 6, 17),
  ]) }],
  headings: { levels: [{ level: 1, span: 'column', breakBefore: { enabled: false },
    marginTop: mm(8), marginBottom: z, advancedDesign: sBox(24, [
      sText('title', '{titleText}', 20, 6, 4, { fontWeight: 700, letterSpacing: pt(2) }),
      sText('latin', '{attr.latin}', 8.5, 6, 15),
      sText('date', '{attr.date}', 10, -6, 14, { fontWeight: 500, align: 'right' }, 'top-right'),
    ]) }] },
  paragraphStyles: paraStyles.map((s) => (s.id === 'dateline' || s.id === 'seal'
    ? { ...s, textAlign: 'right', indent: z } : s)),
};
const config = {
  locale: 'zh-Hant', colorPalette, layout, cjk, header, footer: { elements: [] },
  htmlViewer: { overrides: screen }, headingStyles: [cover], // gotcha: cjk-locale-tag
  page: { sizePreset: 'custom', width: mm(TRIM.w), height: mm(TRIM.h), dpi: 150,
    backgroundColor: col('paper'), pageNumbering: { format: 'trad-chinese-informal' }, // 一, 二…
    margins: { top: mm(MARGIN.top), bottom: mm(MARGIN.bottom), left: mm(MARGIN.side),
      right: mm(MARGIN.side), mirror: true } },
  bodyText: { fontFamily: SONG, fontSize: pt(BODY), lineHeight: pt(LEAD), color: ink,
    boldColor: ink, italicColor: ink, referenceColor: ink, textAlign: 'justify',
    firstLineIndent: em(2), indentAfterHeading: true },
  headings: { fontFamily: HEI, color: col('seal'), fontWeight: 700, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'any' }, advancedDesign: opener },
    { level: 2, fontSize: pt(BODY), lineHeight: pt(LEAD), marginTop: pt(LEAD), marginBottom: z },
  ] },
  paragraphStyles: paraStyles,
};
// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
// Every face the pages paint; the Chinese ones by files (gotcha: cjk-fonts-slices).
const FONTS = { 'Noto Serif TC': ['400'], 'Noto Sans TC': ['400', '500', '700'],
  'LXGW WenKai TC': ['400'] };
// #region voices: each Chinese face loads the files for the text it sets
const voice = (styles) => (markdown.match(
  new RegExp(`:::paragraphs\\{style="(?:${styles})"\\}[\\s\\S]*?:::`, 'g')) ?? []).join('');
const kaiText = voice('headnote|note');
// Hei: headings and their attributes, seals, colophon, the cover's lines, folios 一 to 十.
const heiText = (markdown.match(/^#.*$/gm) ?? []).join('') + voice('seal|colophon')
  + '臨時大總統宣言書1912年1月1日中華民國臨時約法1912年3月11日一二三四五六七八九十';
// #endregion
// ─── 4 · Build & show ───────────────────────────────────────────────────────
await loadFonts(FONTS, markdown);
for (const [f, tx] of [[SONG, markdown], [HEI, heiText], [KAI, kaiText]]) {
  await loadCjkFonts({ [f]: FONTS[f] }, tx, { vertical: true });
}
const doc = await withLoadedFonts(() => buildDocument({ markdown }, config),
  { ...kitFonts(FONTS), text: markdown });
showBook(doc, { title: t({ en: 'Two documents of 1912', es: 'Dos documentos de 1912' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: cjkPdfProvider }), `${RECIPE}.pdf`);
// @kit core fonts viewer pdf cjk
