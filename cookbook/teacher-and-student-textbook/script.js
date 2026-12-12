// ═══ Postext Cookbook · Nº 235 · Student's book and teacher's edition ═══════════
// https://postext.dev/en/cookbook/teacher-and-student-textbook
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Source Serif 4, Source Sans 3 (SIL OFL 1.1) · Needs postext ≥ 1.122.0
import {
  buildDocumentWithFonts, renderPageToCanvas, defaultResourceTypes,
} from 'https://esm.sh/postext';
import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'teacher-and-student-textbook';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// Everything that makes these pages look the way they do. Start reading here.
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1b2430', // text: a slate near-black
  unit: '#1f6f8b', // the unit's colour: kicker, rules, exercise numbers
  teacher: '#b3261e', // the teacher's edition: its notes, its tag, the answers
  tint: '#e8f1f4', // the student's "think first" box
  blush: '#fbeceb', // the teacher's notes
  muted: '#5d6875', // running heads, colophon
  paper: '#ffffff',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'unit (defaults)', value: { hex: palette.unit, model: 'hex' } },
];
// #endregion
const SERIF = 'Source Serif 4';
const SANS = 'Source Sans 3';

// #region answer: two versions of one lesson, declared once
// The text varies on one axis, audience. The Markdown marks what only one of them
// prints (:::when{teacher}, :::otherwise, a heading with when=…), and :var{edition}
// prints the variable whose value follows the axis. A teacher's version also writes
// the answers into the exercises: with an audience axis and no exercises.edition,
// audience=teacher is the teacher's edition.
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

// #region opener: kicker, title, and the edition's tag on the teacher's book
const opener = {
  enabled: true,
  minHeight: mm(44),
  slot: {
    elements: [
      { kind: 'text', id: 'kicker', content: '{attr.unit}', fontFamily: SANS,
        fontSize: pt(8.5), fontWeight: 700, letterSpacing: pt(1.5), textTransform: 'uppercase',
        color: col('unit'), align: 'left',
        placement: { anchor: { to: 'container', edge: 'top-left' },
          offset: { x: mm(0), y: mm(8) } } },
      { kind: 'text', id: 'title', content: '{titleText}', fontFamily: SERIF,
        fontSize: pt(27), lineHeight: 1.05, fontWeight: 700, color: col('ink'), align: 'left',
        placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { x: mm(0), y: mm(3) },
          size: { width: mm(110), height: 'auto' } } },
      { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(2), color: col('unit'),
        placement: { anchor: { to: '#title', edge: 'below' }, offset: { x: mm(0), y: mm(5) },
          size: { width: mm(16) } } },
      { kind: 'text', id: 'edition', content: '{var.edition}', fontFamily: SANS,
        fontSize: pt(7.5), fontWeight: 700, letterSpacing: pt(1.2), textTransform: 'uppercase',
        color: col('muted'), align: 'right',
        placement: { anchor: { to: 'container', edge: 'top-right' },
          offset: { x: mm(0), y: mm(8) } } },
    ],
  },
};
// #endregion

// #region running-heads: the course on the verso, the edition on the recto, folios outside
const head = (id, content, parity, edge, x, extra = {}) => ({
  kind: 'text', id, content, parity, pages: 'body',
  fontFamily: SANS, fontSize: pt(7.5), fontWeight: 600, letterSpacing: pt(1.2),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(12) } },
  ...extra,
});
const folio = { fontWeight: 700, color: col('ink') };
const header = {
  elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', 16, folio),
    head('verso-title', '{var.course}', 'even', 'top-left', 24),
    head('recto-title', '{var.edition}', 'odd', 'top-right', -24),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -16, folio),
  ],
};
// The opener carries a drop folio instead, centred under the text block.
const footer = {
  elements: [head('drop-folio', '{pageNumber}', 'all', 'top', 0, {
    ...folio, pages: 'opener',
    placement: { anchor: { to: 'container', edge: 'top' }, offset: { x: mm(0), y: mm(9) } },
  })],
};
// #endregion

// #region boxes: the student's "think first" and the teacher's notes
const box = (id, title, ground, stripe) => ({
  id, title, background: col(ground), borderRadius: mm(2),
  stripe: { enabled: true, side: 'left', width: pt(3), color: col(stripe) },
  padding: { top: mm(3), right: mm(4.5), bottom: mm(3.5), left: mm(4.5) },
  titleStyle: { fontFamily: SANS, fontSize: pt(8.5), fontWeight: 700, color: col(stripe),
    textTransform: 'uppercase', letterSpacing: pt(1) },
  body: { fontFamily: SANS, fontSize: pt(9.5), lineHeight: pt(13), color: col('ink'),
    firstLineIndent: pt(0) },
  marginTop: mm(4), marginBottom: mm(3), keepTogether: true,
});
// #endregion

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  resourceTypes: defaultResourceTypes(LANG),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(170), height: mm(240), dpi: 150,
    margins: { top: mm(21), bottom: mm(22), left: mm(18), right: mm(16), mirror: true },
  },
  layout: { layoutType: 'single' },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10.5), lineHeight: pt(15), color: col('ink'),
    textAlign: 'left', firstLineIndent: pt(0), paragraphSpacing: true,
    hyphenation: { enabled: false }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true,
  },
  headings: {
    fontFamily: SANS, color: col('ink'), fontWeight: 700,
    levels: [
      { level: 1, fontFamily: SERIF, fontSize: pt(27), breakBefore: { parity: 'any' },
        advancedDesign: opener },
      { level: 2, fontSize: pt(12.5), lineHeight: pt(15), color: col('unit'),
        marginTop: pt(15), marginBottom: pt(0) },
    ],
  },
  exercises: {}, // no edition here: the audience axis decides it
  exerciseStyles: [{ id: 'exercise',
    number: { shape: 'disc', background: col('unit'), color: col('paper'), fontFamily: SANS,
      fontWeight: 700 },
    instruction: { bold: true, color: col('ink') },
    answers: { color: col('teacher') },
    marginTop: mm(5), marginBottom: mm(2) }],
  calloutStyles: [
    box('think', t({ en: 'Think first', es: 'Piensa primero' }), 'tint', 'unit'),
    box('notes', t({ en: 'Teaching notes', es: 'Notas para el profesor' }), 'blush', 'teacher'),
  ],
  orderedLists: { numberFormat: 'arabic', color: col('unit'), fontWeight: 700,
    marginTop: pt(0), marginBottom: pt(0) },
  paragraphStyles: [
    { id: 'colophon', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(10),
      color: col('muted'), textAlign: 'left', firstLineIndent: pt(0), marginTop: pt(15) },
  ],
  conditions,
  variables,
  header,
  footer,
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Source Serif 4': ['400', '400i', '700'],
  'Source Sans 3': ['400', '600', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region editions: the same Markdown, built once per variant
const edition = (variant) => ({ ...config, conditions: { ...conditions, active: variant } });
const student = await buildDocumentWithFonts({ markdown }, edition('student'), kitFonts(FONTS));
const teacher = await buildDocumentWithFonts({ markdown }, edition('teacher'), kitFonts(FONTS));
// #endregion
const title = t({ en: 'Floating and sinking', es: 'Flotar y hundirse' });
showPages([student, teacher], { title });
offerPdf(() => renderToPdf(teacher, { fontProvider: fontsourceProvider }), `${RECIPE}-teacher.pdf`);

// @kit core fonts viewer pdf · the Cookbook inlines cookbook/_kit/*.js here
