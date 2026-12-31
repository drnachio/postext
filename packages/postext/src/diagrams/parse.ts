import type { DiagramParse } from './languages.js';
import { parseDiagram } from './reader.js';

export { parseDiagram };
export * from './languages.js';

export function parseMermaid(source: string): DiagramParse {
  return parseDiagram(source, 'mermaid');
}
