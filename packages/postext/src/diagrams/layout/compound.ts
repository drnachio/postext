// Groups laid out in a direction of their own (#2429): Mermaid's
// `direction LR` inside a subgraph of a `flowchart TB`. Such a group is
// laid out alone, in its direction, and stands in its parent's layout as
// one node of its size; its box, nodes, inner groups and edges are then
// moved to where that node stands. An edge between a node inside and one
// outside is laid out in the parent to the group's box, and goes on inside
// it to its node with a short leg. Groups that keep their parent's
// direction are laid out with it, as before.
import type { GraphDirection } from '../model.js';
import type { Pt } from '../paint/drawing.js';
import { layered, type Box, type LayoutClusterIn, type LayoutEdgeIn, type LayoutNodeIn, type LayoutOptions, type LayoutOut } from './layered.js';
import type { RoutedEdge } from './route.js';

export interface CompoundClusterIn extends LayoutClusterIn {
  /** The direction the group's own ranks run in, when it sets one. */
  direction?: GraphDirection;
}

const BLOCK = '\u0000block:';

/** {@link layered}, with groups that set another direction laid out in it. */
export function layeredCompound(nodesIn: readonly LayoutNodeIn[], edgesIn: readonly LayoutEdgeIn[], clustersIn: readonly CompoundClusterIn[], opt: LayoutOptions): LayoutOut {
  const byId = new Map(clustersIn.map((c) => [c.id, c]));
  const ancestors = (c: CompoundClusterIn): CompoundClusterIn[] => {
    const out: CompoundClusterIn[] = [];
    for (let p = c.parent ? byId.get(c.parent) : undefined, k = 0; p && k < 64; p = p.parent ? byId.get(p.parent) : undefined, k++) out.push(p);
    return out;
  };
  const turns = (c: CompoundClusterIn) => c.direction !== undefined && c.direction !== opt.direction;
  const blocks = clustersIn.filter((c) => turns(c) && !ancestors(c).some(turns));
  if (blocks.length === 0) return layered(nodesIn, edgesIn, clustersIn, opt);
  const blockIds = new Set(blocks.map((b) => b.id));

  /** The block a group (or a node's group) stands in, if any. */
  const blockOf = (c: string | undefined): string | undefined => {
    let found: string | undefined;
    for (let g = c ? byId.get(c) : undefined, k = 0; g && k < 64; g = g.parent ? byId.get(g.parent) : undefined, k++) if (blockIds.has(g.id)) found = g.id;
    return found;
  };
  const nodeBlock = new Map<string, string>();
  for (const n of nodesIn) { const b = blockOf(n.cluster); if (b) nodeBlock.set(n.id, b); }
  const endOf = (id: string) => { const b = nodeBlock.get(id); return b ? BLOCK + b : id; };

  // Each block alone, in its own direction.
  const pad = opt.clusterPad;
  const inner = new Map<string, LayoutOut>();
  const sizeOf = new Map<string, { w: number; h: number }>();
  for (const b of blocks) {
    const ns = nodesIn.filter((n) => nodeBlock.get(n.id) === b.id).map((n) => {
      const { cluster, ...rest } = n;
      return cluster === b.id ? rest : { ...n };
    });
    const ids = new Set(ns.map((n) => n.id));
    const es = edgesIn.filter((e) => ids.has(e.from) && ids.has(e.to));
    const cs = clustersIn.filter((c) => c.id !== b.id && blockOf(c.id) === b.id).map((c) => {
      const { parent, ...rest } = c;
      return parent === b.id ? rest : { ...c };
    });
    const nudge = opt.nudge ? new Map([...opt.nudge].filter(([id]) => ids.has(id))) : undefined;
    const lay = layeredCompound(ns, es, cs, { ...opt, direction: b.direction!, ...(nudge && nudge.size ? { nudge } : { nudge: undefined }) });
    inner.set(b.id, lay);
    sizeOf.set(b.id, { w: Math.max(lay.width, b.titleW) + 2 * pad, h: lay.height + 2 * pad + b.titleH });
  }

  // The parent's layout, each block one node.
  const outerNodes: LayoutNodeIn[] = nodesIn.filter((n) => !nodeBlock.has(n.id));
  for (const b of blocks) {
    const s = sizeOf.get(b.id)!;
    outerNodes.push({ id: BLOCK + b.id, w: s.w, h: s.h, ...(b.parent && byId.has(b.parent) ? { cluster: b.parent } : {}) });
  }
  const outerEdges: LayoutEdgeIn[] = [];
  for (const e of edgesIn) {
    const from = endOf(e.from);
    const to = endOf(e.to);
    if (from === to && from !== e.from) continue;
    outerEdges.push(from === e.from && to === e.to ? e : { ...e, from, to });
  }
  const outerClusters = clustersIn.filter((c) => !blockIds.has(c.id) && blockOf(c.id) === undefined);
  const outerNudge = opt.nudge ? new Map([...opt.nudge].filter(([id]) => !nodeBlock.has(id))) : undefined;
  const outer = layered(outerNodes, outerEdges, outerClusters, { ...opt, ...(outerNudge && outerNudge.size ? { nudge: outerNudge } : { nudge: undefined }) });

  const result: LayoutOut = { width: outer.width, height: outer.height, nodes: new Map(), clusters: new Map(outer.clusters), edges: new Map() };
  for (const [id, box] of outer.nodes) if (!id.startsWith(BLOCK)) result.nodes.set(id, box);
  for (const b of blocks) {
    const at = outer.nodes.get(BLOCK + b.id)!;
    const lay = inner.get(b.id)!;
    const left = at.x - at.w / 2;
    const top = at.y - at.h / 2;
    const dx = left + pad + (at.w - 2 * pad - lay.width) / 2;
    const dy = top + pad + b.titleH;
    const mv = (p: Pt): Pt => ({ x: p.x + dx, y: p.y + dy });
    result.clusters.set(b.id, { x: left, y: top, w: at.w, h: at.h });
    for (const [id, box] of lay.clusters) result.clusters.set(id, { ...box, x: box.x + dx, y: box.y + dy });
    for (const [id, box] of lay.nodes) result.nodes.set(id, { ...box, x: box.x + dx, y: box.y + dy });
    for (const [id, r] of lay.edges) {
      result.edges.set(id, {
        ...r, start: mv(r.start), end: mv(r.end), via: r.via.map(mv), ortho: r.ortho.map(mv),
        ...(r.label ? { label: mv(r.label) } : {}),
        direction: r.direction ?? b.direction!,
      });
    }
  }
  // Edges of the parent: those that end inside a block go on to their node.
  for (const e of outerEdges) {
    const r = outer.edges.get(e.id);
    if (!r) continue;
    const orig = edgesIn.find((x) => x.id === e.id)!;
    let out: RoutedEdge = r;
    if (e.to !== orig.to) out = enterBlock(out, result.nodes.get(orig.to)!, result.clusters.get(nodeBlock.get(orig.to)!)!, false);
    if (e.from !== orig.from) out = enterBlock(out, result.nodes.get(orig.from)!, result.clusters.get(nodeBlock.get(orig.from)!)!, true);
    result.edges.set(e.id, out);
  }
  return result;
}

/** `r`, which meets a block's box, carried on inside it to `node` (a
 *  centre and size). The orthogonal route's last run moves across to the
 *  node's line, so it turns in the gap outside the block and goes straight
 *  in, clear of the block's title; a spline passes the rim on the node's
 *  line. `start`: the edge leaves the node. */
function enterBlock(r: RoutedEdge, node: Box, block: Box, start: boolean): RoutedEdge {
  const tip = start ? r.start : r.end;
  // The way into the block, from its rim toward the node.
  const way = start ? { x: -r.startDir.x, y: -r.startDir.y } : r.endDir;
  const vertical = Math.abs(way.y) >= Math.abs(way.x);
  const sign = vertical ? Math.sign(way.y) || 1 : Math.sign(way.x) || 1;
  const A = (p: Pt) => (vertical ? p.y : p.x);
  const C = (p: Pt) => (vertical ? p.x : p.y);
  const at = (along: number, side: number): Pt => (vertical ? { x: side, y: along } : { x: along, y: side });
  const face = (vertical ? node.y : node.x) - sign * (vertical ? node.h : node.w) / 2;
  const across = vertical ? node.x : node.y;
  const near = (a: number, b: number) => Math.abs(a - b) < 0.5;
  // The orthogonal route, walked toward the block.
  const pts = start ? [...r.ortho].reverse() : [...r.ortho];
  const k = pts.length - 1;
  if (near(C(tip), across)) {
    pts[k] = at(face, across);
  } else if (k >= 2 && near(C(pts[k - 1]!), C(tip)) && near(A(pts[k - 2]!), A(pts[k - 1]!))) {
    pts[k - 1] = at(A(pts[k - 1]!), across);
    pts[k] = at(face, across);
  } else if (k === 1) {
    const turn = (A(pts[0]!) + A(tip)) / 2;
    pts.splice(1, 1, at(turn, C(pts[0]!)), at(turn, across), at(face, across));
  } else {
    // Halfway between the rim and the node, inside the block.
    const lo = vertical ? block.y : block.x;
    const hi = lo + (vertical ? block.h : block.w);
    const turn = Math.min(hi, Math.max(lo, (A(tip) + face) / 2));
    pts.push(at(turn, C(tip)), at(turn, across), at(face, across));
  }
  const dir = vertical ? { x: 0, y: sign } : { x: sign, y: 0 };
  const end = at(face, across);
  const rim = at(A(tip), across);
  if (start) return { ...r, start: end, startDir: { x: -dir.x, y: -dir.y }, ortho: pts.reverse(), via: [rim, ...r.via] };
  return { ...r, end, endDir: dir, ortho: pts, via: [...r.via, rim] };
}
