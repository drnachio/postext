// ═══ Postext Cookbook · Nº 234 · Course notes whose formulas a screen reader can read ═══
// https://postext.dev/en/cookbook/course-notes-accessible-maths
// Code: MIT · Text: original (CC BY 4.0) · Formulas: MathJax, MathML and speech by Postext
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.121.0
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
  initMathEngine, initMathSpeech, mathSpeech, mathBraille, expandMathMacros,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'course-notes-accessible-maths';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1d2130', // text and formulas: a blue-black
  accent: '#3b4fa0', // kickers, rules, equation numbers and list numbers
  muted: '#5f6474', // running heads, the colophon
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const SERIF = 'Source Serif 4';
const SANS = 'Source Sans 3';
const OUTER = 17; // outer margin in mm
const LEAD = 14; // body leading in pt: the baseline grid

// #region answer: the course's notation, written once, and formulas that can be heard
// The Markdown writes \E[X], \Var(X), \abs{x}: the course's own commands. They are
// expanded before each formula is read, so the drawing, the MathML and the spoken
// reading all agree. The PDF names every formula by its reading in the book's language;
// HTML and EPUB put its MathML beside the drawing for screen readers and braille.
const math = {
  fontSizeScale: 1.02,
  macros: {
    E: '\\operatorname{E}',
    Var: '\\operatorname{Var}',
    Cov: '\\operatorname{Cov}',
    Prob: '\\operatorname{P}',
    R: '\\mathbb{R}',
    abs: '\\left\\lvert #1\\right\\rvert',
    dd: '\\,\\mathrm{d}#1',
  },
  altText: 'speech', // the PDF's /Alt: "E of X equals the sum over i of…", not the TeX
  speech: { style: 'clearspeak' }, // plain words in English; MathSpeak in Spanish
  output: { html: 'mathml+svg', epub: 'mathml+svg' }, // the default, stated
  equationNumbering: { format: '({n})' },
  color: col('ink'),
};
// #endregion

// #region opener: kicker, title and a short rule, sunk 48 mm
const opener = {
  enabled: true,
  minHeight: mm(48),
  slot: {
    elements: [
      { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS,
        fontSize: pt(8), fontWeight: 700, letterSpacing: pt(1.6), textTransform: 'uppercase',
        color: col('accent'), align: 'left',
        placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(10) } } },
      { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
        fontSize: pt(26), lineHeight: 1.08, fontWeight: 700, color: col('ink'), align: 'left',
        placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
          size: { width: mm(100), height: 'auto' } } },
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.5), color: col('accent'),
        placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(5) },
          size: { width: mm(14) } } },
    ],
  },
};
// #endregion

// #region running-heads: course on the verso, unit on the recto, folios outside
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body',
  fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.2),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(13) } },
  ...extra,
});
const folio = { fontWeight: 700, color: col('ink') };
const header = {
  elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folio),
    head('verso-title', '{author}', 'even', 'top-left', OUTER + 9),
    head('recto-title', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 9)),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folio),
  ],
};
// The opener carries a drop folio instead, centred 9 mm under the text block.
const footer = {
  elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener',
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
  })],
};
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es' }), // also the language formulas are read in
  resourceTypes: defaultResourceTypes(LANG),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(156), height: mm(234), dpi: 150,
    margins: { top: mm(22), bottom: mm(24), left: mm(20), right: mm(OUTER), mirror: true },
  },
  layout: { layoutType: 'single' },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10.5), lineHeight: pt(LEAD), color: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: {
    fontFamily: SERIF, color: col('ink'), fontWeight: 700,
    levels: [
      { level: 1, fontSize: pt(26), breakBefore: { parity: 'odd' }, advancedDesign: opener },
      { level: 2, fontSize: pt(12.5), lineHeight: pt(LEAD), fontWeight: 400, italic: true,
        color: col('accent'), marginTop: pt(LEAD), marginBottom: pt(0) },
      { level: 3, fontFamily: SANS, fontSize: pt(8.5), lineHeight: pt(LEAD),
        textTransform: 'uppercase', marginTop: pt(LEAD), marginBottom: pt(0) },
    ],
  },
  orderedLists: { numberFormat: 'arabic', color: col('accent'), fontWeight: 700,
    marginTop: pt(0), marginBottom: pt(0) },
  paragraphStyles: [
    { id: 'colophon', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(10),
      color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD) },
  ],
  math,
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '700'],
  'Source Sans 3': ['600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await initMathEngine(); // MathJax, once, before the build
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Expectation and Variance', es: 'Esperanza y varianza' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// #region reading: what a screen reader says and a braille display shows, formula by formula
const display = [...markdown.matchAll(/\$\$([\s\S]+?)\$\$/g)]
  .map((m) => m[1].replace(/\\label\{[^}]*\}/g, '').trim());
await initMathSpeech(LANG, math.speech.style);
const rows = [];
for (const tex of display) {
  const expanded = expandMathMacros(tex, math.macros);
  const said = mathSpeech(expanded, true, LANG, math.speech.style);
  rows.push({ tex, said, cells: null, expanded });
}
for (const row of rows) row.cells = await mathBraille(row.expanded, true, 'nemeth');
const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;');
const panel = Object.assign(document.createElement('section'), { id: 'reading', innerHTML: `
<style>#reading{max-width:760px;margin:0 auto;padding:28px 16px 0;color:#d9d5cc;
font:14px/1.5 system-ui}
#reading code{color:#a9b4ff}#reading .braille{font-size:18px;letter-spacing:1px}
#reading li{margin-bottom:12px}</style>
<h3>${t({ en: 'How the formulas are read', es: 'Cómo se leen las fórmulas' })}</h3>
<ol>${rows.map((r) => `<li><code>${esc(r.tex)}</code><br>${esc(r.said)}<br>
<span class="braille" lang="en-x-nemeth">${esc(r.cells)}</span></li>`).join('')}</ol>` });
document.getElementById('pages').after(panel);
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
