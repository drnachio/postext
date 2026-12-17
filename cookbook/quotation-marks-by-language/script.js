// ═══ Postext Cookbook · Nº 242 · Quotation marks by language ═══════════════════════════
// https://postext.dev/en/cookbook/quotation-marks-by-language
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Literata, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.139.9
// One short dialogue typed with straight quotes, set as nine cards: each card a document in
// its own language, so each prints the quotation marks its readers expect.
import {
  buildDocument, prepareFonts, renderPageToCanvas, quotePairsFor,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the first card ('en' | 'es')
const RECIPE = 'quotation-marks-by-language';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// The cards of a phrasebook: a slate band for the line quoted, ink on white below.
const palette = {
  ink: '#1c2126', // the dialogue
  band: '#2d4a5e', // the band at the head of each card
  paper: '#ffffff', // the quoted line, the language's name
  tint: '#c9d8e2', // the tag on the band
  muted: '#5f6a73', // the folio, the colophon
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'band (defaults)', value: { hex: palette.band, model: 'hex' } },
];
const [TEXT, LABEL] = ['Literata', 'Archivo'];
const [TRIM_W, TRIM_H, SIDE] = [105, 148, 12]; // mm: A6
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, fontFamily, size, placement, extra = {}) => ({ kind: 'text', id,
  content, fontFamily, fontSize: pt(size), color: col('paper'), align: 'left',
  overflow: 'wrap', placement, ...extra });

// #region answer: the same Markdown in each language, and one pair of the book's own
// `quotes: 'auto'` reads the straight " and ' typed in the Markdown as the primary and
// secondary marks of the document's `locale`: “…” ‘…’ in American English, ‘…’ “…” in
// British, „…“ ‚…‘ in German, « … » “…” in French (narrow no-break spaces inside),
// „…” «…» in Polish, ”…” ’…’ in Swedish, »…« ›…‹ in Danish, „…“ ‚…‘ in Czech. An
// apostrophe between letters becomes ’. Pairs of a publisher's own replace the language's.
const CARDS = [ // the language of each card, after the first, in the order of the Markdown
  { locale: 'en-US' }, { locale: 'en-GB' }, { locale: 'de' }, { locale: 'fr' },
  { locale: 'pl' }, { locale: 'sv' }, { locale: 'da' }, { locale: 'cs' },
  { locale: 'de', quotes: { primary: ['»', '«'], secondary: ['›', '‹'], spaceInside: 'none' } },
];
const typography = (card) => ({ quotes: card.quotes ?? 'auto' }); // cardConfig().typography
// #endregion

// #region band: the line quoted, large, on a band over the top third of the card (48 mm)
// # "He'll tell you 'ten minutes' and mean an hour." {name="English" tag="en-US"}
// The heading's own text is converted like the rest, so {titleText} prints the marks.
const band = { enabled: true, minHeight: mm(42), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('band') },
    placement: { ...at('page', 'top-left'), size: { width: mm(TRIM_W), height: mm(48) } } },
  text('name', '{attr.name}', LABEL, 8, { ...at('page', 'top-left', SIDE, 10),
    size: { width: mm(60) } }, { fontWeight: 700, textTransform: 'uppercase',
    letterSpacing: pt(1.4) }),
  text('tag', '{attr.tag}', LABEL, 8, { ...at('page', 'top-right', -SIDE, 10),
    size: { width: mm(24) } }, { fontWeight: 400, color: col('tint'), align: 'right' }),
  text('line', '{titleText}', TEXT, 17, { ...at('page', 'top-left', SIDE, 20),
    size: { width: mm(TRIM_W - 2 * SIDE) } }, { fontWeight: 500, lineHeight: 1.18 }),
] } };
// #endregion

// Screen edition (htmlViewer.overrides): container-fitted band, no print breaks or folios.
const screen = { footer: { elements: [] }, headings: { levels: [{ level: 1,
  breakBefore: { enabled: false }, marginBottom: mm(6),
  advancedDesign: { enabled: true, minHeight: mm(44), slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('band') },
      placement: { ...at('container', 'top-left'), size: { width: 'fill', height: mm(44) } } },
    text('name', '{attr.name}', LABEL, 8, { ...at('container', 'top-left', 10, 9),
      size: { width: mm(80) } }, { fontWeight: 700, textTransform: 'uppercase',
      letterSpacing: pt(1.4) }),
    text('tag', '{attr.tag}', LABEL, 8, { ...at('container', 'top-right', -10, 9),
      size: { width: mm(30) } }, { fontWeight: 400, color: col('tint'), align: 'right' }),
    text('line', '{titleText}', TEXT, 17, { ...at('container', 'top-left', 10, 19),
      size: { width: mm(117) } }, { fontWeight: 500, lineHeight: 1.18 }),
  ] } } }] } };

const config = {
  locale: t({ en: 'en-US', es: 'es' }), colorPalette,
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    margins: { top: mm(12), bottom: mm(16), left: mm(SIDE), right: mm(SIDE), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: TEXT, fontSize: pt(10), lineHeight: pt(14), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'left', firstLineIndent: pt(0), paragraphSpacing: pt(5),
    optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: TEXT, color: col('ink'), levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'any' }, marginTop: pt(0),
      marginBottom: pt(0), advancedDesign: band },
  ] },
  paragraphStyles: [{ id: 'colophon', fontFamily: LABEL, fontSize: pt(7), lineHeight: pt(10),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(10),
    hyphenation: { enabled: false } }],
  header: { elements: [] },
  footer: { elements: [text('folio', '{pageNumber}', LABEL, 8, at('page', 'bottom', 0, -8),
    { fontWeight: 700, color: col('muted'), align: 'center' })] },
  htmlViewer: { overrides: screen },
};

// Each card: the design above, its language, its quotes, its folio numbered on from the last.
const cardConfig = (card, n) => ({
  ...config, locale: card.locale, typography: typography(card),
  page: { ...config.page, pageNumbering: { startAt: n } },
});

// ─── 2 · Content ────────────────────────────────────────────────────────────
const intro = /* @content */ ''; // content.<lang>.md: the first card, in the edition's language
const cards = /* @content:cards */ ''; // content.cards.en.md: one H1 to a card
const texts = cards.split(/^(?=# )/m).map((card) => card.trim()); // nine cards, in CARDS order

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '500'], Archivo: ['400', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region build: one document to a card, each with its own locale and quotes
// Each card is built as its own document so it carries a standalone locale, its own
// doc.contentWarnings (Czech raises hyphenationFallback) and, on card 10, a custom pair.
// Every letter of every card loads first (ł, ř and ů live in latin-ext); each build is sync.
await prepareFonts([intro, cards].join('\n\n'), config, kitFonts(FONTS));
const first = { locale: t({ en: 'en-US', es: 'es' }) };
const docs = [first, ...CARDS].map((card, i) =>
  buildDocument({ markdown: [intro, ...texts][i] }, cardConfig(card, i + 1)));
// #endregion
showPages(docs, { title: t({ en: 'Quotation marks by language', es: 'Comillas por idioma' }),
  width: 340 });
offerPdf(() => renderToPdf(docs, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// #region desk: each card's language, the pairs it resolved to, and its warnings
// Czech has no hyphenation patterns Postext may ship (they are GPL), so the Czech card
// lists hyphenationFallback: its words would be divided by the English patterns. This
// card sets ragged lines and divides nothing; a justified Czech book sets
// hyphenation: { enabled: false }.
const pairsOf = (card) => card.quotes ?? quotePairsFor(card.locale);
const shown = (p) => `${p.primary.join('…')} ${p.secondary.join('…')}`;
const rows = [first, ...CARDS].map((card, i) => {
  const kinds = (docs[i].contentWarnings ?? []).map((w) => `${w.kind} (${w.locale ?? ''})`);
  return [card.locale, card.quotes ? `{ ${shown(card.quotes)} }` : `'auto' ${shown(pairsOf(card))}`,
    kinds.join(', ') || '—'];
});
document.getElementById('desk').replaceChildren(...rows.map((cells) => {
  const tr = document.createElement('tr');
  tr.append(...cells.map((c) => Object.assign(document.createElement('td'), { textContent: c })));
  return tr;
}));
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
