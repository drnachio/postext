// ═══ Postext Cookbook · Nº 247 · A Korean essay that breaks only between words ═══
// https://postext.dev/en/cookbook/korean-essay-word-breaks
// Code: MIT · Text: original Korean essay (CC BY 4.0) · Pictures: none
// Fonts: Noto Serif KR, Noto Sans KR (SIL OFL 1.1) · Needs postext ≥ 1.139.9
import {
  buildDocument, withLoadedFonts, renderPageToCanvas,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the chrome; the essay is Korean in both editions
const RECIPE = 'korean-essay-word-breaks';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Indigo (쪽빛) for the heads and rules, ink on a warm book paper.
// #region palette: ink, indigo, a hairline grey and the paper
const palette = {
  ink: '#1c1d1f', // text: a neutral near-black
  indigo: '#26456e', // the accent: kicker, subheads, the opener's rule, folios
  rule: '#c8c3b8', // the hairline under the running heads
  muted: '#6b6a66', // running heads, the colophon
  paper: '#fbf9f4', // a warm book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'indigo (defaults)', value: { hex: palette.indigo, model: 'hex' } },
];
// #endregion
const SERIF = 'Noto Serif KR'; // 바탕 (myeongjo): the text and the title
const SANS = 'Noto Sans KR'; // 돋움 (gothic): kicker, subheads, running heads
// #region page: 신국판 152 × 225 mm, 30 whole lines of 10 pt on 17 pt
const [BODY, LEAD, LINES] = [10, 17, 30]; // pt, pt, lines per page
const TRIM = { width: 152, height: 225 }; // mm: 신국판, the common Korean book trim
const TOP = 21; // mm
const BOTTOM = TRIM.height - TOP - (LINES * LEAD * 25.4) / 72; // 24.1 mm: 30 whole lines
const [INNER, OUTER] = [20, 18]; // mm: a 114 mm measure, about 32 syllables of 10 pt
// #endregion

// #region answer: locale 'ko' sets the text word by word, never breaking inside an eojeol
// A Korean document needs only its locale: the cjk settings left at 'auto' follow Korean
// conventions. They are written out here so you can see what 'ko' resolves them to.
const korean = {
  locale: 'ko', // written out, never LANG (the chrome is English or Spanish)
  cjk: {
    wordBreak: 'keep-all', // 'auto' in 'ko': lines break at spaces, never inside an eojeol;
    // 'normal' breaks between syllables as well (CSS word-break: break-all)
    lineBreak: 'basic', // KS X 1026-1: no . , ” ’ ) 」 opens a line, no “ ‘ ( 「 ends one
    punctuationWidth: 'fullwidth', // marks keep their own advance: no Kaiming half widths
    compressAdjacent: false, // no half em taken out of pairs such as ”)
    trimLineStart: false, // nor at the edges of a line
  },
};
// #endregion

// #region body: justified into the word spaces, a one-syllable indent
const bodyText = {
  fontFamily: SERIF, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'justify', // the slack goes into the word spaces, the syllables keep theirs
  maxJustifyTracking: 30, // a line its spaces cannot fill takes up to 0.03 em a syllable
  firstLineIndent: em(1), indentAfterHeading: true, // one syllable, every paragraph
  avoidRunts: true, // no single short word left alone on a paragraph's last line
};
// #endregion

// #region opener: kicker, title and a short indigo rule, sunk six lines
const SINK = 6; // lines of LEAD: the text under the opener stays on the line grid
const opener = {
  enabled: true,
  minHeight: pt(SINK * LEAD),
  slot: { elements: [
    { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS, fontWeight: 500,
      fontSize: pt(9), letterSpacing: pt(1), color: col('indigo'), align: 'left',
      placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(4) } } },
    { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF, fontWeight: 700,
      fontSize: pt(24), lineHeight: 1.3, color: col('ink'), align: 'left',
      placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(3) } } },
    { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5),
      color: col('indigo'),
      placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(4) },
        size: { width: mm(12) } } },
  ] },
};
// #endregion

// #region heads: the book on the verso, the essay on the recto, a hairline under both
const HEAD_Y = 11; // mm from the top edge to the heads; the hairline 5 mm lower
const MEASURE = TRIM.width - INNER - OUTER;
const label = { fontFamily: SANS, fontWeight: 500, fontSize: pt(7.5), color: col('muted'),
  pages: 'body' };
const at = (edge, x, y = HEAD_Y) => ({ anchor: { to: 'page', edge },
  offset: { x: mm(x), y: mm(y) } });
const folio = { fontWeight: 700, color: col('indigo') };
const header = { elements: [
  { kind: 'text', id: 'verso-folio', content: '{pageNumber}', parity: 'even', ...label,
    ...folio, placement: at('top-left', OUTER) },
  { kind: 'text', id: 'verso-book', content: '{attr.book}', parity: 'even', ...label,
    placement: at('top-left', OUTER + 8) },
  { kind: 'text', id: 'recto-essay', content: '{chapterTitle}', parity: 'odd', ...label,
    align: 'right', placement: at('top-right', -(OUTER + 8)) },
  { kind: 'text', id: 'recto-folio', content: '{pageNumber}', parity: 'odd', ...label,
    ...folio, align: 'right', placement: at('top-right', -OUTER) },
  { kind: 'rule', id: 'verso-hairline', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'), parity: 'even', pages: 'body',
    placement: { ...at('top-left', OUTER, HEAD_Y + 5), size: { width: mm(MEASURE) } } },
  { kind: 'rule', id: 'recto-hairline', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'), parity: 'odd', pages: 'body',
    placement: { ...at('top-left', INNER, HEAD_Y + 5), size: { width: mm(MEASURE) } } },
] };
// The opener has no head: its folio drops to the foot, centred under the text.
const footer = { elements: [{ kind: 'text', id: 'drop-folio', content: '{pageNumber}',
  ...label, ...folio, pages: 'opener', align: 'center', placement: at('bottom', 0, -12) }] };
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow without print heads, folios or breaks.
const screen = {
  header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false } }] },
};

const config = {
  ...korean, colorPalette, bodyText, header, footer,
  htmlViewer: { overrides: screen },
  page: {
    width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(INNER), right: mm(OUTER),
      mirror: true },
  },
  layout: { layoutType: 'single' },
  headings: {
    fontFamily: SANS, fontWeight: 700, color: col('indigo'),
    levels: [
      { level: 1, fontFamily: SERIF, fontSize: pt(24), breakBefore: { parity: 'odd' },
        advancedDesign: opener },
      // A subhead takes two lines of the grid: one of space, one of text.
      { level: 2, fontSize: pt(10.5), lineHeight: pt(LEAD), marginTop: pt(LEAD),
        marginBottom: pt(0) },
    ],
  },
  paragraphStyles: [
    { id: 'colophon', fontFamily: SANS, fontWeight: 500, fontSize: pt(7), lineHeight: pt(11),
      color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD) },
  ],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use, loaded before the build
  'Noto Serif KR': ['400', '700'], // SERIF: the text; the title
  'Noto Sans KR': ['500', '700'], // SANS: kicker and running heads; subheads and folios
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region fonts: each voice loads the files of the syllables it sets
// Fontsource cuts a Korean face into about a hundred files (gotcha: cjk-fonts-slices).
const headings = (markdown.match(/^#.*$/gm) ?? []).join('\n');
const colophon = markdown.match(/:::paragraphs\{style="colophon"\}[\s\S]*$/)?.[0] ?? '';
await loadFonts(FONTS, markdown);
await Promise.all([
  loadCjkFonts({ [SERIF]: ['400'] }, markdown),
  loadCjkFonts({ [SERIF]: ['700'] }, headings),
  loadCjkFonts({ [SANS]: ['500', '700'] }, `${headings}0123456789${colophon}`),
]);
// #endregion
const doc = await withLoadedFonts(() => buildDocument({ markdown }, config),
  { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'A Korean essay set word by word',
  es: 'Un ensayo coreano compuesto palabra a palabra' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: cjkPdfProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf cjk · the Cookbook inlines cookbook/_kit/*.js here
