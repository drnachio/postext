// The page the live-viewer checks drive (#1797): three host layers (one
// that is updated in place and holds an input, one of 0.2 that is mounted
// again, one in screen px), every call to them kept, and the document
// built again on demand.
import { buildDocument, renderPageToCanvas, type PostextConfig } from 'postext';
import type { Annotation } from 'postext/annotate';
import { createViewer, type LayerPageInfo } from '../src/index.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const text = (first: string) => ['# The apiary', '', first + PARA, '', ...Array.from({ length: 7 }, () => [PARA, '']).flat()].join('\n');
const config: PostextConfig = {
  locale: 'en',
  page: { width: pt(300), height: pt(420), margins: { top: pt(40), bottom: pt(40), left: pt(50), right: pt(50) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
};
let md = text('');
const doc = buildDocument({ markdown: md }, config);
const at = (w: string) => ({ start: md.indexOf(w), end: md.indexOf(w) + w.length });

const log: { type: string; event: Record<string, unknown> }[] = [];
const calls = { mount: [] as string[], update: [] as { layer: string; pageIndex: number; zoom: number; revision: number }[], off: [] as string[], painted: [] as number[] };
let stamp = 0;
const told = (layer: string, info: LayerPageInfo) => calls.update.push({ layer, pageIndex: info.pageIndex, zoom: info.zoom, revision: info.revision });

const viewer = createViewer(document.getElementById('viewer')!, {
  document: doc,
  markdown: md,
  layers: [
    {
      // The host's own interface over the page: mounted once.
      id: 'form',
      mount(el, info) {
        calls.mount.push(`form:${info.pageIndex}`);
        const input = document.createElement('input');
        input.className = 'e2e-input';
        input.dataset.stamp = String(++stamp);
        Object.assign(input.style, { position: 'absolute', left: '230px', top: '150px', width: '420px', font: '32px sans-serif' });
        el.appendChild(input);
        return () => calls.off.push(`form:${info.pageIndex}`);
      },
      update(_el, info) {
        told('form', info);
      },
    },
    {
      // A layer written for 0.2: no `update`.
      id: 'plain',
      mount(el, info) {
        calls.mount.push(`plain:${info.pageIndex}`);
        const tag = document.createElement('span');
        tag.className = 'e2e-plain';
        tag.dataset.stamp = String(++stamp);
        Object.assign(tag.style, { position: 'absolute', left: '40px', top: '40px', width: '40px', height: '40px', background: '#c33' });
        el.appendChild(tag);
      },
    },
    {
      // Marks of a fixed size on screen.
      id: 'screen',
      space: 'screen',
      mount(el, info) {
        calls.mount.push(`screen:${info.pageIndex}`);
        const dot = document.createElement('i');
        dot.className = 'e2e-dot';
        Object.assign(dot.style, { position: 'absolute', width: '20px', height: '20px', background: '#1f8a4c' });
        const through = document.createElement('i');
        through.className = 'e2e-through';
        Object.assign(through.style, { position: 'absolute', right: '10px', top: '10px', width: '30px', height: '30px', background: 'rgb(0 0 0 / .2)' });
        // Past the page's edge: a name beside the page.
        const beside = document.createElement('b');
        beside.className = 'e2e-beside';
        Object.assign(beside.style, { position: 'absolute', left: '-26px', top: '60px', width: '20px', height: '20px', background: '#2f6fd6' });
        el.append(dot, through, beside);
        this.update!(el, info);
      },
      update(el, info) {
        told('screen', info);
        // Over the sheet point (300, 300), whatever the zoom.
        const dot = el.querySelector<HTMLElement>('.e2e-dot')!;
        dot.style.left = `${(300 - info.inset) * info.zoom - 10}px`;
        dot.style.top = `${(300 - info.inset) * info.zoom - 10}px`;
      },
    },
  ],
});
for (const type of ['render', 'error', 'zoomchange', 'selectionrequest', 'select', 'documentchange'] as const) {
  viewer.on(type, (event) => log.push({ type, event: { ...(event as object), originalEvent: undefined, document: undefined, error: 'error' in event ? String((event as { error: unknown }).error) : undefined } }));
}

/** Lay the text out again with words put before the first paragraph. */
const edit = (first: string, annotations?: Annotation[]) => {
  md = text(first);
  viewer.setDocument(buildDocument({ markdown: md }, config), { markdown: md, ...(annotations ? { annotations } : {}) });
};
/** A painter that counts, and throws on the pages named. */
const painter = (fail: number[] = []) => (page: Parameters<typeof renderPageToCanvas>[0], d: Parameters<typeof renderPageToCanvas>[1], canvas: HTMLCanvasElement, options: Parameters<typeof renderPageToCanvas>[3]) => {
  if (fail.includes(page.index)) throw new Error(`no painting for page ${page.index}`);
  calls.painted.push(page.index);
  renderPageToCanvas(page, d, canvas, options);
};
Object.assign(window, { e2e: { viewer, log, calls, at, edit, painter, pages: doc.pages.length, md: () => md } });
