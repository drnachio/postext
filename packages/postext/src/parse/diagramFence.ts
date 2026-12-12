// A diagram fence (#1958): ```` ```mermaid ```` (and, since #1969,
// ```` ```dot ````, ```` ```d2 ````, ```` ```plantuml ````) read as a diagram resource
// rather than a listing. The parser records the fence's source and
// attributes; the build makes the resource (see `withGfmResources`).
import type { DirectiveAttrs } from './types.js';
import type { Dimension, DimensionUnit, DiagramInput, Resource, ResourcePlacement } from '../types.js';
import { UNNUMBERED_RESOURCE_TYPE_ID } from '../defaults/resources/resourceTypes.js';
import { hashString } from '../util/stableHash.js';

/** What the parser keeps of a diagram fence. */
export interface DiagramFenceInfo {
  format: DiagramInput;
  /** The resource's id: the fence's `#id`, else made from its source. */
  id: string;
  source: string;
  attrs: DirectiveAttrs;
}

/** Fence languages read as diagrams, with their format. */
export const DIAGRAM_FENCE_LANGUAGES: Readonly<Record<string, DiagramInput>> = {
  mermaid: 'mermaid',
  dot: 'dot',
  graphviz: 'dot',
  d2: 'd2',
  plantuml: 'plantuml',
  puml: 'plantuml',
};

/** The id a diagram fence's resource takes. `seen` counts the ids made so
 *  far in the text, so two fences of the same source differ. */
export function diagramFenceId(source: string, attrs: DirectiveAttrs, seen: Map<string, number>): string {
  if (attrs.id) return attrs.id;
  const base = `diagram-${hashString(source)}`;
  const n = (seen.get(base) ?? 0) + 1;
  seen.set(base, n);
  return n === 1 ? base : `${base}-${n}`;
}

const UNITS = new Set<DimensionUnit>(['cm', 'mm', 'in', 'pt', 'px', 'em', 'rem']);

/** A width attribute: `60%` (a share of the column), `8cm`, `0.5`. */
export function readWidthAttr(raw: string | undefined): number | Dimension | undefined {
  if (!raw) return undefined;
  const s = raw.trim();
  const pct = /^(\d+(?:\.\d+)?)\s*%$/.exec(s);
  if (pct) {
    const v = Number(pct[1]) / 100;
    return v > 0 && v < 1 ? v : undefined;
  }
  const dim = /^(\d+(?:\.\d+)?)\s*([a-z]+)$/i.exec(s);
  if (dim && UNITS.has(dim[2]!.toLowerCase() as DimensionUnit)) return { value: Number(dim[1]), unit: dim[2]!.toLowerCase() as DimensionUnit };
  const frac = Number(s);
  return Number.isFinite(frac) && frac > 0 && frac < 1 ? frac : undefined;
}

const POSITIONS = new Set(['auto', 'top', 'bottom', 'here', 'paragraph']);
const ALIGNS = new Set(['left', 'center', 'right', 'start', 'end']);

/**
 * The resource a diagram fence makes: with a caption, a numbered resource
 * of `resourceType` (or the fence's `type`) placed as that type places
 * its figures; without one, a drawing set where it stands, unnumbered.
 * `size=page` spans the page, `placement` and `align` and `width` set its
 * placement, `alt` its alt text, `theme` its look.
 */
export function diagramFenceResource(info: DiagramFenceInfo, resourceType: string): Resource {
  const a = info.attrs;
  const caption = a.caption?.trim();
  const placement: ResourcePlacement = {};
  if (!caption) placement.position = 'here';
  if (a.placement && POSITIONS.has(a.placement)) placement.position = a.placement as ResourcePlacement['position'];
  if (a.size === 'page' || a.span === 'page') placement.span = 'page';
  const width = readWidthAttr(a.width);
  if (width !== undefined) placement.width = width;
  if (a.align && ALIGNS.has(a.align)) placement.align = a.align as ResourcePlacement['align'];
  return {
    id: info.id,
    kind: 'diagram',
    typeId: caption ? (a.type || resourceType) : UNNUMBERED_RESOURCE_TYPE_ID,
    ...(caption ? { caption } : {}),
    ...(a.note ? { note: a.note } : {}),
    ...(a.alt ? { altText: a.alt } : {}),
    ...(Object.keys(placement).length > 0 ? { placement } : {}),
    diagram: { format: info.format, source: info.source, ...(a.theme ? { theme: a.theme } : {}) },
  } as Resource;
}
