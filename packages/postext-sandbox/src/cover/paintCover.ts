// A laid-out cover painted on a canvas, whole or cut to one of its panels
// (the front for the EPUB's cover picture, the spine for Folio). The
// panels are painted on an offscreen canvas where there is one, so the
// Books panel's compiler paints them in its worker as the page does.

import { renderPageToCanvas, type VDTDocument } from 'postext';
import { coverZoneBox, type BuiltCover } from 'postext/production';
import { coverCanvas } from '../covers/renderCover.js';
import { sheetSpace } from './designer/sheetSpace.js';

export type CoverCanvas = OffscreenCanvas | HTMLCanvasElement;

/** The cover's page painted at `scale` of its own pixels. */
export function paintCoverPage(doc: VDTDocument, canvas: CoverCanvas, scale: number): boolean {
  const page = doc.pages[0];
  if (!page) return false;
  // The painter only sizes the canvas and asks it for a 2D context, which
  // an offscreen canvas has as well.
  renderPageToCanvas(page, doc, canvas as HTMLCanvasElement, { scale });
  return true;
}

/** One panel of the cover (`front`, `back`, `spine`, a flap) as a new
 *  canvas whose long side is `longSide` px; null when the sheet has no
 *  such panel or nothing was laid out. */
export function paintCoverZone(built: BuiltCover, doc: VDTDocument, zone: string, longSide: number): CoverCanvas | null {
  const box = coverZoneBox(built, zone, doc);
  if (!box || box.width <= 0 || box.height <= 0) return null;
  const scale = longSide / Math.max(box.width, box.height);
  const whole = coverCanvas();
  const out = coverCanvas();
  if (!whole || !out || !paintCoverPage(doc, whole, scale)) return null;
  out.width = Math.max(1, Math.round(box.width * scale));
  out.height = Math.max(1, Math.round(box.height * scale));
  const g = out.getContext('2d') as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D | null;
  if (!g) return null;
  // On white: a cover without a ground colour is transparent.
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, out.width, out.height);
  g.drawImage(whole, box.x * scale, box.y * scale, box.width * scale, box.height * scale, 0, 0, out.width, out.height);
  // The whole page is let go at once, not left to the collector.
  whole.width = 0;
  whole.height = 0;
  return out;
}

/** The whole cover sheet (bleed and turn-in included, without guides or
 *  crop marks) as a new canvas whose long side is `longSide` px. */
export function paintCoverSheet(built: BuiltCover, doc: VDTDocument, longSide: number): CoverCanvas | null {
  if (built.sheet.width <= 0 || built.sheet.height <= 0) return null;
  const space = sheetSpace(built.sheet, doc);
  const k = longSide / Math.max(built.sheet.width, built.sheet.height);
  const whole = coverCanvas();
  const out = coverCanvas();
  if (!whole || !out || !paintCoverPage(doc, whole, k / space.k)) return null;
  out.width = Math.max(1, Math.round(built.sheet.width * k));
  out.height = Math.max(1, Math.round(built.sheet.height * k));
  const g = out.getContext('2d') as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D | null;
  if (!g) return null;
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, out.width, out.height);
  g.drawImage(whole, -space.viewBox.x * k, -space.viewBox.y * k, out.width, out.height, 0, 0, out.width, out.height);
  whole.width = 0;
  whole.height = 0;
  return out;
}

/** A canvas encoded as JPEG, PNG or WebP bytes. */
export async function canvasImage(canvas: CoverCanvas, mime: 'image/jpeg' | 'image/png' | 'image/webp', quality?: number): Promise<Uint8Array | null> {
  const blob = 'convertToBlob' in canvas
    ? await canvas.convertToBlob({ type: mime, ...(quality !== undefined ? { quality } : {}) }).catch(() => null)
    : await new Promise<Blob | null>((res) => canvas.toBlob(res, mime, quality));
  return blob ? new Uint8Array(await blob.arrayBuffer()) : null;
}

/** A canvas as JPEG bytes. */
export async function canvasJpeg(canvas: CoverCanvas, quality = 0.9): Promise<Uint8Array | null> {
  return canvasImage(canvas, 'image/jpeg', quality);
}
