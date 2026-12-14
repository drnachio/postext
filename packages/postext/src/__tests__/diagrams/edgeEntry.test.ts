import { describe, it, expect } from 'vitest';
import { layered, type LayoutEdgeIn, type LayoutNodeIn } from '../../diagrams/layout/layered.js';

// #2097: when several horizontal legs share the gap under a node, the
// outer ones kept so close to its outline that the arrows seemed to come
// in from the side. Every orthogonal route now meets its nodes with a
// straight run along the ranks, long enough for an arrowhead and its turn.
const RANK_SEP = 36;
const pairs: Array<[string, string, string?]> = [
  ['start', 'OnShelf'],
  ['OnShelf', 'OnHold', 'reserved'],
  ['OnShelf', 'OnLoan', 'lent'],
  ['OnHold', 'OnLoan', 'collected'],
  ['OnLoan', 'Overdue', 'due date passed'],
  ['OnLoan', 'Returned', 'returned'],
  ['Overdue', 'Returned', 'returned'],
  ['Returned', 'OnShelf', 'checked'],
  ['Returned', 'Repair', 'damaged'],
  ['Repair', 'OnShelf', 'mended'],
  ['Repair', 'end', 'withdrawn'],
];

describe('edges meet their nodes along the ranks (#2097)', () => {
  it('keeps a straight run at both ends of every orthogonal route', () => {
    const ids = [...new Set(pairs.flatMap(([a, b]) => [a, b]))];
    const nodes: LayoutNodeIn[] = ids.map((id) => ({ id, w: id === 'start' || id === 'end' ? 14 : id.length * 8 + 24, h: id === 'start' || id === 'end' ? 14 : 30 }));
    const edges: LayoutEdgeIn[] = pairs.map(([from, to, label], id) => ({ id, from, to, minLen: 1, ...(label ? { label: { w: label.length * 6, h: 14 } } : {}) }));
    const lay = layered(nodes, edges, [], { direction: 'TB', nodeSep: 25, rankSep: RANK_SEP, clusterPad: 10 });
    const run = (a: { x: number; y: number }, b: { x: number; y: number }) => (Math.abs(a.x - b.x) < 0.01 ? Math.abs(a.y - b.y) : 0);
    for (const [id, r] of lay.edges) {
      const p = r.ortho;
      if (p.length < 3) continue;
      expect(run(p[0]!, p[1]!), `edge ${id} start`).toBeGreaterThanOrEqual(RANK_SEP * 0.3);
      expect(run(p[p.length - 2]!, p[p.length - 1]!), `edge ${id} end`).toBeGreaterThanOrEqual(RANK_SEP * 0.3);
    }
  });
});
