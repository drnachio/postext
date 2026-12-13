// The order of each rank (#1958): barycentre sweeps down and up that cut
// edge crossings, every group kept in one run within each rank (a group
// inside a group too), the best order seen kept. After each sweep two
// neighbours in a rank trade places while that crosses fewer edges (the
// transpose step, #1970).

export interface OrderItem {
  key: string;
  rank: number;
  cluster?: string;
  node?: string;
  order: number;
}

/** Sort one rank by `bary`, each group's items kept together: the groups
 *  and loose items of a level sorted by the mean of what they hold. */
function sortRank(rank: OrderItem[], bary: Map<OrderItem, number>, chainOf: (c: string | undefined) => string[], seq: Map<string, number>): OrderItem[] {
  const level = (list: OrderItem[], depth: number): OrderItem[] => {
    const groups = new Map<string, OrderItem[]>();
    const entries: Array<{ key: number; items: OrderItem[]; group?: string }> = [];
    for (const it of list) {
      const g = chainOf(it.cluster)[depth];
      if (g === undefined) {
        entries.push({ key: bary.get(it) ?? it.order, items: [it] });
        continue;
      }
      let arr = groups.get(g);
      if (!arr) {
        groups.set(g, (arr = []));
        entries.push({ key: 0, items: arr, group: g });
      }
      arr.push(it);
    }
    for (const e of entries) {
      if (e.items.length === 1 && chainOf(e.items[0]!.cluster)[depth] === undefined) continue;
      const known = e.items.map((it) => bary.get(it)).filter((b): b is number => b !== undefined);
      e.key = known.length ? known.reduce((a, b) => a + b, 0) / known.length : e.items.reduce((a, it) => a + it.order, 0) / e.items.length;
      const sorted = level(e.items, depth + 1);
      e.items.splice(0, e.items.length, ...sorted);
    }
    entries.sort((a, b) => a.key - b.key);
    // Groups keep one order among themselves in every rank (else a group's
    // band would have to stand both left and right of another's): their
    // slots are dealt out again in the order of `seq`.
    const slots = entries.map((e, i) => (e.group !== undefined ? i : -1)).filter((i) => i >= 0);
    const inSeq = slots.map((i) => entries[i]!).sort((a, b) => (seq.get(a.group!) ?? 0) - (seq.get(b.group!) ?? 0));
    const out = [...entries];
    slots.forEach((slot, k) => { out[slot] = inSeq[k]!; });
    return out.flatMap((e) => e.items);
  };
  return level(rank, 0);
}

function crossings(ranks: OrderItem[][], up: Map<OrderItem, OrderItem[]>): number {
  let total = 0;
  for (let r = 1; r < ranks.length; r++) {
    const segs: Array<[number, number]> = [];
    for (const it of ranks[r]!) for (const p of up.get(it) ?? []) segs.push([p.order, it.order]);
    for (let i = 0; i < segs.length; i++) for (let j = i + 1; j < segs.length; j++) {
      const a = segs[i]!;
      const b = segs[j]!;
      if ((a[0] - b[0]) * (a[1] - b[1]) < 0) total++;
    }
  }
  return total;
}

/** Crossings between the edges of `u` and of `v` when `u` stands left of
 *  `v`, toward the rank above and the rank below. */
function pairCrossings(u: OrderItem, v: OrderItem, up: Map<OrderItem, OrderItem[]>, down: Map<OrderItem, OrderItem[]>): number {
  let n = 0;
  for (const m of [up, down]) {
    const nu = m.get(u);
    const nv = m.get(v);
    if (!nu || !nv) continue;
    for (const a of nu) for (const b of nv) if (b.order < a.order) n++;
  }
  return n;
}

/** Neighbours in a rank trade places while that cuts crossings; only two
 *  of one group (or two loose items) trade, so groups stay whole. */
function transpose(ranks: OrderItem[][], up: Map<OrderItem, OrderItem[]>, down: Map<OrderItem, OrderItem[]>): void {
  for (let round = 0; round < 12; round++) {
    let improved = false;
    for (const rank of ranks) {
      for (let i = 0; i + 1 < rank.length; i++) {
        const u = rank[i]!;
        const v = rank[i + 1]!;
        if (u.cluster !== v.cluster) continue;
        if (pairCrossings(v, u, up, down) < pairCrossings(u, v, up, down)) {
          rank[i] = v;
          rank[i + 1] = u;
          v.order = i;
          u.order = i + 1;
          improved = true;
        }
      }
    }
    if (!improved) break;
  }
}

/** Order `ranks` in place (and set each item's `order`). */
export function orderRanks(ranks: OrderItem[][], links: Array<[OrderItem, OrderItem]>, chainOf: (c: string | undefined) => string[], nodeOrder: readonly string[]): void {
  const up = new Map<OrderItem, OrderItem[]>();
  const down = new Map<OrderItem, OrderItem[]>();
  for (const [a, b] of links) {
    const [hi, lo] = a.rank < b.rank ? [a, b] : [b, a];
    (down.get(hi) ?? down.set(hi, []).get(hi)!).push(lo);
    (up.get(lo) ?? up.set(lo, []).get(lo)!).push(hi);
  }
  const srcOrder = new Map(nodeOrder.map((id, i) => [id, i]));
  // One order of the groups for every rank: by where their items stand,
  // each rank's order read as a share of its length.
  const seq = new Map<string, number>();
  const updateSeq = (first: boolean) => {
    const sum = new Map<string, [number, number]>();
    for (const rank of ranks) {
      rank.forEach((it, i) => {
        if (first && it.node === undefined) return;
        for (const g of chainOf(it.cluster)) {
          const v = first && it.node !== undefined ? srcOrder.get(it.node)! : rank.length > 1 ? i / (rank.length - 1) : 0.5;
          const cur = sum.get(g) ?? [0, 0];
          sum.set(g, [cur[0] + v, cur[1] + 1]);
        }
      });
    }
    for (const [g, [a, n]] of sum) seq.set(g, a / n);
  };
  updateSeq(true);
  const setOrder = (rank: OrderItem[]) => rank.forEach((it, i) => { it.order = i; });
  // A first order: down the ranks, each item under the mean of what feeds
  // it, the source's order breaking ties.
  for (let r = 0; r < ranks.length; r++) {
    const rank = ranks[r]!;
    const bary = new Map<OrderItem, number>();
    rank.forEach((it, i) => {
      const ps = up.get(it);
      const base = it.node !== undefined ? srcOrder.get(it.node)! : 1000 + i;
      bary.set(it, ps && ps.length ? ps.reduce((a, p) => a + p.order, 0) / ps.length + base * 1e-4 : base);
      it.order = base;
    });
    const sorted = sortRank(rank, bary, chainOf, seq);
    rank.splice(0, rank.length, ...sorted);
    setOrder(rank);
  }
  updateSeq(false);
  let best = ranks.map((r) => [...r]);
  let bestCross = crossings(ranks, up);
  transpose(ranks, up, down);
  const first = crossings(ranks, up);
  if (first < bestCross) { bestCross = first; best = ranks.map((r) => [...r]); }
  for (let iter = 0; iter < 24 && bestCross > 0; iter++) {
    const downward = iter % 2 === 0;
    const rankSeq = downward ? ranks.map((_, i) => i).slice(1) : ranks.map((_, i) => i).slice(0, -1).reverse();
    for (const r of rankSeq) {
      const rank = ranks[r]!;
      const bary = new Map<OrderItem, number>();
      for (const it of rank) {
        const ns = (downward ? up : down).get(it);
        if (ns && ns.length) {
          const os = ns.map((n) => n.order).sort((a, b) => a - b);
          // The median, softened to the mean of the middle two.
          const m = os.length % 2 ? os[(os.length - 1) / 2]! : (os[os.length / 2 - 1]! + os[os.length / 2]!) / 2;
          bary.set(it, m);
        }
      }
      const sorted = sortRank(rank, bary, chainOf, seq);
      rank.splice(0, rank.length, ...sorted);
      setOrder(rank);
    }
    transpose(ranks, up, down);
    updateSeq(false);
    const c = crossings(ranks, up);
    if (c < bestCross) {
      bestCross = c;
      best = ranks.map((r) => [...r]);
    }
  }
  for (let r = 0; r < ranks.length; r++) {
    ranks[r]!.splice(0, ranks[r]!.length, ...best[r]!);
    setOrder(ranks[r]!);
  }
}
