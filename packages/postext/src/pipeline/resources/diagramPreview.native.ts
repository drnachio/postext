// A diagram on its own has the same drawing, slot, caption and findings
// as its figure in a book. All dimensions below are layout pixels.
import type { PostextConfig, Resource } from '../../types.js';
import type { ResolvedConfig } from '../../vdt.js';
import type { DiagramRender, DiagramWarning } from '../../diagrams/types.js';
import type { DiagramKind } from '../../diagrams/model.js';
import type { DiagramProblemReport } from './diagramStandalone.js';
import { diagramsOf } from '../../defaults/resources/diagrams.js';
import { DIAGRAM_PROBLEM_OF } from './diagramResources.js';
import { openLayout } from '../nativeDesk.js';

const kinds = new Map(Object.entries(DIAGRAM_PROBLEM_OF).map(([kind, problem]) => [problem, kind as DiagramWarning['kind']]));

export function previewDiagram(resource: Resource, config: PostextConfig | undefined, resolved: ResolvedConfig, slotPx: number) {
  const layout = openLayout();
  try {
    const session = layout.session;
    session.open('', { config, bundledFallbacks: true, fontMatching: 'css' });
    const score = session.diagramPreview(resource, slotPx, diagramsOf(resolved).fit === 'column');
    const info = score.diagram!;
    const problems = info.warnings as DiagramProblemReport[];
    const warnings: DiagramWarning[] = [];
    for (const { problem, ...details } of problems) {
      const kind = kinds.get(problem);
      if (kind) warnings.push({ kind, ...details });
    }
    const drawing = score.systems[0]?.system ?? { widthPx: 0, heightPx: 0, svg: '', items: [], textFont: '' };
    const { scale, minStrokePx, minTextPx } = info;
    const render: DiagramRender = {
      drawing, alt: score.alt ?? '', warnings,
      minStroke: minStrokePx / scale, minText: minTextPx / scale,
      ...(info.failed ? { failed: true } : {}),
      ...(info.type ? { kind: info.type as DiagramKind } : {}),
      ...(info.description ? { description: info.description } : {}),
      ...(info.steps ? { steps: info.steps } : {}),
      ...(info.nodes ? { nodes: info.nodes, em: info.em } : {}),
    };
    return { render, problems, set: {
      scale, widthPx: drawing.widthPx * scale, heightPx: drawing.heightPx * scale, minStrokePx, minTextPx,
    } };
  } finally {
    layout.close();
  }
}
