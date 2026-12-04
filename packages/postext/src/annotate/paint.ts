/**
 * Painting annotation marks (#1763) on a canvas or as SVG over a page
 * image, and finding the marks under a point.
 */
import type { FramePoint } from '../geometry/frameSpace.js';
import type { AnnotationShape, MarkPrimitive } from './marks.js';
import { restoreContext, saveContext } from '../canvas-backend/contextState.js';

/** What the canvas painter asks of a 2D context. */
export interface MarkCanvas {
  save(): void;
  restore(): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  closePath(): void;
  fill(): void;
  stroke(): void;
  fillText(text: string, x: number, y: number): void;
  translate(x: number, y: number): void;
  rotate(angle: number): void;
  scale(x: number, y: number): void;
  setLineDash(segments: number[]): void;
  fillStyle: unknown;
  strokeStyle: unknown;
  lineWidth: number;
  globalAlpha: number;
  font: string;
  textAlign: string;
  lineCap: string;
  lineJoin: string;
}

export interface PaintAnnotationsOptions {
  /** Only the shapes of this page. */
  pageIndex?: number;
  /** Device px per page px. Default 1. */
  scale?: number;
}

function path(ctx: MarkCanvas, points: FramePoint[], close: boolean): void {
  ctx.beginPath();
  points.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
  if (close) ctx.closePath();
}

function paintPrimitive(ctx: MarkCanvas, p: MarkPrimitive): void {
  saveContext(ctx);
  if (p.type === 'polygon') {
    ctx.globalAlpha = p.opacity ?? 1;
    path(ctx, p.points, true);
    if (p.fill) {
      ctx.fillStyle = p.fill;
      ctx.fill();
    }
    if (p.stroke) {
      ctx.strokeStyle = p.stroke;
      ctx.lineWidth = p.lineWidth ?? 1;
      ctx.lineJoin = 'round';
      ctx.setLineDash(p.dash ?? []);
      ctx.stroke();
    }
  } else if (p.type === 'line') {
    ctx.globalAlpha = p.opacity ?? 1;
    ctx.strokeStyle = p.stroke;
    ctx.lineWidth = p.lineWidth;
    ctx.lineCap = 'round';
    ctx.setLineDash(p.dash ?? []);
    path(ctx, [p.from, p.to], false);
    ctx.stroke();
  } else {
    ctx.translate(p.at.x, p.at.y);
    if (p.angle) ctx.rotate(p.angle);
    ctx.font = p.font;
    ctx.fillStyle = p.fill;
    ctx.textAlign = p.align;
    ctx.fillText(p.text, 0, 0);
  }
  restoreContext(ctx);
}

/**
 * Paint `shapes` on a 2D context whose origin is the page's top-left
 * corner, in page px times `scale`. Paints every page's shapes unless
 * `pageIndex` picks one.
 */
export function paintAnnotations(ctx: MarkCanvas, shapes: readonly AnnotationShape[], options?: PaintAnnotationsOptions): void {
  const scale = options?.scale ?? 1;
  saveContext(ctx);
  if (scale !== 1) ctx.scale(scale, scale);
  for (const shape of shapes) {
    if (options?.pageIndex !== undefined && shape.pageIndex !== options.pageIndex) continue;
    for (const p of shape.primitives) paintPrimitive(ctx, p);
  }
  restoreContext(ctx);
}

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const n = (v: number) => String(Math.round(v * 100) / 100);
const pts = (points: FramePoint[]) => points.map((p) => `${n(p.x)},${n(p.y)}`).join(' ');

/** A CSS font shorthand as SVG attributes. */
function fontAttrs(font: string): string {
  const m = /^\s*((?:normal|italic|oblique|bold|bolder|lighter|[1-9]00)\s+)*([\d.]+)px\s+(.+)$/.exec(font);
  if (!m) return `style="font:${esc(font)}"`;
  const weight = /\b(bold|[1-9]00)\b/.exec(font)?.[1];
  const style = /\b(italic|oblique)\b/.exec(font)?.[1];
  return `font-size="${m[2]}" font-family="${esc(m[3]!)}"${weight ? ` font-weight="${weight}"` : ''}${style ? ` font-style="${style}"` : ''}`;
}

function svgPrimitive(p: MarkPrimitive): string {
  if (p.type === 'polygon') {
    const fill = p.fill ? `fill="${esc(p.fill)}"` : 'fill="none"';
    const stroke = p.stroke ? ` stroke="${esc(p.stroke)}" stroke-width="${n(p.lineWidth ?? 1)}" stroke-linejoin="round"${p.dash?.length ? ` stroke-dasharray="${p.dash.join(' ')}"` : ''}` : '';
    const op = p.opacity !== undefined && p.opacity !== 1 ? ` opacity="${n(p.opacity)}"` : '';
    return `<polygon points="${pts(p.points)}" ${fill}${stroke}${op}/>`;
  }
  if (p.type === 'line') {
    const op = p.opacity !== undefined && p.opacity !== 1 ? ` opacity="${n(p.opacity)}"` : '';
    return `<line x1="${n(p.from.x)}" y1="${n(p.from.y)}" x2="${n(p.to.x)}" y2="${n(p.to.y)}" stroke="${esc(p.stroke)}" stroke-width="${n(p.lineWidth)}" stroke-linecap="round"${p.dash?.length ? ` stroke-dasharray="${p.dash.join(' ')}"` : ''}${op}/>`;
  }
  const anchor = p.align === 'center' ? 'middle' : p.align === 'right' ? 'end' : 'start';
  const turn = p.angle ? ` transform="rotate(${n((p.angle * 180) / Math.PI)} ${n(p.at.x)} ${n(p.at.y)})"` : '';
  return `<text x="${n(p.at.x)}" y="${n(p.at.y)}" ${fontAttrs(p.font)} fill="${esc(p.fill)}" text-anchor="${anchor}"${turn}>${esc(p.text)}</text>`;
}

export interface AnnotationsSvgOptions {
  /** Only the shapes of this page. */
  pageIndex?: number;
}

/**
 * The shapes as an SVG of the page's size, in page px, to lay over a page
 * image (`renderPage`, a PNG from the CLI, a page of the HTML renderer).
 * Each mark is a `<g>` with `data-annotation` set to its id and
 * `data-kind` to its kind.
 */
export function annotationsSvg(shapes: readonly AnnotationShape[], page: { width: number; height: number }, options?: AnnotationsSvgOptions): string {
  const groups = shapes
    .filter((s) => options?.pageIndex === undefined || s.pageIndex === options.pageIndex)
    .map((s) => `<g data-annotation="${esc(s.id)}" data-kind="${s.kind}">${s.primitives.map(svgPrimitive).join('')}</g>`);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${n(page.width)}" height="${n(page.height)}" viewBox="0 0 ${n(page.width)} ${n(page.height)}">${groups.join('')}</svg>`;
}

function inPolygon(poly: FramePoint[], x: number, y: number): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const a = poly[i]!;
    const b = poly[j]!;
    if ((a.y > y) !== (b.y > y) && x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x) inside = !inside;
  }
  return inside;
}

/**
 * The ids of the marks under a point of page `pageIndex` (sheet px), the
 * one painted on top first. A mark shows once however many of its areas
 * the point is in.
 */
export function annotationAt(shapes: readonly AnnotationShape[], pageIndex: number, x: number, y: number): string[] {
  const out: string[] = [];
  for (let i = shapes.length - 1; i >= 0; i--) {
    const s = shapes[i]!;
    if (s.pageIndex !== pageIndex || out.includes(s.id)) continue;
    const b = s.bounds;
    if (x < b.x || x > b.x + b.width || y < b.y || y > b.y + b.height) continue;
    if (s.hitAreas.some((poly) => inPolygon(poly, x, y))) out.push(s.id);
  }
  return out;
}
