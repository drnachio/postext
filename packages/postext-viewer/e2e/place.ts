// The page the checks of #1798 drive: two viewers of one document inside
// a region the host names, kept at the same place through
// `scrollPosition`; pages named by their printed label, dressed by the
// host and, two of them, die-cut. `?styles=own`: the host adds the
// stylesheet itself.
import { buildDocument, type PostextConfig, type VDTDocument, type VDTPage } from 'postext';
import { createViewer, viewerStyles, type PostextViewer, type ViewerOptions } from '../src/index.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const text = (first: string) => ['# The apiary', '', first + PARA, '', ...Array.from({ length: 19 }, (_, i) => [`Part ${i + 2}. ${PARA}`, '']).flat()].join('\n');
const config: PostextConfig = {
  locale: 'en',
  page: { width: pt(300), height: pt(420), margins: { top: pt(40), bottom: pt(40), left: pt(50), right: pt(50) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
};
let md = text('');

/** A window through the second page and a third page with round corners;
 *  the first two pages numbered as front matter. */
const dressed = (doc: VDTDocument): VDTDocument => {
  const [first, second, third] = doc.pages;
  if (first) first.pageLabel = 'i';
  if (second) {
    second.pageLabel = 'ii';
    const [cx, cy, r] = [second.width / 2, 330, 150];
    const k = r * 0.5523;
    second.dieCut = {
      holes: [[
        { op: 'M', x: cx + r, y: cy },
        { op: 'C', x1: cx + r, y1: cy + k, x2: cx + k, y2: cy + r, x: cx, y: cy + r },
        { op: 'C', x1: cx - k, y1: cy + r, x2: cx - r, y2: cy + k, x: cx - r, y: cy },
        { op: 'C', x1: cx - r, y1: cy - k, x2: cx - k, y2: cy - r, x: cx, y: cy - r },
        { op: 'C', x1: cx + k, y1: cy - r, x2: cx + r, y2: cy - k, x: cx + r, y: cy },
        { op: 'Z' },
      ]],
      sources: ['window'],
      wrapGapPx: [0],
    };
  }
  if (third) {
    const { width: w, height: h } = third;
    const c = 220;
    third.dieCut = {
      holes: [],
      outline: [[
        { op: 'M', x: c, y: 0 }, { op: 'L', x: w - c, y: 0 }, { op: 'Q', x1: w, y1: 0, x: w, y: c },
        { op: 'L', x: w, y: h - c }, { op: 'Q', x1: w, y1: h, x: w - c, y: h },
        { op: 'L', x: c, y: h }, { op: 'Q', x1: 0, y1: h, x: 0, y: h - c },
        { op: 'L', x: 0, y: c }, { op: 'Q', x1: 0, y1: 0, x: c, y: 0 }, { op: 'Z' },
      ]],
      sources: [],
      wrapGapPx: [],
    };
  }
  return doc;
};
const build = () => dressed(buildDocument({ markdown: md }, config));
const doc = build();
const at = (w: string) => ({ start: md.indexOf(w), end: md.indexOf(w) + w.length });

const own = new URLSearchParams(location.search).get('styles') === 'own';
if (own) document.head.appendChild(Object.assign(document.createElement('style'), { id: 'host-styles', textContent: viewerStyles }));

const log: { type: string; viewer: string; event: Record<string, unknown> }[] = [];
const asked: number[] = [];
const sides = (page: VDTPage, i: number) => {
  asked.push(i);
  return { 'data-hand': i % 2 ? 'left' : 'right', 'data-label': page.pageLabel, 'aria-current': i === 0, class: i === 0 ? 'e2e-first' : null };
};
const shared: Partial<ViewerOptions> = { landmark: false, ...(own ? { injectStyles: false } : { nonce: 'e2e' }) };
const make = (id: string, options: Partial<ViewerOptions>): PostextViewer => {
  const viewer = createViewer(document.getElementById(id)!, { document: doc, markdown: md, ...shared, ...options });
  for (const type of ['render', 'zoomchange', 'scroll', 'pagechange', 'documentchange', 'error'] as const) {
    viewer.on(type, (event) => log.push({ type, viewer: id, event: { ...(event as object), document: undefined } }));
  }
  return viewer;
};
const a = make('a', { labels: { page: 'Page {label}, {n} of {count}' }, pageAttributes: sides, zoomWheel: true, annotations: [{ id: 'h', kind: 'highlight', range: at('lifting each lid') }] });
const b = make('b', { focusable: false });

/** Keep the two at the same place: each passes on the scrolls that are
 *  not answers to the other. */
let offs: (() => void)[] = [];
const link = (on: boolean) => {
  offs.forEach((off) => off());
  offs = on
    ? [a.on('scroll', (e) => { if (!e.set) b.scrollPosition = e.position; }), b.on('scroll', (e) => { if (!e.set) a.scrollPosition = e.position; })]
    : [];
};

/** Lay the text out again with words put before the first paragraph. */
const edit = (first: string) => {
  md = text(first);
  const next = build();
  a.setDocument(next, { markdown: md });
  b.setDocument(next, { markdown: md });
};
const keys: { key: string; prevented: boolean }[] = [];
document.addEventListener('keydown', (e) => queueMicrotask(() => keys.push({ key: e.key, prevented: e.defaultPrevented })));
Object.assign(window, { e2e: { a, b, log, asked, at, edit, link, sides, keys, pages: doc.pages.length, md: () => md } });
