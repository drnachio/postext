// ═══ Postext Cookbook · Nº 217 · Anchors through a revision ═══════════════════════════
// https://postext.dev/en/cookbook/anchors-through-a-revision
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Newsreader, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// An editor left five notes on the first draft of a walking guide; the author then revised the
// text. Each note was stored as an anchor (its words and some context), and each is looked for
// in the new revision: found in place, moved, ambiguous between several places, or orphaned.
// The notes that survive are drawn on the new pages, the others wait in the list for a person.
import { buildDocumentWithFonts } from 'https://esm.sh/postext';
import { textAnchor, resolveAnchor } from 'https://esm.sh/postext/annotate';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'anchors-through-a-revision';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#202421', // text: deep slate-green near-black
  accent: '#3d6b45', // moorland green: opener title, rule, bold lead-ins, folios
  muted: '#666b63', // running heads and kicker
  rule: '#d8d3c7', // subtle hairline beneath running heads
  paper: '#f8f6f0', // warm uncoated field-guide paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const LEAD = 13.1; // pt of body leading

const opener = { enabled: true, minHeight: mm(17), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{title}', fontFamily: 'Archivo', fontSize: pt(7),
    fontWeight: 500, letterSpacing: pt(1.2), textTransform: 'uppercase', color: col('muted'),
    align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Archivo', fontSize: pt(19),
    lineHeight: 1.12, fontWeight: 600, color: col('accent'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(1.5) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.25), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(2.8) },
      size: { width: mm(16) } } },
] } };

const head = (id, content, parity, edge, x, extra = {}) => ({ kind: 'text', id, content, parity,
  pages: 'body', fontFamily: 'Archivo', fontSize: pt(7), fontWeight: 500, letterSpacing: pt(0.8),
  textTransform: 'uppercase', color: col('muted'),
  placement: { anchor: { to: 'page', edge }, offset: { x: mm(x), y: mm(8.5) } }, ...extra });
const folio = { fontWeight: 600, color: col('accent') };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(135), height: mm(200), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(16), bottom: mm(17), left: mm(16), right: mm(15), mirror: true } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Newsreader', fontSize: pt(9.6), lineHeight: pt(LEAD), color: col('ink'),
    boldColor: col('accent'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(4), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Archivo', color: col('ink'), fontWeight: 600, levels: [
    { level: 1, fontSize: pt(19), marginBottom: pt(LEAD * 0.45), advancedDesign: opener },
    { level: 2, fontSize: pt(8.8), lineHeight: pt(LEAD), letterSpacing: pt(0.4),
      marginTop: pt(LEAD * 0.85), marginBottom: pt(0) },
  ] },
  header: { elements: [
    head('verso-folio', '{pageNumber}', 'even', 'top-left', 15, folio),
    head('verso-title', '{title}', 'even', 'top-left', 22),
    head('recto-chapter', '{chapterTitle}', 'odd', 'top-right', -22),
    head('recto-folio', '{pageNumber}', 'odd', 'top-right', -15, folio),
    { kind: 'rule', id: 'head-rule', pages: 'body', direction: 'horizontal', thickness: pt(0.5),
      color: col('rule'), placement: { anchor: { to: 'container', edge: 'top-left' },
        offset: { y: mm(12.5) }, size: { width: 'fill' } } },
  ] },
  footer: { elements: [] },
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // the revised text: content.<lang>.md
const earlier = /* @content:earlier */ ''; // the draft the notes were made on

// #region notes: the host's records, each with the anchor it stored on the draft
// [the words to find in the draft, the words noted, the note]. A CMS reads the anchors from
// its database; here they are made on the draft so the pen runs on its own.
const NOTES = t({
  en: [
    ['follow the wall up the field', 'the wall', 'Rebuilt last winter: does it reach the top?'],
    ['a cairn that walkers have built', 'a cairn', 'A photograph of the cairn would help here.'],
    ['Cross the stile at', 'the stile', 'Which way does this stile face?'],
    ['the bog on either side is deeper', 'the bog on either side is deeper',
      'Rangers say knee-deep at most. Too alarming?'],
    ['The stepping stones at the ford', 'The stepping stones', 'Give the detour in minutes.'],
  ],
  es: [
    ['sigue el muro prado arriba', 'el muro', '¿Lo rehicieron este invierno? ¿Sigue hasta arriba?'],
    ['un hito de piedras que los caminantes', 'un hito de piedras', 'Aquí iría bien una foto.'],
    ['Salta la escalera del', 'la escalera', '¿Hacia dónde da esta escalera?'],
    ['la turbera de los lados es más honda', 'la turbera de los lados es más honda',
      'Los guardas dicen que no pasa de la rodilla.'],
    ['Las piedras del vado resbalan', 'Las piedras del vado', 'Da el rodeo en minutos.'],
  ],
}).map(([around, words, body], i) => {
  const start = earlier.indexOf(around) + around.indexOf(words);
  const anchor = textAnchor(earlier, { start, end: start + words.length }); // 32 chars a side
  return { id: `n${i + 1}`, body, anchor };
});
// #endregion

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '700'], Archivo: ['500', '600'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Five notes on the draft, looked for in the revision',
  es: 'Cinco notas del borrador, buscadas en la revisión' }));
const view = createViewer(document.getElementById('viewer'), { document: doc, markdown,
  zoom: 'fit-width', maxZoom: 1.3, gap: 20,
  marks: { fontFamily: 'Archivo' }, labels: t({ en: {}, es: { viewer: 'Páginas de la guía',
    page: 'Página {n} de {count}', kinds: { note: 'Nota', box: 'Lugar posible' } } }) });

// #region answer: find every stored anchor in the new text and draw the ones that survive
const COLOR = { exact: '#1f7a45', moved: '#b0640a', ambiguous: '#7b4cc4' };
const found = NOTES.map((note) => resolveAnchor(markdown, note.anchor));
const marks = NOTES.flatMap((note, i) => {
  const at = found[i];
  const label = String(i + 1);
  // In place or moved: one range, the note's mark with its number in the margin.
  if (at.status === 'exact' || at.status === 'moved') {
    return [{ id: note.id, kind: 'note', range: at, label, color: COLOR[at.status] }];
  }
  // Ambiguous: every place the words fit, boxed, for a person to choose.
  if (at.status === 'ambiguous') {
    return at.candidates.map((range, k) => ({ id: `${note.id}.${k}`, kind: 'box', range,
      color: COLOR.ambiguous }));
  }
  return []; // orphaned: the words are gone, the note stays in the thread
});
view.setAnnotations(marks);
// #endregion

// #region list: each note with what the search found
const STATUS = t({
  en: { exact: 'In place', moved: 'Moved', ambiguous: 'Ambiguous', orphaned: 'Orphaned' },
  es: { exact: 'En su sitio', moved: 'Movida', ambiguous: 'Ambigua', orphaned: 'Huérfana' },
});
const detail = (note, at) => ({
  exact: () => `${at.start}`,
  moved: () => `${note.anchor.start} → ${at.start}`,
  ambiguous: () => at.candidates.map((c) => c.start).join(' · '),
  orphaned: () => t({ en: 'the words are gone', es: 'las palabras ya no están' }),
})[at.status]();
const items = new Map();
const activate = (id) => items.forEach((el, k) => el.classList.toggle('active', k === id));
document.getElementById('notes').replaceChildren(...NOTES.map((note, i) => {
  const at = found[i];
  const li = document.createElement('li');
  li.className = at.status;
  li.innerHTML = '<button type="button"><b></b><span class="status"></span><q></q>'
    + '<span class="body"></span><small></small></button>';
  const [n, status, quote, body, small] = li.querySelectorAll('b, .status, q, .body, small');
  n.textContent = String(i + 1);
  status.textContent = STATUS[at.status];
  quote.textContent = note.anchor.text;
  body.textContent = note.body;
  small.textContent = detail(note, at);
  let pick = 0;
  li.firstChild.addEventListener('click', () => {
    activate(note.id);
    const id = at.status === 'ambiguous'
      ? `${note.id}.${(pick++) % at.candidates.length}` : note.id;
    view.revealAnnotation(id, { behavior: 'smooth' });
  });
  li.firstChild.disabled = at.status === 'orphaned';
  items.set(note.id, li);
  return li;
}));
view.on('annotationclick', ({ id }) => {
  const noteId = id.split('.')[0];
  activate(noteId);
  items.get(noteId)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
});
const survived = found.filter((f) => f.status !== 'orphaned').length;
const label = (id, text) => { document.getElementById(id).textContent = text; };
label('title', t({ en: 'Notes on the draft', es: 'Notas del borrador' }));
label('summary', t({ en: `${survived} of ${NOTES.length} found`,
  es: `${survived} de ${NOTES.length} halladas` }));
// #endregion

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
