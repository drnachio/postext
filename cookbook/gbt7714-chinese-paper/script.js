// ═══ Postext Cookbook · Nº 090 · A Chinese paper cited to GB/T 7714 ═════════════════
// https://postext.dev/en/cookbook/gbt7714-chinese-paper
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Noto Serif SC, Noto Sans SC, LXGW WenKai TC (SIL OFL 1.1) · Needs postext ≥ 1.137.1
import {
  buildDocument, withLoadedFonts, renderPageToCanvas, registerCitationEngine,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
import { createCiteprocEngine, STYLES, LOCALES } from 'https://esm.sh/postext-citeproc';

const LANG = 'en'; // @lang: the language of the frame; the paper is Chinese in both editions
const RECIPE = 'gbt7714-chinese-paper';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: black text, one indigo for the journal's name, its rules and its labels
const palette = {
  ink: '#1a1a1a', indigo: '#24427a', tint: '#eff3f9', mist: '#b8c6e0', rule: '#9aa3b5',
  muted: '#5f6470', paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.indigo })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
// #endregion
const [SONG, HEI, KAI] = ['Noto Serif SC', 'Noto Sans SC', 'LXGW WenKai TC']; // 宋, 黑, 楷
const [BODY, LEAD, CHARS, LINES] = [9, 15, 23, 40]; // 小五 on 15 pt; 23 chars × 40 lines per col
const AREA = (2 * CHARS + 2) * BODY * (25.4 / 72); // mm: two columns + 2-em gutter, 152.4

// #region answer: GB/T 7714 numbered: [1] in citation order, [2–4], 等 or et al. by language
// Register the engine once, before the first build. The GB/T 7714 numeric style writes
// superscript [n] in the order works are first cited, joins three or more in a row into a
// range and sets the list with its type codes: [M] book, [J] article, [D] thesis, [C]
// conference paper, [EB/OL] web page. Its CSL file holds a second layout for works whose
// language is English, with "et al." for 等: a Western entry takes "et al." and a Chinese
// one keeps 等, each chosen by the entry's `language`.
registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
const citations = {
  style: 'china-national-standard-gb-t-7714-2015-numeric',
  locale: 'zh-CN', // 等, 卷, 版 and the other terms of the list
  hyphenateNames: false, // keep Western author surnames intact at line ends
  bibliography: { fontSize: em(7.5 / BODY), lineHeight: pt(12), entrySpacing: pt(1.8),
    labelWidth: em(1.7) }, // turnovers under the text, not past it: [1] and a space
};
// #endregion

// #region masthead: the journal's name on an indigo band, then title, authors, affiliations
const BAND = 30; // mm from the trim's top
const [JOURNAL, ISSUE] = ['示例出版研究', '第44卷　第3期　2026年9月']; // the journal's band
const makeMasthead = (w, bandH, bandX, titlePt, titleY, minH, bandY = 12) => {
  const at = (id, edge, y) => ({ anchor: { to: id ? `#${id}` : 'container', edge },
    offset: { y: mm(y) }, size: { width: mm(w) } });
  const line = (id, content, family, size, color, placement, extra) => ({ kind: 'text', id,
    content, fontFamily: family, fontSize: pt(size), color: col(color), align: 'center',
    overflow: 'wrap', placement, ...extra });
  const onBand = (y) => ({ anchor: { to: 'page', edge: 'top-left' },
    offset: { x: mm(bandX), y: mm(y) }, size: { width: mm(w) } });
  return { enabled: true, minHeight: minH, slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('indigo') },
      placement: { anchor: { to: 'page', edge: 'top-left' },
        size: { width: 'fill', height: mm(bandH) } } },
    { kind: 'rule', id: 'band-rule', thickness: pt(1), color: col('mist'),
      placement: { anchor: { to: 'page', edge: 'top-left' },
        offset: { x: mm(0), y: mm(bandH) }, size: { width: 'fill' } } },
    line('journal', JOURNAL, HEI, 15, 'paper', onBand(bandY),
      { fontWeight: 700, align: 'left', letterSpacing: pt(3) }),
    line('issue', ISSUE, HEI, 8, 'mist', onBand(bandY + 2.4), { align: 'right' }),
    line('title', '{titleText}', HEI, titlePt, 'ink', at('', 'top-left', titleY),
      { fontWeight: 700, lineHeight: 1.4 }),
    line('authors', '{attr.authors}', KAI, 11.5, 'ink', at('title', 'below', 3.2)),
    line('affiliations', '{attr.affiliations}', SONG, 7.5, 'muted', at('authors', 'below', 1.8)),
  ] } };
};
const masthead = makeMasthead(AREA, BAND, 15.8, 17.5, 11, pt(8 * LEAD));
// #endregion

// #region abstract: across both columns on a pale indigo panel with a left stripe
// In 宋, not 楷: the one Kai on Fontsource is a Taiwan face (gotcha: cjk-face-region).
const calloutStyles = [{ id: 'abstract', span: 'page',
  backgroundEnabled: true, backgroundColor: col('tint'), border: { enabled: false },
  stripe: { enabled: true, side: 'left', width: pt(2.5), color: col('indigo') },
  padding: { top: pt(6), bottom: pt(6), left: em(1.6), right: em(1.8) },
  marginTop: pt(0), marginBottom: pt(LEAD),
  body: { fontFamily: SONG, fontSize: pt(BODY), lineHeight: pt(LEAD), firstLineIndent: pt(0),
    textAlign: 'justify' } }];
const chipStyles = [{ id: 'label', fontFamily: HEI, bold: true, color: col('indigo'),
  backgroundEnabled: false, borderWidth: pt(0), paddingX: em(0), gap: em(0.5) }];
// #endregion

// Running heads on the body pages, the folio at the outer corner, over a hairline.
const head = (id, content, parity, edge, x, extra) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: HEI, fontSize: pt(7.5), color: col('muted'), overflow: 'clip',
  align: edge, placement: { anchor: { to: 'page', edge: `top-${edge}` },
    offset: { x: mm(x), y: mm(12) } }, ...extra });
const folio = { fontWeight: 700, color: col('indigo') };
const header = { elements: [
  head('v-folio', '{pageNumber}', 'even', 'left', 15.8, folio),
  head('v-head', `${JOURNAL}　2026年第3期`, 'even', 'left', 24),
  head('r-head', '赵一鸣，等：横排中文正文的行长与行距', 'odd', 'right', -24),
  head('r-folio', '{pageNumber}', 'odd', 'right', -15.8, folio),
  { kind: 'rule', id: 'head-rule', pages: 'body', thickness: pt(0.5), color: col('rule'),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(15.8), y: mm(16.5) },
      size: { width: mm(AREA) } } },
] };

// Screen edition (htmlViewer.overrides): continuous flow without print grid or running heads.
const screen = {
  page: { margins: { top: mm(14), bottom: mm(14) } }, cjk: { grid: { enabled: false } },
  header: { elements: [] }, bodyText: { fontSize: pt(10.5), lineHeight: pt(18) },
  citations: { bibliography: { fontSize: em(8.5 / 10.5), lineHeight: pt(14.5),
    entrySpacing: pt(2.5), labelWidth: em(2) } },
  headings: { levels: [
    { level: 1, breakBefore: { enabled: false } },
    { level: 2, numberingTemplate: '{2}', numberSeparator: '　', fontSize: pt(12.5),
      lineHeight: pt(20), marginTop: pt(16), marginBottom: pt(4) },
    { level: 3, numberingTemplate: '{2}.{3}', numberSeparator: '　', fontSize: pt(10.5),
      lineHeight: pt(18), marginTop: pt(10), marginBottom: pt(2) },
  ] },
  headingStyles: [
    { id: 'article', numbered: false, span: 'page',
      advancedDesign: makeMasthead(137, 22, 14, 17, 13, mm(47), 8) },
    { id: 'intro', numbered: false }, { id: 'references', numbered: false },
  ],
  calloutStyles: [{ ...calloutStyles[0], marginBottom: pt(14),
    padding: { top: pt(8), bottom: pt(8), left: em(1.2), right: em(1.2) },
    body: { ...calloutStyles[0].body, fontSize: pt(10), lineHeight: pt(17) } }],
  paragraphStyles: [{ id: 'colophon', fontFamily: SONG, fontSize: pt(8), lineHeight: pt(12.5),
    color: col('muted'), firstLineIndent: pt(0), textAlign: 'left', marginTop: pt(14) }],
};

const config = {
  locale: 'zh-Hans', // written out, never LANG (gotcha: cjk-locale-tag)
  colorPalette, citations, calloutStyles, chipStyles, header, footer: { elements: [] },
  page: { width: mm(184), height: mm(260), dpi: 150, backgroundColor: col('paper'),
    pageNumbering: { startAt: 41 }, // 16开; margins are minimums grown to centre 23 × 40
    margins: { top: mm(22), bottom: mm(20), left: mm(15), right: mm(15), mirror: true } },
  layout: { layoutType: 'double', gutterWidth: pt(2 * BODY) },
  cjk: { grid: { enabled: true, charsPerLine: CHARS, linesPerPage: LINES } },
  bodyText: { fontFamily: SONG, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: em(2), indentAfterHeading: true },
  headings: { fontFamily: HEI, fontWeight: 700, color: col('ink'),
    // Off by default on a character grid. On, a short column takes whole grid lines above
    // its heads, and the two columns of the last page end level.
    balancing: { enabled: true },
    levels: [
      { level: 1, breakBefore: { enabled: true, parity: 'any' } },
      { level: 2, numberingTemplate: '{2}', numberSeparator: '　', fontSize: pt(10.5),
        lineHeight: pt(2 * LEAD), marginTop: pt(LEAD), marginBottom: pt(0) }, // 1　实验方法
      { level: 3, numberingTemplate: '{2}.{3}', numberSeparator: '　', fontSize: pt(BODY),
        lineHeight: pt(LEAD), marginTop: pt(LEAD), marginBottom: pt(0) }, // 1.1　被试
    ] },
  headingStyles: [
    { id: 'article', numbered: false, span: 'page', advancedDesign: masthead },
    { id: 'intro', numbered: false }, // 引言 goes before section 1, unnumbered
    { id: 'references', numbered: false },
  ],
  paragraphStyles: [{ id: 'colophon', fontFamily: SONG, fontSize: pt(6.5), lineHeight: pt(9),
    color: col('muted'), firstLineIndent: pt(0), textAlign: 'left', marginTop: pt(LEAD) }],
  htmlViewer: { overrides: screen },
  checks: { contentInConfig: { allow: [JOURNAL, ISSUE] } }, // the journal's furniture (#849)
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md: the same Chinese text in both

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use, loaded before the build
  'Noto Serif SC': ['400'], // SONG: the text, the references, the affiliations
  'Noto Sans SC': ['400', '700'], // HEI: running heads; the journal, title, heads, labels
  'LXGW WenKai TC': ['400'], // KAI: the authors' names
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const all = (re) => (markdown.match(re) ?? []).join(''); // gotcha: cjk-fonts-slices
const heads = `${all(/^#+ .*$/gm)}示例出版研究第卷期年月赵一鸣等横排中文正文的行长与行距`;
await loadFonts(FONTS, markdown);
await Promise.all([
  loadCjkFonts({ [SONG]: ['400'] }, `${markdown}等版卷期页`),
  loadCjkFonts({ [HEI]: ['400', '700'] }, `${heads}${all(/:chip\[[^\]]*\]/g)}0123456789`),
  loadCjkFonts({ [KAI]: ['400'] }, all(/authors="[^"]*"/g)),
]);
const doc = await withLoadedFonts(() => buildDocument({ markdown }, config),
  { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'A Chinese paper cited to GB/T 7714',
  es: 'Un artículo chino citado según la GB/T 7714' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: cjkPdfProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf cjk · the Cookbook inlines cookbook/_kit/*.js here
