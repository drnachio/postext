// ═══ Postext Cookbook · Nº 231 · Markdown from GitHub and AI chats, set as a book ══
// https://postext.dev/en/cookbook/markdown-from-other-tools
// Code: MIT · Text: original (CC BY 4.0) · Pictures: a chart drawn in code
// Fonts: the Source and Noto families, IBM Plex Sans Arabic (SIL OFL) · Needs postext ≥ 1.139.5
import {
  buildDocument, withLoadedFonts, renderPageToCanvas, defaultResourceTypes,
  registerResourceImage, inlineSvgFonts,
} from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the README (en es ca fr de it pt el ru zh ja ar)
const RECIPE = 'markdown-from-other-tools';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: a cool near-black, one green accent, a pale tint for code, grey rules
const palette = {
  ink: '#1f2427', // text
  accent: '#1d6b52', // the one accent: subheadings, table header, caption labels, chart
  tint: '#edf3f0', // the code listing's ground
  rule: '#bfcac5', // hairlines: table rules, the running head's rule
  muted: '#5b6863', // running heads, folios, the colophon
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.accent })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
// #endregion

// #region faces: the Source superfamily for Latin, Greek and Cyrillic; CJK and Arabic their own
const FACES = {
  zh: { text: 'Noto Serif SC', label: 'Noto Sans SC' },
  ja: { text: 'Noto Serif JP', label: 'Noto Sans JP' },
  ar: { text: 'Noto Naskh Arabic', label: 'IBM Plex Sans Arabic' },
}[LANG] ?? { text: 'Source Serif 4', label: 'Source Sans 3' };
const [TEXT, LABEL, MONO] = [FACES.text, FACES.label, 'Source Code Pro'];
const CJK = LANG === 'zh' || LANG === 'ja';
const RTL = LANG === 'ar';
const [SIZE, LEAD] = RTL ? [11.5, 18] : CJK ? [9.5, 17] : [10, 14]; // pt
// #endregion

// #region answer: GitHub-flavoured Markdown read as Postext structures
// The config's markdown.compat is 'gfm' by default since 1.119, so the README is read as
// GitHub writes it: a pipe table is a table resource (set in place; numbered and floated
// under a "Table: … {#tbl:id}" line), an image alone on its line is a picture resource
// made from the file it names (numbered and floated when it has a "title"), --- is a
// section break, and [text][id] and <https://…> are links. markdown: { compat: 'none' }
// reads the text as postext 1.118 did. What follows designs what the Markdown makes.
// A thematic break prints this line, centred; { design: 'space', lines: 1 } leaves a gap.
const sectionBreak = { design: 'ornament', ornament: '* * *' };
// Reference links and autolinks are links like any other: on paper the address follows.
const links = { print: 'inline', urlDisplay: 'short' };
// The picture an image names: its id, its file or the file's name without the extension.
// ![…](day-log.svg "caption") {#fig:day} finds this resource by its fileId.
const resources = [{ id: 'day-log', typeId: 'figure', kind: 'svg', createdAt: 0, updatedAt: 0,
  svg: { fileId: 'day-log.svg', width: 600, height: 310 } }];
// Every table the Markdown makes takes this style, captioned or not.
const tableStyle = { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
  headerBackground: col('accent'), headerColor: col('paper'), headerFontFamily: LABEL,
  headerBold: true, bodyFontFamily: TEXT, bodyFontSize: pt(SIZE - 1.5), bodyColor: col('ink'),
  cellPadding: mm(1.4) };
// #endregion

// #region furniture: folio and title outside on body pages, a drop folio on the first
const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content,
  parity, pages: 'body', fontFamily: LABEL, fontSize: pt(CJK || RTL ? 8 : 7.5),
  fontWeight: 600, letterSpacing: pt(CJK || RTL ? 0 : 1),
  textTransform: CJK || RTL ? 'none' : 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(13) } }, ...extra });
const folio = { fontWeight: 700, color: col('ink') };
const [LEFT_PARITY, RIGHT_PARITY] = RTL ? ['odd', 'even'] : ['even', 'odd'];
const header = { elements: [
  head('verso-folio', '{pageNumber}', LEFT_PARITY, 'top-left', 18, folio),
  head('verso-title', '{title}', LEFT_PARITY, 'top-left', 27),
  head('recto-title', '{chapterTitle}', RIGHT_PARITY, 'top-right', -27),
  head('recto-folio', '{pageNumber}', RIGHT_PARITY, 'top-right', -18, folio),
  { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
    color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
      offset: { y: mm(17.5) }, size: { width: 'fill' } } },
] };
const footer = { elements: [head('drop-folio', '{pageNumber}', 'all', 'bottom', 0,
  { ...folio, pages: 'opener', placement: { anchor: { to: 'page', edge: 'bottom' },
    offset: { x: mm(0), y: mm(-12) } } })] };
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es', ca: 'ca', fr: 'fr', de: 'de', it: 'it', pt: 'pt-BR',
    el: 'el', ru: 'ru', zh: 'zh-Hans', ja: 'ja', ar: 'ar' }),
  // An Arabic README is typed with 0–9, as its code and data are: the numbers the engine
  // generates (folios, "جدول 1-1") follow them instead of the tag's ٠–٩.
  numerals: LANG === 'ar' ? 'latn' : 'auto',
  links,
  resourceTypes: defaultResourceTypes(LANG), // "Tabla 1.1", "表1.1", "جدول ١٫١"
  colorPalette,
  page: { sizePreset: 'custom', width: mm(165), height: mm(235), dpi: 150,
    margins: { top: mm(22), bottom: mm(24), left: mm(21), right: mm(18), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: {
    fontFamily: TEXT, fontSize: pt(SIZE), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: CJK ? em(LANG === 'zh' ? 2 : 1) : em(1.2),
    indentAfterHeading: CJK, hyphenation: { enabled: !CJK && LANG !== 'ar' },
    optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true, avoidRunts: true,
    sectionBreak,
  },
  headings: { fontFamily: LABEL, color: col('ink'), fontWeight: 700, levels: [
    { level: 1, fontSize: pt(26), lineHeight: pt(30), breakBefore: { parity: 'any' },
      marginTop: mm(14), marginBottom: mm(6) },
    { level: 2, fontSize: pt(12.5), lineHeight: pt(LEAD), color: col('accent'),
      marginTop: pt(LEAD), marginBottom: pt(LEAD / 2) },
  ] },
  codeStyle: { fontFamily: MONO, fontSize: pt(8.2), lineHeight: pt(12), color: col('ink'),
    background: col('tint'), highlight: 'none', marginTop: mm(2), marginBottom: mm(3),
    padding: { top: mm(2.5), right: mm(4), bottom: mm(2.5), left: mm(4) },
    inline: { fontSize: pt(SIZE - 1) } }, // `veleta run` in the text: the code face, no box
  unorderedLists: { bulletChar: '–', color: col('accent'), marginTop: pt(0), marginBottom: pt(0) },
  tableStyle,
  captionStyle: { fontFamily: LABEL, fontSize: pt(CJK || LANG === 'ar' ? 8.5 : 8),
    color: col('ink'), labelBold: true, labelColor: col('accent'), note: { color: col('muted') } },
  header,
  footer,
  htmlViewer: {
    overrides: {
      header: { elements: [] },
      footer: { elements: [] },
      resourceTypes: defaultResourceTypes(LANG).map((rt) =>
        ({ ...rt, defaultPlacement: { position: 'here' } })),
    },
  },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// #region art: a day of readings, the temp column of one file drawn as a line
// One point every ten minutes: a dawn low at 06:40 and an afternoon high at 15:20, with the
// sensor's own noise (seeded, so the chart is the same on every run).
function dayLog() {
  let seed = 1950;
  const noise = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296 - 0.5;
  };
  const [low, high, tLow, tHigh] = [6.1, 17.8, 6 + 40 / 60, 15 + 20 / 60];
  const at = (h) => {
    if (h >= tLow && h <= tHigh) return low + (high - low) * (1 - Math.cos(Math.PI * (h - tLow)
      / (tHigh - tLow))) / 2;
    const span = 24 - (tHigh - tLow);
    const since = (h - tHigh + 24) % 24;
    return high - (high - low) * (1 - Math.cos(Math.PI * since / span)) / 2;
  };
  const points = Array.from({ length: 145 }, (_, i) => {
    const h = i / 6;
    const exact = (Math.abs(h - tLow) < 0.01 && low) || (Math.abs(h - tHigh) < 0.01 && high);
    return [h, exact || at(h) + noise() * 0.3];
  });
  const [x0, x1, y0, y1] = [46, 574, 272, 30]; // plot area: 0..20 °C, room for "24:00"
  const x = (h) => (x0 + (x1 - x0) * h / 24).toFixed(1);
  const y = (c) => (y0 + (y1 - y0) * c / 20).toFixed(1);
  const comma = !['en', 'zh', 'ja', 'ar'].includes(LANG);
  const num = (n) => (comma ? n.toFixed(1).replace('.', ',') : n.toFixed(1));
  const label = (lx, ly, text, anchor = 'middle', fill = palette.muted) =>
    `<text x="${lx}" y="${ly}" text-anchor="${anchor}" fill="${fill}">${text}</text>`;
  const panel = `<rect x="${x0}" y="${y1}" width="${x1 - x0}" height="${y0 - y1}"`
    + ' fill="#f5f9f7" rx="2"/>';
  const grid = [0, 5, 10, 15, 20].map((c) => `<line x1="${x0}" x2="${x1}" y1="${y(c)}"`
    + ` y2="${y(c)}" stroke="${palette.rule}" stroke-width="${c ? 0.6 : 1}"/>`
    + label(x0 - 8, +y(c) + 4, c, 'end')).join('');
  const hours = [0, 3, 6, 9, 12, 15, 18, 21, 24].map((h) => `<line x1="${x(h)}" x2="${x(h)}"`
    + ` y1="${y0}" y2="${y0 + 4}" stroke="${palette.rule}" stroke-width="0.8"/>`
    + label(x(h), y0 + 20, `${String(h).padStart(2, '0')}:00`)).join('');
  const line = points.map(([h, c], i) => `${i ? 'L' : 'M'}${x(h)} ${y(c)}`).join(' ');
  const area = `<path d="${line} L${x1} ${y0} L${x0} ${y0} Z" fill="${palette.accent}"`
    + ' fill-opacity="0.10"/>';
  const dot = (h, c, dy) => `<circle cx="${x(h)}" cy="${y(c)}" r="4.2" fill="${palette.accent}"`
    + ` stroke="${palette.paper}" stroke-width="1.8"/>`
    + label(x(h), +y(c) + dy, `${num(c)} °C`, 'middle', palette.ink);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="600" height="310" viewBox="0 0 600 310"`
    + ` font-family="Source Code Pro" font-size="11.5">${panel}${grid}${hours}`
    + `${label(x0 - 8, y1 - 12, '°C', 'end')}${area}`
    + `<path d="${line}" fill="none" stroke="${palette.accent}" stroke-width="2.2"`
    + ` stroke-linejoin="round"/>${dot(tLow, low, 21)}${dot(tHigh, high, -11)}</svg>`;
}
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '700'], 'Source Sans 3': ['400', '600', '700'],
  'Noto Serif SC': ['400', '700'], 'Noto Sans SC': ['400', '600', '700'],
  'Noto Serif JP': ['400', '700'], 'Noto Sans JP': ['400', '600', '700'],
  'Noto Naskh Arabic': ['400', '700'], 'IBM Plex Sans Arabic': ['400', '600', '700'],
  'Source Code Pro': ['400'], // code in every edition, and the chart's figures
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// The edition loads its own faces only. The Chinese, Japanese and Arabic files load first
// (after the Latin ones); the Russian edition leaves its faces to the engine, which takes
// their Cyrillic files from kitCyrillicFonts.
for (const family of Object.keys(FONTS)) {
  if (![TEXT, LABEL, MONO].includes(family)) delete FONTS[family];
}
if (LANG !== 'ru') {
  await loadFonts(FONTS, markdown);
  await loadCjkFonts(FONTS, markdown);
  await loadArabicFonts(FONTS, markdown);
}
await loadSvg('day-log.svg', dayLog());
const fonts = LANG === 'ru' ? kitCyrillicFonts(FONTS) : kitFonts(FONTS);
const doc = await withLoadedFonts(() => buildDocument({ markdown, resources }, config),
  { ...fonts, text: markdown });
showBook(doc, { title: t({ en: 'A README set as a book', es: 'Un README compuesto como libro',
  ca: 'Un README compost com a llibre', fr: 'Un README composé comme un livre',
  de: 'Ein README als Buch gesetzt', it: 'Un README composto come un libro',
  pt: 'Um README composto como livro', el: 'Ένα README στοιχειοθετημένο ως βιβλίο',
  ru: 'README, набранный как книга', zh: '排成书页的README', ja: '本のように組んだREADME',
  ar: 'ملف README منضَّد كتابًا' }) });

// @kit core fonts viewer images cjk arabic cyrillic
