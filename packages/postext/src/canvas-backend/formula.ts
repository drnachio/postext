import type { MathRender } from '../math/types.js';
import { setLetterSpacing } from './contextState.js';
import { fillContextText } from './contextText.js';

/** Draw a formula in view-box coordinates. The caller supplies a fresh
 *  bitmap or a saved state on the page, with the box transform in place.
 *  Letters outside the TeX face can precede, separate or follow outlines. */
export function paintFormula(
  ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
  render: MathRender,
  foreground: string,
  parsed?: readonly Path2D[],
): void {
  const { paths, fallbackText: letters } = render;
  if (letters?.length) {
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
    ctx.direction = 'ltr';
    setLetterSpacing(ctx, 0);
  }
  let next = 0;
  for (let i = 0; i <= paths.length; i++) {
    while (letters && next < letters.length && letters[next]!.beforePath === i) {
      const t = letters[next++]!;
      if (t.fill === 'none') continue;
      ctx.fillStyle = t.fill === 'currentColor' ? foreground : t.fill;
      ctx.font = `${t.em}px serif`;
      fillContextText(ctx, t.text, t.x, t.y);
    }
    const path = paths[i];
    if (!path || path.fill === 'none') continue;
    ctx.fillStyle = path.fill === 'currentColor' ? foreground : path.fill;
    ctx.fill(parsed?.[i] ?? new Path2D(path.d));
  }
}
