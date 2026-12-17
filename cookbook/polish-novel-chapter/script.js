// ═══ Postext Cookbook · Nº 241 · A Polish novella set by Polish rules ══════════════════
// https://postext.dev/en/cookbook/polish-novel-chapter
// Code: MIT · Text: H. Sienkiewicz, Latarnik, III, Pisma t. V, 1883 (PD, pl.wikisource)
// Fonts: Poltawski Nowy, Brygada 1918 (SIL OFL 1.1) · Needs postext ≥ 1.139.9
import {
  buildDocumentWithFonts, renderPageToCanvas, applyDesign, compositionConventionDesign,
  compositionConventionFor,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the note on the text ('en' | 'es')
const RECIPE = 'polish-novel-chapter';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Black on a warm book paper and the dark red of a Warsaw title page of the eighties.
const palette = {
  ink: '#1d1a17', // text, folios
  red: '#8f2a1e', // the title, the part numeral, the rules
  muted: '#675f57', // running heads, the note on the text, the colophon
  paper: '#fbf7ef', // a cream book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'red (defaults)', value: { hex: palette.red, model: 'hex' } },
];
// Antykwa Półtawskiego, drawn for Polish in the twenties, and the type of the 1918 centenary.
const [TEXT, DISPLAY] = ['Poltawski Nowy', 'Brygada 1918'];
const [BODY, LEAD] = [10.4, 14.2]; // pt
const LINE = (LEAD * 25.4) / 72; // mm: one line, 5.01
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, fontFamily, size, placement, extra = {}) => ({ kind: 'text', id,
  content, fontFamily, fontSize: pt(size), color: col('ink'), align: 'center',
  overflow: 'wrap', placement, ...extra });
const caps = (size, tracking, color = 'muted') => ({ fontFamily: DISPLAY, fontSize: pt(size),
  fontWeight: 500, letterSpacing: pt(tracking), textTransform: 'uppercase', color: col(color) });

// #region page: 125 × 195 mm, a pocket book; 30 lines of 85 mm
const TRIM = { width: 125, height: 195 }; // mm
const [TOP, INNER, OUTER, LINES] = [20, 17, 23, 30];
const page = {
  width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(TOP), bottom: mm(TRIM.height - TOP - LINES * LINE),
    left: mm(INNER), right: mm(OUTER), mirror: true },
};
// 85 mm hold about 50 letters of Poltawski at 10.4 pt: a measure that divides words often.
// #endregion

// #region answer: Polish patterns, one-letter words kept off the line end, „…” quotes
// locale 'pl' hyphenates by the Polish patterns of hyph-utf8 (since postext 1.127), two
// letters at least on either side of a break. The Polish composition convention adds what
// a Polish editor marks by hand: no a, i, o, u, w or z at the end of a line (wordTies), and
// the straight quotes of the Markdown set as „…” and «…» (typography.quotes: 'auto').
const LOCALE = 'pl';
const bodyText = { // config.bodyText
  fontFamily: TEXT, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  firstLineIndent: em(1.5), indentAfterHeading: false,
  // Ties tighten a narrow line: spaces from 0.8 to 1.7 of the face's own, then tracking.
  minWordSpacing: 0.8, maxWordSpacing: 1.7, maxJustifyTracking: 14, avoidRunts: true,
  // The lines Skawiński reads, upright and indented, as Polish books quote verse.
  blockquote: { color: col('ink'), italic: false, indent: em(1), firstLineIndent: pt(0) },
};
const polish = compositionConventionDesign(compositionConventionFor(LOCALE));
// polish.config: { bodyText: { wordTies: 'avoid' }, typography: { quotes: 'auto' } }
// A tie the breaker may give up costs 50,000 demerits, a one-letter word half that: in an
// 85 mm line two i's still ended lines. Forty times as much keeps every one of them off,
// and hyphenateAcrossColumns keeps a word from splitting across a page turn.
polish.config.bodyText.wordTiePenalty = 2000000;
polish.config.bodyText.hyphenateAcrossColumns = false;
// #endregion

// #region heads: the author over the versos, the title over the rectos, folios outside
const SHIFT = (INNER - OUTER) / 2; // mm: the text block's centre is off the page's centre
const head = (id, content, parity, edge, x, y = 11, pages = 'body') => ({
  kind: 'text', id, content, parity, pages, ...caps(7.2, 1.3), placement: at('page', edge, x, y),
});
const folio = { fontFamily: TEXT, fontWeight: 400, letterSpacing: pt(0), color: col('ink') };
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

// #region opener: the part's numeral, sunk eight lines, under the title of the story
// # III {style="part"}: the heading's text is the numeral; {title} comes from the front matter.
const part = { id: 'part', breakBefore: { enabled: true, parity: 'odd' },
  fontFamily: DISPLAY, fontSize: pt(24), fontWeight: 500, color: col('red'),
  marginBottom: pt(0),
  advancedDesign: { enabled: true, minHeight: pt(9 * LEAD), slot: { elements: [
    text('book', '{title}', DISPLAY, 8, at('container', 'top', 0, 2 * LINE), caps(8, 2.2)),
    text('numeral', '{titleText}', DISPLAY, 28, at('container', 'top', 0, 3.4 * LINE),
      { color: col('red'), fontWeight: 500, lineHeight: 1 }),
    { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.5), color: col('red'),
      placement: { ...at('container', 'top', 0, 6.4 * LINE), size: { width: mm(12) } } },
  ] } } };
// #endregion

// #region front: the title page and, behind it, the note on the text
const front = (id, elements, { minHeight, ...extra } = {}) => ({ id,
  breakBefore: { enabled: true, parity: 'any' }, marginBottom: pt(0),
  header: { elements: [] }, footer: { elements: [] }, ...extra,
  advancedDesign: { enabled: true, ...(minHeight && { minHeight }), slot: { elements } } });
const headingStyles = [
  front('title-page', [
    text('author', '{author}', DISPLAY, 10, at('container', 'top', 0, 5 * LINE),
      caps(10, 2.4, 'ink')),
    text('title', '{titleText}', DISPLAY, 34, { ...at('container', 'top', 0, 8 * LINE),
      size: { width: 'fill' } }, { color: col('red'), fontWeight: 600, lineHeight: 1.1 }),
    text('subtitle', '{subtitle}', TEXT, 12, at('container', 'top', 0, 12.4 * LINE),
      { italic: true }),
    { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.5), color: col('red'),
      placement: { ...at('container', 'top', 0, 14.6 * LINE), size: { width: mm(14) } } },
    text('year', '{attr.year}', DISPLAY, 9, at('container', 'top', 0, 26 * LINE), caps(9, 2)),
  ], { fontFamily: DISPLAY, fontSize: pt(28), fontWeight: 600, color: col('red') }),
  front('note-page', [text('label', '{titleText}', DISPLAY, 7.5,
    at('container', 'top', 0, 14 * LINE), caps(7.5, 1.6, 'red'))],
  { minHeight: pt(16 * LEAD), ...caps(9, 1.6, 'red') }),
  part,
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
    sFit(headingStyles[0], 50, [sTop(2), sTop(11, { width: 'fill' }), sTop(27),
      sTop(36, { width: mm(14) }), sTop(41)], 6),
    sFit(headingStyles[1], 6, [sTop(0)], 2, 2),
    sFit(part, 25, [sTop(0), sTop(6), sTop(20, { width: mm(12) })], 6, 10),
  ] };

const paragraphStyles = [
  // The note is in the edition's language: `lang` on its container picks patterns, quotes and ties.
  { id: 'note', fontSize: pt(8.8), lineHeight: pt(12), color: col('muted'),
    italicColor: col('muted'), firstLineIndent: pt(0) },
  { id: 'colophon', fontSize: pt(7.2), lineHeight: pt(10), color: col('muted'),
    italicColor: col('muted'), textAlign: 'center', firstLineIndent: pt(0),
    marginTop: pt(LEAD), hyphenation: { enabled: false } },
];

const config = {
  locale: LOCALE, // written out, never LANG: the story is Polish in every edition
  colorPalette, page, bodyText, paragraphStyles, headingStyles, header, footer,
  layout: { layoutType: 'single' }, // the default is two columns
  htmlViewer: { overrides: screen },
  headings: { // print designs paint every title; reflowable EPUB uses these traits
    fontFamily: DISPLAY, fontWeight: 500, color: col('red'), textAlign: 'center',
    levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }],
  },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The title page and the note (content.<lang>.md), then part III (content.text.en.md).
const markdown = [/* @content */ '', /* @content:text */ ''].join('\n\n');

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use, with the latin-ext files Polish letters need
  'Poltawski Nowy': ['400', '400i'], // TEXT: the story, the note, the folios
  'Brygada 1918': ['500', '600'], // DISPLAY: the title page, the opener, the running heads
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// The convention goes on last: applyDesign sets the slots it names and resets the others.
const doc = await buildDocumentWithFonts({ markdown }, applyDesign(config, polish),
  kitFonts(FONTS));
showPages(doc, { title: 'Latarnik' });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
