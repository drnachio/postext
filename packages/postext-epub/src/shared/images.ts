// Pictures made lighter for the EPUB (#1882): scaled down to a longest
// side and re-encoded, WebP written as JPEG or PNG for stores that take no
// WebP. The host decodes and encodes (a canvas in the browser, Skia in the
// CLI); this module decides what to ask for and keeps the original bytes
// whenever the new ones would weigh more.

import { resolveEpubImagesConfig, type EpubImagesConfig } from 'postext';
import type { EpubCover, EpubImageEncoder, EpubImageEncodeRequest, EpubResourceBytes } from '../types.js';
import { sniffImageType } from './media.js';

/** One picture the optimiser looked at. */
export interface EpubImageChange {
  /** The picture's `fileId`, or `'cover'`. */
  fileId: string;
  before: number;
  after: number;
  fromType: string;
  toType: string;
}

/** Longest side a cover keeps however low `maxLongSide` is: the size KDP
 *  asks of an ebook cover. */
export const MIN_COVER_LONG_SIDE = 2560;

const RASTER = new Set(['image/jpeg', 'image/png', 'image/webp']);

/** A raster picture made lighter, or undefined to keep it as it is. */
async function lighter(
  payload: { bytes: Uint8Array; mediaType: string },
  images: Required<EpubImagesConfig>,
  encode: EpubImageEncoder,
  minLongSide = 0,
): Promise<{ bytes: Uint8Array; mediaType: string } | undefined> {
  const mediaType = sniffImageType(payload.bytes) ?? payload.mediaType;
  if (!RASTER.has(mediaType)) return undefined;
  const convert = mediaType === 'image/webp' && images.convertWebp;
  if (!images.optimize && !convert) return undefined;
  const request: EpubImageEncodeRequest = {
    maxLongSide: images.optimize && images.maxLongSide > 0 ? Math.max(images.maxLongSide, minLongSide) : 0,
    quality: images.quality,
    to: convert ? 'auto' : mediaType === 'image/webp' ? 'image/webp' : mediaType as 'image/jpeg' | 'image/png',
  };
  let out: { bytes: Uint8Array; mediaType: string } | undefined;
  try {
    out = await encode({ bytes: payload.bytes, mediaType }, request);
  } catch {
    out = undefined;
  }
  if (!out || out.bytes.length === 0) return undefined;
  const outType = sniffImageType(out.bytes) ?? out.mediaType;
  if (!RASTER.has(outType)) return undefined;
  // A conversion stands whatever it weighs; a re-encoding only when lighter.
  if (!convert && out.bytes.length >= payload.bytes.length) return undefined;
  return { bytes: out.bytes, mediaType: outType };
}

/** `resourceBytes` with its raster pictures made lighter as `images` asks;
 *  each change goes to `onChange`. */
export function optimizingResourceBytes(
  resourceBytes: EpubResourceBytes,
  images: EpubImagesConfig | undefined,
  encode: EpubImageEncoder,
  onChange: (change: EpubImageChange) => void,
): EpubResourceBytes {
  const resolved = resolveEpubImagesConfig(images);
  return async (fileId) => {
    const payload = await resourceBytes(fileId);
    if (!payload || payload.bytes.length === 0) return payload;
    const out = await lighter(payload, resolved, encode);
    if (!out) return payload;
    onChange({ fileId, before: payload.bytes.length, after: out.bytes.length, fromType: sniffImageType(payload.bytes) ?? payload.mediaType, toType: out.mediaType });
    return out;
  };
}

/** The cover made lighter as `images` asks, never below
 *  {@link MIN_COVER_LONG_SIDE} on its longest side. */
export async function optimizedCover(
  cover: EpubCover,
  images: EpubImagesConfig | undefined,
  encode: EpubImageEncoder,
  onChange: (change: EpubImageChange) => void,
): Promise<EpubCover> {
  const out = await lighter(cover, resolveEpubImagesConfig(images), encode, MIN_COVER_LONG_SIDE);
  if (!out) return cover;
  onChange({ fileId: 'cover', before: cover.bytes.length, after: out.bytes.length, fromType: cover.mediaType, toType: out.mediaType });
  return { ...cover, bytes: out.bytes, mediaType: out.mediaType as EpubCover['mediaType'] };
}

/** Whether the realm can decode and encode pictures on a canvas (a
 *  browser page or worker). */
export function hasCanvasCodec(): boolean {
  return typeof OffscreenCanvas !== 'undefined' && typeof createImageBitmap !== 'undefined'
    && typeof (OffscreenCanvas.prototype as { convertToBlob?: unknown }).convertToBlob === 'function';
}

/** Whether any pixel of `data` (RGBA) is not fully opaque. */
function hasAlpha(data: Uint8ClampedArray): boolean {
  for (let i = 3; i < data.length; i += 4) if (data[i]! < 255) return true;
  return false;
}

/** The picture encoder of a browser page or worker: `createImageBitmap`
 *  decodes, an `OffscreenCanvas` scales and encodes. `'auto'` writes JPEG,
 *  or PNG when the picture has transparency. */
export const canvasImageEncoder: EpubImageEncoder = async (picture, request) => {
  const bitmap = await createImageBitmap(new Blob([picture.bytes as BlobPart], { type: picture.mediaType }));
  try {
    const long = Math.max(bitmap.width, bitmap.height);
    const scale = request.maxLongSide > 0 && long > request.maxLongSide ? request.maxLongSide / long : 1;
    const width = Math.max(1, Math.round(bitmap.width * scale));
    const height = Math.max(1, Math.round(bitmap.height * scale));
    const canvas = new OffscreenCanvas(width, height);
    const ctx = canvas.getContext('2d');
    if (!ctx) return undefined;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bitmap, 0, 0, width, height);
    let type: string = request.to;
    if (request.to === 'auto') type = hasAlpha(ctx.getImageData(0, 0, width, height).data) ? 'image/png' : 'image/jpeg';
    const blob = await canvas.convertToBlob({ type, quality: request.quality / 100 });
    return { bytes: new Uint8Array(await blob.arrayBuffer()), mediaType: blob.type || type };
  } finally {
    bitmap.close();
  }
};
