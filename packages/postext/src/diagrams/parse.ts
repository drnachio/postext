// Read a diagram's source in the language it is written in (#1969):
// Mermaid, Graphviz DOT, D2 or PlantUML, each into the same model.
import type { ParsedDiagram } from './model.js';
import type { DiagramInput } from '../types/resources/diagrams.js';
import { parseMermaid } from './mermaid/index.js';
import { parseDot } from './dot/index.js';
import { parseD2 } from './d2/index.js';
import { parsePlantUml } from './plantuml/index.js';

/** The languages a diagram may be written in. */
export type DiagramFormat = DiagramInput;

export const DIAGRAM_FORMATS: readonly DiagramFormat[] = ['mermaid', 'dot', 'd2', 'plantuml'];

/** The name of each language, as warnings print it. */
export const DIAGRAM_FORMAT_NAMES: Readonly<Record<DiagramFormat, string>> = { mermaid: 'Mermaid', dot: 'Graphviz DOT', d2: 'D2', plantuml: 'PlantUML' };

export type DiagramParse =
  | { ok: true; diagram: ParsedDiagram }
  | { ok: false; error: 'empty' | 'unsupported' | 'unknown'; type?: string; line?: number };

export function parseDiagram(source: string, format: DiagramFormat = 'mermaid'): DiagramParse {
  switch (format) {
    case 'dot': return parseDot(source);
    case 'd2': return parseD2(source);
    case 'plantuml': return parsePlantUml(source);
    default: return parseMermaid(source);
  }
}
