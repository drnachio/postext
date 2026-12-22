import { isLogicalEdge, physicalPlacement } from '../logicalEdges.js';
import type { ResolvedPlacedDesignElement, ResolvedDesignElement } from '../../types.js';
import { cjkCompositionKey, getCjkComposition } from '../../measure/cjk/cjkPunctuation.js';
import { measureLanguageKey, measurementGeneration, onTextWidthCacheClear } from '../../measure/canvas.js';
import { layoutVerticalTextElement } from './elements.js';
import { type AnchorResult, type AnchorReference, topoSort } from './geometry.js';
import { type ResolvedTextPrimitive, type LayoutIssue, type LayoutContext, elementOnPage } from './primitives.js';

export interface CachedSlotPlan {
  candidates: ResolvedDesignElement[];
  ordered: ResolvedPlacedDesignElement[];
  issues: LayoutIssue[];
}

const slotPlanCache = new WeakMap<readonly ResolvedDesignElement[], { hasFenceCond: boolean; plans: Map<string, CachedSlotPlan> }>();

export function getStaticSlotPlan(
  elements: readonly ResolvedDesignElement[],
  pageIndex: number,
  pageRole: LayoutContext['pageRole'],
  startRight: boolean,
): CachedSlotPlan | undefined {
  let entry = slotPlanCache.get(elements);
  if (!entry) {
    let hasFenceCond = false;
    for (let i = 0; i < elements.length; i++) {
      const el = elements[i]!;
      if (el.when !== undefined || el.unless !== undefined) { hasFenceCond = true; break; }
    }
    entry = { hasFenceCond, plans: new Map() };
    slotPlanCache.set(elements, entry);
  }
  if (entry.hasFenceCond) return undefined;
  // Page zero may suppress a running element needed by later rectos.
  const key = `${pageIndex === 0 ? 'first' : pageIndex & 1}|${pageRole ?? ''}|${startRight ? 1 : 0}`;
  let plan = entry.plans.get(key);
  if (!plan) {
    const candidates: ResolvedDesignElement[] = [];
    const placed: ResolvedPlacedDesignElement[] = [];
    for (let i = 0; i < elements.length; i++) {
      const raw = elements[i]!;
      if (!elementOnPage(raw, pageIndex, pageRole)) continue;
      const el = raw.kind !== 'connector' && isLogicalEdge(raw.placement.anchor.edge)
        ? { ...raw, placement: physicalPlacement(raw.placement, startRight) }
        : raw;
      candidates.push(el);
      if (el.kind !== 'connector') placed.push(el);
    }
    const issues: LayoutIssue[] = [];
    const ordered = topoSort(placed, issues, undefined);
    plan = { candidates, ordered, issues };
    entry.plans.set(key, plan);
  }
  return plan;
}

const vertElId = new WeakMap<ResolvedPlacedDesignElement, number>();
const vertFpToId = new Map<string, number>();
let nextVertElId = 1;
const vertTextCache = new Map<string, ResolvedTextPrimitive[]>();
let vertGen = -1;
let vertLang = '';
let vertCjk = '';
onTextWidthCacheClear(() => { vertTextCache.clear(); });

export function cachedVerticalText(
  el: Extract<ResolvedPlacedDesignElement, { kind: 'text' }>,
  text: string,
  pin: AnchorResult,
  fillRef: AnchorReference,
  dpi: number,
  useElementEdge: boolean,
  seams: readonly number[] | undefined,
  chipStyles: Parameters<typeof layoutVerticalTextElement>[7],
  typedRows: ReadonlyMap<number, number> | undefined,
): ResolvedTextPrimitive[] {
  if (
    (seams && seams.length > 0) || chipStyles || (typedRows && typedRows.size > 0) || el.inlineMarks
    || el.content.includes('{pageNumber}') || el.content.includes('{pageLabel}')
  ) {
    return layoutVerticalTextElement(el, text, pin, fillRef, dpi, useElementEdge, seams, chipStyles, typedRows);
  }
  const gen = measurementGeneration();
  const lang = measureLanguageKey();
  const comp = getCjkComposition();
  const cjk = `${cjkCompositionKey(comp)}${comp.plainDesignText ? ':pd' : ''}`;
  if (gen !== vertGen || lang !== vertLang || cjk !== vertCjk) {
    vertTextCache.clear();
    vertGen = gen;
    vertLang = lang;
    vertCjk = cjk;
  }
  let id = vertElId.get(el);
  if (id === undefined) {
    const fp = JSON.stringify(el);
    id = vertFpToId.get(fp);
    if (id === undefined) {
      if (vertFpToId.size >= 512) vertFpToId.clear();
      id = nextVertElId++;
      vertFpToId.set(fp, id);
    }
    vertElId.set(el, id);
  }
  const key = `${id}|${dpi}|${pin.anchorX}|${pin.anchorY}|${pin.pinX}|${pin.pinY}|${fillRef.x}|${fillRef.y}|${fillRef.width}|${fillRef.height}|${useElementEdge ? 1 : 0}|${text}`;
  const hit = vertTextCache.get(key);
  if (hit) return hit.map((p) => ({ ...p }));
  const prims = layoutVerticalTextElement(el, text, pin, fillRef, dpi, useElementEdge, seams, chipStyles, typedRows);
  if (vertTextCache.size >= 512) vertTextCache.clear();
  vertTextCache.set(key, prims);
  return prims.map((p) => ({ ...p }));
}
