// ═══ Postext Cookbook · Nº 218 · Applying accepted edits ═════════════════════════════
// https://postext.dev/en/cookbook/applying-accepted-edits
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Spectral, Karla (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A magazine piece with four suggested edits and three editor's notes. Three edits are
// accepted and written into the Markdown with applyEdits; the notes and the declined edit are
// carried through as anchors, without a search, and a note an edit fell inside comes back
// flagged as touched. The draft and the new text are laid out side by side, each with its marks.
import { buildDocument, buildDocumentWithFonts } from 'https://esm.sh/postext';
import { textAnchor, applyEdits, mapOffset } from 'https://esm.sh/postext/annotate';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'applying-accepted-edits';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#1c2026', // text: deep glacier slate
  accent: '#275a84', // glacier blue: title, rule, subheads, folios
  muted: '#5f6978', // running heads and kicker
  rule: '#cfd6de', // subtle hairline beneath running heads
  paper: '#f7f8fa', // cool uncoated magazine paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const LEAD = 15.5; // pt of body leading — room between lines for proofreading labels

const opener = { enabled: true, minHeight: mm(13.5), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{title}', fontFamily: 'Karla', fontSize: pt(7),
    fontWeight: 500, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
    align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Spectral', fontSize: pt(20.5),
    lineHeight: 1.12, fontWeight: 600, color: col('accent'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(1.1) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.2), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(2.2) },
      size: { width: mm(15) } } },
] } };

const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Karla', fontSize: pt(7), fontWeight: 500, letterSpacing: pt(0.9),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(8.2) } }, ...extra });
const folio = { fontWeight: 700, color: col('accent') };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(130), height: mm(190), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(15.5), bottom: mm(13.5), left: mm(15), right: mm(13.5), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Spectral', fontSize: pt(8.9), lineHeight: pt(LEAD),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Karla', color: col('accent'), fontWeight: 700, levels: [
    { level: 1, fontFamily: 'Spectral', fontWeight: 600, fontSize: pt(20.5),
      marginBottom: pt(6), advancedDesign: opener },
    { level: 2, fontSize: pt(8.1), lineHeight: pt(LEAD), letterSpacing: pt(0.55),
      textTransform: 'uppercase', marginTop: pt(LEAD * 0.72), marginBottom: pt(0) },
  ] },
  header: { elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', 13.5, folio),
    head('verso-title', '{title}', 'even', 'top-left', 20.5),
    head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -20.5),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -13.5, folio),
    { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
      color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
        offset: { y: mm(11.8) }, size: { width: 'fill' } } },
  ] },
  footer: { elements: [] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, the draft

// #region records: the host's suggestions and notes, each kept as an anchor on the draft
// A suggestion: [words that place it, the words it changes ('' inserts after them), the new
// text ('' deletes), accepted?]. A note: [the words it is on, what the editor wrote].
const [EDITS, NOTES] = t({
  en: [[
    ['always on the move', 'on the move', 'moving', true],
    ['slides on it', '', ' (basal sliding)', true],
    ['the speed doubles', 'doubles', 'can double', true],
    ['like a very stiff', 'very ', '', false],
  ], [
    ['a stake hammered into the surface', 'A photograph of a survey stake?'],
    ['the speed doubles for a few days', 'Which glaciers? Give a source.'],
    ['between 30 and 200 metres a year', 'Name one glacier as an example.'],
  ]],
  es: [[
    ['siempre en movimiento', 'en movimiento', 'moviéndose', true],
    ['resbala sobre ella', '', ' (deslizamiento basal)', true],
    ['la velocidad se duplica', 'se duplica', 'puede duplicarse', true],
    ['líquido muy rígido', 'muy ', '', false],
  ], [
    ['una estaca clavada en la superficie', '¿Una foto de una estaca de medición?'],
    ['la velocidad se duplica durante unos días', '¿En qué glaciares? Falta la fuente.'],
    ['entre 30 y 200 metros al año', 'Pon un glaciar concreto como ejemplo.'],
  ]],
});
const place = (around, words) => {
  const at = markdown.indexOf(around) + (words ? around.indexOf(words) : around.length);
  return { start: at, end: at + words.length };
};
const edits = EDITS.map(([around, words, text, accepted]) =>
  ({ ...place(around, words), text, accepted }));
const notes = NOTES.map(([words, body]) =>
  ({ body, anchor: textAnchor(markdown, place(words, words)) }));
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Spectral: ['400', '600'],
  Karla: ['500', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const before = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Three edits accepted, the notes carried', es: 'Tres cambios aceptados' }));

const GREY = '#8a8f98';
const suggestion = (e, id) => ({ id, range: e, color: e.accepted ? undefined : GREY,
  ...(e.start === e.end ? { kind: 'insert', text: e.text }
    : e.text ? { kind: 'replace', text: e.text } : { kind: 'strike' }) });
const draftMarks = () => [
  ...edits.map((e, i) => suggestion(e, `e${i}`)),
  ...notes.map((n, i) => ({ id: `n${i}`, kind: 'note', range: n.anchor, label: `${i + 1}` })),
];
const openPages = (id, doc, md, annotations, viewerName) => createViewer(
  document.getElementById(id),
  { document: doc, markdown: md, annotations, zoom: 'fit-width', maxZoom: 1.2, gap: 18,
    marks: { fontFamily: 'Karla', paper: palette.paper },
    labels: t({ en: { viewer: viewerName }, es: { viewer: viewerName, page: 'Página {n} de {count}',
      kinds: { note: 'Nota', replace: 'Sustitución', insert: 'Inserción', strike: 'Supresión',
        highlight: 'Cambio aplicado' } } }) },
);
const beforeView = openPages('before', before, markdown, draftMarks(),
  t({ en: 'Draft pages', es: 'Páginas del borrador' }));

// #region answer: write the accepted edits and carry everything else through them
const applyAll = () => {
  const accepted = edits.filter((e) => e.accepted);
  const declined = edits.filter((e) => !e.accepted);
  const kept = [...notes.map((n) => n.anchor), ...declined.map((e) => textAnchor(markdown, e))];
  // One call: the new Markdown, a map of old offsets to new ones, and every anchor carried.
  const { markdown: next, map, anchors } = applyEdits(markdown, accepted, kept);
  const marks = [
    // The text each accepted edit put in, where it now is.
    ...accepted.map((e, i) => {
      const start = mapOffset(map, e.start, 'before');
      return { id: `a${i}`, kind: 'highlight', range: { start, end: start + e.text.length },
        color: '#1f8a4c' };
    }),
    // The notes: a note an edit fell inside is touched, for a person to read again.
    ...notes.map((n, i) => {
      const { anchor, touched } = anchors[i];
      return { id: `n${i}`, kind: 'note', range: anchor, label: touched ? `${i + 1}?` : `${i + 1}`,
        color: touched ? '#c4720a' : undefined };
    }),
    // The declined edits stay open on the new text.
    ...declined.map((e, k) => {
      const { start, end } = anchors[notes.length + k].anchor;
      return suggestion({ ...e, start, end }, `d${k}`);
    }),
  ];
  return { next, marks, accepted, declined, anchors };
};
const initial = applyAll();
const after = await buildDocumentWithFonts({ markdown: initial.next }, config, kitFonts(FONTS));
const afterView = openPages('after', after, initial.next, initial.marks,
  t({ en: 'Pages after applyEdits', es: 'Páginas tras applyEdits' }));
// #endregion

// #region legends: what each column shows, in the edition's language
const chip = (text, color) => {
  const span = document.createElement('span');
  span.className = 'chip';
  span.style.setProperty('--c', color);
  span.textContent = text;
  return span;
};
const renderLegends = ({ accepted, declined, anchors }) => {
  const touched = notes.map((_, i) => (anchors[i].touched ? `${i + 1}?` : '')).filter(Boolean);
  const pl = (n, one, many) => `${n} ${n === 1 ? one : many}`;
  const L = t({
    en: {
      beforeTitle: 'Draft', beforeMeta: 'Click a mark to toggle',
      afterPrefix: 'After ', afterMeta: `${accepted.length} applied · ${declined.length} open`,
      before: [[`${accepted.length} accepted`, '#d6322b'], [`${declined.length} declined`, GREY],
        [`notes 1–${notes.length}`, '#7b4cc4']],
      after: [['applied', '#1f8a4c'],
        [touched.length ? `${touched.join(', ')}: edit inside note` : 'no notes touched',
          touched.length ? '#c4720a' : GREY],
        ['still open', GREY]],
    },
    es: {
      beforeTitle: 'Borrador', beforeMeta: 'Pulsa una marca para alternar',
      afterPrefix: 'Tras ',
      afterMeta: `${pl(accepted.length, 'aplicado', 'aplicados')} · `
        + `${pl(declined.length, 'pendiente', 'pendientes')}`,
      before: [[pl(accepted.length, 'aceptado', 'aceptados'), '#d6322b'],
        [pl(declined.length, 'rechazado', 'rechazados'), GREY],
        [`notas 1–${notes.length}`, '#7b4cc4']],
      after: [['aplicado', '#1f8a4c'],
        [touched.length ? `${touched.join(', ')}: cambio dentro` : 'sin notas tocadas',
          touched.length ? '#c4720a' : GREY],
        ['pendiente', GREY]],
    },
  });
  document.getElementById('before-title').textContent = L.beforeTitle;
  document.getElementById('before-meta').textContent = L.beforeMeta;
  document.getElementById('after-title').replaceChildren(L.afterPrefix,
    Object.assign(document.createElement('code'), { textContent: 'applyEdits' }));
  document.getElementById('after-meta').textContent = L.afterMeta;
  document.getElementById('before-keys').replaceChildren(...L.before.map(([s, c]) => chip(s, c)));
  document.getElementById('after-keys').replaceChildren(...L.after.map(([s, c]) => chip(s, c)));
};
renderLegends(initial);
// #endregion

// Clicking a suggestion on the draft toggles accept/decline and re-applies in place; clicking a
// note reveals its twin on the opposite pane.
beforeView.on('annotationclick', ({ id }) => {
  if (id.startsWith('n')) return afterView.revealAnnotation(id, { behavior: 'smooth' });
  const edit = edits[Number(id.slice(1))];
  if (!edit) return;
  edit.accepted = !edit.accepted;
  beforeView.setAnnotations(draftMarks());
  const state = applyAll();
  afterView.setDocument(buildDocument({ markdown: state.next }, config),
    { markdown: state.next, annotations: state.marks });
  renderLegends(state);
});
afterView.on('annotationclick', ({ id }) => {
  if (id.startsWith('n')) beforeView.revealAnnotation(id, { behavior: 'smooth' });
});

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
