/**
 * Line order on right-to-left pages (`VDTMirroredFlowFrame`).
 *
 * The measurer gives every line the order of its segments as they stand
 * on the sheet from left to right (`VDTLine.order`, absent when that is
 * the logical order). A right-to-left page lays its flow out mirrored and
 * renderers advance along the flow's x axis, which runs from the sheet's
 * right edge to its left: there the segments advance in the reverse of
 * their visual order. This pass turns the order of every line set in the
 * flow of a mirrored page once the pages exist, so the measurer stays
 * blind to the frame (its lines, cached and shared, are the same in any
 * frame).
 *
 * A line of Arabic words, whose visual order is the reverse of the
 * logical one, ends with no `order` at all; a line of Latin words on such
 * a page gets the reversed order, so its first word is painted at the
 * flow's left, the sheet's right… of the words that follow it on the
 * sheet, which reads "first second third" from left to right again.
 *
 * Measured lines are shared (the measurement cache, resource blocks laid
 * out once and placed on several passes), so the pass never changes a
 * line in place: it gives the block, resource block or table cell that
 * holds one a new line object and a new array, and remembers the lines it
 * made so that a block met twice is not turned back.
 */

import {
  pageIsMirrored,
  type ResolvedResourceBlock,
  type VDTBlock,
  type VDTDocument,
  type VDTLine,
  type VDTLineSegment,
  type VDTPage,
} from '../../vdt.js';
import { mirrorLabelLayout } from '../../composed/labels.js';
import { standsAsMade } from '../build/passMade.js';
import { orientMirroredLinesBatchWasm } from '../build/wasmLayout.js';

/** Lines this pass made (already in flow order). */
const oriented = new WeakSet<VDTLine>();
/** Fresh blocks oriented in place by `orientLinesToFrames`. */
const orientedBlocks = new WeakSet<VDTBlock>();

/** The flow order of a line of `n` segments on a mirrored page, given its
 *  visual order (`undefined` = 0 … n − 1): its reverse, or `undefined`
 *  when that is the logical order. */
export function mirroredLineOrder(order: readonly number[] | undefined, n: number): number[] | undefined {
  if (order === undefined) {
    if (n <= 1) return undefined;
    const flow = new Array<number>(n);
    for (let i = 0; i < n; i++) flow[i] = n - 1 - i;
    return flow;
  }
  const len = order.length;
  let isIdentity = true;
  for (let i = 0; i < len; i++) {
    if (order[len - 1 - i] !== i) {
      isIdentity = false;
      break;
    }
  }
  if (isIdentity) return undefined;
  const flow = new Array<number>(len);
  for (let i = 0; i < len; i++) flow[i] = order[len - 1 - i]!;
  return flow;
}

/** The line's segments with the run order of each chip of two or more
 *  runs turned for the mirrored frame (`VDTChip.order`: the chip painter
 *  advances through its runs along the flow's x axis too), or undefined
 *  when no chip changes. */
function orientChips(segments: readonly VDTLineSegment[]): VDTLineSegment[] | undefined {
  let out: VDTLineSegment[] | undefined;
  for (let i = 0; i < segments.length; i++) {
    const seg = segments[i]!;
    const chip = seg.chip;
    if (!chip || chip.runs.length < 2) continue;
    const order = mirroredLineOrder(chip.order, chip.runs.length);
    if (!order && !chip.order) continue;
    let next;
    if (order) {
      next = { ...chip, order };
    } else {
      const { order: _dropped, ...rest } = chip;
      void _dropped;
      next = rest;
    }
    if (!out) out = segments.slice();
    out[i] = { ...seg, chip: next };
  }
  return out;
}

function orientLine(line: VDTLine): VDTLine {
  if (oriented.has(line)) return line;
  const segs = line.segments;
  const n = segs ? segs.length : 0;
  const segments = n > 0 ? orientChips(segs!) : undefined;
  // A line of one segment (or painted from its text) has no order to turn,
  // only, perhaps, its chip's.
  if (n < 2 && !segments) return line;
  let next: VDTLine;
  if (n >= 2) {
    const order = mirroredLineOrder(line.order, n);
    if (order) {
      next = segments ? { ...line, order, segments } : { ...line, order };
    } else if (line.order !== undefined) {
      const { order: _dropped, ...rest } = line;
      void _dropped;
      next = segments ? { ...rest, segments } : rest;
    } else {
      next = segments ? { ...line, segments } : { ...line };
    }
  } else {
    next = { ...line, segments: segments! };
  }
  oriented.add(next);
  return next;
}

function orientLines(lines: VDTLine[]): VDTLine[] {
  let out: VDTLine[] | undefined;
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i]!;
    const o = orientLine(l);
    if (o !== l) {
      if (!out) out = lines.slice();
      out[i] = o;
    }
  }
  return out ?? lines;
}

function orientResourceBlock(rb: ResolvedResourceBlock): ResolvedResourceBlock {
  const captionLines = orientLines(rb.captionLines);
  const noteLines = orientLines(rb.noteLines);
  const continuesLines = orientLines(rb.continuesLines);
  let table = rb.table;
  if (table) {
    let changed = false;
    const cells = table.cells.map((cell) => {
      const lines = orientLines(cell.lines);
      if (lines === cell.lines) return cell;
      changed = true;
      return { ...cell, lines };
    });
    if (changed) table = { ...table, cells };
  }
  // A figure's labels (#860): reflected about the body, so the page's
  // reflection puts them back over the picture, reading as written.
  let labels = rb.labels;
  if (labels?.some((l) => l.layout)) {
    let changed = false;
    const next = labels.map((l) => {
      if (!l.layout) return l;
      const layout = mirrorLabelLayout(l.layout, rb.bodyRect.width, orientLine);
      if (layout === l.layout) return l;
      changed = true;
      return { ...l, layout };
    });
    if (changed) labels = next;
  }
  if (captionLines === rb.captionLines && noteLines === rb.noteLines && continuesLines === rb.continuesLines && table === rb.table && labels === rb.labels) return rb;
  return { ...rb, captionLines, noteLines, continuesLines, ...(table ? { table } : {}), ...(labels ? { labels } : {}) };
}

function orientLinesInPlace(lines: VDTLine[], checkChips: boolean): void {
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const segs = line.segments;
    const n = segs ? segs.length : 0;
    if (n < 2 && (!checkChips || n === 0)) continue;
    if (oriented.has(line) || standsAsMade(line)) continue;
    const segments = checkChips && n > 0 ? orientChips(segs!) : undefined;
    if (n < 2 && !segments) continue;
    if (n >= 2) {
      const order = mirroredLineOrder(line.order, n);
      if (order) line.order = order;
      else if (line.order !== undefined) line.order = undefined;
    }
    if (segments) line.segments = segments;
    oriented.add(line);
  }
}

function collectFreshBlockLines(block: VDTBlock, checkChips: boolean, batch: VDTLine[]): void {
  if (orientedBlocks.has(block)) return;
  if (standsAsMade(block)) {
    block.lines = orientLines(block.lines);
    if (block.resourceBlock) block.resourceBlock = orientResourceBlock(block.resourceBlock);
    return;
  }
  orientedBlocks.add(block);
  const lines = block.lines;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const segs = line.segments;
    const n = segs ? segs.length : 0;
    if (n < 2 && (!checkChips || n === 0)) continue;
    if (checkChips && n > 0) {
      const segments = orientChips(segs!);
      if (segments) line.segments = segments;
    }
    if (n >= 2) {
      // Fast path for pure RTL lines (95%+ of Arabic prose): visual order is
      // `[n-1, n-2, ..., 0]`, whose flow reverse is identity (`undefined`).
      const ord = line.order;
      if (ord !== undefined && ord.length === n && ord[0] === n - 1 && ord[n - 1] === 0) {
        let revIdentity = true;
        for (let k = 1; k < n - 1; k++) {
          if (ord[k] !== n - 1 - k) { revIdentity = false; break; }
        }
        if (revIdentity) {
          line.order = undefined;
          continue;
        }
      }
      batch.push(line);
    }
  }
  if (block.resourceBlock) block.resourceBlock = orientResourceBlock(block.resourceBlock);
}

function orientBlock(block: VDTBlock, inPlace = false, checkChips = true): void {
  if (orientedBlocks.has(block)) return;
  if (inPlace && !standsAsMade(block)) {
    orientLinesInPlace(block.lines, checkChips);
    orientedBlocks.add(block);
  } else {
    block.lines = orientLines(block.lines);
  }
  if (block.resourceBlock) block.resourceBlock = orientResourceBlock(block.resourceBlock);
}

/** The blocks of the frames of `page` painted unmirrored through its
 *  mirrored flow (`VDTFrame.unmirrorX`, #960): set as on a left-to-right
 *  page, their lines keep the measurer's order. Returns `undefined` when
 *  no unmirrored frames exist on `page`. */
function unmirroredBlocks(page: VDTPage): Set<VDTBlock> | undefined {
  const allFrames = page.composed?.frames;
  if (!allFrames || allFrames.length === 0) return undefined;
  let hasUnmirrored = false;
  for (let i = 0; i < allFrames.length; i++) {
    if (allFrames[i]!.unmirrorX !== undefined) { hasUnmirrored = true; break; }
  }
  if (!hasUnmirrored) return undefined;
  const out = new Set<VDTBlock>();
  const ids = new Set<string>();
  for (let i = 0; i < allFrames.length; i++) {
    const f = allFrames[i]!;
    if (f.unmirrorX === undefined) continue;
    for (const id of f.blockIds) ids.add(id);
    for (const block of f.facingBlocks ?? []) out.add(block);
  }
  if (ids.size > 0) {
    for (const block of page.floats ?? []) if (ids.has(block.id)) out.add(block);
  }
  return out;
}

function orientPageWithTracking(
  page: VDTPage,
  inPlace: boolean,
  checkChips: boolean,
  visited?: Set<VDTBlock>,
  onSkip?: (skip: Set<VDTBlock>) => void,
): void {
  if (!pageIsMirrored(page)) return;
  const skip = unmirroredBlocks(page);
  if (skip && onSkip) onSkip(skip);
  for (let c = 0; c < page.columns.length; c++) {
    const blocks = page.columns[c]!.blocks;
    for (let i = 0; i < blocks.length; i++) {
      const block = blocks[i]!;
      orientBlock(block, inPlace, checkChips);
      visited?.add(block);
    }
  }
  const floats = page.floats;
  if (floats) {
    for (let i = 0; i < floats.length; i++) {
      const block = floats[i]!;
      if (skip?.has(block)) continue;
      orientBlock(block, inPlace, checkChips);
      visited?.add(block);
    }
  }
  const notes = page.marginNotes;
  for (let i = 0; i < notes.length; i++) {
    const block = notes[i]!;
    orientBlock(block, inPlace, checkChips);
    visited?.add(block);
  }
  // The half of a spread frame painted on the facing page (#861): a copy
  // of the frame's blocks, set in this page's mirrored frame like its own.
  // Keep cloning for facingBlocks in case lines are shared with the host frame.
  const frames = page.composed?.frames;
  if (frames) {
    for (let fi = 0; fi < frames.length; fi++) {
      const facing = frames[fi]!.facingBlocks;
      if (!facing) continue;
      for (let i = 0; i < facing.length; i++) {
        const block = facing[i]!;
        if (skip?.has(block)) continue;
        orientBlock(block, false, checkChips);
        visited?.add(block);
      }
    }
  }
}

/** Turn the line order of everything set in the flow of `page` when its
 *  flow is mirrored (columns, floats, margin notes); see the module
 *  comment. Design slots are left alone, and so are the frames painted
 *  unmirrored (#960). */
export function orientPageLinesToFrame(page: VDTPage): void {
  orientPageWithTracking(page, false, true);
}

/** {@link orientPageLinesToFrame} on every page of `doc`. When `checkChips`
 *  is false (caller proved the chapter's prose/notes hold no inline chips),
 *  per-segment chip scans on ordinary flow lines are skipped while resource
 *  blocks still orient any chips they carry. */
export function orientLinesToFrames(doc: VDTDocument, checkChips = true): void {
  const batch: VDTLine[] = [];
  let skip: Set<VDTBlock> | undefined;
  const collectSkip = (s: Set<VDTBlock>): void => {
    if (!skip) skip = new Set<VDTBlock>();
    for (const b of s) skip.add(b);
  };
  for (let i = 0; i < doc.pages.length; i++) {
    const page = doc.pages[i]!;
    // A page kept from the build before is turned already (#1639).
    if (standsAsMade(page) || !pageIsMirrored(page)) continue;
    const pageSkip = unmirroredBlocks(page);
    if (pageSkip) collectSkip(pageSkip);
    const cols = page.columns;
    for (let c = 0; c < cols.length; c++) {
      const blocks = cols[c]!.blocks;
      for (let bi = 0; bi < blocks.length; bi++) collectFreshBlockLines(blocks[bi]!, checkChips, batch);
    }
    const floats = page.floats;
    if (floats) {
      for (let fi = 0; fi < floats.length; fi++) {
        const block = floats[fi]!;
        if (pageSkip?.has(block)) continue;
        collectFreshBlockLines(block, checkChips, batch);
      }
    }
    const notes = page.marginNotes;
    for (let ni = 0; ni < notes.length; ni++) collectFreshBlockLines(notes[ni]!, checkChips, batch);
    const frames = page.composed?.frames;
    if (frames) {
      for (let fi = 0; fi < frames.length; fi++) {
        const facing = frames[fi]!.facingBlocks;
        if (!facing) continue;
        for (let bi = 0; bi < facing.length; bi++) {
          const block = facing[bi]!;
          if (pageSkip?.has(block)) continue;
          orientBlock(block, false, checkChips);
        }
      }
    }
  }
  // Blocks the pages do not list (none today) are turned with their page.
  for (let i = 0; i < doc.blocks.length; i++) {
    const block = doc.blocks[i]!;
    if (orientedBlocks.has(block)) continue;
    const page = block.pageIndex >= 0 ? doc.pages[block.pageIndex] : undefined;
    if (page && pageIsMirrored(page) && !skip?.has(block) && !standsAsMade(block)) {
      collectFreshBlockLines(block, checkChips, batch);
    }
  }
  if (batch.length > 0 && !orientMirroredLinesBatchWasm(batch)) {
    for (let i = 0; i < batch.length; i++) {
      const line = batch[i]!;
      const order = mirroredLineOrder(line.order, line.segments!.length);
      if (order) line.order = order;
      else if (line.order !== undefined) line.order = undefined;
    }
  }
}
