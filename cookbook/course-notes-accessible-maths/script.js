// ═══ Postext Cookbook · Nº 234 · Course notes whose formulas a screen reader can read ═══
// https://postext.dev/en/cookbook/course-notes-accessible-maths
// Code: MIT · Text: original (CC BY 4.0) · Formulas: MathJax, MathML and speech by Postext
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.6
import {
  buildDocumentWithFonts, renderPageToCanvas, registerResourceImage, defaultResourceTypes,
  initMathEngine, renderMath, initMathSpeech, mathSpeech, mathBraille, expandMathMacros,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'course-notes-accessible-maths';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1d2130', accent: '#2d4696', tint: '#edf1fa',
  rule: '#c5cfe6', muted: '#555c6e', paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [SERIF, SANS, TRIM_W, OUTER, LEAD] = ['Source Serif 4', 'Source Sans 3', 156, 16, 13.4];

// #region answer: the course's notation, written once, and formulas that can be heard
// The Markdown writes \E[X], \Var(X), \abs{x}: the course's own commands. They are
// expanded before each formula is read, so the drawing, the MathML and the spoken
// reading all agree. The PDF names every formula by its reading in the book's language;
// HTML and EPUB put its MathML beside the drawing for screen readers and braille.
const math = {
  fontSizeScale: 1.02,
  macros: {
    E: '\\operatorname{E}', Var: '\\operatorname{Var}', Cov: '\\operatorname{Cov}',
    Prob: '\\operatorname{P}', R: '\\mathbb{R}',
    abs: '\\left\\lvert #1\\right\\rvert', dd: '\\,\\mathrm{d}#1',
  },
  altText: 'speech', // the PDF's /Alt: "E of X equals the sum over i of…", not the TeX
  speech: { style: 'clearspeak' }, // plain words in English; MathSpeak in Spanish
  output: { html: 'mathml+svg', epub: 'mathml+svg' }, // the default, stated
  equationNumbering: { format: '({n})' },
  color: col('ink'),
};
// #endregion

// #region opener: full-bleed tinted header band with top cobalt bar, kicker, title and deck
const box = (id, bg, to, x, y, width, height) => ({
  kind: 'box', id, style: { backgroundColor: col(bg) },
  placement: { anchor: { to, edge: 'top-left' }, offset: { x: mm(x), y: mm(y) },
    size: { width, height: mm(height) } },
});
const openerText = (kx, ky) => [
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS, fontSize: pt(7.5),
    fontWeight: 700, letterSpacing: pt(1.5), textTransform: 'uppercase', color: col('accent'),
    align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { x: mm(kx), y: mm(ky) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF, fontSize: pt(24),
    lineHeight: 1.08, fontWeight: 700, color: col('ink'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(2) },
      size: { width: 'fill', height: 'auto' } } },
  { kind: 'text', id: 'subtitle', content: '{attr.subtitle}', fontFamily: SERIF, fontSize: pt(9.4),
    lineHeight: 1.3, italic: true, color: col('muted'), align: 'left',
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(1.8) },
      size: { width: 'fill', height: 'auto' } } },
];
const opener = { enabled: true, minHeight: mm(27), slot: { elements: [
  box('top-bar', 'accent', 'page', 0, 0, mm(TRIM_W), 2.5),
  box('band', 'tint', 'page', 0, 2.5, mm(TRIM_W), 41.5),
  { kind: 'rule', id: 'band-rule', direction: 'horizontal', thickness: pt(0.75), color: col('rule'),
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(0), y: mm(44) },
      size: { width: mm(TRIM_W) } } },
  ...openerText(0, -13),
] } };
const screenOpener = { enabled: true, minHeight: mm(30), slot: { elements: [
  box('band', 'tint', 'container', 0, 0, 'fill', 26),
  box('top-bar', 'accent', 'container', 0, 0, 'fill', 1.4),
  ...openerText(4, 4.2),
] } };
// #endregion

// #region running-heads: course on the verso, unit on the recto, folios outside
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: SANS, fontSize: pt(7.5),
  fontWeight: 600, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12.5) } }, ...extra,
});
const folioMark = { fontWeight: 700, color: col('ink') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, folioMark),
  head('verso-title', '{author}', 'even', 'top-left', OUTER + 9),
  head('recto-title', '{chapterTitle}', 'odd', 'top-right', -(OUTER + 9)),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, folioMark),
] };
const footer = { elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
  ...folioMark, pages: 'opener',
  placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(8) } },
})] };
// #endregion

const calloutStyles = [{
  id: 'result', background: col('tint'),
  stripe: { enabled: true, side: 'left', width: pt(3), color: col('accent') },
  padding: { top: mm(2.2), right: mm(4), bottom: mm(2.2), left: mm(4) },
  titleStyle: { fontFamily: SANS, fontSize: pt(7.5), fontWeight: 700, letterSpacing: pt(1.1),
    textTransform: 'uppercase', color: col('accent'), gap: mm(1.2) },
  body: { fontSize: pt(9.8), lineHeight: pt(13), firstLineIndent: pt(0) },
  marginTop: pt(4), marginBottom: pt(6),
}];

const config = {
  locale: t({ en: 'en-us', es: 'es' }), // also the language formulas are read in
  resourceTypes: defaultResourceTypes(LANG), colorPalette,
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(234), dpi: 150,
    margins: { top: mm(22), bottom: mm(20), left: mm(19), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: SERIF, fontSize: pt(10.1), lineHeight: pt(LEAD), color: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true, avoidWidows: true,
    avoidOrphans: true, avoidRunts: true, minWordSpacing: 0.78, maxRuntTracking: 5 },
  headings: { fontFamily: SERIF, color: col('ink'), fontWeight: 700, levels: [
    { level: 1, fontSize: pt(24), breakBefore: { parity: 'odd' }, advancedDesign: opener },
    { level: 2, fontSize: pt(12), lineHeight: pt(LEAD), fontWeight: 400, italic: true,
      color: col('accent'), marginTop: pt(10), marginBottom: pt(2) },
    { level: 3, fontFamily: SANS, fontSize: pt(8), lineHeight: pt(LEAD),
      letterSpacing: pt(0.8), textTransform: 'uppercase', marginTop: pt(9), marginBottom: pt(1) },
  ] },
  calloutStyles,
  orderedLists: { numberFormat: 'arabic', color: col('accent'), fontWeight: 700,
    marginTop: pt(1), marginBottom: pt(1), itemSpacing: pt(2) },
  captionStyle: { fontFamily: SANS, fontSize: pt(8), lineHeight: pt(10.8), color: col('ink'),
    labelColor: col('accent'), gap: mm(1.6), note: { fontSize: pt(7), color: col('muted') } },
  paragraphStyles: [
    { id: 'continuation', firstLineIndent: pt(0) },
    { id: 'colophon', fontFamily: SANS, fontSize: pt(7.3), lineHeight: pt(9.8),
      color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(8) },
  ],
  math, header, footer,
  // Screen edition (htmlViewer.overrides): continuous flow without print heads or drop folios.
  htmlViewer: { overrides: {
    page: { margins: { top: mm(12), bottom: mm(14), left: mm(14), right: mm(14) } },
    headings: { levels: [{ level: 1, breakBefore: { enabled: false },
      advancedDesign: screenOpener }] },
    header: { elements: [] }, footer: { elements: [] },
  } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// #region art: vector Chebyshev tail-bound plot with MathJax axis labels
const resources = [{
  id: 'chebyshev', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
  svg: { fileId: 'chebyshev.svg', width: 1210, height: 320 },
  placement: { position: 'here' },
  caption: t({
    en: 'Chebyshev bound at $k = 2$: the shaded outer tails $\\abs{X - \\mu} \\ge 2\\sigma$ hold '
      + 'at most $1/4$ of the probability, leaving at least $3/4$ inside.',
    es: 'Cota de Chebyshov para $k = 2$: las colas sombreadas $\\abs{X - \\mu} \\ge 2\\sigma$ '
      + 'acumulan como mucho $1/4$ de la probabilidad y dejan al menos $3/4$ en el centro.',
  }),
  note: t({
    en: 'Illustrative unimodal density; the bound holds for any distribution with finite variance.',
    es: 'Densidad unimodal ilustrativa; la cota vale para toda distribución con varianza finita.',
  }),
  altText: t({
    en: 'Unimodal probability density curve centred at the mean mu, with vertical guides at one '
      + 'and two standard deviations on either side. The two outer tails beyond mu minus two '
      + 'sigma and mu plus two sigma are shaded blue; by Chebyshev inequality their combined area '
      + 'is at most one quarter, leaving at least three quarters in the central interval.',
    es: 'Curva de densidad unimodal centrada en la media mu, con guías verticales a una y dos '
      + 'desviaciones típicas a cada lado. Las dos colas exteriores más allá de mu menos dos '
      + 'sigma y mu más dos sigma están sombreadas en azul; por la desigualdad de Chebyshov su '
      + 'área conjunta es como mucho una cuarta parte y el centro concentra al menos tres cuartos.',
  }),
}];
const R = (n) => Math.round(n * 100) / 100;
function texSvg(markup, x, y, size, anchor = 0.5, color = 'ink') {
  const r = renderMath(markup, false, 100);
  const k = size / 1000;
  return `<g transform="translate(${R(x - anchor * r.viewBox.width * k)} ${R(y)}) scale(${k})" `
    + `fill="${palette[color]}">${r.paths.map((p) => `<path d="${p.d}"/>`).join('')}</g>`;
}
function chebyshevPlot() {
  const [W, H, cx, baseY, sx, amp] = [121, 32, 60.5, 25.2, 14.5, 17.6];
  const xAt = (z) => cx + z * sx;
  const yAt = (z) => baseY - amp * Math.exp(-0.5 * z * z);
  const pts = (from, to, n) => Array.from({ length: n + 1 }, (_, i) => {
    const z = from + ((to - from) * i) / n;
    return [R(xAt(z)), R(yAt(z))];
  });
  const poly = (arr) => arr.map(([x, y], i) => `${i ? 'L' : 'M'}${x} ${y}`).join('');
  const tail = (from, to) => {
    const p = pts(from, to, 28);
    return `<path d="M${R(xAt(from))} ${baseY}L${poly(p).slice(1)}L${R(xAt(to))} ${baseY}Z" `
      + `fill="${palette.accent}" fill-opacity="0.24"/>`;
  };
  const mid = pts(-2, 2, 60);
  const midFill = `<path d="M${R(xAt(-2))} ${baseY}L${poly(mid).slice(1)}`
    + `L${R(xAt(2))} ${baseY}Z" fill="${palette.tint}"/>`;
  const guides = [-2, -1, 0, 1, 2].map((z) => {
    const x = R(xAt(z));
    const major = Math.abs(z) === 2 || z === 0;
    return `<line x1="${x}" y1="${R(yAt(z))}" x2="${x}" y2="${baseY}" `
      + `stroke="${palette[major ? 'accent' : 'rule']}" stroke-width="${major ? 0.35 : 0.25}" `
      + `${z === 0 ? 'stroke-dasharray="1.2 1"' : ''}/>`
      + `<line x1="${x}" y1="${baseY}" x2="${x}" y2="${baseY + 1.2}" `
      + `stroke="${palette.ink}" stroke-width="0.3"/>`;
  }).join('');
  const labels = [
    ['\\mu - 2\\sigma', -2, 'accent'], ['\\mu - \\sigma', -1, 'muted'],
    ['\\mu', 0, 'ink'], ['\\mu + \\sigma', 1, 'muted'], ['\\mu + 2\\sigma', 2, 'accent'],
  ].map(([m, z, c]) => texSvg(m, xAt(z), baseY + 4.8, 3.0, 0.5, c)).join('');
  const bracketY = 4.2;
  const brace = `<line x1="${R(xAt(-2))}" y1="${bracketY}" x2="${R(xAt(2))}" y2="${bracketY}" `
    + `stroke="${palette.accent}" stroke-width="0.3"/>`
    + `<line x1="${R(xAt(-2))}" y1="${bracketY}" x2="${R(xAt(-2))}" y2="${bracketY + 1.4}" `
    + `stroke="${palette.accent}" stroke-width="0.3"/>`
    + `<line x1="${R(xAt(2))}" y1="${bracketY}" x2="${R(xAt(2))}" y2="${bracketY + 1.4}" `
    + `stroke="${palette.accent}" stroke-width="0.3"/>`
    + `<rect x="${R(cx - 9.5)}" y="1.6" width="19" height="4.4" fill="${palette.paper}"/>`;
  const tailSwatch = `<rect x="82.5" y="8.4" width="3.6" height="2.4" rx="0.4" `
    + `fill="${palette.accent}" fill-opacity="0.26" stroke="${palette.accent}" `
    + 'stroke-width="0.3"/>';
  const body = `<rect x="0" y="0" width="${W}" height="${H}" fill="${palette.paper}"/>`
    + midFill + tail(-3.5, -2) + tail(2, 3.5) + guides
    + `<path d="${poly(pts(-3.5, 3.5, 110))}" fill="none" stroke="${palette.ink}" `
    + 'stroke-width="0.55"/>'
    + `<line x1="6" y1="${baseY}" x2="${W - 6}" y2="${baseY}" `
    + `stroke="${palette.ink}" stroke-width="0.35"/>`
    + brace + tailSwatch
    + texSvg('\\ge 3/4', cx, 4.9, 3.1, 0.5, 'accent')
    + texSvg('\\operatorname{P}(\\lvert X - \\mu \\rvert \\ge 2\\sigma) \\le 1/4',
      87.5, 10.4, 2.75, 0, 'accent')
    + labels;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${W * 10}" height="${H * 10}" `
    + `viewBox="0 0 ${W} ${H}">${body}</svg>`;
}
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '700'], 'Source Sans 3': ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await initMathEngine(); // MathJax, once, before drawing the figure and laying out pages
await loadSvg('chebyshev.svg', chebyshevPlot());
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Expectation and Variance', es: 'Esperanza y varianza' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);

// #region reading: what a screen reader says and a braille display shows, formula by formula
const display = [...markdown.matchAll(/\$\$([\s\S]+?)\$\$/g)]
  .map((m) => m[1].replace(/\\label\{[^}]*\}/g, '').trim());
await initMathSpeech(LANG, math.speech.style);
const rows = display.map((tex) => {
  const expanded = expandMathMacros(tex, math.macros);
  return { tex, expanded, said: mathSpeech(expanded, true, LANG, math.speech.style), cells: '' };
});
const braille = await Promise.all(rows.map((r) => mathBraille(r.expanded, true, 'nemeth')));
rows.forEach((r, i) => { r.cells = braille[i]; });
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

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
