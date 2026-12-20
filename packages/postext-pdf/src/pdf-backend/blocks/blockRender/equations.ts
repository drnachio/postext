// Draw the same flat vector list as the other PDF artwork. SVG Q is a
// quadratic. PDF v is a cubic with its first control at the current point.
// Only the SVG adapter's proper degree elevation preserves the outline.
import {
  type Color, type PDFFont, pushGraphicsState, popGraphicsState,
  concatTransformationMatrix, setFillingColor, fill,
} from 'pdf-lib';
import type { VDTLineSegment } from 'postext';
import { type PageCtx, counterFlipPx, colorFromHex, alphaOf, alphaStateOp, opt, drawTextPx } from '../../primitives.js';
import { parsePathData } from '../../vector/svgVector/geometry.js';
import { pathOps } from '../../vector/svgVector/emit.js';

/** Body text, displays, table cells and captions use the same local box. */
export function renderMathSegment(
  ctx: PageCtx, seg: VDTLineSegment, xPx: number, baselinePx: number,
  fallbackColor: Color, font: PDFFont,
): void {
  const render = seg.mathRender;
  if (!render || render.viewBox.width <= 0 || render.viewBox.height <= 0) return;
  const { paths, fallbackText, viewBox, widthPx } = render;
  const colour = (ink: string): Color => {
    const hex = ink.startsWith('#') ? ink : ink === 'red' ? '#ff0000' : ctx.mathColor;
    return hex ? colorFromHex(hex, ctx.colorSpace) : fallbackColor;
  };
  const k = widthPx / viewBox.width;
  const left = xPx - viewBox.minX * k;
  const top = baselinePx - render.ascentPx - viewBox.minY * k;
  const scale = k * ctx.scale;
  const transform = concatTransformationMatrix(scale, 0, 0, -scale, left * ctx.scale, ctx.pageHeightPt - top * ctx.scale);
  // Counter-flip the whole formula once on a mirrored sheet.
  counterFlipPx(ctx, xPx, widthPx, () => {
    let at = 0;
    for (let i = 0; i <= paths.length; i++) {
      // MathJax uses text when no bundled TeX outline covers a character.
      // Keep that content in the same Formula tag as the surrounding paths.
      while (fallbackText && at < fallbackText.length && fallbackText[at]!.beforePath === i) {
        const run = fallbackText[at++]!;
        if (run.fill !== 'none') {
          drawTextPx(ctx, run.text, left + run.x * k, top + run.y * k, font, run.em * k, colour(run.fill));
        }
      }
      const path = paths[i];
      if (!path || path.fill === 'none') continue;
      const color = colour(path.fill);
      ctx.page.pushOperators(
        pushGraphicsState(), ...opt(alphaStateOp(ctx, alphaOf(color))),
        transform, setFillingColor(color), ...pathOps(parsePathData(path.d)),
        fill(), popGraphicsState(),
      );
    }
  });
}
