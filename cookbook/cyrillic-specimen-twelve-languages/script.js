// ═══ Postext Cookbook · Nº 209 · Twelve Cyrillic languages in one type specimen ═══════
// https://postext.dev/en/cookbook/cyrillic-specimen-twelve-languages
// Code: MIT · Text: UDHR, article 1 (UN, PD) and lines by twelve authors (PD) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.1
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the colophon ('en' | 'es' | 'ru')
const RECIPE = 'cyrillic-specimen-twelve-languages';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// The sheet of a type foundry between the wars: black, vermilion and two dull inks on cream.
const palette = {
  ink: '#1d1b1a', red: '#b8321e', pine: '#1f4b4a', // text & heavy rules; vermilion; pine tiles
  ochre: '#d59b3a', cream: '#f6efdf', muted: '#655d51', // ochre; paper; alphabets & colophon
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.red })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['Source Serif 4', 'Source Sans 3']; // both draw local forms by language
const [BODY, LEAD] = [10.5, 14]; // pt
const at = (to, edge, x = 0, y = 0) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) } });
const text = (id, content, look, placement) => ({ kind: 'text', id, content, overflow: 'wrap',
  ...look, placement });
const face = (fontFamily, size, fontWeight, color, extra = {}) => ({ fontFamily,
  fontSize: pt(size), fontWeight, color: col(color), ...extra });

// #region page: 84 × 108/16, 205 × 260 mm trimmed, three columns to a plate
const [TRIM_W, SIDE] = [205, 15]; // mm
const page = { sizePreset: '84x108/16', dpi: 150, backgroundColor: col('cream'),
  margins: { top: mm(18), bottom: mm(17), left: mm(SIDE), right: mm(SIDE), mirror: true } };
const COLUMN_GAP = 6; // mm
// #endregion

// #region answer: each passage named in its own language, for its breaks and its letters
// The document is Russian, so that is what divides and shapes anything left unnamed. A
// passage names its language on its container:
//   :::paragraphs{style="article" lang=bg}
// Its words are divided by Bulgarian patterns and kept together by Bulgarian rules; it is
// measured, painted and embedded with the Bulgarian forms (locl) the font holds, and tagged
// as Bulgarian in the HTML and the PDF. A run inside a line takes :ltr[…]{lang=bg}.
const LOCALE = 'ru';
const bodyText = { // config.bodyText
  fontFamily: SERIF, fontSize: pt(BODY), lineHeight: pt(LEAD), color: col('ink'),
  boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
  textAlign: 'justify', firstLineIndent: pt(0),
  // 54 mm hold about 32 letters: words are divided at two letters, the spaces give from
  // 0.75 to 1.8 of the face's own, and a line takes up to 20 ‰ of tracking.
  hyphenation: { leftMin: 2, rightMin: 2 }, minWordSpacing: 0.75, maxWordSpacing: 1.8,
  maxJustifyTracking: 20, optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true,
  avoidRunts: true, shapingLanguage: 'document', // the default: locale, then lang
};
const passages = [ // config.paragraphStyles
  { id: 'article', firstLineIndent: pt(0), marginBottom: pt(LEAD / 2) },
  { id: 'line', fontSize: pt(11.2), lineHeight: pt(LEAD), textAlign: 'left',
    italicColor: col('red'), hyphenation: { enabled: false }, marginBottom: pt(LEAD / 2) },
  { id: 'abc', ...face(SANS, 8.4, 400, 'muted'), lineHeight: pt(11.4), textAlign: 'left',
    hyphenation: { enabled: false } },
];
// #endregion

// #region entry: a heavy rule, the language's name and the letters Russian lacks
// ## Українська {code="uk" letters="33 буквы" special="Ґ Є І Ї"}
const entry = { level: 2, fontFamily: SERIF, fontSize: pt(21), lineHeight: pt(26), fontWeight: 900,
  marginTop: pt(0), marginBottom: pt(LEAD / 4),
  advancedDesign: { enabled: true, minHeight: mm(25.4), slot: { elements: [
    { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(2.5), color: col('ink'),
      placement: { ...at('container', 'top-left'), size: { width: 'fill' } } },
    text('code', '{attr.code}', face(SANS, 8, 700, 'red', { textTransform: 'uppercase',
      letterSpacing: pt(1.2) }), at('container', 'top-left', 0, 2.6)),
    text('count', '{attr.letters}', face(SANS, 8, 400, 'muted', { align: 'right' }),
      at('container', 'top-right', 0, 2.6)),
    text('name', '{titleText}', face(SERIF, 22, 900, 'ink', { lineHeight: 1.1 }),
      at('container', 'top-left', 0, 6.6)),
    text('special', '{attr.special}', face(SERIF, 17, 700, 'red', { lineHeight: 1.2 }),
      at('container', 'top-left', 0, 18)),
  ] } } };
// #endregion

// #region plate: the band over a page of six languages
const plate = { id: 'plate', breakBefore: { enabled: true, parity: 'any' }, marginBottom: pt(LEAD),
  advancedDesign: { enabled: true, minHeight: mm(20), slot: { elements: [
    text('title', '{titleText}', face(SERIF, 27, 900, 'red', { lineHeight: 1.1, align: 'left' }),
      { ...at('container', 'top-left'), size: { width: 'fill' } }),
    text('lead', '{attr.lead}', face(SANS, 10.5, 400, 'ink', { lineHeight: 1.3, align: 'left' }),
      { ...at('#title', 'below', 0, 1.5), size: { width: 'fill' } }),
  ] } } };
// #endregion

// #region cover: twelve letters, one from each alphabet, on a wall of tiles
const [TILE_W, TILE_H] = [TRIM_W / 3, 52]; // mm
const INKS = ['red', 'ink', 'ochre', 'pine', 'cream', 'red', 'ink', 'ochre', 'pine', 'red', 'ink',
  'cream']; // ink of each tile, row by row
const tile = (ink, i) => {
  const place = { ...at('page', 'top-left', (i % 3) * TILE_W, Math.floor(i / 3) * TILE_H),
    size: { width: mm(TILE_W), height: mm(TILE_H) } };
  const letter = ink === 'cream' ? 'red' : ink === 'ochre' ? 'ink' : 'cream';
  return [{ kind: 'box', id: `tile-${i}`, style: { backgroundColor: col(ink) }, placement: place },
    text(`letter-${i}`, `{attr.l${i + 1}}`, face(SERIF, 108, 900, letter, { align: 'center',
      verticalAlign: 'center', lineHeight: 1 }), place)];
};
const cover = { id: 'cover', breakBefore: { enabled: true, parity: 'any' },
  header: { elements: [] }, footer: { elements: [] },
  advancedDesign: { enabled: true, minHeight: mm(200), slot: { elements: [
    ...INKS.flatMap(tile),
    text('title', '{titleText}', face(SERIF, 40, 900, 'ink', { lineHeight: 1.05, align: 'left' }),
      { ...at('page', 'top-left', SIDE, 4 * TILE_H + 10), size: { width: mm(TRIM_W - 2 * SIDE) } }),
    text('subtitle', '{subtitle}', face(SANS, 13, 400, 'muted', { lineHeight: 1.3, align: 'left' }),
      { ...at('#title', 'below', 0, 2), size: { width: 'fill' } }),
  ] } } };
// #endregion

// #region forms: the same letters at display size, each row in its own language
const tabs = (...at) => at.map((x) => ({ position: mm(x), align: 'start' }));
const formsStyles = [ // config.paragraphStyles
  { id: 'forms', fontSize: pt(29), lineHeight: pt(3 * LEAD), textAlign: 'left',
    tabStops: tabs(26, 78), hyphenation: { enabled: false } },
  { id: 'weights', fontSize: pt(15.5), lineHeight: pt(2 * LEAD), textAlign: 'left',
    hyphenation: { enabled: false } },
  { id: 'cuts', fontSize: pt(12), lineHeight: pt(1.5 * LEAD), textAlign: 'left',
    tabStops: tabs(23.5), hyphenation: { enabled: false } },
  { id: 'colophon', ...face(SANS, 7.8, 400, 'muted'), lineHeight: pt(11), textAlign: 'left',
    marginTop: pt(3 * LEAD), hyphenation: { locale: LANG, enabled: false } },
];
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow, fitted tiles, scaled rows.
const [SW, SH] = [137 / 3, 34]; // tile size inside a 137 mm screen measure
const sSlot = (src, h, fn) => ({ enabled: true, minHeight: mm(h),
  slot: { elements: src.advancedDesign.slot.elements.map(fn) } });
const sTile = (e) => {
  const m = /^(tile|letter)-(\d+)$/.exec(e.id);
  if (!m) return e.id === 'title' ? { ...e, fontSize: pt(32), placement: {
    ...at('container', 'top-left', 0, 4 * SH + 8), size: { width: 'fill' } } }
    : { ...e, fontSize: pt(11.5) };
  const i = +m[2], p = at('container', 'top-left', (i % 3) * SW, Math.floor(i / 3) * SH);
  return { ...e, ...(m[1] === 'letter' && { fontSize: pt(70) }),
    placement: { ...p, size: { width: mm(SW), height: mm(SH) } } };
};
const sEntryEl = { rule: { thickness: pt(2) },
  code: { fontSize: pt(7), placement: at('container', 'top-left', 0, 2) },
  count: { fontSize: pt(7), placement: at('container', 'top-right', 0, 2) },
  name: { fontSize: pt(14.5), placement: at('container', 'top-left', 0, 5.2) },
  special: { fontSize: pt(11.5), placement: at('container', 'top-left', 0, 12.8) } };
const sPara = { article: { marginBottom: pt(5.5) }, abc: { fontSize: pt(7), lineHeight: pt(9.4) },
  line: { fontSize: pt(9.2), lineHeight: pt(11.8), marginBottom: pt(5.5) },
  forms: { fontSize: pt(20), lineHeight: pt(28), tabStops: tabs(22, 58) },
  weights: { fontSize: pt(11.2), lineHeight: pt(18) },
  cuts: { fontSize: pt(9), lineHeight: pt(14.5), tabStops: tabs(17.5) },
  colophon: { fontSize: pt(7.5), lineHeight: pt(10.5), marginTop: pt(22) } };
const sPlate = sSlot(plate, 16, (e) => ({ ...e, fontSize: pt(e.id === 'title' ? 22 : 9.5) }));
const screen = { footer: { elements: [] }, layout: { layoutType: 'single', gutterWidth: mm(5) },
  bodyText: { fontSize: pt(8.5), lineHeight: pt(11.5), textAlign: 'left' },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false } },
    { level: 2, fontSize: pt(14.5), lineHeight: pt(18), marginBottom: pt(3),
      advancedDesign: sSlot(entry, 18.5, (e) => ({ ...e, ...sEntryEl[e.id] })) },
    { level: 3, fontSize: pt(10), lineHeight: pt(13), marginTop: pt(12), marginBottom: pt(2) }] },
  headingStyles: [
    { ...cover, breakBefore: { enabled: false }, marginBottom: mm(10),
      advancedDesign: sSlot(cover, 168, sTile) },
    { ...plate, breakBefore: { enabled: false }, marginTop: mm(8), marginBottom: pt(10),
      advancedDesign: sPlate }],
  paragraphStyles: [...passages, ...formsStyles].map((s) => ({ ...s, ...sPara[s.id] })),
  characterStyles: [{ id: 'who', ...face(SANS, 7.2, 400, 'muted') },
    { id: 'black', fontWeight: 900 }, { id: 'tag', ...face(SANS, 7.2, 400, 'muted') }] };

const folio = (parity, edge, x) => text(`folio-${parity}`, '{pageNumber}',
  face(SANS, 9, 700, 'ink', { parity }), at('page', edge, x, -9));
const config = {
  locale: LOCALE, colorPalette, page, bodyText, // locale written out, never LANG
  layout: { layoutType: 'single', gutterWidth: mm(COLUMN_GAP),
    columnRule: { enabled: false, color: col('muted'), lineWidth: pt(0.5) } },
  headings: { fontFamily: SERIF, fontWeight: 900, color: col('ink'), levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'any' } }, entry,
    { level: 3, fontFamily: SANS, fontSize: pt(11), lineHeight: pt(LEAD), fontWeight: 700,
      color: col('red'), marginTop: pt(LEAD), marginBottom: pt(0) }] },
  headingStyles: [cover, plate], paragraphStyles: [...passages, ...formsStyles],
  characterStyles: [{ id: 'who', ...face(SANS, 8.4, 400, 'muted') },
    { id: 'black', fontWeight: 900 }, { id: 'tag', ...face(SANS, 9, 400, 'muted') }],
  header: { elements: [] }, htmlViewer: { overrides: screen },
  footer: { elements: [folio('even', 'bottom-left', SIDE), folio('odd', 'bottom-right', -SIDE)] } };

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = [/* @content:text */ '', /* @content */ ''].join('\n\n');

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '700', '900'], 'Source Sans 3': ['400', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitCyrillicFonts(FONTS));
showPages(doc, { title: 'Двенадцать кириллиц' });
offerPdf(() => renderToPdf(doc, { fontProvider: cyrillicPdfProvider }), `${RECIPE}.pdf`);

// @kit core fonts viewer pdf cyrillic · the Cookbook inlines cookbook/_kit/*.js here
