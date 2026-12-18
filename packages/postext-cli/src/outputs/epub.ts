// EPUB 3 (postext-epub): fixed-layout pages as printed, or reflowable text
// styled from the same configuration. The package metadata comes from the
// first chapter's front matter, as in the Sandbox.

import { readFileSync } from 'node:fs';
import { createCanvas, loadImage } from '@napi-rs/canvas';
import { applySingleInkToSvg, extractFrontmatter, exerciseAnswerKey, fontNoteWarning, KDP_MARKETPLACES, redistributableFaces, screenSvgColors, type DocumentMetadata, type EpubDeliveryConfig, type EpubImagesConfig, type KdpMarketplace } from 'postext';
import { diagramInkHex, mimeForFile } from 'postext/bundle';
import { renderToEpub, type EpubCover, type EpubFontFile, type EpubImageEncoder, type EpubWarning, type EpubWeightReport, type RenderToEpubOptions } from 'postext-epub';
import { sourceDate } from '../ci/sourceDate';
import { epubMetadataOf } from '../../../postext-sandbox/src/epub/metadata';
import { Options, UsageError } from '../args';
import { measuredWeight, type FontSet } from '../fonts';
import type { Book } from '../input';
import { byteLength, writeOut } from '../io';
import type { Layout } from '../layout';
import { formatBytes, Reporter, style } from '../log';
import { encode } from './images';
import { layOutCover, paintCover } from './printCover';

const COVER_TYPES: Record<string, EpubCover['mediaType']> = {
  'image/jpeg': 'image/jpeg',
  'image/png': 'image/png',
  'image/webp': 'image/webp',
  'image/svg+xml': 'image/svg+xml',
};

/** Long side of the front cover an EPUB carries, px. */
export const EPUB_COVER_LONG_SIDE = 1600;

/** The front of the book's print cover (#1668), when it has a print
 *  version: its first, as `postext cover` lays it out. Undefined, with a
 *  note, when it cannot be laid out or painted. */
async function printedFront(book: Book, layout: Layout, fonts: FontSet, reporter: Reporter): Promise<EpubCover | undefined> {
  if (!book.config.production?.versions?.length) return undefined;
  try {
    // The print sheet's own warnings (signatures, the spine's limits) are
    // `postext cover`'s business, not the EPUB's.
    const quiet = new Reporter('quiet', true);
    const laid = await layOutCover(book, layout, fonts, new Options({}), quiet);
    const front = laid.built.sheet.zones.find((z) => z.name === 'front');
    if (!front) return undefined;
    const dpi = (EPUB_COVER_LONG_SIDE * 25.4) / Math.max(front.rect.width, front.rect.height);
    const options = { format: 'jpeg' as const, dpi, quality: 90, printPreview: false };
    const bytes = await encode(await paintCover(laid, 'front', options, quiet), options);
    return { bytes, mediaType: 'image/jpeg' };
  } catch (err) {
    reporter.warn({ kind: 'epub.cover', severity: 'info', message: `the print cover was not painted: ${(err as Error).message}` });
    return undefined;
  }
}

/** The EPUB's cover: `--cover`, else the front of the print cover, else
 *  the book's thumbnail. */
async function coverOf(book: Book, layout: Layout, fonts: FontSet, opts: Options, reporter: Reporter): Promise<EpubCover | undefined> {
  const path = opts.string('cover');
  if (path) {
    const mediaType = COVER_TYPES[mimeForFile(path)];
    if (mediaType) return { bytes: new Uint8Array(readFileSync(path)), mediaType };
    return undefined;
  }
  const front = await printedFront(book, layout, fonts, reporter);
  if (front) return front;
  if (!book.thumbnail) return undefined;
  const bytes = book.files.get(book.thumbnail);
  const mediaType = COVER_TYPES[mimeForFile(book.thumbnail)];
  return bytes && mediaType ? { bytes, mediaType } : undefined;
}

function epubWarningMessage(w: EpubWarning): string {
  switch (w.kind) {
    case 'missingFont':
      return `no face of "${w.family}"${w.weight !== undefined ? ` ${w.weight}` : ''}${w.style === 'italic' ? ' italic' : ''} to embed; readers fall back`;
    case 'missingImage':
      return `no bytes for picture ${w.fileId}`;
    case 'svgFontUnavailable':
      return `no face of "${w.family}" ${w.weight}${w.style === 'italic' ? ' italic' : ''} to embed in picture ${w.fileId}; its text falls back`;
    case 'svgFontsTooLarge':
      return `the faces picture ${w.fileId} names take ${w.bytes} bytes, over the ${w.maxBytes} cap; none was embedded in it`;
    case 'fontWithheld':
      return `"${w.family}" is not redistributable and was left out${w.fileId ? ` of picture ${w.fileId}` : ''}; readers fall back`;
    case 'unsupported':
      return w.detail;
    case 'imagesNotOptimized':
      return 'pictures were to be made lighter, but there is no picture encoder: they went in as they are';
    case 'epubWeight':
      return `the EPUB weighs ${w.megabytes.toFixed(2)} MB, over the ${w.limit} MB set in epubGeneration.delivery.warnAboveMb`;
  }
}

/** Pictures decoded, scaled and encoded on Skia, as the browser does on
 *  a canvas (#1882). `auto` writes JPEG, or PNG when a pixel is not
 *  opaque. */
export const skiaImageEncoder: EpubImageEncoder = async (picture, request) => {
  const image = await loadImage(Buffer.from(picture.bytes));
  const long = Math.max(image.width, image.height);
  const scale = request.maxLongSide > 0 && long > request.maxLongSide ? request.maxLongSide / long : 1;
  const width = Math.max(1, Math.round(image.width * scale));
  const height = Math.max(1, Math.round(image.height * scale));
  const canvas = createCanvas(width, height);
  const ctx = canvas.getContext('2d');
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(image, 0, 0, width, height);
  let to = request.to;
  if (to === 'auto') {
    const data = ctx.getImageData(0, 0, width, height).data;
    let alpha = false;
    for (let i = 3; i < data.length && !alpha; i += 4) alpha = data[i]! < 255;
    to = alpha ? 'image/png' : 'image/jpeg';
  }
  const bytes = to === 'image/png' ? await canvas.encode('png') : to === 'image/webp' ? await canvas.encode('webp', request.quality) : await canvas.encode('jpeg', request.quality);
  return { bytes: new Uint8Array(bytes), mediaType: to };
};

/** `epubGeneration.images` with the command line's flags over it. */
export function epubImagesOf(book: Book, opts: Options): EpubImagesConfig | undefined {
  const images: EpubImagesConfig = { ...book.config.epubGeneration?.images };
  const optimize = opts.flag('optimize-images');
  if (optimize !== undefined) images.optimize = optimize;
  const side = opts.number('max-image-side');
  if (side !== undefined) images.maxLongSide = side;
  const quality = opts.number('image-quality');
  if (quality !== undefined) images.quality = quality;
  const webp = opts.flag('convert-webp');
  if (webp !== undefined) images.convertWebp = webp;
  return Object.keys(images).length > 0 ? images : undefined;
}

/** `epubGeneration.delivery` with `--marketplace` over it. */
export function epubDeliveryOf(book: Book, opts: Options): EpubDeliveryConfig | undefined {
  const delivery: EpubDeliveryConfig = { ...book.config.epubGeneration?.delivery };
  const marketplace = opts.string('marketplace');
  if (marketplace !== undefined) {
    if (!(KDP_MARKETPLACES as string[]).includes(marketplace)) throw new UsageError(`--marketplace: "${marketplace}" is none of ${KDP_MARKETPLACES.join(', ')}`);
    delivery.marketplace = marketplace as KdpMarketplace;
  }
  return Object.keys(delivery).length > 0 ? delivery : undefined;
}

const money = (v: number, currency: string): string => `${currency} ${v.toFixed(2)}`;

/** The weight report as lines for the terminal. */
export function weightReportLines(report: EpubWeightReport): string[] {
  const d = report.delivery;
  const lines = [
    `${style.bold('EPUB weight')} ${formatBytes(report.totalBytes)} in ${report.fileCount} files` +
      ` (pictures ${formatBytes(report.byKind.image)}, fonts ${formatBytes(report.byKind.font)}, text ${formatBytes(report.byKind.text + report.byKind.style)})`,
  ];
  if (report.images.changed > 0) {
    lines.push(`  ${report.images.changed} pictures made lighter, ${formatBytes(report.images.savedBytes)} saved` +
      (report.images.converted > 0 ? `, ${report.images.converted} written as JPEG/PNG` : ''));
  }
  lines.push(`  delivery on amazon.${d.marketplace}: ${d.megabytes.toFixed(2)} MB × ${money(d.ratePerMb, d.currency)}/MB = ${style.bold(money(d.fee, d.currency))} per sale`);
  for (const row of d.rows) {
    lines.push(`    at ${money(row.listPrice, d.currency)}: royalty ${money(row.royalty, d.currency)} (${money(row.royaltyWithoutFee - row.royalty, d.currency)} lost to delivery)`);
  }
  lines.push('  heaviest files:');
  for (const f of report.heaviest) lines.push(`    ${formatBytes(f.bytes).padStart(9)}  ${f.path}`);
  return lines;
}

/** The book's front matter: its first chapter's, also when --chapters
 *  leaves that chapter out, so a part of the book keeps the whole book's
 *  title and identifier (#2414). */
export function bookFrontMatter(book: Book, layout: Layout): DocumentMetadata {
  const first = book.chapters[0];
  if (first && layout.chapters[0] !== first) return extractFrontmatter(first.markdown).metadata;
  return layout.docs[0]?.metadata ?? {};
}

export async function writeEpub(book: Book, layout: Layout, fonts: FontSet, opts: Options, reporter: Reporter, out: string): Promise<void> {
  const layoutKind = opts.choice('layout', ['fixed', 'reflowable'] as const) ?? 'fixed';
  // A family the book may not hand on: its own files stay out, and the
  // open family it names as its fallback goes in under its name (#993).
  const { faces, notes } = await redistributableFaces(fonts.usedFaces(), book.config.customFonts, (family) => fonts.exportStandIn(family));
  for (const note of notes) reporter.warn(fontNoteWarning(note, 'EPUB'));
  const epubFonts: EpubFontFile[] = faces.map((f) => ({ family: f.family, weight: measuredWeight(f), style: f.style, bytes: f.bytes, format: f.format }));
  const inkHex = diagramInkHex(book.config);
  const svgOf = new Set(book.resources.filter((r) => r.kind === 'svg').map((r) => r.svg?.fileId));
  const metadata = epubMetadataOf(bookFrontMatter(book, layout), book.config, { kind: 'preset', id: book.id, locale: book.locale, name: book.name, ...(book.identifier ? { identifier: book.identifier } : {}) }, book.locale);
  // `--identifier` names the book whatever its text says (#2414).
  const identifier = opts.string('identifier')?.trim();
  if (identifier) metadata.identifier = identifier;
  // A reproducible build's date (#1963).
  const modified = sourceDate();
  if (modified) metadata.modified = modified;
  const cover = await coverOf(book, layout, fonts, opts, reporter);
  const images = epubImagesOf(book, opts);
  const delivery = epubDeliveryOf(book, opts);
  let report: EpubWeightReport | undefined;
  const options: RenderToEpubOptions = {
    layout: layoutKind,
    metadata,
    fonts: epubFonts,
    resourceBytes: (fileId) => {
      const bytes = book.files.get(fileId);
      if (!bytes) return undefined;
      if (svgOf.has(fileId)) {
        // A spot ink named in a paint is the print PDF's: here, the colour.
        const text = new TextDecoder().decode(bytes);
        const svg = screenSvgColors(text);
        if (inkHex) return { bytes: new TextEncoder().encode(applySingleInkToSvg(svg, inkHex)), mediaType: 'image/svg+xml' };
        if (svg !== text) return { bytes: new TextEncoder().encode(svg), mediaType: 'image/svg+xml' };
      }
      return { bytes, mediaType: mimeForFile(fileId) };
    },
    ...(cover ? { cover } : {}),
    ...(images ? { images } : {}),
    ...(delivery ? { delivery } : {}),
    imageEncoder: skiaImageEncoder,
    onReport: (r) => { report = r; },
    onWarning: (w) => reporter.warn({
      kind: `epub.${w.kind}`,
      severity: 'warning',
      message: epubWarningMessage(w),
    }),
  };
  const bytes = await reporter.time('epub', () => renderToEpub(layout.docs, options));
  await writeOut(out, bytes);
  reporter.output({ kind: 'epub', path: out, bytes: byteLength(bytes), pages: layout.pageCount, ...(report ? { report } : {}) });
  if (report && (delivery?.report ?? true)) for (const line of weightReportLines(report)) reporter.info(line);
  const keyPath = opts.string('answer-key');
  if (keyPath) {
    const keyJson = JSON.stringify(exerciseAnswerKey(layout.docs), null, 2) + '\n';
    await writeOut(keyPath, keyJson);
    reporter.output({ kind: 'answer-key', path: keyPath, bytes: byteLength(keyJson) });
  }
}
