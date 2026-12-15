// Drawn exercise parts that run past their box (#2207): a grid, a match's
// columns or an answer area wider (or taller) than the content box the
// layout gave it, found on the laid-out pages.
import type { ContentWarning, VDTBlock, VDTDocument } from '../vdt.js';

/** Ink past the box by no more than this, points, is no overflow (a rule's
 *  half stroke stands on the box's edge). */
const SLACK_PT = 0.5;

/** The id of a drawn part's box, `__postext-ex-<style>-frame-<part>-<ordinal>…`:
 *  `grid` for a match, a word search, a crossword or an operation, `area`
 *  for a writing area. */
const DRAWN_PART = /^__postext-ex-.*-(match|grid|area)-(\d+)(?:-|$)/;

/**
 * An `exerciseOverflow` warning for each drawn exercise part whose ink runs
 * past its box by more than half a point: the exercise's kind, ordinal and
 * printed number (from `doc.exercises`), the part, its block and the largest
 * overhang, points, on the page it was placed on.
 */
export function exerciseOverflowWarnings(doc: VDTDocument): ContentWarning[] {
  const records = doc.exercises ?? [];
  if (records.length === 0) return [];
  const toPt = 72 / (doc.config?.page.dpi ?? 72);
  const placed = new Set<VDTBlock>(doc.blocks);
  for (const page of doc.pages) for (const b of page.floats ?? []) placed.add(b);
  const out: ContentWarning[] = [];
  for (const b of placed) {
    const slot = b.designOverlay;
    const m = b.type === 'callout' && slot && slot.blocks.length > 0 ? DRAWN_PART.exec(b.callout?.styleId ?? '') : null;
    if (!m || b.pageIndex < 0) continue;
    const box = slot!.bbox;
    let left = box.x;
    let right = box.x + box.width;
    let top = box.y;
    let bottom = box.y + box.height;
    for (const d of slot!.blocks) {
      if (d.kind === 'text') {
        // A text's ink is its lines, not the room it was given.
        for (const line of d.lines) {
          left = Math.min(left, d.bbox.x + line.xOffset);
          right = Math.max(right, d.bbox.x + line.xOffset + line.width);
        }
        if (d.lines.length > 0) {
          top = Math.min(top, d.bbox.y);
          bottom = Math.max(bottom, d.bbox.y + d.bbox.height);
        }
      } else {
        left = Math.min(left, d.bbox.x);
        right = Math.max(right, d.bbox.x + d.bbox.width);
        top = Math.min(top, d.bbox.y);
        bottom = Math.max(bottom, d.bbox.y + d.bbox.height);
      }
    }
    const over = Math.max(box.x - left, right - (box.x + box.width), box.y - top, bottom - (box.y + box.height)) * toPt;
    if (!(over > SLACK_PT)) continue;
    const ordinal = Number(m[2]);
    const record = records.find((r) => r.ordinal === ordinal);
    out.push({
      kind: 'exerciseOverflow',
      part: m[1] === 'area' ? 'area' : 'grid',
      overflowPt: Math.round(over * 10) / 10,
      blockId: b.id,
      ...(record ? { exerciseKind: record.kind, ordinal: record.ordinal, ...(record.number ? { number: record.number } : {}) } : {}),
      ...(b.sourceStart !== undefined ? { sourceStart: b.sourceStart } : {}),
      ...(b.sourceEnd !== undefined ? { sourceEnd: b.sourceEnd } : {}),
      pageIndex: b.pageIndex,
    });
  }
  return out;
}
