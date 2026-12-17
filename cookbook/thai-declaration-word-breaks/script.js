// ═══ Postext Cookbook · Nº 251 · A Thai text broken between words ════════════════════
// https://postext.dev/en/cookbook/thai-declaration-word-breaks
// Code: MIT · Text: United Nations, Universal Declaration of Human Rights, 1948 (PD)
// Fonts: Noto Thai, Lao, Khmer, Myanmar (SIL OFL) · Needs postext ≥ 1.139.11
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the note on the text ('en' | 'es')
const RECIPE = 'thai-declaration-word-breaks';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Black on warm book paper, with deep indigo for titles, article numbers and rules.
const palette = { ink: '#1c1d22', indigo: '#2b3a67', muted: '#5f6170', paper: '#fcfbf7' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.indigo })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['Noto Serif Thai', 'Noto Sans Thai'];
const [BODY, LEAD] = [11.5, 21]; // pt: tone marks stack over vowels above the letters
const LINE = (LEAD * 25.4) / 72; // mm: one line, 7.41
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, fontFamily, size, placement, extra = {}) => ({ kind: 'text', id,
  content, fontFamily, fontSize: pt(size), color: col('ink'), align: 'center',
  overflow: 'wrap', placement, ...extra });
const rule = (id, y, width) => ({ kind: 'rule', id, direction: 'horizontal', thickness: pt(0.6),
  color: col('indigo'),
  placement: { ...at('container', 'top', 0, y), size: { width: mm(width) } } });

// #region page: 148 × 210 mm (A5); 22 lines of 108 mm
const TRIM = { width: 148, height: 210 }; // mm
const [TOP, INNER, OUTER, LINES] = [22, 17, 23, 22];
const page = {
  width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(TOP), bottom: mm(TRIM.height - TOP - LINES * LINE),
    left: mm(INNER), right: mm(OUTER), mirror: true },
};
// #endregion

// #region answer: locale 'th', a face that covers Thai, and the text ragged right
// Since postext 1.134 a run of Thai, Lao, Khmer or Myanmar breaks between the words of
// ICU's word lists, the dictionaries Chrome's own segmenter reads: never inside a word,
// never before a vowel sign or a tone mark, nor after เ แ โ ใ ไ, written before their
// consonant. buildDocumentWithFonts loads the Thai list (100 KB) the first time a text
// needs it. Thai has no hyphenation: locale 'th' turns it off and names figures and
// tables in Thai. A justified line stretches only its spaces, and Thai keeps a space
// between clauses only, so the text is set ragged right.
const LOCALE = 'th';
const bodyText = { // config.bodyText
  fontFamily: SERIF, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'left', firstLineIndent: em(2), indentAfterHeading: false,
  avoidWidows: true, avoidOrphans: true, avoidRunts: true,
};
// #endregion

// #region heads: the author over the versos, the title over the rectos, folios outside
const SHIFT = (INNER - OUTER) / 2; // mm: the text block's centre is off the page's centre
const head = (id, content, parity, edge, x, y = 11, pages = 'body') => ({ kind: 'text', id,
  content, parity, pages, fontFamily: SANS, fontWeight: 500, fontSize: pt(8),
  color: col('muted'), placement: at('page', edge, x, y) });
const folio = { fontFamily: SERIF, fontWeight: 400, color: col('ink') };
const header = { elements: [
  { ...head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER), ...folio },
  head('verso-author', '{author}', 'even', 'top', -SHIFT),
  head('recto-title', '{title}', 'odd', 'top', SHIFT),
  { ...head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER), ...folio },
] };
const drop = (parity, x) => ({ ...head(`drop-${parity}`, '{pageNumber}', parity, 'bottom', x,
  -12, 'opener'), ...folio });
const footer = { elements: [drop('odd', SHIFT), drop('even', -SHIFT)] };
// #endregion

// #region opener: the title sunk on a recto; each article numbered on a line of its own
const opener = { id: 'opener', breakBefore: { enabled: true, parity: 'odd' }, marginBottom: pt(0),
  advancedDesign: { enabled: true, minHeight: pt(6 * LEAD), slot: { elements: [
    text('title', '{titleText}', SANS, 18, { ...at('container', 'top', 0, 1.4 * LINE),
      size: { width: 'fill' } }, { color: col('indigo'), fontWeight: 600, lineHeight: 1.5 }),
    rule('rule', 4.6 * LINE, 12),
  ] } } };
const article = { id: 'article', marginTop: pt(LEAD / 2), marginBottom: pt(0),
  advancedDesign: { enabled: true, minHeight: pt(1.5 * LEAD), slot: { elements: [
    text('number', '{titleText}', SANS, 10, at('container', 'top', 0, 0),
      { color: col('indigo'), fontWeight: 600, lineHeight: pt(LEAD) }),
  ] } } };
// #endregion

// #region neighbours: Article 1 in Lao, Khmer and Burmese, each in a face of its script
// The same word lists break Lao, Khmer and Myanmar: a paragraph style names each face.
// Khmer and Burmese stack their consonants and need a taller line than Thai.
const neighbours = { id: 'neighbours', breakBefore: { enabled: true, parity: 'any' },
  marginBottom: pt(8), advancedDesign: { enabled: true, minHeight: pt(2.6 * LEAD), slot: {
    elements: [
      text('title', '{titleText}', SANS, 11, at('container', 'top', 0, 0.5 * LINE),
        { color: col('indigo'), fontWeight: 600, lineHeight: pt(LEAD) }),
      rule('rule', 2 * LINE, 12),
    ] } } };
const scriptLabel = { id: 'script-label', fontFamily: SANS, fontSize: pt(8.5), lineHeight: pt(12),
  fontWeight: 600, color: col('indigo'), marginTop: pt(0), marginBottom: pt(0) };
const script = (id, fontFamily, size, lineHeight) => ({ id, fontFamily, fontSize: pt(size),
  lineHeight: pt(lineHeight), firstLineIndent: pt(0), marginBottom: pt(10) });
const NEIGHBOURS = [script('lao', 'Noto Serif Lao', BODY, 20),
  script('khmer', 'Noto Serif Khmer', 11.2, 22), script('myanmar', 'Noto Sans Myanmar', 10.5, 23)];
// #endregion

// #region front: the title page and, behind it, the note on the text
const front = (id, elements, { minHeight, ...extra } = {}) => ({ id,
  breakBefore: { enabled: true, parity: 'any' }, marginBottom: pt(0),
  header: { elements: [] }, footer: { elements: [] }, ...extra,
  advancedDesign: { enabled: true, ...(minHeight && { minHeight }), slot: { elements } } });
const titlePage = front('title-page', [
  text('author', '{author}', SANS, 11, at('container', 'top', 0, 3 * LINE),
    { fontWeight: 500, color: col('muted') }),
  text('title', '{titleText}', SANS, 18, { ...at('container', 'top', 0, 5.4 * LINE),
    size: { width: 'fill' } }, { color: col('indigo'), fontWeight: 600, lineHeight: 1.5 }),
  text('subtitle', '{subtitle}', SERIF, 12, at('container', 'top', 0, 7.6 * LINE)),
  rule('rule', 9.4 * LINE, 14),
  text('from', '{attr.from}', SANS, 9, at('container', 'top', 0, 19.5 * LINE),
    { fontWeight: 500, color: col('muted') }),
]);
const notePage = front('note-page', [text('label', '{titleText}', SANS, 8.5,
  at('container', 'top', 0, 5.5 * LINE), { fontWeight: 600, color: col('indigo') })],
{ minHeight: pt(7.5 * LEAD) });
const headingStyles = [titlePage, notePage, opener, article, neighbours, scriptLabel];
// #endregion

const paragraphStyles = [
  { id: 'note', fontSize: pt(9), lineHeight: pt(15), color: col('muted'),
    firstLineIndent: em(1.5) },
  { id: 'colophon', fontSize: pt(7.5), lineHeight: pt(12), color: col('muted'),
    textAlign: 'center', firstLineIndent: pt(0), marginTop: pt(LEAD), hyphenation: false },
  ...NEIGHBOURS,
];

// Screen edition (htmlViewer.overrides): continuous flow, compact heads, no print folios.
const sMove = (s, h, ys, extra = {}) => ({ ...s, breakBefore: { enabled: false }, ...extra,
  advancedDesign: { enabled: true, minHeight: mm(h), slot: {
    elements: s.advancedDesign.slot.elements.map((e, i) => ({ ...e,
      placement: { ...e.placement, offset: { x: mm(0), y: mm(ys[i]) } } })) } } });
const screen = { header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false } }] },
  headingStyles: [
    sMove(titlePage, 44, [2, 11, 22, 31, 35], { marginBottom: pt(LEAD) }),
    sMove(notePage, 10, [0], { marginTop: pt(LEAD), marginBottom: pt(4) }),
    sMove(opener, 22, [0, 15], { marginTop: pt(2 * LEAD), marginBottom: pt(0) }), article,
    sMove(neighbours, 17, [0, 11], { marginTop: pt(2 * LEAD), marginBottom: pt(8) }), scriptLabel,
  ] };
const config = {
  locale: LOCALE, colorPalette, page, bodyText, paragraphStyles, headingStyles, header, footer,
  layout: { layoutType: 'single' }, htmlViewer: { overrides: screen },
  headings: { fontFamily: SANS, fontWeight: 600,
    levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = [/* @content */ '', /* @content:text */ ''].join('\n\n');

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use
  'Noto Serif Thai': ['400'], 'Noto Sans Thai': ['500', '600'],
  'Noto Serif Lao': ['400'], 'Noto Serif Khmer': ['400'], 'Noto Sans Myanmar': ['400'],
};

// #region fonts: Fontsource keeps each script's letters in a file of their own
// The fonts block loads latin/latin-ext; each script's letters live in its own file.
const SCRIPTS = { // Fontsource's file and unicode-range, as its stylesheets declare them
  thai: ['U+02D7,U+0303,U+0331,U+0E01-0E5B,U+200C-200D,U+25CC', 0xe01, 0xe5b],
  lao: ['U+0E81-0EDF,U+200C-200D,U+25CC', 0xe81, 0xedf],
  khmer: ['U+1780-17FF,U+19E0-19FF,U+200C-200D,U+25CC', 0x1780, 0x19ff],
  myanmar: ['U+1000-109F,U+200C-200D,U+25CC,U+A92E,U+A9E0-A9FE,U+AA60-AA7F', 0x1000, 0xaa7f],
};
const scriptOf = (family) => Object.keys(SCRIPTS).find((s) => family.toLowerCase().endsWith(s));
const scriptUrl = async (family, weight, style, id = fontsourceId(family)) =>
  `${await fontsourceAt(id)}files/${id}-${scriptOf(family)}-${weight}-${style}.woff2`;
const fonts = { ...kitFonts(FONTS), resolve: async (family, weight, style, request = {}) => {
  const files = await fontsourceResolver(family, weight, style, request);
  return files && scriptOf(family) ? [...files, { source: await scriptUrl(family, weight, style),
    unicodeRange: SCRIPTS[scriptOf(family)][0] }] : files;
} };
const pdfFonts = async (family, weight, style, request) => {
  const first = await fontsourceProvider(family, weight, style, request);
  const files = Array.isArray(first) ? first : [first];
  const [range, low, high] = SCRIPTS[scriptOf(family)] ?? [];
  const cps = [...(request?.codePoints ?? [])];
  if (!range || !cps.some((cp) => cp >= low && cp <= high)) return first;
  const res = await fetch(await scriptUrl(family, weight, 'normal'));
  if (!res.ok) throw new Error(`Fontsource has no ${scriptOf(family)} file for ${family}`);
  const bytes = await decompressWoff2(new Uint8Array(await res.arrayBuffer()));
  return [...files, Object.assign(bytes, { unicodeRange: range, order: files.length })];
};
// #endregion

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, fonts);
showPages(doc, { title: 'ปฏิญญาสากลว่าด้วยสิทธิมนุษยชน' });
offerPdf(() => renderToPdf(doc, { fontProvider: pdfFonts }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
