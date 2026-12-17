// ═══ Postext Cookbook · Nº 246 · Glossary definitions in a textbook's margin ═══
// https://postext.dev/en/cookbook/glossary-definitions-in-margin
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Literata, Fira Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.9
import { buildDocumentWithFonts, renderPageToCanvas,
  defaultResourceTypes } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'glossary-definitions-in-margin';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: ink, one slate blue for terms and heads, a sand tint for the box
const palette = {
  ink: '#1f2326', // text: a cool near-black
  slate: '#2e5a73', // the one accent: defined terms, headwords, heads
  sand: '#f1ece2', // the box behind the questions
  muted: '#677077', // running heads, colophon
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'slate (defaults)', value: { hex: palette.slate, model: 'hex' } },
];
// #endregion
const [SERIF, SANS] = ['Literata', 'Fira Sans'];
const [INNER, OUTER, LEAD, BAND] = [18, 58, 14, 68]; // mm inner/outer, pt lead, mm band

// #region answer: the definitions go in the outer margin, beside each term's first use
// The terms and their definitions are content: a :::terms block in the Markdown.
// The text cites each one with :gls{id}; the first use prints the term in italics
// and sets its description in the margin, level with that line, on the same page.
const glossary = {
  firstUse: { scope: 'book', italic: true }, // the defining use, as textbooks set it
  link: 'none', // the book's glossary is not on these pages
  margin: {
    enabled: true,
    use: 'first', // only the first use in the book; later uses stay plain
    side: 'outer', // right of a recto, left of a verso
    paragraphStyle: 'gloss', // the notes' face, size and headword colour
    gap: mm(6), // from the text block to the note
    width: mm(44), // narrower than the margin, so the notes keep clear of the trim
    spacing: pt(5), // between two notes that stack
    maxLines: 7,
    fallback: 'footnote', // a note with no room becomes a footnote and a warning
  },
};
// #endregion

// #region gloss: the paragraph style of the margin notes
const gloss = {
  id: 'gloss', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(10), color: col('ink'),
  boldColor: col('slate'), textAlign: 'left', firstLineIndent: pt(0), hyphenation: false,
};
// #endregion

// #region opener: a sand band with a slate unit panel over the margin, kicker, title and rule
const opener = {
  enabled: true, minHeight: mm(48), // the text starts below the band
  slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('sand') },
      placement: { anchor: { to: 'page', edge: 'top-left' },
        size: { width: 'fill', height: mm(BAND) } } },
    // Slate unit panel aligned cleanly with the outer-margin hairline (OUTER - 3 = 55 mm).
    { kind: 'box', id: 'unit-box', style: { backgroundColor: col('slate') },
      placement: { anchor: { to: 'page', edge: 'top-left' },
        size: { width: mm(OUTER - 3), height: mm(BAND) } } },
    { kind: 'text', id: 'unit', content: '{attr.unit}', fontFamily: SERIF, fontSize: pt(88),
      lineHeight: 1, fontWeight: 700, color: col('paper'), align: 'center',
      placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(0), y: mm(20) },
        size: { width: mm(OUTER - 3), height: 'auto' } } },
    { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS,
      fontSize: pt(8.5), fontWeight: 700, letterSpacing: pt(1.4), textTransform: 'uppercase',
      color: col('slate'), align: 'left',
      placement: { anchor: { to: 'container', edge: 'top-left' },
        offset: { x: mm(0), y: mm(8) } } },
    { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
      fontSize: pt(28), lineHeight: 1.1, fontWeight: 700, color: col('ink'), align: 'left',
      placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
        size: { width: mm(120), height: 'auto' } } },
    { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(2), color: col('slate'),
      placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(5) },
        size: { width: mm(18) } } },
  ] },
};
// #endregion

// #region running-heads: folios at the outer edge of the text block, the unit on the recto
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body',
  fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.2),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12) } },
  ...extra,
});
const folio = { fontWeight: 700, color: col('slate') };
// A hairline down the outer margin, 3 mm from the text, sets the definitions apart.
// On an opener it starts under the sand band.
const marginRule = (id, parity, x, pages = 'body', top = 20) => ({
  kind: 'rule', id, parity, pages, direction: 'vertical', thickness: pt(0.5),
  color: col('slate'),
  placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(x), y: mm(top) },
    size: { height: mm(236 - top) } },
});
const header = { elements: [
  marginRule('verso-rule', 'even', OUTER - 3),
  marginRule('recto-rule', 'odd', 200 - OUTER + 3),
  marginRule('opener-rule', 'even', OUTER - 3, 'opener', BAND + 8),
  head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
  head('recto-title', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 8)),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
] };
const footer = { elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
  ...folio, pages: 'opener',
  placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
})] };
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow without print margin rules or folios.
const [opBand, , , opKicker, opTitle, opRule] = opener.slot.elements;
const screen = {
  header: { elements: [] }, footer: { elements: [] }, glossary: { margin: { enabled: false } },
  headings: { levels: [{ level: 1, fontFamily: SERIF, fontSize: pt(24),
    breakBefore: { enabled: false }, advancedDesign: { enabled: true, minHeight: mm(30), slot: {
      elements: [
        { ...opBand, placement: { anchor: { to: 'page', edge: 'top-left' },
          size: { width: 'fill', height: mm(44) } } },
        { ...opKicker, placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(-2) } } },
        { ...opTitle, fontSize: pt(24), placement: { anchor: { to: '#kicker', edge: 'below' },
          offset: { x: mm(0), y: mm(2.5) }, size: { width: 'fill', height: 'auto' } } },
        opRule,
      ],
    } } }] },
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  resourceTypes: defaultResourceTypes(LANG), colorPalette,
  page: { sizePreset: 'custom', width: mm(200), height: mm(260), dpi: 150,
    margins: { top: mm(20), bottom: mm(24), left: mm(INNER), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('slate'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('slate'), fontWeight: 700, levels: [
    // The unit opens on a verso, so the first spread holds the opener and the next page.
    { level: 1, fontFamily: SERIF, fontSize: pt(28), breakBefore: { parity: 'even' },
      advancedDesign: opener },
    { level: 2, fontSize: pt(11), lineHeight: pt(LEAD), marginTop: pt(LEAD),
      marginBottom: pt(0) },
  ] },
  orderedLists: { numberFormat: 'arabic', color: col('slate'), fontWeight: 700,
    marginTop: pt(0), marginBottom: pt(0) },
  paragraphStyles: [gloss, { id: 'colophon', fontFamily: SANS, fontSize: pt(7), lineHeight: pt(10),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(7) }],
  calloutStyles: [{ id: 'check', background: col('sand'),
    stripe: { enabled: true, side: 'left', width: pt(3), color: col('slate') },
    padding: { top: mm(3), right: mm(4.5), bottom: mm(3), left: mm(4.5) },
    titleStyle: { fontFamily: SANS, fontSize: pt(8), fontWeight: 700,
      textTransform: 'uppercase', letterSpacing: pt(1.2), color: col('slate') },
    body: { fontFamily: SANS, fontSize: pt(8.5), lineHeight: pt(11.5), color: col('ink'),
      textAlign: 'left', firstLineIndent: pt(0), boldColor: col('ink'),
      italicColor: col('ink') } }],
  glossary, header, footer, htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '400i', '700'], 'Fira Sans': ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// The unit opens on page 42 of the book, a verso, so the first two pages are a spread.
const continuation = { pageIndexOffset: 41, pageNumbering: { startAt: 42 } };
const doc = await buildDocumentWithFonts({ markdown, continuation }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'The rock cycle', es: 'El ciclo de las rocas' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
