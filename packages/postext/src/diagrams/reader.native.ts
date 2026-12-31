// The parser needs neither a book nor the editor's font registry.
import { readyLanguageSession } from '../session/language.js';
import type { DiagramFormat, DiagramParse } from './languages.js';

const encoder = new TextEncoder();

export function parseDiagram(source: string, format: DiagramFormat = 'mermaid'): DiagramParse {
  const language = format === 'dot' || format === 'd2' || format === 'plantuml' ? format : 'mermaid';
  return readyLanguageSession().request<DiagramParse>('diagramParse', { format: language }, encoder.encode(source));
}
