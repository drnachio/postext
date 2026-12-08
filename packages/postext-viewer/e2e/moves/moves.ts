// Pages painted by moving their lines (#1848), in Chrome: Enter and the
// join that undoes it, laid out ahead at five places of a chapter, each
// page they change painted from the paintings before (`paintPageAreas`:
// its moves copied, the rest painted) and compared, pixel by pixel, with
// the same page painted whole. Before the copies a fraction of a pixel off
// are painted again, and after; each area painted alone over the page
// painted whole (#1870); and the pages not named, as painted before, with
// the pages after painted whole.
//   moves.html?book=…&chapter=…&locale=…
import { buildDocument, createLayoutAhead, initMathEngine, paintPageAreas, renderPageToCanvas, type LayoutAheadPaint, type PostextContent, type VDTDocument } from 'postext';
import { config, markdown, resources, wholeParagraphs } from '../keysBook.js';

const content = (text: string): PostextContent => ({ markdown: text, resources, editing: true });
// Formulas set as the worker sets them: a whole build waits for the engine.
await initMathEngine();
const first = buildDocument(content(markdown), config);

/** Where the caret goes: before a word of a paragraph's second line a
 *  fifth, half and four fifths of the way, at a paragraph's end, and at
 *  the end of the last paragraph. */
function places(doc: VDTDocument, text: string): number[] {
  const out: number[] = [];
  for (const share of [0.2, 0.5, 0.8]) {
    const target = Math.min(doc.pages.length - 1, Math.floor(doc.pages.length * share));
    const order = doc.pages.map((_, i) => i).sort((a, b) => Math.abs(a - target) - Math.abs(b - target));
    const block = order.map((p) => wholeParagraphs(doc, p)[0]).find(Boolean);
    if (!block) continue;
    const from = (block.lines[1]!.sourceStart ?? block.sourceStart!) + 8;
    const found = text.slice(from).search(/ \p{L}/u);
    if (found >= 0 && from + found + 1 < (block.lines[1]!.sourceEnd ?? 0)) out.push(from + found + 1);
    if (share === 0.5) out.push(block.sourceEnd!);
  }
  const texts = doc.blocks.filter((b) => b.type === 'paragraph' && b.sourceMap !== undefined && b.footnoteNote === undefined);
  const flowing = texts.some((b) => !b.containerId) ? texts.filter((b) => !b.containerId) : texts;
  if (flowing.length) out.push(flowing[flowing.length - 1]!.sourceEnd!);
  return out;
}

const painted = (doc: VDTDocument, i: number, scale: number): HTMLCanvasElement => {
  const c = document.createElement('canvas');
  renderPageToCanvas(doc.pages[i]!, doc, c, { scale });
  return c;
};

/** A copy of `c`, read in its place: reading a canvas's pixels may take
 *  it off the GPU, and what is painted on it next would not be painted as
 *  on a canvas of the page. */
const copyOf = (c: HTMLCanvasElement): HTMLCanvasElement => {
  const d = document.createElement('canvas');
  d.width = c.width;
  d.height = c.height;
  d.getContext('2d')!.drawImage(c, 0, 0);
  return d;
};

/** Pixels of `a` that differ from `b`, and by how much at most. */
function diff(a: HTMLCanvasElement, b: HTMLCanvasElement): { pixels: number; most: number } {
  if (a.width !== b.width || a.height !== b.height) return { pixels: b.width * b.height, most: 255 };
  a = copyOf(a);
  const x = a.getContext('2d')!.getImageData(0, 0, a.width, a.height).data;
  const y = b.getContext('2d')!.getImageData(0, 0, b.width, b.height).data;
  let pixels = 0;
  let most = 0;
  for (let i = 0; i < x.length; i += 4) {
    const d = Math.max(Math.abs(x[i]! - y[i]!), Math.abs(x[i + 1]! - y[i + 1]!), Math.abs(x[i + 2]! - y[i + 2]!), Math.abs(x[i + 3]! - y[i + 3]!));
    if (d > 0) { pixels++; most = Math.max(most, d); }
  }
  return { pixels, most };
}

interface Told { edits: number; pages: number; alone: { pixels: number; most: number }; moves: number; approximate: number; areas: number; wholePages: number; before: { pixels: number; most: number }; after: { pixels: number; most: number }; unnamed: number; fault?: string; ms: number[] }

/** `after`, an edit of `before`, painted by `paint` at `scale`: compared. */
function check(before: VDTDocument, after: VDTDocument, paint: readonly LayoutAheadPaint[], scale: number, told: Told, label: string): void {
  const old = new Map<number, HTMLCanvasElement>();
  const oldOf = (i: number) => {
    if (!before.pages[i]) return undefined;
    if (!old.has(i)) old.set(i, painted(before, i, scale));
    return old.get(i);
  };
  told.edits++;
  const named = new Set(paint.map((a) => a.pageIndex));
  for (const i of named) {
    const areas = paint.filter((a) => a.pageIndex === i);
    const whole = painted(after, i, scale);
    const shown = oldOf(i);
    told.pages++;
    if (!shown) { told.wholePages++; continue; }
    const next = document.createElement('canvas');
    next.width = shown.width;
    next.height = shown.height;
    next.getContext('2d')!.drawImage(shown, 0, 0);
    // The paintings the moves read, made beforehand.
    for (const a of areas) if (a.from) oldOf(a.from.pageIndex);
    const t = performance.now();
    const done = paintPageAreas(after.pages[i]!, after, next, areas, { scale, previous: (j) => oldOf(j) });
    told.ms.push(performance.now() - t);
    if (!done) { told.wholePages++; continue; }
    told.moves += done.copied;
    told.areas += areas.length - done.copied;
    told.approximate += areas.filter((a) => a.from && (!Number.isInteger(Math.round((a.box.x - a.from.x) * scale * 1e6) / 1e6) || !Number.isInteger(Math.round((a.box.y - a.from.y) * scale * 1e6) / 1e6))).length;
    const b = diff(next, whole);
    told.before.pixels += b.pixels;
    told.before.most = Math.max(told.before.most, b.most);
    if (done.again.length) renderPageToCanvas(after.pages[i]!, after, next, { scale, regions: done.again });
    const d = diff(next, whole);
    told.after.pixels += d.pixels;
    told.after.most = Math.max(told.after.most, d.most);
    if (d.pixels && !told.fault) told.fault = `${label}, page ${i + 1}: ${d.pixels} pixels`;
    // Each area painted alone, in a painting of its own, over the page
    // painted whole (#1870): nothing changes.
    const alone = copyOf(whole);
    for (const a of areas) renderPageToCanvas(after.pages[i]!, after, alone, { scale, region: a.box });
    const e = diff(alone, whole);
    told.alone.pixels += e.pixels;
    told.alone.most = Math.max(told.alone.most, e.most);
    if (e.pixels && !told.fault) told.fault = `${label}, page ${i + 1}, its areas painted alone: ${e.pixels} pixels`;
  }
  // The pages not named paint as they were painted.
  for (let i = 0; i < after.pages.length; i++) {
    if (named.has(i) || !before.pages[i]) continue;
    const d = diff(oldOf(i)!, painted(after, i, scale));
    told.unnamed += d.pixels;
    if (d.pixels && !told.fault) told.fault = `${label}, page ${i + 1} not named: ${d.pixels} pixels`;
  }
}

function run(scale: number): Told & { places: number; laidOut: number } {
  const told: Told = { edits: 0, pages: 0, alone: { pixels: 0, most: 0 }, moves: 0, approximate: 0, areas: 0, wholePages: 0, before: { pixels: 0, most: 0 }, after: { pixels: 0, most: 0 }, unnamed: 0, ms: [] };
  const at = places(first, markdown);
  let laidOut = 0;
  for (const place of at) {
    const ahead = createLayoutAhead({ content: { resources, editing: true }, config, budget: 1e6 });
    ahead.edit(first, markdown, { start: place, end: place, text: '' });
    const enter = ahead.edit(first, markdown, { start: place, end: place, text: '\n\n' });
    if (!enter.document) continue;
    laidOut++;
    check(first, enter.document, enter.paint, scale, told, `Enter at ${place}`);
    // The join, on the worker's layout of the text after Enter, as the
    // page shows it by then.
    const shown = buildDocument(content(enter.markdown), config);
    const again = createLayoutAhead({ content: { resources, editing: true }, config, budget: 1e6 });
    again.edit(shown, enter.markdown, { start: place, end: place, text: '' });
    const join = again.edit(shown, enter.markdown, { start: place, end: place + 2, text: '' });
    if (!join.document) continue;
    laidOut++;
    check(shown, join.document, join.paint, scale, told, `join at ${place}`);
  }
  return { ...told, places: at.length, laidOut };
}

Object.assign(window, { e2e: { log: [{ type: 'render' }], pages: first.pages.length, run } });
