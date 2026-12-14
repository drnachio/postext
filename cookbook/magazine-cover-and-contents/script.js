// ═══ Postext Cookbook · Nº 023 · Magazine cover and sectioned contents ═══════════════
// https://postext.dev/en/cookbook/magazine-cover-and-contents
// Code: MIT · Text: original (CC BY 4.0) · Photos: R. Heuvel, chuttersnap, m. tuna (CC0), diffusion
// Fonts: Spectral, Bodoni Moda, Jost (SIL OFL 1.1) · Needs postext ≥ 1.136.0
import { buildDocumentWithFonts, renderPageToCanvas,
  registerResourceImage } from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'magazine-cover-and-contents';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: one house colour, 'band', that every section overrides
const palette = {
  ink: '#1c1a16', paper: '#fbf8f1', // warm near-black text; paper ground and type on colour
  band: '#8b6a3e', muted: '#6b6358', // house earth (overridden by :::part); credits & standfirsts
  olive: '#5d6a2b', terracotta: '#a3472a', wine: '#7a2c3a', // as in the :::part fences: edit both
};
// A part overrides by id: col() writes the id beside the hex, and the designs follow it.
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  // The engine's defaults link to 'main-color': point it at the ink, so nothing prints blue.
  { id: 'main-color', name: 'ink (defaults)', value: { hex: palette.ink, model: 'hex' } }];
// #endregion
const [TRIM, LEAD] = [{ width: 230, height: 300 }, 13.5]; // independent-magazine trim & lead
const MARGIN = { top: 22, bottom: 20, inner: 16, outer: 14 }; // mirrored
const caps = { fontFamily: 'Jost', fontWeight: 600, textTransform: 'uppercase' };
const [label, bodoni] = [{ ...caps, align: 'left' },
  { fontFamily: 'Bodoni Moda', overflow: 'wrap', align: 'left' }];
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, look, placement) => ({ kind: 'text', id, content, placement, ...look });
const pad = (t0, b, s = 5) => ({ padding: { top: mm(t0), right: mm(s), bottom: mm(b),
  left: mm(s) } });
const panelBox = (id, from, to, width, bg) => ({ kind: 'box', id,
  style: { backgroundColor: col(bg) },
  placement: { ...at(from, 'align-top'), size: { width, height: { to, edge: 'bottom' } } } });

// #region answer: the cover, one design slot whose words hang from each other
const MASTHEAD = TRIM.width - MARGIN.inner - MARGIN.outer; // the word spans the text block
const PANEL = 84; // mm: the cover lines' panel, a column of paper over the photograph
// A cover line: a kicker in its section's colour over a line in Bodoni, chained with 'below'
// so a longer line pushes the rest down. One paper box behind them runs down to #line3's foot.
const small = { ...label, fontSize: pt(8), letterSpacing: pt(1.6), color: col('ink') };
const coverLine = (n, colour, above = n === 1 ? '#masthead' : `#line${n - 1}`) => [
  text(`kicker${n}`, `{attr.kicker${n}}`, { ...small, color: col(colour),
    box: pad(n === 1 ? 5 : 4, 1.5) },
  { ...at(above, 'below', 0, n === 1 ? 8 : 0), size: { width: mm(PANEL) } }),
  text(`line${n}`, `{attr.line${n}}`, { ...bodoni, italic: true, fontSize: pt(15),
    lineHeight: 1.12, color: col('ink'), box: pad(0, n === 3 ? 5 : 0) }, // line 3 ends the panel
  { ...at(`#kicker${n}`, 'below'), size: { width: mm(PANEL) } }),
];
const cover = { enabled: true, slot: { elements: [
  { kind: 'image', id: 'photo', resourceId: 'cover', // the JPEG is cropped to the trim, 23 : 30
    placement: { ...at('bleed', 'top-left'), size: { width: 'fill', height: 'fill' } } },
  text('strap', '{subtitle}', small, at('page', 'top-left', MARGIN.inner, 12)), // a recto
  text('issue', '{attr.issue}', { ...small, align: 'right' },
    at('page', 'top-right', -MARGIN.outer, 12)),
  text('masthead', '{titleText}', { ...bodoni, fontWeight: 900, fontSize: pt(118),
    lineHeight: 0.86, // set tight: the masthead is capitals, with no descenders
    letterSpacing: pt(1), textTransform: 'uppercase', align: 'center', color: col('ink') },
  { ...at('#strap', 'below', 0, 6), size: { width: mm(MASTHEAD) } }),
  panelBox('panel', '#kicker1', '#line3', mm(PANEL), 'paper'),
  ...coverLine(1, 'olive'), ...coverLine(2, 'terracotta'), ...coverLine(3, 'wine'),
  // The price and a made-up barcode sit in the corner, anchored to the page, not the words.
  panelBox('price-box', '#barcode', '#price', mm(32), 'paper'),
  text('price', '{attr.price}', { ...small, fontSize: pt(7), box: pad(1, 1.5) },
    { ...at('page', 'bottom-right', -MARGIN.outer, -12), size: { width: mm(32) } }),
  { kind: 'image', id: 'barcode', resourceId: 'barcode',
    placement: { ...at('#price', 'above'), size: { width: mm(32) } } },
] } };
// hook-up: headingStyles gets { id: 'cover', numbered: false, toc: false, advancedDesign: cover,
// footer: { elements: [] } }, with no folio; the Markdown's first line is
// # Fallow {style="cover" issue="…" price="…" kicker1="…" line1="…" … kicker3="…" line3="…"}
// #endregion

// #region sections: parts with no divider page, and a heading style for each kind of page
const parts = { page: false }; // a :::part now only sets the section's title and palette
const story = (id, picture) => ({ id, numbered: false, advancedDesign: opener(picture) });
const headingStyles = () => [
  { id: 'cover', numbered: false, toc: false, advancedDesign: cover,
    footer: { elements: [] } }, // no folio on the cover (the header is empty everywhere)
  { id: 'contents', numbered: false, toc: false, advancedDesign: contentsOpener,
    footer: folioLine('{title}', '{publishDate}') }, // no section yet: the issue instead
  // One opener for every story; the style names its picture, the part its colour.
  story('grain', 'flasks'), story('rest', 'fields'), story('bread', 'harvest'),
];
// #endregion

// #region contents: generated from the headings, with a row in each section's colour
const mid = at('container', 'left', 0, -1); // the row's middle, 1 mm up: air above the title
const contents = { // passed to the config as `toc`
  levels: [{ level: 1, fontFamily: 'Bodoni Moda', fontSize: pt(17), fontWeight: 600,
    marginBottom: pt(2 * LEAD) }], // in ink, on the body's 13.5 pt leading
  pageNumber: { fontSize: pt(26), width: mm(14) }, leader: { enabled: false },
  subtitle: { enabled: true, attr: 'standfirst', fontFamily: 'Spectral',
    fontSize: pt(10), color: col('muted') },
  // A part row is a design as wide as the column; its 'band' takes the part's palette.
  parts: { height: pt(2 * LEAD), design: { elements: [ // two grid lines (the default: 2 em)
    { kind: 'rule', id: 'line', thickness: pt(0.75), color: col('band'), // behind the tab
      placement: { ...mid, size: { width: 'fill' } } },
    text('tab', '{titleText}', { ...label, fontSize: pt(8), letterSpacing: pt(1.6),
      color: col('paper'), box: { backgroundColor: col('band'), ...pad(1.2, 1.2, 2.4) } }, mid),
  ] } },
};
const colophon = { id: 'colophon', fontFamily: 'Jost', fontSize: pt(7), lineHeight: pt(10),
  color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD) };
const contentsOpener = { enabled: true, slot: { elements: [
  { kind: 'rule', id: 'rule', thickness: pt(1), color: col('ink'),
    placement: { ...at('container', 'top-left'), size: { width: 'fill' } } },
  text('kicker', '{titleText}', { ...label, fontSize: pt(9), letterSpacing: pt(1.8),
    color: col('band') }, at('#rule', 'below', 0, 5)),
  text('issue', '{attr.issue}', { ...bodoni, italic: true, fontSize: pt(44), lineHeight: 1.05,
    color: col('ink') }, at('#kicker', 'below', 0, 2)),
  text('strap', '{subtitle}', { fontFamily: 'Spectral', italic: true, fontSize: pt(11),
    color: col('muted'), align: 'left' }, at('#issue', 'below', 0, 1.5)),
  text('number', '{attr.number}', { ...bodoni, fontWeight: 900, fontSize: pt(160), lineHeight: 1,
    align: 'right', color: col('band'), box: pad(0, 9, 0) }, at('container', 'top-right', 0, 4)),
] } };
// #endregion

// #region opener: one story opener; its colour comes from the part, not from the design
const [PHOTO, LIFT, WIDE] = [150, 34, 136]; // mm: photo height, panel rise into it, panel width
const FOOT = PHOTO - MARGIN.top; // the picture's foot from the container (at the top margin)
const below = (id) => ({ ...at(`#${id}`, 'below'), size: { width: mm(WIDE) } });
const opener = (resourceId) => ({ enabled: true, slot: { elements: [
  { kind: 'image', id: 'picture', resourceId, // fitted, never cropped: each file is 230 : 150
    placement: { ...at('bleed', 'top-left'), size: { width: 'fill', height: mm(PHOTO) } } },
  text('credit', '{attr.credit}', { ...small, fontSize: pt(6.5), color: col('muted'),
    letterSpacing: pt(0.6), align: 'right' }, at('container', 'top-right', 0, FOOT + 2)),
  panelBox('panel', '#section', '#standfirst', mm(WIDE), 'band'),
  text('section', '{partTitle}', { ...label, fontSize: pt(8.5), letterSpacing: pt(1.7),
    color: col('paper'), box: pad(6, 2, 6) },
  { ...at('container', 'top-left', 0, FOOT - LIFT), size: { width: mm(WIDE) } }),
  text('title', '{titleText}', { ...bodoni, fontWeight: 700, fontSize: pt(32), lineHeight: 1.02,
    color: col('paper'), box: pad(0, 3, 6) }, below('section')),
  text('standfirst', '{attr.standfirst}', { fontFamily: 'Spectral', italic: true,
    fontSize: pt(11.5), lineHeight: 1.35, overflow: 'wrap', align: 'left',
    color: col('paper'), box: pad(0, 6, 6) }, below('title')),
  text('byline', '{attr.byline}', { ...small, fontSize: pt(7.5), letterSpacing: pt(1.3),
    box: pad(4, 5, 0) }, at('#standfirst', 'below')),
] } });
// #endregion

// #region folios: a folio tab in the section's colour, then the section and the story
const TAB = 6.5; // mm: the tab's side; the words beside it take its height and centre on it
const folioLine = (first, second) => ({ elements: [['even', 'left', 1], ['odd', 'right', -1]]
  .flatMap(([parity, side, s]) => {
    const inward = s > 0 ? 'right-of' : 'left-of'; // from the outer edge towards the gutter
    const beside = (id, content, style, to, gap) => text(id, content, { ...style, align: side },
      { ...at(to, inward, s * gap), size: { height: mm(TAB) } }); // text centres vertically
    return [
      text(`tab-${parity}`, '{pageNumber}', { ...label, fontSize: pt(8), color: col('paper'),
        align: 'center', box: { backgroundColor: col('band') } },
      { ...at('page', `bottom-${side}`, s * MARGIN.outer, -11),
        size: { width: mm(TAB), height: mm(TAB) } }),
      beside(`first-${parity}`, first, { ...small, color: col('band') }, `#tab-${parity}`, 3),
      beside(`second-${parity}`, second, { fontFamily: 'Spectral', italic: true,
        fontSize: pt(8), color: col('muted') }, `#first-${parity}`, 2.5),
    ].map((element) => ({ ...element, parity })); // no pages filter: openers get folios too
  }) });
// #endregion

const [flush, NONE, boxText] = [{ marginTop: pt(0), marginBottom: pt(0) }, { elements: [] },
  { textAlign: 'left', hyphenation: false, firstLineIndent: pt(0) }];
const [leadGap, marker] = [{ marginTop: pt(LEAD), marginBottom: pt(LEAD) },
  { fontFamily: 'Jost', fontWeight: 600, color: col('band'), ...flush }];
const boxStyle = { backgroundEnabled: false, ...flush, ...pad(3, 0, 0),
  stripe: { enabled: true, side: 'top', width: pt(2), color: col('band') } };
const calloutStyles = [{ id: 'quote', ...boxStyle, ...leadGap, body: { ...boxText,
  fontFamily: 'Bodoni Moda', fontSize: pt(16), lineHeight: pt(1.5 * LEAD),
  italicColor: col('band') } },
  { id: 'facts', ...boxStyle, placement: 'top', body: { fontFamily: 'Jost', fontSize: pt(8.5),
    lineHeight: pt(12), ...boxText }, titleStyle: { ...caps, fontSize: pt(7.5),
    letterSpacing: pt(1.5), color: col('band') } }];
const photoType = { id: 'photo', captionPrefix: '', numberingTemplate: '', resetOn: 'never',
  counterFormat: 'decimal', name: t({ en: 'Photograph', es: 'Fotografía' }),
  shortLabel: t({ en: 'photo', es: 'foto' }) };
const fill = (to, edge, y = 0, h) => ({
  ...at(to, edge, 0, y), size: { width: 'fill', ...(h && { height: mm(h) }) } });
const sHead = (id, slot, map, toc = true) => ({ id, numbered: false, ...(!toc && { toc: false }),
  advancedDesign: { enabled: true, slot: { elements: slot.elements.flatMap((e) =>
    (map[e.id] === null ? [] : [{ ...e, ...map[e.id] }])) } } });
const screen = { // single-column reflow: responsive banners, no forced breaks, inline fact box
  page: { margins: { top: mm(12), bottom: mm(12) } }, header: NONE, footer: NONE,
  headings: { levels: [{ level: 1, breakBefore: { enabled: false }, marginTop: mm(10) }] },
  calloutStyles: [calloutStyles[0], { ...calloutStyles[1], placement: 'here', ...leadGap }],
  headingStyles: [sHead('cover', cover.slot, { 'price-box': null, price: null, barcode: null,
    photo: { fit: 'cover', placement: fill('container', 'top-left', 0, 148) },
    strap: { placement: at('container', 'top-left', 4, 4) },
    issue: { placement: at('container', 'top-right', -4, 4) },
    masthead: { fontSize: pt(76), placement: fill('container', 'top-left', 11) } }, false),
  sHead('contents', contentsOpener.slot,
    { issue: { fontSize: pt(34) }, number: { fontSize: pt(104) } }, false),
  ...[['grain', 'flasks'], ['rest', 'fields'], ['bread', 'harvest']].map(([id, pic]) =>
    sHead(id, opener(pic).slot, { credit: null,
      picture: { fit: 'cover', placement: fill('container', 'top-left', 0, 86) },
      panel: panelBox('panel', '#section', '#standfirst', 'fill', 'band'),
      section: { placement: fill('container', 'top-left', 64) }, title: { fontSize: pt(26),
        placement: fill('#section', 'below') }, standfirst: { fontSize: pt(10.5),
        placement: fill('#title', 'below') } }))] };
const config = { locale: t({ en: 'en-us', es: 'es' }), colorPalette, header: NONE, parts,
  resourceTypes: [photoType], layout: { gutterWidth: mm(6) }, htmlViewer: { overrides: screen },
  page: { width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150, backgroundColor: col('paper'),
    margins: { top: mm(MARGIN.top), bottom: mm(MARGIN.bottom), left: mm(MARGIN.inner),
      right: mm(MARGIN.outer), mirror: true } },
  bodyText: { fontFamily: 'Spectral', fontSize: pt(9.5), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('band'), italicColor: col('ink'), referenceColor: col('ink'),
    firstLineIndent: mm(3.5), indentAfterHeading: false, minWordSpacing: 0.7, maxWordSpacing: 1.7,
    runtMinCharacters: 40 },
  headings: { fontFamily: 'Bodoni Moda', marginBottom: pt(0), levels: [
    { level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' } },
    { level: 2, fontSize: pt(15), lineHeight: pt(LEAD), fontWeight: 400, italic: true,
      color: col('band'), marginTop: pt(LEAD) }] },
  headingStyles: headingStyles(), toc: contents, calloutStyles,
  orderedLists: marker, unorderedLists: { ...marker, bulletChar: '–' },
  footer: folioLine('{partTitle}', '{chapterTitle}'),
  captionStyle: { fontFamily: 'Jost', fontSize: pt(7.5), gap: mm(2),
    note: { fontSize: pt(6.5), color: col('muted') } },
  paragraphStyles: [{ id: 'bios', firstLineIndent: pt(0), spaceBetween: pt(LEAD / 2) }, colophon] };

// ─── 2 · Content ────────────────────────────────────────────────────────────
const COPY = t({ en: { cover: 'Vines, cypresses and a farmhouse below hazy hills.',
  thumb: 'The cover of this issue.', flasks: 'Glass flasks holding green shoots on a shelf.',
  fields: 'Fields from above, one unsown, and a farmhouse.', barcode: 'A barcode.',
  harvest: 'Ripe wheat, a combine harvester blurred behind it.',
  vines: 'Rows of vines, cypresses and a farmhouse on a Tuscan slope.',
  tCap: 'On the cover: the hills below Castellina in Chianti, where our feature is set.',
  vCap: 'Vines and cypresses by a farmhouse near Castellina in Chianti, in summer.',
  note: 'Photograph: Rowan Heuvel, CC0', via: ', via Wikimedia Commons' }, es: {
  cover: 'Viñas, cipreses y una casa bajo colinas brumosas.', thumb: 'La portada de este número.',
  flasks: 'Matraces de vidrio con brotes verdes en una balda.', barcode: 'Un código de barras.',
  fields: 'Campos desde arriba, uno sin sembrar, y una casa.',
  harvest: 'Trigo maduro y, desenfocada detrás, una cosechadora.',
  vines: 'Hileras de viñas, cipreses y una casa de campo en una ladera toscana.',
  tCap: 'En la portada: las colinas de Castellina in Chianti, escenario del reportaje.',
  vCap: 'Viñas y cipreses junto a una casa de campo de Castellina in Chianti, en verano.',
  note: 'Fotografía: Rowan Heuvel, CC0', via: ', vía Wikimedia Commons' } });
const picture = (id, fileId, width, height, extra = {}, k = fileId.endsWith('.svg') ? 'svg'
  : 'bitmap') => ({ id, kind: k, typeId: 'photo', createdAt: 0, updatedAt: 0, altText: COPY[id],
  ...extra, [k]: { fileId, width, height, ...(k === 'bitmap' && { format: 'jpeg' }) } });
const resources = [...[['cover', 'castellina-cover-1150.jpg', 1150, 1500],
  ['flasks', 'flasks-1920.jpg', 1920, 1252], ['fields', 'fields-1610.jpg', 1610, 1050],
  ['harvest', 'harvest-1840.jpg', 1840, 1200], ['barcode', 'barcode.svg', 320, 140]]
  .map((p) => picture(...p)),
  picture('thumb', 'castellina-cover-1150.jpg', 1150, 1500, { caption: COPY.tCap, note: COPY.note,
    placement: { position: 'here', width: 0.45 } }),
  // 1530 px at 150 dpi prints 259 mm: shrinks to the measure (gotcha: bitmap-print-size).
  // A top float opens the page after its ::resource line (gotcha: top-float-next-page).
  picture('vines', 'castellina-farm-1530.jpg', 1530, 900, { caption: COPY.vCap,
    note: COPY.note + COPY.via, placement: { position: 'top', span: 'page' } })];

const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// #region art: a made-up barcode, drawn in code with a seeded PRNG
function mulberry32(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let r = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    r = (r + Math.imul(r ^ (r >>> 7), 61 | r)) ^ r;
    return ((r ^ (r >>> 14)) >>> 0) / 4294967296;
  };
}
const n1 = (v) => v.toFixed(2);
function barcodeArt() { // 32 × 14 mm on paper: bars and no digits, so it reads as decoration
  const rand = mulberry32(14);
  let [x, bars] = [2, ''];
  while (x < 30) {
    const w = 0.25 + Math.floor(rand() * 3) * 0.25;
    if (rand() < 0.55) {
      bars += `<rect x="${n1(x)}" y="1.5" width="${w}" height="11" fill="${palette.ink}"/>`;
    }
    x += w + 0.25;
  }
  return '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="140" viewBox="0 0 32 14">'
    + `<rect width="32" height="14" fill="${palette.paper}"/>${bars}</svg>`;
}
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Spectral: ['400', '400i', '700'], Jost: ['400', '600'],
  'Bodoni Moda': ['400', '400i', '600', '700', '900'] }; // Spectral 700: bios; Jost 400: captions
// ─── 4 · Build & show ───────────────────────────────────────────────────────
await Promise.all([...new Set(resources.flatMap((r) => r.bitmap?.fileId ?? []))]
  .map((f) => loadImage(f, asset(f))).concat(loadSvg('barcode.svg', barcodeArt())));
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Magazine cover and sectioned contents',
  es: 'Portada de revista e índice por secciones' }) });

// @kit core fonts viewer images · the Cookbook inlines cookbook/_kit/*.js here
