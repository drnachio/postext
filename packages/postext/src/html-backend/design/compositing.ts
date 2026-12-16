import type { VDTDesignBlock, VDTDesignImageBlock, VDTDesignPathGroupBlock } from '../../vdt.js';
import { pathSvgData } from '../../design/pathBlock.js';
import { gradientCss, gradientSvgDef } from '../../design/gradient.js';
import { esc } from '../textRuns.js';

let svgGradSeq = 0;

/** Allocate a unique `<defs>` gradient id for inline `<svg>` blocks. */
export function nextSvgGradId(): string {
  return `pt-g-${++svgGradSeq}`;
}

/** A compact multi-path vector group (#2289): emits one `<svg>` with shared
 *  `<defs>` gradients and one `<path>` per item. */
export function renderDesignPathGroupBlock(block: VDTDesignPathGroupBlock, mirrored = false): string {
  const { x, y, width, height } = block.bbox;
  const parts: string[] = [];
  const defs: string[] = [];
  for (const item of block.items) {
    const stroke = item.stroke && item.stroke.widthPx > 0 ? item.stroke : undefined;
    const hasFill = Boolean(item.fill || item.fillGradient);
    if ((!hasFill && !stroke) || item.subpaths.length === 0) continue;
    let fillAttr = 'none';
    if (item.fillGradient) {
      const gid = nextSvgGradId();
      defs.push(gradientSvgDef(item.fillGradient, gid));
      fillAttr = `url(#${gid})`;
    } else if (item.fill) {
      fillAttr = esc(item.fill);
    }
    const attrs = [`d="${pathSvgData(item.subpaths, x, y)}"`, `fill="${fillAttr}"`];
    if (hasFill && item.fillOpacity !== undefined && item.fillOpacity < 1) attrs.push(`fill-opacity="${item.fillOpacity}"`);
    if (hasFill && item.fillRule === 'evenodd') attrs.push('fill-rule="evenodd"');
    if (stroke) {
      attrs.push(`stroke="${esc(stroke.color)}"`, `stroke-width="${stroke.widthPx}"`);
      if (stroke.opacity !== undefined && stroke.opacity < 1) attrs.push(`stroke-opacity="${stroke.opacity}"`);
      if (stroke.dash && stroke.dash.length > 0) attrs.push(`stroke-dasharray="${stroke.dash.join(' ')}"`);
      if (stroke.cap && stroke.cap !== 'butt') attrs.push(`stroke-linecap="${stroke.cap}"`);
      if (stroke.join && stroke.join !== 'miter') attrs.push(`stroke-linejoin="${stroke.join}"`);
    }
    if (item.opacity !== undefined && item.opacity < 1) attrs.push(`opacity="${item.opacity}"`);
    if (item.blendMode && item.blendMode !== 'normal') attrs.push(`style="mix-blend-mode:${item.blendMode};"`);
    parts.push(`<path ${attrs.join(' ')}/>`);
  }
  if (parts.length === 0) return '';
  return (
    `<svg${mirrored ? ' class="pt-path"' : ''} aria-hidden="true" focusable="false" width="${width}" height="${height}" ` +
    `style="position:absolute;left:${x}px;top:${y}px;width:${width}px;height:${height}px;overflow:visible;">` +
    (defs.length > 0 ? `<defs>${defs.join('')}</defs>` : '') +
    parts.join('') +
    `</svg>`
  );
}

/** Wrap a rendered design block's HTML with compositing CSS (opacity,
 *  mix-blend-mode, rotate, clip-path, mask-image, #2288). */
export function wrapCompositingHtml(block: VDTDesignBlock, html: string): string {
  const comp = block.compositing;
  if (!comp || !html) return html;
  const { x, y, width, height } = block.bbox;
  const decls: string[] = [
    'position:absolute',
    `left:${x}px`,
    `top:${y}px`,
    `width:${width}px`,
    `height:${height}px`,
    'overflow:visible',
    'pointer-events:none',
  ];
  if (comp.opacity !== undefined && comp.opacity < 1) decls.push(`opacity:${comp.opacity}`);
  if (comp.blendMode && comp.blendMode !== 'normal') decls.push(`mix-blend-mode:${comp.blendMode}`);
  if (comp.rotateDeg) decls.push(`transform-origin:50% 50%`, `transform:rotate(${comp.rotateDeg}deg)`);
  if (comp.clipPath && comp.clipPath.subpaths.length > 0) {
    const d = pathSvgData(comp.clipPath.subpaths, x, y);
    const rule = comp.clipPath.fillRule === 'evenodd' ? 'evenodd, ' : '';
    decls.push(`clip-path:path(${rule}"${d}")`);
  }
  if (comp.maskGradient) {
    const css = gradientCss(comp.maskGradient);
    decls.push(`mask-image:${css}`, `-webkit-mask-image:${css}`, 'mask-size:100% 100%', '-webkit-mask-size:100% 100%');
  }
  return `<div class="pt-comp" style="${decls.join(';')};"><div style="position:absolute;left:${-x}px;top:${-y}px;width:0;height:0;overflow:visible;">${html}</div></div>`;
}

/** Render a nine-slice image block (`fit: 'slice'`, #2310) as clipped `<img>`
 *  patches inside its box, matching Canvas and PDF geometry identically. */
export function renderDesignImageSlices(
  block: VDTDesignImageBlock,
  url: string,
  filter: string,
  vertical: boolean,
): string {
  const { x, y, width, height } = block.bbox;
  const slices = block.slices!;
  const safeUrl = esc(url);
  const roleAttr = block.altText
    ? ` role="img" aria-label="${esc(block.altText)}"`
    : ' aria-hidden="true"';
  const ox = vertical && block.upright ? 0 : x;
  const oy = vertical && block.upright ? 0 : y;
  const tiles = slices.map(({ src, dst }) => {
    const fw = dst.width / src.width;
    const fh = dst.height / src.height;
    return (
      `<div style="position:absolute;left:${dst.x - ox}px;top:${dst.y - oy}px;width:${dst.width}px;height:${dst.height}px;overflow:hidden;">` +
      `<img src="${safeUrl}" alt="" role="presentation" style="position:absolute;left:${-src.x * fw}px;top:${-src.y * fh}px;width:${fw}px;height:${fh}px;max-width:none;${filter}" /></div>`
    );
  }).join('');
  if (vertical && block.upright) {
    return (
      `<div${roleAttr} style="position:absolute;left:${x}px;top:${y}px;width:${width}px;height:${height}px;overflow:hidden;">` +
      `<div style="position:absolute;left:0;top:0;width:${height}px;height:${width}px;transform:translate(0,${height}px) rotate(-90deg);transform-origin:0 0;">${tiles}</div></div>`
    );
  }
  return `<div${roleAttr} style="position:absolute;left:${x}px;top:${y}px;width:${width}px;height:${height}px;overflow:hidden;">${tiles}</div>`;
}
