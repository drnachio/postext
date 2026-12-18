/**
 * Arabic vowel marks (ḥarakāt, tashkīl) in a laid-out document (#376).
 *
 * The marks a vocalised text carries (fatḥa, ḍamma, kasra, tanwīn, sukūn,
 * shadda, the dagger alef, the Qurʾānic annotation signs) stack over and
 * under the letters, so the ink of a vocalised line reaches far past the
 * letters' own ascenders and descenders. The line pitch never changes for
 * them, as for the Chinese marks (`cjkMarks.ts`): they live in the leading.
 *
 * - Each vocalised line carries how far its ink reaches (`VDTLine.markInk`),
 *   measured once here so every renderer clips columns without measuring.
 * - Where the marks of one line meet the ink of the line above or below,
 *   the paragraph is reported (`arabicMarksExceedLeading`). Two lines are
 *   compared word by word, and two words whose boxes meet are compared pixel
 *   column by pixel column (`profileNeedCoords`, #445).
 *
 * A document without vowel marks is looked at once per line and left as it was.
 */

import type { ContentWarning, VDTBlock, VDTDocument, VDTLine, VDTLineSegment, VDTPage } from '../vdt.js';
import { measureLanguageKey } from '../measure/canvas.js';
import { fontEm } from '../measure/vertical.js';
import { segmentFont, segmentPositions } from './cjkMarks.js';
import { lineTrailingTracking, lineInkExtent } from '../paint/lineInk.js';
import { ridesWith, standsAsMade } from '../pipeline/build/passMade.js';
import {
  ARABIC_MARK_RANGE_RE,
  ARABIC_MARK_RE,
  currentInkCaches,
  hasArabicMarks,
  inkBoxOf,
  inkBoxOfIn,
  inkWordsFor,
  profileNeedCoords,
  type Ink,
  type WordInk,
} from './arabicMarksInk.js';
import { annotateArabicMarksWasm } from './arabicMarksWasm.js';

export { ARABIC_MARK_RE, hasArabicMarks, inkBoxOf };

type BlockLike = Parameters<typeof segmentPositions>[1];

/** Fast check matching `text.trim() !== ''` without allocating a trimmed string. */
function hasNonSpace(text: string): boolean {
  const len = text.length;
  if (len === 0) return false;
  const c0 = text.charCodeAt(0);
  if (c0 > 0x20 && c0 !== 0xA0 && c0 < 0x1680) return true;
  return text.trim() !== '';
}

const round = (v: number): number => Math.round(v * 1000) / 1000;

/** The font a segment is painted in (fast-paths default body font). */
function fontOfSeg(seg: VDTLineSegment, block: BlockLike): string {
  return !seg.fontString && !seg.bold && !seg.italic ? block.fontString : segmentFont(seg, block);
}

/** Words of a line stored as flat parallel arrays in visual x-ascending order
 *  (zero per-word object allocations). `maxX1` is omitted when `x1s` is
 *  monotonically non-decreasing. */
interface VisualLine {
  x0s: number[];
  x1s: number[];
  segs: VDTLineSegment[];
  /** Indices into `x0s/x1s/segs` of words holding an Arabic mark, or undefined. */
  markedIdx: number[] | undefined;
  /** Parallel boolean flags when `markedIdx` is non-empty. */
  isMarked: boolean[] | undefined;
  maxX1: number[] | undefined;
  /** Lazily populated `Ink` per word index so Pass 1 measurements are reused in Pass 3. */
  inks: (Ink | undefined)[] | undefined;
}

function inkOfWord(vl: VisualLine, idx: number, block: BlockLike, language: string, blockWords?: Map<string, Ink>): Ink {
  let inks = vl.inks;
  if (inks === undefined) {
    inks = new Array<Ink | undefined>(vl.segs.length);
    vl.inks = inks;
  }
  let ink = inks[idx];
  if (ink === undefined) {
    const seg = vl.segs[idx]!;
    if (blockWords !== undefined && !seg.fontString && !seg.bold && !seg.italic) {
      ink = blockWords.get(seg.text) ?? inkBoxOfIn(seg.text, block.fontString, language);
    } else {
      ink = inkBoxOfIn(seg.text, fontOfSeg(seg, block), language);
    }
    inks[idx] = ink;
  }
  return ink;
}

/** Place the text words of `line` directly in visual flow order without
 *  allocating intermediate `xs`/`widths` arrays or per-word objects. */
function linePlacedVisual(line: VDTLine, block: BlockLike, mayHaveMarks: boolean): VisualLine {
  const segments = line.segments;
  if (!segments || segments.length === 0) {
    if (!hasNonSpace(line.text)) {
      return { x0s: [], x1s: [], segs: [], markedIdx: undefined, isMarked: undefined, maxX1: undefined, inks: undefined };
    }
    const seg: VDTLineSegment = { kind: 'text', text: line.text, width: line.bbox.width };
    const mk = mayHaveMarks && hasArabicMarks(line.text);
    return {
      x0s: [line.bbox.x],
      x1s: [line.bbox.x + line.bbox.width],
      segs: [seg],
      markedIdx: mk ? [0] : undefined,
      isMarked: mk ? [true] : undefined,
      maxX1: undefined,
      inks: undefined,
    };
  }
  const len = segments.length;
  const lineIndent = line.bbox.x - block.bbox.x;
  const effectiveWidth = block.bbox.width - lineIndent;
  let start = line.bbox.x;
  let justified: number | undefined;
  const align = block.textAlign;
  if (align === 'justify') {
    let wordWidth = 0;
    let natural = 0;
    let spaces = 0;
    for (let i = 0; i < len; i++) {
      const seg = segments[i]!;
      if (seg.hangs) continue;
      if (seg.kind === 'space' && !seg.autospace) spaces++;
      else wordWidth += seg.width;
      natural += seg.width;
    }
    if (spaces > 0 && !line.tabbed && ((!line.isLastLine && !line.ragged) || natural > effectiveWidth)) {
      justified = (effectiveWidth - wordWidth) / spaces;
    }
  } else if (align === 'center' || align === 'right') {
    const tracking = (block.letterSpacing ?? 0) + (line.letterSpacing ?? 0);
    const trailing = lineTrailingTracking(line, tracking);
    const slack = Math.max(0, effectiveWidth - (lineInkExtent(line, 0).width - trailing));
    start += align === 'center' ? slack / 2 : slack;
  }
  const order = line.order;
  const hasOrder = order !== undefined && order.length === len;
  const x0s: number[] = [];
  const x1s: number[] = [];
  const segs: VDTLineSegment[] = [];
  let markedIdx: number[] | undefined;
  let isMarked: boolean[] | undefined;
  let x = start;
  let prevX0 = -Infinity;
  let prevX1 = -Infinity;
  let asc = true;
  let nonDecX1 = true;
  for (let k = 0; k < len; k++) {
    const seg = segments[hasOrder ? order[k]! : k]!;
    const w = seg.kind === 'space' && !seg.autospace && justified !== undefined ? justified : seg.width;
    if (seg.kind === 'text' && hasNonSpace(seg.text)) {
      const idx = segs.length;
      const x0 = x;
      const x1 = x + w;
      if (x0 < prevX0) asc = false;
      if (x1 < prevX1) nonDecX1 = false;
      prevX0 = x0;
      prevX1 = x1;
      x0s.push(x0);
      x1s.push(x1);
      segs.push(seg);
      if (mayHaveMarks) {
        const mk = hasArabicMarks(seg.text);
        if (mk) {
          if (markedIdx === undefined) {
            markedIdx = [];
            if (idx > 0) isMarked = new Array<boolean>(idx).fill(false);
          }
          markedIdx.push(idx);
          if (isMarked !== undefined) isMarked.push(true);
        } else if (markedIdx !== undefined) {
          if (isMarked === undefined) isMarked = new Array<boolean>(idx).fill(true);
          isMarked.push(false);
        }
      }
    }
    x += w;
  }
  if (asc && nonDecX1) {
    return { x0s, x1s, segs, markedIdx, isMarked, maxX1: undefined, inks: undefined };
  }
  const n = segs.length;
  if (!asc) {
    const perm = new Array<number>(n);
    for (let i = 0; i < n; i++) perm[i] = i;
    perm.sort((a, b) => x0s[a]! - x0s[b]!);
    const sx0 = new Array<number>(n);
    const sx1 = new Array<number>(n);
    const ssegs = new Array<VDTLineSegment>(n);
    const smk = isMarked ? new Array<boolean>(n) : undefined;
    const smIdx: number[] | undefined = markedIdx ? [] : undefined;
    const maxX1 = new Array<number>(n);
    let hi = -Infinity;
    for (let i = 0; i < n; i++) {
      const p = perm[i]!;
      sx0[i] = x0s[p]!;
      const x1 = x1s[p]!;
      sx1[i] = x1;
      if (x1 > hi) hi = x1;
      maxX1[i] = hi;
      ssegs[i] = segs[p]!;
      if (smk) {
        const m = isMarked![p]!;
        smk[i] = m;
        if (m) smIdx!.push(i);
      }
    }
    return { x0s: sx0, x1s: sx1, segs: ssegs, markedIdx: smIdx, isMarked: smk, maxX1, inks: undefined };
  }
  const maxX1 = new Array<number>(n);
  let hi = -Infinity;
  for (let i = 0; i < n; i++) {
    const x1 = x1s[i]!;
    if (x1 > hi) hi = x1;
    maxX1[i] = hi;
  }
  return { x0s, x1s, segs, markedIdx, isMarked, maxX1, inks: undefined };
}

/** The words of a line with their ink, at the x the renderers paint them
 *  (the flow order `VDTLine.order` followed when the line has one). Spaces,
 *  formulas, chips and swatches hold no Arabic and are left out. */
export function lineWordInks(line: VDTLine, block: BlockLike): WordInk[] {
  const language = measureLanguageKey();
  const segments = line.segments;
  if (!segments || segments.length === 0) {
    if (!hasNonSpace(line.text)) return [];
    const ink = inkBoxOfIn(line.text, block.fontString, language);
    return [{ x0: line.bbox.x, x1: line.bbox.x + line.bbox.width, marked: hasArabicMarks(line.text), text: line.text, font: block.fontString, shift: 0, ascent: ink.ascent, descent: ink.descent }];
  }
  const { xs, widths } = segmentPositions(line, block);
  const len = segments.length;
  const order = line.order;
  if (order && order.length === len) {
    let x = xs[0] ?? line.bbox.x;
    for (let k = 0; k < len; k++) {
      const i = order[k]!;
      xs[i] = x;
      x += widths[i]!;
    }
  }
  const out: WordInk[] = [];
  for (let i = 0; i < len; i++) {
    const seg = segments[i]!;
    if (seg.kind !== 'text' || !hasNonSpace(seg.text)) continue;
    const x0 = xs[i]!;
    const font = segmentFont(seg, block);
    const shift = seg.baselineShift ?? 0;
    const ink = inkBoxOfIn(seg.text, font, language);
    out.push({ x0, x1: x0 + widths[i]!, marked: hasArabicMarks(seg.text), text: seg.text, font, shift, ascent: ink.ascent - shift, descent: ink.descent + shift });
  }
  return out;
}

/** Two lines' ink may touch by this much (px) before they are reported:
 *  antialiasing, not a collision. */
const TOUCH_PX = 0.5;

const columnWarnings = new WeakMap<VDTPage, Map<number, ContentWarning[]>>();

function keptAnswer(doc: VDTDocument, block: VDTBlock): Map<number, ContentWarning[]> | undefined {
  if (block.pageIndex < 0 || !standsAsMade(block)) return undefined;
  const page = doc.pages[block.pageIndex];
  return page && standsAsMade(page) ? columnWarnings.get(page) : undefined;
}

interface ColumnLine {
  line: VDTLine;
  block: VDTBlock;
  em: number;
  hasMarked: boolean;
  allMarked: boolean;
  maxAbove: number;
  maxBelow: number;
  visual?: VisualLine;
}

const COL_KEY_SHIFT = 65536;

function pairNeed(
  a: ColumnLine,
  b: ColumnLine,
  upper: VisualLine,
  lower: VisualLine,
  threshold: number,
  language: string,
): number {
  const ux0s = upper.x0s;
  const ux1s = upper.x1s;
  const uSegs = upper.segs;
  const uMaxX1 = upper.maxX1;
  const uLen = uSegs.length;
  const lx0s = lower.x0s;
  const lx1s = lower.x1s;
  const lSegs = lower.segs;
  const lMaxX1 = lower.maxX1;
  const lLen = lSegs.length;
  const aWords = inkWordsFor(a.block.fontString, language);
  const bWords = b.block.fontString === a.block.fontString ? aWords : inkWordsFor(b.block.fontString, language);
  let need = 0;
  if (!b.hasMarked) {
    const uMarked = upper.markedIdx!;
    let lStart = 0;
    for (let mi = 0; mi < uMarked.length; mi++) {
      const u = uMarked[mi]!;
      const ux0 = ux0s[u]!;
      const ux1 = ux1s[u]!;
      if (ux1 <= ux0) continue;
      if (lMaxX1 === undefined) {
        while (lStart < lLen && lx1s[lStart]! <= ux0) lStart++;
      } else {
        while (lStart < lLen && lMaxX1[lStart]! <= ux0) lStart++;
      }
      const uSeg = uSegs[u]!;
      const uShift = uSeg.baselineShift ?? 0;
      const uDesc = inkOfWord(upper, u, a.block, language, aWords).descent + uShift;
      for (let l = lStart; l < lLen; l++) {
        const lx0 = lx0s[l]!;
        if (lx0 >= ux1) break;
        const lx1 = lx1s[l]!;
        if (lx1 <= ux0 || lx1 <= lx0) continue;
        const lSeg = lSegs[l]!;
        const lShift = lSeg.baselineShift ?? 0;
        const boxes = inkOfWord(lower, l, b.block, language, bWords).ascent - lShift + uDesc;
        if (boxes <= threshold) continue;
        const prof = profileNeedCoords(lx0, lx1, lSeg.text, fontOfSeg(lSeg, b.block), lShift, ux0, ux1, uSeg.text, fontOfSeg(uSeg, a.block), uShift, language);
        const v = prof ?? boxes;
        if (v > need) need = v;
      }
    }
    return need;
  }
  if (!a.hasMarked) {
    const lMarked = lower.markedIdx!;
    let uStart = 0;
    for (let mi = 0; mi < lMarked.length; mi++) {
      const l = lMarked[mi]!;
      const lx0 = lx0s[l]!;
      const lx1 = lx1s[l]!;
      if (lx1 <= lx0) continue;
      if (uMaxX1 === undefined) {
        while (uStart < uLen && ux1s[uStart]! <= lx0) uStart++;
      } else {
        while (uStart < uLen && uMaxX1[uStart]! <= lx0) uStart++;
      }
      const lSeg = lSegs[l]!;
      const lShift = lSeg.baselineShift ?? 0;
      const lAsc = inkOfWord(lower, l, b.block, language, bWords).ascent - lShift;
      for (let u = uStart; u < uLen; u++) {
        const ux0 = ux0s[u]!;
        if (ux0 >= lx1) break;
        const ux1 = ux1s[u]!;
        if (ux1 <= lx0 || ux1 <= ux0) continue;
        const uSeg = uSegs[u]!;
        const uShift = uSeg.baselineShift ?? 0;
        const boxes = lAsc + inkOfWord(upper, u, a.block, language, aWords).descent + uShift;
        if (boxes <= threshold) continue;
        const prof = profileNeedCoords(lx0, lx1, lSeg.text, fontOfSeg(lSeg, b.block), lShift, ux0, ux1, uSeg.text, fontOfSeg(uSeg, a.block), uShift, language);
        const v = prof ?? boxes;
        if (v > need) need = v;
      }
    }
    return need;
  }
  const lIsMarked = lower.isMarked;
  const uIsMarked = upper.isMarked;
  let uStart = 0;
  for (let l = 0; l < lLen; l++) {
    const lx0 = lx0s[l]!;
    const lx1 = lx1s[l]!;
    if (lx1 <= lx0) continue;
    if (uMaxX1 === undefined) {
      while (uStart < uLen && ux1s[uStart]! <= lx0) uStart++;
    } else {
      while (uStart < uLen && uMaxX1[uStart]! <= lx0) uStart++;
    }
    const lMark = lIsMarked === undefined ? true : lIsMarked[l]!;
    const lSeg = lSegs[l]!;
    const lShift = lSeg.baselineShift ?? 0;
    let lAsc = -1;
    for (let u = uStart; u < uLen; u++) {
      const ux0 = ux0s[u]!;
      if (ux0 >= lx1) break;
      const ux1 = ux1s[u]!;
      if (ux1 <= lx0 || ux1 <= ux0) continue;
      if (!lMark && !(uIsMarked === undefined ? true : uIsMarked[u]!)) continue;
      if (lAsc < 0) lAsc = inkOfWord(lower, l, b.block, language, bWords).ascent - lShift;
      const uSeg = uSegs[u]!;
      const uShift = uSeg.baselineShift ?? 0;
      const boxes = lAsc + inkOfWord(upper, u, a.block, language, aWords).descent + uShift;
      if (boxes <= threshold) continue;
      const prof = profileNeedCoords(lx0, lx1, lSeg.text, fontOfSeg(lSeg, b.block), lShift, ux0, ux1, uSeg.text, fontOfSeg(uSeg, a.block), uShift, language);
      const v = prof ?? boxes;
      if (v > need) need = v;
    }
  }
  return need;
}

export function annotateArabicMarks(doc: VDTDocument): ContentWarning[] {
  let any = false;
  for (let bi = 0; bi < doc.blocks.length && !any; bi++) {
    const block = doc.blocks[bi]!;
    if (block.type === 'resource' || !block.lines) continue;
    for (let li = 0; li < block.lines.length; li++) {
      const t = block.lines[li]!.text;
      if (ARABIC_MARK_RANGE_RE.test(t) && hasArabicMarks(t)) {
        any = true;
        break;
      }
    }
  }
  if (!any) return [];
  currentInkCaches();
  const fast = annotateArabicMarksWasm(doc, columnWarnings);
  if (fast !== null) return fast;
  const language = measureLanguageKey();
  const columns = new Map<number, ColumnLine[] | { kept: ContentWarning[] }>();
  const marked = new Set<number>();
  const placed = new Map<VDTLine, { visual: VisualLine; hasMarked: boolean; allMarked: boolean; maxAbove: number; maxBelow: number }>();
  let pass1Font = '';
  let pass1Words: Map<string, Ink> | undefined;
  for (const block of doc.blocks) {
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines) continue;
    if (keptAnswer(doc, block)) continue;
    if (block.fontString !== pass1Font) {
      pass1Font = block.fontString;
      pass1Words = inkWordsFor(pass1Font, language);
    }
    for (const line of block.lines) {
      if (!hasArabicMarks(line.text)) continue;
      const visual = linePlacedVisual(line, block, true);
      const mIdx = visual.markedIdx;
      let above = 0;
      let below = 0;
      const hasMarked = mIdx !== undefined && mIdx.length > 0;
      const allMarked = hasMarked && mIdx.length === visual.segs.length;
      if (hasMarked) {
        const segs = visual.segs;
        for (let mi = 0; mi < mIdx.length; mi++) {
          const wi = mIdx[mi]!;
          const shift = segs[wi]!.baselineShift ?? 0;
          const ink = inkOfWord(visual, wi, block, language, pass1Words);
          const a = ink.ascent - shift;
          const d = ink.descent + shift;
          if (a > above) above = a;
          if (d > below) below = d;
        }
      }
      placed.set(line, { visual, hasMarked, allMarked, maxAbove: above, maxBelow: below });
      if ((above > 0 || below > 0) && !standsAsMade(line)) line.markInk = { above: round(above), below: round(below) };
      if (block.pageIndex >= 0) marked.add(block.pageIndex * COL_KEY_SHIFT + block.columnIndex);
    }
  }
  let lastFontStr = '';
  let lastEm = 0;
  for (const block of doc.blocks) {
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines || block.pageIndex < 0) continue;
    const key = block.pageIndex * COL_KEY_SHIFT + block.columnIndex;
    const answer = keptAnswer(doc, block);
    if (answer) {
      const kept = answer.get(block.columnIndex);
      if (kept && !columns.has(key)) columns.set(key, { kept });
      continue;
    }
    if (!marked.has(key)) continue;
    let column = columns.get(key);
    if (!column) columns.set(key, (column = []));
    if (!Array.isArray(column)) continue;
    if (block.fontString !== lastFontStr) {
      lastFontStr = block.fontString;
      lastEm = fontEm(lastFontStr);
    }
    const em = lastEm;
    for (const line of block.lines) {
      const p = placed.get(line);
      if (p) {
        column.push({ line, block, em, hasMarked: p.hasMarked, allMarked: p.allMarked, maxAbove: p.maxAbove, maxBelow: p.maxBelow, visual: p.visual });
      } else {
        column.push({ line, block, em, hasMarked: false, allMarked: false, maxAbove: 0, maxBelow: 0 });
      }
    }
  }

  const warnings: ContentWarning[] = [];
  const reported = new Set<VDTBlock>();
  for (const [key, column] of columns) {
    if (!Array.isArray(column)) {
      warnings.push(...column.kept);
      continue;
    }
    const from = warnings.length;
    const columnIndex = key % COL_KEY_SHIFT;
    const pageIndex = (key - columnIndex) / COL_KEY_SHIFT;
    const page = doc.pages[pageIndex];
    let sortedCol = true;
    for (let i = 1; i < column.length; i++) {
      if (column[i]!.line.baseline < column[i - 1]!.line.baseline) { sortedCol = false; break; }
    }
    if (!sortedCol) column.sort((a, b) => a.line.baseline - b.line.baseline);
    for (let i = 1; i < column.length; i++) {
      const a = column[i - 1]!;
      const b = column[i]!;
      if (reported.has(b.block)) continue;
      if (!a.hasMarked && !b.hasMarked) continue;
      const pitch = b.line.baseline - a.line.baseline;
      if (pitch <= 0) continue;
      const threshold = pitch + TOUCH_PX;
      if (a.allMarked && b.allMarked && b.maxAbove + a.maxBelow <= threshold) continue;
      const upper = a.visual ?? (a.visual = linePlacedVisual(a.line, a.block, a.hasMarked));
      const lower = b.visual ?? (b.visual = linePlacedVisual(b.line, b.block, b.hasMarked));
      const need = pairNeed(a, b, upper, lower, threshold, language);
      if (need <= threshold) continue;
      reported.add(b.block);
      const block = b.block;
      const sourceStart = block.sourceStart ?? block.lines[0]?.sourceStart;
      warnings.push({
        kind: 'arabicMarksExceedLeading',
        text: b.line.text,
        lineHeightEm: round(pitch / b.em),
        neededEm: round(need / b.em),
        ...(sourceStart !== undefined ? { sourceStart } : {}),
        ...(block.sourceEnd !== undefined ? { sourceEnd: block.sourceEnd } : {}),
        pageIndex: block.pageIndex,
      });
    }
    if (page) {
      const given = warnings.slice(from);
      let answer = columnWarnings.get(page);
      if (!answer) columnWarnings.set(page, (answer = new Map()));
      answer.set(columnIndex, given);
      ridesWith(page, given);
    }
  }
  return warnings;
}

/** How far the vowel marks of a column's lines reach above `y0` (its top)
 *  and below `y1` (its foot), px (`VDTLine.markInk`; 0 when they stay
 *  inside). */
export function markInkOverhang(blocks: readonly VDTBlock[], y0: number, y1: number): [number, number] {
  let above = 0;
  let below = 0;
  for (const block of blocks) {
    if (block.hidden || !block.lines) continue;
    for (const line of block.lines) {
      const ink = line.markInk;
      if (!ink) continue;
      above = Math.max(above, y0 - (line.baseline - ink.above));
      below = Math.max(below, line.baseline + ink.below - y1);
    }
  }
  return [above, below];
}
