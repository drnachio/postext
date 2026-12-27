// The painted shapes of a box: paths, inks and surfaces.
import type { Point, Color } from './primitives.js';

export type FramePathSegment =
  | readonly ['M' | 'L',number,number]
  | readonly ['Q',number,number,number,number]
  | readonly ['C',number,number,number,number,number,number]
  | readonly ['Z'];

/** Ink of a shape: one colour, or a gradient along its line or its circle. */
export type ShapeInk = Color | {
  kind: 'linear'; from: Point; to: Point; stops: Array<readonly [offset: number, color: Color]>;
} | {
  kind: 'radial'; center: Point; focal: Point; radius: number; stops: Array<readonly [offset: number, color: Color]>;
};

/** One filled path of a box, in the coordinates of its bounds. */
export interface BoxShape {
  path: FramePathSegment[];
  fill: ShapeInk | null;
  evenOdd: boolean;
}

/** The ink of a box. Paint `shapes` in order when there are any: `fill`,
 *  `border` and `radius` then describe the nearest rounded rectangle. */
export interface BoxSurface {
  fill: Color;
  border: readonly [Color,number] | null;
  radius?: number;
  shapes?: BoxShape[];
}
