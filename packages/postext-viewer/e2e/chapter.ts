// The page the relayout checks drive (#1789): a chapter of a showcase
// book, about thirty pages, laid out on the layout worker with `tapesKey`
// so that each new layout comes back with the unchanged pages as the same
// objects. `window.e2e.edit` changes the Markdown, lays it out again and
// hands the viewer the new state in one call.
import { addFeatureFaces, caretAt, prepareFonts, renderPageToCanvas, type PostextConfig, type Resource, type TextRange, type VDTDocument } from 'postext';
import { loadBundleFonts, readBundle, registerBundleImages } from 'postext/bundle';
import { createLayoutWorker } from 'postext/worker';
import type { Annotation } from 'postext/annotate';
import { createViewer, type SetDocumentOptions } from '../src/index.js';

declare const __PRESETS__: string;
const BOOK = `/@fs${__PRESETS__}/hongloumeng/`;
const CHAPTER = 'chapters/en/028-chapter.md';

const read = async (file: string) => {
  const r = await fetch(BOOK + file);
  if (!r.ok) throw new Error(`${file}: ${r.status}`);
  return r.arrayBuffer();
};
const manifest = JSON.parse(new TextDecoder().decode(await read('preset.json')));
const chapterText = new TextDecoder().decode(await read(CHAPTER));
// One chapter of the English edition, with the pictures it names and the
// faces its text is set in.
const design = JSON.stringify([manifest.config, manifest.localized?.en?.config ?? {}]);
manifest.chapters = { ...manifest.chapters, en: manifest.chapters.en.filter((c: { file: string }) => c.file === CHAPTER) };
manifest.resources = (manifest.resources ?? []).filter((r: { id: string }) => chapterText.includes(r.id) || design.includes(`"${r.id}"`));
delete manifest.coverMarkdown;
const bundle = await readBundle(manifest, read, { locale: 'en' });
const files = new Map<string, Uint8Array>([
  ...bundle.blobs.map((b) => [b.fileId, new Uint8Array(b.bytes)] as [string, Uint8Array]),
  ...bundle.fonts.map((f) => [f.fileId, new Uint8Array(f.bytes)] as [string, Uint8Array]),
]);
const config: PostextConfig = bundle.config;
const resources: Resource[] = bundle.resources;
await loadBundleFonts({ fonts: bundle.fonts, config });
await registerBundleImages({ config, resources, files, fonts: bundle.fonts });

const worker = createLayoutWorker();
let md = bundle.chapters[0]!.markdown;
// The families a figure style asks for (`EB Garamond@onum`) are the
// bundle's files again, with their features.
for (const family of new Set((await prepareFonts({ markdown: md, resources }, config)).missing.map((f) => f.family))) {
  const base = family.split('@')[0];
  addFeatureFaces(document.fonts, family, bundle.fonts.filter((f) => f.family === base).map((f) => ({ source: f.bytes, descriptors: { weight: String(f.weight), style: f.style } })));
}
const fonts = await worker.prepareFonts!({ markdown: md, resources }, config);
if (fonts.missing.length) console.warn('fonts missing:', fonts.missing.map((f) => f.family).join(', '));
const build = (markdown: string, tapes = true): Promise<VDTDocument> =>
  worker.build({ markdown, resources }, config, tapes ? { tapesKey: 'chapter', resourcesKey: 'chapter' } : { resourcesKey: 'chapter' });
const doc = await build(md);

const at = (text: string, from = 0): TextRange => {
  const start = md.indexOf(text, from);
  return { start, end: start + text.length };
};
const log: { type: string; event: unknown }[] = [];
const mounted: number[] = [];
/** The pages the host layer was asked to paint on. */
const layerPaints: number[] = [];
/** Time spent painting pages, to take out of a `setDocument`. */
let paintMs = 0;
const viewer = createViewer(document.getElementById('viewer')!, {
  document: doc,
  markdown: md,
  paintPage(page, d, canvas, options) {
    const t = performance.now();
    renderPageToCanvas(page, d, canvas, options);
    paintMs += performance.now() - t;
  },
  layers: [{
    id: 'pins',
    paint(_ctx, { pageIndex }) {
      layerPaints.push(pageIndex);
    },
    mount(el, { pageIndex, revision }) {
      mounted.push(pageIndex);
      el.dataset.revision = String(revision);
    },
  }],
});
for (const type of ['selectionchange', 'pagechange', 'render', 'documentchange'] as const) {
  viewer.on(type, (event) => log.push({ type, event: type === 'documentchange' ? { ...event, document: undefined } : event }));
}

/** Lay `markdown` out and show it; the time `setDocument` took, with and
 *  without the painting of the pages. */
async function show(markdown: string, options: Omit<SetDocumentOptions, 'markdown'> & { tapes?: boolean } = {}) {
  const { tapes, ...rest } = options;
  const t0 = performance.now();
  const next = await build(markdown, tapes !== false);
  const layoutMs = performance.now() - t0;
  md = markdown;
  paintMs = 0;
  const t1 = performance.now();
  viewer.setDocument(next, { markdown, ...rest });
  const total = performance.now() - t1;
  return { pages: next.pages.length, layoutMs, setDocumentMs: total, paintMs, withoutPaintMs: total - paintMs };
}

/** Replace `range` of the Markdown by `text` and show the result. */
const edit = (range: TextRange, text: string, options?: Parameters<typeof show>[1]) =>
  show(md.slice(0, range.start) + text + md.slice(range.end), options);

const marks = (list: Annotation[]) => viewer.setAnnotations(list);

/** A Markdown offset inside a line of text about `share` of the way down
 *  page `pageIndex`. */
function offsetOn(pageIndex: number, share = 0.5): number {
  const page = viewer.document.pages[pageIndex]!;
  for (let y = page.height * share; y < page.height; y += 6) {
    const hit = caretAt(viewer.document, pageIndex, page.width / 2, y);
    if (hit) return hit.offset;
  }
  throw new Error(`no text on page ${pageIndex}`);
}
Object.assign(window, { e2e: { viewer, log, mounted, layerPaints, at, edit, show, marks, offsetOn, get md() { return md; }, get pages() { return viewer.document.pages.length; } } });
