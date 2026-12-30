// Only the checkout's reference build sets figures with the old page pipeline.
import type { PostextConfig, Resource } from '../../types.js';
import type { ResolvedConfig } from '../../vdt.js';
import type { DiagramRender } from '../../diagrams/types.js';
import type { DiagramProblemReport } from './diagramStandalone.js';
import { layoutResourceBlock } from './resourceLayout/resourceBlock.js';
import { effectiveResourceTypes } from '../../defaults/resources/resourceTypes.js';

export function previewDiagram(resource: Resource, config: PostextConfig | undefined, resolved: ResolvedConfig, slotPx: number): {
  set: { scale: number; widthPx: number; heightPx: number; minStrokePx: number; minTextPx: number };
  render?: DiagramRender;
  problems?: DiagramProblemReport[];
} | undefined {
  const { typeId, caption } = resource;
  try {
    const types = effectiveResourceTypes(config, [resource]);
    const laid = layoutResourceBlock({
      resource,
      resourceType: types.find((t) => t.id === typeId),
      number: caption ? '1' : '',
      resolved,
      columnWidth: slotPx,
      resourceNumbering: {},
      resourceTypes: types,
      resources: [resource],
    });
    const d = laid.block.score?.diagram;
    if (!d || d.failed) return undefined;
    return { set: { scale: d.scale, widthPx: laid.block.bodyRect.width, heightPx: laid.block.bodyRect.height, minStrokePx: d.minStrokePx, minTextPx: d.minTextPx } };
  } catch {
    return undefined;
  }
}
