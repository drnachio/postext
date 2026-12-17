// ═══ Postext Cookbook · Nº 253 · Callouts placed from the fence ═══
// https://postext.dev/en/cookbook/code-callouts-from-the-fence
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: IBM Plex Sans, IBM Plex Mono (SIL OFL 1.1) · Needs postext ≥ 1.139.11
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'code-callouts-from-the-fence';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#1a1d21', muted: '#5f6670', signal: '#e8590c', // text, heads, accent
  night: '#14202b', light: '#f4f7fa', code: '#dbe3ea', dim: '#8696a5', // box, opener type, output
  key: '#8fc3f7', str: '#a8d8a0', num: '#f7c27b' }; // JSON keys, strings, numbers
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
// The engine's defaults link to 'main-color': point it at the accent, so nothing prints blue.
const colorPalette = Object.entries({ ...palette, 'main-color': palette.signal })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SANS, MONO] = ['IBM Plex Sans', 'IBM Plex Mono'];
const LEAD = 14; // pt: the body leading, the page's baseline grid
const ZERO = pt(0);

// #region answer: callouts="3,5,10" on the fence places the markers; the code stays as it runs
// JSON has no comments, and a script is copied as is: nothing can be written into the code.
// The fence names the lines instead: callouts="3,5,10" puts marker 1 on line 3, marker 2 on
// line 5 and marker 3 on line 10, counting from the listing's first line. A range, "7-9",
// is one marker for three lines; its glyph sits on the first. The ordered list right after
// the fence explains the markers in order, and an id ({#lst:config callouts="…"}) lets the
// text cite one with :conum[2]{of="lst:config"}.
const callouts = {
  glyph: 'squareFilled', background: col('signal'), color: col('night'), // a dark number
  fontFamily: SANS, fontSize: em(0.82), fontWeight: 700,
  align: 'afterCode', gap: em(1.2), // each glyph a little after its line's code
  list: { glyph: 'squareFilled', keepWithListing: true },
};
// #endregion

// #region listing: a dark box, the file's name in the accent
const codeStyle = {
  fontFamily: MONO, fontSize: pt(8.2), lineHeight: pt(11.6), color: col('code'),
  background: col('night'), border: { enabled: false },
  padding: { top: mm(3.4), right: mm(5), bottom: mm(3.4), left: mm(5) },
  marginTop: pt(LEAD / 2), marginBottom: pt(LEAD / 3),
  titleStyle: { fontFamily: MONO, fontSize: pt(7.5), fontWeight: 600, color: col('signal'),
    letterSpacing: pt(0.4), gap: mm(2.2) },
  callouts, tokens: tokens(),
  inline: { fontSize: em(0.88) }, // `pool` in running text
};
// #endregion

// #region paint: JSON keys blue, strings green, numbers amber; a session's answers dimmed
function tokens() {
  const plain = { color: col('code') };
  return {
    variable: { color: col('key') }, // a JSON key, a shell variable
    string: { color: col('str') }, number: { color: col('num') }, meta: { color: col('num') },
    keyword: { color: col('key'), bold: true }, function: { color: col('key') },
    comment: { color: col('dim'), italic: false },
    prompt: { color: col('code'), bold: true }, output: { color: col('dim') }, // typed, printed
    type: plain, operator: plain, punctuation: plain,
  };
}
// #endregion

// #region list: the explanations close under the box, each led by its square
const orderedLists = { gap: em(0.7), marginTop: ZERO, marginBottom: pt(LEAD / 2) };
// #endregion

const resume = { id: 'resume', firstLineIndent: ZERO };
const OUTER = 18; // mm: the outer margin; the running heads align to it
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: SANS, fontSize: pt(7.5),
  fontWeight: 600, letterSpacing: pt(1), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12) } }, ...extra,
});
const folio = { color: col('signal'), letterSpacing: ZERO };
const text = (id, content, family, size, look, placement) => ({ kind: 'text', id, content,
  fontFamily: family, fontSize: pt(size), color: col('ink'), placement, ...look, align: 'left' });
const below = (id, y, width) => ({ anchor: { to: `#${id}`, edge: 'below' },
  offset: { x: ZERO, y: mm(y) }, size: { width } });
const opener = { enabled: true, minHeight: mm(34), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('night') },
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: ZERO, y: ZERO },
      size: { width: 'fill', height: mm(30.5) } } },
  { kind: 'box', id: 'stripe', style: { backgroundColor: col('signal') },
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: ZERO, y: ZERO },
      size: { width: mm(1.6), height: mm(30.5) } } },
  text('kicker', '{attr.kicker}', MONO, 7.5, { fontWeight: 600, letterSpacing: pt(1.4),
    textTransform: 'uppercase', color: col('signal') },
  { anchor: { to: 'container', edge: 'top-left' }, offset: { x: mm(6.5), y: mm(3.4) } }),
  text('title', '{titleText}', SANS, 21, { fontWeight: 700, lineHeight: 1.1, color: col('light') },
    below('kicker', 1.4, mm(117))),
  text('lead', '{attr.lead}', SANS, 9.5, { color: col('code'), lineHeight: 1.35 },
    below('title', 1.8, mm(117))),
] } };

const config = {
  locale: t({ en: 'en-us', es: 'es' }),
  colorPalette, orderedLists, codeStyle, paragraphStyles: [resume],
  // #region page: a 170 × 240 mm handbook, one column
  page: { sizePreset: 'custom', width: mm(170), height: mm(240), margins: {
    top: mm(22), bottom: mm(20), left: mm(22), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  // #endregion
  bodyText: { fontFamily: SANS, fontSize: pt(9.5), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('signal'),
    firstLineIndent: mm(4.5), indentAfterHeading: false, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('ink'), fontWeight: 700, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'odd' }, advancedDesign: opener },
    { level: 2, fontSize: pt(12), lineHeight: pt(LEAD),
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
const continuation = { pageIndexOffset: 40, pageNumbering: { startAt: 41 } }; // p. 41, a recto

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'IBM Plex Sans': ['400', '400i', '600', '700'],
  'IBM Plex Mono': ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, continuation }, config, kitFonts(FONTS));
showPages(doc, {
  title: t({ en: 'Relay Operations Handbook', es: 'Manual de operación de Relay' }) });

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
