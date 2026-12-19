// ═══ Postext Cookbook · Nº 135 · Magazine feature on a three-column grid ═════════
// https://postext.dev/en/cookbook/magazine-three-column-feature
// Code: MIT · Text: original (CC BY 4.0) · Photographs: generated with diffusion models
// Fonts: Source Serif 4, Fraunces, Barlow Condensed (SIL OFL 1.1) · Needs postext ≥ 1.137.11
// A travel feature from a monthly magazine, pages 84–89 of the issue. The story opens on a
// spread, a photograph bled across both pages, then runs on in three columns: pictures across
// two of them, one across the page and one in a single column, a pull quote floated across
// two columns, a sidebar in one, running heads, folios and an end mark.
import {
  buildDocumentWithFonts, renderPageToCanvas, registerResourceImage, inlineSvgFonts,
} from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'magazine-three-column-feature';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: an Atlantic blue for the one accent, a salt tint for the sidebar
const palette = {
  ink: '#1c2024', // text: a blue-black
  sea: '#1d5470', // the accent: kickers, crossheads, the quote, the drop cap
  tint: '#edf1f2', // the sidebar's ground
  rule: '#c5ced3', // the map's resting pans
  muted: '#5c656d', // running heads, credits, the colophon
  paper: '#ffffff', // the page, and the headline reversed out of the photograph
  salt: '#dfa79c', // the pans on the sidebar's map, the pink of ripe brine
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  // The engine's defaults link to 'main-color': point it at the accent, so nothing prints blue.
  { id: 'main-color', name: 'sea (defaults)', value: { hex: palette.sea, model: 'hex' } },
];
// #endregion
const TRIM = { width: 225, height: 297 }; // a magazine trim, in mm
const MARGIN = { top: 22, bottom: 20, inner: 16, outer: 14 }; // mirrored
const LEAD = 14; // body leading in pt: the baseline grid
const MAP = { width: 54, height: 53 }; // mm: the sidebar's map, as wide as its measure
const label = { fontFamily: 'Barlow Condensed', fontWeight: 600, textTransform: 'uppercase',
  align: 'left' }; // design text is centred by default
const at = (to, edge, x = 0, y = 0, width) => ({ anchor: { to, edge },
  offset: { x: mm(x), y: mm(y) }, ...(width && { size: { width: mm(width) } }) });

// #region answer: three equal columns, and floats that take one, two or all three of them
const GUTTER = 5; // mm between the columns
const WIDTH = TRIM.width - MARGIN.inner - MARGIN.outer; // the text block, 195 mm
const COLUMN = (WIDTH - 2 * GUTTER) / 3; // 61.7 mm: about 40 characters of 9.6 pt text
const layout = { layoutType: 'multiple', columnCount: 3, gutterWidth: mm(GUTTER) };
// A float takes `columns` adjacent columns and the gutters between them: the head (or foot)
// of the first run of columns that are still empty, on its page or the next. As many columns
// as the page has is a page-wide float, like span: 'page'.
const photoType = (id, name, defaultPlacement) => ({ id, name, shortLabel: 'photo',
  captionPrefix: '', numberingTemplate: '', resetOn: 'never', counterFormat: 'decimal',
  defaultPlacement });
const resourceTypes = [
  photoType('photo', 'Two-column photo', { position: 'top', columns: 2 }), // 128.3 mm
  photoType('photo-wide', 'Page-wide photo', { position: 'top', span: 'page' }), // 195 mm
  photoType('photo-foot', 'One-column photo', { position: 'bottom' }), // 61.7 mm, default
];
// A floated box takes `columns` the same way: the style sets it, a fence may override it
// with :::callout{type="pull" columns="3"}. A box set in the flow ('here') keeps to its column.
const pull = { id: 'pull', placement: 'top', columns: 2, backgroundEnabled: false,
  stripe: { enabled: true, side: 'top', width: pt(2.5), color: col('sea') }, // one device
  padding: { top: mm(3), right: pt(0), bottom: mm(1), left: pt(0) },
  body: { fontFamily: 'Fraunces', fontSize: pt(19), lineHeight: pt(2 * LEAD - 3),
    italic: true, textAlign: 'left', hyphenation: false, color: col('sea'),
    firstLineIndent: pt(0) } };
const visit = { id: 'visit', placement: 'top', // one column, at the head of the next free one
  background: col('tint'), padding: { top: mm(4), right: mm(4), bottom: mm(4), left: mm(4) },
  titleStyle: { fontFamily: label.fontFamily, textTransform: label.textTransform, fontWeight: 700, fontSize: pt(8.5), letterSpacing: pt(1.4),
    color: col('sea'), gap: mm(2) },
  body: { fontFamily: 'Barlow Condensed', fontWeight: 500, fontSize: pt(9.6),
    lineHeight: pt(12.4), textAlign: 'left', hyphenation: false, boldColor: col('sea'),
    paragraphSpacing: true, firstLineIndent: pt(0) } };
// #endregion

// #region spread: one photograph across the opening spread, the headline on the verso
const PHOTO = 165; // mm: how far down the recto the right half of the photograph bleeds
// The verso is its own heading style: the left half of the picture fills the page, and the
// kicker and headline are reversed out of the dark water at its foot. The picture reserves
// nothing, so nothing is pushed off the page; the recto's heading opens the next page.
const spread = { id: 'spread', span: 'page', advancedDesign: { enabled: true, slot: { elements: [
  { kind: 'image', id: 'photo', resourceId: 'spread-left', reserve: false,
    placement: { ...at('bleed', 'top-left'), size: { width: 'fill', height: 'fill' } } },
  { kind: 'text', id: 'kicker', content: '{attr.kicker}', ...label, fontSize: pt(10),
    letterSpacing: pt(2), color: col('paper'), // on a sea-blue tab: the water is too bright
    box: { backgroundColor: col('sea'), padding: { top: mm(1.2), right: mm(2.4),
      bottom: mm(1.2), left: mm(2.4) } },
    placement: at('page', 'top-left', 20, 188) },
  { kind: 'text', id: 'headline', content: '{titleText}', fontFamily: 'Fraunces',
    fontWeight: 600, fontSize: pt(66), lineHeight: 0.96, // a multiple of the size
    color: col('paper'), align: 'left', overflow: 'wrap',
    placement: at('#kicker', 'below', 0, 3, 150) },
] } } };
// The recto: the right half of the picture, cut to PHOTO mm, then the lead with its drop cap
// in the first column and the standfirst (the heading's own text) across the other two.
const air = { padding: { bottom: mm(6) } }; // empty padding counts: the columns start lower
const deck = { id: 'deck', span: 'page', advancedDesign: { enabled: true, slot: { elements: [
  { kind: 'image', id: 'photo', resourceId: 'spread-right', // cropped to 225 × 165 mm
    placement: { ...at('bleed', 'top-left'), size: { width: 'fill', height: mm(PHOTO) } } },
  { kind: 'text', id: 'credit', content: '{attr.credit}', ...label, fontWeight: 500,
    fontSize: pt(6.8), letterSpacing: pt(0.5), color: col('muted'), align: 'right',
    placement: at('container', 'top-right', 0, PHOTO - MARGIN.top + 2) },
  { kind: 'text', id: 'lead', content: '{attr.lead}', fontFamily: 'Source Serif 4',
    fontSize: pt(9.6), lineHeight: LEAD / 9.6, color: col('ink'), align: 'justify',
    hyphenate: true, box: air, placement: at('container', 'top-left', 0, PHOTO - 10, COLUMN),
    dropCap: { lines: 4, fontFamily: 'Fraunces', fontWeight: 600, color: col('sea'),
      gap: mm(1.6) } },
  { kind: 'text', id: 'standfirst', content: '{titleText}', fontFamily: 'Fraunces', italic: true,
    fontSize: pt(16.5), lineHeight: 1.24, color: col('ink'), align: 'left', overflow: 'wrap',
    placement: at('container', 'top-left', COLUMN + GUTTER, PHOTO - 11, 2 * COLUMN + GUTTER) },
  { kind: 'text', id: 'byline', content: '{attr.byline}', ...label, fontSize: pt(8.5),
    letterSpacing: pt(1.5), color: col('sea'), box: air,
    placement: at('#standfirst', 'below', 0, 4) },
] } } };
// #endregion

// #region heads: the magazine and the issue on the verso, the story on the recto
const head = { ...label, fontSize: pt(7.5), letterSpacing: pt(1.3), color: col('muted') };
const folio = { fontFamily: 'Barlow Condensed', fontWeight: 700, fontSize: pt(9.5),
  color: col('ink') };
const pin = (edge, x, y) => ({ anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(y) } });
const sides = [['even', 'left', 1], ['odd', 'right', -1]]; // 1: the outer edge is on the left
// The label is 2 pt smaller, so it sits 0.68 mm lower in its box: one shared baseline.
const DROP = (0.8 * 1.2 * 2 * 25.4) / 72;
const header = { elements: sides.flatMap(([parity, edge, s]) => [
  { kind: 'text', id: `folio-${parity}`, content: '{pageNumber}', ...folio, align: edge,
    placement: pin(`top-${edge}`, s * MARGIN.outer, 12) },
  { kind: 'text', id: `head-${parity}`, ...head, align: edge,
    content: s > 0 ? '{title} · {subtitle}' : '{chapterTitle}',
    placement: pin(`top-${edge}`, s * (MARGIN.outer + 9), 12 + DROP) },
].map((element) => ({ ...element, parity, pages: 'body' }))) }; // none on the spread
const footer = { elements: [{ kind: 'text', id: 'drop-folio', content: '{pageNumber}', ...folio,
  align: 'right', parity: 'odd', pages: 'opener', // the recto of the spread: a folio at the foot
  placement: pin('bottom-right', -MARGIN.outer, -12) }] };
// #endregion

// Screen edition (htmlViewer.overrides): single-column flow, fitted openers, inline floats.
const screenSpread = { id: 'spread', span: 'column', breakBefore: { enabled: false },
  marginBottom: mm(3), advancedDesign: { enabled: true, minHeight: mm(112), slot: { elements:
    spread.advancedDesign.slot.elements.map((e) => (e.id === 'photo'
      ? { ...e, reserve: true, fit: 'cover', focus: { x: 0.5, y: 0.72 },
        placement: { ...at('container', 'top-left'), size: { width: 'fill', height: mm(112) } } }
      : e.id === 'kicker' ? { ...e, fontSize: pt(9), placement: at('container', 'top-left', 8, 60) }
        : { ...e, fontSize: pt(38), placement: at('#kicker', 'below', 0, 2.5, 118) })) } } };
const screenDeck = { id: 'deck', span: 'column', breakBefore: { enabled: false },
  marginBottom: mm(2), advancedDesign: { enabled: true, slot: { elements: [
    { ...deck.advancedDesign.slot.elements[0], fit: 'cover',
      placement: { ...at('container', 'top-left'), size: { width: 'fill', height: mm(92) } } },
    { ...deck.advancedDesign.slot.elements[1], placement: at('container', 'top-right', 0, 94) },
    { ...deck.advancedDesign.slot.elements[3], fontSize: pt(15),
      placement: { ...at('container', 'top-left', 0, 101), size: { width: 'fill' } } },
    { ...deck.advancedDesign.slot.elements[4], box: undefined,
      placement: at('#standfirst', 'below', 0, 3.5) },
    { ...deck.advancedDesign.slot.elements[2],
      dropCap: { ...deck.advancedDesign.slot.elements[2].dropCap, lines: 3 },
      placement: { ...at('#byline', 'below', 0, 5), size: { width: 'fill' } } },
  ] } } };
const inline = { placement: 'here', columns: undefined,
  marginTop: pt(LEAD), marginBottom: pt(LEAD) };
const screen = {
  layout: { layoutType: 'single', fitFiguresToPage: true },
  resourceTypes: resourceTypes.map((r) => ({ ...r, defaultPlacement: { position: 'here' } })),
  headings: { levels: [{ level: 1, span: 'column', breakBefore: { enabled: false } }] },
  headingStyles: [screenSpread, screenDeck],
  calloutStyles: [{ ...pull, ...inline }, { ...visit, ...inline }],
  header: { elements: [] }, footer: { elements: [] },
};

const config = {
  canvasViewer: { pageGap: 0 }, // the Canvas joins the two pages of a spread
  locale: 'en-gb', // British English hyphenation to match the copy
  colorPalette, resourceTypes,
  page: { width: mm(TRIM.width), height: mm(TRIM.height), dpi: 150,
    margins: { top: mm(MARGIN.top), bottom: mm(MARGIN.bottom), left: mm(MARGIN.inner),
      right: mm(MARGIN.outer), mirror: true } }, // left is the inner side
  layout,
  bodyText: { fontFamily: 'Source Serif 4', fontSize: pt(9.6), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(3), indentAfterHeading: false,
    // A 40-character measure: a line no break can set within twice the normal space takes up
    // to 0.015 em of tracking for the rest instead of spreading its spaces wider still.
    minWordSpacing: 0.7, maxJustifyTracking: 15, avoidRunts: true,
    hyphenateAcrossColumns: 'withinPage' }, // no word is divided over a page
  headings: { fontFamily: 'Fraunces', fontWeight: 600, color: col('sea'), levels: [
    // parity 'any': the spread opens on the next page (the default waits for a recto).
    { level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' } },
    { level: 2, fontSize: pt(12.5), lineHeight: pt(LEAD),
      marginTop: pt(LEAD), marginBottom: pt(0) }, // crossheads, one grid line above
  ] },
  headingStyles: [spread, deck],
  calloutStyles: [pull, visit],
  chipStyles: [{ id: 'end', background: col('sea'), borderWidth: pt(0), borderRadius: pt(0),
    fontSize: em(0.6), paddingX: em(0.5), paddingY: em(0), gap: em(0.6) }], // a square
  captionStyle: { fontFamily: 'Barlow Condensed', fontSize: pt(8.6),
    lineHeight: pt(10.6), color: col('ink'), gap: mm(2),
    note: { fontSize: pt(7), color: col('muted'), gap: mm(0.5) } },
  paragraphStyles: [{ id: 'colophon', fontFamily: 'Barlow Condensed', fontWeight: 500,
    fontSize: pt(7.4), lineHeight: pt(9.6), color: col('muted'), textAlign: 'left',
    firstLineIndent: pt(0), marginTop: pt(LEAD) }],
  header, footer, htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
// #region resources: the photographs, declared once by their real pixels
const CREDIT = 'Photograph generated with diffusion models';
// Pixels at the page's 150 dpi (gotcha: bitmap-print-size): each shrinks to its frame.
const photo = (id, [w, h], altText, caption, typeId = 'photo') => ({ id, typeId,
  kind: 'bitmap', createdAt: 0, updatedAt: 0, altText,
  bitmap: { fileId: `${id}-${w}.jpg`, format: 'jpeg', width: w, height: h },
  note: CREDIT, ...(caption && { caption }) });
const resources = [ // the two halves of the spread are drawn by the headings, never cited
  photo('spread-left', [1200, 1584], 'Salt pans at sunrise, the sky mirrored in still brine.'),
  photo('spread-right', [1200, 880], 'A salt raker at work below a row of white salt heaps.'),
  photo('raker', [1500, 1125], 'A wooden rake pushing a ridge of wet salt crystals.',
    'Raking the crystallisers at dawn. The salt rolls up in a ridge; a rake that digs in '
    + 'tears the clay floor and greys the harvest.'),
  photo('pans', [1840, 1150], 'Rectangular salt pans in pink, ochre and grey by the sea.',
    'The Alvarra flats from the lighthouse hill. The pink basins are nearly ready: an alga '
    + 'colours the brine once it holds more than 200 grams of salt a litre.', 'photo-wide'),
  photo('flor', [1200, 1488], 'An older woman in a straw hat holding a basket of salt.',
    'Amélia Sousa with an afternoon’s flor de sal, about four kilos from two pans.', 'photo-foot'),
  photo('sieve', [1500, 1125], 'Hands skimming a crust of salt crystals with a round sieve.',
    'Skimming the flower: the sieve works the downwind edge of the pan, where the breeze has '
    + 'drifted the crust.'),
  photo('quay', [960, 1200], 'Sacks of salt on a harbour quay beside a blue boat at dusk.',
    'Porto Velho, the last week of September: fifty-kilo sacks wait for the mainland boat.'),
  { id: 'map', typeId: 'photo', kind: 'svg', createdAt: 0, updatedAt: 0, // drawn below
    svg: { fileId: 'map.svg', width: MAP.width * 10, height: MAP.height * 10 },
    placement: { position: 'here' }, // in the sidebar, under its title
    caption: 'The Alvarra pans lie on the eastern flats, 6 km from Porto Velho along the flat '
      + 'coast road. Pink basins are ripe brine; grey ones are resting.',
    altText: 'A labelled map of Marisal showing the Alvarra salt pans at its eastern end, '
      + 'Lighthouse Hill on the north shore, Porto Velho at the south-west, the coast road and '
      + 'the ferry route.' },
];
// #endregion

const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// #region art: the sidebar's locator map of Marisal, labelled in Barlow Condensed
function islandMap() { // in mm: a long, low island lying south-west to north-east
  const f = (id, a = 1) => `fill="${palette[id]}"${a < 1 ? ` fill-opacity="${a}"` : ''}`;
  const lbl = (x, y, size, text, extra = '') => `<text x="${x}" y="${y}" `
    + `font-family="Barlow Condensed" font-size="${size}" ${extra}>${text}</text>`;
  const island = 'M9.8 33.4C10.6 29.8 14.4 25.4 19.6 21.8C23.4 19.2 27.6 17.6 32.5 16.0'
    + 'C37.8 14.3 43.2 12.2 46.8 13.0C49.4 13.6 49.8 16.4 48.0 19.2C46.2 22.0 42.6 24.4 '
    + '37.8 26.8C32.2 29.6 26.2 33.2 20.4 35.4C15.6 37.2 9.2 36.2 9.8 33.4Z';
  const resting = new Set(['0,2', '2,0', '4,1', '3,2']);
  const pans = []; // a grid of salt basins on the eastern flats, tilted with the shore
  for (let c = 0; c < 5; c++) {
    for (let r = 0; r < 3; r++) {
      if ((c === 0 && r === 0) || (c === 4 && r === 2)) continue;
      const [u, v] = [(c - 2) * 2.15, (r - 1) * 1.55];
      const [rad, cx, cy] = [(-27 * Math.PI) / 180, 40.3, 18.8];
      const x = cx + u * Math.cos(rad) - v * Math.sin(rad);
      const y = cy + u * Math.sin(rad) + v * Math.cos(rad);
      pans.push(`<rect x="${(x - 0.9).toFixed(2)}" y="${(y - 0.6).toFixed(2)}" width="1.8" `
        + `height="1.2" transform="rotate(-27 ${x.toFixed(2)} ${y.toFixed(2)})" `
        + `${f(resting.has(`${c},${r}`) ? 'rule' : 'salt')}/>`);
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${MAP.width * 10}" `
    + `height="${MAP.height * 10}" viewBox="0 0 ${MAP.width} ${MAP.height}">`
    + `<rect width="${MAP.width}" height="${MAP.height}" ${f('sea', 0.14)}/>`
    + `<path d="${island}" fill="none" stroke="${palette.sea}" stroke-opacity="0.16" `
    + 'stroke-width="2.2"/>'
    + `<path d="${island}" ${f('paper')} stroke="${palette.muted}" stroke-width="0.32"/>`
    + pans.join('')
    + `<path d="M15.4 34.2C21.8 32.5 28.4 28.2 35.4 22.8" fill="none" `
    + `stroke="${palette.muted}" stroke-width="0.4"/>` // coast road, 6 km
    + `<circle cx="14.8" cy="34.5" r="1.05" ${f('ink')} stroke="${palette.paper}" `
    + 'stroke-width="0.35"/>' // Porto Velho
    + `<path d="M25.6 19.8L26.8 17.5L28.0 19.8Z" ${f('ink')}/>` // Lighthouse Hill
    + `<path d="M14.0 35.6C10.8 39.8 7.0 44.2 3.0 47.4" fill="none" stroke="${palette.sea}" `
    + 'stroke-width="0.45" stroke-dasharray="1.1 0.8"/>' // ferry route
    + `<path d="M2.2 46.1L3.0 47.4L4.4 46.9Z" ${f('sea')}/>` // arrowhead (no <marker>)
    + `<path d="M5.2 10.6V6.2M4.3 7.5L5.2 6.0L6.1 7.5" fill="none" stroke="${palette.sea}" `
    + 'stroke-width="0.35"/>' // north arrow
    + lbl(5.2, 5.1, 2.4, 'N', `font-weight="700" text-anchor="middle" ${f('sea')}`)
    + lbl(25.2, 13.7, 2.3, 'LIGHTHOUSE HILL', `font-weight="600" letter-spacing="0.15" `
      + `text-anchor="middle" ${f('ink')}`)
    + `<path d="M26.2 14.5L26.7 17.0" stroke="${palette.muted}" stroke-width="0.25"/>`
    + lbl(24.8, 27.6, 2.8, 'MARISAL', `font-weight="600" letter-spacing="1" text-anchor="middle" `
      + `transform="rotate(-28 24.8 27.6)" ${f('muted', 0.6)}`)
    + lbl(43.2, 31.3, 2.5, 'ALVARRA PANS', `font-weight="700" letter-spacing="0.18" `
      + `text-anchor="middle" ${f('sea')}`)
    + `<path d="M43.2 28.8L41.8 22.8" stroke="${palette.sea}" stroke-width="0.25"/>`
    + lbl(16.8, 39.8, 2.5, 'PORTO VELHO', `font-weight="700" letter-spacing="0.18" ${f('ink')}`)
    + lbl(9.2, 48.2, 2.1, 'FERRY · 2h 40m', `font-weight="600" letter-spacing="0.15" ${f('sea')}`)
    + `<rect x="37.2" y="47.8" width="6.2" height="0.9" ${f('sea')}/>`
    + `<rect x="43.4" y="47.8" width="6.2" height="0.9" ${f('paper')} stroke="${palette.sea}" `
    + 'stroke-width="0.25"/>'
    + lbl(37.2, 46.8, 2.0, '0', `font-weight="600" text-anchor="middle" ${f('muted')}`)
    + lbl(43.4, 46.8, 2.0, '2', `font-weight="600" text-anchor="middle" ${f('muted')}`)
    + lbl(49.6, 46.8, 2.0, '4 km', `font-weight="600" text-anchor="middle" ${f('muted')}`)
    + '</svg>';
}
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { // text, display and label faces, loaded before the build
  'Source Serif 4': ['400', '400i', '600'], Fraunces: ['400i', '600'],
  'Barlow Condensed': ['400', '500', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await Promise.all([...resources.filter((r) => r.bitmap).map(({ bitmap }) =>
  loadImage(bitmap.fileId, asset(bitmap.fileId))), loadSvg('map.svg', islandMap())]);
// Pages 84–89 of the issue: page 84 is a verso, so the opener lies open as a spread.
const continuation = { pageIndexOffset: 83, pageNumbering: { startAt: 84 } };
const doc = await buildDocumentWithFonts({ markdown, resources, continuation }, config,
  kitFonts(FONTS));
showPages(doc, { title: 'Magazine feature on a three-column grid' });

// @kit core fonts viewer images · the Cookbook inlines cookbook/_kit/*.js here
