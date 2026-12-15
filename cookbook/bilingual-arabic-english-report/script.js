// ═══ Postext Cookbook · Nº 106 · A bilingual Arabic–English report ═══════════════════
// https://postext.dev/en/cookbook/bilingual-arabic-english-report
// Code: MIT · Text: original Arabic, English and Spanish prose (CC BY 4.0) · Pictures: none
// Fonts: IBM Plex Sans Arabic, IBM Plex Sans (SIL OFL 1.1) · Needs postext ≥ 1.137.5
import {
  buildDocument, withLoadedFonts, renderPageToCanvas, defaultResourceTypes,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the second language of the report: English, or Spanish in 'es'
const RECIPE = 'bilingual-arabic-english-report';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: a deep teal for the Arabic, a slate for the second language
const palette = {
  ink: '#1b1f22', // the Arabic text
  teal: '#0e5a5c', // the accent: the cover band, headings, table heads
  slate: '#45535c', // the English (or Spanish) text: a voice of its own, a step lighter
  tint: '#e4eeec', // the cover band's light text and hairline rule
  rule: '#b9c4c2', // hairlines
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.teal })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
// #endregion
const [ARABIC, LATIN] = ['IBM Plex Sans Arabic', 'IBM Plex Sans']; // one superfamily
const LEAD = 18; // pt: the Arabic leading
const SIDE = 20; // mm: the side margins

// #region answer: one Arabic document, its English blocks marked {dir=ltr}
// The document is Arabic (locale 'ar'): right to left, Arabic-Indic digits. A block in the
// other language says so in the Markdown, and its style gives it its own voice:
//   :::paragraphs{style="second" dir=ltr}      a paragraph or several, set left to right
//   ### Director's note {style="second-head" dir=ltr}
// Inside an Arabic sentence, a Latin name is an isolate, :ltr[Penguin Classics]{lang=en}, so
// the words around it keep their order. 'start' and 'end' follow each block's own direction.
const second = { id: 'second', fontFamily: LATIN, fontSize: pt(9.5), lineHeight: pt(14),
  color: col('slate'), textAlign: 'start', firstLineIndent: pt(0), marginBottom: pt(LEAD) };
const bodyText = { fontFamily: ARABIC, fontSize: pt(11), lineHeight: pt(LEAD),
  color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'start', // ragged: the right edge for Arabic, the left for an English block
  firstLineIndent: pt(0), paragraphSpacing: pt(8), // tight pair gap; `second` opens the full break
  // The Arabic is never slanted; italics stay for the titles in the Latin blocks.
  emphasis: 'italic' };
// #endregion

// #region tables: the Arabic table runs with the page; the English one runs left to right
const cell = (content, extra = {}) => ({ content, ...extra });
const tableOf = (head, rows) => ({ headerRowCount: 1, columnWidths: [46, 18, 18, 18],
  rows: [head.map((h, i) => cell(h, { isHeader: true, align: i ? 'end' : 'start' })),
    ...rows.map((r) => r.map((c, i) => cell(c, { align: i ? 'end' : 'start' })))] });
const FIGURES = [ // programme, 2024, 2025, change: the Foundation's own counts
  ['كتب مترجمة إلى العربية', 'Books translated into Arabic', 28, 34],
  ['كتب مترجمة من العربية', 'Books translated from Arabic', 9, 14],
  ['منح للمترجمين', 'Translator grants', 41, 52],
  ['ورشات تدريب', 'Training workshops', 12, 18],
  ['مشاركون في الورشات', 'Workshop participants', 310, 466]];
const SPANISH = { 'Books translated into Arabic': 'Libros traducidos al árabe',
  'Books translated from Arabic': 'Libros traducidos del árabe',
  'Translator grants': 'Becas para traductores', 'Training workshops': 'Talleres de formación',
  'Workshop participants': 'Participantes en los talleres' };
const change = (a, b) => `${b > a ? '+' : ''}${Math.round((100 * (b - a)) / a)}%`;
const AR = (n) => String(n).replace(/\d/g, (d) => '٠١٢٣٤٥٦٧٨٩'[d]); // the author's ٠–٩
const tableAr = tableOf(['البرنامج', '٢٠٢٤', '٢٠٢٥', 'التغيّر'], FIGURES.map(([ar, , a, b]) =>
  [ar, AR(a), AR(b), AR(change(a, b)).replaceAll('%', '٪')]));
const tableEn = tableOf(t({ en: ['Programme', '2024', '2025', 'Change'],
  es: ['Programa', '2024', '2025', 'Cambio'] }), FIGURES.map(([, en, a, b]) =>
  [t({ en, es: SPANISH[en] }), String(a), String(b), change(a, b)]));
// The English table has a heading of its own and no number: a generated number would print in
// the document's digits, ٢, inside the English block.
const resourceTypes = [...defaultResourceTypes('ar'), { id: 'data', name: 'Data',
  shortLabel: 'Data', captionPrefix: '', numberingTemplate: '', resetOn: 'never',
  counterFormat: 'decimal' }];
const resources = [
  { id: 'figures-ar', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
    table: { model: tableAr }, placement: { position: 'here' },
    caption: 'أرقام البرامج في عامي ٢٠٢٤ و٢٠٢٥' },
  { id: 'figures-en', typeId: 'data', kind: 'table', createdAt: 0, updatedAt: 0,
    table: { model: tableEn, direction: 'ltr', styleId: 'second' },
    placement: { position: 'here' } },
];
// #endregion

// #region cover: the report's two titles on a teal band, each in its own direction
const band = { enabled: true, minHeight: mm(70), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('teal') },
    placement: { anchor: { to: 'bleed', edge: 'top-left' },
      size: { width: mm(216), height: mm(86) } } },
  // A heading's design is set in the flow and mirrored with the page: 'left' is the side the
  // text starts on, the sheet's right in this book, and 'right' its left. Design text takes
  // the document's direction; the English title says 'ltr' and starts from the sheet's left.
  { kind: 'text', id: 'org', content: '{attr.org}', fontFamily: ARABIC, fontSize: pt(12.5),
    fontWeight: 600, color: col('tint'), align: 'start',
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(SIDE), y: mm(16) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: ARABIC, fontSize: pt(50),
    fontWeight: 700, lineHeight: 1.15, color: col('paper'), align: 'start',
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(SIDE), y: mm(27) } } },
  { kind: 'rule', id: 'band-rule', color: col('tint'), thickness: pt(0.5),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(SIDE), y: mm(61) },
      size: { width: mm(170) } } },
  { kind: 'text', id: 'title-2', content: '{attr.second}', direction: 'ltr', fontFamily: LATIN,
    fontSize: pt(15.5), fontWeight: 400, color: col('tint'), align: 'start',
    placement: { anchor: { to: 'page', edge: 'top-right' }, offset: { x: mm(-SIDE), y: mm(66) } } },
] } };
// #endregion

// Screen flow (htmlViewer.overrides): no print heads or folios, and a compact container band.
const [bBox, bOrg, bTitle, bRule, bSub] = band.slot.elements;
const at = (edge, x, y, size) => ({
  anchor: { to: 'container', edge },
  ...(x !== undefined ? { offset: { x: mm(x), y: mm(y) } } : {}),
  ...(size ? { size } : {}),
});
const screen = {
  header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false }, marginTop: pt(0),
    marginBottom: pt(0), advancedDesign: { enabled: true, minHeight: mm(72), slot: { elements: [
      { ...bBox, placement: at('top-left', undefined, undefined,
        { width: 'fill', height: mm(66) }) },
      { ...bOrg, placement: at('top-left', 8, 10) },
      { ...bTitle, fontSize: pt(42), placement: at('top-left', 8, 19) },
      { ...bRule, placement: at('top-left', 8, 47, { width: 'fill' }) },
      { ...bSub, fontSize: pt(12), placement: at('top-right', -8, 52) },
    ] } } }] },
};

const config = {
  locale: 'ar', // written out, never LANG (gotcha: arabic-locale-tag)
  colorPalette, bodyText, resourceTypes,
  page: { width: mm(210), height: mm(280), dpi: 150,
    margins: { top: mm(24), bottom: mm(22), left: mm(SIDE), right: mm(SIDE), mirror: true } },
  layout: { layoutType: 'single' },
  headings: { fontFamily: ARABIC, fontWeight: 700, color: col('teal'), levels: [
    // The report starts on the page it reaches, left or right, with no blank page before it.
    { level: 1, breakBefore: { enabled: true, parity: 'any' }, marginTop: pt(0),
      marginBottom: pt(0), advancedDesign: band },
    { level: 2, fontSize: pt(17), lineHeight: pt(24), marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  headingStyles: [{ id: 'second-head', fontFamily: LATIN, fontSize: pt(10), fontWeight: 600,
    lineHeight: pt(14), color: col('slate'), marginTop: pt(0), marginBottom: pt(6) }],
  paragraphStyles: [second,
    { id: 'colophon', fontFamily: LATIN, fontSize: pt(7.5), lineHeight: pt(11),
      color: col('slate'), textAlign: 'start', firstLineIndent: pt(0), marginTop: pt(14) }],
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    headerBackground: col('teal'), headerColor: col('paper'), headerFontFamily: ARABIC,
    headerFontSize: pt(9.5), bodyFontFamily: ARABIC, bodyFontSize: pt(10), bodyColor: col('ink'),
    cellPadding: mm(1.6) },
  tableStyles: [{ id: 'second', headerBackground: col('slate'), headerFontFamily: LATIN,
    bodyFontFamily: LATIN, bodyFontSize: pt(9), bodyColor: col('slate') }],
  captionStyle: { fontFamily: ARABIC, fontSize: pt(9.5), color: col('ink'), position: 'above',
    labelBold: true, labelColor: col('teal'), labelSeparator: ': ' },
  header: { elements: [
    // Running heads stay physical: Arabic on the right edge, second language on the left.
    { kind: 'text', id: 'run-ar', content: '{author}', pages: 'body',
      fontFamily: ARABIC, fontSize: pt(8.5), fontWeight: 600, color: col('teal'), align: 'right',
      placement: { anchor: { to: 'page', edge: 'top-right' },
        offset: { x: mm(-SIDE), y: mm(11) } } },
    { kind: 'text', id: 'run-second', content: '{subtitle}', pages: 'body', direction: 'ltr',
      fontFamily: LATIN, fontSize: pt(8), fontWeight: 400, color: col('slate'), align: 'left',
      placement: { anchor: { to: 'page', edge: 'top-left' },
        offset: { x: mm(SIDE), y: mm(11.5) } } },
    { kind: 'rule', id: 'head-rule', pages: 'body', color: col('rule'), thickness: pt(0.5),
      placement: { anchor: { to: 'page', edge: 'top-left' },
        offset: { x: mm(SIDE), y: mm(17.5) }, size: { width: mm(170) } } },
  ] },
  footer: { elements: [{ kind: 'text', id: 'folio', content: '{pageNumber}', pages: 'body',
    fontFamily: ARABIC, fontSize: pt(9), fontWeight: 600, color: col('teal'), align: 'center',
    placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-12) } } }] },
  htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md: the Arabic, with English or Spanish

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use, loaded before the build
  'IBM Plex Sans Arabic': ['400', '600', '700'], // ARABIC: text, headings, tables, folios
  'IBM Plex Sans': ['400', '400i', '600', '700'], // LATIN: the second language, its table
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await loadFonts(FONTS, markdown);
// Each Arabic face's letters live in a file of their own (gotcha: arabic-fonts-subset).
await loadArabicFonts(FONTS, markdown + JSON.stringify(resources));
const doc = await withLoadedFonts(() => buildDocument({ markdown, resources }, config),
  { ...kitFonts(FONTS), text: markdown });
showBook(doc, { title: t({ en: 'A bilingual Arabic–English report',
  es: 'Un informe bilingüe árabe-español' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: arabicPdfProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf arabic book · the Cookbook inlines cookbook/_kit/*.js here
