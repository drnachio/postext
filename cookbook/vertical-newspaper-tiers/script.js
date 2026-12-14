// ═══ Postext Cookbook · Nº 084 · A vertical newspaper page in tiers ═══════════════
// https://postext.dev/en/cookbook/vertical-newspaper-tiers
// Code: MIT · Text: Shenbao, 1912 (PD); gazette, stele report: zh.wikisource (CC BY-SA 4.0)
// Fonts: Noto Serif TC, Noto Sans TC, LXGW WenKai TC (SIL OFL 1.1) · Needs postext ≥ 1.137.1
import { buildDocument, withLoadedFonts, renderPageToCanvas,
  loadVerticalAlternates } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the colophon; the news is Chinese in both editions
const RECIPE = 'vertical-newspaper-tiers';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: newsprint, ink and the vermilion of the masthead
const palette = { ink: '#1c1a17', accent: '#b0281c', rule: '#8f887c', muted: '#5e574e',
  paper: '#f7f2e6' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'ink (defaults)', value: { hex: palette.ink, model: 'hex' } },
];
// #endregion
const [SONG, HEI, KAI] = ['Noto Serif TC', 'Noto Sans TC', 'LXGW WenKai TC']; // 宋, 黑, 楷
const [BODY, LEAD, CHARS] = [10.5, 15.75, 25]; // pt 五號, 1.5 em pitch, 25 chars down a tier
const HEIGHT = 2 * CHARS * BODY + 2 * BODY; // pt: two tiers and a gutter of two ems
const TRIM = { w: 184, h: 260 }, MARGIN = { top: 30, bottom: 22, side: 11 }; // 16開; grid centres
const HEAD = MARGIN.top + (TRIM.h - MARGIN.top - MARGIN.bottom - (HEIGHT * 25.4) / 72) / 2;

// #region answer: two tiers down the page with a rule between them, three inside a box
// On a vertical page two columns are two tiers (欄), stacked and filled from the upper right:
// the gutter is the gap between them, the column rule a rule across the page.
const layout = {
  layoutType: 'double', writingMode: 'vertical-rl', // binding 'auto' becomes 'right'
  gutterWidth: pt(2 * BODY),
  columnRule: { enabled: true, color: col('ink'), lineWidth: pt(0.75) },
};
// The grid counts characters down a tier and lines across the page: 25 × 29.
const cjk = { grid: { enabled: true, charsPerLine: CHARS, linesPerPage: 29 } };
// The body stays in two tiers. The telegrams take three inside a page-span box floated to
// the foot of the flow, the left of the sheet, with the fences
//   :::callout{type="wires" span="page" placement="bottom" title="電報"} and :::columns{count=3}
const wires = { id: 'wires', backgroundEnabled: false,
  stripe: { enabled: true, side: 'top', width: pt(1.5), color: col('ink') }, // on its right
  padding: { top: pt(6), right: pt(0), bottom: pt(0), left: pt(0) },
  columnGap: pt((HEIGHT - 3 * 18 * 9) / 2), // three tiers of 18 characters of 9 pt
  titleStyle: { fontFamily: HEI, fontSize: pt(12), fontWeight: 700, color: col('accent') },
  body: { fontFamily: SONG, fontSize: pt(9), lineHeight: pt(13.5), textAlign: 'justify',
    firstLineIndent: pt(0), boldFontWeight: 700 } };
// #endregion
const at = (x, y, extra = {}, edge = 'top-left') => ({ anchor: { to: 'container', edge },
  offset: { x: pt(x), y: pt(y) }, ...extra });
const text = (id, content, family, weight, size, colour, extra = {}) => ({ kind: 'text', id,
  content, fontFamily: family, fontWeight: weight, fontSize: pt(size), lineHeight: 1.2,
  color: col(colour), align: 'left', overflow: 'wrap', ...extra });
const below = (id, y, extra = {}) => ({ anchor: { to: `#${id}`, edge: 'below' },
  offset: { y: pt(y) }, ...extra });
const [ink, z, fill] = [col('ink'), pt(0), { size: { width: 'fill' } }];
const hRule = (id, y, colour, t = 0.75) => ({ kind: 'rule', id, direction: 'horizontal',
  thickness: pt(t), color: col(colour), placement: at(0, y, fill) });

// #region front: the masthead and the lead headline, one design down the right of page 1
// A page-span heading always opens a page (gotcha: page-span-heading-new-page), so the lead
// story's H1 carries the masthead in its own design, above its headline.
const MAST = 6.5 * LEAD; // the masthead's block, across the page
const block = (id, inset, style) => ({ kind: 'box', id, style,
  placement: at(inset, inset, { size: { width: pt(HEIGHT - 2 * inset),
    height: pt(MAST - 2 * inset) } }) });
const BAND = 13 * LEAD; // the whole design: masthead, headline, deck
const front = { enabled: true, minHeight: pt(BAND), slot: { elements: [
  block('field', 0, { backgroundColor: col('accent') }), // the name reversed out of it
  block('frame', 3.5, { borderColor: col('paper'), borderWidth: pt(0.75) }),
  text('name', '{title}', KAI, 700, 64, 'paper', { lineHeight: 1, letterSpacing: pt(6),
    placement: at(22, 13) }),
  text('kicker', '{subtitle}', HEI, 700, 12, 'paper', { placement: at(24, 82) }),
  text('sources', '錄{author}', HEI, 400, 8.5, 'paper', { placement: at(150, 84) }),
  text('issue', '{attr.issue}', HEI, 700, 12, 'paper', { placement: at(330, 33) }), // the year
  text('edition', '{attr.edition}', HEI, 400, 8.5, 'paper', { placement: at(330, 84) }),
  text('sheet', '第{pageNumber}張', HEI, 700, 10, 'accent', { placement: at(HEIGHT - 58, 80),
    box: { backgroundColor: col('paper'), padding: { top: pt(3), right: pt(3),
      bottom: pt(3), left: pt(3) } } }),
  // The headline down both tiers, centred; the dateline heads the deck's line.
  text('head', '{titleText}', SONG, 900, 44, 'ink', { align: 'center', lineHeight: 1.1,
    placement: at(0, MAST + 12, fill) }),
  text('deck', '{attr.deck}', KAI, 400, 15, 'ink', { align: 'center',
    placement: below('head', 6, fill) }),
  text('dateline', '{attr.dateline}', HEI, 700, 9, 'muted', { placement: below('head', 10) }),
  hRule('foot', BAND - 3, 'ink'),
] } };
// #endregion

// #region heads: each story opens with a hairline, the headline, a deck and a dateline
const storyHead = { enabled: true, minHeight: pt(4 * LEAD), slot: { elements: [ // 4 lines
  hRule('rule', 0, 'rule', 0.5),
  text('head', '{titleText}', SONG, 900, 20, 'ink', { placement: at(0, 6) }),
  text('deck', '{attr.deck}', KAI, 400, 11, 'ink', { // two characters down the tier
    placement: below('head', 4, { offset: { x: pt(2 * BODY), y: pt(4) } }) }),
  text('dateline', '{attr.dateline}', HEI, 700, 9, 'muted', { placement: below('deck', 4) }),
] } };
// #endregion

// #region pagehead: the second sheet's head and the colophon, horizontal on the sheet
// The header's frame is the margin above the tiers; the footer's, the margin below them.
const above = (y, extra = {}) => ({ anchor: { to: 'container', edge: 'top-left' },
  offset: { x: z, y: mm(HEAD - y) }, ...extra });
const header = { elements: [
  text('title', '{title}', KAI, 700, 14, 'ink', { align: 'right', placement: above(13, fill) }),
  text('sheet', '第{pageNumber}張', HEI, 700, 9, 'ink', { placement: above(10.8) }),
  { kind: 'rule', id: 'rule', thickness: pt(1.5), color: ink, placement: above(6, fill) },
].map((element) => ({ ...element, pages: 'body' })) }; // page 1 has the masthead instead
const footer = { elements: [text('colophon', '{attr.colophon}', HEI, 400, 7, 'muted', {
  pages: 'body', placement: at(0, 17, fill) })] }; // 6 mm under the tiers
// #endregion

// Screen edition (htmlViewer.overrides): horizontal flow with compact masthead and wires.
const [m14, ctr, rt] = [mm(14), { align: 'center' }, { align: 'right' }];
const sT = (id, c, f, w, s, cl, p, ex = {}) => text(id, c, f, w, s, cl, { placement: p, ...ex });
const sFront = { enabled: true, minHeight: pt(158), slot: { elements: [
  { kind: 'box', id: 'field', style: { backgroundColor: col('accent') },
    placement: at(0, 0, { size: { width: 'fill', height: pt(72) } }) },
  hRule('top-in', 3.5, 'paper'), hRule('bot-in', 68.5, 'paper'),
  sT('name', '{title}', KAI, 700, 32, 'paper', at(12, 11), { lineHeight: 1, letterSpacing: pt(4) }),
  sT('kicker', '{subtitle}　錄{author}', HEI, 400, 8.5, 'paper', at(12, 50)),
  sT('issue', '{attr.issue}', HEI, 700, 10, 'paper', at(-12, 18, {}, 'top-right'), rt),
  sT('edition', '{attr.edition}', HEI, 400, 8.5, 'paper', at(-12, 50, {}, 'top-right'), rt),
  sT('head', '{titleText}', SONG, 900, 26, 'ink', at(0, 82, fill), { ...ctr, lineHeight: 1.15 }),
  sT('deck', '{attr.deck}', KAI, 400, 12, 'ink', below('head', 5, fill), ctr),
  sT('dateline', '{attr.dateline}', HEI, 700, 8.5, 'muted', below('deck', 5, fill), ctr),
  hRule('foot', 154, 'ink'),
] } };
const screen = {
  page: { margins: { top: m14, bottom: m14, left: m14, right: m14, mirror: false } },
  layout: { layoutType: 'single', writingMode: 'horizontal-tb' }, cjk: { grid: { enabled: false } },
  header: { elements: [] }, calloutStyles: [{ ...wires, columnGap: pt(14) }],
  footer: { elements: [sT('colophon', '{attr.colophon}', HEI, 400, 7, 'muted', at(0, 8, fill))] },
  headings: { levels: [
    { level: 1, span: 'column', breakBefore: { enabled: false }, marginBottom: pt(8) },
    { level: 2, marginTop: pt(16), marginBottom: pt(4) },
  ] },
  headingStyles: [{ id: 'front', span: 'column', advancedDesign: sFront }],
};

const config = {
  locale: 'zh-Hant', colorPalette, layout, cjk, header, footer, // gotcha: cjk-locale-tag
  htmlViewer: { overrides: screen }, calloutStyles: [wires],
  headingStyles: [{ id: 'front', advancedDesign: front }],
  page: { sizePreset: 'custom', width: mm(TRIM.w), height: mm(TRIM.h), dpi: 150,
    backgroundColor: col('paper'), pageNumbering: { format: 'trad-chinese-informal' }, // 第一張
    margins: { top: mm(MARGIN.top), bottom: mm(MARGIN.bottom), left: mm(MARGIN.side),
      right: mm(MARGIN.side), mirror: true } },
  bodyText: { fontFamily: SONG, fontSize: pt(BODY), lineHeight: pt(LEAD), color: ink,
    boldColor: ink, italicColor: ink, referenceColor: ink, textAlign: 'justify',
    firstLineIndent: em(2), indentAfterHeading: true },
  headings: { fontFamily: SONG, fontWeight: 900, color: ink, levels: [
    { level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' }, fontSize: pt(28),
      marginBottom: z },
    { level: 2, fontSize: pt(20), lineHeight: pt(2 * LEAD), marginTop: pt(LEAD / 2),
      marginBottom: z, advancedDesign: storyHead },
  ] },
  paragraphStyles: [
    { id: 'source', fontFamily: HEI, fontSize: pt(8.5), color: col('muted'), textAlign: 'right',
      firstLineIndent: z },
    { id: 'inscription', fontFamily: KAI, indent: em(2), firstLineIndent: em(2) }, // 低二格
  ],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md: the same Chinese text in both

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Noto Serif TC': ['400', '700', '900'], 'Noto Sans TC': ['400', '700'],
  'LXGW WenKai TC': ['400', '700'] }; // gotcha: cjk-fonts-slices
// #region voices: each face loads the files of the text it sets
const pick = (pattern) => (markdown.match(pattern) ?? []).join('');
const attrs = (...keys) => pick(new RegExp(`[{ ](?:${keys.join('|')})="[^"]*"`, 'g'));
const voices = [ // family, weights, the text it sets, and whether it runs down a column
  [SONG, ['400'], markdown, true], // the text
  [SONG, ['700', '900'], pick(/^#+ [^{\n]*|\*\*[^*]+\*\*/gm), false], // heads, labels
  [HEI, ['400', '700'], pick(/^(?:subtitle|author): .*$|style="source"\}[^:]*/gm) // masthead,
    + attrs('dateline', 'issue', 'edition', 'title', 'colophon') + '錄第一二張', true], // datelines
  [KAI, ['400'], attrs('deck') + pick(/style="inscription"\}[^:]*/g), true], // decks, the stele
  [KAI, ['700'], pick(/^title: .*$/m), false], // the paper's name
];
// #endregion

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await loadFonts(FONTS, markdown);
for (const [f, w, tx, v] of voices) await loadCjkFonts({ [f]: w }, tx, { vertical: v });
const doc = await withLoadedFonts(() => buildDocument({ markdown }, config),
  { ...kitFonts(FONTS), text: markdown });
showBook(doc, { title: t({ en: 'A vertical newspaper page in tiers',
  es: 'Una página de periódico vertical, en pisos' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: cjkPdfProvider }), `${RECIPE}.pdf`);
// @kit core fonts viewer pdf cjk
