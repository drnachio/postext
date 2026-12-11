// Positions across the ranks (#1958). Each group is a band as wide as what
// it holds, the same band in every rank it crosses, so nothing outside a
// group stands inside its box. Bands are solved from the innermost out:
// at each level the loose items and the inner bands are placed left to
// right, then pulled toward the items they are linked to, twice (once
// packed from the left, once from the right) and averaged, so every gap
// holds and nothing drifts to one side.

export interface CrossItem {
  key: string;
  rank: number;
  cross: number;
  cluster?: string;
  node?: string;
  edge?: number;
  label?: boolean;
  margin?: number;
  x: number;
  order: number;
}

export interface CrossEntry {
  key: string;
}

interface Entry {
  key: string;
  item?: CrossItem;
  group?: string;
  width: number;
  /** Half the room kept free beside it. */
  half: number;
  left: number;
}

export function solveCross(
  ranks: readonly CrossItem[][],
  links: ReadonlyArray<[CrossItem, CrossItem]>,
  chainOf: (c: string | undefined) => string[],
  groups: readonly string[],
  padOf: (g: string) => { before: number; after: number; minWidth: number },
  nodeSep: number,
): CrossEntry[] {
  const linked = new Map<CrossItem, CrossItem[]>();
  for (const [a, b] of links) {
    (linked.get(a) ?? linked.set(a, []).get(a)!).push(b);
    (linked.get(b) ?? linked.set(b, []).get(b)!).push(a);
  }
  // Offsets of every item from the left edge of each group holding it.
  const offset = new Map<string, Map<CrossItem, number>>();
  const width = new Map<string, number>();
  const present = new Set<string>();
  for (const rank of ranks) for (const it of rank) for (const g of chainOf(it.cluster)) present.add(g);
  const depthOf = (g: string) => chainOf(g).length;
  const order = groups.filter((g) => present.has(g)).sort((a, b) => depthOf(b) - depthOf(a));
  const halfOf = (it: CrossItem) => (it.margin ?? 0) + (it.node !== undefined || it.label ? nodeSep / 2 : it.edge !== undefined ? nodeSep / 4 : 0);

  const solveLevel = (level: string | undefined): { entries: Entry[]; offsets: Map<CrossItem, number>; width: number } => {
    const depth = level === undefined ? 0 : chainOf(level).length;
    const entryOf = new Map<string, Entry>();
    const rows: Entry[][] = [];
    const memberEntry = new Map<CrossItem, Entry>();
    for (const rank of ranks) {
      const row: Entry[] = [];
      for (const it of rank) {
        const chain = chainOf(it.cluster);
        if (level !== undefined && chain[depth - 1] !== level) continue;
        const child = chain[depth];
        let e: Entry;
        if (child !== undefined) {
          e = entryOf.get(child) ?? { key: `g:${child}`, group: child, width: width.get(child) ?? 0, half: nodeSep / 2, left: 0 };
          entryOf.set(child, e);
        } else {
          e = { key: it.key, item: it, width: it.cross, half: halfOf(it), left: 0 };
          entryOf.set(it.key, e);
        }
        memberEntry.set(it, e);
        if (row[row.length - 1] !== e) row.push(e);
      }
      if (row.length) rows.push(row);
    }
    const entries = [...entryOf.values()];
    // Constraints: a right neighbour at least this far from the left edge.
    const right = new Map<Entry, Array<{ e: Entry; gap: number }>>();
    const left = new Map<Entry, Array<{ e: Entry; gap: number }>>();
    for (const row of rows) for (let i = 0; i + 1 < row.length; i++) {
      const a = row[i]!;
      const b = row[i + 1]!;
      const gap = a.width + a.half + b.half;
      (right.get(a) ?? right.set(a, []).get(a)!).push({ e: b, gap });
      (left.get(b) ?? left.set(b, []).get(b)!).push({ e: a, gap });
    }
    // Topological order of "stands left of".
    const indeg = new Map<Entry, number>(entries.map((e) => [e, left.get(e)?.length ?? 0]));
    const topo: Entry[] = [];
    const queue = entries.filter((e) => indeg.get(e) === 0);
    while (queue.length) {
      const e = queue.shift()!;
      topo.push(e);
      for (const { e: n } of right.get(e) ?? []) {
        indeg.set(n, indeg.get(n)! - 1);
        if (indeg.get(n) === 0) queue.push(n);
      }
    }
    // A cycle cannot happen (groups keep one order in every rank), but a
    // left-over entry is still placed.
    for (const e of entries) if (!topo.includes(e)) topo.push(e);
    const memberOffset = (e: Entry, it: CrossItem) => (e.item ? e.width / 2 : offset.get(e.group!)?.get(it) ?? e.width / 2);
    // Packed from the left.
    for (const e of topo) {
      let l = 0;
      for (const { e: p, gap } of left.get(e) ?? []) l = Math.max(l, p.left + gap);
      e.left = l;
    }
    const centreOf = (it: CrossItem) => {
      const e = memberEntry.get(it);
      return e ? e.left + memberOffset(e, it) : undefined;
    };
    const membersOf = new Map<Entry, CrossItem[]>();
    for (const [it, e] of memberEntry) (membersOf.get(e) ?? membersOf.set(e, []).get(e)!).push(it);
    // A link pulls harder the more of it is edge: two points of one long
    // edge pull hardest, so long edges run straight (Sugiyama's priority).
    const weightOf = (a: CrossItem, b: CrossItem) => {
      const da = a.node === undefined && !a.label;
      const db = b.node === undefined && !b.label;
      return da && db ? 8 : da || db ? 2 : 1;
    };
    // Rounds of averaging, then rounds where each point goes to the median
    // of what it is linked to, so a chain lines up with one of its ends
    // rather than splitting the difference.
    const ROUNDS = 40;
    const MEDIAN_ROUNDS = 8;
    for (let iter = 0; iter < ROUNDS + MEDIAN_ROUNDS; iter++) {
      const median = iter >= ROUNDS;
      const desire = new Map<Entry, number>();
      for (const e of entries) {
        let sum = 0;
        let n = 0;
        const wanted: Array<{ x: number; w: number }> = [];
        for (const it of membersOf.get(e) ?? []) {
          for (const other of linked.get(it) ?? []) {
            const oe = memberEntry.get(other);
            if (!oe || oe === e) continue;
            const x = centreOf(other)! - memberOffset(e, it);
            const w = weightOf(it, other);
            sum += x * w;
            n += w;
            wanted.push({ x, w });
          }
        }
        if (!n) { desire.set(e, e.left); continue; }
        if (!median) { desire.set(e, sum / n); continue; }
        wanted.sort((p, q) => p.x - q.x);
        let acc = 0;
        let pick = wanted[0]!.x;
        for (const wv of wanted) { acc += wv.w; if (acc * 2 >= n) { pick = wv.x; break; } }
        desire.set(e, pick);
      }
      const a = new Map<Entry, number>();
      for (const e of topo) {
        let l = desire.get(e)!;
        for (const { e: p, gap } of left.get(e) ?? []) l = Math.max(l, a.get(p)! + gap);
        a.set(e, l);
      }
      const b = new Map<Entry, number>();
      for (let i = topo.length - 1; i >= 0; i--) {
        const e = topo[i]!;
        let l = desire.get(e)!;
        for (const { e: s, gap } of right.get(e) ?? []) l = Math.min(l, b.get(s)! - gap);
        b.set(e, l);
      }
      // Half a step: plain averaging swings a chain's two ends past each
      // other round after round and never settles.
      for (const e of entries) e.left = (e.left + (a.get(e)! + b.get(e)!) / 2) / 2;
    }
    let min = Infinity;
    let max = -Infinity;
    for (const e of entries) { min = Math.min(min, e.left); max = Math.max(max, e.left + e.width); }
    if (!Number.isFinite(min)) { min = 0; max = 0; }
    for (const e of entries) e.left -= min;
    const offsets = new Map<CrossItem, number>();
    for (const [it, e] of memberEntry) offsets.set(it, e.left + memberOffset(e, it));
    return { entries, offsets, width: max - min };
  };

  for (const g of order) {
    const r = solveLevel(g);
    const p = padOf(g);
    let w = p.before + r.width + p.after;
    let shift = p.before;
    if (w < p.minWidth) { shift += (p.minWidth - w) / 2; w = p.minWidth; }
    const offs = new Map<CrossItem, number>();
    for (const [it, o] of r.offsets) offs.set(it, o + shift);
    offset.set(g, offs);
    width.set(g, w);
  }
  const root = solveLevel(undefined);
  for (const [it, x] of root.offsets) it.x = x;
  return root.entries.map((e) => ({ key: e.key }));
}
