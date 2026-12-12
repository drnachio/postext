// The names the Diagrams settings show (#1958): built-in themes and
// diagram types.
import type { DiagramTypeName } from 'postext';
import type { SandboxLabels } from '../../../../types/index.js';

export const DIAGRAM_TYPES: readonly DiagramTypeName[] = ['flowchart', 'sequence', 'state', 'class', 'er', 'pie', 'xychart', 'quadrant', 'gantt', 'timeline', 'mindmap', 'gitgraph', 'journey'];

/** A built-in theme's name: the book's own looks by name, Mermaid's by
 *  their Mermaid name. */
export function builtInThemeLabel(id: string, labels: SandboxLabels): string {
  switch (id) {
    case 'book': return labels.diagramsThemeBook;
    case 'classic': return labels.diagramsThemeClassic;
    case 'ink': return labels.diagramsThemeInk;
    case 'blueprint': return labels.diagramsThemeBlueprint;
    case 'sketch': return labels.diagramsThemeSketch;
    default: return id.startsWith('mermaid-') ? `Mermaid · ${id.slice('mermaid-'.length)}` : id;
  }
}

export function diagramTypeLabel(type: DiagramTypeName, labels: SandboxLabels): string {
  switch (type) {
    case 'flowchart': return labels.diagramsTypeFlowchart;
    case 'sequence': return labels.diagramsTypeSequence;
    case 'state': return labels.diagramsTypeState;
    case 'class': return labels.diagramsTypeClass;
    case 'er': return labels.diagramsTypeEr;
    case 'pie': return labels.diagramsTypePie;
    case 'xychart': return labels.diagramsTypeXychart;
    case 'quadrant': return labels.diagramsTypeQuadrant;
    case 'gantt': return labels.diagramsTypeGantt;
    case 'timeline': return labels.diagramsTypeTimeline;
    case 'mindmap': return labels.diagramsTypeMindmap;
    case 'gitgraph': return labels.diagramsTypeGitgraph;
    case 'journey': return labels.diagramsTypeJourney;
  }
}

/** Free text as an id (lowercase, dashes). */
export function slugId(raw: string): string {
  return raw.trim().toLowerCase().replace(/[^a-z0-9_-]+/g, '-').replace(/^-+|-+$/g, '');
}

export function nextId(prefix: string, taken: ReadonlySet<string>): string {
  let n = taken.size + 1;
  while (taken.has(`${prefix}-${n}`)) n++;
  return `${prefix}-${n}`;
}
