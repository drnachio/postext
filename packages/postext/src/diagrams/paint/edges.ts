// Edges (#1958): the line of a route (orthogonal with rounded corners,
// a spline, straight legs) and the ends it carries — arrows, UML
// triangles and diamonds, circles, crosses and the crow's feet of ER.
import type { EdgeEnd } from '../model.js';
import { ellipsePath, f, polygonPath, type Drawing, type Pt } from './drawing.js';

const sub = (a: Pt, b: Pt): Pt => ({ x: a.x - b.x, y: a.y - b.y });
const add = (a: Pt, b: Pt): Pt => ({ x: a.x + b.x, y: a.y + b.y });
const mul = (a: Pt, k: number): Pt => ({ x: a.x * k, y: a.y * k });
const unit = (a: Pt): Pt => {
  const l = Math.hypot(a.x, a.y) || 1;
  return { x: a.x / l, y: a.y / l };
};

/** How far an end pulls the line back from the node's outline. */
export function endInset(end: EdgeEnd, size: number, head: 'filled' | 'open' | 'line'): number {
  switch (end) {
    case 'arrow': return head === 'line' ? 0 : size * 0.85;
    case 'triangle': return size;
    case 'diamond':
    case 'openDiamond': return size * 1.6;
    case 'circle': return size * 0.6;
    default: return 0;
  }
}

/** A polyline with its corners rounded by `r`. */
export function roundedPolyline(pts: readonly Pt[], r: number): string {
  if (pts.length === 0) return '';
  let d = `M${f(pts[0]!.x)} ${f(pts[0]!.y)}`;
  for (let i = 1; i < pts.length - 1; i++) {
    const a = pts[i - 1]!;
    const b = pts[i]!;
    const c = pts[i + 1]!;
    const la = Math.hypot(b.x - a.x, b.y - a.y);
    const lc = Math.hypot(c.x - b.x, c.y - b.y);
    const rr = Math.min(r, la / 2, lc / 2);
    if (rr < 0.5) { d += `L${f(b.x)} ${f(b.y)}`; continue; }
    const p1 = add(b, mul(unit(sub(a, b)), rr));
    const p2 = add(b, mul(unit(sub(c, b)), rr));
    d += `L${f(p1.x)} ${f(p1.y)}Q${f(b.x)} ${f(b.y)} ${f(p2.x)} ${f(p2.y)}`;
  }
  const last = pts[pts.length - 1]!;
  return `${d}L${f(last.x)} ${f(last.y)}`;
}

/** A smooth curve through `pts`, leaving the first and entering the last
 *  along `dir` (the direction of the ranks): each leg is a cubic whose
 *  handles run along the ranks, as Mermaid's own curves do. An edge that
 *  leaves or enters across the ranks (a decision's side corner, #1970)
 *  gives that direction as `startDir` or `endDir`. */
export function splinePath(pts: readonly Pt[], dir: Pt, startDir?: Pt, endDir?: Pt): string {
  if (pts.length === 0) return '';
  const acrossOf = (d: Pt | undefined) => (d && Math.abs(d.x * dir.x + d.y * dir.y) < 0.5 ? d : undefined);
  const sd = acrossOf(startDir);
  const ed = acrossOf(endDir);
  let d = `M${f(pts[0]!.x)} ${f(pts[0]!.y)}`;
  for (let i = 0; i + 1 < pts.length; i++) {
    const a = pts[i]!;
    const b = pts[i + 1]!;
    const along = Math.abs((b.x - a.x) * dir.x + (b.y - a.y) * dir.y);
    const k = Math.max(along / 2, 2);
    const s = (b.x - a.x) * dir.x + (b.y - a.y) * dir.y >= 0 ? 1 : -1;
    const reach = (h: Pt) => Math.max(Math.abs((b.x - a.x) * h.x + (b.y - a.y) * h.y) * 0.6, 2);
    const c1 = i === 0 && sd ? add(a, mul(sd, reach(sd))) : add(a, mul(dir, k * s));
    const c2 = i + 2 === pts.length && ed ? sub(b, mul(ed, reach(ed))) : sub(b, mul(dir, k * s));
    d += `C${f(c1.x)} ${f(c1.y)} ${f(c2.x)} ${f(c2.y)} ${f(b.x)} ${f(b.y)}`;
  }
  return d;
}

/** Pull the end of a route back by `by` along its last leg. */
export function inset(pts: Pt[], atEnd: boolean, by: number): Pt[] {
  if (by <= 0 || pts.length < 2) return pts;
  const out = [...pts];
  const i = atEnd ? out.length - 1 : 0;
  const j = atEnd ? out.length - 2 : 1;
  const p = out[i]!;
  const q = out[j]!;
  const l = Math.hypot(p.x - q.x, p.y - q.y);
  const k = Math.min(by, l * 0.9);
  out[i] = add(p, mul(unit(sub(q, p)), k));
  return out;
}

export interface EndPaint {
  color: string;
  width: number;
  paper: string;
  size: number;
  head: 'filled' | 'open' | 'line';
}

/** Draw `end` with its tip at `tip`, travelling along `u` into it. */
export function drawEnd(dr: Drawing, end: EdgeEnd, tip: Pt, u0: Pt, p: EndPaint): void {
  if (end === 'none') return;
  const u = unit(u0);
  const n: Pt = { x: -u.y, y: u.x };
  const s = p.size;
  const at = (back: number, side: number): Pt => add(add(tip, mul(u, -back)), mul(n, side));
  const stroke = { stroke: p.color, width: p.width, cap: 'round' as const, join: 'round' as const };
  switch (end) {
    case 'arrow': {
      if (p.head === 'line') {
        dr.path(`M${f(at(s, s * 0.42).x)} ${f(at(s, s * 0.42).y)}L${f(tip.x)} ${f(tip.y)}L${f(at(s, -s * 0.42).x)} ${f(at(s, -s * 0.42).y)}`, stroke);
      } else {
        const pts = [tip, at(s, s * 0.4), at(s * (p.head === 'open' ? 1 : 0.85), 0), at(s, -s * 0.4)];
        dr.path(polygonPath(p.head === 'open' ? [tip, at(s, s * 0.4), at(s, -s * 0.4)] : pts), p.head === 'open' ? { fill: p.paper, ...stroke } : { fill: p.color, stroke: p.color, width: p.width * 0.5, join: 'round' });
      }
      return;
    }
    case 'openArrow':
      dr.path(`M${f(at(s, s * 0.45).x)} ${f(at(s, s * 0.45).y)}L${f(tip.x)} ${f(tip.y)}L${f(at(s, -s * 0.45).x)} ${f(at(s, -s * 0.45).y)}`, stroke);
      return;
    case 'triangle':
      dr.path(polygonPath([tip, at(s, s * 0.55), at(s, -s * 0.55)]), { fill: p.paper, ...stroke });
      return;
    case 'diamond':
    case 'openDiamond':
      dr.path(polygonPath([tip, at(s * 0.8, s * 0.42), at(s * 1.6, 0), at(s * 0.8, -s * 0.42)]), { fill: end === 'diamond' ? p.color : p.paper, ...stroke });
      return;
    case 'circle': {
      const c = at(s * 0.3, 0);
      dr.path(ellipsePath(c.x, c.y, s * 0.3, s * 0.3), { fill: p.color, stroke: p.color, width: p.width });
      return;
    }
    case 'cross': {
      const c = at(s * 0.45, 0);
      const r = s * 0.3;
      dr.path(`M${f(c.x - r)} ${f(c.y - r)}L${f(c.x + r)} ${f(c.y + r)}M${f(c.x + r)} ${f(c.y - r)}L${f(c.x - r)} ${f(c.y + r)}`, stroke);
      return;
    }
    default:
      drawCrowsFoot(dr, end, tip, u, n, p);
  }
}

/** ER cardinalities: bars for one, a ring for zero, three prongs for many. */
function drawCrowsFoot(dr: Drawing, end: EdgeEnd, tip: Pt, u: Pt, n: Pt, p: EndPaint): void {
  const s = p.size;
  const at = (back: number, side: number): Pt => add(add(tip, mul(u, -back)), mul(n, side));
  const bar = (back: number) => {
    const a = at(back, s * 0.45);
    const b = at(back, -s * 0.45);
    return `M${f(a.x)} ${f(a.y)}L${f(b.x)} ${f(b.y)}`;
  };
  const ring = (back: number) => {
    const c = at(back, 0);
    dr.path(ellipsePath(c.x, c.y, s * 0.28, s * 0.28), { fill: p.paper, stroke: p.color, width: p.width });
  };
  const foot = () => {
    const q = at(s, 0);
    const a = at(0, s * 0.5);
    const b = at(0, -s * 0.5);
    return `M${f(a.x)} ${f(a.y)}L${f(q.x)} ${f(q.y)}L${f(b.x)} ${f(b.y)}M${f(tip.x)} ${f(tip.y)}L${f(q.x)} ${f(q.y)}`;
  };
  const stroke = { stroke: p.color, width: p.width, cap: 'round' as const };
  switch (end) {
    case 'one': dr.path(bar(s * 0.45) + bar(s * 0.85), stroke); return;
    case 'zeroOne': dr.path(bar(s * 0.45), stroke); ring(s * 1.15); return;
    case 'many': dr.path(foot(), stroke); return;
    case 'oneMany': dr.path(foot() + bar(s * 1.3), stroke); return;
    case 'zeroMany': dr.path(foot(), stroke); ring(s * 1.6); return;
    default: return;
  }
}

/** How far a crow's foot reaches back along the line (for labels). */
export function endReach(end: EdgeEnd, size: number): number {
  switch (end) {
    case 'zeroMany': return size * 1.9;
    case 'zeroOne': return size * 1.45;
    case 'oneMany': return size * 1.35;
    case 'one': case 'many': return size;
    case 'diamond': case 'openDiamond': return size * 1.6;
    default: return size;
  }
}
