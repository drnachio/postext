import { buildFixedPublication } from './fixed/index.js';
import { buildReflowablePublication } from './reflowable/index.js';
import { packEpub } from './package/pack.js';
import { canvasImageEncoder, hasCanvasCodec, optimizedCover, optimizingResourceBytes, type EpubImageChange } from './shared/images.js';
import { epubWeightReport } from './shared/weight.js';
import { resolveEpubImagesConfig, type VDTDocument } from 'postext';
import type { EpubSource, RenderToEpubOptions } from './types.js';

/** The options with pictures made lighter as `epubGeneration.images` (or
 *  `options.images`) asks, and the changes they record. */
async function withLighterPictures(
  docs: EpubSource,
  options: RenderToEpubOptions,
  changes: EpubImageChange[],
): Promise<RenderToEpubOptions> {
  const images = { ...docs[0]?.config?.epubGeneration?.images, ...options.images };
  const resolved = resolveEpubImagesConfig(images);
  if (!resolved.optimize && !resolved.convertWebp) return options;
  const encode = options.imageEncoder ?? (hasCanvasCodec() ? canvasImageEncoder : undefined);
  if (!encode) {
    options.onWarning?.({ kind: 'imagesNotOptimized', count: 0 });
    return options;
  }
  const record = (c: EpubImageChange) => changes.push(c);
  return {
    ...options,
    ...(options.resourceBytes ? { resourceBytes: optimizingResourceBytes(options.resourceBytes, images, encode, record) } : {}),
    ...(options.cover ? { cover: await optimizedCover(options.cover, images, encode, record) } : {}),
  };
}

/**
 * Write a laid-out book as an EPUB 3 file, entirely in memory (browser or
 * Node). `input` is the book's print documents, one per chapter in order —
 * the chain `renderToPdf` takes — or one document, as `renderToPdf` takes
 * it too. `layout: 'fixed'` reproduces every printed page
 * (pre-paginated); `'reflowable'` writes semantic XHTML whose text
 * reflows to the reader's screen. Pictures are made lighter as
 * `epubGeneration.images` asks (#1882), and `onReport` gets the file's
 * weight and delivery fee.
 */
export async function renderToEpub(input: EpubSource | VDTDocument, options: RenderToEpubOptions): Promise<Uint8Array> {
  const docs: EpubSource = Array.isArray(input) ? input : [input as VDTDocument];
  if (docs.length === 0) throw new Error('renderToEpub: no documents');
  const changes: EpubImageChange[] = [];
  const opts = await withLighterPictures(docs, options, changes);
  const publication = opts.layout === 'fixed'
    ? await buildFixedPublication(docs, opts)
    : await buildReflowablePublication(docs, opts);
  opts.signal?.throwIfAborted();
  opts.onProgress?.({ phase: 'package', done: 0, total: 1 });
  const bytes = packEpub(publication);
  opts.onProgress?.({ phase: 'package', done: 1, total: 1 });
  const delivery = { ...docs[0]?.config?.epubGeneration?.delivery, ...options.delivery };
  if (options.onReport || (delivery.warnAboveMb ?? 0) > 0) {
    const report = epubWeightReport(bytes, delivery, changes);
    if (report.overLimit) options.onWarning?.({ kind: 'epubWeight', megabytes: report.delivery.megabytes, limit: delivery.warnAboveMb! });
    options.onReport?.(report);
  }
  return bytes;
}

export { packEpub } from './package/pack.js';
export { canvasImageEncoder, hasCanvasCodec, MIN_COVER_LONG_SIDE } from './shared/images.js';
export type { EpubImageChange } from './shared/images.js';
export { epubWeightReport, zipEntries, epubFileKind } from './shared/weight.js';
export { readEpub, resolveHref, dirOf } from './package/read.js';
export { bookIdentifier, epubFontProvider } from './shared/assets.js';
export { uuidV5 } from './shared/uuid.js';
export { buildFixedPublication } from './fixed/index.js';
export { buildReflowablePublication } from './reflowable/index.js';
export { epubReadingOrderIssues, type EpubReadingOrderIssue, type EpubReadingOrderOptions } from './check/readingOrder.js';
export type {
  EpubLayout,
  EpubMetadata,
  EpubFontFile,
  EpubSvgFontOptions,
  EpubResourceBytes,
  EpubCover,
  EpubProgress,
  EpubWarning,
  EpubImageEncoder,
  EpubImageEncodeRequest,
  EpubFileKind,
  EpubWeightEntry,
  EpubWeightReport,
  RenderToEpubOptions,
  EpubSource,
  EpubItem,
  EpubSpineEntry,
  EpubNavPoint,
  EpubPageTarget,
  EpubLandmark,
  EpubNavList,
  EpubAccessibility,
  EpubPublication,
  ReadEpubResult,
} from './types.js';
