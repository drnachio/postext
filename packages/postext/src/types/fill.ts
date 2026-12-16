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

/** ISO 32000 PDF / CSS / Canvas 2D blend modes for template decoration (#2288). */
export type DesignBlendMode =
  | 'normal'
  | 'multiply'
  | 'screen'
  | 'overlay'
  | 'darken'
  | 'lighten'
  | 'color-dodge'
  | 'color-burn'
  | 'hard-light'
  | 'soft-light'
  | 'difference'
  | 'exclusion'
  | 'hue'
  | 'saturation'
  | 'color'
  | 'luminosity';

/** All supported blend mode names (#2288). */
export const DESIGN_BLEND_MODES: readonly DesignBlendMode[] = [
  'normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten',
  'color-dodge', 'color-burn', 'hard-light', 'soft-light', 'difference',
  'exclusion', 'hue', 'saturation', 'color', 'luminosity',
];

/** Clipping shape applied to a decoration element (#2288): either a box
 *  relative to the element's bounds or an arbitrary SVG path in `viewBox`
 *  coordinates (default `[1, 1]`). */
export type DesignClip =
  | {
    kind: 'rect';
    /** Optional fractional inset `0..1` (`[x, y, width, height]`) relative to the element's box. */
    rect?: [number, number, number, number];
    /** Optional corner radius in px or fraction (`0..0.5` of min side). */
    radius?: number;
  }
  | {
    kind: 'path';
    d: string;
    viewBox?: [number, number];
    fillRule?: 'nonzero' | 'evenodd';
  };

/** Soft alpha/luminosity mask applied to a decoration element (#2288). */
export type DesignMask = {
  kind: 'gradient';
  gradient: GradientFill;
};

/** Shared compositing properties on placed design elements (#2288). */
export interface DesignCompositing {
  /** Element opacity (`0` to `1`). Default `1`. */
  opacity?: number;
  /** Compositing blend mode (`multiply`, `screen`, `overlay`, …). Default `'normal'`. */
  blendMode?: DesignBlendMode;
  /** Clockwise rotation in degrees around the element's centre. Default `0`. */
  rotate?: number;
  /** Optional clipping path/rect applied to the element. */
  clip?: DesignClip;
  /** Optional soft gradient alpha/luminosity mask applied to the element. */
  mask?: DesignMask;
  /** Composed-page decorations only (#2312): ids of sibling decoration
   *  elements on the same page that this element must not overlap once
   *  anchors and final frame sizes settle. Opt-in. */
  avoidOverlapWith?: string[];
}
