import { createPageEditor } from 'https://esm.sh/postext-viewer/editor';

const markdown = [
  '# The apiary',
  'The keeper walks the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.',
  'In April the willows give the first pollen, and the bees carry it home in yellow loads on their hind legs. A colony that takes in pollen is raising young, and a colony that raises young in April will fill its boxes in June.',
  'Write the day\u2019s notes here, on the page: what was seen at each hive, what was added and what was taken away.',
].join('\n\n');

const config = {
  page: { sizePreset: 'custom', width: { value: 120, unit: 'mm' }, height: { value: 170, unit: 'mm' }, dpi: 144 },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 11, unit: 'pt' }, lineHeight: { value: 15, unit: 'pt' } },
};

// Where the fonts' files are. The editor loads them for the page and sends
// them to its layout worker, and asks again when a typed character needs
// another file of the family.
const fonts = {
  resolve(family, weight, style) {
    const id = family.toLowerCase().replaceAll(' ', '-');
    return `https://cdn.jsdelivr.net/npm/@fontsource/${id}@5/files/${id}-latin-${weight}-${style}.woff2`;
  },
};

// The viewer, a layout worker, the edits written into Markdown and an undo
// history, wired together. The Markdown is the editor's from here on.
const editor = await createPageEditor(document.getElementById('pages'), {
  markdown,
  config,
  fonts,
  viewer: { zoom: 'fit-width', maxZoom: 1 },
});

// What the host does with the text is its own: save it, count it, send it on.
// It keeps the text on `change`, after every edit, and writes to its own page
// on `layout`, when the pages show the text: a write on `change` would cost the
// pages part of a frame.
const status = document.getElementById('status');
let text = markdown;
editor.on('change', ({ markdown }) => {
  text = markdown; // a CMS would save it here
});
editor.on('layout', () => {
  const words = text.match(/[\p{L}\p{N}]+/gu)?.length ?? 0;
  status.textContent = `${words} words. Undo: ${editor.canUndo ? 'Ctrl or ⌘ + Z' : 'nothing yet'}.`;
});
