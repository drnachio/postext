// ═══ Postext Cookbook · Nº 243 · A bilingual article for SciELO ══════════════════════
// https://postext.dev/en/cookbook/scielo-article-bilingual
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Alegreya, Alegreya Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.9
// A seed-germination study with its title and abstract in Portuguese beside its own
// language: printed on the opener, written as trans-title-group and trans-abstract, and
// checked as JATS for SciELO, whose rules ask for every affiliation in three forms.
import {
  buildDocumentWithFonts, renderPageToCanvas, registerCitationEngine, defaultResourceTypes,
  parseTSV,
} from 'https://esm.sh/postext';
import { createCiteprocEngine, STYLES, LOCALES } from 'https://esm.sh/postext-citeproc';
import { jatsDocument, jatsChecks } from 'https://esm.sh/postext/jats';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'scielo-article-bilingual';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = { ink: '#1d2420', green: '#24594a', ochre: '#9a6418', muted: '#5f6862',
  sand: '#f3efe4' };
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.green })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
const [SERIF, SANS] = ['Alegreya', 'Alegreya Sans'];
const [TRIM_W, TRIM_H, TOP, BOTTOM, M, GUTTER] = [210, 280, 20, 22, 18, 6];
const LEAD = 13; // pt: 9.6 pt Alegreya in two columns of 84 mm

// #region title: the opener, the translated title under the article's own
const text = (id, content, family, size, extra) => ({ kind: 'text', id, content,
  fontFamily: family, fontSize: pt(size), color: col('ink'), align: 'left', overflow: 'wrap',
  ...extra });
const below = (to, y, width = 'fill') => ({ anchor: { to, edge: 'below' },
  offset: { x: mm(0), y: mm(y) }, size: { width, height: 'auto' } });
const small = (id, content, to, y, extra) => text(id, content, SANS, 7.6, { color: col('muted'),
  lineHeight: 1.35, placement: below(to, y), ...extra });
const LABEL = t({ en: ['Received', 'Accepted', 'Published', 'Abstract'],
  es: ['Recibido', 'Aceptado', 'Publicado', 'Resumen'] }); // the design's own words
const titleBlock = { enabled: true, minHeight: mm(60), slot: { elements: [
  { kind: 'box', id: 'rule', style: { backgroundColor: col('green') },
    placement: { anchor: { to: 'container', edge: 'top-left' },
      size: { width: 'fill', height: pt(2.4) } } },
  text('journal', '{journal}', SANS, 8.4, { fontWeight: 700, color: col('green'),
    letterSpacing: pt(0.6), overflow: 'clip', placement: below('#rule', 2.2, mm(100)) }),
  small('citation', '{citation} · {doiUrl}', '#rule', 2.6, { align: 'right', overflow: 'clip' }),
  text('title', '{titleText}', SERIF, 25, { fontWeight: 700, lineHeight: 1.08,
    placement: below('#journal', 6) }),
  // The Portuguese title, from article.translations.pt in the front matter
  text('trans', '{translatedTitle.pt}', SERIF, 12.5, { italic: true, lineHeight: 1.2,
    color: col('green'), placement: below('#title', 2.2) }),
  text('authors', '{authors}', SANS, 10, { fontWeight: 500, placement: below('#trans', 5) }),
  small('affiliations', '{affiliations}', '#authors', 1.4),
  small('correspondence', '* {correspondence}', '#affiliations', 0.5),
  ...['received', 'accepted', 'published'].map((date, i) => small(`d-${date}`,
    `${LABEL[i]} {${date}}`, '', 0, { placement: { anchor: i ? { to: `#d-${i > 1 ? 'accepted'
      : 'received'}`, edge: 'right-of' } : { to: '#correspondence', edge: 'below' },
    offset: { x: mm(i ? 5 : 0), y: mm(i ? 0 : 2.4) }, size: { width: 'auto', height: 'auto' } } })),
] } };
// #endregion

// #region abstracts: one box per language, each across the page, labelled by the design
const box = (id, title, accent) => ({ id, title, span: 'page', background: col('sand'),
  stripe: { enabled: true, side: 'left', width: pt(2), color: col(accent) },
  padding: { top: mm(3), right: mm(4), bottom: mm(3.4), left: mm(5) },
  titleStyle: { fontFamily: SANS, fontSize: pt(7.6), fontWeight: 700, color: col(accent),
    textTransform: 'uppercase', letterSpacing: pt(1.2), gap: mm(1.4) },
  marginTop: pt(0), marginBottom: pt(LEAD * 0.6),
  // The text inside: sans-serif, flush left; its first line starts flush, as after a heading
  body: { fontFamily: SANS, fontSize: pt(8.8), lineHeight: pt(12.4), textAlign: 'left' } });
const calloutStyles = [box('abstract', LABEL[3], 'green'), box('resumo', 'Resumo', 'ochre')];
// #endregion

const head = (id, content, edge, x, extra) => text(id, content, SANS, 7.2, { color: col('muted'),
  overflow: 'clip', align: edge.endsWith('right') ? 'right' : 'left', placement: { anchor:
    { to: 'page', edge }, offset: { x: mm(x), y: mm(edge.startsWith('top') ? 11 : -12) },
  size: { width: mm(TRIM_W - 2 * M - 10), height: 'auto' } }, ...extra });
const folio = { fontWeight: 700, color: col('green') };
const header = { elements: [
  head('v-folio', '{pageNumber}', 'top-left', M, { ...folio, parity: 'even' }),
  head('v-head', '{citation}', 'top-left', M + 9, { parity: 'even' }),
  head('r-head', '{journal}', 'top-right', -M - 9, { parity: 'odd' }),
  head('r-folio', '{pageNumber}', 'top-right', -M, { ...folio, parity: 'odd' }),
].map((e) => ({ ...e, pages: 'body' })) };
const footer = { elements: [
  head('licence', '{license}', 'bottom-left', M, { pages: 'opener' }),
  head('drop-folio', '{pageNumber}', 'bottom-right', -M, { ...folio, pages: 'opener' }),
] };

registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette, header, footer, calloutStyles,
  citations: { style: 'apa', hyphenateNames: false,
    bibliography: { title: '', fontSize: em(0.86), lineHeight: pt(11) } },
  resourceTypes: defaultResourceTypes(LANG).map((type) => ({ ...type, shortLabel: type.name })),
  headingStyles: [{ id: 'article', numbered: false, span: 'page', advancedDesign: titleBlock }],
  // The folios start at the article's fpage, 215 (a recto), from the front matter
  page: { sizePreset: 'custom', width: mm(TRIM_W), height: mm(TRIM_H), dpi: 150,
    margins: { top: mm(TOP), bottom: mm(BOTTOM), left: mm(M), right: mm(M), mirror: true } },
  layout: { layoutType: 'double', gutterWidth: mm(GUTTER) },
  bodyText: { fontFamily: SERIF, fontSize: pt(9.6), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    figureStyle: 'lining', textAlign: 'justify', firstLineIndent: mm(4),
    indentAfterHeading: false, hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: SANS, color: col('green'), fontWeight: 700, levels: [
    { level: 1, breakBefore: { enabled: true, parity: 'any' } },
    { level: 2, fontSize: pt(9.6), lineHeight: pt(LEAD), letterSpacing: pt(0.8),
      textTransform: 'uppercase', marginTop: pt(LEAD), marginBottom: pt(LEAD / 3) },
    { level: 3, fontSize: pt(9.6), fontWeight: 500, italic: true, color: col('ink'),
      lineHeight: pt(LEAD), marginTop: pt(LEAD / 2), marginBottom: pt(0) },
  ] },
  paragraphStyles: [{ id: 'back', fontFamily: SANS, fontSize: pt(7.6), lineHeight: pt(10.6),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), spaceBetween: pt(2.4),
    marginTop: pt(LEAD * 0.65) }],
  tableStyle: { rules: 'booktabs', borderColor: col('green'), headerBackgroundEnabled: false,
    headerColor: col('green'), headerFontFamily: SANS, headerFontSize: pt(7.4),
    bodyFontFamily: SANS, bodyFontSize: pt(7.8), cellPadding: mm(1),
    figureStyle: 'lining-tabular', splitInline: false },
  captionStyle: { fontFamily: SANS, fontSize: pt(7.8), labelColor: col('green'), gap: mm(2),
    position: 'above' },
  htmlViewer: { overrides: { header: { elements: [] }, footer: { elements: [] } } },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const germ = /* @content:germ */ ''; // TSV: Table 1, the germination by NaCl concentration

const resources = [{ id: 'tbl-germ', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
  placement: { position: 'here' },
  caption: t({ en: 'Final germination and mean germination time (MGT) of both ecotypes by NaCl '
    + 'concentration, means of four dishes of 50 seeds.', es: 'Germinación final y tiempo medio '
    + 'de germinación (TMG) de los dos ecotipos según la concentración de NaCl, medias de cuatro '
    + 'placas de 50 semillas.' }),
  altText: t({ en: 'Coastal germination falls from 97 % to 58 % between 0 and 400 mM, the '
    + 'altiplano one from 95 % to 21 %.', es: 'La germinación costera baja del 97 % al 58 % entre '
    + '0 y 400 mM, la del altiplano del 95 % al 21 %.' }),
  table: { model: { headerRowCount: 1, rows: parseTSV(germ).rows.map((row, r) =>
    row.map(({ content }, c) => ({ content, ...(r === 0 && { isHeader: true }),
      ...(c > 0 && { align: 'right' }) }))) } } }];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Alegreya: ['400', '400i', '700'], 'Alegreya Sans': ['400', '500', '500i', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown, resources }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'A bilingual article for SciELO',
  es: 'Un artículo bilingüe para SciELO' }) });

// #region answer: the translations in the front matter, the SciELO profile in the writer
// article.translations.pt holds the Portuguese title and keywords; the abstract written as
// :::abstract{lang=pt} is the Portuguese one. JATS keeps them in trans-title-group,
// trans-abstract and a kwd-group with xml:lang="pt". The `scielo` profile writes each
// affiliation as SciELO PS reads it: the line as printed (institution content-type
// "original"), the organisation ("orgname"), the department ("orgdiv1") and the country
// with its ISO code; jatsChecks(xml, 'scielo') reads those rules back from the XML.
const jats = { tagSet: 'publishing', version: '1.4', profile: 'scielo', references: 'both' };
const write = (settings) => jatsDocument({ chapters: [{ id: 'article', markdown }], config,
  resources, jats: settings });
const result = await write(jats);
const checks = jatsChecks(result.xml, 'scielo'); // [] when SciELO's rules all pass
// The same article written without the profile, checked by SciELO's rules all the same
const plain = jatsChecks((await write({ ...jats, profile: 'none' })).xml, 'scielo');
// #endregion

// #region translations: every element of the front that carries xml:lang
const front = (xml) => xml.slice(xml.indexOf('<front>'), xml.indexOf('</front>') + 8);
const frontXml = new DOMParser().parseFromString(front(result.xml), 'application/xml');
const translated = [...frontXml.querySelectorAll('*')].filter((e) => e.getAttribute('xml:lang'))
  .map((e) => `${e.getAttribute('xml:lang')} · <${e.localName}> · `
    + e.textContent.replace(/\s+/g, ' ').trim());
// #endregion

// #region panel: the checks, the translations and the front of the XML
const SAY = t({ en: { ok: 'No problems: SciELO\'s rules and the general ones all pass.',
  get: 'Download' }, es: { ok: 'Sin problemas: pasan las reglas de SciELO y las generales.',
  get: 'Descargar' } });
const $ = (id) => document.getElementById(id);
const item = (textContent, className = '') => Object.assign(document.createElement('li'),
  { textContent, className });
const list = (id, found) => $(id).replaceChildren(...(found.length
  ? found.map((w) => item(`${w.code} · ${w.message}${w.path ? ` (${w.path})` : ''}`, w.code))
  : [item(SAY.ok, 'ok')]));
list('checks', checks);
list('plain', plain);
$('translations').replaceChildren(...translated.map((line) => item(line, 'lang')));
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
$('xml').innerHTML = esc(front(result.xml)).replace(/(&lt;\/?)([\w:.-]+)/g, '$1<b>$2</b>')
  .replace(/xml:lang="pt"/g, '<mark>$&</mark>');
const kb = Math.max(1, Math.round(result.xml.length / 1024));
Object.assign($('download'), { textContent: `${SAY.get} ${RECIPE}.xml · ${kb} KB`,
  download: `${RECIPE}.xml`,
  href: URL.createObjectURL(new Blob([result.xml], { type: 'application/xml' })) });
// #endregion

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
