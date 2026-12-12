// Cross-references as `xref` (#1964): to a figure or table, a numbered
// formula, a section or an inline anchor, printing what the engine prints
// for them.

import { resourceRefId } from '../../pipeline/references/crossRefs.js';
import type { InlineSpan } from '../../parse/types.js';
import type { Resource } from '../../types.js';
import { resourceRefLabel } from '../../word/semantic/engineNumbers.js';
import { resourceXmlId, type JatsContext } from '../context.js';
import { el, esc } from '../xml.js';

type Ref = NonNullable<InlineSpan['ref']>;

/** JATS `@ref-type` of a resource's `xref`. */
export function resourceRefType(r: Resource): string {
  if (r.kind === 'table') return 'table';
  if (r.kind === 'bitmap' || r.kind === 'svg' || r.kind === 'diagram' || r.kind === 'score' || r.kind === 'video') return 'fig';
  return 'other';
}

/** The resource an id names, written as written or without its
 *  pandoc-crossref prefix (`fig:`). */
export function resourceOf(ctx: JatsContext, id: string): Resource | undefined {
  return ctx.resources.get(resourceRefId(id, (x) => ctx.resources.has(x)));
}

const bare = (id: string): string => id.replace(/^(?:fig|tbl|eq|sec|lst):/, '');

/** An `xref` for a `:ref`, or its text when nothing in the article bears
 *  that id. */
export function refXml(ctx: JatsContext, ref: Ref): string {
  const id = ref.resourceId;
  const res = resourceOf(ctx, id);
  if (res) {
    ctx.referenced.add(res.id);
    const text = ref.text ?? resourceRefLabel(ref, ctx.numbers, [...ctx.resources.values()], ctx.resolved);
    return el('xref', { 'ref-type': resourceRefType(res), rid: resourceXmlId(ctx, res.id) }, esc(text));
  }
  const eqId = ctx.targets.has(id) ? id : ctx.targets.has(bare(id)) ? bare(id) : undefined;
  if (eqId !== undefined) {
    const t = ctx.targets.get(eqId)!;
    const rid = ctx.formulas.get(eqId);
    const text = ref.text ?? (ref.style === 'number' ? t.number : t.label);
    if (rid) return el('xref', { 'ref-type': 'disp-formula', rid }, esc(text));
    return esc(text);
  }
  const heading = ctx.headings.get(id) ?? ctx.headings.get(bare(id));
  if (heading) {
    const text = ref.text ?? (ref.style === 'title' || !heading.number ? heading.title : heading.number);
    return el('xref', { 'ref-type': 'sec', rid: heading.xmlId }, esc(text));
  }
  const anchor = ctx.anchors.get(id);
  if (anchor) return el('xref', { rid: anchor }, esc(ref.text ?? id));
  ctx.warn('refUnresolved', `Nothing in the article has the id "${id}": the reference is written as text`, id);
  return esc(ref.text ?? id);
}

/** The cross-reference a citation stands for (`[@fig:x]`, `@eq:y`), when
 *  its one key names a figure, a table, a formula or a section. */
export function citationAsRef(ctx: JatsContext, span: InlineSpan): Ref | undefined {
  const items = span.citation?.cluster.items;
  if (!items || items.length !== 1) return undefined;
  const id = items[0]!.id;
  if (ctx.citations?.hasKey(id)) return undefined;
  if (resourceOf(ctx, id) || ctx.targets.has(id) || ctx.targets.has(bare(id)) || ctx.headings.has(id) || ctx.headings.has(bare(id))) {
    return { resourceId: id };
  }
  return undefined;
}
