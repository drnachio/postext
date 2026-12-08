// A host painter for some pages only (#1854), in Chrome: the viewer is
// given a host painter that takes one page (as a host takes a die-cut page
// that shows other chapters) and Enter is laid out ahead at places of a
// chapter. The pages left to the viewer are painted by areas and moves on
// the canvas they had (the viewer paints a page whole on a canvas of its
// own), and match the same page painted whole pixel for pixel; the host's
// page is painted whole by the host, and no move copies its painting (the
// host tints it with a colour no page of the viewer has).
//   host.html?book=…&chapter=…&locale=…[&zoom=0.3]
import { buildDocument, createLayoutAhead, initMathEngine, renderPageToCanvas, type LayoutAheadPaint, type PostextContent, type RenderPageOptions, type VDTDocument, type VDTPage } from 'postext';
import { createViewer, type Viewer } from '../../src/index.js';
import { config, markdown, resources, wholeParagraphs } from '../keysBook.js';

const content = (text: string): PostextContent => ({ markdown: text, resources, editing: true });
await initMathEngine();
const first = buildDocument(content(markdown), config);
const ZOOM = Number(new URLSearchParams(location.search).get('zoom') ?? 0.3);

interface Edit { place: number; document: VDTDocument; paint: LayoutAheadPaint[] }

/** Enter before a word of a paragraph's second line on each page that has
 *  one, laid out ahead with the page count it had. */
function edits(): Edit[] {
  const out: Edit[] = [];
  for (let p = 0; p < first.pages.length; p++) {
    const block = wholeParagraphs(first, p)[0];
    if (!block) continue;
    const from = (block.lines[1]!.sourceStart ?? block.sourceStart!) + 8;
    const found = markdown.slice(from).search(/ \p{L}/u);
    if (found < 0 || from + found + 1 >= (block.lines[1]!.sourceEnd ?? 0)) continue;
    const place = from + found + 1;
    const ahead = createLayoutAhead({ content: { resources, editing: true }, config, budget: 1e6 });
    ahead.edit(first, markdown, { start: place, end: place, text: '' });
    const enter = ahead.edit(first, markdown, { start: place, end: place, text: '\n\n' });
    if (enter.document && enter.document.pages.length === first.pages.length && enter.paint.some((a) => a.from)) out.push({ place, document: enter.document, paint: [...enter.paint] });
  }
  return out;
}
const all = edits();

/** The host's painter: the page tinted with a colour no page of the
 *  viewer has, so a copy of it would show. */
const calls: number[] = [];
let host = -1;
function hostPaint(page: VDTPage, doc: VDTDocument, canvas: HTMLCanvasElement, options: RenderPageOptions): void {
  calls.push(doc.pages.indexOf(page));
  renderPageToCanvas(page, doc, canvas, options);
  const ctx = canvas.getContext('2d')!;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.fillStyle = 'rgb(255 0 255 / 0.3)';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
}

type Mode = 'none' | 'all' | 'one';

function open(mode: Mode): { viewer: Viewer; el: HTMLElement } {
  const el = document.getElementById('viewer')!;
  el.replaceChildren();
  const viewer = createViewer(el, {
    document: first,
    zoom: ZOOM,
    ...(mode === 'none' ? {} : { paintPage: hostPaint }),
    ...(mode === 'one' ? { paintsPage: (page: VDTPage, doc: VDTDocument) => doc.pages.indexOf(page) === host } : {}),
  });
  return { viewer, el };
}

const frame = () => new Promise<void>((r) => requestAnimationFrame(() => setTimeout(r, 30)));
const paintOf = (el: HTMLElement, i: number) => el.querySelectorAll<HTMLElement>('.pv-page')[i]?.querySelector('canvas') ?? null;

/** A copy of painting `c` as it stands (a canvas read often paints a
 *  shade off after). */
function copyOf(c: HTMLCanvasElement): HTMLCanvasElement {
  const copy = document.createElement('canvas');
  copy.width = c.width;
  copy.height = c.height;
  copy.getContext('2d')!.drawImage(c, 0, 0);
  return copy;
}

/** Pixels in the host's tint: far more red and blue than green. */
function tinted(c: HTMLCanvasElement): number {
  const x = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  for (let k = 0; k < x.length; k += 4) if (x[k]! - x[k + 1]! > 60 && x[k + 2]! - x[k + 1]! > 60) n++;
  return n;
}

function differs(a: HTMLCanvasElement, b: HTMLCanvasElement): number {
  if (a.width !== b.width || a.height !== b.height) return a.width * a.height || 1;
  const x = a.getContext('2d')!.getImageData(0, 0, a.width, a.height).data;
  const y = b.getContext('2d')!.getImageData(0, 0, b.width, b.height).data;
  let n = 0;
  for (let k = 0; k < x.length; k += 4) if (x[k] !== y[k] || x[k + 1] !== y[k + 1] || x[k + 2] !== y[k + 2] || x[k + 3] !== y[k + 3]) n++;
  return n;
}

/** What the viewer did with each page in view after the edit: whether
 *  its canvas stayed (made over by areas) or another took its place
 *  (painted whole); the pixels that differ from the page painted whole
 *  once all is painted, and those in the host's tint beyond that page's
 *  right after `setDocument`, before the areas a move copied a fraction
 *  of a pixel off are painted again. */
interface Page { index: number; named: boolean; byHost: boolean; sameCanvas: boolean; pixels: number; tint: number; hostCalls: number }

/** Show `first` with the host taking page `take`, scrolled so the foot
 *  of page `at` and the head of the next are in view (painted inside
 *  `setDocument`, with their moves), give the edit and tell what each
 *  page painted became. */
async function run(edit: Edit, take: number, at: number, mode: Mode = 'one'): Promise<{ ms: number; pages: Page[]; inView: number[] }> {
  host = take;
  const { viewer, el } = open(mode);
  viewer.scrollPosition = { pageIndex: at, fraction: 0.6 };
  await frame();
  await frame();
  const shown = Array.from({ length: first.pages.length }, (_, i) => paintOf(el, i));
  calls.length = 0;
  const t = performance.now();
  viewer.setDocument(edit.document, { paint: edit.paint });
  const ms = performance.now() - t;
  // The pages painted inside the call: those in view.
  const box = el.getBoundingClientRect();
  const inView = [...el.querySelectorAll<HTMLElement>('.pv-page')].flatMap((p, i) => {
    const r = p.getBoundingClientRect();
    return r.bottom > box.top && r.top < box.bottom ? [i] : [];
  });
  const early = Array.from({ length: first.pages.length }, (_, i) => {
    const c = paintOf(el, i);
    return c ? copyOf(c) : null;
  });
  await frame();
  await frame();
  await frame();
  const now = [...calls];
  const named = new Set(edit.paint.map((a) => a.pageIndex));
  const scale = viewer.zoom * devicePixelRatio;
  const pages: Page[] = [];
  for (let i = 0; i < first.pages.length; i++) {
    const before = shown[i];
    const after = paintOf(el, i);
    if (!before || !after) continue;
    let pixels = 0;
    let tint = 0;
    if (i !== take || mode === 'none') {
      const whole = document.createElement('canvas');
      renderPageToCanvas(edit.document.pages[i]!, edit.document, whole, { scale });
      pixels = differs(copyOf(after), whole);
      tint = Math.max(0, tinted(early[i]!) - tinted(whole));
    }
    pages.push({ index: i, named: named.has(i), byHost: i === take, sameCanvas: before === after, pixels, tint, hostCalls: now.filter((c) => c === i).length });
  }
  viewer.destroy();
  return { ms, pages, inView };
}

/** `edit` with its first move on page `on` read from page `from`: Enter
 *  shifts lines by one, and a run that crosses a page is a line long,
 *  painted, not moved; a key that moves more (a paste) makes such moves. */
function retarget(edit: Edit, on: number, from: number): Edit {
  let done = false;
  const paint = edit.paint.map((a) => {
    if (done || !a.from || a.pageIndex !== on) return a;
    done = true;
    return { ...a, from: { ...a.from, pageIndex: from } };
  });
  if (!done) throw new Error(`no move on page ${on + 1}`);
  return { ...edit, paint };
}

/** The first edit with moves on two pages after a page it leaves alone. */
const edit = all.find((e) => {
  const pages = [...new Set(e.paint.map((a) => a.pageIndex))];
  const lo = Math.min(...pages);
  return lo > 0 && !pages.includes(lo - 1) && [lo, lo + 1].every((p) => e.paint.some((a) => a.from && a.pageIndex === p));
});
const lo = edit ? Math.min(...edit.paint.map((a) => a.pageIndex)) : 0;

async function median(edit: Edit, take: number, at: number, mode: Mode, n = 15): Promise<number> {
  const ms: number[] = [];
  for (let k = 0; k < n; k++) ms.push((await run(edit, take, at, mode)).ms);
  ms.sort((a, b) => a - b);
  return ms[Math.floor(n / 2)]!;
}

Object.assign(window, {
  e2e: {
    log: [{ type: 'render' }],
    pages: first.pages.length,
    edits: all.length,
    /** A key on the pages after the host's: those named, by areas. */
    async beside() {
      if (!edit) return null;
      return { place: edit.place, take: lo - 1, ...(await run(edit, lo - 1, lo - 1)) };
    },
    /** A move that crosses onto the host's page: painted whole, by the host. */
    async onto() {
      if (!edit) return null;
      return { place: edit.place, take: lo + 1, from: lo, ...(await run(retarget(edit, lo + 1, lo), lo + 1, lo)) };
    },
    /** A move from the host's page onto another: painted, not copied. */
    async from() {
      if (!edit) return null;
      return { place: edit.place, take: lo, to: lo + 1, ...(await run(retarget(edit, lo + 1, lo), lo, lo)) };
    },
    /** `setDocument` at the median: no host painter, one for every page
     *  (as before #1854) and one that takes a page out of the edit's way. */
    async timings() {
      const edit = all[Math.floor(all.length / 2)]!;
      const pages = [...new Set(edit.paint.map((a) => a.pageIndex))].sort((a, b) => a - b);
      const at = pages[0]!;
      const take = Math.max(...pages) + 1 < first.pages.length ? Math.max(...pages) + 1 : Math.max(0, at - 1);
      const out: Record<Mode, number> = { none: 0, all: 0, one: 0 };
      for (const mode of ['none', 'all', 'one', 'none', 'all', 'one'] as Mode[]) out[mode] += (await median(edit, take, at, mode)) / 2;
      return { place: edit.place, take, named: pages, ...out };
    },
  },
});
