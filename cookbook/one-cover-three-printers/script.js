// ═══ Postext Cookbook · Nº 226 · One cover design for three print-on-demand printers ═══
// https://postext.dev/en/cookbook/one-cover-three-printers
// Code: MIT · Text: B. Pérez Galdós, tr. C. Bell (public domain) · Art: diffusion models
// Fonts: Source Serif 4, Fraunces, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.4
//
// Marianela, a 6 × 9 in novel, printed three ways: a KDP hardcover, an IngramSpark paperback
// and a Lulu casewrap. Each version names its platform's binding profile; the cover is
// designed once. Each sheet comes out at its printer's measures, with its own spine, wrap
// and checks, and the pen lays the three side by side at one scale.
import { buildDocumentWithFonts, renderPageToCanvas, registerResourceImage, inlineSvgFonts }
  from 'https://esm.sh/postext';
import { buildCover, coverGuideShapes, paintGuides } from 'https://esm.sh/postext/production';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'one-cover-three-printers';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// The pages' colours, then the cover's: the red of the mine's earth, cream type, slate.
const palette = { ink: '#2b211d', accent: '#a23b1f', muted: '#6f625b', paper: '#fbf7f0',
  rule: '#cdbba8', earth: '#5a2016', bone: '#f4ead9', slate: '#2e3a3a' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];

// #region answer: three versions, each naming its platform's built-in profile
// One book, three printers. KDP's case laminate adds its boards to the pages' bulk and
// keeps a box for the barcode of the ISBN it assigns; IngramSpark publishes no spine
// formula, so its profile estimates the spine from the paper's pages per inch and says
// so; Lulu's casewrap takes its spine from Lulu's table by page count. The IngramSpark
// edition carries an ISBN of its own, printed as a barcode on its back.
const production = {
  versions: [
    { id: 'kdp', name: 'KDP hardcover', binding: 'kdp-hardcover-cream', barcodeBy: 'printer' },
    { id: 'ingram', name: 'IngramSpark paperback', binding: 'ingramspark-paperback-creme',
      isbn: '978-84-0000-226-8' },
    { id: 'lulu', name: 'Lulu casewrap', binding: 'lulu-casewrap' },
  ],
};
// The design, once for the three: the painting over the whole front, the title on its sky
// and the author at its foot (anchored to the panel, so each sheet places them anew), the
// back and the spine in the red of the earth.
const size = (width, height) => ({ x: 0, y: 0, width, height });
const cover = {
  background: col('earth'),
  image: { resourceId: 'socartes', area: 'front' },
  verticalAlign: { back: 'middle' },
  textBoxes: [
    { name: 'title', rect: size(130, 24), anchor: { to: 'front', edge: 'top', y: 12 } },
    { name: 'author', rect: size(120, 9), anchor: { to: 'front', edge: 'bottom', y: -10 } },
  ],
};
// #endregion

// #region cover-type: the paragraph styles of the cover's text
const style = (id, fontFamily, size, lead, color, extra) => ({ id, fontFamily, fontSize: pt(size),
  lineHeight: pt(lead), color, italicColor: color, boldColor: color, firstLineIndent: mm(0),
  textAlign: 'left', hyphenation: false, ...extra });
const mid = { textAlign: 'center' };
const narrow = { indent: mm(16), endIndent: mm(16) };
const coverStyles = [
  style('cover-title', 'Fraunces', 50, 54, col('ink'), { ...mid, fontWeight: 600 }),
  style('cover-author', 'Fraunces', 16, 19, col('bone'), mid),
  style('cover-spine', 'Fraunces', 10.5, 12, col('bone'), mid),
  style('cover-blurb', 'Source Serif 4', 11.5, 16, col('bone'), { textAlign: 'justify',
    hyphenation: true, firstLineIndent: mm(4), ...narrow }),
  style('cover-blurb-first', 'Source Serif 4', 11.5, 16, col('bone'), { textAlign: 'justify',
    hyphenation: true, ...narrow }),
  style('cover-quote', 'Fraunces', 16, 21, col('bone'), { ...mid, italic: true, ...narrow,
    marginTop: pt(14), marginBottom: pt(14) }),
  style('cover-note', 'Source Serif 4', 10, 13, col('bone'), { ...mid, italic: true,
    marginTop: pt(12) }),
];
// #endregion

// #region pages: the book block, 6 × 9 in
const [W, H, TOP, FOOT, INNER, OUTER, LEAD] = [152.4, 228.6, 22, 22, 22, 18, 15]; // mm, pt
const at = (to, edge, x, y, box) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) },
  ...(box && { size: box }) });
const text = (id, content, look, place) => ({ kind: 'text', id, content, align: 'center',
  overflow: 'wrap', placement: place, ...look });
const face = (fontFamily, size, color, x) => ({ fontFamily, fontSize: pt(size), color, ...x });
const label = (size, color = col('muted')) => face('Source Sans 3', size, color,
  { fontWeight: 600, letterSpacing: pt(size / 6), textTransform: 'uppercase' });
const none = { header: { elements: [] }, footer: { elements: [] }, numbered: false, toc: false };
const design = (minHeight, elements) => ({ enabled: true, minHeight: mm(minHeight),
  slot: { elements } });
const page = (parity) => ({ breakBefore: { enabled: true, parity } });
const rule = (id, y, to = 'container') => ({ kind: 'rule', id, direction: 'horizontal',
  thickness: pt(0.6), color: col('accent'), placement: at(to, 'top', 0, y, { width: mm(14) }) });
const wide = { width: mm(W - INNER - OUTER) };
const headingStyles = [
  { ...none, ...page('odd'), id: 'title-page', advancedDesign: design(H - TOP - FOOT, [
    text('t', '{title}', face('Fraunces', 34, col('ink'), { fontWeight: 600 }),
      at('page', 'top', 0, 56, wide)),
    text('s', '{subtitle}', face('Source Serif 4', 13, col('muted'), { italic: true }),
      at('page', 'top', 0, 76)),
    rule('r', 88, 'page'),
    text('a', '{author}', label(9, col('accent')), at('page', 'top', 0, 94)),
    text('c', '{attr.credit}', face('Source Serif 4', 10, col('muted'), { italic: true }),
      at('page', 'top', 0, 102, wide)),
    text('i', '{attr.imprint}', label(7.5), at('page', 'bottom', 0, -28)),
  ]) },
  { ...none, ...page('even'), id: 'rights', advancedDesign: design(120, [rule('r', 114)]) },
  // Each chapter on a recto, sunk 60 mm: its numeral in red, its title in Fraunces.
  { ...page('odd'), id: 'chapter', toc: false, advancedDesign: design(60, [
    text('n', '{attr.number}', face('Fraunces', 30, col('accent'), { fontWeight: 600 }),
      at('container', 'top', 0, 14)),
    text('t', '{titleText}', face('Fraunces', 18, col('ink'), { italic: true }),
      at('container', 'top', 0, 32, wide)),
    rule('r', 46)]) },
];
const head = (id, content, parity) => text(id, content, { ...label(6.8), parity, pages: 'body' },
  at('page', 'top', 0, 12));
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow, compact container-anchored
// front matter, no print running heads, folios or forced page breaks.
const inBox = (id, h, ys) => {
  const s = headingStyles.find((x) => x.id === id);
  return { ...s, breakBefore: { enabled: false }, advancedDesign: design(h,
    s.advancedDesign.slot.elements.map((e, i) => ({ ...e,
      placement: at('container', 'top', 0, ys[i], e.placement.size) }))) };
};
const screen = {
  page: { margins: { top: mm(14), bottom: mm(14), left: mm(16), right: mm(16), mirror: false } },
  header: { elements: [] }, footer: { elements: [] },
  headingStyles: [
    inBox('title-page', 72, [4, 24, 36, 42, 50, 62]),
    inBox('rights', 14, [6]),
    inBox('chapter', 50, [8, 26, 40]),
  ],
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(W), height: mm(H), dpi: 300,
    backgroundColor: col('paper'),
    margins: { top: mm(TOP), bottom: mm(FOOT), left: mm(INNER), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(10.3), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false, avoidWidows: true,
    hyphenation: { enabled: true }, optimalLineBreaking: true, avoidOrphans: true,
    avoidRunts: true },
  headings: { fontFamily: 'Fraunces', color: col('ink'), textAlign: 'center' },
  headingStyles,
  paragraphStyles: [
    style('rights', 'Source Serif 4', 8.5, 12, col('muted'), { marginBottom: pt(6) }),
    ...coverStyles,
  ],
  header: { elements: [head('v', '{title}', 'even'), head('r', '{chapterTitle}', 'odd')] },
  footer: { elements: [text('f', '{pageNumber}', { ...face('Source Serif 4', 9.5, col('ink')),
    pages: 'body' }, at('page', 'bottom', 0, -12))] },
  production, cover, htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// The novel's first chapter. The cover's text is a file of its own: the back and the
// front's three boxes; the spine takes the title and the author from the front matter.
const markdown = /* @content */ '';
const coverText = /* @content:cover */ '';
const resources = [{ id: 'socartes', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'socartes.jpg', format: 'jpeg', width: 1024, height: 1536 },
  altText: t({ en: 'Open-cast iron mines at dusk: stepped pits of red earth, spoil heaps, a '
    + 'wooden ore chute and green hills under a pink evening sky. On a path along the edge of '
    + 'a ravine, a small barefoot girl in a ragged skirt and a shawl leads a tall young man '
    + 'in a dark coat by the hand; he walks with a stick, his face lifted to the light.',
  es: 'Minas de hierro a cielo abierto al anochecer: escalones de tierra roja, escombreras, '
    + 'un cargadero de madera y colinas verdes bajo un cielo rosado. Por un sendero al borde '
    + 'de un barranco, una niña descalza, de falda rota y mantón, lleva de la mano a un joven '
    + 'alto de levita oscura; él camina con un palo y la cara levantada hacia la luz.' }) }];
await loadImage('socartes.jpg', asset('marianela-1024.jpg'));

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i'], Fraunces: ['400', '400i', '600'],
  'Source Sans 3': ['400', '600'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const book = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));

// #region count: the whole novel's page count, from the pages laid out here
// The pen sets the first chapter only. The spines need the whole book, so the count is
// worked out from the words a page of this design holds, over the novel's length, with
// four pages of front matter.
const WORDS = t({ en: 55730, es: 50000 }); // Gutenberg 48818; Wikisource, about
const body = markdown.split(/^# .*\{style="chapter"/m)[1] ?? markdown;
const perPage = body.split(/\s+/).length / (book.pages.length - 2);
const pages = 4 + 2 * Math.ceil(WORDS / perPage / 2);
// #endregion

// #region sheets: one cover Markdown, one design, a sheet for each printer
const builds = production.versions.map(({ id }) => {
  const built = buildCover({ config, version: id, pages, markdown: coverText,
    metadata: book.metadata, resources });
  if (!('config' in built)) throw new Error(built.issues.map((i) => i.kind).join(', '));
  return { id, built };
});
const sheets = [];
for (const { built } of builds) {
  // The barcode's digits name OCR-B, which no font server has: the label face sets them.
  for (const [id, bytes] of Object.entries(built.files)) {
    await loadSvg(id, new TextDecoder().decode(bytes)
      .replace(/font-family="[^"]*"/g, 'font-family="Source Sans 3"'));
  }
  sheets.push(await buildDocumentWithFonts(built.content, built.config, kitFonts(FONTS)));
}
// #endregion

showPages(book, { title: t({ en: 'Marianela · one cover, three printers',
  es: 'Marianela · una cubierta, tres imprentas' }) });

// #region compare: the three sheets at one scale, with their guides and measures
// Every sheet is drawn at 1.4 px a mm, so a wider spine or a case's wrap shows as width.
// `coverGuideShapes` gives each sheet's trim, folds, safe areas and barcode box in mm.
const PX = 1.4;
const inch = (v) => `${(v / 25.4).toFixed(3)} in`;
const row = document.createElement('section');
row.id = 'printers';
row.style.cssText = 'display: flex; flex-wrap: wrap; gap: 20px; justify-content: center; '
  + 'align-items: flex-start; padding: 24px 16px; color: #ece4d6; '
  + 'font: 13px/1.45 system-ui, sans-serif';
builds.forEach(({ id, built }, n) => {
  const leaf = sheets[n].pages[0];
  const [fig, canvas, cap] = ['figure', 'canvas', 'figcaption']
    .map((tag) => document.createElement(tag));
  const version = production.versions.find((v) => v.id === id);
  canvas.setAttribute('role', 'img');
  canvas.setAttribute('aria-label', `${version.name}: ${t({ en: 'the cover sheet with its guides',
    es: 'el pliego de cubierta con sus guías' })}`);
  renderPageToCanvas(leaf, sheets[n], canvas, { scale: (PX * built.sheet.width) / leaf.width });
  const ctx = canvas.getContext('2d');
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  paintGuides(ctx, coverGuideShapes(built), canvas.width / built.sheet.width);
  canvas.style.cssText = `display: block; width: ${PX * built.sheet.width}px; max-width: 100%`;
  const spine = built.sheets.spine.caseSpine ?? built.sheets.spine.used;
  const checks = built.issues.filter((i) => !i.kind.startsWith('listing')).map((i) => i.kind);
  cap.textContent = `${version.name} · ${pages} ${t({ en: 'pages', es: 'páginas' })} · `
    + `${t({ en: 'spine', es: 'lomo' })} ${inch(spine)} `
    + `(${spine.toFixed(1)} mm) · ${inch(built.sheet.width)} × ${inch(built.sheet.height)} · `
    + `${checks.length ? checks.join(', ') : t({ en: 'no checks raised', es: 'sin avisos' })}`;
  fig.style.cssText = 'margin: 0; max-width: 100%';
  cap.style.cssText = `max-width: ${PX * built.sheet.width}px; margin-top: 6px`;
  fig.append(canvas, cap);
  row.append(fig);
});
document.getElementById('pages').before(row);
// #endregion

// One file: the pages, then the three sheets, each at its own size.
offerPdf(() => renderToPdf([book, ...sheets], { fontProvider: fontsourceProvider,
  resourceBytes: imageBytes }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
