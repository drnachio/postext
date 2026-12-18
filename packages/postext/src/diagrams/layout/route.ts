// Edge routes of the layered layout (#1958), in internal coordinates
// (ranks going down). Each edge leaves its node through a port spread
// along the node's side in the order of where it is going, passes its
// points in the ranks between, and enters the target likewise. Orthogonal
// routes turn in the gap between two ranks on a track of their own, so
// two edges never run along each other. A port of a box stands over where
// its edge is going when the box reaches that far, so the edge runs
// straight; a decision's outer ways out leave from its side corners and
// turn once, as Mermaid draws them (#1970).
import type { Pt } from '../paint/drawing.js';
import type { GraphDirection } from '../model.js';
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
  /** The direction of the ranks it was laid out in, when that is not the
   *  diagram's: an edge inside a group that sets its own (#2429). */
  direction?: GraphDirection;
}

interface RouteInput {
  edges: readonly LayoutEdgeIn[];
  reversed: ReadonlySet<number>;
  chains: ReadonlyMap<number, Item[]>;
  byNode: ReadonlyMap<string, Item>;
  nodesIn: readonly LayoutNodeIn[];
  ranks: readonly Item[][];
  ys: readonly number[];
  along: readonly number[];
  rankSep: number;
  nodeSep: number;
  maxRank: number;
  dir: (e: LayoutEdgeIn) => { from: string; to: string };
  /** Filled with how many tracks each gap between ranks holds. */
  tracks?: Map<number, number>;
}

// The tracks of a gap keep off its rims, so an edge runs straight into its
// node far enough for an arrowhead and its turn, and stand apart from each
// other (#2097).
const rimClear = (rankSep: number) => rankSep * 0.35;
const trackStep = (rankSep: number) => rankSep * 0.2;

/** How deep a gap must be to hold `n` tracks. */
export function gapForTracks(n: number, rankSep: number): number {
  return n < 1 ? 0 : 2 * rimClear(rankSep) + (n - 1) * trackStep(rankSep);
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
  // Edges leaving a decision's side corner: -1 left, 1 right.
  const sideOf = new Map<number, number>();
  // Nothing of the node's rank stands between its corner and `x`.
  const clearTo = (it: Item, side: number, x: number): boolean => {
    const a = side < 0 ? x : it.x + it.cross / 2;
    const b = side < 0 ? it.x - it.cross / 2 : x;
    for (const o of input.ranks[it.rank] ?? []) {
      if (o === it || (o.node === undefined && o.edge === undefined)) continue;
      const half = o.cross / 2 + (o.margin ?? 0);
      if (o.x + half > a - 1 && o.x - half < b + 1) return false;
    }
    return true;
  };
  const spread = (node: string, list: Array<{ edge: number; toward: number }>, side: 'b' | 'a') => {
    const it = byNode.get(node)!;
    const n = nodeIn.get(node)!;
    list.sort((p, q) => p.toward - q.toward);
    if (side === 'b' && n.sidePorts && list.length > 1) {
      // Only toward what stands beyond the corner: what stands below the
      // decision leaves straight down from its outline instead.
      const reach = it.cross / 2;
      const first = list[0]!;
      const last = list[list.length - 1]!;
      for (const [p, s] of [[first, -1], [last, 1]] as const) {
        if (s * (p.toward - it.x) <= reach || !clearTo(it, s, p.toward)) continue;
        sideOf.set(p.edge, s);
        portX.set(`b:${p.edge}`, it.x + (s * it.cross) / 2);
      }
      list = list.filter((p) => !sideOf.has(p.edge));
    }
    const k = list.length;
    if (!k) return;
    // A node rounder than a box keeps its ports near the middle; a
    // decision's ways out stand over where they go, like a box's.
    const decision = side === 'b' && n.sidePorts === true;
    const round = n.extent !== undefined && !decision;
    const room = it.cross * (round ? 0.3 : decision ? 0.94 : 0.7);
    const step = k > 1 ? Math.min(room / (k - 1), input.nodeSep * 0.6) : 0;
    const even = list.map((_, i) => it.x + (i - (k - 1) / 2) * step);
    let at = even;
    if (!round) {
      // Over where each edge goes, as far as the box reaches, `step` apart.
      const lo = it.x - room / 2;
      const hi = it.x + room / 2;
      const want = list.map((p) => Math.min(hi, Math.max(lo, p.toward)));
      for (let i = 1; i < k; i++) want[i] = Math.max(want[i]!, want[i - 1]! + step);
      for (let i = k - 2; i >= 0; i--) want[i] = Math.min(want[i]!, want[i + 1]! - step);
      if (want[0]! >= lo - 0.01 && want[k - 1]! <= hi + 0.01) at = want;
    }
    list.forEach((p, i) => portX.set(`${side}:${p.edge}`, at[i]!));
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
    const start = sideOf.has(e.id) ? { x: sx, y: from.y } : { x: sx, y: from.y + ext(d.from, sx - from.x) };
    const end = { x: tx, y: to.y - ext(d.to, tx - to.x) };
    paths.set(e.id, [start, ...chains.get(e.id)!.map((it) => ({ x: it.x, y: it.y })), end]);
  }

  // Tracks: the horizontal legs in each gap between two ranks.
  interface Leg { edge: number; i: number; lo: number; hi: number; from: number; to: number }
  const legs = new Map<number, Leg[]>();
  for (const e of edges) {
    const pts = paths.get(e.id)!;
    const r0 = byNode.get(input.dir(e).from)!.rank;
    for (let i = 0; i + 1 < pts.length; i++) {
      const a = pts[i]!;
      const b = pts[i + 1]!;
      if (Math.abs(a.x - b.x) < 0.5 || (i === 0 && sideOf.has(e.id))) continue;
      const gap = r0 + i;
      (legs.get(gap) ?? legs.set(gap, []).get(gap)!).push({ edge: e.id, i, lo: Math.min(a.x, b.x), hi: Math.max(a.x, b.x), from: a.x, to: b.x });
    }
  }
  const trackY = new Map<string, number>();
  const near = input.nodeSep * 0.15;
  const inside = (x: number, l: Leg) => x > l.lo + 0.5 && x < l.hi - 0.5;
  // Crossings when `p` runs above `q`: q comes down through p's leg, or p
  // goes down through q's (#1970).
  const costAbove = (p: Leg, q: Leg) => (inside(q.from, p) ? 1 : 0) + (inside(p.to, q) ? 1 : 0);
  for (const [gap, list] of legs) {
    list.sort((p, q) => p.lo - q.lo || p.hi - q.hi);
    // Which of two overlapping legs runs above: the one that crosses less
    // so, else the one that starts further left.
    const above = new Map<Leg, Leg[]>();
    const indeg = new Map<Leg, number>(list.map((l) => [l, 0]));
    for (let x = 0; x < list.length; x++) for (let y = x + 1; y < list.length; y++) {
      const p = list[x]!;
      const q = list[y]!;
      if (q.lo >= p.hi + near || p.lo >= q.hi + near) continue;
      const [hi, lo] = costAbove(q, p) < costAbove(p, q) ? [q, p] : [p, q];
      (above.get(hi) ?? above.set(hi, []).get(hi)!).push(lo);
      indeg.set(lo, indeg.get(lo)! + 1);
    }
    const track = new Map<Leg, number>();
    const queue = list.filter((l) => indeg.get(l) === 0);
    const done = new Set<Leg>();
    while (done.size < list.length) {
      // A cycle of preferences: the first leg left goes next.
      const l = queue.shift() ?? list.find((m) => !done.has(m))!;
      if (done.has(l)) continue;
      done.add(l);
      if (!track.has(l)) track.set(l, 0);
      for (const m of above.get(l) ?? []) {
        if (done.has(m)) continue;
        track.set(m, Math.max(track.get(m) ?? 0, track.get(l)! + 1));
        indeg.set(m, indeg.get(m)! - 1);
        if (indeg.get(m) === 0) queue.push(m);
      }
    }
    const top = ys[gap]! + along[gap]! / 2;
    const bottom = ys[gap + 1]! - along[gap + 1]! / 2;
    const n = Math.max(0, ...track.values()) + 1;
    input.tracks?.set(gap, n);
    const lo = top + rimClear(input.rankSep);
    const hi = bottom - rimClear(input.rankSep);
    const fits = n > 1 && hi - lo >= (n - 1) * trackStep(input.rankSep) - 0.01;
    for (const leg of list) {
      const t = track.get(leg)!;
      trackY.set(`${leg.edge}:${leg.i}`, fits ? lo + ((hi - lo) * t) / (n - 1) : top + ((bottom - top) * (t + 1)) / (n + 1));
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
      if (i === 0 && sideOf.has(e.id)) ortho.push({ x: b.x, y: a.y });
      else if (y !== undefined) {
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
    const side = sideOf.get(e.id);
    // Out of a side corner the edge first runs across the ranks.
    const across: Pt | undefined = side === undefined ? undefined : { x: side, y: 0 };
    if (rev) {
      out.set(e.id, { start: pts[pts.length - 1]!, end: pts[0]!, startDir: { x: 0, y: -1 }, endDir: across ? { x: -across.x, y: 0 } : { x: 0, y: -1 }, via: pts.slice(1, -1).reverse(), ortho: simple.reverse(), label });
    } else {
      out.set(e.id, { start: pts[0]!, end: pts[pts.length - 1]!, startDir: across ?? down, endDir: down, via: pts.slice(1, -1), ortho: simple, label });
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
