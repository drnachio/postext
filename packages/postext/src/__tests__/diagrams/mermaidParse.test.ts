import { describe, it, expect } from 'vitest';
import { parseMermaid } from '../../diagrams/mermaid/index.js';
import type { GraphModel, PieModel, QuadrantModel, SequenceModel, XyChartModel } from '../../diagrams/model.js';

// #1958: the Mermaid reader, type by type.
const read = (src: string) => {
  const r = parseMermaid(src);
  if (!r.ok) throw new Error(`did not read: ${r.error}`);
  return r.diagram;
};
const graph = (src: string) => read(src).model as GraphModel;

describe('flowchart', () => {
  it('reads shapes, labels, chained edges and fans', () => {
    const g = graph(`flowchart LR
      A[Box] --> B(Round) --> C{Choice}
      C -->|yes| D([Stadium]) & E[(Base)]
      C -- no --> F((Circle))
      F -.-> G>Flag] ==> H{{Hex}}
      %% a comment
      G --- H`);
    expect(g.direction).toBe('LR');
    const shape = (id: string) => g.nodes.find((n) => n.id === id)!.shape;
    expect([shape('A'), shape('B'), shape('C'), shape('D'), shape('E'), shape('F'), shape('G'), shape('H')]).toEqual(['rect', 'round', 'diamond', 'stadium', 'cylinder', 'circle', 'asymmetric', 'hexagon']);
    expect(g.edges.map((e) => `${e.from}-${e.to}`)).toEqual(['A-B', 'B-C', 'C-D', 'C-E', 'C-F', 'F-G', 'G-H', 'G-H']);
    expect(g.edges[2]!.label).toBe('yes');
    expect(g.edges[4]!.label).toBe('no');
    expect(g.edges[5]!.line).toBe('dotted');
    expect(g.edges[6]!.line).toBe('thick');
    expect(g.edges[7]!.end).toBe('none');
  });

  it('reads subgraphs, classes and the init block', () => {
    const d = read(`---
title: Press
---
%%{init: {"theme": "forest"}}%%
flowchart TB
  subgraph press [Printing press]
    direction LR
    a --> b
  end
  c:::warm --> press
  classDef warm fill:#f96,stroke:#333
  class a warm`);
    const g = d.model as GraphModel;
    expect(d.title).toBe('Press');
    expect(d.init?.theme).toBe('forest');
    expect(g.groups.map((x) => [x.id, x.label])).toEqual([['press', 'Printing press']]);
    expect(g.nodes.find((n) => n.id === 'a')!.group).toBe('press');
    expect(g.nodes.find((n) => n.id === 'c')!.classes).toContain('warm');
    expect(g.nodes.find((n) => n.id === 'a')!.classes).toContain('warm');
    expect(d.classDefs.warm).toBeDefined();
    // An edge to the subgraph goes to its first member.
    expect(g.edges.some((e) => e.from === 'c' && e.to === 'a')).toBe(true);
  });

  it('reads the accessibility lines', () => {
    const d = read('flowchart TD\n  accTitle: Order flow\n  accDescr: How an order moves\n  A --> B');
    expect(d.accTitle).toBe('Order flow');
    expect(d.accDescr).toBe('How an order moves');
  });

  it('keeps what it cannot read as skipped lines', () => {
    const d = read('flowchart TD\n  A --> B\n  A -->');
    expect(d.skipped.length).toBeGreaterThan(0);
  });
});

describe('sequence', () => {
  it('reads participants, messages, activations, notes and frames', () => {
    const m = read(`sequenceDiagram
      autonumber
      participant A as Alice
      actor B
      A->>+B: Hello
      B-->>-A: Hi
      Note right of B: thinks
      loop Every minute
        A-)B: ping
      end
      alt ok
        B->>A: fine
      else not ok
        B-xA: error
      end`).model as SequenceModel;
    expect(m.autonumber).toBe(true);
    expect(m.participants.map((p) => [p.id, p.label, p.actor ?? false])).toEqual([['A', 'Alice', false], ['B', 'B', true]]);
    const kinds = m.events.map((e) => e.type);
    expect(kinds.filter((k) => k === 'message')).toHaveLength(5);
    expect(kinds).toContain('note');
    expect(kinds).toContain('open');
    expect(kinds).toContain('else');
    expect(kinds).toContain('close');
  });
});

describe('state, class and ER', () => {
  it('reads composite states and sends transitions into them', () => {
    const g = graph(`stateDiagram-v2
      [*] --> Idle
      Idle --> Busy : start
      state Busy {
        [*] --> Working
        Working --> Done
      }
      Busy --> [*]`);
    expect(g.groups.map((x) => x.id)).toEqual(['Busy']);
    expect(g.nodes.some((n) => n.id === 'Busy')).toBe(false);
    expect(g.edges.some((e) => e.from === 'Idle' && e.to === 'Working' && e.label === 'start')).toBe(true);
    expect(g.edges.some((e) => e.from === 'Done')).toBe(true);
  });

  it('reads class members and relations with cardinalities', () => {
    const g = graph(`classDiagram
      class Book {
        +String title
        +layout() Document
      }
      Book "1" *-- "many" Chapter : contains
      Chapter <|-- Appendix`);
    const book = g.nodes.find((n) => n.id === 'Book')!;
    expect(book.compartments?.length).toBe(2);
    const rel = g.edges.find((e) => e.from === 'Book' || e.to === 'Book')!;
    expect(rel.label).toBe('contains');
    expect([rel.startLabel, rel.endLabel].sort()).toEqual(['1', 'many']);
    expect(g.edges.some((e) => e.start === 'triangle' || e.end === 'triangle')).toBe(true);
  });

  it('reads ER entities and crow\'s-foot ends', () => {
    const g = graph(`erDiagram
      CUSTOMER ||--o{ ORDER : places
      ORDER {
        string id PK
        date placed
      }`);
    const e = g.edges[0]!;
    expect([e.start, e.end]).toEqual(['one', 'zeroMany']);
    expect(g.nodes.find((n) => n.id === 'ORDER')!.compartments?.[0]?.length).toBe(2);
  });
});

describe('charts', () => {
  it('reads a pie', () => {
    const m = read('pie showData\n  title Pets\n  "Dogs" : 386\n  "Cats" : 85.5').model as PieModel;
    expect(m.title).toBe('Pets');
    expect(m.showData).toBe(true);
    expect(m.slices).toEqual([{ label: 'Dogs', value: 386 }, { label: 'Cats', value: 85.5 }]);
  });

  it('reads an xy chart', () => {
    const m = read('xychart-beta horizontal\n  title "Sales"\n  x-axis [a, b, "c d"]\n  y-axis "Euros" 0 --> 50\n  bar [1, 2, 3]\n  line [3, 2, 1]').model as XyChartModel;
    expect(m.horizontal).toBe(true);
    expect(m.categories).toEqual(['a', 'b', 'c d']);
    expect(m.yRange).toEqual([0, 50]);
    expect(m.series.map((s) => s.type)).toEqual(['bar', 'line']);
  });

  it('reads a quadrant chart', () => {
    const m = read('quadrantChart\n  x-axis Low --> High\n  y-axis Small --> Big\n  quadrant-1 One\n  P: [0.2, 0.9]').model as QuadrantModel;
    expect([m.xLow, m.xHigh, m.yLow, m.yHigh]).toEqual(['Low', 'High', 'Small', 'Big']);
    expect(m.quadrants[0]).toBe('One');
    expect(m.points).toEqual([{ label: 'P', x: 0.2, y: 0.9, classes: [] }]);
  });
});

describe('types it does not draw', () => {
  it('names the type', () => {
    const r = parseMermaid('sankey-beta\n  a,b,1');
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.error).toBe('unsupported');
      expect(r.type).toBe('sankey-beta');
    }
  });
  it('reports an unknown first line', () => {
    const r = parseMermaid('nonsense here');
    expect(r.ok).toBe(false);
  });
});
