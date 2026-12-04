// The page the end-to-end run drives: a short document in the viewer,
// with marks, a host layer and every event kept on `window.e2e`.
import { buildDocument, type PostextConfig } from 'postext';
import type { Annotation } from 'postext/annotate';
import { createViewer } from '../src/index.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const md = ['# The apiary', '', ...Array.from({ length: 8 }, () => [PARA, '']).flat()].join('\n');
const config: PostextConfig = {
  locale: 'en',
  page: { width: pt(300), height: pt(420), margins: { top: pt(40), bottom: pt(40), left: pt(50), right: pt(50) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
};
const doc = buildDocument({ markdown: md }, config);
const at = (w: string) => ({ start: md.indexOf(w), end: md.indexOf(w) + w.length });
const annotations: Annotation[] = [
  { id: 'h1', kind: 'highlight', range: at('walked the hives') },
  { id: 'r1', kind: 'replace', range: at('brood'), text: 'young bees' },
  { id: 'n1', kind: 'note', range: at('queen'), label: 'Which queen?' },
  { id: 's1', kind: 'strike', range: at('low in the cold ') },
];
const log: { type: string; event: unknown }[] = [];
const mounted: number[] = [];
const viewer = createViewer(document.getElementById('viewer')!, {
  document: doc,
  markdown: md,
  annotations,
  layers: [{
    id: 'pins',
    paint(ctx, { page }) {
      ctx.fillStyle = '#1f8a4c';
      ctx.beginPath();
      ctx.arc(page.width - 20, 20, 8, 0, Math.PI * 2);
      ctx.fill();
    },
    mount(el, { pageIndex }) {
      mounted.push(pageIndex);
      const pin = document.createElement('span');
      pin.textContent = `p${pageIndex + 1}`;
      pin.className = 'e2e-pin';
      Object.assign(pin.style, { position: 'absolute', left: '8px', top: '8px', font: '10px sans-serif' });
      el.appendChild(pin);
    },
  }],
});
for (const type of ['selectionchange', 'select', 'click', 'hover', 'annotationclick', 'pagechange', 'zoomchange', 'render'] as const) {
  viewer.on(type, (event) => log.push({ type, event: type === 'click' || type === 'hover' || type === 'annotationclick' ? { ...event, originalEvent: undefined } : event }));
}
Object.assign(window, { e2e: { viewer, log, mounted, md, at, pages: doc.pages.length } });
