// The chapter the key-to-paint pages write in (#1792): one chapter of a
// showcase book with its pictures and faces, and a layout worker that has
// its fonts.
//   ?book=hongloumeng&chapter=chapters/en/028-chapter.md&locale=en
import { addFeatureFaces, prepareFonts, type PostextConfig, type Resource } from 'postext';
import { loadBundleFonts, readBundle, registerBundleImages } from 'postext/bundle';
import { createLayoutWorker } from 'postext/worker';

declare const __PRESETS__: string;
export const query = new URLSearchParams(location.search);
const BOOK = `/@fs${__PRESETS__}/${query.get('book') ?? 'hongloumeng'}/`;
const CHAPTER = query.get('chapter') ?? 'chapters/en/028-chapter.md';
const LOCALE = query.get('locale') ?? 'en';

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
export const config: PostextConfig = bundle.config;
export const resources: Resource[] = bundle.resources;
await loadBundleFonts({ fonts: bundle.fonts, config });
await registerBundleImages({ config, resources, files, fonts: bundle.fonts });

export const worker = createLayoutWorker();
const text = bundle.chapters[0]!.markdown;
/** The chapter's Markdown. */
export const markdown = text;
for (const family of new Set((await prepareFonts({ markdown: text, resources }, config)).missing.map((f) => f.family))) {
  const base = family.split('@')[0];
  addFeatureFaces(document.fonts, family, bundle.fonts.filter((f) => f.family === base).map((f) => ({ source: f.bytes, descriptors: { weight: String(f.weight), style: f.style } })));
}
await worker.prepareFonts!({ markdown: text, resources }, config);

