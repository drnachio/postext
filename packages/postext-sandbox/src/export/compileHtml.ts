// The Books panel exports a self-contained HTML reader. The installed
// worker takes original chapters and authorized screen assets. The
// checkout comparator can supply chapters that are already laid out.

import { fontNoteWarning, htmlBookFiles, renderHtmlBook, renderHtmlBookVersions, type HtmlBookFontNote, type HtmlBookWarning, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { diagramInkHex } from 'postext/bundle';
import { collectEpubFonts, epubResourceBytes, epubSvgFonts } from '../epub/inputs.js';
import { readerFiles, readerFonts, type ReaderJob } from '../epub/native.js';
import { composeBookMemo } from '../book/compose.js';
import { getBlob } from '../storage/blobStore.js';

/** One version of the page: a variant's name, its label and its chapters
 *  laid out. */
export interface HtmlCompileVersion {
  name: string;
  label: string;
  docs: VDTDocument[];
}

/** The variants in the order the switcher lists them, the one the book is
 *  set to (`conditions.active`, when it names one) first. */
export function htmlVersionOrder(names: readonly string[], active: unknown): string[] {
  return typeof active === 'string' && names.includes(active) ? [active, ...names.filter((n) => n !== active)] : [...names];
}

/** A single version, or a switchable file with the active version first.
 *  Each layout uses the same book, resources and permissions. */
export async function publishHtml(job: Pick<ReaderJob, 'publish' | 'chapters' | 'resources' | 'start' | 'config'> & {
  title: string; language: string; variants: readonly string[];
  onVersion?: (done: number, total: number) => void;
}) {
  const { chapters, resources, start, variants } = job;
  const config = variants.length === 1
    ? { ...job.config, conditions: { ...job.config.conditions, active: variants[0] } }
    : job.config;
  const { fonts, registered, withheld, stoodIn } = await collectEpubFonts(config, undefined, chapters.map(c => c.markdown));
  const warnings = new Set<string>();
  for (const note of [...stoodIn, ...withheld.map(family => ({ family }))]) warnings.add(fontNoteWarning(note).message);
  const resourceBytes = await readerFiles(resources, config, {
    fonts, resourceBytes: epubResourceBytes(), svgFonts: epubSvgFonts(), postersOnly: true,
    onWarning: w => {
      if ('family' in w && w.kind === 'fontWithheld') warnings.add(fontNoteWarning({ family: w.family }).message);
      else if ('family' in w) warnings.add(`Could not embed "${w.family}" in an SVG picture.`);
    },
  });
  const source = {
    chapters: chapters.map(({ id, title }) => ({ id, title, markdown: composeBookMemo(chapters, id).markdown })),
    resources, start,
  };
  let done = 0;
  const { bytes, pages, exportDiagnostics } = await job.publish({
    format: 'html', source, config, resourceBytes, ...readerFonts(config, { fonts }, registered),
    metadata: { title: job.title, language: job.language },
    ...(variants.length > 1 ? { versions: variants } : {}),
  }, { onComposed: () => job.onVersion?.(++done, variants.length || 1) });
  for (const finding of exportDiagnostics) warnings.add(finding.message);
  return { bytes, pages, warnings: [...warnings] };
}

const bytesToBase64 = (bytes: Uint8Array): string => {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
};
const dataUri = (mime: string, content: Uint8Array | string): string =>
  `data:${mime};base64,${bytesToBase64(typeof content === 'string' ? new TextEncoder().encode(content) : content)}`;
const FONT_MIME = { woff2: 'font/woff2', woff: 'font/woff', ttf: 'font/ttf', otf: 'font/otf' } as const;

/** The page, and what the writer could not do as asked, as sentences.
 *  `versions`: one (the book as it is set) or every variant. */
export async function compileHtmlPage(input: {
  versions: readonly HtmlCompileVersion[];
  config: PostextConfig;
  markdowns: readonly string[];
  resources: readonly Resource[];
  title: string;
  lang: string;
}): Promise<{ html: string; warnings: string[] }> {
  const { versions, config, resources } = input;
  // The faces of every version's pages, once.
  const [{ fonts, withheld, stoodIn }, blobs] = await Promise.all([
    collectEpubFonts(config, versions.flatMap((v) => v.docs), input.markdowns),
    readPictures(resources),
  ]);
  const urls = new Map(htmlBookFiles(resources, (id) => blobs.get(id)?.bytes, { inkHex: diagramInkHex(config) })
    .map((f) => [f.fileId, dataUri(typeof f.content === 'string' ? 'image/svg+xml' : blobs.get(f.fileId)!.mime, f.content)] as const));
  const fontNotes: HtmlBookFontNote[] = [...stoodIn.map((s) => ({ family: s.family, standIn: s.standIn })), ...withheld.map((family) => ({ family }))];
  const found: HtmlBookWarning[] = [];
  const options = {
    title: input.title,
    lang: input.lang,
    // One under another: a page to read down, as the HTML tab shows it.
    mode: 'single' as const,
    faces: fonts.map((f) => ({ family: f.family, weight: f.weight, style: f.style, url: dataUri(FONT_MIME[f.format], f.bytes), ...(f.unicodeRange ? { unicodeRange: f.unicodeRange } : {}) })),
    fontNotes,
    pictureUrl: (id: string) => urls.get(id),
    videoPosters: true,
    onWarning: (w: HtmlBookWarning) => found.push(w),
  };
  const html = versions.length > 1
    ? renderHtmlBookVersions(versions, options)
    : renderHtmlBook(versions[0]!.docs, options);
  return { html, warnings: found.map((w) => w.message) };
}

/** The bytes of every picture the resources name, from the blob store. */
async function readPictures(resources: readonly Resource[]): Promise<Map<string, { bytes: Uint8Array; mime: string }>> {
  const ids = new Set<string>();
  for (const r of resources) for (const id of [r.bitmap?.fileId, r.svg?.fileId, r.video?.poster?.fileId]) if (id) ids.add(id);
  const out = new Map<string, { bytes: Uint8Array; mime: string }>();
  await Promise.all([...ids].map(async (id) => {
    const blob = await getBlob(id).catch(() => null);
    if (blob) out.set(id, { bytes: new Uint8Array(blob.bytes), mime: blob.contentType });
  }));
  return out;
}
