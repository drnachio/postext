import { buildDocument, renderPage } from 'https://esm.sh/postext';
import { layoutAnnotations, annotationsSvg, annotationAt } from 'https://esm.sh/postext/annotate';

const paragraph = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const markdown = ['# The apiary', paragraph, paragraph].join('\n\n');
const config = {
  page: { width: { value: 120, unit: 'mm' }, height: { value: 120, unit: 'mm' } },
  bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 12, unit: 'pt' }, lineHeight: { value: 18, unit: 'pt' } },
};
await Promise.all([document.fonts.load('16px "EB Garamond"'), document.fonts.load('bold 16px "Open Sans"')]);

const doc = buildDocument({ markdown }, config);
const page = doc.pages[0];
const at = (words) => ({ start: markdown.indexOf(words), end: markdown.indexOf(words) + words.length });

// A page image, as a server or the command line would make it.
document.getElementById('page').src = renderPage(page, doc, { scale: 2 }).toDataURL();

const annotations = [
  { id: 'a', kind: 'highlight', range: at('walked the hives') },
  { id: 'b', kind: 'replace', range: at('brood'), text: 'young bees' },
  { id: 'c', kind: 'strike', range: at('low in the cold ') },
  // An insertion marks a point: the end of “cluster tight”.
  { id: 'd', kind: 'insert', range: { start: at('cluster tight').end, end: at('cluster tight').end }, text: 'and warm' },
  { id: 'e', kind: 'underline', range: at('roars at noon') },
  { id: 'f', kind: 'note', range: at('queen'), label: '1' },
];
const shapes = layoutAnnotations(doc, annotations);
const overlay = document.getElementById('marks');
overlay.innerHTML = annotationsSvg(shapes, page, { pageIndex: 0 });

// Hit-testing in page px: the mark painted on top first.
overlay.addEventListener('click', (e) => {
  const r = overlay.getBoundingClientRect();
  const ids = annotationAt(shapes, 0, (e.clientX - r.left) * (page.width / r.width), (e.clientY - r.top) * (page.height / r.height));
  const a = annotations.find((x) => x.id === ids[0]);
  document.getElementById('status').textContent = a ? `${a.kind} on “${markdown.slice(a.range.start, a.range.end)}”${a.text ? ` → “${a.text}”` : ''}` : 'No mark there.';
});
