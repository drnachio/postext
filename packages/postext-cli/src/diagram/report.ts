// The check of one diagram (#2033): the entry `postext diagram --json`
// gives it, and its warnings in the schema every command uses for a
// `diagram` warning (`postext check --json` included).

import { formatWarning, type DiagramProblem, type DiagramProblemReport, type StandaloneDiagram } from 'postext';
import type { Warning } from '../log';
import type { DiagramTarget } from './targets';

const round = (v: number, k = 10) => Math.round(v * k) / k;

/** The problems an error: the diagram prints as an empty box. */
export const ERROR_PROBLEMS: ReadonlySet<DiagramProblem> = new Set(['syntaxError', 'typeUnsupported']);

/** Where in its file a problem of the diagram's own source is: its line
 *  in the chapter for a block, in the file for a standalone diagram. */
function atOf(target: DiagramTarget, p: DiagramProblemReport): string {
  return `${target.file}:${p.line !== undefined ? target.line + p.line - 1 : Math.max(1, target.line - 1)}`;
}

/** A problem as the CLI's warning: kind `diagram`, its fields as data. */
export function diagramWarning(target: DiagramTarget, d: StandaloneDiagram, p: DiagramProblemReport): Warning {
  const format = target.input.format !== 'mermaid' ? { format: target.input.format } : {};
  const data = { resourceId: target.id, ...p, ...format };
  // A syntax error that drops the whole diagram is an error; one line
  // left out of a drawing that stands is a warning.
  const severity = d.failed && ERROR_PROBLEMS.has(p.problem) ? 'error' : 'warning';
  return { kind: 'diagram', severity, message: formatWarning({ kind: 'diagram', ...data }), at: atOf(target, p), data };
}

export interface DiagramEntry {
  id: string;
  source: string;
  format: string;
  kind?: string;
  theme: string;
  caption?: string;
  width: { context: StandaloneDiagram['context']; columnPx: number; columnMm: number; slotPx: number; slotMm: number };
  naturalPx: { width: number; height: number };
  scale: number;
  printedMm: { width: number; height: number };
  minStrokePt: number;
  minTextPt: number;
  alt: string;
  description?: string;
  nodes?: unknown[];
  steps?: number;
  em?: number;
  nudge?: Record<string, { x: number; y: number }>;
  failed: boolean;
  digest: string;
  output?: string;
  warnings: Array<Pick<Warning, 'kind' | 'severity' | 'at'> & DiagramProblemReport & { format?: string }>;
}

/** The check JSON entry of one drawn diagram. */
export function diagramEntry(target: DiagramTarget, d: StandaloneDiagram, digest: string, output?: string): DiagramEntry {
  const mm = (px: number) => round((px * 25.4) / d.dpi);
  const pt = (px: number) => round((px * 72) / d.dpi, 100);
  const r = d.render;
  return {
    id: target.id,
    source: `${target.file}:${target.line}`,
    format: target.input.format,
    ...(r.kind ? { kind: r.kind } : {}),
    theme: d.theme,
    ...(target.caption ? { caption: target.caption } : {}),
    width: { context: d.context, columnPx: round(d.columnPx), columnMm: mm(d.columnPx), slotPx: round(d.slotPx), slotMm: mm(d.slotPx) },
    naturalPx: { width: round(r.drawing.widthPx), height: round(r.drawing.heightPx) },
    scale: round(d.scale, 1000),
    printedMm: { width: mm(d.widthPx), height: mm(d.heightPx) },
    minStrokePt: pt(d.minStrokePx),
    minTextPt: pt(d.minTextPx),
    alt: d.alt,
    ...(r.description ? { description: r.description } : {}),
    ...(r.nodes ? { nodes: r.nodes.map((n) => ({ ...n, x: round(n.x), y: round(n.y), w: round(n.w), h: round(n.h) })) } : {}),
    ...(r.steps ? { steps: r.steps } : {}),
    ...(r.em ? { em: round(r.em, 100) } : {}),
    ...(d.nudge ? { nudge: { ...d.nudge } } : {}),
    failed: d.failed,
    digest,
    ...(output ? { output } : {}),
    warnings: d.problems.map((p) => {
      const w = diagramWarning(target, d, p);
      return { kind: 'diagram', severity: w.severity, ...p, ...(target.input.format !== 'mermaid' ? { format: target.input.format } : {}), ...(w.at ? { at: w.at } : {}) };
    }),
  };
}
