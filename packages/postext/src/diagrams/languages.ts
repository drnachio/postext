// Read a diagram's source in the language it is written in (#1969):
// Mermaid, Graphviz DOT, D2 or PlantUML, each into the same model.
import type { DiagramKind, ParsedDiagram } from './model.js';
import type { DiagramInput } from '../types/resources/diagrams.js';

/** The languages a diagram may be written in. */
export type DiagramFormat = DiagramInput;

export const DIAGRAM_FORMATS: readonly DiagramFormat[] = ['mermaid', 'dot', 'd2', 'plantuml'];

/** The name of each language, as warnings print it. */
export const DIAGRAM_FORMAT_NAMES: Readonly<Record<DiagramFormat, string>> = { mermaid: 'Mermaid', dot: 'Graphviz DOT', d2: 'D2', plantuml: 'PlantUML' };

export type DiagramParse =
  | { ok: true; diagram: ParsedDiagram }
  | { ok: false; error: 'empty' | 'unsupported' | 'unknown'; type?: string; line?: number };

/** The Mermaid diagram types Postext draws, by the word that opens them. */
export const MERMAID_TYPES: Readonly<Record<string, DiagramKind>> = {
  flowchart: 'flowchart',
  graph: 'flowchart',
  'flowchart-elk': 'flowchart',
  sequenceDiagram: 'sequence',
  stateDiagram: 'state',
  'stateDiagram-v2': 'state',
  classDiagram: 'class',
  'classDiagram-v2': 'class',
  erDiagram: 'er',
  pie: 'pie',
  'xychart-beta': 'xychart',
  xychart: 'xychart',
  quadrantChart: 'quadrant',
  gantt: 'gantt',
  timeline: 'timeline',
  mindmap: 'mindmap',
  gitGraph: 'gitgraph',
  journey: 'journey',
};

/** Mermaid types Postext does not draw yet: reported by name. */
export const MERMAID_OTHER_TYPES = [
  'sankey-beta', 'sankey', 'requirementDiagram',
  'C4Context', 'C4Container', 'C4Component', 'C4Dynamic', 'C4Deployment', 'block-beta', 'block', 'packet-beta',
  'packet', 'kanban', 'architecture-beta', 'architecture', 'radar-beta', 'radar', 'treemap-beta', 'zenuml',
];
