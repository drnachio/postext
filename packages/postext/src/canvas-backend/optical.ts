// An automatic opsz follows the CSS size in the font shorthand, not
// the transformation matrix. Select the face at that size, then use
// the transform to paint it in page pixels (#2763).
import { opticalContexts } from '../shaping/measuredFiles.js';
import { letterSpacingOf, restoreContext, saveContext, setLetterSpacing } from './contextState.js';
import type { Sized } from '../paint/optical.js';

type Context = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/** Keep tracking, outlines, alignment and the origin in page units. */
export function atOpticalSize<T>(target: object, size: Sized, paint: (ctx: Context, scale: number) => T): T {
  const ctx = target as Context;
  const spacing = letterSpacingOf(ctx);
  saveContext(ctx);
  opticalContexts.add(ctx);
  try {
    ctx.font = size.font;
    if (spacing) setLetterSpacing(ctx, spacing / size.scale);
    ctx.scale(size.scale, size.scale);
    return paint(ctx, size.scale);
  } finally {
    opticalContexts.delete(ctx);
    restoreContext(ctx);
  }
}

// A text measured from its file uses layout px. The scratch canvas of
// the dotted outline needs the browser's own ink bounds at the CSS size.
const metrics = [
  'width', 'actualBoundingBoxAscent', 'actualBoundingBoxDescent', 'actualBoundingBoxLeft',
  'actualBoundingBoxRight', 'alphabeticBaseline', 'emHeightAscent', 'emHeightDescent',
  'fontBoundingBoxAscent', 'fontBoundingBoxDescent', 'hangingBaseline', 'ideographicBaseline',
] as const;

export function pageMetrics(m: TextMetrics, scale: number): TextMetrics {
  const out = {} as Record<(typeof metrics)[number], number>;
  for (const key of metrics) if (m[key] !== undefined) out[key] = m[key] * scale;
  return out;
}
