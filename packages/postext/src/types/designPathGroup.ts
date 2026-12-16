import type { ElementPlacement, PageParity, PageRoleFilter } from './designPlacement.js';
import type { ColorValue, Dimension } from './page.js';
import type { DesignBlendMode, DesignCompositing, PaintFill } from './fill.js';

/** One vector sub-path inside a {@link DesignPathGroupElement} (#2289), sharing
 *  the group's placement and `viewBox` coordinate space. */
export interface DesignPathGroupItem {
  /** SVG path data (`M`, `L`, `H`, `V`, `C`, `S`, `Q`, `T`, `A`, `Z`) in the
   *  group's `viewBox` space. */
  d: string;
  /** Fill paint (solid colour or gradient). Absent when stroked: none; absent
   *  with no stroke: black (`#000000`). */
  fill?: PaintFill;
  /** Fill opacity (`0` to `1`). Default `1`. */
  fillOpacity?: number;
  /** Winding rule for fills. Default `'nonzero'`. */
  fillRule?: 'nonzero' | 'evenodd';
  /** Stroke colour. Absent: no stroke. */
  stroke?: ColorValue;
  /** Stroke opacity (`0` to `1`). Default `1`. */
  strokeOpacity?: number;
  /** Stroke width. Default `0.5pt`. */
  width?: Dimension;
  /** Dash pattern (on, off, …). Absent: solid. */
  dash?: Dimension[];
  /** Line cap style. Default `'butt'`. */
  cap?: 'butt' | 'round' | 'square';
  /** Line join style. Default `'miter'`. */
  join?: 'miter' | 'round' | 'bevel';
  /** Item-level opacity (`0` to `1`). Default `1`. */
  opacity?: number;
  /** Item-level compositing blend mode. Default `'normal'`. */
  blendMode?: DesignBlendMode;
}

/** A compact multi-path vector element in a design slot (#2289): multiple
 *  paths sharing one placement, one `viewBox` and one `<svg>` / vector group,
 *  avoiding per-path element proliferation in complex ornaments and illustrations. */
export interface DesignPathGroupElement extends DesignCompositing {
  kind: 'pathGroup';
  id: string;
  parity?: PageParity;
  pin?: boolean;
  over?: boolean;
  pages?: PageRoleFilter;
  when?: string;
  unless?: string;
  reserve?: boolean;
  placement: ElementPlacement;
  /** Width and height of the coordinate system `paths[*].d` is written in.
   *  Default `[1, 1]`. */
  viewBox?: [number, number];
  /** `'none'` (default) stretches the `viewBox` to the box; `'meet'` fits it
   *  uniformly, centred. */
  preserveAspectRatio?: 'none' | 'meet';
  /** Sub-paths painted in array order (first = back, last = front). */
  paths: DesignPathGroupItem[];
  /** Optional external URL or internal anchor (`#toc`, `#sec-intro`). */
  link?: string;
}

/** A design path-group element with every default filled in (#2289). */
export interface ResolvedDesignPathGroupElement extends Omit<DesignPathGroupElement, 'parity'> {
  parity: PageParity;
}
