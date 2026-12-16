/**
 * `decorationPairOverlap` (#2312): opt-in overlap check between pairs of
 * composed-page decoration elements (`avoidOverlapWith: ['footer', …]`).
 *
 * Ordinary decoration layering is often intentional (a background behind a
 * badge, an illustration under a label), so this check runs only for pairs
 * explicitly requested via `avoidOverlapWith`. Evaluated in final sheet
 * coordinates after all frame-relative anchors and dynamic frame sizes settle.
 * Pure.
 */
import type { BoundingBox, ContentWarning, VDTDesignSlot } from '../../vdt.js';

export interface DecorationPairOverlapInput {
  templateId: string;
  /** The decoration as laid on the sheet (a spread's, before its cut). */
  decoration: VDTDesignSlot | undefined;
  /** Opt-in exclusion lists keyed by declaring element id. */
  avoidByElement: ReadonlyMap<string, readonly string[]>;
  /** Page index (for a spread, the left page's index). */
  pageIndex: number;
  /** For a spread, the right page's index and x shift of the right sheet. */
  rightPageIndex?: number;
  shiftPx?: number;
  dpi: number;
  fenceIndex: number;
  locale?: string;
}

const MM_PER_IN = 25.4;
const PT_PER_IN = 72;
const TOUCH_EPS = 1e-6;
const r1 = (v: number): number => Math.round(v * 10) / 10;

function unionBox(a: BoundingBox, b: BoundingBox): BoundingBox {
  const x0 = Math.min(a.x, b.x);
  const y0 = Math.min(a.y, b.y);
  const x1 = Math.max(a.x + a.width, b.x + b.width);
  const y1 = Math.max(a.y + a.height, b.y + b.height);
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
}

/** Opt-in decoration-to-decoration overlap warnings of one composed page or spread (#2312). */
export function decorationPairOverlapChecks(input: DecorationPairOverlapInput): ContentWarning[] {
  if (input.avoidByElement.size === 0) return [];
  const blocks = input.decoration?.blocks ?? [];
  if (blocks.length === 0) return [];

  const byId = new Map<string, { box: BoundingBox; path?: string }>();
  for (const b of blocks) {
    if (!b.elementId || b.bbox.width <= 0 || b.bbox.height <= 0) continue;
    const prev = byId.get(b.elementId);
    if (!prev) {
      byId.set(b.elementId, {
        box: { ...b.bbox },
        ...(b.configPath !== undefined ? { path: b.configPath } : {}),
      });
    } else {
      prev.box = unionBox(prev.box, b.bbox);
    }
  }

  const mmPx = input.dpi / MM_PER_IN;
  const ptPx = input.dpi / PT_PER_IN;
  const seenPairs = new Set<string>();
  const warnings: ContentWarning[] = [];

  for (const [id, targets] of input.avoidByElement) {
    const el = byId.get(id);
    if (!el) continue;
    for (const targetId of targets) {
      if (!targetId || targetId === id) continue;
      const other = byId.get(targetId);
      if (!other) continue;
      const pairKey = id < targetId ? `${id}\u0000${targetId}` : `${targetId}\u0000${id}`;
      if (seenPairs.has(pairKey)) continue;
      seenPairs.add(pairKey);

      const a = el.box;
      const b = other.box;
      const ix0 = Math.max(a.x, b.x);
      const iy0 = Math.max(a.y, b.y);
      const ix1 = Math.min(a.x + a.width, b.x + b.width);
      const iy1 = Math.min(a.y + a.height, b.y + b.height);
      const iw = ix1 - ix0;
      const ih = iy1 - iy0;
      if (iw <= TOUCH_EPS || ih <= TOUCH_EPS) continue;

      const areaPx2 = iw * ih;
      const overlapMm2 = Math.max(0.1, r1(areaPx2 / (mmPx * mmPx)));
      const candidates: Array<{ dir: 'up' | 'down' | 'left' | 'right'; px: number }> = [
        { dir: 'up', px: (a.y + a.height) - b.y },
        { dir: 'down', px: (b.y + b.height) - a.y },
        { dir: 'left', px: (a.x + a.width) - b.x },
        { dir: 'right', px: (b.x + b.width) - a.x },
      ];
      let best = candidates[0]!;
      for (let i = 1; i < candidates.length; i++) {
        if (candidates[i]!.px < best.px) best = candidates[i]!;
      }
      const displacementMm = Math.max(0.1, r1(best.px / mmPx));
      const displacementPt = Math.max(0.1, r1(best.px / ptPx));
      const cx = (ix0 + ix1) / 2;
      const pageIndex = input.rightPageIndex !== undefined && input.shiftPx !== undefined && cx >= input.shiftPx
        ? input.rightPageIndex
        : input.pageIndex;

      warnings.push({
        kind: 'decorationPairOverlap',
        template: input.templateId,
        fenceIndex: input.fenceIndex,
        element: id,
        ...(el.path !== undefined ? { elementPath: el.path } : {}),
        withElement: targetId,
        ...(other.path !== undefined ? { withElementPath: other.path } : {}),
        overlapMm2,
        displacementMm,
        displacementPt,
        direction: best.dir,
        ...(input.locale ? { locale: input.locale } : {}),
        pageIndex,
      });
    }
  }
  return warnings;
}
