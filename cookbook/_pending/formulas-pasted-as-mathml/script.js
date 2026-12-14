// ═══ Postext Cookbook · Nº 255 · Formulas pasted as MathML ═══
// https://postext.dev/en/cookbook/formulas-pasted-as-mathml
// Code: MIT · Text: original (CC BY 4.0) · Formulas: MathML read by Postext, drawn by MathJax
// Fonts: Crimson Pro, Fira Sans (SIL OFL 1.1) · Needs postext ≥ 1.137.0
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
  initMathEngine, mathMLToTex,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'formulas-pasted-as-mathml';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#22201c', // text and formulas: a warm black
  accent: '#8a3b2a', // kickers, rules and equation numbers: brick red
  muted: '#6d675e', // running heads, the source notes
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const SERIF = 'Crimson Pro';
const SANS = 'Fira Sans';
const OUTER = 18; // outer margin in mm
const LEAD = 14.5; // body leading in pt: the baseline grid

// #region answer: MathML in the Markdown is read as formulas
// The Markdown holds <math> elements as they came: from Wikipedia (with the TeX it was
// written in as an annotation), from a journal's JATS XML (mml: prefix, presentation
// MathML only) and written by hand. markdown.mathml is on by default; it is stated here.
// A display element's id is its \label, so equations number and \eqref finds them.
const markdownReading = { mathml: true };
const math = {
  fontSizeScale: 1.04,
  equationNumbering: { format: '({n})' },
  color: col('ink'),
};
// #endregion

// #region opener: kicker, title and a short rule, sunk 44 mm
const opener = {
  enabled: true,
  minHeight: mm(44),
  slot: {
    elements: [
      { kind: 'text', id: 'kicker', content: '{attr.kicker}', fontFamily: SANS,
        fontSize: pt(8), fontWeight: 700, letterSpacing: pt(1.4), textTransform: 'uppercase',
        color: col('accent'), align: 'left',
        placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(8) } } },
      { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
        fontSize: pt(28), lineHeight: 1.05, fontWeight: 700, color: col('ink'), align: 'left',
        placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
          size: { width: mm(110), height: 'auto' } } },
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.75),
        color: col('accent'),
        placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(5) },
          size: { width: mm(118) } } },
    ],
  },
};
// #endregion

// #region running-heads: primer on the verso, chapter on the recto, folios outside
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body',
  fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(13) } },
  ...extra,
});
const folio = { fontWeight: 700, color: col('accent') };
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
  locale: t({ en: 'en-gb', es: 'es' }),
  resourceTypes: defaultResourceTypes(LANG),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(156), height: mm(234), dpi: 150,
    margins: { top: mm(22), bottom: mm(24), left: mm(20), right: mm(OUTER), mirror: true },
  },
  layout: { layoutType: 'single' },
  markdown: markdownReading,
  bodyText: {
    fontFamily: SERIF, fontSize: pt(11.5), lineHeight: pt(LEAD), color: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: {
    fontFamily: SERIF, color: col('ink'), fontWeight: 700,
    levels: [
      { level: 1, fontSize: pt(28), breakBefore: { parity: 'odd' }, advancedDesign: opener },
      { level: 2, fontFamily: SANS, fontSize: pt(9), lineHeight: pt(LEAD), fontWeight: 700,
        textTransform: 'uppercase', letterSpacing: pt(1), color: col('accent'),
        marginTop: pt(LEAD), marginBottom: pt(0) },
    ],
  },
  paragraphStyles: [
    { id: 'source', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(10.5),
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
  'Crimson Pro': ['400', '400i', '700'],
  'Fira Sans': ['600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await initMathEngine(); // MathJax, once, before the build
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'The Normal Distribution', es: 'La distribución normal' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider }), `${RECIPE}.pdf`);

// #region read: the TeX Postext read from each <math> element of the text
// mathMLToTex is the reading the build applies: the annotation when there is one,
// otherwise the presentation MathML converted element by element.
const MATH = /<(?:mml:)?math\b[\s\S]*?<\/(?:mml:)?math>/g;
const elements = [...markdown.matchAll(MATH)].map((m) => m[0]);
const rows = elements.map((xml) => ({ xml, read: mathMLToTex(xml) }));
const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;');
const origin = (xml) => (xml.includes('application/x-tex')
  ? t({ en: 'TeX annotation', es: 'anotación TeX' })
  : t({ en: 'presentation MathML', es: 'MathML de presentación' }));
const panel = Object.assign(document.createElement('section'), { id: 'read', innerHTML: `
<style>#read{max-width:760px;margin:0 auto;padding:28px 16px 0;color:#d9d5cc;
font:14px/1.5 system-ui}#read code{color:#f0b39f;word-break:break-all}
#read li{margin-bottom:12px}#read small{color:#9a948a}</style>
<h3>${t({ en: 'What Postext read from each formula',
    es: 'Lo que Postext leyó de cada fórmula' })}</h3>
<ol>${rows.map(({ xml, read }) => `<li><small>${esc(origin(xml))} · ${esc(xml.length)}
${t({ en: 'characters of MathML', es: 'caracteres de MathML' })}</small><br>
<code>${esc(read.ok ? read.tex : read.reason)}</code></li>`).join('')}</ol>` });
document.getElementById('pages').after(panel);
// #endregion

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
