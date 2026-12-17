// ═══ Postext Cookbook · Nº 248 · A Hindi story set in Devanagari ══════════════════════
// https://postext.dev/en/cookbook/hindi-story-chapter
// Code: MIT · Text: Premchand, Bade Ghar ki Beti, Prem-Dvadashi, 1938 (PD, hi.wikisource)
// Fonts: Noto Serif Devanagari, Noto Sans Devanagari (SIL OFL 1.1) · Needs postext ≥ 1.139.9
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the note on the text ('en' | 'es')
const RECIPE = 'hindi-story-chapter';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Black on a warm book paper, and the dark red of kattha for the titles and rules.
const palette = { ink: '#1f1b18', red: '#7a2331', muted: '#675e56', paper: '#fbf6ec' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'red (defaults)', value: { hex: palette.red, model: 'hex' } },
];
// A serif for the reading text, its sans for the heads. Neither is tracked or set in
// capitals: letter spacing would cut the head line (shirorekha) that joins the letters.
const [SERIF, SANS] = ['Noto Serif Devanagari', 'Noto Sans Devanagari'];
const [BODY, LEAD] = [11, 18]; // pt: vowel signs above and below the line need the room
const LINE = (LEAD * 25.4) / 72; // mm: one line, 6.35
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, fontFamily, size, placement, extra = {}) => ({ kind: 'text', id,
  content, fontFamily, fontSize: pt(size), color: col('ink'), align: 'center',
  overflow: 'wrap', placement, ...extra });
const rule = (id, y, width) => ({ kind: 'rule', id, direction: 'horizontal', thickness: pt(0.6),
  color: col('red'), placement: { ...at('container', 'top', 0, y), size: { width: mm(width) } } });

// #region page: 140 × 216 mm, demy octavo; 27 lines of 102 mm
const TRIM = { width: 140, height: 216 }; // mm
const [TOP, INNER, OUTER, LINES] = [20, 17, 21, 27];
const page = {
  width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(TOP), bottom: mm(TRIM.height - TOP - LINES * LINE),
    left: mm(INNER), right: mm(OUTER), mirror: true },
};
// 102 mm hold about twelve words of Hindi at 11 pt, so a justified line has few spaces
// to stretch: dividing a long word now and then keeps them even.
// #endregion

// #region answer: locale 'hi', and a face that covers Devanagari
// Since postext 1.134 the layout measures each word as HarfBuzz shapes it (conjuncts, half
// forms, reph, the i sign drawn before its consonant), and the PDF draws those glyphs, each
// word in an /ActualText span, so copying and searching give the text as it was typed.
// locale 'hi' picks the Hindi patterns of hyph-utf8 (Santhosh Thottingal, MIT): a word
// divides only between syllables, never between a consonant and its vowel sign, virama or
// nukta, nor inside a conjunct, with two letters or signs at least on either side.
const LOCALE = 'hi';
const bodyText = { // config.bodyText
  fontFamily: SERIF, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'justify', firstLineIndent: em(1.5), indentAfterHeading: false, avoidRunts: true,
  minWordSpacing: 0.8, maxWordSpacing: 1.6,
  hyphenation: { lastWord: 'avoid' }, hyphenateAcrossColumns: false,
};
// #endregion

// #region heads: the author over the versos, the title over the rectos, folios outside
const SHIFT = (INNER - OUTER) / 2; // mm: the text block's centre is off the page's centre
const head = (id, content, parity, edge, x, y = 11, pages = 'body') => ({
  kind: 'text', id, content, parity, pages, fontFamily: SANS, fontWeight: 500,
  fontSize: pt(8), color: col('muted'), placement: at('page', edge, x, y),
});
const folio = { fontFamily: SERIF, fontWeight: 400, color: col('ink') };
const header = { elements: [
  { ...head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER), ...folio },
  head('verso-author', '{author}', 'even', 'top', -SHIFT),
  head('recto-title', '{title}', 'odd', 'top', SHIFT),
  { ...head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER), ...folio },
] };
const drop = (parity, x) => ({ ...head(`drop-${parity}`, '{pageNumber}', parity, 'bottom', x,
  -10, 'opener'), ...folio });
const footer = { elements: [drop('odd', SHIFT), drop('even', -SHIFT)] };
// #endregion

// #region opener: the author and the title, sunk on a recto; the sections numbered (२)
const story = { id: 'story', breakBefore: { enabled: true, parity: 'odd' },
  fontFamily: SERIF, fontSize: pt(24), fontWeight: 600, color: col('red'),
  marginBottom: pt(0), advancedDesign: { enabled: true, minHeight: pt(8 * LEAD), slot: {
    elements: [
      text('author', '{author}', SANS, 10, at('container', 'top', 0, 1.6 * LINE),
        { fontWeight: 500, color: col('muted') }),
      text('title', '{titleText}', SERIF, 24, at('container', 'top', 0, 3.2 * LINE),
        { color: col('red'), fontWeight: 600, lineHeight: 1.4 }),
      rule('rule', 6.4 * LINE, 12),
    ] } } };
// ## (२): the edition's own numbers, a line of space above and below. Half a line of margin
// and the number half a line down keep it on the line grid.
const section = { id: 'section', marginTop: pt(LEAD / 2), marginBottom: pt(0),
  fontFamily: SANS, fontSize: pt(10.5), fontWeight: 500, color: col('red'),
  advancedDesign: { enabled: true, minHeight: pt(2 * LEAD), slot: { elements: [
    text('number', '{titleText}', SANS, 10, at('container', 'top', 0, LINE / 2),
      { color: col('red'), fontWeight: 500, lineHeight: pt(LEAD) }),
  ] } } };
// #endregion

// #region front: the title page and, behind it, the note on the text
const front = (id, elements, { minHeight, ...extra } = {}) => ({ id,
  breakBefore: { enabled: true, parity: 'any' }, marginBottom: pt(0),
  header: { elements: [] }, footer: { elements: [] }, ...extra,
  advancedDesign: { enabled: true, ...(minHeight && { minHeight }), slot: { elements } } });
const headingStyles = [
  front('title-page', [
    text('author', '{author}', SANS, 12, at('container', 'top', 0, 4 * LINE),
      { fontWeight: 500 }),
    text('title', '{titleText}', SERIF, 32, { ...at('container', 'top', 0, 6.6 * LINE),
      size: { width: 'fill' } }, { color: col('red'), fontWeight: 600, lineHeight: 1.4 }),
    text('subtitle', '{subtitle}', SERIF, 13, at('container', 'top', 0, 10.6 * LINE)),
    rule('rule', 12.8 * LINE, 14),
    text('from', '{attr.from}', SANS, 9, at('container', 'top', 0, 24 * LINE),
      { fontWeight: 500, color: col('muted') }),
  ], { fontFamily: SERIF, fontSize: pt(28), fontWeight: 600, color: col('red') }),
  front('note-page', [text('label', '{titleText}', SANS, 8.5,
    at('container', 'top', 0, 11 * LINE), { fontWeight: 600, color: col('red') })],
  { minHeight: pt(13 * LEAD), fontFamily: SANS, fontSize: pt(9.5), fontWeight: 600,
    color: col('red') }),
  story, section,
];
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow, compact openers, no print heads/folios.
const sTop = (y, size) => ({ ...at('container', 'top', 0, y), ...(size && { size }) });
const sFit = (s, h, pos, mb = 6, mt = 0) => ({ ...s, breakBefore: { enabled: false },
  marginBottom: mm(mb), ...(mt && { marginTop: mm(mt) }), advancedDesign: { enabled: true,
    minHeight: mm(h), slot: { elements: s.advancedDesign.slot.elements.map((e, j) => ({ ...e,
      placement: pos[j] })) } } });
const screen = { header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false } }] },
  headingStyles: [
    sFit(headingStyles[0], 50, [sTop(1), sTop(10, { width: 'fill' }), sTop(27),
      sTop(37, { width: mm(14) }), sTop(42)], 4),
    sFit(headingStyles[1], 6, [sTop(0)], 2, 2),
    sFit(story, 28, [sTop(0), sTop(6), sTop(24, { width: mm(12) })], 2, 6), section,
  ] };

const paragraphStyles = [
  // The note is in the edition's language: `lang` on its container picks its patterns.
  { id: 'note', fontSize: pt(9), lineHeight: pt(14), color: col('muted'), firstLineIndent: pt(0) },
  { id: 'colophon', fontSize: pt(7.5), lineHeight: pt(11), color: col('muted'),
    textAlign: 'center', firstLineIndent: pt(0), marginTop: pt(LEAD),
    hyphenation: { enabled: false } },
];

const config = {
  locale: LOCALE, // written out, never LANG: the story is Hindi in every edition
  colorPalette, page, bodyText, paragraphStyles, headingStyles, header, footer,
  layout: { layoutType: 'single' }, // the default is two columns
  htmlViewer: { overrides: screen },
  headings: { // print designs paint every title; reflowable EPUB uses these traits
    fontFamily: SERIF, fontWeight: 600, color: col('red'), textAlign: 'center',
    levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }],
  },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The title page and the note (content.<lang>.md), then the story (content.text.en.md).
const markdown = [/* @content */ '', /* @content:text */ ''].join('\n\n');

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use
  'Noto Serif Devanagari': ['400', '600'], // SERIF: the story, the note, the titles
  'Noto Sans Devanagari': ['500', '600'], // SANS: the heads, the section numbers, labels
};

// #region fonts: Fontsource keeps the Devanagari letters in a file of their own
// The fonts block loads a face's latin file (and latin-ext, greek); the letters, the
// danda and the signs are in its `devanagari` file, added here for the screen and the PDF.
// HarfBuzz shapes a word from that one file, so a conjunct never mixes two fonts.
const DEVANAGARI = 'U+0900-097F,U+1CD0-1CF9,U+200C-200D,U+20A8,U+20B9,U+20F0,U+25CC,'
  + 'U+A830-A839,U+A8E0-A8FF,U+11B00-11B09'; // as Fontsource's stylesheets declare it
const devanagariUrl = async (family, weight, style, id = fontsourceId(family)) =>
  `${await fontsourceAt(id)}files/${id}-devanagari-${weight}-${style}.woff2`;
const fonts = { ...kitFonts(FONTS), resolve: async (family, weight, style, request = {}) => {
  const [files, dev] = await Promise.all([fontsourceResolver(family, weight, style, request),
    devanagariUrl(family, weight, style)]);
  return files && [...files, { source: dev, unicodeRange: DEVANAGARI }];
} };
const pdfFonts = async (family, weight, style, request) => {
  const first = await fontsourceProvider(family, weight, style, request);
  const files = Array.isArray(first) ? first : [first];
  if (![...(request?.codePoints ?? [])].some((cp) => cp >= 0x900 && cp <= 0x97f)) return first;
  const res = await fetch(await devanagariUrl(family, weight, 'normal'));
  if (!res.ok) throw new Error(`Fontsource has no Devanagari file for ${family} ${weight}`);
  const bytes = await decompressWoff2(new Uint8Array(await res.arrayBuffer()));
  return [...files, Object.assign(bytes, { unicodeRange: DEVANAGARI, order: files.length })];
};
// #endregion

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, fonts);
showPages(doc, { title: 'बड़े घर की बेटी' });
offerPdf(() => renderToPdf(doc, { fontProvider: pdfFonts }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
