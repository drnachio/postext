// Edge routes of the layered layout (#1958), in internal coordinates
// (ranks going down). Each edge leaves its node through a port spread
// along the node's side in the order of where it is going, passes its
// points in the ranks between, and enters the target likewise. Orthogonal
// routes turn in the gap between two ranks on a track of their own, so
// two edges never run along each other.
import type { Pt } from '../paint/drawing.js';
import type { LayoutEdgeIn, LayoutNodeIn, Item } from './layered.js';

export interface RoutedEdge {
  /** Where the edge leaves its source and enters its target. */
  start: Pt;
  end: Pt;
  /** Directions of travel there (unit vectors). */
  startDir: Pt;
  endDir: Pt;
  /** The points it passes in the ranks between. */
  via: Pt[];
  /** The orthogonal route: start, its corners, end. */
  ortho: Pt[];
  label?: Pt;
}

interface RouteInput {
  edges: readonly LayoutEdgeIn[];
  reversed: ReadonlySet<number>;
  chains: ReadonlyMap<number, Item[]>;
  byNode: ReadonlyMap<string, Item>;
  nodesIn: readonly LayoutNodeIn[];
  ys: readonly number[];
  along: readonly number[];
  rankSep: number;
  nodeSep: number;
  maxRank: number;
  dir: (e: LayoutEdgeIn) => { from: string; to: string };
}

export function routeEdges(input: RouteInput): Map<number, RoutedEdge> {
  const { edges, chains, byNode, ys, along } = input;
  const nodeIn = new Map(input.nodesIn.map((n) => [n.id, n]));
  // Ports: below a node for what leaves it downwards, above for what comes in.
  const below = new Map<string, Array<{ edge: number; toward: number }>>();
  const above = new Map<string, Array<{ edge: number; toward: number }>>();
  for (const e of edges) {
    const d = input.dir(e);
    const chain = chains.get(e.id)!;
    const from = byNode.get(d.from)!;
    const to = byNode.get(d.to)!;
    const next = chain[0] ?? to;
    const prev = chain[chain.length - 1] ?? from;
    (below.get(d.from) ?? below.set(d.from, []).get(d.from)!).push({ edge: e.id, toward: next.x });
    (above.get(d.to) ?? above.set(d.to, []).get(d.to)!).push({ edge: e.id, toward: prev.x });
  }
  const portX = new Map<string, number>();
  const spread = (node: string, list: Array<{ edge: number; toward: number }>, side: 'b' | 'a') => {
    const it = byNode.get(node)!;
    const n = nodeIn.get(node)!;
    list.sort((p, q) => p.toward - q.toward);
    const k = list.length;
    // A node rounder than a box keeps its ports near the middle.
    const round = n.extent !== undefined;
    const room = it.cross * (round ? 0.3 : 0.7);
    const step = k > 1 ? Math.min(room / (k - 1), input.nodeSep * 0.6) : 0;
    list.forEach((p, i) => portX.set(`${side}:${p.edge}`, it.x + (i - (k - 1) / 2) * step));
  };
  for (const [node, list] of below) spread(node, list, 'b');
  for (const [node, list] of above) spread(node, list, 'a');
  const ext = (node: string, dx: number): number => {
    const it = byNode.get(node)!;
    const n = nodeIn.get(node)!;
    return n.extent ? n.extent(dx, it.cross / 2, it.along / 2) : it.along / 2;
  };

  // Points of each edge, downward.
  const paths = new Map<number, Pt[]>();
  for (const e of edges) {
    const d = input.dir(e);
    const from = byNode.get(d.from)!;
    const to = byNode.get(d.to)!;
    const sx = portX.get(`b:${e.id}`)!;
    const tx = portX.get(`a:${e.id}`)!;
    const start = { x: sx, y: from.y + ext(d.from, sx - from.x) };
    const end = { x: tx, y: to.y - ext(d.to, tx - to.x) };
    paths.set(e.id, [start, ...chains.get(e.id)!.map((it) => ({ x: it.x, y: it.y })), end]);
  }

  // Tracks: the horizontal legs in each gap between two ranks.
  const legs = new Map<number, Array<{ edge: number; i: number; lo: number; hi: number }>>();
  for (const e of edges) {
    const pts = paths.get(e.id)!;
    const r0 = byNode.get(input.dir(e).from)!.rank;
    for (let i = 0; i + 1 < pts.length; i++) {
      const a = pts[i]!;
      const b = pts[i + 1]!;
      if (Math.abs(a.x - b.x) < 0.5) continue;
      const gap = r0 + i;
      (legs.get(gap) ?? legs.set(gap, []).get(gap)!).push({ edge: e.id, i, lo: Math.min(a.x, b.x), hi: Math.max(a.x, b.x) });
    }
  }
  const trackY = new Map<string, number>();
  for (const [gap, list] of legs) {
    list.sort((p, q) => p.lo - q.lo || p.hi - q.hi);
    const ends: number[] = [];
    const track = new Map<typeof list[number], number>();
    for (const leg of list) {
      let t = ends.findIndex((end) => end < leg.lo - input.nodeSep * 0.15);
      if (t < 0) { t = ends.length; ends.push(leg.hi); } else ends[t] = leg.hi;
      track.set(leg, t);
    }
    const top = ys[gap]! + along[gap]! / 2;
    const bottom = ys[gap + 1]! - along[gap + 1]! / 2;
    const n = ends.length;
    for (const leg of list) {
      const t = track.get(leg)!;
      trackY.set(`${leg.edge}:${leg.i}`, top + ((bottom - top) * (t + 1)) / (n + 1));
    }
  }

  const out = new Map<number, RoutedEdge>();
  for (const e of edges) {
    const pts = paths.get(e.id)!;
    const ortho: Pt[] = [pts[0]!];
    for (let i = 0; i + 1 < pts.length; i++) {
      const a = pts[i]!;
      const b = pts[i + 1]!;
      const y = trackY.get(`${e.id}:${i}`);
      if (y !== undefined) {
        ortho.push({ x: a.x, y }, { x: b.x, y });
      }
      ortho.push(b);
    }
    const simple = simplify(ortho);
    const chain = chains.get(e.id)!;
    const labelItem = chain.find((it) => it.label);
    const mid = pts[Math.floor(pts.length / 2)]!;
    const label = labelItem ? { x: labelItem.x, y: labelItem.y } : pts.length === 2 ? { x: (pts[0]!.x + pts[1]!.x) / 2, y: (pts[0]!.y + pts[1]!.y) / 2 } : mid;
    const down: Pt = { x: 0, y: 1 };
    const rev = input.reversed.has(e.id);
    if (rev) {
      out.set(e.id, { start: pts[pts.length - 1]!, end: pts[0]!, startDir: { x: 0, y: -1 }, endDir: { x: 0, y: -1 }, via: pts.slice(1, -1).reverse(), ortho: simple.reverse(), label });
    } else {
      out.set(e.id, { start: pts[0]!, end: pts[pts.length - 1]!, startDir: down, endDir: down, via: pts.slice(1, -1), ortho: simple, label });
    }
  }
  return out;
}

/** Drop points that do not turn the route. */
function simplify(pts: Pt[]): Pt[] {
  const out: Pt[] = [];
  for (const p of pts) {
    const a = out[out.length - 2];
    const b = out[out.length - 1];
    if (b && Math.abs(b.x - p.x) < 0.01 && Math.abs(b.y - p.y) < 0.01) continue;
    if (a && b && ((Math.abs(a.x - b.x) < 0.01 && Math.abs(b.x - p.x) < 0.01) || (Math.abs(a.y - b.y) < 0.01 && Math.abs(b.y - p.y) < 0.01))) {
      out[out.length - 1] = p;
      continue;
    }
    out.push(p);
  }
  return out;
}
