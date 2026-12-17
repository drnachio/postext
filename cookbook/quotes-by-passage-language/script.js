// ═══ Postext Cookbook · Nº 245 · Quotation marks by the passage's language ═════════════
// https://postext.dev/en/cookbook/quotes-by-passage-language
// Code: MIT · Text: original (CC0 1.0) · Pictures: none
// Fonts: Crimson Pro, Cormorant Garamond, Courier Prime (SIL OFL 1.1) · Needs postext ≥ 1.139.9
// A chapter of a Polish novel with an English letter, a German postcard and English words in
// the Polish text: one document, and each passage prints the marks and ties of its language.
import {
  buildDocumentWithFonts, renderPageToCanvas, applyDesign, compositionConventionDesign,
  compositionConventionFor, quotePairsFor,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the editor's note ('en' | 'es')
const RECIPE = 'quotes-by-passage-language';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Ink on an off-white, the bottle green of a sailor's record book for the opener and rules.
const palette = {
  ink: '#1b1d1c', // text, folios
  green: '#2f5a46', // the chapter numeral and rule
  muted: '#646b66', // running heads, the editor's note
  paper: '#fcfaf5', // an off-white book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'green (defaults)', value: { hex: palette.green, model: 'hex' } },
];
const [TEXT, DISPLAY, TYPED] = ['Crimson Pro', 'Cormorant Garamond', 'Courier Prime'];
const [BODY, LEAD] = [11, 14.6]; // pt
const LINE = (LEAD * 25.4) / 72; // mm: one line, 5.15
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const caps = (size, tracking, color = 'muted') => ({ fontFamily: DISPLAY, fontSize: pt(size),
  fontWeight: 600, letterSpacing: pt(tracking), textTransform: 'uppercase', color: col(color) });
const text = (id, content, placement, style) => ({ kind: 'text', id, content, align: 'center',
  overflow: 'wrap', placement, ...style });

// 130 × 200 mm, 31 lines of 88 mm: about 55 letters of Crimson Pro to the line.
const TRIM = { width: 130, height: 200 }; // mm
const [TOP, INNER, OUTER, LINES] = [21, 18, 24, 31];
const page = {
  width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(TOP), bottom: mm(TRIM.height - TOP - LINES * LINE),
    left: mm(INNER), right: mm(OUTER), mirror: true },
};

// #region answer: a Polish book whose passages in English and German set their own marks
// The book is Polish: locale 'pl' and the Polish composition convention, which turns on
// typography.quotes 'auto' and ties a, i, o, u, w, z to the next word. Since postext 1.129
// 'auto' and the ties follow each passage's own language, the one that picks its
// hyphenation patterns: a :::paragraphs{lang=en} block, an :ltr[…]{lang=en} run inside a
// Polish sentence, a :::paragraphs{lang=de} block. The Polish text prints „…” and «…»,
// the English “…” and ‘…’, the German „…“ and ‚…‘, all typed " and ' in the Markdown.
// A quote closes with the pair it opened with, and 'Tis, 'twas, '63 and rock 'n' roll
// keep the apostrophe ’ instead of an opening ‘.
const LOCALE = 'pl';
const polish = compositionConventionDesign(compositionConventionFor(LOCALE));
// polish.config: { bodyText: { wordTies: 'avoid' }, typography: { quotes: 'auto' } }
polish.config.bodyText.hyphenateAcrossColumns = false;
const paragraphStyles = [
  // The letter, typed: ragged, indented 6 mm, one line of space between its paragraphs.
  { id: 'letter', fontFamily: TYPED, fontSize: pt(9.2), lineHeight: pt(LEAD), color: col('ink'),
    italicColor: col('ink'), textAlign: 'left', firstLineIndent: pt(0), indent: mm(6),
    spaceBetween: pt(LEAD), marginTop: pt(LEAD), marginBottom: pt(LEAD) },
  // The postcard, in the grandfather's German: italic, set in from both sides.
  { id: 'postcard', italic: true, textAlign: 'left', firstLineIndent: pt(0), indent: mm(8),
    endIndent: mm(8), marginTop: pt(LEAD), marginBottom: pt(LEAD) },
  // The editor's note, in the edition's language.
  { id: 'note', fontSize: pt(8.6), lineHeight: pt(12), color: col('muted'),
    italicColor: col('muted'), firstLineIndent: pt(0), marginTop: pt(2 * LEAD) },
];
// #endregion

// #region furniture: an opener nine lines deep; heads over the text, folios outside
const SHIFT = (INNER - OUTER) / 2; // mm: the text block's centre is off the page's centre
const head = (id, content, parity, edge, x, y = 12, pages = 'body') => ({
  ...text(id, content, at('page', edge, x, y), caps(7.6, 1.5)), parity, pages });
const folio = { fontFamily: TEXT, fontWeight: 400, letterSpacing: pt(0), color: col('ink') };
const header = { elements: [
  { ...head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER), ...folio },
  head('verso-title', '{title}', 'even', 'top', -SHIFT),
  head('recto-chapter', '{chapterTitle}', 'odd', 'top', SHIFT),
  { ...head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER), ...folio },
] };
const footer = { elements: [{ ...head('drop', '{pageNumber}', 'all', 'bottom', SHIFT, -11,
  'opener'), ...folio }] };
const opener = { id: 'chapter', breakBefore: { enabled: true, parity: 'odd' },
  fontFamily: DISPLAY, fontSize: pt(23), fontWeight: 500, italic: true, color: col('ink'),
  marginBottom: pt(0), advancedDesign: { enabled: true, minHeight: pt(9 * LEAD), slot: { elements: [
      text('numeral', '{attr.number}', at('container', 'top', 0, 1.6 * LINE),
        { fontFamily: DISPLAY, fontSize: pt(30), fontWeight: 500, color: col('green') }),
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.5),
        color: col('green'), placement: { ...at('container', 'top', 0, 4.1 * LINE),
          size: { width: mm(12) } } },
      text('title', '{titleText}', { ...at('container', 'top', 0, 4.9 * LINE),
        size: { width: 'fill' } }, { fontFamily: DISPLAY, fontSize: pt(23), fontWeight: 500,
        italic: true, color: col('ink'), lineHeight: 1.1 }),
    ] } } };
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow, compact opener, no print heads/folios.
const screenOpener = { ...opener, breakBefore: { enabled: false }, marginBottom: mm(5),
  advancedDesign: { enabled: true, minHeight: mm(28), slot: { elements: [
    { ...opener.advancedDesign.slot.elements[0], placement: at('container', 'top', 0, 2) },
    { ...opener.advancedDesign.slot.elements[1],
      placement: { ...at('container', 'top', 0, 14.5), size: { width: mm(12) } } },
    { ...opener.advancedDesign.slot.elements[2],
      placement: { ...at('container', 'top', 0, 17.5), size: { width: 'fill' } } },
  ] } } };
const screen = { header: { elements: [] }, footer: { elements: [] },
  headingStyles: [screenOpener] };

const config = {
  locale: LOCALE, // written out, never LANG: the novel is Polish in every edition
  colorPalette, page, paragraphStyles, header, footer, headingStyles: [opener],
  layout: { layoutType: 'single' }, // the default is two columns
  htmlViewer: { overrides: screen },
  bodyText: { fontFamily: TEXT, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    firstLineIndent: em(1.4), indentAfterHeading: false,
    avoidRunts: true, minWordSpacing: 0.8, maxWordSpacing: 1.7, maxJustifyTracking: 14 },
  headings: { fontFamily: DISPLAY, fontWeight: 500, color: col('green'), textAlign: 'center' },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The chapter (content.text.en.md, Polish with its English and German passages), then
// the editor's note in the edition's language (content.<lang>.md).
const markdown = [/* @content:text */ '', /* @content */ ''].join('\n\n');

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // every face the pages use; ą ę ł ś ż ß ü live in the latin-ext files
  'Crimson Pro': ['400', '400i'], // TEXT: the novel, the postcard, the note, the folios
  'Cormorant Garamond': ['500', '500i', '600'], // DISPLAY: the opener, the running heads
  'Courier Prime': ['400'], // TYPED: the letter from Liverpool
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// The convention goes on last: applyDesign sets the slots it names and resets the others.
const doc = await buildDocumentWithFonts({ markdown }, applyDesign(config, polish),
  kitFonts(FONTS));
showPages(doc, { title: 'Dom przy Lipowej', width: 380 });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// #region desk: each passage's language, its pairs, the first quote it printed, its ties
// The text of each passage as laid out: blocks by paragraph style, the Polish body the rest.
const textOf = (blocks) => blocks.flatMap((b) => b.lines.map((l) => l.text)).join(' ');
const linesOf = (blocks) => blocks.flatMap((b) => b.lines.map((l) => l.text.trim()));
const body = doc.blocks.filter((b) => b.type === 'paragraph' && !b.paragraphStyleId);
const styled = (id) => doc.blocks.filter((b) => b.paragraphStyleId === id);
const shown = (p) => `${p.primary.join('…')} ${p.secondary.join('…')}`;
const first = (s, [open, close]) => s.match(new RegExp(`${open}[^${close}]{1,40}${close}`))?.[0];
const oneLetter = (blocks) => [ // one-letter words in the passage, and how many end a line
  textOf(blocks).match(/(?<=^|\s)\p{L}(?=\s)/gu)?.length ?? 0,
  linesOf(blocks).filter((l) => /(^|\s)\p{L}$/u.test(l)).length,
].join(' · ');
const passages = [ // [passage, how it is marked, language, its blocks]
  [t({ en: 'the novel', es: 'la novela' }), "locale: 'pl'", 'pl', body],
  [t({ en: 'the letter', es: 'la carta' }), ':::paragraphs{lang=en}', 'en', styled('letter')],
  [t({ en: 'a phrase', es: 'una frase' }), ':ltr[…]{lang=en}', 'en', body],
  [t({ en: 'the postcard', es: 'la postal' }), ':::paragraphs{lang=de}', 'de', styled('postcard')],
];
const rows = passages.map(([name, how, lang, blocks], i) => {
  const pairs = quotePairsFor(lang);
  const quoted = first(textOf(blocks), pairs.primary) ?? '—';
  return [name, how, shown(pairs), quoted, i === 2 ? '' : oneLetter(blocks)];
});
const td = (c) => Object.assign(document.createElement('td'), { textContent: c });
document.getElementById('desk').replaceChildren(...rows.map((cells) => {
  const tr = document.createElement('tr');
  tr.append(...cells.map(td));
  return tr;
}));
// Every word the letter opens with an apostrophe, as printed: ’ and never ‘.
const elided = textOf(styled('letter')).match(/(?<=^|[\s(])’[\p{L}\d]+[’]?/gu) ?? [];
document.getElementById('elisions').textContent = elided.join('  ');
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
