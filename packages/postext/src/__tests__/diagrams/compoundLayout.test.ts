import { describe, it, expect } from 'vitest';
import { layered, type LayoutEdgeIn, type LayoutNodeIn } from '../../diagrams/layout/layered.js';
import { layeredCompound, type CompoundClusterIn } from '../../diagrams/layout/compound.js';
import { parseDiagram } from '../../diagrams/parse.js';
import { diagramPaintStyle } from '../../diagrams/style.js';
import { DEFAULT_RESOLVED_DIAGRAMS } from '../../defaults/resources/diagrams.js';
import { paintGraph } from '../../diagrams/paint/graph.js';
import { FIDELITY_BOOK, roughMeasure } from '../../diagrams/fidelity/suite.js';
import type { GraphModel } from '../../diagrams/model.js';

// #2429: Mermaid's `~~~` ranks its ends without taking room or a route, and
// a subgraph's own `direction` is honoured inside a diagram that runs
// another way.

const opt = { direction: 'TB' as const, nodeSep: 25, rankSep: 36, clusterPad: 10 };

function tiers(): { nodes: LayoutNodeIn[]; clusters: CompoundClusterIn[] } {
  const nodes: LayoutNodeIn[] = [];
  const clusters: CompoundClusterIn[] = [];
  for (const t of ['T1', 'T2', 'T3']) {
    clusters.push({ id: t, titleW: 30, titleH: 12 });
    for (const k of ['a', 'b', 'c']) nodes.push({ id: t + k, w: 60, h: 30, cluster: t });
  }
  return { nodes, clusters };
}

describe('invisible links (#2429)', () => {
  it('stack groups one under the other, with no route and no room kept', () => {
    const { nodes, clusters } = tiers();
    const edges: LayoutEdgeIn[] = [
      { id: 0, from: 'T1a', to: 'T2a', minLen: 1, invisible: true },
      { id: 1, from: 'T2a', to: 'T3a', minLen: 1, invisible: true },
    ];
    const lay = layered(nodes, edges, clusters, opt);
    expect(lay.edges.size).toBe(0);
    const [t1, t2, t3] = ['T1', 'T2', 'T3'].map((g) => lay.clusters.get(g)!);
    // One under the other, not side by side as a staircase.
    expect(t2!.y).toBeGreaterThanOrEqual(t1!.y + t1!.h);
    expect(t3!.y).toBeGreaterThanOrEqual(t2!.y + t2!.h);
    expect(lay.width).toBeLessThan(t1!.w * 1.5);
    // Each tier's three nodes stand in one rank.
    for (const t of ['T1', 'T2', 'T3']) {
      const ys = ['a', 'b', 'c'].map((k) => lay.nodes.get(t + k)!.y);
      expect(new Set(ys.map((y) => Math.round(y))).size).toBe(1);
    }
  });

  it('take no room across the ranks a drawn edge would', () => {
    const nodes: LayoutNodeIn[] = ['a', 'b', 'c', 'd'].map((id) => ({ id, w: 40, h: 20 }));
    const drawn: LayoutEdgeIn[] = [{ id: 0, from: 'a', to: 'c', minLen: 2 }, { id: 1, from: 'b', to: 'd', minLen: 1 }];
    const strut: LayoutEdgeIn[] = [{ id: 0, from: 'a', to: 'c', minLen: 2, invisible: true }, { id: 1, from: 'b', to: 'd', minLen: 1 }];
    const withLine = layered(nodes, drawn, [], opt);
    const withStrut = layered(nodes, strut, [], opt);
    expect(withStrut.edges.has(0)).toBe(false);
    expect(withStrut.width).toBeLessThanOrEqual(withLine.width);
  });
});

describe('a subgraph in a direction of its own (#2429)', () => {
  const lanes = () => {
    const nodes: LayoutNodeIn[] = [];
    for (const g of ['A', 'B']) for (const k of ['1', '2', '3']) nodes.push({ id: g + k, w: 60, h: 30, cluster: g });
    nodes.push({ id: 'done', w: 50, h: 30 });
    const edges: LayoutEdgeIn[] = [
      { id: 0, from: 'A1', to: 'A2', minLen: 1 }, { id: 1, from: 'A2', to: 'A3', minLen: 1 },
      { id: 2, from: 'B1', to: 'B2', minLen: 1 }, { id: 3, from: 'B2', to: 'B3', minLen: 1 },
      { id: 4, from: 'A3', to: 'B1', minLen: 1 }, { id: 5, from: 'B3', to: 'done', minLen: 1 },
    ];
    const clusters: CompoundClusterIn[] = [{ id: 'A', titleW: 40, titleH: 12, direction: 'LR' }, { id: 'B', titleW: 40, titleH: 12, direction: 'LR' }];
    return { nodes, edges, clusters };
  };

  it('sets its nodes across while the groups stack down', () => {
    const { nodes, edges, clusters } = lanes();
    const lay = layeredCompound(nodes, edges, clusters, opt);
    for (const g of ['A', 'B']) {
      const [n1, n2, n3] = ['1', '2', '3'].map((k) => lay.nodes.get(g + k)!);
      expect(Math.round(n1!.y)).toBe(Math.round(n2!.y));
      expect(Math.round(n2!.y)).toBe(Math.round(n3!.y));
      expect(n1!.x).toBeLessThan(n2!.x);
      expect(n2!.x).toBeLessThan(n3!.x);
      // Inside the group's box.
      const box = lay.clusters.get(g)!;
      for (const n of [n1!, n2!, n3!]) {
        expect(n.x - n.w / 2).toBeGreaterThanOrEqual(box.x);
        expect(n.x + n.w / 2).toBeLessThanOrEqual(box.x + box.w);
        expect(n.y - n.h / 2).toBeGreaterThanOrEqual(box.y);
        expect(n.y + n.h / 2).toBeLessThanOrEqual(box.y + box.h);
      }
    }
    const a = lay.clusters.get('A')!;
    const b = lay.clusters.get('B')!;
    expect(b.y).toBeGreaterThanOrEqual(a.y + a.h);
    expect(lay.nodes.get('done')!.y).toBeGreaterThan(b.y + b.h);
    // Inner edges run across, the diagram's way recorded on them.
    expect(lay.edges.get(0)!.direction).toBe('LR');
    expect(lay.edges.get(0)!.startDir).toEqual({ x: 1, y: 0 });
  });

  it('carries an edge from outside on to its node', () => {
    const { nodes, edges, clusters } = lanes();
    const lay = layeredCompound(nodes, edges, clusters, opt);
    for (const [id, from, to] of [[4, 'A3', 'B1'], [5, 'B3', 'done']] as const) {
      const r = lay.edges.get(id)!;
      const f = lay.nodes.get(from)!;
      const t = lay.nodes.get(to)!;
      expect(r.ortho[0]!.x).toBeCloseTo(f.x, 3);
      expect(r.ortho[0]!.y).toBeCloseTo(f.y + f.h / 2, 3);
      expect(r.ortho[r.ortho.length - 1]!.x).toBeCloseTo(t.x, 3);
      expect(r.ortho[r.ortho.length - 1]!.y).toBeCloseTo(t.y - t.h / 2, 3);
      // Orthogonal all the way.
      for (let i = 1; i < r.ortho.length; i++) {
        const p = r.ortho[i - 1]!;
        const q = r.ortho[i]!;
        expect(Math.abs(p.x - q.x) < 1e-6 || Math.abs(p.y - q.y) < 1e-6).toBe(true);
      }
    }
  });

  it('lays out as before when every group keeps the diagram\'s direction', () => {
    const { nodes, edges, clusters } = lanes();
    const same = clusters.map((c) => ({ ...c, direction: 'TB' as const }));
    expect(JSON.stringify([...layeredCompound(nodes, edges, same, opt).nodes])).toBe(JSON.stringify([...layered(nodes, edges, same, opt).nodes]));
  });

  it('keeps a node moved by hand inside its group', () => {
    const { nodes, edges, clusters } = lanes();
    const plain = layeredCompound(nodes, edges, clusters, opt);
    const moved = layeredCompound(nodes, edges, clusters, { ...opt, nudge: new Map([['A2', { x: 0, y: 12 }]]) });
    expect(moved.nodes.get('A2')!.y - plain.nodes.get('A2')!.y).toBeCloseTo(12, 3);
    const box = moved.clusters.get('A')!;
    const n = moved.nodes.get('A2')!;
    expect(n.y + n.h / 2).toBeLessThanOrEqual(box.y + box.h + 1e-6);
  });

  it('draws a Mermaid flowchart with LR subgraphs inside TB, node boxes in place', () => {
    const parsed = parseDiagram(`flowchart TB
  subgraph A [Intake]
    direction LR
    a1[Receive] --> a2[Triage] --> a3[Route]
  end
  a3 --> b1[Draft]
  click a2 "https://example.com/triage"`, 'mermaid');
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    const model = parsed.diagram.model as GraphModel;
    const style = diagramPaintStyle(DEFAULT_RESOLVED_DIAGRAMS, FIDELITY_BOOK, model.kind, 'book');
    const out = paintGraph(model, { style, measure: roughMeasure, classDefs: parsed.diagram.classDefs, warnings: [] });
    const box = (id: string) => out.nodes.find((n) => n.id === id)!;
    expect(Math.round(box('a1').y)).toBe(Math.round(box('a3').y));
    expect(box('a1').x).toBeLessThan(box('a3').x);
    expect(box('b1').y).toBeGreaterThan(box('a1').y + box('a1').h);
    expect(box('a2').link).toBe('https://example.com/triage');
  });
});
