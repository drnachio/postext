// The page the selection checks drive (#1796): a viewer whose every
// event is kept, with two host layers (one that owns its presses and one
// that hands them on), flags that make the page refuse a press, a double
// click or a request, and, with `?controlled=1`, a host that keeps the
// selection in its own state. `?caret=1` draws the caret.
import { buildDocument, type PostextConfig } from 'postext';
import { createViewer, type ViewerCaret } from '../src/index.js';

const query = new URLSearchParams(location.search);
const pt = (value: number) => ({ value, unit: 'pt' as const });
const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const md = ['# The apiary', '', ...Array.from({ length: 8 }, () => [PARA, '']).flat()].join('\n');
const config: PostextConfig = {
  locale: 'en',
  page: { width: pt(300), height: pt(420), margins: { top: pt(40), bottom: pt(40), left: pt(50), right: pt(50) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
};
const doc = buildDocument({ markdown: md }, config);

const log: { type: string; event: Record<string, unknown> }[] = [];
const dom: string[] = [];
const refuse = { pointerdown: false, dblclick: false, request: false };
/** The host's own selection, when it holds it. */
const host = { caret: null as ViewerCaret | null, open: true, alternate: false, differed: 0, requests: 0 };
const controlled = query.has('controlled');

const viewer = createViewer(document.getElementById('viewer')!, {
  document: doc,
  markdown: md,
  caret: query.has('caret'),
  controlledSelection: controlled,
  layers: [
    {
      // A button of the host's: its presses are its own.
      id: 'tools',
      mount(el, { pageIndex }) {
        const button = document.createElement('button');
        button.textContent = 'tool';
        button.className = 'e2e-tool';
        Object.assign(button.style, { position: 'absolute', left: '60px', top: '120px', font: '28px sans-serif' });
        button.addEventListener('click', () => dom.push(`tool:${pageIndex}`));
        el.appendChild(button);
      },
    },
    {
      // A mark over the text of the second column (the mount's px are the
      // sheet's) that lets the viewer act on what is under it.
      id: 'tags',
      passPointer: true,
      mount(el, { pageIndex }) {
        const tag = document.createElement('span');
        tag.className = 'e2e-tag';
        Object.assign(tag.style, { position: 'absolute', left: '660px', top: '590px', width: '200px', height: '44px', background: 'rgb(255 200 0 / .25)' });
        tag.addEventListener('click', () => dom.push(`tag:${pageIndex}`));
        el.appendChild(tag);
      },
    },
  ],
});

const plain = (event: object) => {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(event)) if (k !== 'originalEvent' && k !== 'rects' && typeof v !== 'function') out[k] = v;
  return out;
};
viewer.on('pointerdown', (e) => {
  if (refuse.pointerdown) e.preventDefault();
  log.push({ type: 'pointerdown', event: plain(e) });
});
viewer.on('dblclick', (e) => {
  if (refuse.dblclick) e.preventDefault();
  log.push({ type: 'dblclick', event: plain(e) });
});
viewer.on('selectionrequest', (e) => {
  if (refuse.request) e.preventDefault();
  log.push({ type: 'selectionrequest', event: plain(e) });
  if (!controlled) return;
  host.requests++;
  if (host.open) {
    host.caret = e.focus === null || e.anchor === null ? null : { anchor: e.anchor, focus: e.focus, affinity: e.affinity };
    if (host.caret) viewer.setSelection(host.caret, { silent: true });
    else viewer.setCaret(null, { silent: true, reveal: false });
  }
  // Every second selection is refused: the gesture after this one.
  if (e.final && host.alternate) host.open = !host.open;
});
for (const type of ['selectionchange', 'select', 'caretchange', 'click', 'hover', 'render'] as const) {
  viewer.on(type, (event) => log.push({ type, event: plain(event) }));
}
// What the viewer shows is what the host set, on every frame.
const same = (a: ViewerCaret | null, b: ViewerCaret | null) => a === b || (!!a && !!b && a.anchor === b.anchor && a.focus === b.focus);
const watch = () => {
  if (controlled && !same(viewer.caret, host.caret)) host.differed++;
  requestAnimationFrame(watch);
};
requestAnimationFrame(watch);

const at = (w: string, from = 0) => ({ start: md.indexOf(w, from), end: md.indexOf(w, from) + w.length });
/** The viewport point at the start or the end of a word. */
const pointOf = (w: string, side: 'start' | 'end' | 'middle' = 'start') => {
  const r = viewer.rangeRects(at(w))[0]!;
  const x = side === 'start' ? r.rect.x + 0.5 : side === 'end' ? r.rect.x + r.rect.width - 0.5 : r.rect.x + r.rect.width / 2;
  return viewer.pageToClient(r.pageIndex, x, r.rect.y + r.rect.height / 2)!;
};
Object.assign(window, { e2e: { viewer, log, dom, refuse, host, md, at, pointOf, pages: doc.pages.length } });
