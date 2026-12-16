// ═══ Postext Cookbook · Nº 201 · A Greek novel page, hyphenated in monotonic Greek ═══════
// https://postext.dev/en/cookbook/monotonic-greek-novel
// Code: MIT · Text: K. Theotokis, Η τιμή και το χρήμα, 1914 (PD, el.wikisource) · Pictures: none
// Fonts: Literata, GFS Didot (SIL OFL 1.1) · Needs postext ≥ 1.139.1
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the note on the text ('en' | 'es' | 'el')
const RECIPE = 'monotonic-greek-novel';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Black text on an ivory paper and one blue-grey accent, as the Athens literary presses
// set their novels between the wars.
const palette = {
  ink: '#1f1d1b', // text
  accent: '#2f4f6b', // chapter numeral, rules, the title on the title page
  muted: '#6a645c', // running heads, the note on the text, the colophon
  paper: '#fbf8f1', // an ivory book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
const [TEXT, DISPLAY] = ['Literata', 'GFS Didot']; // a text face with Greek; a Greek Didot
const [BODY, LEAD] = [9.7, 14.2]; // pt
const LINE = (LEAD * 25.4) / 72; // mm: one line, 5.01
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
// Hung under another element, centred on it.
const under = (id, y) => ({ anchor: { to: id, edge: 'below', at: 'center' },
  offset: { y: mm(y) } });
const text = (id, content, fontFamily, size, placement, extra = {}) => ({ kind: 'text', id,
  content, fontFamily, fontSize: pt(size), color: col('ink'), align: 'center',
  overflow: 'wrap', placement, ...extra });
const rule = (id, y, width) => ({ kind: 'rule', id, direction: 'horizontal', thickness: pt(0.5),
  color: col('accent'),
  placement: { ...at('container', 'top', 0, y), size: { width: mm(width) } } });

// #region page: a 13.5 × 20.5 cm novel; the text block holds 31 whole lines
const TRIM = { width: 135, height: 205 }; // mm
const [TOP, INNER, OUTER, LINES] = [20, 17, 20, 31];
const page = {
  width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(TOP), bottom: mm(TRIM.height - TOP - LINES * LINE),
    left: mm(INNER), right: mm(OUTER), mirror: true }, // left is the inner margin on a recto
};
// 98 mm of measure: about 61 characters of Literata, nine or ten Greek words.
// #endregion

// #region answer: monotonic Greek, justified and hyphenated by its own patterns
// locale 'el' picks the monotonic patterns, which keep the digraphs and the diphthongs
// whole (μπρά-τσα, ευ-τυ-χί-α) and divide between two consonants the way a Greek school
// grammar does (κάρ-βου-να, αν-θρώ-πους). The same tag gives the Greek labels and tags the
// PDF as Greek. The defaults justify, hyphenate in config.locale and break by Knuth–Plass.
const LOCALE = 'el';
const bodyText = { // config.bodyText
  fontFamily: TEXT, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  firstLineIndent: em(1.2), indentAfterHeading: false,
  // Two letters at least on either side of a break (ξα-νά, not ξ-ανά), no divided last word,
  // and no page that ends on a divided word. Greek words run long: spaces from 0.7× to 1.6×
  // of the face's own, then up to 12‰ of tracking, with graded runt avoidance.
  hyphenation: { leftMin: 2, rightMin: 2, lastWord: 'avoid' }, hyphenateAcrossColumns: false,
  maxWordSpacing: 1.6, minWordSpacing: 0.7, maxJustifyTracking: 12,
  avoidRunts: true, runtMinCharacters: 22, gradedRuntPenalty: true,
};
// #endregion

// #region caps: running heads in capitals, which drop the tonos by themselves
// textTransform 'uppercase' in a Greek document writes ΚΩΝΣΤΑΝΤΙΝΟΣ ΘΕΟΤΟΚΗΣ for
// Κωνσταντίνος Θεοτόκης: Greek capitals carry no accent, and the engine removes the tonos
// (and keeps a dialytika, ΑΫΠΝΙΑ) as it sets the letters. The Markdown keeps the accents,
// so search and the PDF's text read the words as written.
const caps = (size, tracking, color = 'muted') => ({ fontFamily: TEXT, fontSize: pt(size),
  fontWeight: 500, letterSpacing: pt(tracking), textTransform: 'uppercase', color: col(color) });
const SHIFT = (INNER - OUTER) / 2; // mm: the text block's centre is off the page's centre
const head = (id, content, parity, edge, x, y = 11.5, pages = 'body') => ({
  kind: 'text', id, content, parity, pages, ...caps(7.5, 1.4), placement: at('page', edge, x, y),
});
const folio = { fontWeight: 400, letterSpacing: pt(0), color: col('ink') }; // digits: no case
const header = { elements: [
  { ...head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER), ...folio },
  head('verso-author', '{author}', 'even', 'top', -SHIFT),
  head('recto-title', '{title}', 'odd', 'top', SHIFT),
  { ...head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER), ...folio },
] };
const drop = (parity, x) => ({ ...head(`drop-${parity}`, '{pageNumber}', parity, 'bottom', x,
  -11, 'opener'), ...folio });
const footer = { elements: [drop('odd', SHIFT), drop('even', -SHIFT)] };
// #endregion

// #region opener: the chapter's numeral in Didot, sunk ten lines, under the book's title
// # Αʹ {style="chapter"}: the numeral is the heading's text, a capital and the Greek numeral
// sign ʹ (U+0374), as Greek books number their chapters.
const chapter = { id: 'chapter', breakBefore: { enabled: true, parity: 'odd' },
  fontFamily: DISPLAY, fontSize: pt(28), color: col('accent'),
  marginBottom: pt(0), // the opener's own height already ends on a line
  advancedDesign: { enabled: true, minHeight: pt(10 * LEAD), slot: { elements: [
    text('book', '{title}', TEXT, 8, at('container', 'top', 0, 2 * LINE),
      caps(8, 2.2, 'muted')),
    text('numeral', '{titleText}', DISPLAY, 30, at('container', 'top', 0, 3.6 * LINE),
      { color: col('accent'), lineHeight: 1 }),
    rule('rule', 6.4 * LINE, 10),
  ] } },
};
// #endregion

// #region front: the title page and, behind it, the note on the text
const front = (id, elements, { minHeight, ...extra } = {}) => ({ id,
  breakBefore: { enabled: true, parity: 'any' }, marginBottom: pt(0),
  header: { elements: [] }, footer: { elements: [] }, ...extra,
  advancedDesign: { enabled: true, ...(minHeight && { minHeight }), slot: { elements } } });
const headingStyles = [
  front('title-page', [
    text('author', '{author}', TEXT, 9.5, at('container', 'top', 0, 6 * LINE),
      caps(9.5, 2.4, 'ink')),
    // The title wraps in a long book; the subtitle and the rule hang from whatever it takes.
    text('title', '{titleText}', DISPLAY, 27, { ...at('container', 'top', 0, 9 * LINE),
      size: { width: 'fill' } }, { color: col('accent'), lineHeight: 1.15 }),
    text('subtitle', '{subtitle}', DISPLAY, 13, under('#title', 3)),
    { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.5), color: col('accent'),
      placement: { ...under('#subtitle', 6), size: { width: mm(14) } } },
    text('date', '{attr.year}', TEXT, 9, at('container', 'top', 0, 26 * LINE),
      { color: col('muted') }),
  ], { fontFamily: DISPLAY, fontSize: pt(24), color: col('accent') }),
  // The note sits low on the verso behind the title page, under a small label.
  front('note-page', [text('label', '{titleText}', TEXT, 7.5,
    at('container', 'top', 0, 15 * LINE), caps(7.5, 1.6, 'accent'))],
  { minHeight: pt(17 * LEAD), ...caps(9, 1.6, 'accent') }),
  chapter,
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
    sFit(headingStyles[0], 48, [sTop(2), sTop(10, { width: 'fill' }), under('#title', 3),
      { ...under('#subtitle', 5), size: { width: mm(14) } }, under('#rule', 4)], 8),
    sFit(headingStyles[1], 6, [sTop(0)], 2, 2),
    sFit(chapter, 28, [sTop(0), sTop(7), sTop(21, { width: mm(10) })], 6, 10),
  ] };

const paragraphStyles = [
  // The note is in the edition's language, hyphenated with that language's patterns.
  { id: 'note', fontSize: pt(8.5), lineHeight: pt(LEAD * 0.85), color: col('muted'),
    italicColor: col('muted'), textAlign: 'left', firstLineIndent: pt(0),
    hyphenation: { locale: LANG } },
  { id: 'colophon', fontSize: pt(7), lineHeight: pt(10), color: col('muted'),
    italicColor: col('muted'), textAlign: 'center', firstLineIndent: pt(0),
    marginTop: pt(LEAD), hyphenation: { enabled: false } },
];

const config = {
  locale: LOCALE, // written out, never LANG: the novel is Greek in every edition
  colorPalette, page, bodyText, paragraphStyles, headingStyles, header, footer,
  layout: { layoutType: 'single' }, // the default is two columns
  htmlViewer: { overrides: screen },
  headings: { // print designs paint every title; reflowable EPUB uses these traits
    fontFamily: DISPLAY, fontWeight: 400, color: col('accent'), textAlign: 'center',
    levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }],
  },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The title page and the note (content.<lang>.md), then chapter Αʹ (content.text.<lang>.md).
const markdown = [/* @content */ '', /* @content:text */ ''].join('\n\n');

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use, loaded before the build
  Literata: ['400', '400i', '500'], // TEXT: the novel, the note, the heads and the folios
  'GFS Didot': ['400'], // DISPLAY: the title and the chapter numeral
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: 'Η τιμή και το χρήμα' });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
