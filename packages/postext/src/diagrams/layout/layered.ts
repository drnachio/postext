// A layered (Sugiyama) layout for graph diagrams (#1958): cycles broken,
// nodes ranked, long edges split by dummy points, ranks ordered to cut
// crossings with groups kept together, coordinates balanced toward each
// node's neighbours inside non-overlapping group bands, and edges routed
// through ports and tracks. Postext's own, MIT, synchronous and the same
// in the browser, Node and the command line.
//
// The work runs in "internal" coordinates where ranks go down (y) and the
// order runs across (x); `transform` turns them to the diagram's direction.
import type { GraphDirection } from '../model.js';
import type { Pt } from '../paint/drawing.js';
import { orderRanks, type OrderItem } from './order.js';
import { solveCross } from './cross.js';
import { straighten } from './straighten.js';
import { gapForTracks, routeEdges, type RoutedEdge } from './route.js';

export interface LayoutNodeIn {
  id: string;
  /** Size in the final drawing. */
  w: number;
  h: number;
  cluster?: string;
  /** Half-extent along the rank axis at a cross offset from the centre,
   *  in internal coordinates (a diamond is shorter away from its middle). */
  extent?: (dx: number, halfCross: number, halfRank: number) => number;
  /** Room kept free on both sides across the ranks (a loop beside it). */
  margin?: number;
  /** A decision (diamond, hexagon): with several ways out, the outer ones
   *  leave from its side corners. */
  sidePorts?: boolean;
}

export interface LayoutEdgeIn {
  id: number;
  from: string;
  to: string;
  minLen: number;
  /** The label's size in the final drawing. */
  label?: { w: number; h: number };
  /** Mermaid's `~~~` (#2429): ranks and orders its ends like any edge,
   *  but takes no room across the ranks and is not routed. */
  invisible?: boolean;
}

export interface LayoutClusterIn {
  id: string;
  parent?: string;
  /** Room the title takes at the top of the box (final coordinates). */
  titleW: number;
  titleH: number;
}

export interface LayoutOptions {
  direction: GraphDirection;
  nodeSep: number;
  rankSep: number;
  clusterPad: number;
  /** Nodes moved by hand from where the layout puts them (#1972), in the
   *  final drawing's px: edges and groups follow them. */
  nudge?: ReadonlyMap<string, Pt>;
}

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface LayoutOut {
  width: number;
  height: number;
  /** Node centres and sizes. */
  nodes: Map<string, Box>;
  /** Group boxes, top-left. */
  clusters: Map<string, Box>;
  edges: Map<number, RoutedEdge>;
}

/** An item of a rank: a node, a point of a long edge, a group's placeholder. */
export interface Item {
  key: string;
  rank: number;
  /** Size across the ranks and along them, internal. */
  cross: number;
  along: number;
  cluster?: string;
  node?: string;
  edge?: number;
  /** The edge's label stands here. */
  label?: boolean;
  /** Room kept free on both sides across the ranks. */
  margin?: number;
  /** A point of an invisible edge: there while the ranks are ordered. */
  strut?: boolean;
  x: number;
  y: number;
  order: number;
}

export function layered(nodesIn: readonly LayoutNodeIn[], edgesIn: readonly LayoutEdgeIn[], clustersIn: readonly LayoutClusterIn[], opt: LayoutOptions): LayoutOut {
  const sideways = opt.direction === 'LR' || opt.direction === 'RL';
  const nodeIds = new Set(nodesIn.map((n) => n.id));
  const clusterOf = new Map<string, LayoutClusterIn>(clustersIn.map((c) => [c.id, c]));
  const parentOf = (c: string | undefined) => (c ? clusterOf.get(c)?.parent : undefined);
  const chainOf = (c: string | undefined): string[] => {
    const out: string[] = [];
    for (let g = c, k = 0; g !== undefined && clusterOf.has(g) && k < 64; g = parentOf(g), k++) out.unshift(g);
    return out;
  };
  const lca = (a: string | undefined, b: string | undefined): string | undefined => {
    const ca = chainOf(a);
    const cb = chainOf(b);
    let common: string | undefined;
    for (let i = 0; i < Math.min(ca.length, cb.length) && ca[i] === cb[i]; i++) common = ca[i];
    return common;
  };

  // ---- cycles: a depth-first walk reverses the edges that close one.
  const edges = edgesIn.filter((e) => nodeIds.has(e.from) && nodeIds.has(e.to) && e.from !== e.to);
  const out = new Map<string, LayoutEdgeIn[]>();
  for (const n of nodesIn) out.set(n.id, []);
  for (const e of edges) out.get(e.from)!.push(e);
  const reversed = new Set<number>();
  const state = new Map<string, 1 | 2>();
  const visit = (v: string) => {
    state.set(v, 1);
    for (const e of out.get(v)!) {
      const s = state.get(e.to);
      if (s === 1) reversed.add(e.id);
      else if (s === undefined) visit(e.to);
    }
    state.set(v, 2);
  };
  for (const n of nodesIn) if (!state.has(n.id)) visit(n.id);
  const dir = (e: LayoutEdgeIn) => (reversed.has(e.id) ? { from: e.to, to: e.from } : { from: e.from, to: e.to });

  // ---- ranks: longest path, every length doubled so a label has a rank
  // of its own between its ends; sources then pulled down to their first
  // successor.
  const len = (e: LayoutEdgeIn) => Math.max(1, Math.round(e.minLen)) * 2;
  const preds = new Map<string, LayoutEdgeIn[]>();
  const succs = new Map<string, LayoutEdgeIn[]>();
  for (const n of nodesIn) { preds.set(n.id, []); succs.set(n.id, []); }
  for (const e of edges) { const d = dir(e); succs.get(d.from)!.push(e); preds.get(d.to)!.push(e); }
  const topo: string[] = [];
  const indeg = new Map<string, number>(nodesIn.map((n) => [n.id, preds.get(n.id)!.length]));
  const queue = nodesIn.filter((n) => indeg.get(n.id) === 0).map((n) => n.id);
  while (queue.length) {
    const v = queue.shift()!;
    topo.push(v);
    for (const e of succs.get(v)!) {
      const t = dir(e).to;
      indeg.set(t, indeg.get(t)! - 1);
      if (indeg.get(t) === 0) queue.push(t);
    }
  }
  const rank = new Map<string, number>();
  for (const v of topo) {
    let r = 0;
    for (const e of preds.get(v)!) r = Math.max(r, rank.get(dir(e).from)! + len(e));
    rank.set(v, r);
  }
  for (let i = topo.length - 1; i >= 0; i--) {
    const v = topo[i]!;
    if (preds.get(v)!.length > 0 || succs.get(v)!.length === 0) continue;
    let r = Infinity;
    for (const e of succs.get(v)!) r = Math.min(r, rank.get(dir(e).to)! - len(e));
    if (Number.isFinite(r) && r > rank.get(v)!) rank.set(v, r);
  }
  // A node with more edges going out than coming in moves down as far as
  // its successors let it: its edges get shorter in all (a step of network
  // simplex, #1970). Longest path already sets every other node as high as
  // it can go.
  for (let pass = 0; pass < 8; pass++) {
    let moved = false;
    for (let i = topo.length - 1; i >= 0; i--) {
      const v = topo[i]!;
      const outs = succs.get(v)!;
      if (outs.length === 0 || preds.get(v)!.length >= outs.length) continue;
      let r = Infinity;
      for (const e of outs) r = Math.min(r, rank.get(dir(e).to)! - len(e));
      if (Number.isFinite(r) && r > rank.get(v)!) { rank.set(v, r); moved = true; }
    }
    if (!moved) break;
  }
  // A node with no edge inside a group stands in the group's first rank
  // that holds a linked member, not in the first rank of all (#2429): a
  // group pushed down by an edge (a `~~~` strut under the one above)
  // keeps its members together instead of reaching up beside it.
  for (const n of nodesIn) {
    if (!n.cluster || !clusterOf.has(n.cluster) || preds.get(n.id)!.length || succs.get(n.id)!.length) continue;
    let first = Infinity;
    for (const m of nodesIn) {
      if (m.cluster !== n.cluster || (!preds.get(m.id)!.length && !succs.get(m.id)!.length)) continue;
      first = Math.min(first, rank.get(m.id)!);
    }
    if (Number.isFinite(first)) rank.set(n.id, first);
  }
  const maxRank = Math.max(0, ...rank.values());

  // ---- items: nodes, the points of edges over more than one rank, and a
  // placeholder in each rank a group crosses with nothing of its own.
  const items: Item[] = [];
  const byNode = new Map<string, Item>();
  for (const n of nodesIn) {
    const it: Item = { key: `n:${n.id}`, rank: rank.get(n.id)!, cross: sideways ? n.h : n.w, along: sideways ? n.w : n.h, ...(n.cluster && clusterOf.has(n.cluster) ? { cluster: n.cluster } : {}), node: n.id, ...(n.margin ? { margin: n.margin } : {}), x: 0, y: 0, order: 0 };
    items.push(it);
    byNode.set(n.id, it);
  }
  const chains = new Map<number, Item[]>();
  for (const e of edges) {
    const d = dir(e);
    const r0 = rank.get(d.from)!;
    const r1 = rank.get(d.to)!;
    const cluster = lca(byNode.get(d.from)!.cluster, byNode.get(d.to)!.cluster);
    const chain: Item[] = [];
    const mid = Math.round((r0 + r1) / 2);
    for (let r = r0 + 1; r < r1; r++) {
      const label = e.label && !e.invisible && r === mid;
      const it: Item = {
        key: `e:${e.id}:${r}`, rank: r,
        cross: label ? (sideways ? e.label!.h : e.label!.w) : 0,
        along: label ? (sideways ? e.label!.w : e.label!.h) : 0,
        ...(cluster ? { cluster } : {}), edge: e.id, ...(label ? { label: true } : {}), ...(e.invisible ? { strut: true } : {}), x: 0, y: 0, order: 0,
      };
      items.push(it);
      chain.push(it);
    }
    chains.set(e.id, chain);
  }
  const range = new Map<string, [number, number]>();
  const widen = (c: string | undefined, r: number) => {
    for (const g of chainOf(c)) {
      const cur = range.get(g);
      range.set(g, cur ? [Math.min(cur[0], r), Math.max(cur[1], r)] : [r, r]);
    }
  };
  for (const it of items) if (!it.strut) widen(it.cluster, it.rank);
  for (const [g, [a, b]] of range) {
    for (let r = a; r <= b; r++) {
      const has = items.some((it) => it.rank === r && chainOf(it.cluster).includes(g));
      if (!has) items.push({ key: `p:${g}:${r}`, rank: r, cross: 0, along: 0, cluster: g, x: 0, y: 0, order: 0 });
    }
  }

  // ---- order.
  const ranks: Item[][] = Array.from({ length: maxRank + 1 }, () => []);
  for (const it of items) ranks[it.rank]!.push(it);
  const links: Array<[Item, Item]> = [];
  for (const e of edges) {
    const d = dir(e);
    const path = [byNode.get(d.from)!, ...chains.get(e.id)!, byNode.get(d.to)!];
    for (let i = 0; i + 1 < path.length; i++) links.push([path[i]!, path[i + 1]!]);
  }
  orderRanks(ranks as OrderItem[][], links as Array<[OrderItem, OrderItem]>, chainOf, nodesIn.map((n) => n.id));
  // The points of invisible edges leave once the ranks are ordered (#2429):
  // their ends still pull toward each other across the ranks, and nothing
  // keeps room for a line that is not drawn.
  if (edges.some((e) => e.invisible)) {
    for (const rank of ranks) {
      const kept = rank.filter((it) => !it.strut);
      if (kept.length === rank.length) continue;
      rank.splice(0, rank.length, ...kept);
      rank.forEach((it, i) => { it.order = i; });
    }
    for (let i = items.length - 1; i >= 0; i--) if (items[i]!.strut) items.splice(i, 1);
    const shown = links.filter(([a, b]) => !a.strut && !b.strut);
    for (const e of edges) if (e.invisible) { const d = dir(e); shown.push([byNode.get(d.from)!, byNode.get(d.to)!]); }
    links.splice(0, links.length, ...shown);
  }
  const drawn = edges.filter((e) => !e.invisible);

  // ---- across: group bands solved from the innermost out.
  const pad = opt.clusterPad;
  const titleOf = (g: string) => clusterOf.get(g)!;
  const crossPad = (g: string): [number, number] => {
    const c = titleOf(g);
    if (sideways) return [pad + c.titleH, pad];
    return [pad, pad];
  };
  solveCross(ranks, links, chainOf, clustersIn.map((c) => c.id), (g) => {
    const [a, b] = crossPad(g);
    const c = titleOf(g);
    return { before: a, after: b, minWidth: (sideways ? c.titleH : c.titleW) + 2 * pad };
  }, opt.nodeSep);
  const nodeById = new Map(nodesIn.map((n) => [n.id, n]));
  straighten(ranks, links, chainOf, opt.nodeSep, pad, (node, it) => {
    const n = nodeById.get(node.node!)!;
    return n.extent === undefined || (n.sidePorts === true && it.rank > node.rank);
  });

  // ---- along: rank lines, with room for group titles and paddings.
  const along: number[] = ranks.map((r) => r.reduce((m, it) => Math.max(m, it.along), 0));
  const startsAt = new Map<number, number>();
  const endsAt = new Map<number, number>();
  const depthStart = new Map<string, number>();
  const depthEnd = new Map<string, number>();
  const groups = [...range.keys()].sort((a, b) => chainOf(b).length - chainOf(a).length);
  for (const g of groups) {
    const [a, b] = range.get(g)!;
    const kidsStart = groups.filter((k) => parentOf(k) === g && range.get(k)![0] === a).map((k) => depthStart.get(k)!);
    const kidsEnd = groups.filter((k) => parentOf(k) === g && range.get(k)![1] === b).map((k) => depthEnd.get(k)!);
    const c = titleOf(g);
    // The title stands at the top of the box: the start of the ranks, or
    // their end when they run up (`BT`); across them when they run sideways.
    const headRoom = sideways || opt.direction === 'BT' ? pad : pad + c.titleH;
    const footRoom = opt.direction === 'BT' ? pad + c.titleH : pad;
    depthStart.set(g, Math.max(0, ...kidsStart) + headRoom);
    depthEnd.set(g, Math.max(0, ...kidsEnd) + footRoom);
    startsAt.set(a, Math.max(startsAt.get(a) ?? 0, depthStart.get(g)!));
    endsAt.set(b, Math.max(endsAt.get(b) ?? 0, depthEnd.get(g)!));
  }
  const ys: number[] = [];
  let y = (startsAt.get(0) ?? 0) + along[0]! / 2;
  for (let r = 0; r <= maxRank; r++) {
    if (r > 0) {
      const gap = Math.max(opt.rankSep / 2, (endsAt.get(r - 1) ?? 0) + (startsAt.get(r) ?? 0) + opt.rankSep / 4);
      y += along[r - 1]! / 2 + gap + along[r]! / 2;
    }
    ys.push(y);
  }
  for (const it of items) it.y = ys[it.rank]!;
  // A gap that holds horizontal legs deepens to fit them (#2097):
  // where the legs run across does not depend on the ranks' depth.
  const tracks = new Map<number, number>();
  routeEdges({ edges: drawn, reversed, chains, byNode, nodesIn, ranks, ys, along, rankSep: opt.rankSep, nodeSep: opt.nodeSep, maxRank, dir: (e) => dir(e), tracks });
  let push = 0;
  for (let r = 0; r <= maxRank; r++) {
    if (r > 0) {
      const room = ys[r]! - ys[r - 1]! - along[r - 1]! / 2 - along[r]! / 2 + push;
      push += Math.max(0, gapForTracks(tracks.get(r - 1) ?? 0, opt.rankSep) - room);
    }
    ys[r] = ys[r]! + push;
  }
  if (push) for (const it of items) it.y = ys[it.rank]!;
  // Layout hints (#1972): a node moved by hand, turned into the internal
  // frame (ranks down), before the group boxes and the edges are made.
  if (opt.nudge) {
    for (const [id, d] of opt.nudge) {
      const it = byNode.get(id);
      if (!it) continue;
      const k = internalOf(d, opt.direction);
      it.x += k.x;
      it.y += k.y;
    }
  }

  // ---- group boxes, internal.
  const boxes = new Map<string, Box>();
  for (const g of groups) {
    const [a, b] = range.get(g)!;
    const members = items.filter((it) => chainOf(it.cluster).includes(g));
    const [cpA, cpB] = crossPad(g);
    let x0 = Infinity;
    let x1 = -Infinity;
    for (const it of members) { x0 = Math.min(x0, it.x - it.cross / 2); x1 = Math.max(x1, it.x + it.cross / 2); }
    // Inner groups are inside: their boxes widen this one.
    for (const k of groups) if (parentOf(k) === g && boxes.has(k)) { const kb = boxes.get(k)!; x0 = Math.min(x0, kb.x); x1 = Math.max(x1, kb.x + kb.w); }
    x0 -= cpA;
    x1 += cpB;
    const c = titleOf(g);
    const minW = (sideways ? c.titleH : c.titleW) + 2 * pad;
    if (x1 - x0 < minW) x1 = x0 + minW;
    let y0 = ys[a]! - along[a]! / 2 - depthStart.get(g)!;
    let y1 = ys[b]! + along[b]! / 2 + depthEnd.get(g)!;
    // A member moved by hand along the ranks keeps inside its group.
    if (opt.nudge) for (const it of members) {
      if (!it.node || !opt.nudge.has(it.node)) continue;
      y0 = Math.min(y0, it.y - it.along / 2 - depthStart.get(g)!);
      y1 = Math.max(y1, it.y + it.along / 2 + depthEnd.get(g)!);
    }
    boxes.set(g, { x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
  }

  // ---- edges, internal.
  const routed = routeEdges({
    edges: drawn, reversed, chains, byNode, nodesIn, ranks, ys, along, rankSep: opt.rankSep, nodeSep: opt.nodeSep, maxRank,
    dir: (e) => dir(e),
  });

  // ---- bounds and the turn to the diagram's direction.
  let minX = Infinity; let minY = Infinity; let maxX = -Infinity; let maxY = -Infinity;
  const grow = (x0: number, y0: number, x1: number, y1: number) => { minX = Math.min(minX, x0); minY = Math.min(minY, y0); maxX = Math.max(maxX, x1); maxY = Math.max(maxY, y1); };
  for (const it of items) if (it.node || it.label) grow(it.x - it.cross / 2 - (it.margin ?? 0), it.y - it.along / 2, it.x + it.cross / 2 + (it.margin ?? 0), it.y + it.along / 2);
  for (const b of boxes.values()) grow(b.x, b.y, b.x + b.w, b.y + b.h);
  for (const r of routed.values()) for (const p of [...r.ortho, ...r.via, r.start, r.end]) grow(p.x, p.y, p.x, p.y);
  if (!Number.isFinite(minX)) { minX = 0; minY = 0; maxX = 0; maxY = 0; }
  const W = maxX - minX;
  const H = maxY - minY;
  const tp = (p: Pt): Pt => {
    const x = p.x - minX;
    const yy = p.y - minY;
    switch (opt.direction) {
      case 'TB': return { x, y: yy };
      case 'BT': return { x, y: H - yy };
      case 'LR': return { x: yy, y: x };
      case 'RL': return { x: H - yy, y: x };
    }
  };
  const tbox = (b: Box): Box => {
    const a = tp({ x: b.x, y: b.y });
    const c = tp({ x: b.x + b.w, y: b.y + b.h });
    return { x: Math.min(a.x, c.x), y: Math.min(a.y, c.y), w: Math.abs(c.x - a.x), h: Math.abs(c.y - a.y) };
  };
  const result: LayoutOut = { width: sideways ? H : W, height: sideways ? W : H, nodes: new Map(), clusters: new Map(), edges: new Map() };
  for (const n of nodesIn) {
    const it = byNode.get(n.id)!;
    const c = tp({ x: it.x, y: it.y });
    result.nodes.set(n.id, { x: c.x, y: c.y, w: n.w, h: n.h });
  }
  for (const [g, b] of boxes) result.clusters.set(g, tbox(b));
  for (const [id, r] of routed) {
    result.edges.set(id, {
      ...r,
      start: tp(r.start), end: tp(r.end), via: r.via.map(tp), ortho: r.ortho.map(tp),
      ...(r.label ? { label: tp(r.label) } : {}),
      startDir: turn(r.startDir, opt.direction), endDir: turn(r.endDir, opt.direction),
    });
  }
  return result;
}

/** A move in the final drawing as a move in internal coordinates (the
 *  inverse of the turn the points take). */
function internalOf(d: Pt, direction: GraphDirection): Pt {
  switch (direction) {
    case 'TB': return d;
    case 'BT': return { x: d.x, y: -d.y };
    case 'LR': return { x: d.y, y: d.x };
    case 'RL': return { x: d.y, y: -d.x };
  }
}

/** A unit direction in internal coordinates, turned like the points. */
function turn(d: Pt, direction: GraphDirection): Pt {
  switch (direction) {
    case 'TB': return d;
    case 'BT': return { x: d.x, y: -d.y };
    case 'LR': return { x: d.y, y: d.x };
    case 'RL': return { x: -d.y, y: d.x };
  }
}
