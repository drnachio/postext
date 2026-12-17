// ═══ Postext Cookbook · Nº 252 · Numbered callouts in a programming chapter ═══
// https://postext.dev/en/cookbook/code-callouts-programming-chapter
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Literata, Source Sans 3, JetBrains Mono (SIL OFL 1.1) · Needs postext ≥ 1.139.11
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'code-callouts-programming-chapter';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#1d1f23', muted: '#5d6470', rust: '#a2401c', // text, heads, accent
  paper: '#f3f1ec', rule: '#d9d4ca' }; // listings & opener ground, hairline rule
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
// The engine's defaults link to 'main-color': point it at the accent, so nothing prints blue.
const colorPalette = Object.entries({ ...palette, 'main-color': palette.rust })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [TEXT, SANS, MONO] = ['Literata', 'Source Sans 3', 'JetBrains Mono'];
const LEAD = 14; // pt: the body leading, the page's baseline grid
const ZERO = pt(0);

// #region answer: {callouts} on the fence reads // <1>; the list after it explains each one
// A marker is written in the language's own comment at the end of a line: // <1> in Java.
// The fence says {callouts}: the marker and the empty comment come out of the code, and a
// glyph is set in their place. The ordered list right after the listing is its explanation
// list: item 1 explains marker 1 and takes its glyph instead of "1.". An id on the fence
// ({#lst:point callouts}) makes every marker an anchor, so the text can cite one with
// :conum[2], a glyph linked to its line.
const callouts = {
  glyph: 'circledFilled', background: col('ink'), // a black disc, a white number
  fontFamily: SANS, fontSize: em(0.78), fontWeight: 700,
  align: 'column', gap: em(1.5), // one column of glyphs near the box's right edge
  list: { glyph: 'circledFilled', keepWithListing: true },
};
// #endregion

// #region listing: a pale ground and the title in the text's sans
const codeStyle = {
  fontFamily: MONO, fontSize: pt(8.4), lineHeight: pt(11.6), color: col('ink'),
  background: col('paper'), border: { enabled: false },
  padding: { top: mm(2.8), right: mm(4), bottom: mm(2.8), left: mm(4) },
  marginTop: pt(LEAD / 2), marginBottom: pt(LEAD / 2),
  titleStyle: { fontFamily: SANS, fontSize: pt(8.5), fontWeight: 700, color: col('rust'),
    gap: mm(1.8) },
  callouts, // Java has no built-in colouring: the listing is set in one ink, as books print it
  inline: { fontSize: em(0.86) }, // `record` in running text
};
// #endregion

// #region list: the explanations sit tight under the listing, on the grid
const orderedLists = { gap: em(0.6), marginTop: ZERO, marginBottom: pt(LEAD / 2) };
// #endregion

const resume = { id: 'resume', firstLineIndent: ZERO };
const OUTER = 18; // mm: the outer margin; the running heads align to it
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: SANS, fontSize: pt(8),
  letterSpacing: pt(0.6), color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12) } }, ...extra,
});
const folio = { fontWeight: 700, color: col('ink') };
const text = (id, content, family, size, look, placement) => ({ kind: 'text', id, content,
  fontFamily: family, fontSize: pt(size), color: col('ink'), placement, ...look, align: 'left' });
const below = (id, y, width) => ({ anchor: { to: `#${id}`, edge: 'below' },
  offset: { x: ZERO, y: mm(y) }, size: { width } });
const opener = { enabled: true, minHeight: mm(37), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('paper') },
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: ZERO, y: ZERO },
      size: { width: 'fill', height: mm(33) } } },
  { kind: 'box', id: 'stripe', style: { backgroundColor: col('rust') },
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: ZERO, y: ZERO },
      size: { width: mm(1.4), height: mm(33) } } },
  text('number', '{attr.chapter}', SANS, 28, { fontWeight: 700, color: col('rust'),
    lineHeight: 0.95 }, { anchor: { to: 'container', edge: 'top-left' },
    offset: { x: mm(6), y: mm(3.2) } }),
  text('title', '{titleText}', SANS, 21, { fontWeight: 700, lineHeight: 1.1 },
    below('number', 1.6, mm(135))),
  text('topics', '{attr.topics}', TEXT, 9.5, { italic: true, color: col('muted'),
    lineHeight: 1.3 }, below('title', 2, mm(135))),
] } };

const config = {
  locale: t({ en: 'en-us', es: 'es' }),
  colorPalette, orderedLists, codeStyle, paragraphStyles: [resume],
  // #region page: 7⅜ × 9¼ in, one column
  page: { sizePreset: 'custom', width: mm(187), height: mm(235), margins: {
    top: mm(22), bottom: mm(22), left: mm(22), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  // #endregion
  bodyText: { fontFamily: TEXT, fontSize: pt(10), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('rust'),
    firstLineIndent: mm(5), indentAfterHeading: false, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('ink'), fontWeight: 700, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'odd' }, advancedDesign: opener },
    { level: 2, fontSize: pt(13), lineHeight: pt(LEAD),
      marginTop: pt(LEAD), marginBottom: pt(LEAD / 2) },
  ] },
  header: { elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
    head('verso-title', '{title}', 'even', 'top-left', OUTER + 9),
    head('recto-title', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 9)),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
  ] },
  footer: { elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener', // the opener has no running head: its folio drops to the foot
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: ZERO, y: mm(9) } } })] },
  htmlViewer: { overrides: { header: { elements: [] }, footer: { elements: [] } } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const continuation = { pageIndexOffset: 72, pageNumbering: { startAt: 73 } }; // p. 73, a recto

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '400i', '700'], 'Source Sans 3': ['400', '700'],
  'JetBrains Mono': ['400', '400i', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, continuation }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Modern Java at Work', es: 'Java moderno en la práctica' }) });

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
