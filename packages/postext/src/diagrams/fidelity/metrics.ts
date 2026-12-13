// Layout measures of a drawn diagram (#1970): what a reader sees as a
// fault (edges crossing, boxes on boxes, words on words, a line through a
// node it does not touch, a route that turns more than it must) counted
// from the drawing's geometry, so the layered layout can be held to them
// and compared with Mermaid's own layout.
import type { Pt } from '../paint/drawing.js';
import type { GraphGeometry } from '../paint/graph.js';
import type { ScoreItem } from '../../music/types.js';
import type { Measure } from '../text.js';

export interface LayoutMetrics {
  /** Pairs of edges (counted per pair of legs) that cross. */
  crossings: number;
  /** Pairs of nodes whose boxes overlap. */
  nodeOverlaps: number;
  /** Words set over other words (node, edge and group texts). */
  labelOverlaps: number;
  /** Edge labels a different edge runs through. */
  labelEdgeHits: number;
  /** Edge legs through a node that is neither of their ends. */
  edgeNodeHits: number;
  /** Turns beyond what the route needs (an orthogonal route needs none
   *  between aligned ends, one otherwise). */
  excessBends: number;
  /** Edges leaving a diamond or hexagon with more than one way out that
   *  turn more than once before the first rank they pass (the stub and
   *  jog of #1970: down, across, down again). */
  decisionJogs: number;
  /** Drawn length over the straight distance between each edge's ends,
   *  all edges together (1 is a straight line each). */
  stretch: number;
  /** Width over height of the drawing. */
  aspect: number;
  width: number;
  height: number;
}

const EPS = 0.5;

function segCross(a: Pt, b: Pt, c: Pt, d: Pt): boolean {
  const o = (p: Pt, q: Pt, r: Pt) => (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
  const d1 = o(c, d, a);
  const d2 = o(c, d, b);
  const d3 = o(a, b, c);
  const d4 = o(a, b, d);
  const s = (v: number) => (Math.abs(v) < EPS ? 0 : Math.sign(v));
  return s(d1) * s(d2) < 0 && s(d3) * s(d4) < 0;
}

interface Rect { x0: number; y0: number; x1: number; y1: number }

const overlaps = (a: Rect, b: Rect, by = EPS) => a.x0 + by < b.x1 && b.x0 + by < a.x1 && a.y0 + by < b.y1 && b.y0 + by < a.y1;

/** Does the leg a–b pass through the rectangle's inside? */
function segHitsRect(a: Pt, b: Pt, r: Rect): boolean {
  // Liang–Barsky clipping against the rectangle.
  let t0 = 0;
  let t1 = 1;
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const clip = (p: number, q: number) => {
    if (Math.abs(p) < 1e-9) return q >= 0;
    const t = q / p;
    if (p < 0) { if (t > t1) return false; if (t > t0) t0 = t; } else { if (t < t0) return false; if (t < t1) t1 = t; }
    return true;
  };
  if (!clip(-dx, a.x - r.x0) || !clip(dx, r.x1 - a.x) || !clip(-dy, a.y - r.y0) || !clip(dy, r.y1 - a.y)) return false;
  return (t1 - t0) * Math.hypot(dx, dy) > 1;
}

function bends(pts: readonly Pt[]): number {
  let n = 0;
  for (let i = 1; i + 1 < pts.length; i++) {
    const a = pts[i - 1]!;
    const b = pts[i]!;
    const c = pts[i + 1]!;
    const cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
    const la = Math.hypot(b.x - a.x, b.y - a.y);
    const lc = Math.hypot(c.x - b.x, c.y - b.y);
    if (la > EPS && lc > EPS && Math.abs(cross) / (la * lc) > 0.05) n++;
  }
  return n;
}

/** The words of a drawing as boxes. */
export function textBoxes(items: readonly ScoreItem[], measure: Measure, family: string): Rect[] {
  const out: Rect[] = [];
  for (const it of items) {
    if (it.type !== 'text' || !it.text.trim()) continue;
    const w = measure(it.text, { family: it.family ?? family, size: it.sizePx, weight: it.bold ? 700 : 400, italic: it.italic });
    const x0 = it.anchor === 'middle' ? it.x - w / 2 : it.anchor === 'end' ? it.x - w : it.x;
    out.push({ x0, y0: it.y - it.sizePx * 0.75, x1: x0 + w, y1: it.y + it.sizePx * 0.2 });
  }
  return out;
}

/** Words overlapping other words. */
export function textOverlaps(boxes: readonly Rect[]): number {
  let n = 0;
  for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) if (overlaps(boxes[i]!, boxes[j]!, 1)) n++;
  return n;
}

export function graphMetrics(geo: GraphGeometry, texts: readonly Rect[], width: number, height: number): LayoutMetrics {
  const rect = (n: { x: number; y: number; w: number; h: number }, shrink = 0): Rect => ({ x0: n.x - n.w / 2 + shrink, y0: n.y - n.h / 2 + shrink, x1: n.x + n.w / 2 - shrink, y1: n.y + n.h / 2 - shrink });
  const nodeBox = new Map(geo.nodes.map((n) => [n.id, n]));
  const edges = geo.edges.filter((e) => e.points.length >= 2);
  let crossings = 0;
  for (let i = 0; i < edges.length; i++) for (let j = i + 1; j < edges.length; j++) {
    const p = edges[i]!.points;
    const q = edges[j]!.points;
    for (let a = 0; a + 1 < p.length; a++) for (let b = 0; b + 1 < q.length; b++) if (segCross(p[a]!, p[a + 1]!, q[b]!, q[b + 1]!)) crossings++;
  }
  let nodeOverlaps = 0;
  for (let i = 0; i < geo.nodes.length; i++) for (let j = i + 1; j < geo.nodes.length; j++) if (overlaps(rect(geo.nodes[i]!), rect(geo.nodes[j]!))) nodeOverlaps++;
  let edgeNodeHits = 0;
  for (const e of edges) for (const n of geo.nodes) {
    if (n.id === e.from || n.id === e.to) continue;
    const r = rect(n, 1);
    for (let a = 0; a + 1 < e.points.length; a++) if (segHitsRect(e.points[a]!, e.points[a + 1]!, r)) { edgeNodeHits++; break; }
  }
  let labelEdgeHits = 0;
  edges.forEach((e, i) => {
    if (!e.label) return;
    const r = rect(e.label, 1);
    edges.forEach((o, j) => {
      if (i === j) return;
      for (let a = 0; a + 1 < o.points.length; a++) if (segHitsRect(o.points[a]!, o.points[a + 1]!, r)) { labelEdgeHits++; break; }
    });
  });
  const outCount = new Map<string, number>();
  for (const e of edges) outCount.set(e.from, (outCount.get(e.from) ?? 0) + 1);
  let excessBends = 0;
  let decisionJogs = 0;
  let drawn = 0;
  let straight = 0;
  for (const e of edges) {
    const pts = e.points;
    const s = pts[0]!;
    const t = pts[pts.length - 1]!;
    const aligned = Math.abs(s.x - t.x) < 1 || Math.abs(s.y - t.y) < 1;
    const extra = Math.max(0, bends(pts) - (aligned ? 0 : 1));
    excessBends += extra;
    const src = nodeBox.get(e.from);
    if (src && (src.shape === 'diamond' || src.shape === 'hexagon') && (outCount.get(e.from) ?? 0) > 1) {
      // The route up to the leg that holds its first point.
      const head: Pt[] = [s];
      for (let a = 0; a + 1 < pts.length; a++) {
        const p = pts[a]!;
        const q = pts[a + 1]!;
        head.push(q);
        const onLeg = Math.abs((q.x - p.x) * (e.first.y - p.y) - (q.y - p.y) * (e.first.x - p.x)) < Math.hypot(q.x - p.x, q.y - p.y) * 1
          && e.first.x >= Math.min(p.x, q.x) - 1 && e.first.x <= Math.max(p.x, q.x) + 1 && e.first.y >= Math.min(p.y, q.y) - 1 && e.first.y <= Math.max(p.y, q.y) + 1;
        if (onLeg) { head[head.length - 1] = e.first; break; }
      }
      const straightOn = Math.abs(s.x - e.first.x) < 1 || Math.abs(s.y - e.first.y) < 1;
      if (bends(head) > (straightOn ? 0 : 1)) decisionJogs++;
    }
    for (let a = 0; a + 1 < pts.length; a++) drawn += Math.hypot(pts[a + 1]!.x - pts[a]!.x, pts[a + 1]!.y - pts[a]!.y);
    straight += Math.hypot(t.x - s.x, t.y - s.y);
  }
  return {
    crossings, nodeOverlaps, labelOverlaps: textOverlaps(texts), labelEdgeHits, edgeNodeHits, excessBends, decisionJogs,
    stretch: straight > 0 ? drawn / straight : 1,
    aspect: height > 0 ? width / height : 1, width, height,
  };
}
