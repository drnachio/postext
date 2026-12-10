// The photographs SVG pictures carry inside them (#1931).
//
// A figure exported from a drawing program often embeds its photos as
// `data:` URIs at the camera's full size, scaled down by a transform. On
// the page such a photo may print at 1500 ppi: the book weighs gigabytes
// and every preview decodes billions of pixels, until the browser drops
// some. The previews survey each SVG once, as they read it, so that the
// Checks panel can say which figures carry far more pixels than print
// needs.

import { bitmapInfo } from 'postext';

/** A photo an SVG embeds. */
export interface EmbeddedPicture {
  /** Its pixels across and down. */
  pxWidth: number;
  pxHeight: number;
  /** The share of the SVG's width it is drawn across (transforms applied). */
  share: number;
}

/** base64 characters read for a picture's header: a JPEG's size can sit
 *  after a long EXIF block. */
const HEADER_CHARS = [1 << 16, 1 << 20, 1 << 23];

function attr(attrs: string, name: string): string | undefined {
  const m = new RegExp(`(?:^|\\s)${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)')`).exec(attrs);
  return m ? (m[1] ?? m[2]) : undefined;
}

function length(value: string | undefined): number | undefined {
  if (value === undefined) return undefined;
  const n = parseFloat(value);
  return Number.isFinite(n) && n > 0 && !value.trim().endsWith('%') ? n : undefined;
}

/** How much a `transform` attribute scales widths (rotations and moves
 *  leave them alone; a skew is read as its x scale). */
export function transformScale(transform: string | undefined): number {
  if (!transform) return 1;
  let k = 1;
  for (const m of transform.matchAll(/(matrix|scale)\s*\(([^)]*)\)/g)) {
    const n = m[2]!.split(/[\s,]+/).filter(Boolean).map(Number);
    if (m[1] === 'matrix' && n.length === 6) k *= Math.hypot(n[0]!, n[1]!);
    else if (m[1] === 'scale' && n.length >= 1) k *= Math.abs(n[0]!);
  }
  return Number.isFinite(k) && k > 0 ? k : 1;
}

/** A base64 picture's pixel size, read from its first bytes. */
function headerSize(base64: string): { width: number; height: number } | undefined {
  const clean = (s: string) => s.replace(/\s+|&#x?[0-9a-fA-F]+;/g, '');
  for (const chars of HEADER_CHARS) {
    let part = clean(base64.slice(0, chars));
    part = part.slice(0, part.length - (part.length % 4));
    try {
      const bin = atob(part);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const info = bitmapInfo(bytes.buffer);
      if (info && info.width > 0 && info.height > 0) return { width: info.width, height: info.height };
    } catch {
      return undefined;
    }
    if (base64.length <= chars) return undefined;
  }
  return undefined;
}

const TAG = /<(\/?)([a-zA-Z][\w:.-]*)((?:[^>"']|"[^"]*"|'[^']*')*)>/g;

/** The photos `svgText` embeds as PNG or JPEG `data:` URIs, with the share
 *  of the picture's width each is drawn across. Linked files and nested
 *  `<svg>` viewports are not followed. */
export function svgEmbeddedPictures(svgText: string): EmbeddedPicture[] {
  const out: EmbeddedPicture[] = [];
  let rootWidth: number | undefined;
  const scales: number[] = [];
  TAG.lastIndex = 0;
  for (let m = TAG.exec(svgText); m; m = TAG.exec(svgText)) {
    const [, closing, name, rawAttrs] = m;
    if (closing) {
      scales.pop();
      continue;
    }
    const selfClosing = rawAttrs!.trimEnd().endsWith('/');
    const attrs = rawAttrs!;
    const parent = scales.length > 0 ? scales[scales.length - 1]! : 1;
    const local = name === 'svg' && rootWidth === undefined ? 1 : transformScale(attr(attrs, 'transform'));
    if (name === 'svg' && rootWidth === undefined) {
      const viewBox = attr(attrs, 'viewBox')?.trim().split(/[\s,]+/).map(Number);
      rootWidth = viewBox && viewBox.length === 4 && viewBox[2]! > 0 ? viewBox[2] : length(attr(attrs, 'width'));
    } else if (name === 'image') {
      const href = attr(attrs, 'href') ?? attr(attrs, 'xlink:href');
      const data = href ? /^data:image\/(?:png|jpe?g);base64,/i.exec(href) : null;
      if (href && data && rootWidth) {
        const size = headerSize(href.slice(data[0].length));
        if (size) {
          const drawn = (length(attr(attrs, 'width')) ?? size.width) * parent * local;
          out.push({ pxWidth: size.width, pxHeight: size.height, share: drawn / rootWidth });
        }
      }
    }
    if (!selfClosing) scales.push(parent * local);
  }
  return out;
}

/** The survey of each SVG blob read so far, by file id. */
const surveys = new Map<string, readonly EmbeddedPicture[]>();
const listeners = new Set<() => void>();

/** Survey `svgText` under `fileId` unless it already is. */
export function ensureSvgPictures(fileId: string, svgText: string): void {
  if (surveys.has(fileId)) return;
  const found = svgEmbeddedPictures(svgText);
  surveys.set(fileId, found);
  if (found.length > 0) for (const cb of listeners) cb();
}

/** Forget a blob's survey (its bytes were replaced). */
export function dropSvgPictures(fileId: string): void {
  const had = surveys.get(fileId)?.length;
  surveys.delete(fileId);
  if (had) for (const cb of listeners) cb();
}

/** The SVG pictures that embed photos, by file id. */
export function svgPictureSurveys(): ReadonlyMap<string, readonly EmbeddedPicture[]> {
  const out = new Map<string, readonly EmbeddedPicture[]>();
  for (const [fileId, found] of surveys) if (found.length > 0) out.set(fileId, found);
  return out;
}

/** Be told when a survey finds photos or is dropped; returns the
 *  unsubscribe function. */
export function onSvgPicturesChange(cb: () => void): () => void {
  listeners.add(cb);
  return () => {
    listeners.delete(cb);
  };
}
