// A last pass across the ranks (#1970): an item moves onto the line of one
// of the items it is linked to when that lines up more of its edges and
// the room beside it allows, so a short edge that would jog a few points
// runs straight. Nothing changes rank order, and an item stays inside its
// groups and out of the groups it is not in.
import type { CrossItem } from './cross.js';

export function straighten(
  ranks: readonly CrossItem[][],
  links: ReadonlyArray<[CrossItem, CrossItem]>,
  chainOf: (c: string | undefined) => string[],
  nodeSep: number,
  clusterPad: number,
  /** Can `node`'s port slide toward `it` on its own (a box's can)? Lining
   *  up with such a node counts for less. */
  adapts: (node: CrossItem, it: CrossItem) => boolean,
): void {
  const linked = new Map<CrossItem, CrossItem[]>();
  for (const [a, b] of links) {
    (linked.get(a) ?? linked.set(a, []).get(a)!).push(b);
    (linked.get(b) ?? linked.set(b, []).get(b)!).push(a);
  }
  const halfOf = (it: CrossItem) => (it.margin ?? 0) + (it.node !== undefined || it.label ? nodeSep / 2 : it.edge !== undefined ? nodeSep / 4 : 0);
  const reach = nodeSep * 3;
  for (let round = 0; round < 4; round++) {
    // What each group holds, across all its ranks.
    const extent = new Map<string, [number, number]>();
    for (const rank of ranks) for (const it of rank) {
      if (it.node === undefined && it.edge === undefined) continue;
      for (const g of chainOf(it.cluster)) {
        const cur = extent.get(g);
        const a = it.x - it.cross / 2 - (it.margin ?? 0);
        const b = it.x + it.cross / 2 + (it.margin ?? 0);
        extent.set(g, cur ? [Math.min(cur[0], a), Math.max(cur[1], b)] : [a, b]);
      }
    }
    // The edge a neighbour keeps free toward `it`: its own, or that of the
    // outermost group it stands in that `it` does not.
    const wall = (it: CrossItem, n: CrossItem, side: -1 | 1): number => {
      const mine = chainOf(it.cluster);
      const theirs = chainOf(n.cluster).find((g) => !mine.includes(g));
      if (theirs && extent.has(theirs)) {
        const [a, b] = extent.get(theirs)!;
        return side < 0 ? b + clusterPad + nodeSep / 2 : a - clusterPad - nodeSep / 2;
      }
      return side < 0 ? n.x + n.cross / 2 + halfOf(n) : n.x - n.cross / 2 - halfOf(n);
    };
    let moved = false;
    for (const rank of ranks) {
      for (let i = 0; i < rank.length; i++) {
        const it = rank[i]!;
        if (it.node === undefined && it.edge === undefined) continue;
        const ns = linked.get(it);
        if (!ns?.length) continue;
        const lined = (x: number) => ns.reduce((n, o) => n + (Math.abs(o.x - x) < 0.5 ? (o.node !== undefined && adapts(o, it) ? 0.4 : 1) : 0), 0);
        let lo = -Infinity;
        let hi = Infinity;
        for (let j = i - 1; j >= 0; j--) {
          const n = rank[j]!;
          if (n.node === undefined && n.edge === undefined) continue;
          lo = wall(it, n, -1) + it.cross / 2 + halfOf(it);
          break;
        }
        for (let j = i + 1; j < rank.length; j++) {
          const n = rank[j]!;
          if (n.node === undefined && n.edge === undefined) continue;
          hi = wall(it, n, 1) - it.cross / 2 - halfOf(it);
          break;
        }
        for (const g of chainOf(it.cluster)) {
          const e = extent.get(g);
          if (!e) continue;
          lo = Math.max(lo, e[0] + it.cross / 2 + (it.margin ?? 0));
          hi = Math.min(hi, e[1] - it.cross / 2 - (it.margin ?? 0));
        }
        let best = it.x;
        let bestN = lined(it.x);
        for (const o of ns) {
          const x = o.x;
          if (Math.abs(x - it.x) < 0.5 || Math.abs(x - it.x) > reach || x < lo - 0.01 || x > hi + 0.01) continue;
          const n = lined(x);
          if (n > bestN) { best = x; bestN = n; }
        }
        if (best !== it.x && bestN > lined(it.x) + 0.01) { it.x = best; moved = true; }
      }
    }
    if (!moved) break;
  }
}
