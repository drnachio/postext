// The proof PNG (#1776): the whole sheet, bleed and turn-in included, at
// 300 DPI with the guides that are on painted over it, as a platform's
// cover calculator gives its template.

import type { VDTDocument } from 'postext';
import type { BuiltCover } from 'postext/production';
import { coverCanvas } from '../covers/renderCover.js';
import { coverGuideShapes, paintGuides, shownFamilies, type GuidesState } from './coverGuides.js';
import { sheetSpace } from './designer/sheetSpace.js';
import { paintCoverPage, type CoverCanvas } from './paintCover.js';

export const PROOF_DPI = 300;

export function paintCoverProof(built: BuiltCover, doc: VDTDocument, families: GuidesState['families'], dpi = PROOF_DPI): CoverCanvas | null {
  const space = sheetSpace(built.sheet, doc);
  const k = dpi / 25.4;
  const whole = coverCanvas();
  const out = coverCanvas();
  if (!whole || !out || !paintCoverPage(doc, whole, k / space.k)) return null;
  out.width = Math.max(1, Math.round(built.sheet.width * k));
  out.height = Math.max(1, Math.round(built.sheet.height * k));
  const g = out.getContext('2d') as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D | null;
  if (!g) return null;
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, out.width, out.height);
  // The page has the marks' room round the sheet: cut it off.
  g.drawImage(whole, -space.viewBox.x * k, -space.viewBox.y * k, out.width, out.height, 0, 0, out.width, out.height);
  whole.width = 0;
  whole.height = 0;
  paintGuides(g, coverGuideShapes(built, shownFamilies(families)), k);
  return out;
}

/** A canvas as PNG bytes. */
export async function canvasPng(canvas: CoverCanvas): Promise<Uint8Array | null> {
  const blob = 'convertToBlob' in canvas
    ? await canvas.convertToBlob({ type: 'image/png' }).catch(() => null)
    : await new Promise<Blob | null>((res) => canvas.toBlob(res, 'image/png'));
  return blob ? new Uint8Array(await blob.arrayBuffer()) : null;
}
