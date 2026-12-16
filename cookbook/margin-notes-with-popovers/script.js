// ═══ Postext Cookbook · Nº 215 · Notes in the margin, with a popover ═════════════════
// https://postext.dev/en/cookbook/margin-notes-with-popovers
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Alegreya, Alegreya Sans (SIL OFL 1.1) · Needs postext ≥ 1.139.2
//
// A museum's gallery text with a reviewer's notes on it: each note tints its words and
// puts a numbered flag in the outer margin. Pressing a flag opens the note in a popover,
// which the host places under the words from their page coordinates. Note 2 opens itself.
import { buildDocumentWithFonts, rangeRects } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'margin-notes-with-popovers';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: semantic colours, every one linked by id
const palette = {
  ink: '#211f1c', // text: warm near-black
  accent: '#9a4b16', // patinated bronze: title, rule and folio
  muted: '#6d6258', // warm stone: kicker and inventory reference
  rule: '#d8cfc2', // hairline above the footer
  paper: '#faf6ef', // warm uncoated gallery stock
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion

// #region page: a wide outer margin, where the reviewer's flags go
const opener = { enabled: true, minHeight: mm(22), slot: { elements: [
  { kind: 'text', id: 'kicker', content: '{title}', fontFamily: 'Alegreya Sans',
    fontSize: pt(7.5), fontWeight: 500, letterSpacing: pt(1.5), textTransform: 'uppercase',
    color: col('muted'), align: 'left',
    placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { y: mm(0) } } },
  { kind: 'text', id: 'title', content: '{titleText}', fontFamily: 'Alegreya Sans',
    fontSize: pt(23), lineHeight: 1.08, fontWeight: 700, color: col('accent'), align: 'left',
    placement: { anchor: { to: '#kicker', edge: 'below' }, offset: { y: mm(1.5) } } },
  { kind: 'rule', id: 'rule', direction: 'horizontal', thickness: pt(1.25), color: col('accent'),
    placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: mm(3) },
      size: { width: mm(16) } } },
] } };

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: { sizePreset: 'custom', width: mm(160), height: mm(220), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(16), bottom: mm(21), left: mm(18), right: mm(42) } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Alegreya', fontSize: pt(10.2), lineHeight: pt(14.8),
    color: col('ink'), boldColor: col('ink'), italicColor: col('ink'), referenceColor: col('ink'),
    textAlign: 'justify', firstLineIndent: mm(5), indentAfterHeading: false,
    hyphenation: { enabled: true }, optimalLineBreaking: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: 'Alegreya Sans', color: col('accent'), fontWeight: 700, levels: [
    { level: 1, fontSize: pt(23), marginBottom: pt(5), advancedDesign: opener },
  ] },
  header: { elements: [] },
  footer: { elements: [
    { kind: 'rule', id: 'foot-rule', direction: 'horizontal', thickness: pt(0.5),
      color: col('rule'), placement: { anchor: { to: 'page', edge: 'bottom-left' },
        offset: { x: mm(18), y: mm(-15) }, size: { width: mm(100) } } },
    { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: 'Alegreya Sans',
      fontSize: pt(8.5), fontWeight: 700, color: col('accent'), align: 'left',
      placement: { anchor: { to: 'page', edge: 'bottom-left' },
        offset: { x: mm(18), y: mm(-10) } } },
    { kind: 'text', id: 'ref', content: '{subtitle}',
      fontFamily: 'Alegreya Sans', fontSize: pt(7.5), fontWeight: 500, letterSpacing: pt(0.5),
      color: col('muted'), align: 'right',
      placement: { anchor: { to: 'page', edge: 'bottom-right' },
        offset: { x: mm(-42), y: mm(-10) } } },
  ] },
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md, inlined by the Cookbook

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  Alegreya: ['400'],
  'Alegreya Sans': ['500', '700'],
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
kitStatus(t({ en: 'Gallery Notes · review', es: 'Notas de sala · revisión' }));

// #region notes: the reviewer's notes, as a review tool stores them
// A tool stores the offsets; the pen finds them from quotes so that both editions run.
const notes = t({
  en: [['In the spring of 1901',
    'The wreck was found in autumn 1900; the mechanism came up in spring 1901.'],
  ['a small ball, half silver and half dark',
    'Does the original sphere survive? If only its axle remains, say it is reconstructed.'],
  ['nineteen-year calendar',
    'Name it: the Metonic cycle. Visitors who look it up will expect the term.'],
  ['X-ray scans', 'Give the year of the micro-focus tomography scans, 2005.']],
  es: [['En la primavera de 1901',
    'El pecio se halló en otoño de 1900; el mecanismo salió en primavera de 1901.'],
  ['una bolita, mitad plateada y mitad oscura',
    '¿Se conserva la esfera original? Si solo queda el eje, indica que es una reconstrucción.'],
  ['calendario de diecinueve años',
    'Nómbralo: es el ciclo metónico. Quien lo busque después esperará el término.'],
  ['radiografías', 'Indica el año de las tomografías de microfoco: 2005.']],
}).map(([quote, body], i) => {
  const start = markdown.indexOf(quote);
  const range = { start, end: start + quote.length };
  return { id: `n${i + 1}`, label: String(i + 1), body, range };
});
// #endregion

const L = t({
  en: { note: 'Note', by: 'M. Ortega · Reviewer', close: 'Close note', viewer: {} },
  es: { note: 'Nota', by: 'M. Ortega · Revisora', close: 'Cerrar nota',
    viewer: { viewer: 'Páginas del texto de sala', page: 'Página {n} de {count}',
      kinds: { note: 'Nota' } } },
});
const pop = document.getElementById('popover');
const MARKS = (active) => notes.map(({ id, label, range }) => ({
  id, kind: 'note', range, label, color: id === active ? '#6d3fbf' : '#756880',
}));

// #region answer: note flags in the margin, and a popover placed from page coordinates
const view = createViewer(document.getElementById('viewer'), {
  document: doc, markdown, zoom: 'fit-width', maxZoom: 1, labels: L.viewer,
  marks: { noteSide: 'end' }, // the flags in the outer margin, not the nearer one
  annotations: MARKS('n2'),
});
let open = null; // the note the popover shows
const place = () => {
  if (!open) return;
  // Under the last piece of the noted words: page px, turned into the window's px.
  const last = rangeRects(doc, open.range).at(-1);
  const at = last && view.pageToClient(last.pageIndex, last.rect.x, last.rect.y + last.rect.height);
  const box = view.element.getBoundingClientRect();
  const visible = at && at.y >= box.top && at.y <= box.bottom;
  pop.hidden = !visible;
  if (!visible) return;
  const w = pop.offsetWidth || 296;
  const left = Math.max(box.left + 12, Math.min(at.x - 20, box.right - w - 12));
  pop.style.left = `${left}px`;
  pop.style.top = `${at.y + 9}px`;
  pop.style.setProperty('--arrow-x', `${Math.max(16, Math.min(at.x - left, w - 24))}px`);
};
const show = (id) => {
  open = notes.find((n) => n.id === id) ?? null;
  view.setAnnotations(MARKS(open?.id));
  if (open) fill(open);
  place();
};
view.on('annotationclick', ({ id }) => show(id)); // a flag or the tinted words
view.on('zoomchange', place); // the pages moved under the popover
view.element.addEventListener('scroll', place, { capture: true, passive: true });
window.addEventListener('resize', place);
show('n2');
// #endregion

// The popover's text, and closing it with the button or Escape.
function fill({ label, body }) {
  pop.querySelector('.badge').textContent = label;
  pop.querySelector('h3').textContent = `${L.note} ${label}`;
  pop.querySelector('.by').textContent = L.by;
  pop.querySelector('.body').textContent = body;
}
const dismiss = () => { open = null; pop.hidden = true; view.setAnnotations(MARKS(null)); };
const close = pop.querySelector('.close');
close.setAttribute('aria-label', L.close);
close.title = L.close;
close.addEventListener('click', dismiss);
window.addEventListener('keydown', (e) => { if (e.key === 'Escape' && open) dismiss(); });

// The states the Cookbook photographs: the first note open as well.
kitShots({ firstNote: () => { view.revealAnnotation('n1'); show('n1'); } });

// @kit core fonts viewer shots · the Cookbook inlines cookbook/_kit/*.js here
