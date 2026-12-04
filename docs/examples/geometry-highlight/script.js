import { buildDocument, renderPageToCanvas, rangeRects, wordAt } from 'https://esm.sh/postext';

const paragraph = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const markdown = ['# The apiary', paragraph, paragraph].join('\n\n');
const config = {
  page: { width: { value: 120, unit: 'mm' }, height: { value: 120, unit: 'mm' } },
  bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 12, unit: 'pt' }, lineHeight: { value: 16, unit: 'pt' } },
};
await Promise.all([document.fonts.load('16px "EB Garamond"'), document.fonts.load('bold 16px "Open Sans"')]);

const doc = buildDocument({ markdown }, config);
const page = doc.pages[0];
const canvas = document.getElementById('page');
const scale = 2;
const status = document.getElementById('status');

function paint(range) {
  renderPageToCanvas(page, doc, canvas, { scale });
  canvas.style.width = `${page.width}px`;
  if (!range) return;
  const ctx = canvas.getContext('2d');
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  ctx.fillStyle = 'rgb(192 131 0 / 0.35)';
  // One piece per run of a line: a word broken by a hyphen gives two.
  for (const piece of rangeRects(doc, range).filter((p) => p.pageIndex === 0)) {
    ctx.beginPath();
    piece.quad.forEach((p, i) => (i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)));
    ctx.fill();
  }
}

canvas.addEventListener('click', (e) => {
  // From the screen to page px.
  const r = canvas.getBoundingClientRect();
  const x = (e.clientX - r.left) * (page.width / r.width);
  const y = (e.clientY - r.top) * (page.height / r.height);
  const word = wordAt(doc, 0, x, y, markdown);
  paint(word);
  status.textContent = word ? `“${markdown.slice(word.start, word.end)}” is Markdown ${word.start}–${word.end}` : 'No text there.';
});

paint(null);
