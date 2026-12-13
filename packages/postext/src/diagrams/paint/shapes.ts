// Node outlines (#1958): the size each shape needs around its label, the
// outline itself, and how far it reaches along the ranks away from its
// middle (where an edge meets a diamond or a circle).
import type { NodeShape } from '../model.js';
import { ellipsePath, polygonPath, rectPath, type Pt } from './drawing.js';

/** The outer size of a node whose label (with its padding) is `tw` × `th`. */
export function shapeSize(shape: NodeShape, tw: number, th: number, fontSize: number): { w: number; h: number } {
  switch (shape) {
    case 'start':
    case 'end': {
      const d = fontSize * 1.1;
      return { w: d, h: d };
    }
    case 'bar':
      return { w: fontSize * 4, h: fontSize * 0.45 };
    case 'circle': {
      const d = Math.max(Math.hypot(tw, th), fontSize * 2.4);
      return { w: d, h: d };
    }
    case 'ellipse':
      // A label of half-size (x, y) clears an ellipse √2 times as wide and tall.
      return { w: Math.max(tw * Math.SQRT2, fontSize * 3), h: Math.max(th * Math.SQRT2, fontSize * 1.9) };
    case 'doubleCircle': {
      const d = Math.max(Math.hypot(tw, th), fontSize * 2.4) + fontSize * 0.6;
      return { w: d, h: d };
    }
    case 'diamond': {
      // A label of half-size (x, y) inside a rhombus of half-diagonals
      // (x + r·y, y + x / r): the rhombus just clears its corners.
      const x = tw / 2;
      const y = th / 2;
      const r = 1.5;
      return { w: Math.max(2 * (x + r * y), fontSize * 2.4), h: Math.max(2 * (y + x / r), fontSize * 1.8) };
    }
    case 'hexagon':
      return { w: tw + th * 0.6, h: th };
    case 'stadium':
      return { w: tw + th * 0.5, h: th };
    case 'subroutine':
      return { w: tw + fontSize * 1.2, h: th };
    case 'cylinder':
      return { w: tw, h: th + tw * 0.16 };
    case 'parallelogram':
    case 'parallelogramAlt':
    case 'trapezoid':
    case 'trapezoidAlt':
      return { w: tw + th * 0.6, h: th };
    case 'asymmetric':
      return { w: tw + th * 0.35, h: th };
    case 'document':
      return { w: tw, h: th + fontSize * 0.4 };
    default:
      return { w: tw, h: th };
  }
}

/** How far the shape reaches along the ranks at `dx` from its middle
 *  across them (internal half sizes): set only for shapes that are not
 *  boxes. */
export function shapeExtent(shape: NodeShape): ((dx: number, hc: number, hr: number) => number) | undefined {
  switch (shape) {
    case 'diamond':
      return (dx, hc, hr) => hr * Math.max(0.05, 1 - Math.abs(dx) / hc);
    case 'circle':
    case 'ellipse':
    case 'doubleCircle':
    case 'start':
    case 'end':
      return (dx, hc, hr) => hr * Math.sqrt(Math.max(0.01, 1 - (dx / hc) ** 2));
    default:
      return undefined;
  }
}

/** The outline of `shape` in the box at (x, y) (top-left) of `w` × `h`:
 *  one or more closed paths, the first filled. Extra strokes (a
 *  subroutine's sides, a cylinder's rim) come as `lines`. */
export function shapeOutline(shape: NodeShape, x: number, y: number, w: number, h: number, radius: number): { outline: string; points?: Pt[]; lines?: string } {
  const cx = x + w / 2;
  const cy = y + h / 2;
  const P = (px: number, py: number): Pt => ({ x: px, y: py });
  switch (shape) {
    case 'round':
      return { outline: rectPath(x, y, w, h, Math.max(radius, h * 0.22)) };
    case 'stadium':
      return { outline: rectPath(x, y, w, h, h / 2) };
    case 'circle':
    case 'ellipse':
    case 'start':
    case 'end':
      return { outline: ellipsePath(cx, cy, w / 2, h / 2) };
    case 'doubleCircle':
      return { outline: ellipsePath(cx, cy, w / 2, h / 2), lines: ellipsePath(cx, cy, w / 2 - Math.min(w, h) * 0.08, h / 2 - Math.min(w, h) * 0.08) };
    case 'diamond': {
      const pts = [P(cx, y), P(x + w, cy), P(cx, y + h), P(x, cy)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'hexagon': {
      const s = h * 0.3;
      const pts = [P(x + s, y), P(x + w - s, y), P(x + w, cy), P(x + w - s, y + h), P(x + s, y + h), P(x, cy)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'parallelogram': {
      const s = h * 0.3;
      const pts = [P(x + s, y), P(x + w, y), P(x + w - s, y + h), P(x, y + h)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'parallelogramAlt': {
      const s = h * 0.3;
      const pts = [P(x, y), P(x + w - s, y), P(x + w, y + h), P(x + s, y + h)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'trapezoid': {
      const s = h * 0.3;
      const pts = [P(x + s, y), P(x + w - s, y), P(x + w, y + h), P(x, y + h)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'trapezoidAlt': {
      const s = h * 0.3;
      const pts = [P(x, y), P(x + w, y), P(x + w - s, y + h), P(x + s, y + h)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'asymmetric': {
      const s = h * 0.35;
      const pts = [P(x, y), P(x + w, y), P(x + w, y + h), P(x, y + h), P(x + s, cy)];
      return { outline: polygonPath(pts), points: pts };
    }
    case 'subroutine': {
      const s = Math.min(w * 0.08, h * 0.4);
      return { outline: rectPath(x, y, w, h, 0), lines: `M${x + s} ${y}V${y + h}M${x + w - s} ${y}V${y + h}`, points: [P(x, y), P(x + w, y), P(x + w, y + h), P(x, y + h)] };
    }
    case 'cylinder': {
      const ry = Math.min(h * 0.18, w * 0.08);
      const rx = w / 2;
      const top = y + ry;
      const bot = y + h - ry;
      const k = 0.5522847498;
      const outline = `M${x} ${top}C${x} ${top - ry * k} ${cx - rx * k} ${y} ${cx} ${y}C${cx + rx * k} ${y} ${x + w} ${top - ry * k} ${x + w} ${top}`
        + `V${bot}C${x + w} ${bot + ry * k} ${cx + rx * k} ${y + h} ${cx} ${y + h}C${cx - rx * k} ${y + h} ${x} ${bot + ry * k} ${x} ${bot}Z`;
      const rim = `M${x} ${top}C${x} ${top + ry * k} ${cx - rx * k} ${top + ry} ${cx} ${top + ry}C${cx + rx * k} ${top + ry} ${x + w} ${top + ry * k} ${x + w} ${top}`;
      return { outline, lines: rim };
    }
    case 'document': {
      const wave = h * 0.12;
      const b = y + h - wave;
      return { outline: `M${x} ${y}H${x + w}V${b}C${x + w * 0.75} ${b - wave * 1.6} ${x + w * 0.5} ${b + wave * 2.2} ${x} ${b}Z` };
    }
    case 'note': {
      const c = Math.min(w, h) * 0.22;
      const pts = [P(x, y), P(x + w - c, y), P(x + w, y + c), P(x + w, y + h), P(x, y + h)];
      return { outline: polygonPath(pts), points: pts, lines: `M${x + w - c} ${y}V${y + c}H${x + w}` };
    }
    case 'bar':
      return { outline: rectPath(x, y, w, h, Math.min(w, h) / 2) };
    default:
      return { outline: rectPath(x, y, w, h, radius), points: radius <= 0.5 ? [P(x, y), P(x + w, y), P(x + w, y + h), P(x, y + h)] : undefined };
  }
}
