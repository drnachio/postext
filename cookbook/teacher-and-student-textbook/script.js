// ═══ Postext Cookbook · Nº 235 · Student's book and teacher's edition ═══════════
// https://postext.dev/en/cookbook/teacher-and-student-textbook
// Code: MIT · Text: original (CC BY 4.0) · Picture: generated with diffusion models
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.139.6
import {
  buildDocumentWithFonts, renderPageToCanvas, registerResourceImage, defaultResourceTypes,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'teacher-and-student-textbook';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1b2430', // text: a slate near-black
  unit: '#1f6f8b', // the unit's colour: opener band, headings, exercise numbers
  teacher: '#b3261e', // the teacher's edition: its notes, the answers
  tint: '#e8f1f4', // the student's "think first" box and opener kicker
  blush: '#fbeceb', // the teacher's notes
  muted: '#5d6875', // running heads, colophon
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = Object.entries({ ...palette, 'main-color': palette.unit })
  .map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } }));
// #endregion
const [SERIF, SANS] = ['Source Serif 4', 'Source Sans 3'];

// #region answer: two versions of one lesson, declared once
// The text varies on one axis, audience. The Markdown marks what only one of them
// prints (:::when{teacher}, :::otherwise, a heading with when=…), and :var{edition}
// prints the variable whose value follows the axis. With an audience axis and no
// exercises.edition, audience=teacher is the teacher's edition and prints answers.
const conditions = {
  axes: {
    audience: {
      values: ['student', 'teacher'],
      labels: t({ en: { student: "Student's book", teacher: "Teacher's edition" },
        es: { student: 'Libro del alumno', teacher: 'Edición del profesor' } }),
      color: palette.teacher,
    },
  },
  variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } },
};
const variables = {
  course: t({ en: 'Science 6', es: 'Ciencias 6' }),
  edition: { $by: 'audience',
    student: t({ en: "Student's book", es: 'Libro del alumno' }),
    teacher: t({ en: "Teacher's edition", es: 'Edición del profesor' }) },
};
// #endregion

// #region opener: unit colour band, title, and the edition pill driven by {var.edition}
const at = (to, edge, x = 0, y = 0, size) => ({ anchor: { to, edge },
  offset: { x: mm(x), y: mm(y) }, ...(size && { size }) });
const makeOpener = (titlePt = 27, titleW = 128) => ({
  enabled: true, minHeight: mm(35), slot: { elements: [
    { kind: 'box', id: 'band', style: { backgroundColor: col('unit'), borderRadius: mm(3) },
      placement: at('container', 'top-left', 0, 0, { width: 'fill', height: mm(31) }) },
    { kind: 'text', id: 'kicker', content: '{attr.unit}', fontFamily: SANS, fontSize: pt(8),
      fontWeight: 700, letterSpacing: pt(1.5), textTransform: 'uppercase', color: col('tint'),
      align: 'left', placement: at('container', 'top-left', 6, 5) },
    { kind: 'text', id: 'edition', content: '{var.edition}', fontFamily: SANS, fontSize: pt(7.5),
      fontWeight: 700, letterSpacing: pt(1.1), textTransform: 'uppercase', color: col('unit'),
      align: 'right', box: { backgroundColor: col('paper'), borderRadius: mm(2),
        padding: { top: mm(1), right: mm(2.8), bottom: mm(1), left: mm(2.8) } },
      placement: at('container', 'top-right', -6, 4) },
    { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
      fontSize: pt(titlePt), lineHeight: 1.05, fontWeight: 700, color: col('paper'),
      align: 'left', placement: at('container', 'top-left', 6, 13,
        { width: mm(titleW), height: 'auto' }) },
  ] },
});
const opener = makeOpener();
// #endregion

// #region running-heads: the course on the verso, the edition on the recto, folios outside
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body', fontFamily: SANS, fontSize: pt(7.5),
  fontWeight: 600, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
  placement: at('page', edge, x, 11.5), ...extra,
});
const folio = { fontWeight: 700, color: col('ink') };
const header = { elements: [
  head('verso-folio', '{pageNumber}', 'even', 'top-left', 36, folio),
  head('verso-title', '{var.course}', 'even', 'top-left', 44),
  head('recto-title', '{var.edition}', 'odd', 'top-right', -44),
  head('recto-folio', '{pageNumber}', 'odd', 'top-right', -36, folio),
] };
const footer = { elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
  ...folio, pages: 'opener', placement: at('container', 'top', 0, 8),
})] };
// #endregion

// #region boxes: the student's "think first" and the teacher's notes
const box = (id, title, ground, stripe) => ({
  id, title, background: col(ground), borderRadius: mm(2), keepTogether: true, snapToGrid: false,
  stripe: { enabled: true, side: 'left', width: pt(3), color: col(stripe) },
  padding: { top: mm(2.4), right: mm(4.2), bottom: mm(2.6), left: mm(4.2) },
  titleStyle: { fontFamily: SANS, fontSize: pt(8), fontWeight: 700, color: col(stripe),
    textTransform: 'uppercase', letterSpacing: pt(1.1) },
  body: { fontFamily: SANS, fontSize: pt(9.3), lineHeight: pt(12.8), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), firstLineIndent: pt(0) },
  marginTop: mm(3), marginBottom: mm(2.5),
});
// #endregion

// Screen edition (htmlViewer.overrides): symmetric margins, fitted opener, no print heads/folios.
const screen = {
  page: { margins: { left: mm(16), right: mm(16), mirror: false } },
  header: { elements: [] }, footer: { elements: [] },
  headings: { levels: [{ level: 1, breakBefore: { enabled: false },
    advancedDesign: makeOpener(22, 108) }] },
};

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  resourceTypes: defaultResourceTypes(LANG),
  colorPalette, header, footer, conditions, variables,
  htmlViewer: { overrides: screen },
  page: { sizePreset: 'custom', width: mm(210), height: mm(275), dpi: 150,
    margins: { top: mm(19), bottom: mm(19), left: mm(26), right: mm(36), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10.5), lineHeight: pt(14.5), color: col('ink'),
    boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'left', firstLineIndent: pt(0), paragraphSpacing: true,
    hyphenation: { enabled: false }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: { fontFamily: SANS, color: col('ink'), fontWeight: 700,
    snapToGrid: false, balancing: { enabled: false }, levels: [
      { level: 1, fontFamily: SERIF, fontSize: pt(27), breakBefore: { parity: 'any' },
        marginTop: pt(0), marginBottom: pt(0), advancedDesign: opener },
      { level: 2, fontSize: pt(12.5), lineHeight: pt(15), color: col('unit'),
        marginTop: pt(10), marginBottom: pt(2.5) },
    ] },
  exercises: {}, // no edition here: the audience axis decides it
  exerciseStyles: [{ id: 'exercise',
    number: { shape: 'disc', background: col('unit'), color: col('paper'),
      fontFamily: SANS, fontWeight: 700 },
    instruction: { bold: true, color: col('ink') }, trueFalse: { look: 'boxes' },
    answers: { color: col('teacher') }, marginTop: mm(3.5), marginBottom: mm(4.5),
    itemSpacing: em(0.5) }],
  calloutStyles: [
    box('think', t({ en: 'Think first', es: 'Piensa primero' }), 'tint', 'unit'),
    box('notes', t({ en: 'Teaching notes', es: 'Notas para el profesor' }), 'blush', 'teacher'),
  ],
  captionStyle: { fontFamily: SANS, fontSize: pt(8.5), lineHeight: pt(11.5), color: col('ink'),
    labelBold: true, labelColor: col('unit'), gap: mm(1.8), note: { color: col('muted') } },
  orderedLists: { numberFormat: 'arabic', color: col('unit'), fontWeight: 700,
    marginTop: pt(2), marginBottom: pt(4) },
  paragraphStyles: [{ id: 'colophon', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(10),
    color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(16) }],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook
const resources = [{
  id: 'bowl', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'bowl-1080.jpg', format: 'jpeg', width: 1080, height: 616 },
  placement: { position: 'here', width: 0.51, align: 'center' },
  caption: t({
    en: 'A 20-gram wooden spoon floats near the surface while a 1-gram brass coin sinks.',
    es: 'Una cuchara de madera de 20 gramos flota mientras una moneda de 1 gramo se hunde.',
  }),
  altText: t({
    en: 'Glass bowl of water with a wooden spoon floating at the top and a brass coin below.',
    es: 'Cuenco de cristal con agua, una cuchara de madera flotando y una moneda en el fondo.',
  }),
}];

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '700'], 'Source Sans 3': ['400', '600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region editions: the same Markdown, built once per variant
await loadImage('bowl-1080.jpg', asset('bowl-1080.jpg'));
const edition = (variant) => ({ ...config, conditions: { ...conditions, active: variant } });
const student = await buildDocumentWithFonts({ markdown, resources }, edition('student'),
  kitFonts(FONTS));
const teacher = await buildDocumentWithFonts({ markdown, resources }, edition('teacher'),
  kitFonts(FONTS));
// #endregion
const title = t({ en: 'Floating and sinking', es: 'Flotar y hundirse' });
showPages([student, teacher], { title });
const pdfOpts = { fontProvider: fontsourceProvider, resourceBytes: imageBytes };
offerPdf(() => renderToPdf(teacher, pdfOpts), `${RECIPE}-teacher.pdf`);

// @kit core fonts viewer pdf images · the Cookbook inlines cookbook/_kit/*.js here
