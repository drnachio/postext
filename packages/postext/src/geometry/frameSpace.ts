/**
 * The coordinates the geometry reads text in (#1761): a composed frame's
 * blocks keep the frame's own coordinates (its text scale, #858, and its
 * turn, #910), put on the page's flow by the frame's matrix; a comic
 * balloon keeps its own, put on the sheet by its turn and lean.
 */
import { frameClips, frameContentRect, frameMatrix, frameOfBlock } from '../composed/paint.js';
import { comicBalloonMatrix } from '../comics/paint.js';
import type { VDTComicBalloon, VDTComposedPage, VDTPage, VDTPoint } from '../vdt.js';

/** A 2D affine matrix `[a b c d e f]` (canvas `transform` order, y down). */
export type FrameAffine = [number, number, number, number, number, number];

/** A point in px. */
export interface FramePoint {
  x: number;
  y: number;
}

/** A page, or anything that carries a composed page. */
export type ComposedPageLike = Pick<VDTPage, 'composed'> | { composed?: VDTComposedPage };

/** The matrix that puts the blocks of the frame holding block `blockId`
 *  on the page's flow (`frameMatrix`), null when the block is in no frame
 *  or its frame is upright at full size. */
export function blockFrameMatrix(page: ComposedPageLike | null | undefined, blockId: string): FrameAffine | null {
  const composed = page?.composed;
  if (!composed || composed.frames.length === 0) return null;
  const frame = frameOfBlock(composed, blockId);
  return (frame && (frameMatrix(frame) as FrameAffine | undefined)) ?? null;
}

/** Whether a point in a frame block's own coordinates (see
 *  {@link intoBlockSpace}) is painted: false past the foot of a frame
 *  whose content overflows its box, where the backends clip it. */
export function blockPointShown(page: ComposedPageLike | null | undefined, blockId: string, p: FramePoint): boolean {
  const composed = page?.composed;
  if (!composed || composed.frames.length === 0) return true;
  const frame = frameOfBlock(composed, blockId);
  if (!frame || !frameClips(frame)) return true;
  const r = frameContentRect(frame);
  return p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
}

/** A point of the page's flow in the blocks' own coordinates of a frame
 *  whose matrix is `m` (the inverse of {@link blockFrameMatrix}); the
 *  point itself when `m` is null. */
export function intoBlockSpace(m: FrameAffine | null, x: number, y: number): FramePoint {
  if (!m) return { x, y };
  const [a, b, c, d, e, f] = m;
  const det = a * d - b * c;
  if (!det) return { x, y };
  const dx = x - e;
  const dy = y - f;
  return { x: (d * dx - c * dy) / det, y: (-b * dx + a * dy) / det };
}

/** A point of a frame's blocks on the page's flow (through `m`, as painted). */
export function fromBlockSpace(m: FrameAffine | null, x: number, y: number): FramePoint {
  if (!m) return { x, y };
  return { x: m[0] * x + m[2] * y + m[4], y: m[1] * x + m[3] * y + m[5] };
}

/** A sheet point in a balloon's own frame (the inverse of its turn and lean). */
export function toBalloonFrame(b: Pick<VDTComicBalloon, 'bbox' | 'rotate' | 'skew'>, p: VDTPoint): VDTPoint {
  const m = comicBalloonMatrix(b);
  if (!m) return p;
  const [a, bb, c, d, e, f] = m;
  const det = a * d - bb * c;
  const x = p.x - e;
  const y = p.y - f;
  return { x: (d * x - c * y) / det, y: (-bb * x + a * y) / det };
}

/** A point of a balloon's own frame on the sheet. */
export function fromBalloonFrame(b: Pick<VDTComicBalloon, 'bbox' | 'rotate' | 'skew'>, p: VDTPoint): VDTPoint {
  const m = comicBalloonMatrix(b);
  return m ? { x: m[0] * p.x + m[2] * p.y + m[4], y: m[1] * p.x + m[3] * p.y + m[5] } : p;
}
