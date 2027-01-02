// Replay shaped outlines, including marks and ligatures, without asking the
// browser to shape letters one by one. The line still owns the logical text.
import type { VDTLine, VDTFigureLabelLayout } from '../../vdt.js';
import { saveContext, restoreContext } from '../contextState.js';
import { fillContextText, strokeContextText } from '../contextText.js';

const paths = new WeakMap<NonNullable<VDTLine['textPath']>, Path2D[]>();

export function paintTextPath(ctx: CanvasRenderingContext2D, line: VDTLine, halo?: VDTFigureLabelLayout['halo']): void {
  const shape = line.textPath;
  if (!shape) return;
  let cached = paths.get(shape);
  if (!cached) {
    cached = shape.outlines.map(d => new Path2D(d));
    paths.set(shape, cached);
  }
  saveContext(ctx);
  ctx.translate(line.bbox.x, line.bbox.y);
  if (halo) {
    ctx.strokeStyle = halo.color;
    ctx.lineJoin = 'round';
  }
  let fallback = -1;
  for (const glyph of shape.glyphs) {
    const outline = glyph.outline === undefined ? undefined : cached[glyph.outline];
    if (!outline && (!glyph.font || glyph.start === fallback)) continue;
    saveContext(ctx);
    const m = glyph.matrix;
    ctx.transform(...m);
    if (halo) ctx.lineWidth = 2 * halo.widthPx / Math.hypot(m[0], m[1]);
    else ctx.fillStyle = glyph.color;
    if (outline) {
      if (halo) ctx.stroke(outline);
      else ctx.fill(outline);
    } else if (glyph.font) {
      // Restricted and bitmap faces stay with the host. A cluster with
      // several glyphs must be painted only once, including its marks.
      ctx.scale(1, -1);
      ctx.font = glyph.font;
      ctx.textAlign = 'left';
      ctx.textBaseline = 'alphabetic';
      const text = line.text.slice(glyph.start, glyph.end);
      if (halo) strokeContextText(ctx, text, 0, 0);
      else fillContextText(ctx, text, 0, 0);
      fallback = glyph.start;
    }
    restoreContext(ctx);
  }
  restoreContext(ctx);
}
