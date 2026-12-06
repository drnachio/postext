// Key to paint on a chapter being written (#1792), measured in Chrome.
// No page editor here: a key is a call. The page does what a host does
// with the engine's pieces: the paragraph laid out ahead on this thread
// (`createLayoutAhead`), its area painted on the page's own bitmap
// (`renderPageToCanvas` with `region`), and the chapter built on the
// layout worker with no wait, one build at a time, the latest text next.
//   keys.html?book=hongloumeng&chapter=chapters/en/028-chapter.md&locale=en[&compare=1]
import { addFeatureFaces, createLayoutAhead, prepareFonts, renderPageToCanvas, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { loadBundleFonts, readBundle, registerBundleImages } from 'postext/bundle';
import { createLayoutWorker } from 'postext/worker';

declare const __PRESETS__: string;
const query = new URLSearchParams(location.search);
const BOOK = `/@fs${__PRESETS__}/${query.get('book') ?? 'hongloumeng'}/`;
const CHAPTER = query.get('chapter') ?? 'chapters/en/028-chapter.md';
const LOCALE = query.get('locale') ?? 'en';
/** `compare=1`: the page is opened to compare pixels (`verify`), not to time keys. */
const COMPARE = query.get('compare') === '1';

const read = async (file: string) => {
  const r = await fetch(BOOK + file);
  if (!r.ok) throw new Error(`${file}: ${r.status}`);
  return r.arrayBuffer();
};
const manifest = JSON.parse(new TextDecoder().decode(await read('preset.json')));
const chapterText = new TextDecoder().decode(await read(CHAPTER));
const design = JSON.stringify([manifest.config, manifest.localized?.[LOCALE]?.config ?? {}]);
manifest.chapters = { ...manifest.chapters, [LOCALE]: manifest.chapters[LOCALE].filter((c: { file: string }) => c.file === CHAPTER) };
manifest.resources = (manifest.resources ?? []).filter((r: { id: string }) => chapterText.includes(r.id) || design.includes(`"${r.id}"`));
delete manifest.coverMarkdown;
const bundle = await readBundle(manifest, read, { locale: LOCALE });
const files = new Map<string, Uint8Array>([
  ...bundle.blobs.map((b) => [b.fileId, new Uint8Array(b.bytes)] as [string, Uint8Array]),
  ...bundle.fonts.map((f) => [f.fileId, new Uint8Array(f.bytes)] as [string, Uint8Array]),
]);
const config: PostextConfig = bundle.config;
const resources: Resource[] = bundle.resources;
await loadBundleFonts({ fonts: bundle.fonts, config });
await registerBundleImages({ config, resources, files, fonts: bundle.fonts });

const worker = createLayoutWorker();
let text = bundle.chapters[0]!.markdown;
for (const family of new Set((await prepareFonts({ markdown: text, resources }, config)).missing.map((f) => f.family))) {
  const base = family.split('@')[0];
  addFeatureFaces(document.fonts, family, bundle.fonts.filter((f) => f.family === base).map((f) => ({ source: f.bytes, descriptors: { weight: String(f.weight), style: f.style } })));
}
await worker.prepareFonts!({ markdown: text, resources }, config);

interface Built { ms: number; workerMs: number; passes: number; pagesSent: number | undefined; pages: number }
const builds: Built[] = [];
async function build(markdown: string): Promise<VDTDocument> {
  const t0 = performance.now();
  let workerMs = 0;
  let passes = 0;
  let pagesSent: number | undefined;
  const doc = await worker.build({ markdown, resources, editing: true }, config, {
    tapesKey: 'chapter',
    resourcesKey: 'chapter',
    onStats: (stats) => {
      workerMs = stats.totalMs;
      passes = stats.passes.length;
      pagesSent = (stats as { pagesSent?: number }).pagesSent;
    },
  });
  builds.push({ ms: performance.now() - t0, workerMs, passes, pagesSent, pages: doc.pages.length });
  return doc;
}

/** What the canvases show: a document and the text it is the layout of. */
let shown = { doc: await build(text), md: text };
const ahead = createLayoutAhead({ content: { resources, editing: true }, config });

/** A paragraph of four lines or more that no column cuts, on the page
 *  nearest the middle of the chapter that has one: where the keys go. */
function writtenOn(doc: VDTDocument): { pageIndex: number; offset: number } {
  const middle = Math.floor(doc.pages.length / 2);
  const order = doc.pages.map((_, i) => i).sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle));
  for (const pageIndex of order) {
    for (const column of doc.pages[pageIndex]!.columns) {
      for (const block of column.blocks) {
        if (block.type !== 'paragraph' || block.lines.length < 4 || block.id.includes('-cont-') || block.containerId || block.sourceMap === undefined) continue;
        if (doc.blocks.some((b) => b.id.startsWith(`${block.id}-cont-`))) continue;
        const line = block.lines[1]!;
        const space = text.indexOf(' ', (line.sourceStart ?? block.sourceStart!) + 8);
        if (space > 0 && space < (line.sourceEnd ?? 0)) return { pageIndex, offset: space };
      }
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

interface Key { aheadMs: number; paintMs: number; toPaintMs: number; toFrameMs: number; refused?: string }
const keys: Key[] = [];
/** Keys whose paint waits for the worker: the time each was pressed. */
let waiting: { key: Key; at: number }[] = [];
let busy = false;
let wrongAhead = 0;
let checkAhead = false;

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
        if (checkAhead && JSON.stringify(doc.pages) !== JSON.stringify(shown.doc.pages)) {
          wrongAhead++;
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
}

/** A key: `removed` characters before `at` taken out, `typed` put in. */
function press(at: number, typed: string, removed = 0): void {
  const t0 = performance.now();
  const edit = { start: at - removed, end: at, text: typed };
  const key: Key = { aheadMs: 0, paintMs: 0, toPaintMs: 0, toFrameMs: 0 };
  keys.push(key);
  const result = shown.md === text ? ahead.edit(shown.doc, text, edit) : undefined;
  key.aheadMs = performance.now() - t0;
  text = text.slice(0, edit.start) + typed + text.slice(edit.end);
  if (result?.document) {
    const t1 = performance.now();
    for (const { pageIndex, box } of result.paint) {
      const canvas = canvases.get(pageIndex);
      if (canvas) renderPageToCanvas(result.document.pages[pageIndex]!, result.document, canvas, { scale, region: box });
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

/** Type `count` characters at `perSecond`, then say what each key cost. */
async function type(count: number, perSecond: number) {
  await idle();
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
  await idle();
  checkAhead = true;
  wrongAhead = 0;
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
      if (pageIndex === first && (i === count - 1 || (found.x1 >= 0 && !stills))) stills = { area: canvas.toDataURL('image/png'), whole: other.toDataURL('image/png') };
    }
  }
  checkAhead = false;
  return { keys: count, ahead: aheadKeys, wrongAhead, pagesCompared, pixelsDiffering: pixels, box, stills };
}

/** A paragraph's area painted alone and its page painted whole: the time
 *  each takes on this thread. */
function paintTimes(rounds = 20) {
  const result = ahead.edit(shown.doc, shown.md, { start: place(), end: place(), text: 'x' });
  if (!result.document) throw new Error(`no forecast to paint: ${result.refused}`);
  const { pageIndex, box } = result.paint[0]!;
  const page = shown.doc.pages[pageIndex]!;
  const canvas = canvases.get(pageIndex)!;
  const area: number[] = [];
  const whole: number[] = [];
  for (let i = 0; i < rounds; i++) {
    let t = performance.now();
    renderPageToCanvas(page, shown.doc, canvas, { scale, region: box });
    area.push(performance.now() - t);
    t = performance.now();
    renderPageToCanvas(page, shown.doc, canvas, { scale });
    whole.push(performance.now() - t);
  }
  return { area, whole };
}

Object.assign(window, { keys: { type, verify, paintTimes, get pages() { return shown.doc.pages.length; } }, ready: true });
