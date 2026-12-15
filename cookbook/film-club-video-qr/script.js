// ═══ Postext Cookbook · Nº 131 · Film club programme with video QR codes ═════════
// https://postext.dev/en/cookbook/film-club-video-qr
// Code: MIT · Text & posters: original (CC BY 4.0) · Films: Blender Foundation (CC BY)
// Fonts: Literata, Big Shoulders Display, Barlow Semi Condensed (OFL) · Needs postext ≥ 1.137.11
import {
  buildDocumentWithFonts, renderPageToCanvas, registerResourceImage,
  defaultResourceTypes, parseVideoUrl, videoWatchUrl,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'film-club-video-qr';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: a screen-black ink, one red, and a colour for each film
const palette = {
  ink: '#1d1b20', paper: '#f6f1e7', accent: '#b8321c', gold: '#e9b44c', muted: '#6b6157',
  orange: '#1f3d44', peach: '#3f6b35', mango: '#2c3746', spring: '#3d5a78', // four film chips
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [TEXT, DISPLAY, LABEL] = ['Literata', 'Big Shoulders Display', 'Barlow Semi Condensed'];
const [TRIM, POSTER] = [{ w: 165, h: 235 }, { w: 1600, h: 900 }]; // mm trim; 16:9 px (325 dpi)
const [TOP, INNER, OUTER, LEAD] = [22, 18, 22, 14]; // margins in mm (125 mm measure); leading, pt

// #region answer: a video resource per film, printed as its poster with a play mark and a QR code
const videoStyle = {
  // The mark sits top left and the code bottom right, so they never meet on a 70 mm poster.
  playMark: { shape: 'rounded', position: 'top-left', size: mm(8), inset: mm(4),
    color: col('paper'), background: col('accent'), backgroundOpacity: 1 },
  // https://youtu.be/<id> is 28 chars: 29 modules at level Q, quiet zone 2 -> 0.61 mm modules.
  qr: { position: 'bottom-right', size: mm(20), inset: mm(3), errorCorrection: 'Q',
    quietZone: 2, color: col('ink'), background: col('paper'), radius: mm(1.2) },
  linkPoster: true, // PDF and HTML link each poster straight to YouTube
  html: 'poster', // show the linked poster with overlays in standalone HTML too
};
const film = (f) => ({
  id: f.id, typeId: 'video', kind: 'video', createdAt: 0, updatedAt: 0,
  caption: `${f.title}. ${t(f.about)}.`, altText: t(f.alt),
  note: `${f.licence} · ${f.address}`, placement: { position: 'here' },
  video: {
    source: 'youtube', url: videoWatchUrl(parseVideoUrl(f.address)), // https://youtu.be/<id>
    poster: { fileId: `${f.id}.jpg`, format: 'jpeg', width: POSTER.w, height: POSTER.h },
  },
});
// "Film 1" instead of "Video 1.1": one count for the season, not per chapter.
const [FILM, FILMS_NAME] = [t({ en: 'Film', es: 'Película' }), t({ en: 'Films', es: 'Películas' })];
const filmType = (type) => ({ ...type, name: FILM, namePlural: FILMS_NAME, shortLabel: FILM,
  captionPrefix: FILM, numberingTemplate: '{n}', resetOn: 'never' });
// #endregion

// #region films: the four films, their YouTube addresses and their 16:9 poster illustrations
const FILMS = [
  { id: 'elephants-dream', poster: asset('elephants-dream.jpg'), address: 'youtu.be/TLkA0RELQ1g',
    title: 'Elephants Dream', licence: 'CC BY 2.5', colour: 'orange',
    about: { en: 'Project Orange, Blender Foundation', es: 'Proyecto Orange, Blender Foundation' },
    alt: { en: 'Illustrated poster for Elephants Dream: two figures on a high iron catwalk inside '
        + 'a teal clockwork chamber of copper gears and mechanical birds.',
      es: 'Cartel de Elephants Dream: dos figuras en una pasarela de hierro dentro de una cámara '
        + 'azul verdosa de engranajes de cobre y pájaros mecánicos.' } },
  { id: 'big-buck-bunny', poster: asset('big-buck-bunny.jpg'), address: 'youtu.be/aqz-KE-bpKQ',
    title: 'Big Buck Bunny', licence: 'CC BY 3.0', colour: 'peach',
    about: { en: 'Project Peach, Blender Institute', es: 'Proyecto Peach, Blender Institute' },
    alt: { en: 'Illustrated poster for Big Buck Bunny: a white rabbit in a sunlit woodland meadow '
        + 'watching butterflies under a warm apricot sun.',
      es: 'Cartel de Big Buck Bunny: un conejo blanco en un claro soleado del bosque observando '
        + 'mariposas bajo un sol color albaricoque.' } },
  { id: 'tears-of-steel', poster: asset('tears-of-steel.jpg'), address: 'youtu.be/R6MlUcmOul8',
    title: 'Tears of Steel', licence: 'CC BY 3.0', colour: 'mango',
    about: { en: 'Project Mango, Blender Institute', es: 'Proyecto Mango, Blender Institute' },
    alt: { en: 'Illustrated poster for Tears of Steel: a rain-slicked Amsterdam canal bridge at '
        + 'dusk facing the Oude Kerk spire, futuristic domes and a sky ring.',
      es: 'Cartel de Tears of Steel: un puente mojado en Ámsterdam al anochecer frente a la aguja '
        + 'de la Oude Kerk, cúpulas futuristas y un anillo luminoso.' } },
  { id: 'spring', poster: asset('spring.jpg'), address: 'youtu.be/WhWc3b3KhnY',
    title: 'Spring', licence: 'CC BY 4.0', colour: 'spring',
    about: { en: 'Blender Studio', es: 'Blender Studio' },
    alt: { en: 'Illustrated poster for Spring: a shepherd girl with a red lantern and her dog '
        + 'descending into a misty valley where colossal spirits rise in moonlight.',
      es: 'Cartel de Spring: una pastora con farol rojo y su perro bajando a un valle nevado entre '
        + 'abetos donde colosales espíritus emergen bajo la luna.' } },
];
// #endregion

// #region furniture: the cover band, the film openers, the folios and screen overrides
const text = (id, content, fontFamily, size, color, placement, more = {}) => ({ kind: 'text',
  id, content, fontFamily, fontSize: pt(size), color: col(color), align: 'left',
  overflow: 'wrap', placement, ...more });
const at = (to, edge, x, y, width) => ({ anchor: { to, edge }, offset: { x: mm(x), y: mm(y) },
  ...(width && { size: { width: mm(width), height: 'auto' } }) });
const caps = (s) => ({ fontWeight: 600, textTransform: 'uppercase', letterSpacing: pt(s * 0.2) });
const MEASURE = TRIM.w - INNER - OUTER;
const makeCover = ({ to, x, w, tw = w, bandH, minH, titlePt, standPt, y }) => {
  const chip = (w - 9) / 4;
  return { id: 'cover', numbered: false, footer: { elements: [] }, marginBottom: pt(LEAD),
    advancedDesign: { enabled: true, minHeight: mm(minH), slot: { elements: [
      { kind: 'box', id: 'band', style: { backgroundColor: col('ink') },
        placement: { ...at(to, 'top-left', 0, 0), size: { width: 'fill', height: mm(bandH) } } },
      text('kicker', '{attr.kicker}', LABEL, 9, 'gold', at(to, 'top-left', x, y[0]), caps(9)),
      text('title', '{titleText}', DISPLAY, titlePt, 'paper', at(to, 'top-left', x - 1, y[1], tw),
        { fontWeight: 800, textTransform: 'uppercase', lineHeight: 0.86 }),
      text('standfirst', '{attr.standfirst}', TEXT, standPt, 'paper',
        at(to, 'top-left', x, y[2], w - 10), { italic: true, lineHeight: 1.3 }),
      ...FILMS.flatMap((f, i) => [
        { kind: 'box', id: `chip-${i}`, style: { backgroundColor: col(f.colour) },
          placement: { ...at(to, 'top-left', x + i * (chip + 3), y[3]),
            size: { width: mm(chip), height: mm(9) } } },
        text(`chip-label-${i}`, t({ en: `${6 + 7 * i} Nov`, es: `${6 + 7 * i} nov` }), LABEL, 8,
          'paper', at(to, 'top-left', x + i * (chip + 3) + 2.5, y[3] + 2.6), caps(8)),
      ]),
      text('dates', '{attr.dates}', LABEL, 8.5, 'gold', at(to, 'top-left', x, y[4]), caps(9)),
    ] } } };
};
const coverStyle = makeCover({ to: 'page', x: INNER, w: MEASURE, bandH: 126, minH: 126 - TOP,
  titlePt: 86, standPt: 12.5, y: [13, 29, 85, 103, 116] });
const opener = { enabled: true, minHeight: mm(22), slot: { elements: [
  text('kicker', '{attr.kicker}', LABEL, 8.5, 'accent', at('container', 'top-left', 0, 0),
    caps(8.5)),
  text('title', '{titleText}', DISPLAY, 34, 'ink', at('#kicker', 'below', 0, 1.5, MEASURE),
    { fontWeight: 800, textTransform: 'uppercase', lineHeight: 1 }),
  text('credits', '{attr.credits}', LABEL, 9.5, 'muted', at('#title', 'below', 0, 1.5, MEASURE),
    { fontWeight: 500 }),
] } };
const foot = (id, content, parity, edge, x, more = {}) => text(id, content, LABEL, 7.5, 'muted',
  at('page', edge, x, TRIM.h - 13), { ...caps(7.5), parity, pages: 'all',
    align: edge === 'top-right' ? 'right' : 'left', ...more });
const footer = { elements: [
  foot('verso-folio', '{pageNumber}', 'even', 'top-left', OUTER, { color: col('ink') }),
  foot('verso-title', '{title}', 'even', 'top-left', OUTER + 7),
  foot('recto-title', '{title}', 'odd', 'top-right', -(OUTER + 7)),
  foot('recto-folio', '{pageNumber}', 'odd', 'top-right', -OUTER, { color: col('ink') }),
] };
// Screen edition (htmlViewer.overrides): continuous flow, container-fitted cover, no folios.
const screen = { page: { margins: { top: mm(14), bottom: mm(14) } },
  header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, fontSize: pt(34), breakBefore: { enabled: false },
    marginTop: pt(LEAD * 2.5), marginBottom: pt(0), advancedDesign: opener }] },
  headingStyles: [makeCover({ to: 'container', x: 8, w: 121, tw: 86, bandH: 108, minH: 108,
    titlePt: 68, standPt: 11.5, y: [9, 22, 68, 85, 98] })] };
// #endregion

const config = {
  locale: t({ en: 'en-us', es: 'es' }), colorPalette, videoStyle,
  resourceTypes: defaultResourceTypes(LANG).map((ty) => (ty.id === 'video' ? filmType(ty) : ty)),
  page: { sizePreset: 'custom', width: mm(TRIM.w), height: mm(TRIM.h), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(TOP), bottom: mm(24), left: mm(INNER), right: mm(OUTER), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: TEXT, fontSize: pt(9.8), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4.5), indentAfterHeading: false,
    hyphenation: { enabled: true, exceptions: ['Amsterdam', 'Ámsterdam', 'Blender', 'YouTube'] },
    optimalLineBreaking: true, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: DISPLAY, fontWeight: 700, color: col('ink'), levels: [
    { level: 1, fontSize: pt(34), breakBefore: { enabled: true, parity: 'any' },
      marginBottom: pt(0), advancedDesign: opener },
    { level: 2, fontSize: pt(13), lineHeight: pt(LEAD), textTransform: 'uppercase',
      letterSpacing: pt(0.6), marginTop: pt(LEAD), marginBottom: pt(0) },
  ] },
  headingStyles: [coverStyle],
  captionStyle: { fontFamily: LABEL, fontSize: pt(8.5), color: col('ink'), gap: pt(5),
    labelBold: true, labelColor: col('accent'), note: { fontSize: pt(7.5), color: col('muted') } },
  paragraphStyles: [
    { id: 'credits', fontFamily: LABEL, fontWeight: 500, fontSize: pt(9), lineHeight: pt(12),
      color: col('ink'), boldColor: col('ink'), textAlign: 'left', hyphenation: false,
      firstLineIndent: pt(0), spaceBetween: pt(3) },
    { id: 'colophon', fontFamily: LABEL, fontSize: pt(7.5), lineHeight: pt(10), color: col('muted'),
      textAlign: 'left', hyphenation: false, firstLineIndent: pt(0), marginTop: pt(LEAD) },
  ],
  header: { elements: [] }, footer, htmlViewer: { overrides: screen },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// #region art: load the four 16:9 cinema posters in parallel before the build
// Each poster is a 1600 × 900 JPEG in assets/ (325 dpi across the 125 mm measure).
const loadPosters = () => Promise.all(FILMS.map((f) => loadImage(`${f.id}.jpg`, f.poster)));
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Literata: ['400', '400i', '700'], 'Big Shoulders Display': ['700', '800'],
  'Barlow Semi Condensed': ['400', '500', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
await loadPosters();
const doc = await buildDocumentWithFonts({ markdown, resources: FILMS.map(film) }, config,
  kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Film club programme', es: 'Programa de cineclub' }) });
offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, resourceBytes: imageBytes }),
  `${RECIPE}.pdf`);

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
