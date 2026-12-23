// Resources the text only cites (#1444). In the book a `:ref` floats the
// resource it names into the first free slot after the reference (see
// `computeFloatPlan`); the semantic .docx has no pages to float into, so
// such a resource is written once, as a figure, right after the top-level
// block that holds its first reference (after the whole list or box when
// the reference stands inside one). The figure has no source of its own:
// its label is generated text and its caption, note and table cells map to
// the resource's fields, so re-importing an unchanged export changes
// nothing.

import type { ContentBlock } from '../../../parse/types.js';
import { resolveResourcePlacement } from '../../../pipeline/floats/floatPlacement.js';
import { insertParagraphEmbeds } from '../../../pipeline/floats/paragraphEmbeds.js';
import type { ParsedChapter } from '../chapter.js';
import { resourceRefId } from '../../../pipeline/references/crossRefs.js';
import type { Resource, ResourceType } from '../../../types.js';
import type { Node } from '../blocks.js';
import type { WriterContext } from '../context.js';
import { renderFloatedResource } from './figures.js';
import { resourceSpansPage, type Piece } from '../layout/pageSpan.js';

/**
 * The resources a `:ref` floats in the book: cited by one, shown by no
 * `::resource` / `:::figure` block of any chapter, and not placed `here`
 * (the engine sets a `here` resource only where a block stands: one that is
 * only cited is on no page).
 */
export function floatedResources(chapters: readonly { blocks: readonly ContentBlock[] }[], resources: ReadonlyMap<string, Resource>, types: readonly ResourceType[]): Set<string> {
  const shown = new Set<string>();
  const cited = new Set<string>();
  const isResource = (id: string): boolean => resources.has(id);
  for (const ch of chapters) {
    for (const b of ch.blocks) {
      if (b.type === 'resourceBlock' && b.resourceId) shown.add(b.resourceId);
      for (const id of refIds(b, isResource)) cited.add(id);
    }
  }
  const typeById = new Map(types.map((t) => [t.id, t]));
  const out = new Set<string>();
  for (const id of cited) {
    const res = resources.get(id);
    if (!res || shown.has(id)) continue;
    const placement = resolveResourcePlacement(res, typeById.get(res.typeId));
    if (placement.position === 'here' || placement.position === 'paragraph') continue;
    out.add(id);
  }
  return out;
}

/** Use the same first-mention order as the page builder. Keep the
 *  unexpanded array alongside it for source ranges and heading numbers.
 *  The flow writer retains each explicit fence's own words. */
export function paragraphFigures(chapters: readonly ParsedChapter[], resources: Resource[], types: ResourceType[]): void {
  if (!resources.length) return;
  const byType = new Map(types.map(t => [t.id, t]));
  const placed = resources.filter(r => (r.kind === 'bitmap' || r.kind === 'svg' || r.kind === 'video' ||
    (r.kind === 'table' && r.table)) && resolveResourcePlacement(r, byType.get(r.typeId)).position === 'paragraph');
  if (!placed.length) return;
  const seen = new Set<string>();
  const inserted = new Set<string>();
  for (const chapter of chapters) {
    const original = chapter.blocks;
    const blocks = insertParagraphEmbeds(original, placed, types, seen);
    if (blocks !== original) {
      // Only a newly created zero-width placement needs the original
      // declaration. Keep the authored array and parser cache untouched.
      const declarations = new Map<string, NonNullable<ContentBlock['figure']>>();
      for (const b of original) {
        if (!b.resourceId || !b.figure) continue;
        const prev = declarations.get(b.resourceId);
        if (!prev || (!prev.words && b.figure.words)) declarations.set(b.resourceId, b.figure);
      }
      for (const b of blocks) {
        if (b.type !== 'resourceBlock' || !b.resourceId || b.sourceStart !== b.sourceEnd) continue;
        inserted.add(b.resourceId);
        const figure = declarations.get(b.resourceId);
        if (figure) b.figure = figure;
      }
    }
    const body = inserted.size ? blocks.filter(b => b.type !== 'resourceBlock' || !b.resourceId ||
      b.sourceStart === b.sourceEnd || !inserted.has(b.resourceId)) : blocks;
    for (const b of body) if (b.type === 'resourceBlock' && b.resourceId) seen.add(b.resourceId);
    if (body !== original) chapter.flow = body;
  }
}

/** The resource ids a block's `:ref`s name, in reading order. */
function refIds(b: ContentBlock, isResource: (id: string) => boolean): string[] {
  const out: string[] = [];
  for (const s of b.spans) if (s.ref && !s.ref.anchor && s.ref.resourceId) out.push(resourceRefId(s.ref.resourceId, isResource));
  return out;
}

function collect(nodes: readonly Node[], into: ContentBlock[]): void {
  for (const n of nodes) {
    if ('block' in n) into.push(n.block);
    else collect(n.children, into);
  }
}

/** The figures of the floated resources first cited inside `nodes` (a
 *  top-level block, list or box), each written once in the book; one set
 *  across the page takes the whole text area. */
export function floatedAfter(ctx: WriterContext, nodes: readonly Node[]): Piece[] {
  if (!ctx.floated.size) return [];
  const blocks: ContentBlock[] = [];
  collect(nodes, blocks);
  const out: Piece[] = [];
  const isResource = (id: string): boolean => ctx.resources.has(id);
  for (const b of blocks) {
    for (const id of refIds(b, isResource)) {
      if (!ctx.floated.has(id) || ctx.floatedPlaced.has(id)) continue;
      ctx.floatedPlaced.add(id);
      const span = resourceSpansPage(ctx, id);
      out.push({ xml: renderFloatedResource(ctx, id, span ? Math.round((ctx.textAreaPx * 1440) / ctx.units.dpi) : ctx.textTwips), span });
    }
  }
  return out;
}
