// Read a Mermaid source into the diagram model (#1958). Postext reads
// Mermaid's syntax and draws the diagram itself: Mermaid's own renderer
// (a DOM, `getBBox`, labels in `foreignObject`) never runs.
import type { DiagramKind, ParsedDiagram } from '../model.js';
import { diagramHeader, readPrelude } from './common.js';
import { parseFlowchart } from './flowchart.js';
import { parseSequence } from './sequence.js';
import { parseState } from './state.js';
import { parseClass, parseEr } from './classEr.js';
import { parsePie, parseQuadrant, parseXyChart } from './charts.js';
import { parseGantt } from './gantt.js';
import { parseJourney, parseTimeline } from './plans.js';
import { parseMindmap } from './mindmap.js';
import { parseGitGraph } from './gitgraph.js';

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

export type MermaidParse =
  | { ok: true; diagram: ParsedDiagram }
  | { ok: false; error: 'empty' | 'unsupported' | 'unknown'; type?: string; line?: number };

export function parseMermaid(source: string): MermaidParse {
  const prelude = readPrelude(source);
  const [first, ...lines] = prelude.lines;
  if (!first) return { ok: false, error: 'empty' };
  const head = diagramHeader(first.text);
  const kind = head ? MERMAID_TYPES[head.type] : undefined;
  if (!head || !kind) {
    if (head && MERMAID_OTHER_TYPES.includes(head.type)) return { ok: false, error: 'unsupported', type: head.type, line: first.line };
    return { ok: false, error: 'unknown', ...(head ? { type: head.type } : {}), line: first.line };
  }
  const base = {
    ...(prelude.accTitle ? { accTitle: prelude.accTitle } : {}),
    ...(prelude.accDescr ? { accDescr: prelude.accDescr } : {}),
    ...(prelude.init ? { init: prelude.init } : {}),
  };
  const titled = (title: string | undefined) => (title ?? prelude.title) !== undefined ? { title: (title ?? prelude.title)! } : {};
  switch (kind) {
    case 'flowchart': {
      const r = parseFlowchart(lines, head.rest);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: r.classDefs, skipped: r.skipped } };
    }
    case 'sequence': {
      const r = parseSequence(lines);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'state': {
      const r = parseState(lines);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: r.classDefs, skipped: r.skipped } };
    }
    case 'class': {
      const r = parseClass(lines);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: r.classDefs, skipped: r.skipped } };
    }
    case 'er': {
      const r = parseEr(lines);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: r.classDefs, skipped: r.skipped } };
    }
    case 'pie': {
      const r = parsePie(lines, head.rest);
      return { ok: true, diagram: { ...base, ...titled(r.title), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'xychart': {
      const r = parseXyChart(lines, head.rest);
      return { ok: true, diagram: { ...base, ...titled(r.title), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'quadrant': {
      const r = parseQuadrant(lines);
      return { ok: true, diagram: { ...base, ...titled(r.title), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'gantt': {
      const r = parseGantt(lines);
      return { ok: true, diagram: { ...base, ...titled(r.title), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'timeline': {
      const r = parseTimeline(lines);
      return { ok: true, diagram: { ...base, ...titled(r.title), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'journey': {
      const r = parseJourney(lines);
      return { ok: true, diagram: { ...base, ...titled(r.title), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'mindmap': {
      const r = parseMindmap(lines, source);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
    case 'gitgraph': {
      const r = parseGitGraph(lines, head.rest);
      return { ok: true, diagram: { ...base, ...titled(undefined), model: r.model, classDefs: {}, skipped: r.skipped } };
    }
  }
}
