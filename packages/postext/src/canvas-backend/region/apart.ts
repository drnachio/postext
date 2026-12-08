// Areas of a page painted apart (#1870): the page painted whole on a
// scratch canvas of the bitmap's size, with no clip, and the areas copied
// onto the page by whole pixels.
//
// Painted in place, under a clip, an area does not always get the pixels
// a whole painting gives it. In Chrome a clip leaves out a line of text
// whose bounds end short of it although its antialiased ink reaches its
// first row (the foot of a "g" just above an area painted alone); a clip
// of several rectangles antialiases some edges a shade differently (the
// end of a rule, an italic descender); and a large picture is drawn by
// what the bounds of the clip and of the canvas leave in view, so its
// edges may take another shade. A painting shifted on its canvas, even by
// whole pixels, rounds a few edges to the next shade too, and so does one
// that leaves out lines far from the area: the corner pixel of a rule
// painted after them takes a level more or less. Painted whole, unclipped
// and unshifted, the scratch canvas holds the whole painting's pixels.
import type { BoundingBox } from '../../vdt.js';
import { restoreContext, saveContext, setNewState } from '../contextState.js';

type Scratch = HTMLCanvasElement | OffscreenCanvas;

/** One scratch canvas per document, of the size of the last bitmap. */
const scratches = new WeakMap<object, Scratch>();
let offscreen: OffscreenCanvas | undefined;

/** A scratch canvas beside `canvas`; undefined where none can be made (a
 *  canvas of no document, with no `OffscreenCanvas`). */
function scratchFor(canvas: HTMLCanvasElement): Scratch | undefined {
  const owner = (canvas as { ownerDocument?: Document | null }).ownerDocument;
  if (owner && typeof owner.createElement === 'function') {
    let s = scratches.get(owner);
    if (!s) {
      s = owner.createElement('canvas');
      scratches.set(owner, s);
    }
    return s;
  }
  if (typeof OffscreenCanvas === 'function') return (offscreen ??= new OffscreenCanvas(1, 1));
  return undefined;
}

/**
 * Paint with `paint`, once, on a scratch canvas of the size of `canvas`,
 * with no transform and no clip, and copy each of `areas` (whole bitmap
 * pixels) onto `canvas`. False, with nothing painted,
 * when no scratch canvas can be made.
 */
export function paintApart(
  canvas: HTMLCanvasElement,
  areas: readonly BoundingBox[],
  paint: (ctx: CanvasRenderingContext2D) => void,
): boolean {
  const scratch = scratchFor(canvas);
  const target = canvas.getContext('2d');
  if (!scratch || !target) return false;
  // Of the bitmap's very size: how a large picture is drawn (in tiles, or
  // from the part of it in view) is chosen by the bounds of the canvas
  // and of its clip, and so are a few of its pixels.
  if (scratch.width !== canvas.width) scratch.width = canvas.width;
  if (scratch.height !== canvas.height) scratch.height = canvas.height;
  const ctx = scratch.getContext('2d') as CanvasRenderingContext2D | null;
  if (!ctx) return false;
  saveContext(ctx);
  setNewState(ctx);
  // As a canvas just given its size.
  ctx.clearRect(0, 0, scratch.width, scratch.height);
  try {
    paint(ctx);
  } finally {
    restoreContext(ctx);
  }
  saveContext(target);
  setNewState(target);
  target.imageSmoothingEnabled = false;
  for (const a of areas) {
    // Onto pixels taken out first: what the scratch canvas holds, as it is.
    target.clearRect(a.x, a.y, a.width, a.height);
    target.drawImage(scratch, a.x, a.y, a.width, a.height, a.x, a.y, a.width, a.height);
  }
  restoreContext(target);
  return true;
}
