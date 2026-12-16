/**
 * Shared gradient geometry & rendering helpers (#2293): used by layout,
 * Canvas 2D, HTML/SVG, PDF shading, and Reflowable EPUB CSS so every backend
 * computes identical linear and radial gradient endpoints and stop orders.
 */

import type { ColorValue } from '../types/page.js';
import type { GradientFill, GradientStop, PaintFill } from '../types/fill.js';
import type { BoundingBox } from '../vdt/document.js';

/** Resolved gradient stop carried in the VDT (concrete `#rrggbb` or `#rrggbbaa`). */
export interface VDTGradientStop {
  offset: number;
  color: string;
}

/** Resolved box-relative (`0..1`) gradient carried in the VDT (#2293).
 *  Because coordinates are relative to the painted box's `bbox`, moving a
 *  block (`offsetDesignBlock`) or splitting a spread requires no shift. */
export type VDTGradient =
  | {
    kind: 'linear';
    x0: number;
    y0: number;
    x1: number;
    y1: number;
    stops: VDTGradientStop[];
  }
  | {
    kind: 'radial';
    cx: number;
    cy: number;
    fx: number;
    fy: number;
    r: number;
    stops: VDTGradientStop[];
  };

/** Type guard for {@link GradientFill}. */
export function isGradientFill(value: unknown): value is GradientFill {
  if (!value || typeof value !== 'object') return false;
  const g = value as { kind?: unknown; stops?: unknown };
  return (g.kind === 'linear' || g.kind === 'radial') && Array.isArray(g.stops);
}

/** Extract a solid fallback {@link ColorValue} from a {@link PaintFill}: the
 *  solid colour itself, or the first stop's colour of a gradient. */
export function paintFillFallbackColor(fill: PaintFill | undefined, fallback: ColorValue): ColorValue {
  if (!fill) return fallback;
  if (!isGradientFill(fill)) return fill;
  return fill.stops[0]?.color ?? fallback;
}

/** Extract the gradient portion of a {@link PaintFill}, or `undefined` if solid. */
export function gradientOfFill(fill: PaintFill | undefined): GradientFill | undefined {
  return isGradientFill(fill) && fill.stops.length > 0 ? fill : undefined;
}

/** Convert a CSS angle (0° = bottom→top, 90° = left→right, 180° = top→bottom)
 *  into unit-square (`0..1`) start and end points `(x0, y0) → (x1, y1)`. */
export function linearEndpointsFromAngle(angleDeg: number): { x0: number; y0: number; x1: number; y1: number } {
  const rad = ((Number.isFinite(angleDeg) ? angleDeg : 180) * Math.PI) / 180;
  const dx = Math.sin(rad);
  const dy = -Math.cos(rad);
  // Half-length along unit vector so the gradient line spans the full unit box corners.
  const half = (Math.abs(dx) + Math.abs(dy)) / 2 || 0.5;
  return {
    x0: 0.5 - dx * half,
    y0: 0.5 - dy * half,
    x1: 0.5 + dx * half,
    y1: 0.5 + dy * half,
  };
}

const clamp01 = (v: number): number => (Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0);

/** Resolve a configured {@link GradientFill} into a normalised {@link VDTGradient}. */
export function resolveGradientFill(grad: GradientFill): VDTGradient | undefined {
  if (!grad.stops || grad.stops.length === 0) return undefined;
  const rawStops: VDTGradientStop[] = grad.stops
    .map((s: GradientStop) => ({ offset: clamp01(s.offset), color: s.color.hex }))
    .sort((a, b) => a.offset - b.offset);
  const stops: VDTGradientStop[] = rawStops.length === 1
    ? [{ offset: 0, color: rawStops[0]!.color }, { offset: 1, color: rawStops[0]!.color }]
    : rawStops;
  if (grad.kind === 'linear') {
    if (grad.from && grad.to) {
      return { kind: 'linear', x0: grad.from[0], y0: grad.from[1], x1: grad.to[0], y1: grad.to[1], stops };
    }
    const ep = linearEndpointsFromAngle(grad.angle ?? 180);
    return { kind: 'linear', ...ep, stops };
  }
  const cx = grad.center?.[0] ?? 0.5;
  const cy = grad.center?.[1] ?? 0.5;
  const fx = grad.focal?.[0] ?? cx;
  const fy = grad.focal?.[1] ?? cy;
  const r = grad.radius !== undefined && Number.isFinite(grad.radius) && grad.radius > 0 ? grad.radius : 0.5;
  return { kind: 'radial', cx, cy, fx, fy, r, stops };
}

/** Concrete pixel coordinates of a {@link VDTGradient} inside `bbox`. */
export function gradientBoxCoords(grad: VDTGradient, bbox: BoundingBox):
  | { kind: 'linear'; x0: number; y0: number; x1: number; y1: number }
  | { kind: 'radial'; cx: number; cy: number; fx: number; fy: number; r: number } {
  const { x, y, width, height } = bbox;
  if (grad.kind === 'linear') {
    return {
      kind: 'linear',
      x0: x + grad.x0 * width,
      y0: y + grad.y0 * height,
      x1: x + grad.x1 * width,
      y1: y + grad.y1 * height,
    };
  }
  const ref = Math.max(width, height, 1);
  return {
    kind: 'radial',
    cx: x + grad.cx * width,
    cy: y + grad.cy * height,
    fx: x + grad.fx * width,
    fy: y + grad.fy * height,
    r: grad.r * ref,
  };
}

/** Create a Canvas 2D gradient for `grad` inside `bbox`. */
export function gradientCanvasStyle(ctx: CanvasRenderingContext2D, grad: VDTGradient, bbox: BoundingBox): CanvasGradient {
  const c = gradientBoxCoords(grad, bbox);
  const cg = c.kind === 'linear'
    ? ctx.createLinearGradient(c.x0, c.y0, c.x1, c.y1)
    : ctx.createRadialGradient(c.fx, c.fy, 0, c.cx, c.cy, Math.max(0.001, c.r));
  for (const s of grad.stops) cg.addColorStop(clamp01(s.offset), s.color);
  return cg;
}

const pct = (v: number): string => `${Math.round(v * 10000) / 100}%`;
const num = (v: number): string => String(Math.round(v * 10000) / 10000);

/** Format a {@link VDTGradient} as a CSS `linear-gradient(...)` or
 *  `radial-gradient(...)` expression. */
export function gradientCss(grad: VDTGradient): string {
  const stops = grad.stops.map((s) => `${s.color} ${pct(s.offset)}`).join(', ');
  if (grad.kind === 'linear') {
    const dx = grad.x1 - grad.x0;
    const dy = grad.y1 - grad.y0;
    const deg = Math.round(((Math.atan2(dx, -dy) * 180) / Math.PI + 360) % 360 * 100) / 100;
    return `linear-gradient(${deg}deg, ${stops})`;
  }
  return `radial-gradient(circle at ${pct(grad.cx)} ${pct(grad.cy)}, ${stops})`;
}

/** Format a {@link VDTGradient} as an SVG `<linearGradient>` or
 *  `<radialGradient>` element in `objectBoundingBox` coordinates. */
export function gradientSvgDef(grad: VDTGradient, id: string): string {
  const stopTag = (s: VDTGradientStop): string => {
    const hex = s.color;
    // Split 8-digit #rrggbbaa into stop-color + stop-opacity for max SVG compatibility.
    if (/^#[0-9a-fA-F]{8}$/.test(hex)) {
      const rgb = hex.slice(0, 7);
      const a = Math.round((parseInt(hex.slice(7, 9), 16) / 255) * 1000) / 1000;
      return `<stop offset="${pct(s.offset)}" stop-color="${rgb}" stop-opacity="${a}"/>`;
    }
    return `<stop offset="${pct(s.offset)}" stop-color="${hex}"/>`;
  };
  const body = grad.stops.map(stopTag).join('');
  if (grad.kind === 'linear') {
    return `<linearGradient id="${id}" x1="${num(grad.x0)}" y1="${num(grad.y0)}" x2="${num(grad.x1)}" y2="${num(grad.y1)}">${body}</linearGradient>`;
  }
  return `<radialGradient id="${id}" cx="${num(grad.cx)}" cy="${num(grad.cy)}" fx="${num(grad.fx)}" fy="${num(grad.fy)}" r="${num(grad.r)}">${body}</radialGradient>`;
}

/** Re-map every stop colour of a {@link GradientFill} using `mapColor`. */
export function mapGradientFillColors(grad: GradientFill, mapColor: (c: ColorValue) => ColorValue): GradientFill {
  return {
    ...grad,
    stops: grad.stops.map((s) => ({ ...s, color: mapColor(s.color) })),
  };
}

/** Re-map every stop colour of a {@link VDTGradient} using `mapHex`. */
export function mapVdtGradientColors(grad: VDTGradient, mapHex: (hex: string) => string): VDTGradient {
  return {
    ...grad,
    stops: grad.stops.map((s) => ({ ...s, color: mapHex(s.color) })),
  };
}

/** Deep structural equality for two {@link PaintFill} values (used by config
 *  stripping and memoisation). */
export function paintFillsEqual(a: PaintFill | undefined, b: PaintFill | undefined, colorsEq: (x: ColorValue, y: ColorValue) => boolean): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  if (!isGradientFill(a) && !isGradientFill(b)) return colorsEq(a, b);
  if (!isGradientFill(a) || !isGradientFill(b)) return false;
  if (a.kind !== b.kind || a.stops.length !== b.stops.length) return false;
  if (a.kind === 'linear' && b.kind === 'linear') {
    if (a.angle !== b.angle) return false;
    if (Boolean(a.from) !== Boolean(b.from) || Boolean(a.to) !== Boolean(b.to)) return false;
    if (a.from && b.from && (a.from[0] !== b.from[0] || a.from[1] !== b.from[1])) return false;
    if (a.to && b.to && (a.to[0] !== b.to[0] || a.to[1] !== b.to[1])) return false;
  } else if (a.kind === 'radial' && b.kind === 'radial') {
    if (a.radius !== b.radius) return false;
    if (Boolean(a.center) !== Boolean(b.center) || Boolean(a.focal) !== Boolean(b.focal)) return false;
    if (a.center && b.center && (a.center[0] !== b.center[0] || a.center[1] !== b.center[1])) return false;
    if (a.focal && b.focal && (a.focal[0] !== b.focal[0] || a.focal[1] !== b.focal[1])) return false;
  }
  return a.stops.every((s, i) => s.offset === b.stops[i]!.offset && colorsEq(s.color, b.stops[i]!.color));
}
