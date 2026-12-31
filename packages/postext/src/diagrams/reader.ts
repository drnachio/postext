// Checkout implementation for comparison with the installed engine.
import type { DiagramFormat, DiagramParse } from './languages.js';
import { parseMermaid } from './mermaid/index.js';
import { parseDot } from './dot/index.js';
import { parseD2 } from './d2/index.js';
import { parsePlantUml } from './plantuml/index.js';

export function parseDiagram(source: string, format: DiagramFormat = 'mermaid'): DiagramParse {
  switch (format) {
    case 'dot': return parseDot(source);
    case 'd2': return parseD2(source);
    case 'plantuml': return parsePlantUml(source);
    default: return parseMermaid(source);
  }
}
