import type { ColorValue } from './page.js';

/** One colour stop along a linear or radial gradient (#2293). */
export interface GradientStop {
  /** Stop position along the gradient line/radius (`0` to `1`). */
  offset: number;
  /** Stop colour — supports hex (including `#rrggbbaa`), palette links, tints,
   *  CMYK and spot inks. */
  color: ColorValue;
}

/** A linear gradient fill across a box or vector shape (#2293). */
export interface LinearGradientFill {
  kind: 'linear';
  /** Direction in CSS degrees (`0` = bottom→top, `90` = left→right, `180` =
   *  top→bottom). Default `180`. Ignored when `from` and `to` are given. */
  angle?: number;
  /** Explicit start point in box-relative `0..1` coordinates (`[x, y]`). */
  from?: [number, number];
  /** Explicit end point in box-relative `0..1` coordinates (`[x, y]`). */
  to?: [number, number];
  stops: GradientStop[];
}

/** A radial gradient fill across a box or vector shape (#2293). */
export interface RadialGradientFill {
  kind: 'radial';
  /** Centre in box-relative `0..1` coordinates (`[cx, cy]`). Default `[0.5, 0.5]`. */
  center?: [number, number];
  /** Focal point in box-relative `0..1` coordinates (`[fx, fy]`). Default `center`. */
  focal?: [number, number];
  /** Outer radius as a fraction of `Math.max(width, height)`. Default `0.5`. */
  radius?: number;
  stops: GradientStop[];
}

/** A multi-stop linear or radial gradient fill (#2293). */
export type GradientFill = LinearGradientFill | RadialGradientFill;

/** A paint fill: either a solid colour (`ColorValue`) or a gradient
 *  (`GradientFill`, #2293). */
export type PaintFill = ColorValue | GradientFill;
