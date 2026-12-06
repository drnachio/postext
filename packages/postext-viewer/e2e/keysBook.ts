// The chapter the key-to-paint pages write in (#1792): one chapter of a
// showcase book with its pictures and faces, and a layout worker that has
// its fonts.
//   ?book=hongloumeng&chapter=chapters/en/028-chapter.md&locale=en
// A `book` that ends in `.postext` is a bundle file under the site's
// `public` folder (a Cookbook recipe's), and `chapter` its number from 0:
//   ?book=cookbook/magazine-threaded-frames/en/magazine-threaded-frames.postext&chapter=0
import { addFeatureFaces, prepareFonts, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { loadBundleFonts, openBundle, readBundle, registerBundleImages } from 'postext/bundle';
import { createLayoutWorker } from 'postext/worker';

declare const __PRESETS__: string;
export const query = new URLSearchParams(location.search);
const NAMED = query.get('book') ?? 'hongloumeng';
const CHAPTER = query.get('chapter') ?? 'chapters/en/028-chapter.md';
const LOCALE = query.get('locale') ?? 'en';

interface Opened { config: PostextConfig; resources: Resource[]; fonts: Awaited<ReturnType<typeof readBundle>>['fonts']; files: Map<string, Uint8Array>; markdown: string }

/** One chapter of a showcase book's folder, with the pictures it names. */
async function fromFolder(): Promise<Opened> {
  const BOOK = `/@fs${__PRESETS__}/${NAMED}/`;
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
  const read1 = await readBundle(manifest, read, { locale: LOCALE });
  const files = new Map<string, Uint8Array>([
    ...read1.blobs.map((b) => [b.fileId, new Uint8Array(b.bytes)] as [string, Uint8Array]),
    ...read1.fonts.map((f) => [f.fileId, new Uint8Array(f.bytes)] as [string, Uint8Array]),
  ]);
  return { config: read1.config, resources: read1.resources, fonts: read1.fonts, files, markdown: read1.chapters[0]!.markdown };
}

/** A chapter of a bundle file. */
async function fromFile(): Promise<Opened> {
  const r = await fetch(`/@fs${__PRESETS__}/../${NAMED}`);
  if (!r.ok) throw new Error(`${NAMED}: ${r.status}`);
  const opened = await openBundle(await r.arrayBuffer());
  return { config: opened.config, resources: opened.resources, fonts: opened.fonts, files: opened.files, markdown: opened.chapters[Number(CHAPTER) || 0]!.markdown };
}

const bundle = NAMED.endsWith('.postext') ? await fromFile() : await fromFolder();
const files = bundle.files;
export const config: PostextConfig = bundle.config;
export const resources: Resource[] = bundle.resources;
await loadBundleFonts({ fonts: bundle.fonts, config });
await registerBundleImages({ config, resources, files, fonts: bundle.fonts });

export const worker = createLayoutWorker();
const text = bundle.markdown;
/** The chapter's Markdown. */
export const markdown = text;
for (const family of new Set((await prepareFonts({ markdown: text, resources }, config)).missing.map((f) => f.family))) {
  const base = family.split('@')[0];
  addFeatureFaces(document.fonts, family, bundle.fonts.filter((f) => f.family === base).map((f) => ({ source: f.bytes, descriptors: { weight: String(f.weight), style: f.style } })));
}
await worker.prepareFonts!({ markdown: text, resources }, config);


type Block = VDTDocument['blocks'][number];

/** The paragraphs of page `pageIndex` a key can go into, of `minLines`
 *  lines or more: those of its columns that stand in no box and that no
 *  column cuts or, on a composed page (#1824), those its frames hold whole. */
export function wholeParagraphs(doc: VDTDocument, pageIndex: number, minLines = 4): Block[] {
  const page = doc.pages[pageIndex]!;
  const composed = (page as { composed?: unknown }).composed !== undefined;
  const blocks = composed ? page.floats ?? [] : page.columns.flatMap((c) => c.blocks);
  return blocks.filter((block) => {
    if (block.type !== 'paragraph' || block.lines.length < minLines || block.sourceMap === undefined) return false;
    if (composed) return doc.blocks.filter((b) => b.contentIndex === block.contentIndex).length === 1;
    if (block.id.includes('-cont-') || block.containerId) return false;
    return !doc.blocks.some((b) => b.id.startsWith(`${block.id}-cont-`));
  });
}
