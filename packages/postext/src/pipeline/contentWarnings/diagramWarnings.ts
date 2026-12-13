// The warnings of diagrams written as code (#1958): what reading and
// drawing each one met, and whether it prints too small, once per
// diagram, at the block that sets it.
import type { ContentWarning, VDTBlock, VDTDocument } from '../../vdt.js';
import type { DiagramProblem } from '../../vdt/contentWarnings/layout.js';
import { diagramsOf } from '../../defaults/resources/diagrams.js';
import { DIAGRAM_FORMAT_NAMES } from '../../diagrams/parse.js';
import { diagramSizeProblems } from '../resources/diagramStandalone.js';

/** The `diagram` warnings of the diagrams `doc` sets; `sourceRangeOf`
 *  gives the range of the content block that sets one (the diagram's own
 *  fence, given its id, when the text has one). */
export function diagramWarnings(
  doc: VDTDocument,
  sourceRangeOf?: (contentIndex: number, resourceId: string) => { start: number; end: number } | undefined,
): ContentWarning[] {
  const out: ContentWarning[] = [];
  const seen = new Set<string>();
  const diagrams = diagramsOf(doc.config);
  const dpi = doc.config.page.dpi;
  doc.pages.forEach((page, pageIndex) => {
    const blocks: VDTBlock[] = [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? [])];
    for (const block of blocks) {
      const rb = block.resourceBlock;
      const d = rb?.kind === 'diagram' ? rb.score?.diagram : undefined;
      if (!rb || !d || seen.has(rb.resource.id)) continue;
      seen.add(rb.resource.id);
      // At the diagram's own fence, not at the paragraph a floated figure
      // is anchored to (#2033).
      const range = block.contentIndex !== undefined ? sourceRangeOf?.(block.contentIndex, rb.resource.id) : undefined;
      const format = rb.resource.diagram?.format;
      const at = { pageIndex, ...(format && format !== 'mermaid' ? { format } : {}), ...(range ? { sourceStart: range.start, sourceEnd: range.end } : {}) };
      const push = (problem: DiagramProblem, extra: Partial<Extract<ContentWarning, { kind: 'diagram' }>> = {}) =>
        out.push({ kind: 'diagram', resourceId: rb.resource.id, problem, ...extra, ...at });
      for (const w of d.warnings) {
        push(w.problem as DiagramProblem, { ...(w.name ? { name: w.name } : {}), ...(w.line ? { line: w.line } : {}), ...(w.text ? { text: w.text } : {}) });
      }
      if (d.failed) continue;
      for (const { problem, ...extra } of diagramSizeProblems(d, diagrams, dpi)) push(problem, extra);
    }
  });
  return out;
}

/** The message of a `diagram` warning (#1958). */
export function diagramWarningText(w: Extract<ContentWarning, { kind: 'diagram' }>): string {
  const what = `The diagram "${w.resourceId}"`;
  const lang = w.format ? DIAGRAM_FORMAT_NAMES[w.format] : 'Mermaid';
  switch (w.problem) {
    case 'syntaxError':
      return w.line !== undefined
        ? `${what}: line ${w.line} could not be read${w.text ? ` ("${w.text}")` : ''} and was left out — check its ${lang} syntax${w.format ? ', or the subset of it Postext reads' : ''}`
        : `${what} could not be read as a diagram and prints as an empty box — check its ${lang} syntax, or mark the fence {listing} to print it as code`;
    case 'typeUnsupported':
      return `${what} is a ${lang} ${w.name ?? ''} diagram, which Postext does not draw yet — it prints as an empty box; mark the fence {listing} to print it as code`;
    case 'styleIgnored':
      return `${what} sets its own colours (${w.name ?? 'style'}), left out under diagrams.sourceStyles 'classes' — give the class a look in diagrams.classes, or set diagrams.sourceStyles: 'honour'`;
    case 'unknownClass':
      return `${what} uses the class "${w.name ?? ''}", which no diagrams.classes entry styles — it is drawn plain`;
    case 'unknownTheme':
      return `${what} asks for the theme "${w.name ?? ''}", which is neither built in nor in diagramThemes — it is drawn in the book's theme`;
    case 'chartDataMissing':
      return `${what} is a chart with no values to plot`;
    case 'scaled':
      return `${what} is set at ${Math.round((w.scale ?? 1) * 100)} % of its size to fit its column, under diagrams.minScale — span the page (size=page), split it, or set it sideways (direction LR/TB)`;
    case 'hairline':
      return `${what} has strokes ${w.sizePt ?? 0} pt thick as set, under diagrams.print.minStrokeWidth — they may not print; thicken edge.width or node.strokeWidth, or let it stand wider`;
    case 'staleHint':
      return `${what} keeps a layout hint for the node "${w.name ?? ''}", which it no longer has — the hint is dropped; move the box again or take "${w.name ?? ''}" out of its nudge attribute`;
    case 'textTooSmall':
      return `${what} has words ${w.sizePt ?? 0} pt high as set, under diagrams.print.minTextSize — let it stand wider (size=page) or shorten its labels`;
  }
}
