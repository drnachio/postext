// Where things sit on a page: a resource's location, the segments of a
// line placed in paint order, mirrored pages and a page's resource blocks
// (#1276: split out of geometry.ts).
import { type VDTDocument, lineTextAlign, pageIsMirrored } from '../vdt.js';
import { type VDTLine, type VDTSegment, type VDTBlock, segmentPlainLength, addsHyphen, opensWithRepeatedHyphen, plainSpans } from './segmentText.js';
import { chipStopFor, codeStops, type ChipStops } from './chipText.js';
import { lineTrailingTracking } from '../paint/lineInk.js';
import { alongPlaced, segmentLetters, type SegmentLetters } from './segmentLetters.js';
import { placeStacks, scriptBox, type CaretBox } from './scriptCaret.js';

/** Page-space position of a resource embed (inline block or float band). */
export interface ResourceLocation {
  pageIndex: number;
  x: number;
  y: number;
}

/**
 * Find where a resource ended up in the laid-out document. Inline embeds live
 * in `doc.blocks`; floated resources only exist in their page's float band.
 */
export function findResourceLocation(
  doc: VDTDocument,
  resourceId: string,
): ResourceLocation | null {
  for (const b of doc.blocks) {
    if (b.resourceBlock?.resource.id === resourceId) {
      return { pageIndex: b.pageIndex, x: b.bbox.x, y: b.bbox.y };
    }
  }
  for (const page of doc.pages) {
    for (const fb of page.floats ?? []) {
      if (fb.resourceBlock?.resource.id === resourceId) {
        return { pageIndex: page.index, x: fb.bbox.x, y: fb.bbox.y };
      }
    }
  }
  return null;
}

/** Walk already-positioned resource lines (caption / table cells): segments
 *  paint one after another from the line origin at natural widths, in
 *  `line.order` when the line holds right-to-left runs. */
export function segmentInResourceLines(
  lines: VDTLine[],
  xPage: number,
  yPage: number,
): VDTSegment | null {
  for (const line of lines) {
    if (yPage < line.bbox.y || yPage > line.bbox.y + line.bbox.height) continue;
    const segs = line.segments;
    if (!segs) continue;
    let x = line.bbox.x;
    for (const i of paintOrder(line, segs.length)) {
      const seg = segs[i]!;
      if (xPage >= x && xPage <= x + seg.width) {
        return seg;
      }
      x += seg.width;
    }
  }
  return null;
}

/** The segment of a body-text line under `xPage` (flow frame), placed
 *  where the renderers paint it (see {@link placeLineSegments}). */
export function segmentInBlockLine(
  block: VDTBlock,
  line: VDTLine,
  xPage: number,
): VDTSegment | null {
  for (const p of placeLineSegments(block, line, false, false) ?? []) {
    if (xPage >= p.x && xPage <= p.x + p.width) return p.seg;
  }
  return null;
}

/** The indices of `n` segments in the order the renderers advance through
 *  them: `line.order` when it lists them all, else logical order. */
function paintOrder(line: Pick<VDTLine, 'order'>, n: number): readonly number[] {
  if (line.order && line.order.length === n) return line.order;
  return Array.from({ length: n }, (_, i) => i);
}

/**
 * A segment of a line where the renderers paint it, in the page's flow
 * frame: `x` and the advance it gets (`width`, a justified space's share of
 * the slack included), and the plain characters it stands for
 * (`plainStart` is relative to the line). `reversed` says its characters
 * run from its right edge to its left in the flow frame: a right-to-left
 * run on a left-to-right page, or a left-to-right run on a mirrored page,
 * whose flow is the sheet turned about its vertical axis.
 */
export interface PlacedSegment {
  seg: VDTSegment;
  x: number;
  width: number;
  plainStart: number;
  plainLen: number;
  reversed: boolean;
  /** Set on a segment whose letters are measured (#1828): the face it is
   *  painted in and the language it is measured in. {@link xInPlaced} then
   *  stands a plain offset at the edge of its letter. */
  letters?: SegmentLetters;
  /** Shaped inline code stops, with offsets in the segment's plain text. */
  code?: ChipStops;
  /** Set on a segment whose plain characters hold some the line does not
   *  print (`VDTLine.unprinted`, #1815): for each plain offset into it, up
   *  to `plainLen`, how many of the characters before it the segment
   *  prints. Such a character takes no width: the offsets before it and
   *  after it name one place. */
  printed?: readonly number[];
  /** Set on a superscript and on a subscript (#1816): the box a caret in
   *  it takes across the line, in the block's frame. The two of a stack
   *  share their `x`, each as wide as its own letters. */
  box?: CaretBox;
}

/**
 * Where each segment of a body-text line is painted, in logical order,
 * following the canvas line painter: from the line's start (its `measure`
 * span on a block set against its frame), justified lines filling their
 * span, centred and right-aligned lines shifted by their slack (as
 * {@link lineTextAlign} reads the block's alignment), and the segments
 * advancing in `line.order` when the line has one — a line holding
 * right-to-left runs, or any line of a mirrored page. A caret or a click
 * inside a bidi line then lands on the character painted there, not on the
 * one at the same distance from the line's logical start. With `fold`, the
 * runs of one `:ref` painted in pieces are one segment (see
 * {@link foldRefRuns}) spanning all of them. `mirrored`: the line is on a
 * right-to-left page (`pageIsMirrored`). `lang`: the language the
 * document's text is measured in (`documentShapingLanguage`; absent, the
 * host's), in which the letters of a word are measured when a place inside
 * it is asked. Null for a line without segments. The answer is kept for
 * the line and given again to every call that asks the same of it: it is
 * read, never changed.
 */
export function placeLineSegments(block: VDTBlock, line: VDTLine, mirrored: boolean, fold = true, lang?: string): PlacedSegment[] | null {
  const segs = line.segments;
  if (!segs || segs.length === 0) return null;
  // Every caret, click and range of a line asks for the same placement:
  // it is kept while the line stands where it was placed.
  let natural = 0;
  for (const seg of segs) natural += seg.width;
  const span = line.measure;
  const trailing = alignedTrailingTracking(block, line);
  const kept = PLACED.get(line);
  for (const k of kept ?? []) {
    if (k.block === block && k.segs === segs && k.natural === natural && k.trailing === trailing && k.mirrored === mirrored && k.fold === fold && k.lang === lang && k.lineX === line.bbox.x && k.blockX === block.bbox.x
      && k.blockWidth === block.bbox.width && k.spanX === span?.x && k.spanWidth === span?.width && k.align === block.textAlign && k.order === line.order && k.last === line.isLastLine) return k.placed;
  }
  const placed = placeLine(block, line, segs, trailing, mirrored, fold, lang);
  const keep: Kept = { block, segs, natural, trailing, mirrored, fold, lang, lineX: line.bbox.x, blockX: block.bbox.x, blockWidth: block.bbox.width, spanX: span?.x, spanWidth: span?.width, align: block.textAlign, order: line.order, last: line.isLastLine, placed };
  if (!kept) PLACED.set(line, [keep]);
  else if (kept.length < 4) kept.push(keep);
  else kept[0] = keep;
  return placed;
}

/** Match the display list's ink origin, including segment overrides and
 *  negative runt tightening. Keep the final advance available for editing. */
export function alignedTrailingTracking(block: VDTBlock, line: VDTLine): number {
  const align = lineTextAlign(line, block.textAlign);
  return align === 'center' || align === 'right'
    ? lineTrailingTracking(line, (block.letterSpacing ?? 0) + (line.letterSpacing ?? 0)) : 0;
}

/** A placement of a line with what it was made from. */
interface Kept {
  block: VDTBlock;
  segs: VDTLine['segments'];
  natural: number;
  trailing: number;
  mirrored: boolean;
  fold: boolean;
  lang: string | undefined;
  lineX: number;
  blockX: number;
  blockWidth: number;
  spanX: number | undefined;
  spanWidth: number | undefined;
  align: VDTBlock['textAlign'];
  order: VDTLine['order'];
  last: VDTLine['isLastLine'];
  placed: PlacedSegment[];
}
const PLACED = new WeakMap<VDTLine, Kept[]>();

function placeLine(block: VDTBlock, line: VDTLine, segs: NonNullable<VDTLine['segments']>, trailing: number, mirrored: boolean, fold: boolean, lang: string | undefined): PlacedSegment[] {
  const span = line.measure;
  const lineX = span ? span.x : line.bbox.x;
  const effectiveWidth = span ? span.width : block.bbox.x + block.bbox.width - lineX;
  let naturalWidth = 0;
  let wordWidth = 0;
  let spaceCount = 0;
  for (const seg of segs) {
    naturalWidth += seg.width;
    if (seg.kind === 'space') spaceCount++;
    else wordWidth += seg.width;
  }
  // A line set ragged inside a justified paragraph (a loose CJK line, a
  // line a URL left unfillable) is painted at its natural width; an
  // overfull last line has its spaces compressed to the measure. A line
  // holding a tab stop is set as measured (#622).
  const justify = block.textAlign === 'justify' && spaceCount > 0 && !line.tabbed
    && ((line.isLastLine === false && !line.ragged) || naturalWidth > effectiveWidth);
  const spaceWidth = justify ? (effectiveWidth - wordWidth) / spaceCount : undefined;
  const align = lineTextAlign(line, block.textAlign);
  const slack = Math.max(0, effectiveWidth - (naturalWidth - trailing));
  const start = lineX + (justify ? 0 : align === 'center' ? slack / 2 : align === 'right' ? slack : 0);

  const xs = new Array<number>(segs.length).fill(start);
  const widths = segs.map((seg) => (seg.kind === 'space' && spaceWidth !== undefined ? spaceWidth : seg.width));
  let x = start;
  for (const i of paintOrder(line, segs.length)) {
    xs[i] = x;
    x += widths[i]!;
  }

  const out: PlacedSegment[] = [];
  const lastIdx = segs.length - 1;
  // A line that holds characters it does not print (a soft hyphen) says
  // where each segment stands among them.
  const spans = line.unprinted ? plainSpans(line) : undefined;
  let cum = 0;
  let scripts = false;
  for (let i = 0; i < segs.length; i++) {
    const seg = segs[i]!;
    const repeated = opensWithRepeatedHyphen(line, i);
    const span = spans?.[i];
    const count = span ? span.count : segmentPlainLength(seg, i === lastIdx && addsHyphen(line), repeated);
    const plainLen = span ? span.len : count;
    const printed = span?.printed;
    if (span) cum = span.start;
    const last = out[out.length - 1];
    if (fold && seg.refContinues && last && last.seg.refResourceId === seg.refResourceId && last.seg.footnoteId === seg.footnoteId) {
      // One reference, or one note's call, painted in pieces: one box
      // over all of them.
      const left = Math.min(last.x, xs[i]!);
      const right = Math.max(last.x + last.width, xs[i]! + widths[i]!);
      out[out.length - 1] = { ...last, seg: { ...last.seg, text: last.seg.text + seg.text, width: last.seg.width + seg.width }, x: left, width: right - left };
    } else {
      const placed: PlacedSegment = { seg, x: xs[i]!, width: widths[i]!, plainStart: cum, plainLen, reversed: (seg.rtl === true) !== mirrored };
      const letters = segmentLetters(block, seg, count, repeated, lang);
      if (letters) placed.letters = letters;
      if (seg.kind === 'chip' && seg.chip) {
        const code = codeStops(seg.chip, plainLen, mirrored, lang);
        if (code) {
          placed.code = code;
          placed.reversed = code.xs.at(-1)! < code.xs[0]!;
        }
      }
      if (printed) placed.printed = printed;
      const box = seg.script ? scriptBox(block, line, seg) : undefined;
      if (box) placed.box = box;
      scripts ||= box !== undefined;
      out.push(placed);
    }
    cum += plainLen;
  }
  if (scripts) placeStacks(out, lang);
  return out;
}

/** The x (flow frame) of plain offset `within` of a placed segment: at
 *  the edge of its letter where the segment's letters are measured. */
export function xInPlaced(p: PlacedSegment, within: number): number {
  if (p.code) return p.x + p.code.xs[chipStopFor(p.code, within)]!;
  const dx = alongPlaced(p, within);
  return p.reversed ? p.x + p.width - dx : p.x + dx;
}

/** Whether page `pageIndex` of `doc` is set right to left in a mirrored
 *  flow frame. */
export function isMirroredPage(doc: VDTDocument, pageIndex: number): boolean {
  const page = doc.pages[pageIndex];
  return page ? pageIsMirrored(page) : false;
}

/**
 * Every visible resource embed painted on a page: inline `::resource` blocks
 * from `doc.blocks` plus the page's float band(s). Float bands may carry
 * non-resource blocks (fixed callouts); only `resourceBlock` carriers count.
 */
export function resourceBlocksOnPage(doc: VDTDocument, pageIndex: number): VDTBlock[] {
  const out: VDTBlock[] = [];
  for (const b of doc.blocks) {
    if (b.pageIndex === pageIndex && b.resourceBlock && !b.hidden) out.push(b);
  }
  for (const fb of doc.pages[pageIndex]?.floats ?? []) {
    if (fb.resourceBlock && !fb.hidden) out.push(fb);
  }
  return out;
}
