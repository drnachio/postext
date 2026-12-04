import { buildDocument } from 'https://esm.sh/postext';
import { createViewer } from 'https://esm.sh/postext-viewer';

const paragraph = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const markdown = ['# The apiary', ...Array.from({ length: 10 }, () => paragraph)].join('\n\n');

const config = {
  page: { width: { value: 120, unit: 'mm' }, height: { value: 170, unit: 'mm' } },
  bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 11, unit: 'pt' }, lineHeight: { value: 15, unit: 'pt' } },
};

// Postext measures text with the fonts the browser has loaded.
await Promise.all([
  document.fonts.load('16px "EB Garamond"'),
  document.fonts.load('italic 16px "EB Garamond"'),
  document.fonts.load('bold 16px "Open Sans"'),
]);

const doc = buildDocument({ markdown }, config);
// Fitted to the width, but never larger than 1.4 CSS px per page px.
const viewer = createViewer(document.getElementById('pages'), { document: doc, markdown, maxZoom: 1.4 });

// The host's own records. Postext only sees ranges and kinds.
const marks = [];
let selected = null;

const selection = document.getElementById('selection');
const highlight = document.getElementById('highlight');
const note = document.getElementById('note');
const list = document.getElementById('marks');

viewer.on('selectionchange', ({ range, text }) => {
  selected = range;
  const shown = text.length > 80 ? `${text.slice(0, 80)}…` : text;
  selection.textContent = range ? `“${shown}” (Markdown ${range.start}–${range.end})` : 'Select some words on the page.';
  highlight.disabled = note.disabled = !range;
});

function add(kind) {
  if (!selected) return;
  const id = `m${marks.length + 1}`;
  marks.push({ id, kind, range: selected, label: kind === 'note' ? String(marks.length + 1) : undefined });
  viewer.setAnnotations(marks);
  viewer.setSelection(null);
  draw();
}
highlight.addEventListener('click', () => add('highlight'));
note.addEventListener('click', () => add('note'));

function draw() {
  list.replaceChildren(...marks.map((m) => {
    const li = document.createElement('li');
    const go = document.createElement('button');
    go.textContent = `${m.kind}: ${markdown.slice(m.range.start, m.range.end)}`;
    go.addEventListener('click', () => viewer.revealAnnotation(m.id, { behavior: 'smooth' }));
    li.append(go);
    return li;
  }));
}

// A press on a mark, with the pointer or the keyboard.
viewer.on('annotationclick', ({ id }) => {
  const i = marks.findIndex((m) => m.id === id);
  list.children[i]?.querySelector('button')?.focus();
});
