// The HTML page of a compiled book (#1526): one self-contained file, the
// pictures and fonts inside as data URIs, written by the command line's
// writer (`renderHtmlBook`). With every version of a book with conditions
// (#1986) the page carries each variant's pages and a switcher, the fonts
// and pictures once (`renderHtmlBookVersions`).

import { htmlBookFiles, renderHtmlBook, renderHtmlBookVersions, type HtmlBookFontNote, type HtmlBookWarning, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { diagramInkHex } from 'postext/bundle';
import { collectEpubFonts } from '../epub/inputs.js';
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
