// The files of the article's figures (#1964): each picture written once,
// in the format the settings ask (PNG and TIFF drawn by the host's
// rasteriser when the book keeps another format), under a name made from
// its XML id.

import type { Resource } from '../../types.js';
import type { JatsAsset, JatsDocumentOptions, JatsFigureFormat, JatsWarningCode } from '../types.js';
import { encodePng, encodeTiff } from './encode.js';

const MEDIA: Record<string, string> = {
  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp',
  svg: 'image/svg+xml', tif: 'image/tiff', tiff: 'image/tiff', psd: 'image/vnd.adobe.photoshop', avif: 'image/avif', bmp: 'image/bmp',
};

const EXT: Record<string, string> = { jpeg: 'jpg', tiff: 'tif', 'svg+xml': 'svg' };

export const mediaTypeOf = (ext: string): string => MEDIA[ext.toLowerCase()] ?? 'application/octet-stream';
const extOf = (format: string): string => EXT[format.toLowerCase()] ?? format.toLowerCase();

/** The figures' files, by resource id. */
export interface FigureFiles {
  get(resourceId: string): JatsAsset | undefined;
  all(): JatsAsset[];
}

interface Prepare {
  resources: ReadonlyMap<string, Resource>;
  ids: Iterable<string>;
  xmlId: (resourceId: string) => string;
  format: JatsFigureFormat;
  assetDir: string;
  bytes?: JatsDocumentOptions['resourceBytes'];
  rasterize?: JatsDocumentOptions['rasterize'];
  warn: (code: JatsWarningCode, message: string, path?: string) => void;
}

/** The file a picture resource holds: its bytes and format. */
function source(r: Resource, p: Prepare): { bytes: Uint8Array; format: string } | undefined {
  if (r.kind === 'bitmap' && r.bitmap) {
    // A TIFF kept for print is the file asked for as TIFF.
    if (p.format === 'tiff' && r.bitmap.printFileId && r.bitmap.printFormat === 'tiff') {
      const bytes = p.bytes?.(r.bitmap.printFileId);
      if (bytes) return { bytes, format: 'tiff' };
    }
    const bytes = p.bytes?.(r.bitmap.fileId);
    return bytes ? { bytes, format: r.bitmap.format.replace(/^image\//, '') } : undefined;
  }
  if (r.kind === 'svg' && r.svg) {
    const bytes = p.bytes?.(r.svg.fileId);
    return bytes ? { bytes, format: 'svg' } : undefined;
  }
  return undefined;
}

export async function prepareFigureFiles(p: Prepare): Promise<FigureFiles> {
  const out = new Map<string, JatsAsset>();
  const dir = p.assetDir && !p.assetDir.endsWith('/') ? `${p.assetDir}/` : p.assetDir;
  for (const id of p.ids) {
    const r = p.resources.get(id);
    if (!r || (r.kind !== 'bitmap' && r.kind !== 'svg') || out.has(id)) continue;
    const src = source(r, p);
    if (!src) {
      p.warn('figureMissing', `The file of the picture "${id}" is not in the book: the figure has no graphic`, id);
      continue;
    }
    let bytes = src.bytes;
    let ext = extOf(src.format);
    const want = p.format === 'original' ? undefined : p.format === 'tiff' ? 'tif' : 'png';
    if (want && ext !== want && !(want === 'tif' && ext === 'tiff')) {
      const w = r.bitmap?.width ?? r.svg?.width;
      const h = r.bitmap?.height ?? r.svg?.height;
      const raster = p.rasterize ? await p.rasterize(src.bytes, src.format, w, h).catch(() => undefined) : undefined;
      if (raster) {
        bytes = want === 'png' ? encodePng(raster) : encodeTiff(raster);
        ext = want;
      } else {
        p.warn('figureFormatKept', `The picture "${id}" could not be drawn as ${want.toUpperCase()}: it is kept as ${ext.toUpperCase()}`, id);
      }
    }
    out.set(id, { path: `${dir}${p.xmlId(id)}.${ext}`, bytes, mediaType: mediaTypeOf(ext), resourceId: id });
  }
  return { get: (id) => out.get(id), all: () => [...out.values()] };
}
