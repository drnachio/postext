// A picture drawn to pixels for a JATS figure written as PNG or TIFF
// (#1964), in the compile worker: a bitmap decoded there, an SVG drawn by
// the page (a worker cannot decode SVG) and decoded back.

import type { JatsRaster } from 'postext/jats';
import type { SvgRasterizer } from 'postext-pdf';

const MIME: Record<string, string> = { jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', gif: 'image/gif', webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp' };

/** An SVG's size in CSS pixels from its `width`/`height` or `viewBox`. */
export function svgSize(svg: string): { width: number; height: number } | null {
  const tag = /<svg\b[^>]*>/i.exec(svg)?.[0];
  if (!tag) return null;
  const num = (name: string) => {
    const m = new RegExp(`\\s${name}\\s*=\\s*["']\\s*([\\d.]+)(px)?\\s*["']`, 'i').exec(tag);
    return m ? Number(m[1]) : undefined;
  };
  const w = num('width');
  const h = num('height');
  if (w && h) return { width: w, height: h };
  const vb = /\sviewBox\s*=\s*["']\s*[-\d.]+[\s,]+[-\d.]+[\s,]+([\d.]+)[\s,]+([\d.]+)\s*["']/i.exec(tag);
  return vb ? { width: Number(vb[1]), height: Number(vb[2]) } : null;
}

/** `bytes` (of `format`) as RGBA pixels: an SVG at 300 dpi over its CSS
 *  pixels, as print figures are asked for; undefined when it cannot be
 *  decoded here. */
export async function rasterizeFigure(
  bytes: Uint8Array,
  format: string,
  width: number | undefined,
  height: number | undefined,
  rasterizeSvg: SvgRasterizer,
): Promise<JatsRaster | undefined> {
  if (typeof OffscreenCanvas === 'undefined' || typeof createImageBitmap === 'undefined') return undefined;
  const svg = format === 'svg' || format === 'svg+xml';
  let blob: Blob;
  let w: number;
  let h: number;
  if (svg) {
    const text = new TextDecoder().decode(bytes);
    const own = svgSize(text);
    const scale = 300 / 96;
    w = Math.max(1, Math.round((width ?? own?.width ?? 800) * scale));
    h = Math.max(1, Math.round((height ?? own?.height ?? 600) * scale));
    const png = await rasterizeSvg(text, w, h);
    if (!png) return undefined;
    blob = new Blob([png as BlobPart], { type: 'image/png' });
  } else {
    const mime = MIME[format.toLowerCase()];
    if (!mime) return undefined;
    blob = new Blob([bytes as BlobPart], { type: mime });
    w = 0;
    h = 0;
  }
  const image = await createImageBitmap(blob);
  try {
    if (!svg) {
      w = Math.max(1, Math.round(width ?? image.width));
      h = Math.max(1, Math.round(height ?? image.height));
    }
    const canvas = new OffscreenCanvas(w, h);
    const g = canvas.getContext('2d');
    if (!g) return undefined;
    g.drawImage(image, 0, 0, w, h);
    const data = g.getImageData(0, 0, w, h).data;
    return { width: w, height: h, rgba: new Uint8Array(data.buffer, data.byteOffset, data.byteLength) };
  } finally {
    image.close();
  }
}
