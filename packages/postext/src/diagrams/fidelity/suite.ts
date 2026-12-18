// The layout fidelity suite (#1970): Mermaid sources of several kinds laid
// out by Postext and measured. Each case can say which nodes Mermaid sets
// before which across the ranks (its layout keeps the source's order of
// siblings) and the most of each fault the layout may make; the test holds
// the layout to them and `scripts/diagram-fidelity.mjs` records the scores
// and draws each case beside Mermaid's own drawing when mermaid-cli runs.
import { parseDiagram } from '../parse.js';
import { diagramPaintStyle, type DiagramBook } from '../style.js';
import { DEFAULT_RESOLVED_DIAGRAMS } from '../../defaults/resources/diagrams.js';
import { paintGraph, type PaintContext } from '../paint/graph.js';
import { paintSequence } from '../paint/sequence.js';
import type { Measure } from '../text.js';
import type { ScoreSystem } from '../../music/types.js';
import { graphMetrics, textBoxes, textOverlaps, type LayoutMetrics } from './metrics.js';

export interface FidelityCase {
  name: string;
  source: string;
  /** Pairs [a, b] of one rank: Mermaid sets node a before node b. */
  order?: Array<[string, string]>;
  /** The most of each count the layout may make. */
  limits?: Partial<Record<'crossings' | 'nodeOverlaps' | 'labelOverlaps' | 'labelEdgeHits' | 'edgeNodeHits' | 'excessBends' | 'decisionJogs', number>>;
}

export const FIDELITY_CASES: FidelityCase[] = [
  {
    name: 'decision',
    source: `flowchart TD
  A[Start] --> B{Is it working?}
  B -->|Yes| C[Ship it]
  B -->|No| D[Debug]
  D --> E[Fix]
  E --> B`,
    order: [['C', 'D']],
    limits: { crossings: 0, decisionJogs: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'decision-three-ways',
    source: `flowchart TD
  A[Order] --> B{Stock?}
  B -->|none| C[Back order]
  B -->|some| D[Split]
  B -->|all| E[Ship]
  C --> F[Notify]
  D --> F
  E --> F`,
    order: [['C', 'D'], ['D', 'E']],
    limits: { crossings: 0, decisionJogs: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'hexagon-lr',
    source: `flowchart LR
  A[Request] --> B{{Route}}
  B --> C[Cache]
  B --> D[Origin]
  C --> E[Reply]
  D --> E`,
    order: [['C', 'D']],
    limits: { crossings: 0, decisionJogs: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'nested-decisions',
    source: `flowchart TD
  S([Submit]) --> V{Valid?}
  V -->|no| R[Reject]
  V -->|yes| P{Paid?}
  P -->|no| I[Invoice]
  P -->|yes| K[Keep]
  I --> K
  R --> X([End])
  K --> X`,
    order: [['R', 'P']],
    limits: { crossings: 0, decisionJogs: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  // The fewest crossings these two can be drawn with (counted over every
  // order of their ranks): four and one.
  {
    name: 'dense',
    source: `flowchart TD
  A --> D
  A --> F
  B --> E
  B --> D
  C --> F
  C --> E
  D --> G
  E --> H
  F --> G
  F --> H
  D --> I
  E --> I`,
    limits: { crossings: 4, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'crossed-sources',
    source: `flowchart TD
  A --> Z1
  B --> Z2
  C --> Z3
  A --> Y3
  B --> Y2
  C --> Y1
  Z1 --> Y1
  Z3 --> Y3`,
    limits: { crossings: 1, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'subgraphs',
    source: `flowchart LR
  subgraph In[Input]
    A[Markdown] --> B[Parse]
  end
  subgraph Out[Output]
    C[PDF]
    D[EPUB]
  end
  B --> L{Layout}
  L --> C
  L --> D
  B -.-> D`,
    order: [['C', 'D']],
    limits: { nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0, decisionJogs: 0 },
  },
  {
    name: 'state',
    source: `stateDiagram-v2
  [*] --> Draft
  Draft --> Review : submit
  Review --> Draft : changes
  Review --> Approved : accept
  Approved --> Published : release
  Published --> [*]`,
    limits: { crossings: 0, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'state-choice',
    source: `stateDiagram-v2
  state check <<choice>>
  [*] --> Waiting
  Waiting --> check : tick
  check --> Late : over
  check --> Done : met
  Late --> Done`,
    limits: { crossings: 0, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0, decisionJogs: 0 },
  },
  {
    name: 'class',
    source: `classDiagram
  Animal <|-- Duck
  Animal <|-- Fish
  Animal <|-- Zebra
  Animal : +int age
  Animal : +isMammal()
  Duck : +swim()
  Fish : -int sizeInFeet
  Zebra : +bool is_wild
  Duck --> Pond : lives in`,
    order: [['Duck', 'Fish'], ['Fish', 'Zebra']],
    limits: { crossings: 0, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'er',
    source: `erDiagram
  CUSTOMER ||--o{ ORDER : places
  ORDER ||--|{ LINE-ITEM : contains
  CUSTOMER }|..|{ DELIVERY-ADDRESS : uses
  PRODUCT ||--o{ LINE-ITEM : "ordered in"`,
    limits: { nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    // #2429: subgraphs that run across inside a diagram that runs down.
    name: 'subgraph-directions',
    source: `flowchart TB
  subgraph A [Intake]
    direction LR
    a1[Receive] --> a2[Triage] --> a3[Route]
  end
  subgraph B [Work]
    direction LR
    b1[Draft] --> b2[Review] --> b3[Publish]
  end
  a3 --> b1
  b3 --> done([Done])`,
    limits: { crossings: 0, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    // #2429: tiers stacked with invisible links, one under the other.
    name: 'strut-tiers',
    source: `flowchart TB
  subgraph T1 [Tier 1]
    x1[Ingest] ~~~ x2[Parse]
  end
  subgraph T2 [Tier 2]
    y1[Plan]
    y2[Run]
  end
  subgraph T3 [Tier 3]
    z1[Store]
  end
  T1 ~~~ T2
  T2 ~~~ T3`,
    limits: { crossings: 0, nodeOverlaps: 0, labelOverlaps: 0, edgeNodeHits: 0 },
  },
  {
    name: 'sequence',
    source: `sequenceDiagram
  participant A as Author
  participant E as Editor
  participant P as Printer
  A->>E: Manuscript
  E-->>A: Notes
  alt accepted
    E->>P: Files
    P-->>E: Proof
  else rejected
    E-->>A: Letter
  end
  Note over E,P: Proof round`,
    limits: { labelOverlaps: 0 },
  },
];

export const FIDELITY_BOOK: DiagramBook = { dpi: 96, bodyFamily: 'Helvetica', bodySizePx: 16, monoFamily: 'Courier', textHex: '#222222', inkHex: '#222222' };

/** A measure that needs no fonts: an average advance for each kind of
 *  letter, near enough to Helvetica for layout tests. */
export const roughMeasure: Measure = (text, face) => {
  let w = 0;
  for (const ch of text) w += /[il.,:;'|!]/.test(ch) ? 0.28 : /[mwMW@]/.test(ch) ? 0.85 : /[A-Z]/.test(ch) ? 0.66 : ch === ' ' ? 0.28 : 0.54;
  return w * face.size * (face.weight >= 600 ? 1.06 : 1);
};

export interface FidelityResult {
  name: string;
  theme: string;
  metrics: LayoutMetrics;
  /** Share of the case's order pairs the layout keeps (1 when it has none). */
  orderScore: number;
  /** The order pairs broken. */
  orderBroken: Array<[string, string]>;
  system: ScoreSystem;
}

/** Lay out one case and measure it. */
export function measureCase(c: FidelityCase, theme = 'book', measure: Measure = roughMeasure): FidelityResult {
  const parsed = parseDiagram(c.source, 'mermaid');
  if (!parsed.ok) throw new Error(`${c.name}: the source did not read (${parsed.error})`);
  const model = parsed.diagram.model;
  const style = diagramPaintStyle(DEFAULT_RESOLVED_DIAGRAMS, FIDELITY_BOOK, model.kind, theme);
  const ctx: PaintContext = { style, measure, classDefs: parsed.diagram.classDefs, warnings: [] };
  if (model.kind === 'sequence') {
    const out = paintSequence(model, ctx, parsed.diagram.title);
    const system = out.drawing.toSystem(out.width, out.height);
    const overlaps = textOverlaps(textBoxes(system.items, measure, style.font.family));
    const metrics: LayoutMetrics = { crossings: 0, nodeOverlaps: 0, labelOverlaps: overlaps, labelEdgeHits: 0, edgeNodeHits: 0, excessBends: 0, decisionJogs: 0, stretch: 1, aspect: out.width / out.height, width: out.width, height: out.height };
    return { name: c.name, theme, metrics, orderScore: 1, orderBroken: [], system };
  }
  if (model.kind !== 'flowchart' && model.kind !== 'state' && model.kind !== 'class' && model.kind !== 'er') throw new Error(`${c.name}: not a graph`);
  const out = paintGraph(model, ctx, parsed.diagram.title);
  const system = out.drawing.toSystem(out.width, out.height);
  const metrics = graphMetrics(out.geometry, textBoxes(system.items, measure, style.font.family), out.width, out.height);
  const across = model.direction === 'LR' || model.direction === 'RL' ? 'y' : 'x';
  const at = new Map(out.geometry.nodes.map((n) => [n.id, n[across]]));
  const pairs = c.order ?? [];
  const orderBroken = pairs.filter(([a, b]) => !(at.has(a) && at.has(b) && at.get(a)! < at.get(b)!));
  return { name: c.name, theme, metrics, orderScore: pairs.length ? 1 - orderBroken.length / pairs.length : 1, orderBroken, system };
}
