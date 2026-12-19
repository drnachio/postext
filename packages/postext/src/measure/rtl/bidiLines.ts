/**
 * Right-to-left lines (UAX #9 on the measurer's output, #369).
 *
 * The line breakers work on the logical text and know nothing of
 * direction: a line is a run of the paragraph, and its `segments` stay in
 * logical order (copied text, links, source maps, the hyphen at the end of
 * a line and every other engine rule read them as written). Once a
 * paragraph is broken, {@link applyLineDirections} resolves its embedding
 * levels once (`resolveParagraph`, with the inline `:rtl[…]` / `:ltr[…]`
 * isolates) and, line by line, applies rule L1 to the line's characters,
 * cuts each text segment where its level changes, marks the right-to-left
 * ones (`VDTLineSegment.rtl`, and `level` past 1) and works out the order
 * the renderers advance through the segments in (`VDTLine.order`, rule L2
 * on the segments' levels): the visual order, left to right, whatever the
 * frame; the build turns it around on a mirrored page (#370).
 *
 * A cut at a level change never falls inside a word of a joining script:
 * Arabic letters next to each other have one level, and a cut between a
 * letter and a digit or a Latin letter leaves both sides measured as they
 * are painted. The pieces of a segment share its width in proportion to
 * their own widths, so a line keeps the width it was broken with and no
 * break changes.
 *
 * Only a paragraph that needs it pays for it: one set right to left, or
 * one holding a right-to-left letter or control (`needsBidi`). Every other
 * line is left exactly as it was, with none of these fields.
 */

import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { lineLevels, visualOrder, type BidiParagraph } from '../../writing/bidi.js';
import { insideJoiningWord } from './joining.js';
import { lineInsetsAt, lineMeasure, type LineInsetStep, type LineWidthStep } from '../types.js';

let measureDirection: 'ltr' | 'rtl' = 'ltr';

/** Set the base direction a paragraph is measured with when nothing sets
 *  its own (`MeasureBlockOptions.direction`): the document's
 *  (`resolvedDirection`). The build does, and puts back what it found when
 *  it is done; left to right outside a build. */
export function setMeasureDirection(direction: 'ltr' | 'rtl'): void {
  measureDirection = direction === 'rtl' ? 'rtl' : 'ltr';
}

/** See {@link setMeasureDirection}. */
export function getMeasureDirection(): 'ltr' | 'rtl' {
  return measureDirection;
}

let measureArabicNumbers = false;

/** Whether paragraphs are measured as those of a right-to-left document
 *  written in the Arabic script (`arabicNumbersOf`), where European digits
 *  that open a right-to-left run read as Arabic numbers
 *  (`BidiOptions.arabicNumbers`, #665). The build sets it with the
 *  direction and puts back what it found; off outside a build. */
export function setMeasureArabicNumbers(on: boolean): void {
  measureArabicNumbers = on === true;
}

/** See {@link setMeasureArabicNumbers}. */
export function getMeasureArabicNumbers(): boolean {
  return measureArabicNumbers;
}

/** Source characters a line may leave out of its segments: the space a
 *  break consumed, a soft hyphen or a zero-width space, the middle dot of a
 *  Catalan `l·l` broken as `l-` | `l` (matches `/[\s\u00AD\u200B\u00B7]/`). */
function isUnprintedCode(c: number): boolean {
  if (c === 0x20) return true;
  if (c > 0x20 && c < 0x00A0) return false;
  if (c >= 0x0600 && c < 0x1680) return false;
  return c === 0x00A0 || c === 0x00AD || c === 0x00B7 || (c >= 0x09 && c <= 0x0D)
    || c === 0x1680 || (c >= 0x2000 && c <= 0x200B) || c === 0x2028 || c === 0x2029
    || c === 0x202F || c === 0x205F || c === 0x3000 || c === 0xFEFF;
}

/** Reusable scratch buffers for {@link alignLine} and {@link applyLineDirections}
 *  (never retained across calls, #2176). */
let alignBuf = new Int32Array(256);
let alignStarts = new Int32Array(64);
let ownBuf = new Int32Array(64);

/** Align every segment of a line against `text` starting at `from`, writing
 *  the paragraph-text indices (-1 for inserted chars) into {@link alignBuf}
 *  starting at {@link alignStarts}`[s]` for segment `s`. */
function alignLine(segments: readonly VDTLineSegment[], text: string, from: number): { next: number; start: number; end: number } {
  const segCount = segments.length;
  let total = 0;
  for (let s = 0; s < segCount; s++) total += segments[s]!.text.length;
  if (alignBuf.length < total) alignBuf = new Int32Array(Math.max(total, alignBuf.length * 2));
  if (alignStarts.length < segCount) alignStarts = new Int32Array(Math.max(segCount, alignStarts.length * 2));
  alignBuf.fill(-1, 0, total);
  const textLen = text.length;
  let p = from;
  let pos = 0;
  let start = Infinity;
  let end = -1;
  for (let s = 0; s < segCount; s++) {
    const seg = segments[s]!;
    const segText = seg.text;
    const segLen = segText.length;
    alignStarts[s] = pos;
    if (seg.inserted || seg.leader) {
      pos += segLen;
      continue;
    }
    for (let k = 0; k < segLen; k++) {
      const cc = segText.charCodeAt(k);
      let q = p;
      while (q < textLen) {
        const tc = text.charCodeAt(q);
        if (tc === cc) break;
        if (isUnprintedCode(tc)) {
          q++;
          continue;
        }
        break;
      }
      // A character small capitals print as their capital is the same one.
      if (q < textLen && (text.charCodeAt(q) === cc || segText[k] === text[q]!.toUpperCase())) {
        alignBuf[pos + k] = q;
        if (q < start) start = q;
        if (q > end) end = q;
        p = q + 1;
      }
    }
    pos += segLen;
  }
  return { next: p, start, end };
}

/** Whether a segment is set as a whole (a formula, a swatch, a chip, a
 *  reference's label, a note marker): it is never cut, and paints in the
 *  direction of its lowest level (a label `شكل ١-٢` right to left, which
 *  the renderer's shaper orders inside). */
function isAtomic(seg: VDTLineSegment): boolean {
  return (seg.kind !== 'text' && seg.kind !== 'space') || seg.refResourceId !== undefined || seg.footnoteId !== undefined
    || seg.chip !== undefined || seg.stacked === true || seg.labelTab === true || seg.leader !== undefined || seg.mathRender !== undefined;
}

/** The runs of a word set in several styles (`runs`) that fall in
 *  `[from, to)` of its text. */
export function sliceRuns(runs: NonNullable<VDTLineSegment['runs']>, from: number, to: number): VDTLineSegment['runs'] {
  const out: NonNullable<VDTLineSegment['runs']> = [];
  let at = 0;
  for (const run of runs) {
    const a = Math.max(from, at);
    const b = Math.min(to, at + run.text.length);
    if (a < b) out.push({ ...run, text: run.text.slice(a - at, b - at) });
    at += run.text.length;
  }
  return out.length > 1 ? out : undefined;
}

/**
 * Resolve the directions of a paragraph's lines (see the module comment):
 * `par` is the paragraph's levels (`resolveParagraph` on the text the lines
 * were cut from, the spans' texts joined, with its base direction and its
 * inline `:rtl[…]` / `:ltr[…]` isolates); `widthOf` measures a piece of a
 * segment in that segment's font, to share its width. The lines are
 * changed in place.
 */
export function applyLineDirections(
  lines: VDTLine[],
  par: BidiParagraph,
  widthOf: (seg: VDTLineSegment, piece: string) => number,
): void {
  const text = par.text;
  const parLevels = par.levels;
  const parLen = parLevels.length;
  if (parLen === 0) return;
  const baseLv = par.paragraphLevel;
  // When every character in the paragraph sits at `par.paragraphLevel`, UAX #9
  // rule L1 can only reset trailing whitespace/separators to `par.paragraphLevel`
  // (leaving all levels unchanged), and rule L2 is either identity (`baseLv === 0`)
  // or exact reversal (`baseLv === 1`) — zero per-line L1/L2 work (#2342).
  let uniform = baseLv === 0 || baseLv === 1;
  for (let i = 0; uniform && i < parLen; i++) {
    if (parLevels[i] !== baseLv) uniform = false;
  }
  if (uniform) {
    if (baseLv === 0) return;
    for (let li = 0; li < lines.length; li++) {
      const line = lines[li]!;
      const segments = line.segments;
      if (!segments || segments.length === 0) continue;
      let hasSource = false;
      for (let s = 0; s < segments.length; s++) {
        const seg = segments[s]!;
        if (!seg.inserted && !seg.leader && seg.text.length > 0) { hasSource = true; break; }
      }
      if (!hasSource) continue;
      const n = segments.length;
      for (let s = 0; s < n; s++) segments[s]!.rtl = true;
      if (n > 1) {
        const order = new Array<number>(n);
        for (let i = 0; i < n; i++) order[i] = n - 1 - i;
        line.order = order;
      }
    }
    return;
  }
  let from = 0;
  for (let li = 0; li < lines.length; li++) {
    const line = lines[li]!;
    const segments = line.segments;
    if (!segments || segments.length === 0) continue;
    const { next, start, end } = alignLine(segments, text, from);
    from = next;
    if (end < 0) continue;
    // Per-line uniform fast path for pure-Arabic / pure-LTR lines inside a
    // mixed paragraph.
    let lineUniform = baseLv === 0 || baseLv === 1;
    for (let i = start; lineUniform && i <= end; i++) {
      if (parLevels[i] !== baseLv) lineUniform = false;
    }
    if (lineUniform) {
      if (baseLv === 0) continue;
      const n = segments.length;
      for (let s = 0; s < n; s++) segments[s]!.rtl = true;
      if (n > 1) {
        const order = new Array<number>(n);
        for (let i = 0; i < n; i++) order[i] = n - 1 - i;
        line.order = order;
      }
      continue;
    }
    const lv = lineLevels(par, start, end + 1);
    let out: VDTLineSegment[] | undefined;
    const levels: number[] = [];
    let previous = baseLv;
    let hasRtlOrNested = false;
    for (let s = 0; s < segments.length; s++) {
      const seg = segments[s]!;
      const segLen = seg.text.length;
      const base = alignStarts[s]!;
      if (ownBuf.length < segLen) ownBuf = new Int32Array(Math.max(segLen, ownBuf.length * 2));
      // Each character's level; one the line added takes its neighbour's.
      for (let k = 0; k < segLen; k++) {
        const q = alignBuf[base + k]!;
        ownBuf[k] = q >= 0 ? lv[q - start]! : -1;
      }
      for (let k = 1; k < segLen; k++) if (ownBuf[k]! < 0) ownBuf[k] = ownBuf[k - 1]!;
      for (let k = segLen - 2; k >= 0; k--) if (ownBuf[k]! < 0) ownBuf[k] = ownBuf[k + 1]!;
      if (segLen > 0 && ownBuf[0]! < 0) ownBuf.fill(previous, 0, segLen);
      previous = segLen > 0 ? ownBuf[segLen - 1]! : previous;
      // Where the segment changes level: never inside a joining word.
      let cuts: number[] | undefined;
      if (seg.kind === 'text' && !isAtomic(seg)) {
        for (let k = 1; k < segLen; k++) {
          if (ownBuf[k] === ownBuf[k - 1] || insideJoiningWord(seg.text, k)) continue;
          const c = seg.text.charCodeAt(k);
          if (c >= 0xDC00 && c <= 0xDFFF) continue;
          (cuts ??= []).push(k);
        }
      }
      if (cuts === undefined) {
        if (out !== undefined) out.push(seg);
        let segLevel = previous;
        if (segLen > 0) {
          segLevel = ownBuf[0]!;
          for (let k = 1; k < segLen; k++) if (ownBuf[k]! < segLevel) segLevel = ownBuf[k]!;
        }
        levels.push(segLevel);
        if ((segLevel & 1) === 1 || (baseLv === 1 && segLevel > 1)) hasRtlOrNested = true;
        continue;
      }
      if (out === undefined) out = segments.slice(0, s);
      const bounds = [0, ...cuts, segLen];
      const pieces: { text: string; from: number; to: number; level: number; width: number }[] = [];
      let total = 0;
      for (let b = 0; b + 1 < bounds.length; b++) {
        const a = bounds[b]!;
        const z = bounds[b + 1]!;
        const piece = seg.text.slice(a, z);
        let minLv = ownBuf[a]!;
        for (let k = a + 1; k < z; k++) if (ownBuf[k]! < minLv) minLv = ownBuf[k]!;
        const pw = widthOf(seg, piece);
        total += pw;
        pieces.push({ text: piece, from: a, to: z, level: minLv, width: pw });
      }
      // The pieces share the segment's width in proportion to their own,
      // so the line keeps the width it was broken with.
      for (let pi = 0; pi < pieces.length; pi++) {
        const p = pieces[pi]!;
        const width = total > 0 ? seg.width * (p.width / total) : seg.width * ((p.to - p.from) / segLen);
        const piece: VDTLineSegment = { ...seg, text: p.text, width };
        if (seg.runs) {
          const runs = sliceRuns(seg.runs, p.from, p.to);
          if (runs) piece.runs = runs;
          else delete piece.runs;
        }
        out.push(piece);
        levels.push(p.level);
        if ((p.level & 1) === 1 || (baseLv === 1 && p.level > 1)) hasRtlOrNested = true;
      }
    }
    // A line with nothing right to left on it paints as it always did,
    // except that an all-LTR line of a right-to-left paragraph still
    // carries `level` so reflowable export keeps trailing digits and
    // punctuation inside the isolate (#2170).
    if (!hasRtlOrNested) continue;
    const finalSegs = out ?? segments;
    for (let i = 0; i < finalSegs.length; i++) {
      const seg = finalSegs[i]!;
      const level = levels[i]!;
      if (level & 1) seg.rtl = true;
      if (level > 1) seg.level = level;
    }
    if (out !== undefined) line.segments = out;
    const order = visualOrder(levels);
    let reordered = false;
    for (let i = 0; i < order.length; i++) if (order[i] !== i) { reordered = true; break; }
    if (reordered) line.order = order;
  }
}

/**
 * The lines of a paragraph whose direction opposes its frame's: an Arabic
 * quotation in an English book, or an English one in an Arabic book (whose
 * pages are mirrored, #370, so that the flow's right is the sheet's left).
 * Its start side is the frame's right. The breaker set each line's indent
 * on the left (`bbox.x`); the line now fills the span from the block's left
 * edge to its right edge less that indent (`VDTLine.measure`), so a
 * first-line or hanging indent falls on the right, and its line box starts
 * at the span's left edge. Renderers align the line in that span from its
 * start side: a ragged line, or the last line of a justified paragraph,
 * ends flush right (see `VDTLine.measure`). `maxWidthPx` and `restWidths`
 * are the measures the lines were broken at, from the block's left edge;
 * `insets`, the lines set short beside a wrapped picture (#627).
 */
export function mirrorLineSpans(lines: VDTLine[], maxWidthPx: number, restWidths?: readonly LineWidthStep[], insets?: readonly LineInsetStep[]): void {
  lines.forEach((line, i) => {
    // A line beside a wrapped picture (#627) keeps its insets where they
    // are, on the flow's sides: only its indent changes side.
    const inset = lineInsetsAt(insets, i);
    const indent = Math.max(0, line.bbox.x - inset.start);
    const width = Math.max(0, lineMeasure(maxWidthPx, restWidths, i) - inset.start - inset.end - indent);
    line.measure = { x: inset.start, width };
    line.bbox.x = inset.start;
  });
}

/** Move a line along x by `dx`, its {@link VDTLine.measure} with it. The
 *  measure is replaced, never changed in place: a cached measurement may
 *  share it. */
export function shiftLineX(line: VDTLine, dx: number): void {
  line.bbox.x += dx;
  if (line.measure) line.measure = { ...line.measure, x: line.measure.x + dx };
}

/** A stretch of a paragraph's text in a language the author named on an
 *  inline isolate (`:ltr[…]{lang=en}`): `[start, end)` in the joined text. */
export interface LanguageRange {
  start: number;
  end: number;
  lang: string;
}

/**
 * The stretches of a paragraph's spans in a language their isolate names
 * (`InlineSpan.direction.lang`, the innermost isolate that names one), as
 * ranges of the joined text; empty when none does.
 */
export function spanLanguages(spans: readonly { text: string; direction?: { lang?: string; outer?: unknown } }[]): LanguageRange[] {
  const out: LanguageRange[] = [];
  let at = 0;
  for (const span of spans) {
    let lang: string | undefined;
    for (let d = span.direction as { lang?: string; outer?: unknown } | undefined; d && lang === undefined; d = d.outer as typeof d) lang = d.lang;
    const end = at + span.text.length;
    if (lang !== undefined && end > at) {
      const last = out[out.length - 1];
      if (last && last.end === at && last.lang === lang) last.end = end;
      else out.push({ start: at, end, lang });
    }
    at = end;
  }
  return out;
}

/**
 * Stamps `VDTLineSegment.lang` on the segments of a paragraph's lines whose
 * text lies in one of `ranges` (#379, see {@link spanLanguages}): a segment
 * takes the language of its first character read from the paragraph text
 * (`text`). Segments of a cut line are replaced, never changed in place.
 */
export function applySegmentLanguages(lines: VDTLine[], text: string, ranges: readonly LanguageRange[]): void {
  if (ranges.length === 0) return;
  let from = 0;
  for (let li = 0; li < lines.length; li++) {
    const line = lines[li]!;
    const segments = line.segments;
    if (!segments || segments.length === 0) continue;
    const { next } = alignLine(segments, text, from);
    from = next;
    let changed = false;
    const out = new Array<VDTLineSegment>(segments.length);
    for (let s = 0; s < segments.length; s++) {
      const seg = segments[s]!;
      if (seg.kind === 'space') {
        out[s] = seg;
        continue;
      }
      const base = alignStarts[s]!;
      const segLen = seg.text.length;
      let first = -1;
      for (let k = 0; k < segLen; k++) {
        const q = alignBuf[base + k]!;
        if (q >= 0) {
          first = q;
          break;
        }
      }
      if (first < 0) {
        out[s] = seg;
        continue;
      }
      let matchedLang: string | undefined;
      for (let r = 0; r < ranges.length; r++) {
        const rng = ranges[r]!;
        if (first >= rng.start && first < rng.end) {
          matchedLang = rng.lang;
          break;
        }
      }
      if (matchedLang === undefined || seg.lang === matchedLang) {
        out[s] = seg;
        continue;
      }
      changed = true;
      out[s] = { ...seg, lang: matchedLang };
    }
    if (changed) line.segments = out;
  }
}
