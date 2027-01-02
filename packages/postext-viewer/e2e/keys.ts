// Key to paint on a chapter being written (#1792), measured in Chrome.
// No page editor here: a key is a call. The page does what a host does
// with the engine's pieces: the paragraph laid out ahead on this thread
// (`createLayoutAhead`), its area painted on the page's own bitmap
// (`renderPageToCanvas` with `region`), and the chapter built on the
// layout worker with no wait, one build at a time, the latest text next.
//   keys.html?book=hongloumeng&chapter=chapters/en/028-chapter.md&locale=en[&compare=1]
import { createLayoutAhead, renderPageToCanvas, type BoundingBox, type VDTDocument } from 'postext';
import { config, markdown, query, resources, wholeParagraphs, worker } from './keysBook.js';

/** `compare=1`: the page is opened to compare pixels (`verify`), not to time keys. */
const COMPARE = query.get('compare') === '1';
let text = markdown;

interface Built { engine?: string; ms: number; workerMs: number; passes: number; pagesSent: number | undefined; pages: number }
const builds: Built[] = [];
async function build(md: string): Promise<VDTDocument> {
  const t0 = performance.now();
  let engine: string | undefined;
  let workerMs = 0;
  let passes = 0;
  let pagesSent: number | undefined;
  const doc = await worker.build({ markdown: md, resources, editing: true }, config, {
    tapesKey: 'chapter',
    resourcesKey: 'chapter',
    onStats: (stats) => {
      engine = stats.engine;
      workerMs = stats.totalMs;
      passes = stats.passes.length;
      pagesSent = (stats as { pagesSent?: number }).pagesSent;
    },
  });
  builds.push({ engine, ms: performance.now() - t0, workerMs, passes, pagesSent, pages: doc.pages.length });
  return doc;
}

/** What the canvases show: a document and the text it is the layout of. */
let shown = { doc: await build(text), md: text };
const ahead = createLayoutAhead({ content: { resources, editing: true }, config });

/** A paragraph of four lines or more that no column cuts, on the page
 *  nearest the middle of the chapter that has one (or nearest the share
 *  of its pages `?where=0.2` names): where the keys go. */
function writtenOn(doc: VDTDocument): { pageIndex: number; offset: number } {
  const share = Number(query.get('where'));
  const middle = Math.floor(doc.pages.length * (share >= 0 && share <= 1 && query.get('where') ? share : 0.5));
  const order = doc.pages.map((_, i) => i).sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle));
  for (const pageIndex of order) {
    for (const block of wholeParagraphs(doc, pageIndex)) {
      const line = block.lines[1]!;
      const space = text.indexOf(' ', (line.sourceStart ?? block.sourceStart!) + 8);
      if (space > 0 && space < (line.sourceEnd ?? 0)) return { pageIndex, offset: space };
    }
  }
  throw new Error('no paragraph to write in');
}
const written = writtenOn(shown.doc);
// Two pages on screen, as a reader has them: the one written on and the next.
const first = written.pageIndex;
const scale = (devicePixelRatio * 420) / shown.doc.pages[first]!.width;
const canvases = new Map<number, HTMLCanvasElement>();
for (const pageIndex of [first, first + 1]) {
  if (!shown.doc.pages[pageIndex]) continue;
  const canvas = document.createElement('canvas');
  // Pixels are compared between canvases painted the same way: both on
  // the processor (a canvas read back often is moved there by the
  // browser, and its edges are not those of one painted on the GPU).
  if (COMPARE) canvas.getContext('2d', { willReadFrequently: true });
  canvas.style.width = '420px';
  document.getElementById('pages')!.append(canvas);
  canvases.set(pageIndex, canvas);
}
function paintWhole(doc: VDTDocument): void {
  for (const [pageIndex, canvas] of canvases) if (doc.pages[pageIndex]) renderPageToCanvas(doc.pages[pageIndex]!, doc, canvas, { scale });
}
paintWhole(shown.doc);

/** Where the keys go: the place chosen when the page opened, which the
 *  keys typed so far in each run leave where it is (they go after it). */
const place = (): number => written.offset;

/** Where the caret stands after the last key. */
let caret = written.offset;

/** The caret's paragraph readied while nothing else is asked of the page,
 *  as the page editor does after each layout (#1824): it also times the
 *  whole build that keys their paragraph cannot take go to (#1843, #1846). */
function ready(): void {
  const run = () => {
    if (!busy && shown.md === text) ahead.edit(shown.doc, text, { start: caret, end: caret, text: '' });
  };
  if (typeof requestIdleCallback === 'function') requestIdleCallback(run, { timeout: 500 });
  else setTimeout(run, 30);
}

interface Key { aheadMs: number; paintMs: number; toPaintMs: number; toFrameMs: number; refused?: string }
const keys: Key[] = [];
/** The last forecast painted on the page being edited. Keep just its rectangles. */
let lastRegions: BoundingBox[] = [];
/** Keys whose paint waits for the worker: the time each was pressed. */
let waiting: { key: Key; at: number }[] = [];
let busy = false;
let wrongAhead = 0;
/** Where each forecast that was not the build first differs from it. */
let wrongAt: string[] = [];
let checkAhead = false;

/** Where two values first differ (the build's and the forecast's), or '':
 *  the same members in another order are the same value, as the viewer
 *  tells pages alike (`alike.ts`). */
function differenceAt(a: unknown, b: unknown, at: string): string {
  if (a === b) return '';
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return `${at}: ${JSON.stringify(a)?.slice(0, 60)} / ${JSON.stringify(b)?.slice(0, 60)}`;
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
  for (const key of keys) {
    const found = differenceAt((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key], Array.isArray(a) ? `${at}[${key}]` : `${at}.${key}`);
    if (found) return found;
  }
  return '';
}

const frame = () => new Promise<number>((resolve) => requestAnimationFrame(() => resolve(performance.now())));

/** One build at a time, with no wait; when it ends, the latest text if it
 *  is another. */
async function pump(): Promise<void> {
  if (busy) return;
  busy = true;
  try {
    while (true) {
      const markdown = text;
      const doc = await build(markdown);
      if (shown.md === markdown) {
        // The forecast of this text is on screen: the build is the truth.
        const differs = checkAhead && JSON.stringify(doc.pages) !== JSON.stringify(shown.doc.pages) ? differenceAt(doc.pages, shown.doc.pages, 'pages') : '';
        if (differs) {
          wrongAhead++;
          wrongAt.push(differs);
          paintWhole(doc);
        }
        shown = { doc, md: markdown };
      } else if (shown.md !== text) {
        // What is on screen is behind: this build is shown.
        shown = { doc, md: markdown };
        paintWhole(doc);
        const painted = performance.now();
        if (markdown === text) {
          const done = waiting;
          waiting = [];
          void frame().then((at) => {
            for (const w of done) {
              w.key.toPaintMs = painted - w.at;
              w.key.toFrameMs = at - w.at;
            }
          });
        }
      }
      if (markdown === text) break;
    }
  } finally {
    busy = false;
  }
  ready();
}

/** A key: `removed` characters before `at` taken out, `typed` put in. */
function press(at: number, typed: string, removed = 0): void {
  const t0 = performance.now();
  const edit = { start: at - removed, end: at, text: typed };
  caret = edit.start + typed.length;
  const key: Key = { aheadMs: 0, paintMs: 0, toPaintMs: 0, toFrameMs: 0 };
  keys.push(key);
  const result = shown.md === text ? ahead.edit(shown.doc, text, edit) : undefined;
  key.aheadMs = performance.now() - t0;
  text = text.slice(0, edit.start) + typed + text.slice(edit.end);
  if (result?.document) {
    const t1 = performance.now();
    for (const [pageIndex, canvas] of canvases) {
      const regions = result.paint.filter((p) => p.pageIndex === pageIndex).map((p) => p.box);
      if (!regions.length) continue;
      if (pageIndex === first) lastRegions = regions;
      renderPageToCanvas(result.document.pages[pageIndex]!, result.document, canvas, { scale, regions });
    }
    const painted = performance.now();
    key.paintMs = painted - t1;
    key.toPaintMs = painted - t0;
    shown = { doc: result.document, md: text };
    void frame().then((f) => { key.toFrameMs = f - t0; });
  } else {
    key.refused = result ? result.refused : 'behind';
    waiting.push({ key, at: t0 });
  }
  void pump();
}

const idle = async (): Promise<void> => {
  while (busy || shown.md !== text) await new Promise((r) => setTimeout(r, 5));
  await frame();
};

const SENTENCE = 'the keeper of the light went down to the quay before the tide and counted the boats that had come in during the night, one by one, ';

async function prepare() {
  await idle();
  // The hand goes to the keys: the caret's paragraph readied, and the
  // whole build timed, while the page is idle.
  for (let i = 0; i < 3; i++) {
    ahead.edit(shown.doc, text, { start: place(), end: place(), text: '' });
    await frame();
  }
}

/** Type `count` characters at `perSecond`, then say what each key cost. */
async function type(count: number, perSecond: number) {
  await prepare();
  lastRegions = [];
  keys.length = 0;
  builds.length = 0;
  const from = place();
  const before = text;
  let typed = '';
  for (let i = 0; i < count; i++) {
    const started = performance.now();
    const c = SENTENCE[i % SENTENCE.length]!;
    press(from + i, c);
    typed += c;
    const rest = 1000 / perSecond - (performance.now() - started);
    await new Promise((r) => setTimeout(r, Math.max(0, rest)));
  }
  await idle();
  const expected = before.slice(0, from) + typed + before.slice(from);
  return { pages: shown.doc.pages.length, keys: keys.map((k) => ({ ...k })), builds: builds.map((b) => ({ ...b })), lost: text === expected && shown.md === expected ? 0 : 1 };
}

/** Type `count` characters one at a time, each waited for: the page the
 *  forecast painted by area against the page the build paints whole, pixel
 *  by pixel, and the forecast's pages against the build's. */
async function verify(count: number) {
  await prepare();
  checkAhead = true;
  wrongAhead = 0;
  wrongAt = [];
  const from = place();
  let aheadKeys = 0;
  let pixels = 0;
  let pagesCompared = 0;
  /** Where the first page that differs does: bitmap pixels. */
  let box: { pageIndex: number; key: number; x0: number; y0: number; x1: number; y1: number } | undefined;
  let stills: { area: string; whole: string } | undefined;
  const other = document.createElement('canvas');
  other.getContext('2d', { willReadFrequently: true });
  for (let i = 0; i < count; i++) {
    const back = i % 7 === 6;
    const before = keys.length;
    if (back) press(from + i - Math.floor(i / 7) * 2, '', 1);
    else press(from + i - Math.floor(i / 7) * 2, SENTENCE[i % SENTENCE.length]!);
    const forecast = !keys[before]!.refused;
    await idle();
    if (!forecast) continue;
    aheadKeys++;
    for (const [pageIndex, canvas] of canvases) {
      renderPageToCanvas(shown.doc.pages[pageIndex]!, shown.doc, other, { scale });
      const a = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height).data;
      const b = other.getContext('2d')!.getImageData(0, 0, other.width, other.height).data;
      pagesCompared++;
      if (a.length !== b.length) { pixels += a.length / 4; continue; }
      const found = { pageIndex, key: i, x0: canvas.width, y0: canvas.height, x1: -1, y1: -1 };
      for (let p = 0; p < a.length; p += 4) {
        if (a[p] === b[p] && a[p + 1] === b[p + 1] && a[p + 2] === b[p + 2] && a[p + 3] === b[p + 3]) continue;
        pixels++;
        const x = (p / 4) % canvas.width;
        const y = Math.floor(p / 4 / canvas.width);
        found.x0 = Math.min(found.x0, x);
        found.x1 = Math.max(found.x1, x);
        found.y0 = Math.min(found.y0, y);
        found.y1 = Math.max(found.y1, y);
      }
      if (found.x1 >= 0 && !box) box = found;
      if (pageIndex === first && !stills && (i === count - 1 || found.x1 >= 0)) stills = { area: canvas.toDataURL('image/png'), whole: other.toDataURL('image/png') };
    }
  }
  checkAhead = false;
  return { keys: count, ahead: aheadKeys, wrongAhead, wrongAt, pagesCompared, pixelsDiffering: pixels, box, stills };
}

/** Replay the damage of a real keystroke on the final page. A speculative
 * edit on a fresh page can be refused, and its first box can be just a
 * narrow strip at the column edge. */
function paintTimes(rounds = 20) {
  if (!lastRegions.length) return undefined;
  const page = shown.doc.pages[first]!;
  const canvas = canvases.get(first)!;
  const area: number[] = [];
  const whole: number[] = [];
  for (let i = 0; i < rounds; i++) {
    let t = performance.now();
    renderPageToCanvas(page, shown.doc, canvas, { scale, regions: lastRegions });
    area.push(performance.now() - t);
    t = performance.now();
    renderPageToCanvas(page, shown.doc, canvas, { scale });
    whole.push(performance.now() - t);
  }
  return { area, whole, regions: lastRegions.length };
}

Object.assign(window, { keys: { type, verify, paintTimes, get pages() { return shown.doc.pages.length; } }, ready: true });
