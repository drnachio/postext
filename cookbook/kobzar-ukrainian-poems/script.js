// ═══ Postext Cookbook · Nº 208 · Shevchenko's poems in a gift edition of the Kobzar ══════
// https://postext.dev/en/cookbook/kobzar-ukrainian-poems
// Code: MIT · Text: T. Shevchenko, 1837–1847 (PD, litopys.org.ua) · Embroidery: drawn in code
// Fonts: Vollkorn, Yeseva One (SIL OFL 1.1) · Needs postext ≥ 1.139.1
import { buildDocumentWithFonts, renderPageToCanvas, registerResourceImage }
  from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the note on the text ('en' | 'es' | 'ru')
const RECIPE = 'kobzar-ukrainian-poems';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// The red and black thread of a Dnipro embroidery on linen-coloured paper, and the round, dark
// capitals of the Kyiv book art of the 1910s and 1920s.
const palette = { ink: '#231b18', cherry: '#a3221f', muted: '#6f5e52', paper: '#fbf5e8' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.cherry })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [TEXT, DISPLAY] = ['Vollkorn', 'Yeseva One']; // both with ґ є і ї
const [BODY, LEAD, LINE] = [11, 15.5, (15.5 * 25.4) / 72]; // pt, pt, and a line in mm: 5.47
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, family, size, color, placement, extra = {}) => ({ kind: 'text', id,
  content, fontFamily: family, fontSize: pt(size), color: col(color), align: 'center',
  lineHeight: 1.15, overflow: 'wrap', ...extra,
  placement: { ...placement, size: { width: 'fill' } } });
const [wide, italic] = [{ letterSpacing: pt(1) }, { italic: true }];
const image = (id, resourceId, placement) => ({ kind: 'image', id, resourceId, placement });

// #region answer: the Ukrainian locale, a :::verse block a poem, its date and its notes
// locale 'uk' is the language of the hyphenation, the ties (no line of the note parts «і», «в»,
// «на» from its word) and the footnotes, which start again on every page, indented. The
// apostrophe is typed ’ (U+2019): сем’ї, кров’ю stay whole words.
const LOCALE = 'uk';
// A poem is one :::verse block, written as it is printed, a blank line between two stanzas. A
// poem longer than its page goes on overleaf after a whole stanza or between two lines.
const verse = { align: 'center', hang: em(2) }; // bodyText.verse: centred on its longest line
// The note's mark follows its word: «півні[^1] не співали».
// Asterisks count a page's notes: *, **, ***, the custom of a book with few of them.
const footnotes = { numberFormat: 'symbols', fontFamily: TEXT, fontSize: pt(8.2),
  lineHeight: pt(11), color: col('muted'),
  separator: { enabled: true, width: 0.2, lineWidth: pt(0.5), color: col('cherry') } };
// The date and the place, in italics under the poem, drawn in to 16 mm from the
// right edge, under the ends of the lines.
const date = { id: 'date', fontSize: pt(9.2), color: col('muted'), textAlign: 'right',
  italic: true, endIndent: mm(16), firstLineIndent: pt(0), marginTop: pt(LEAD),
  hyphenation: false };
// #endregion

// #region page: 84 × 108/32, the sheet format of a book of poems, 28 lines of 15.5 pt
const [TRIM_W, TRIM_H, TOP, INNER, OUTER, LINES] = [130, 200, 22, 19, 21, 28]; // mm, lines
const page = {
  sizePreset: '84x108/32', dpi: 150, backgroundColor: col('paper'),
  margins: { top: mm(TOP), bottom: mm(TRIM_H - TOP - LINES * LINE), left: mm(INNER),
    right: mm(OUTER), mirror: true },
};
const MEASURE = TRIM_W - INNER - OUTER; // mm: 90
const SHIFT = (INNER - OUTER) / 2; // mm: the text block's centre is off the page's centre
// #endregion

// #region openers: a red title page, and a stitched band over the title of each poem
const none = { header: { elements: [] }, footer: { elements: [] } };
// No margins on that page: the ground and the bands reach the trim on all four sides.
const flush = { span: 'page', margins: { top: mm(0), bottom: mm(0), left: mm(0), right: mm(0) } };
const titlePage = { id: 'title-page', ...none, ...flush, marginBottom: pt(0),
  breakBefore: { enabled: true, parity: 'odd' },
  advancedDesign: { enabled: true, minHeight: mm(TRIM_H), slot: { elements: [
    { kind: 'box', id: 'ground', style: { backgroundColor: col('cherry') },
      placement: { ...at('page', 'top-left'), size: { width: 'fill', height: mm(TRIM_H) } } },
    image('head', 'linen', { ...at('page', 'top-left'), size: { width: mm(TRIM_W) } }),
    image('foot', 'linen', { ...at('page', 'bottom-left'), size: { width: mm(TRIM_W) } }),
    text('author', '{author}', DISPLAY, 13, 'paper', at('page', 'top', 0, 58), wide),
    text('title', '{titleText}', DISPLAY, 58, 'paper', at('page', 'top', 0, 67)),
    text('subtitle', '{subtitle}', TEXT, 14, 'paper', at('page', 'top', 0, 96), italic),
    image('star', 'star', { ...at('page', 'top', 0, 116), size: { width: mm(22) } }),
    text('place', '{attr.place}', DISPLAY, 10, 'paper', at('page', 'bottom', 0, -32), wide),
  ] } } };
const anyBreak = { breakBefore: { enabled: true, parity: 'any' }, marginBottom: pt(0) };
const poem = { id: 'poem', ...anyBreak, numbered: false,
  advancedDesign: { enabled: true, minHeight: pt(7 * LEAD), slot: { elements: [
    image('band', 'band', { ...at('container', 'top', 0, -TOP + 14),
      size: { width: mm(MEASURE) } }),
    text('title', '{titleText}', DISPLAY, 16, 'cherry', at('container', 'top', 0, 14)),
    text('kicker', '{attr.kicker}', TEXT, 9.5, 'muted', at('#title', 'below', 0, 1.5), italic),
  ] } } };
// The note stands low on the verso behind the title page, under a star.
const notePage = { id: 'note-page', ...none, ...anyBreak,
  advancedDesign: { enabled: true, minHeight: pt(15 * LEAD), slot: { elements: [
    image('star', 'redstar', { ...at('container', 'top', 0, 10 * LINE), size: { width: mm(13) } }),
    text('label', '{titleText}', DISPLAY, 10, 'cherry', at('container', 'top', 0, 13.2 * LINE)),
  ] } } };
// #endregion

// #region embroidery: an eight-petalled rose and a lozenge, counted on a grid of crosses
// Every stitch is an ×, so the pattern is counted, not drawn: the rose is the cells of a petal,
// b from 1 to 4 and a from b + 1 to b + 4, mirrored into its eight octants; a lozenge with a
// cross in it fills the gap every 24 stitches. Red and black threads on the paper, linen on red.
const [PERIOD, HALF] = [24, 11]; // stitches: one rose to the next, the middle row to the edge
const rose = (x, y) => { const [b, a] = [Math.abs(x), Math.abs(y)].sort((p, q) => p - q);
  return b >= 1 && b <= 4 && a >= b + 1 && a <= b + 4; };
function thread(x, y) { // 'A' the main thread, 'B' the second, '' bare cloth
  const u = ((x % PERIOD) + PERIOD) % PERIOD; // 0 at the middle of a rose
  const [dx, v] = [u > PERIOD / 2 ? u - PERIOD : u, Math.abs(y)];
  const r = Math.abs(u - PERIOD / 2) + v; // from the middle of the lozenge
  if (v === HALF) return 'B';
  if (v === HALF - 1) return x % 2 === 0 ? 'A' : '';
  if (rose(dx, y)) return 'A';
  if (r === 5 || r === 0) return 'B';
  if (r === 2 && (y === 0 || u === PERIOD / 2)) return 'A';
  // Small pyramids above and below the lozenge, hanging from the border.
  return Math.abs(u - PERIOD / 2) + (9 - v) <= 2 && v <= 9 ? 'B' : '';
}
function stitches(x0, x1, y0, y1, colours, cellAt = thread) { // one path per thread, 1 unit a cell
  const d = { A: '', B: '' };
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
    const t = cellAt(x, y);
    if (t) d[t] += `M${x - x0 + 0.14} ${y - y0 + 0.14}l.72 .72m0 -.72l-.72 .72`;
  }
  const [w, h] = [x1 - x0 + 1, y1 - y0 + 1];
  return { width: w * 10, height: h * 10,
    markup: `<svg xmlns="http://www.w3.org/2000/svg" width="${w * 10}" height="${h * 10}" `
      + `viewBox="0 0 ${w} ${h}" fill="none" stroke-width=".4" stroke-linecap="round">`
      + `<path d="${d.A}" stroke="${palette[colours[0]]}"/>`
      + `<path d="${d.B}" stroke="${palette[colours[1]]}"/></svg>` };
}
const whole = (x, y) => (rose(x, y) ? 'A' : Math.abs(x) + Math.abs(y) === 0 ? 'B' : '');
const ART = {
  linen: stitches(-72, 72, -HALF, HALF, ['paper', 'paper']), // the width of the title page
  band: stitches(-60, 60, -HALF, HALF, ['cherry', 'ink']), // over a poem, at the measure
  star: stitches(-8, 8, -8, 8, ['paper', 'paper'], whole),
  redstar: stitches(-8, 8, -8, 8, ['cherry', 'ink'], whole),
};
// #endregion

// Running heads: the poet on the verso, the poem on the recto; folios in the display face.
const head = (parity, content) => ({ kind: 'text', id: `head-${parity}`, parity, content,
  pages: 'body', align: 'center', fontFamily: TEXT, italic: true, fontSize: pt(9),
  color: col('muted'), placement: at('page', 'top', parity === 'odd' ? SHIFT : -SHIFT, 12) });
const header = { elements: [head('even', '{author}'), head('odd', '{chapterTitle}')] };
const folio = (parity) => ({ kind: 'text', id: `folio-${parity}`, parity, content: '{pageNumber}',
  align: 'center', fontFamily: DISPLAY, fontSize: pt(9.5), color: col('cherry'),
  placement: at('page', 'bottom', parity === 'odd' ? SHIFT : -SHIFT, -10) });
const footer = { elements: [folio('even'), folio('odd')] };

// Screen edition (htmlViewer.overrides): continuous flow, container-fitted banners, no folios.
const sAt = (edge, y, size = { width: 'fill' }) => ({ ...at('container', edge, 0, y), size });
const sFit = (s, h, pos, extra) => ({ ...s, breakBefore: { enabled: false }, ...extra,
  advancedDesign: { enabled: true, minHeight: mm(h), slot: { elements: s.advancedDesign.slot
    .elements.map((e, i) => ({ ...e, ...(pos[i][0] && { fontSize: pt(pos[i][0]) }),
      placement: pos[i][1] })) } } });
const screen = { page: { margins: { top: mm(14), bottom: mm(16) } }, ...none,
  footnotes: { placement: 'chapterEnd', chapterEndAlign: 'text', numbering: 'chapter' },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false } }] },
  headingStyles: [
    sFit(titlePage, 124, [[0, sAt('top-left', 0, { width: 'fill', height: mm(124) })],
      [0, sAt('top-left', 0)], [0, sAt('bottom-left', 0)], [11.5, sAt('top', 31)],
      [48, sAt('top', 39)], [13, sAt('top', 62)], [0, sAt('top', 72, { width: mm(16) })],
      [9.5, sAt('top', 93)]], { span: 'column', margins: undefined, marginBottom: mm(8) }),
    sFit(notePage, 22, [[0, sAt('top', 0, { width: mm(12) })], [0, sAt('top', 15)]],
      { marginTop: mm(4), marginBottom: mm(2) }),
    sFit(poem, 36, [[0, sAt('top', 0, { width: mm(MEASURE) })], [0, sAt('top', 21)],
      [0, { ...at('#title', 'below', 0, 1.5), size: { width: 'fill' } }]], { marginTop: mm(14) }),
  ] };

const config = {
  locale: LOCALE, colorPalette, page, footnotes, header, footer, layout: { layoutType: 'single' },
  bodyText: { fontFamily: TEXT, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    firstLineIndent: em(1.5), minWordSpacing: 0.8, maxWordSpacing: 1.6, avoidRunts: true, verse },
  headings: { fontFamily: DISPLAY, fontWeight: 400,
    levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }] },
  headingStyles: [titlePage, notePage, poem], htmlViewer: { overrides: screen },
  paragraphStyles: [date,
    { id: 'note', fontSize: pt(9.2), lineHeight: pt(13), color: col('ink'),
      italicColor: col('ink'), firstLineIndent: em(1.5) }, // :::paragraphs{lang=…} picks patterns
    { id: 'colophon', fontSize: pt(7.6), lineHeight: pt(10.4), color: col('muted'),
      textAlign: 'center', firstLineIndent: pt(0), marginTop: pt(LEAD), hyphenation: false }],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = [/* @content */ '', /* @content:text */ ''].join('\n\n');
const resources = Object.entries(ART).map(([id, { width, height }]) => ({ id, typeId: 'figure',
  kind: 'svg', createdAt: 0, updatedAt: 0, svg: { fileId: `${id}.svg`, width, height } }));

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Vollkorn: ['400', '400i'], 'Yeseva One': ['400'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await Promise.all(Object.entries(ART).map(([id, { markup }]) => loadSvg(`${id}.svg`, markup)));
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitCyrillicFonts(FONTS));
showPages(doc, { title: 'Кобзар' });
offerPdf(() => renderToPdf(doc, { fontProvider: cyrillicPdfProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images cyrillic · the Cookbook inlines cookbook/_kit/*.js here
