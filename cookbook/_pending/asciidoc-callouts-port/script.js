// ═══ Postext Cookbook · Nº 254 · A manual ported from AsciiDoc ═══
// https://postext.dev/en/cookbook/asciidoc-callouts-port
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Code Pro (SIL OFL 1.1) · Needs postext ≥ 1.135.0
import {
  buildDocument, prepareFonts, withLoadedFonts, renderPageToCanvas,
} from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'asciidoc-callouts-port';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#22262b', muted: '#626a73', teal: '#16707a', // text, heads, accent
  ground: '#edf2f2' }; // the listings' ground
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
// The engine's defaults link to 'main-color': point it at the accent, so nothing prints blue.
const colorPalette = Object.entries({ ...palette, 'main-color': palette.teal })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [TEXT, MONO] = ['Source Serif 4', 'Source Code Pro'];
const LEAD = 13.5; // pt: the body leading, the page's baseline grid
const ZERO = pt(0);

// #region answer: one switch reads every listing's markers, as the AsciiDoc source wrote them
// AsciiDoc marks a line with <1> at its end, inside the language's comment: # <1> in Python
// and TOML, -- <1> in SQL, <!--1--> in HTML. Those markers stay as they are in the Markdown.
// enabled: true reads them in every listing of the book, so no fence needs {callouts}; the
// ordered list right after a listing is its explanation list, item n for marker n. <.> is
// numbered in order, and \<1> is printed as written: that is how a listing shows AsciiDoc.
const callouts = {
  enabled: true, // every fence, as in the AsciiDoc source; callouts=false opts one out
  glyph: 'circled', background: col('teal'), // a teal ring around a teal number
  fontFamily: MONO, fontSize: em(0.8), fontWeight: 600,
  align: 'column', gap: em(2), // the rings of a listing in one column, near its right edge
  list: { glyph: 'circled', keepWithListing: true },
};
// #endregion

// #region listing: a pale ground, a teal title, colouring where the engine has it
const codeStyle = {
  fontFamily: MONO, fontSize: pt(8.2), lineHeight: pt(11.5), color: col('ink'),
  background: col('ground'),
  border: { enabled: false },
  padding: { top: mm(2.5), right: mm(3), bottom: mm(2.5), left: mm(4) },
  marginTop: pt(LEAD / 2), marginBottom: ZERO, // the list below starts on the next line
  titleStyle: { fontFamily: MONO, fontSize: pt(7.8), fontWeight: 600, color: col('teal'),
    gap: mm(1.5) },
  callouts, // python, html and sql are coloured; toml and asciidoc print in one ink
  tokens: { keyword: { color: col('teal'), bold: true },
    comment: { color: col('muted'), italic: false }, string: { color: col('ink'), italic: true } },
  inline: { fontSize: em(0.86), color: col('teal') }, // `retry_limit` in running text
};
// #endregion

// #region list: the explanations close under their listing, on the grid
const orderedLists = { gap: em(0.6), marginTop: ZERO, marginBottom: pt(LEAD / 2) };
// #endregion

const resume = { id: 'resume', firstLineIndent: ZERO };
const OUTER = 16; // mm: the outer margin; the running heads align to it
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: TEXT, fontSize: pt(8),
  italic: true, color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(11) } }, ...extra,
});
const folio = { italic: false, fontWeight: 600, color: col('teal') };
const text = (id, content, size, look, placement) => ({ kind: 'text', id, content,
  fontFamily: TEXT, fontSize: pt(size), color: col('ink'), placement, ...look, align: 'left' });
const below = (id, y, width) => ({ anchor: { to: `#${id}`, edge: 'below' },
  offset: { x: ZERO, y: mm(y) }, size: { width } });
const opener = { enabled: true, slot: { elements: [
  text('kicker', '{attr.kicker}', 9, { fontWeight: 600, letterSpacing: pt(1.2),
    color: col('teal') }, { anchor: { to: 'container', edge: 'top-left' },
    offset: { x: ZERO, y: mm(14) } }),
  text('title', '{titleText}', 23, { fontWeight: 600, lineHeight: 1.15 },
    below('kicker', 3, mm(115))),
  text('topics', '{attr.topics}', 9.5, { italic: true, color: col('muted'), lineHeight: 1.4 },
    below('title', 4, mm(115))),
] } };

const config = () => ({
  locale: t({ en: 'en-us', es: 'es' }),
  colorPalette, orderedLists, codeStyle, paragraphStyles: [resume],
  // #region page: 170 × 240 mm, one column on mirrored margins
  page: { sizePreset: 'custom', width: mm(170), height: mm(240), margins: {
    top: mm(21), bottom: mm(20), left: mm(20), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  // #endregion
  bodyText: { fontFamily: TEXT, fontSize: pt(9.8), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('teal'),
    firstLineIndent: mm(4.5), indentAfterHeading: false },
  headings: { fontFamily: TEXT, color: col('ink'), fontWeight: 600, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'odd' }, advancedDesign: opener },
    { level: 2, fontSize: pt(12.5), lineHeight: pt(LEAD), color: col('teal'),
      marginTop: pt(LEAD), marginBottom: pt(LEAD / 2) },
  ] },
  header: { elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
    head('verso-title', '{title}', 'even', 'top-left', OUTER + 8),
    head('recto-title', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 8)),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
  ] },
  footer: { elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener', // the opener has no running head: its folio drops to the foot
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: ZERO, y: mm(8) } } })] },
});

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const continuation = { pageIndexOffset: 40, pageNumbering: { startAt: 41 } }; // p. 41, a recto

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '600', '600i'],
  'Source Code Pro': ['400', '400i', '600'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await prepareFonts(markdown, config(), kitFonts(FONTS));
const build = () => buildDocument({ markdown, continuation }, config());
const doc = await withLoadedFonts(build, { ...kitFonts(FONTS), text: markdown });
showPages(doc, { title: t({ en: 'Ostler Handbook', es: 'Manual de Ostler' }) });

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
