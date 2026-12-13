import { describe, it, expect } from 'vitest';
import { FIDELITY_BOOK, FIDELITY_CASES, measureCase, roughMeasure } from '../../diagrams/fidelity/suite.js';
import { parseDiagram } from '../../diagrams/parse.js';
import { diagramPaintStyle } from '../../diagrams/style.js';
import { DEFAULT_RESOLVED_DIAGRAMS } from '../../defaults/resources/diagrams.js';
import { paintGraph } from '../../diagrams/paint/graph.js';
import type { GraphModel } from '../../diagrams/model.js';

// #1970: the layered layout held to the fidelity suite's limits, in the
// book's own look and in Mermaid's.
describe('diagram layout fidelity (#1970)', () => {
  for (const theme of ['book', 'mermaid-default']) {
    for (const c of FIDELITY_CASES) {
      it(`${c.name} (${theme})`, () => {
        const r = measureCase(c, theme);
        for (const [k, max] of Object.entries(c.limits ?? {})) {
          expect(r.metrics[k as keyof typeof r.metrics], k).toBeLessThanOrEqual(max!);
        }
        expect(r.orderBroken).toEqual([]);
        expect(r.metrics.nodeOverlaps).toBe(0);
      });
    }
  }

  const geometryOf = (source: string, theme = 'book') => {
    const parsed = parseDiagram(source);
    if (!parsed.ok) throw new Error('unread');
    const model = parsed.diagram.model as GraphModel;
    const style = diagramPaintStyle(DEFAULT_RESOLVED_DIAGRAMS, FIDELITY_BOOK, model.kind, theme);
    return paintGraph(model, { style, measure: roughMeasure, classDefs: {}, warnings: [] }).geometry;
  };

  it('leaves a decision from its side corner toward what stands beyond it, turning once', () => {
    const g = geometryOf(`flowchart TD
  A[Order] --> B{Stock?}
  B --> C[Back order with a long name]
  B --> D[Split]
  B --> E[Ship everything we have]`);
    const b = g.nodes.find((n) => n.id === 'B')!;
    const outs = g.edges.filter((e) => e.from === 'B');
    const corners = outs.filter((e) => Math.abs(e.points[0]!.y - b.y) < 0.5 && Math.abs(Math.abs(e.points[0]!.x - b.x) - b.w / 2) < 0.5);
    expect(corners.length).toBeGreaterThanOrEqual(1);
    for (const e of corners) expect(e.points.length).toBe(3);
  });

  it('runs an edge into a decision from below to its side corner', () => {
    const g = geometryOf(`flowchart TD
  A[Start] --> B{Working?}
  B -->|Yes| C[Ship]
  B -->|No| D[Debug]
  D --> E[Fix]
  E --> B`);
    const b = g.nodes.find((n) => n.id === 'B')!;
    const back = g.edges.find((e) => e.from === 'E' && e.to === 'B')!;
    const end = back.points[back.points.length - 1]!;
    expect(Math.abs(end.y - b.y)).toBeLessThan(0.5);
    expect(Math.abs(end.x - b.x)).toBeCloseTo(b.w / 2, 1);
  });
});
