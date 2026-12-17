// ═══ Postext Cookbook · Nº 232 · Lists of figures and tables ═══════════════════════
// https://postext.dev/en/cookbook/lists-of-figures-and-tables
// Code: MIT · Text: original (CC BY 4.0) · Pictures: diffusion models
// Fonts: Literata, Fraunces, Work Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.6
//
// A field guide to the salt marsh: a contents page, a list of figures and a list of tables,
// then three short chapters whose paintings and tables float to where the text cites them.
// The lists print each resource's number, its caption (a short one when it has one) and the
// page where it landed.
import { buildDocumentWithFonts, renderPageToCanvas, registerResourceImage,
  defaultResourceTypes, parseTSV } from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'lists-of-figures-and-tables';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#1d2621', marsh: '#2f6656', // text, a green-black; the one accent
  tint: '#e6eee8', rule: '#c4cfc8', muted: '#5b6760', // opener band; hairlines; heads, notes
  paper: '#fbfaf5' }; // the page: the paintings were tinted to it
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.marsh }) // the defaults'
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [TEXT, DISPLAY, LABEL] = ['Literata', 'Fraunces', 'Work Sans']; // body, display, labels
const PAGE = { w: 148, h: 210, top: 22, bottom: 21, inner: 18, outer: 15 }; const LEAD = 13.5;

// #region answer: two lists from one :::toc each, styled per resource type in toc.lists
// The Markdown, after the contents:
//   # List of figures {style="front" toc="false"}
//   :::toc{of="figure" keep="1"}      one row per cited figure, under its chapter's title
//   # List of tables {style="front-next" toc="false"}
//   :::toc{of="table" label="prefixed"}      "Table 1.1" in the number column
const number = { numberFontFamily: LABEL, numberFontSize: pt(8), numberFontWeight: 600,
  numberColor: col('marsh'), numberWidth: mm(7), numberGap: mm(2.5) }; // one column for all
const toc = {
  levels: [
    { level: 1, fontFamily: TEXT, fontSize: pt(10), fontWeight: 600, ...number,
      marginTop: pt(LEAD / 2) },
    { level: 2, fontFamily: TEXT, fontSize: pt(9.5), italic: true, indent: mm(7) } ],
  pageNumber: { fontFamily: LABEL, fontSize: pt(8), fontWeight: 600, color: col('marsh') },
  leader: { char: '. ', gap: mm(2), color: col('rule') },
  lists: { // keyed by resource type id; unset fields fall back to the first contents level
    // A caption with no listCaption prints its first sentence only.
    figure: { caption: 'sentence', fontSize: pt(9), fontWeight: 400, ...number },
    // 'Table 1.1' needs a wider number column than the figures' 7 mm.
    table: { fontSize: pt(9), fontWeight: 400, ...number, numberWidth: mm(15) } } };
// #endregion

// #region figures: each painting's caption, and the short form the list prints instead
// content.captions.<lang>.md: one block per picture, a line each for id, caption, short
// caption ('-' for none) and alt text. The short caption becomes the resource's listCaption.
const captions = /* @content:captions */ '';
const CAPTIONS = Object.fromEntries(captions.trim().split(/\n\s*\n/)
  .map((block) => block.split('\n').map((line) => line.trim()))
  .map(([id, caption, short, altText]) => [id, { altText, ...(caption !== '-' && { caption }),
    ...(short !== '-' && { listCaption: short }) }]));
const PICTURES = { // file in assets/, pixels, and the share of the measure it prints at
  marsh: ['marsh-1400.jpg', 1400, 799, 1], zones: ['zones-1400.jpg', 1400, 497, 1],
  creek: ['creek-1300.jpg', 1300, 824, 1],
  glasswort: ['glasswort-900.jpg', 900, 939, 0.48], lavender: ['lavender-900.jpg', 900, 900, 0.54],
  waders: ['waders-1300.jpg', 1300, 726, 1] };
const figure = (id) => { const [fileId, w, h, share] = PICTURES[id];
  return { id, typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, ...CAPTIONS[id],
    bitmap: { fileId, format: 'jpeg', width: w, height: h },
    placement: { position: 'auto', width: share, align: 'center' } }; }; // where it is cited
// #endregion

// #region tables: three tables pasted as TSV, with their captions and notes
// content.tables.<lang>.md: one block per table: id, caption, note ('-' for none), then rows.
const tableText = /* @content:tables */ '';
const WIDTHS = { tides: [1.1, 1.5, 1, 1.5], flowering: [1.4, 1.6, 1.4, 0.8], // relative
  bills: [1.5, 0.8, 2.7] };
const tables = tableText.trim().split(/\n\s*\n/).map((block) => {
  const [id, caption, note, ...rows] = block.split('\n');
  const model = { ...parseTSV(rows.join('\n'), { headerRows: 1 }), columnWidths: WIDTHS[id] };
  return { id, typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0, caption,
    ...(note !== '-' && { note }), table: { model }, placement: { position: 'auto' } }; });
// #endregion

// #region pages: the title page and the front matter, out of the contents and unnumbered
const at = (to, edge, x, y, width) => ({ anchor: { to, edge },
  offset: { x: mm(x), y: mm(y) }, ...(width && { size: { width, height: 'auto' } }) });
const text = (id, content, family, size, color, placement, extra) => ({ kind: 'text', id,
  content, fontFamily: family, fontSize: pt(size), color: col(color), placement,
  align: 'left', overflow: 'wrap', ...extra });
const caps = (size) => ({ fontWeight: 600, textTransform: 'uppercase',
  letterSpacing: pt(size * 0.18) }); // capitals tracked 0.18 em
const ART_H = PAGE.w * 799 / 1400; // mm: the painting across the page, at its own ratio
// span 'column' and no design: these pages do not take the chapters' opener.
const front = { numbered: false, toc: false, breakBefore: { enabled: true, parity: 'any' },
  span: 'column', advancedDesign: { enabled: false, slot: { elements: [] } },
  header: { elements: [] }, footer: { elements: [] }, // no running heads, no folio
  fontFamily: DISPLAY, fontSize: pt(20), lineHeight: pt(2 * LEAD), fontWeight: 600,
  color: col('ink'), marginTop: pt(0), marginBottom: pt(LEAD) };
const headingStyles = [
  { ...front, id: 'title-page', span: 'page', marginBottom: pt(0),
    advancedDesign: { enabled: true, slot: { elements: [
      { kind: 'image', id: 'art', resourceId: 'marsh',
        placement: at('bleed', 'top-left', 0, 0, 'fill') },
      text('series', '{attr.series}', LABEL, 7.5, 'marsh',
        at('page', 'top-left', PAGE.inner, ART_H + 3), caps(7.5)),
      text('title', '{title}', DISPLAY, 34, 'ink', at('#series', 'below', -0.6, 1.5),
        { fontWeight: 600, lineHeight: 1.05 }),
      text('subtitle', '{subtitle}', TEXT, 11, 'ink', at('#title', 'below', 0.6, 1.5, mm(114)),
        { italic: true, lineHeight: 1.3 }),
      text('label', '{titleText}', LABEL, 8, 'marsh', at('#subtitle', 'below', 0, 9), caps(8)),
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(0.5),
        color: col('rule'), placement: at('#label', 'below', 0, 1.5, 'fill') } ] } } },
  { ...front, id: 'front' },
  { ...front, id: 'front-next', breakBefore: { enabled: false }, marginTop: pt(2 * LEAD) } ];
// #endregion

// #region chapters: an opener band, the chapter number, the title; heads on body pages
const BAND = 36; // mm: the tint band the opener sets its title on
const opener = { enabled: true, minHeight: mm(BAND + 6), slot: { elements: [
  { kind: 'box', id: 'band', style: { backgroundColor: col('tint') }, placement: { // from trim
    ...at('bleed', 'top-left', 0, 0), size: { width: 'fill', height: mm(PAGE.top + BAND) } } },
  text('kicker', t({ en: 'Chapter {chapterNumber}', es: 'Capítulo {chapterNumber}' }), LABEL,
    8, 'marsh', at('container', 'top-left', 0, 10), caps(8)),
  text('title', '{titleText}', DISPLAY, 23, 'ink', at('#kicker', 'below', -0.5, 1.5, 'fill'),
    { fontWeight: 600, lineHeight: 1.08 })] } };
const head = (id, content, parity, x, extra) => text(id, content, LABEL, 7, 'muted',
  at('page', x > 0 ? 'top-left' : 'top-right', x, 12), { ...caps(7), parity, pages: 'body',
    align: x > 0 ? 'left' : 'right', ...extra });
const folio = { fontWeight: 700, color: col('marsh') };
const header = { elements: [head('verso-folio', '{pageNumber}', 'even', PAGE.outer, folio),
  head('verso-title', '{title}', 'even', PAGE.outer + 8),
  head('recto-title', '{chapterTitle}', 'odd', -(PAGE.outer + 8)),
  head('recto-folio', '{pageNumber}', 'odd', -PAGE.outer, folio)] };
const footer = { elements: [text('drop-folio', '{pageNumber}', LABEL, 7.5, 'marsh',
  at('page', 'bottom', 0, -11), { ...folio, pages: 'opener', align: 'center' })] };
// #endregion

// Screen edition (htmlViewer.overrides): continuous flow, container-fitted openers, no heads.
const S_ART = 137 * 799 / 1400; const C = 'container'; const NB = { enabled: false };
const rep = (els, m) => els.map((e) => (m[e.id] ? { ...e, ...m[e.id] } : e));
const sBox = (h, els) => ({ enabled: true, minHeight: mm(h), slot: { elements: els } });
const sOp = sBox(30, rep(opener.slot.elements, { kicker: { placement: at(C, 'top-left', 6, 5) },
  band: { placement: { ...at(C, 'top-left', 0, 0), size: { width: 'fill', height: mm(27) } } },
  title: { fontSize: pt(21), placement: at('#kicker', 'below', -0.4, 1.5, mm(125)) } }));
const sTitle = sBox(S_ART + 54, rep(headingStyles[0].advancedDesign.slot.elements, {
  art: { placement: at(C, 'top-left', 0, 0, 'fill') },
  series: { placement: at(C, 'top-left', 0, S_ART + 4) } }));
const screen = { header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, span: 'column', breakBefore: NB, marginTop: pt(2 * LEAD),
    advancedDesign: sOp }] },
  headingStyles: [{ ...headingStyles[0], span: 'column', breakBefore: NB, advancedDesign: sTitle },
    { ...headingStyles[1], breakBefore: NB, marginTop: pt(2 * LEAD) }, headingStyles[2]] };

const config = {
  locale: t({ en: 'en-us', es: 'es' }), colorPalette, toc, headingStyles, header, footer,
  resourceTypes: defaultResourceTypes(LANG).map((type) => (type.id === 'table'
    ? { ...type, captionStyle: { position: 'above' } } : type)), // a table's caption heads it
  htmlViewer: { overrides: screen }, layout: { layoutType: 'single' },
  page: { sizePreset: 'custom', width: mm(PAGE.w), height: mm(PAGE.h), dpi: 150,
    backgroundColor: col('paper'), margins: { top: mm(PAGE.top), bottom: mm(PAGE.bottom),
      left: mm(PAGE.inner), right: mm(PAGE.outer), mirror: true } },
  bodyText: { fontFamily: TEXT, fontSize: pt(9.5), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('marsh'),
    firstLineIndent: mm(4), indentAfterHeading: false,
    optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: DISPLAY, fontWeight: 600, color: col('ink'), levels: [
    { level: 1, span: 'page', numberingTemplate: '{1}', breakBefore: { parity: 'any' },
      marginTop: pt(0), marginBottom: pt(0), advancedDesign: opener },
    { level: 2, fontSize: pt(12), lineHeight: pt(LEAD), italic: true, color: col('marsh'),
      marginTop: pt(LEAD), marginBottom: pt(0) }] },
  captionStyle: { fontFamily: LABEL, fontSize: pt(7.8), color: col('ink'), gap: mm(2),
    labelColor: col('marsh'), note: { color: col('muted') } },
  tableStyle: { rules: 'horizontal', borderColor: col('rule'), borderWidth: pt(0.5),
    headerBackground: col('marsh'), headerColor: col('paper'), headerFontFamily: LABEL,
    headerFontSize: pt(7.2), bodyFontFamily: TEXT, bodyFontSize: pt(8.2),
    bodyColor: col('ink'), cellPadding: mm(1.3), figureStyle: 'tabular' },
  paragraphStyles: [{ id: 'colophon', fontFamily: LABEL, fontSize: pt(7), lineHeight: pt(10),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(LEAD) }] };

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// The title page's painting (marsh) is a design image: nothing cites it, so no list prints it.
const resources = [...Object.keys(PICTURES).map(figure), ...tables];
await Promise.all(Object.values(PICTURES).map(([file]) => loadImage(file, asset(file))));

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '400i', '600', '700'], // text, contents, tables, refs
  Fraunces: ['600', '600i'], 'Work Sans': ['400', '600', '700'] }; // display; captions, labels

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region build: lay the booklet out, show it, offer the PDF with clickable list entries
const doc = await buildDocumentWithFonts({ markdown, resources }, config,
  { ...kitFonts(FONTS), text: [markdown, captions, tableText].join('\n') });
showPages(doc, { title: t({ en: 'The Salt Marsh · lists of figures and tables',
  es: 'La marisma · índices de figuras y de tablas' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);
// #endregion

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
