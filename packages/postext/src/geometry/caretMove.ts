/**
 * Caret movement over the pages (#1790): from a caret in the Markdown to
 * the next one a key asks for, as pure functions of the laid-out document.
 *
 * A caret moves through what is painted: the next character as the line
 * shows it (a right-to-left run walks leftwards), the line above or below
 * at a goal position across the line, on into the next column, page or
 * frame in reading order. On a vertical page the line runs down the sheet,
 * so Up and Down walk along it and Left and Right change line. Markdown
 * that paints nothing (`**`, a link's address) is never a stop, and the
 * side of a mark the caret came from is kept in the offset answered: after
 * a bold word the caret is inside the bold when it walked through it, and
 * outside when it came back from the text after it.
 */
import type { VDTBlock, VDTDocument } from '../vdt.js';
import { pageIsMirrored, pageToFlow } from '../vdt.js';
import {
  blockEdge, caretBlocks, caretRuns, caretSpotNear, inCaretScope, intoBlockFrame, lineEdges, lineOrigin, sameText, spotOffset, spotX,
  type CaretAffinity, type CaretPosition, type CaretRun, type CaretScope, type CaretSpot,
} from './caretText.js';
import { pieceLine, rowGroup } from './caretPieces.js';
import { caretAt, type CaretHit, type TextRange } from './rangeGeometry.js';

/**
 * One move of the caret.
 *
 * As seen on the sheet: `left`, `right`, `up`, `down` (a character along
 * the line or a line across it, whichever the page's writing mode makes of
 * the arrow) and `wordLeft`, `wordRight`, `wordUp`, `wordDown` (a word
 * along the line; across it, the start or the end of the paragraph).
 *
 * In the order of the text: `next` and `previous` (a character),
 * `nextWord` and `previousWord`, `lineStart` and `lineEnd`, `lineBefore`
 * and `lineAfter`, `blockStart` and `blockEnd` (the paragraph's, then the
 * neighbour's when the caret is already there), `textStart` and `textEnd`.
 */
export type CaretMove =
  | 'left' | 'right' | 'up' | 'down' | 'wordLeft' | 'wordRight' | 'wordUp' | 'wordDown'
  | 'next' | 'previous' | 'nextWord' | 'previousWord' | 'lineStart' | 'lineEnd' | 'lineBefore' | 'lineAfter'
  | 'blockStart' | 'blockEnd' | 'textStart' | 'textEnd';

/** Options of {@link moveCaret}. */
export interface CaretMoveOptions extends CaretScope {
  /** The goal position across the line a run of `up` and `down` keeps: the
   *  `goal` the move before answered. Absent: where the caret stands. */
  goal?: number;
  /** The language of the text, for its words (a BCP 47 tag). Absent: the
   *  document's. */
  locale?: string;
  /** Where a word move forwards stops: at the end of the word (the default,
   *  as macOS does) or at the start of the next one (as Windows does). */
  wordStop?: 'end' | 'start';
}

/** Where a move left the caret. */
export interface CaretMoved extends CaretPosition {
  affinity: CaretAffinity;
  /** After a move across the lines, and after `lineEnd`: the goal position
   *  to hand to the next one (px along the line from the start of its
   *  column; `Infinity` keeps to the ends of the lines). Absent after any
   *  other move: the next run of `up` and `down` starts from the caret. */
  goal?: number;
}

type Step = 1 | -1;

/** The next stop of a run past `plain` in the order of the text (`step`). */
function markBeyond(run: CaretRun, plain: number, step: Step): number | undefined {
  if (step > 0) return run.marks.find((m) => m > plain);
  for (let i = run.marks.length - 1; i >= 0; i--) if (run.marks[i]! < plain) return run.marks[i];
  return undefined;
}

/** One character into a run entered at its start (`step` 1) or its end. */
function enter(run: CaretRun, step: Step): number {
  return step > 0 ? run.marks[1] ?? run.to : run.marks[run.marks.length - 2] ?? run.from;
}

/** The caret after walking over a character to plain offset `plain`: it
 *  stays with the character it passed. */
function walked(block: VDTBlock, plain: number, step: Step, markdown: string): CaretMoved {
  const affinity: CaretAffinity = step > 0 ? 'upstream' : 'downstream';
  return { offset: spotOffset(block, plain, affinity, markdown), affinity };
}

/** The line after or before a place in reading order: of its block, else
 *  of the next walked block. */
function adjacentLine(doc: VDTDocument, spot: CaretSpot, step: Step, scope: CaretScope | undefined): [number, number] | null {
  const blocks = caretBlocks(doc);
  const has = (b: VDTBlock, li: number) => b.lines[li]!.plainStart !== undefined && b.lines[li]!.plainEnd !== undefined;
  for (let li = spot.lineIndex + step; li >= 0 && li < spot.block.lines.length; li += step) if (has(spot.block, li)) return [spot.blockIndex, li];
  for (let bi = spot.blockIndex + step; bi >= 0 && bi < blocks.length; bi += step) {
    const b = blocks[bi]!;
    if (!inCaretScope(b, scope)) continue;
    for (let li = step > 0 ? 0 : b.lines.length - 1; li >= 0 && li < b.lines.length; li += step) if (has(b, li)) return [bi, li];
  }
  return null;
}

/** Over the end of a line onto the next one (or back over its start). */
function crossLine(doc: VDTDocument, markdown: string, spot: CaretSpot, step: Step, scope: CaretScope | undefined): CaretMoved | null {
  const next = adjacentLine(doc, spot, step, scope);
  if (!next) return null;
  const block = caretBlocks(doc)[next[0]]!;
  const runs = caretRuns(doc, block, block.lines[next[1]]!);
  const { first, last } = lineEdges(runs);
  const same = sameText(spot.block, block);
  if (step > 0) {
    // The same offset on both sides of the wrap: one character on, so a
    // press always moves in the text. A space the wrap took is that move.
    if (same && first <= spot.plain) return walked(block, markBeyond(runs[0]!, spot.plain, 1) ?? runs[0]!.to, 1, markdown);
    return { offset: spotOffset(block, first, same ? 'upstream' : 'downstream', markdown), affinity: 'downstream' };
  }
  const tail = runs[runs.length - 1]!;
  if (same && last >= spot.plain) return walked(block, markBeyond(tail, spot.plain, -1) ?? tail.from, -1, markdown);
  return { offset: spotOffset(block, last, same ? 'downstream' : 'upstream', markdown), affinity: 'upstream' };
}

/** One character on in the order of the text. */
function logicalStep(doc: VDTDocument, markdown: string, spot: CaretSpot, step: Step, scope: CaretScope | undefined): CaretMoved | null {
  const mark = markBeyond(spot.run, spot.plain, step);
  if (mark !== undefined) return walked(spot.block, mark, step, markdown);
  const beside = spot.runs[spot.runs.indexOf(spot.run) + step];
  if (beside) return walked(spot.block, enter(beside, step), step, markdown);
  return crossLine(doc, markdown, spot, step, scope);
}

/** One character on along the line as it is painted: `along` 1 towards
 *  the right of the flow frame. */
function visualStep(doc: VDTDocument, markdown: string, spot: CaretSpot, along: Step, scope: CaretScope | undefined): CaretMoved | null {
  const step = (spot.run.reversed ? -along : along) as Step;
  const mark = markBeyond(spot.run, spot.plain, step);
  if (mark !== undefined) return walked(spot.block, mark, step, markdown);
  // The run painted beside it: one character into it from the near side.
  const painted = [...spot.runs].sort((a, b) => a.left - b.left || a.from - b.from);
  const beside = painted[painted.indexOf(spot.run) + along];
  if (beside) {
    const into = (beside.reversed ? -along : along) as Step;
    return walked(spot.block, enter(beside, into), into, markdown);
  }
  // The edge of the line: on to the line after or before, as the line runs.
  const { first, last } = lineEdges(spot.runs);
  const backwards = spot.runs[0]!.x(first) > spot.runs[spot.runs.length - 1]!.x(last);
  return crossLine(doc, markdown, spot, (backwards ? -along : along) as Step, scope);
}

/** The stop of a line nearest `x` along it (the block's own frame);
 *  `Infinity` asks for the line's end, `-Infinity` for its start. */
function nearestOnLine(doc: VDTDocument, blockIndex: number, lineIndex: number, x: number, markdown: string | undefined): CaretPosition & { affinity: CaretAffinity } {
  const block = caretBlocks(doc)[blockIndex]!;
  const runs = caretRuns(doc, block, block.lines[lineIndex]!);
  const { first, last } = lineEdges(runs);
  let plain = x < 0 ? first : last;
  let affinity: CaretAffinity = x < 0 ? 'downstream' : 'upstream';
  if (Number.isFinite(x)) {
    let best = Infinity;
    for (const run of runs) {
      for (const m of run.marks) {
        const d = Math.abs(run.x(m) - x);
        if (d >= best) continue;
        best = d;
        plain = m;
        affinity = m === run.to && run.to > run.from ? 'upstream' : 'downstream';
      }
    }
  }
  return { offset: spotOffset(block, plain, affinity, markdown), affinity };
}

function textEdge(doc: VDTDocument, edge: 'start' | 'end', scope: CaretScope | undefined): CaretSpot | null {
  const blocks = caretBlocks(doc);
  for (let i = edge === 'start' ? 0 : blocks.length - 1; i >= 0 && i < blocks.length; i += edge === 'start' ? 1 : -1) {
    if (inCaretScope(blocks[i]!, scope)) return blockEdge(doc, i, edge);
  }
  return null;
}

function atEdge(spot: CaretSpot, markdown: string): CaretMoved {
  const affinity: CaretAffinity = spot.run.to === spot.plain && spot.run.to > spot.run.from ? 'upstream' : 'downstream';
  return { offset: spotOffset(spot.block, spot.plain, affinity, markdown), affinity };
}

/** A line up or down at the goal position. */
function lineStep(doc: VDTDocument, markdown: string, spot: CaretSpot, step: Step, options: CaretMoveOptions | undefined): CaretMoved | null {
  const goal = options?.goal ?? spotX(spot) - lineOrigin(doc, spot.block);
  const blocks = caretBlocks(doc);
  // The pieces of one line (an exercise's options set in a row, its pairs
  // in two columns) stand side by side: the line above or below is past
  // all of them.
  const row = pieceLine(spot.line);
  let next = adjacentLine(doc, spot, step, options);
  while (next && pieceLine(blocks[next[0]]!.lines[next[1]]!) === row) next = adjacentLine(doc, { ...spot, blockIndex: next[0], lineIndex: next[1], block: blocks[next[0]]! }, step, options);
  if (!next) {
    // No line further: the edge of the text, as editors do.
    const edge = textEdge(doc, step > 0 ? 'end' : 'start', options);
    return edge ? { ...atEdge(edge, markdown), goal } : null;
  }
  const origin = lineOrigin(doc, blocks[next[0]]!);
  const [bi, li] = nearestInRow(doc, next[0], next[1], goal + origin, step);
  return { ...nearestOnLine(doc, bi, li, goal + origin, markdown), goal };
}

/** Of the pieces set side by side with line `li` of walked block `bi`,
 *  the one nearest `x` along the line: the others follow it in the
 *  direction of the move. */
function nearestInRow(doc: VDTDocument, bi: number, li: number, x: number, step: Step): [number, number] {
  const blocks = caretBlocks(doc);
  const origin = rowGroup(blocks[bi]!);
  const row = pieceLine(blocks[bi]!.lines[li]!);
  let best: [number, number] = [bi, li];
  if (!origin) return best;
  let gap = Infinity;
  for (let i = bi; i >= 0 && i < blocks.length && rowGroup(blocks[i]!) === origin; i += step) {
    const at = blocks[i]!.lines.findIndex((l) => pieceLine(l) === row);
    if (at < 0) continue;
    const runs = caretRuns(doc, blocks[i]!, blocks[i]!.lines[at]!);
    const left = Math.min(...runs.map((r) => r.left));
    const right = Math.max(...runs.map((r) => r.right));
    const d = x < left ? left - x : x > right ? x - right : 0;
    if (d < gap) { gap = d; best = [i, at]; }
  }
  return best;
}

interface Word { start: number; end: number }

/** The words of a block's plain text, as plain offsets. */
function wordsOf(block: VDTBlock, markdown: string, locale: string | undefined): Word[] {
  const prefix = block.plainPrefixLen ?? 0;
  let text = '';
  for (const at of block.sourceMap!) text += markdown[at] ?? ' ';
  const words: Word[] = [];
  const Segmenter = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: 'word' }) => { segment(t: string): Iterable<{ segment: string; index: number; isWordLike?: boolean }> } }).Segmenter;
  if (Segmenter) {
    for (const s of new Segmenter(locale, { granularity: 'word' }).segment(text)) {
      if (s.isWordLike) words.push({ start: prefix + s.index, end: prefix + s.index + s.segment.length });
    }
  } else {
    for (const m of text.matchAll(/[\p{L}\p{N}\p{M}'’]+/gu)) words.push({ start: prefix + m.index, end: prefix + m.index + m[0].length });
  }
  return words;
}

/** A word on in the order of the text, into the next paragraph when this
 *  one has no word left. */
function wordStep(doc: VDTDocument, markdown: string, spot: CaretSpot, step: Step, options: CaretMoveOptions | undefined): CaretMoved | null {
  const blocks = caretBlocks(doc);
  const locale = options?.locale ?? doc.config?.locale;
  let bi = spot.blockIndex;
  let plain = spot.plain;
  for (;;) {
    const block = blocks[bi]!;
    const words = wordsOf(block, markdown, locale);
    let to: number | undefined;
    if (step > 0) to = options?.wordStop === 'start' ? words.find((w) => w.start > plain)?.start : words.find((w) => w.end > plain)?.end;
    else for (let i = words.length - 1; i >= 0 && to === undefined; i--) if (words[i]!.start < plain) to = words[i]!.start;
    if (to !== undefined) return walked(block, to, step, markdown);
    // The next text: not another piece of this paragraph.
    let ni = bi + step;
    while (ni >= 0 && ni < blocks.length && (sameText(blocks[ni]!, block) || !inCaretScope(blocks[ni]!, options))) ni += step;
    if (ni < 0 || ni >= blocks.length) {
      const prefix = block.plainPrefixLen ?? 0;
      const edge = step > 0 ? prefix + block.sourceMap!.length : prefix;
      return edge === plain && bi === spot.blockIndex ? null : walked(block, edge, step, markdown);
    }
    bi = ni;
    plain = step > 0 ? -1 : Infinity;
  }
}

/** The start or the end of the paragraph; from there, the neighbour's. */
function blockStep(doc: VDTDocument, markdown: string, spot: CaretSpot, step: Step, scope: CaretScope | undefined): CaretMoved | null {
  const blocks = caretBlocks(doc);
  const piece = (from: number): number => {
    let i = from;
    while (i + step >= 0 && i + step < blocks.length && sameText(blocks[i + step]!, blocks[from]!) && inCaretScope(blocks[i + step]!, scope)) i += step;
    return i;
  };
  let bi = piece(spot.blockIndex);
  let edge = blockEdge(doc, bi, step > 0 ? 'end' : 'start');
  if (edge.plain === spot.plain) {
    let ni = bi + step;
    while (ni >= 0 && ni < blocks.length && !inCaretScope(blocks[ni]!, scope)) ni += step;
    if (ni < 0 || ni >= blocks.length) return null;
    bi = piece(ni);
    edge = blockEdge(doc, bi, step > 0 ? 'end' : 'start');
  }
  return atEdge(edge, markdown);
}

/**
 * Move a caret: where `move` takes the caret `from`, in the laid-out
 * document `doc` of the chapter whose Markdown is `markdown`.
 *
 * Text a story carried in from another chapter is passed over; `pages`
 * keeps the caret among a chapter's pages in a document stitched from
 * several. A caret that has nowhere to go (the start of the text, pages
 * without text) is answered where it stands.
 */
export function moveCaret(doc: VDTDocument, markdown: string, from: CaretPosition, move: CaretMove, options?: CaretMoveOptions): CaretMoved {
  const stay: CaretMoved = { offset: from.offset, affinity: from.affinity ?? 'downstream' };
  const spot = caretSpotNear(doc, from.offset, from.affinity, options);
  if (!spot) return stay;
  const page = doc.pages[spot.block.pageIndex];
  const vertical = page?.flow?.writingMode === 'vertical-rl';
  // The flow frame's x grows rightwards on the sheet, leftwards on a
  // right-to-left page, downwards on a vertical one; its lines follow each
  // other downwards, leftwards on a vertical page.
  const towardsRight: Step = page && pageIsMirrored(page) ? -1 : 1;
  const along = (step: Step) => visualStep(doc, markdown, spot, step, options);
  const across = (step: Step) => lineStep(doc, markdown, spot, step, options);
  const word = (flowStep: Step) => wordStep(doc, markdown, spot, (spot.run.reversed ? -flowStep : flowStep) as Step, options);
  const block = (step: Step) => blockStep(doc, markdown, spot, step, options);
  const { first, last } = lineEdges(spot.runs);
  let moved: CaretMoved | null;
  switch (move) {
    case 'left': moved = vertical ? across(1) : along(-towardsRight as Step); break;
    case 'right': moved = vertical ? across(-1) : along(towardsRight); break;
    case 'up': moved = vertical ? along(-1) : across(-1); break;
    case 'down': moved = vertical ? along(1) : across(1); break;
    case 'wordLeft': moved = vertical ? block(1) : word(-towardsRight as Step); break;
    case 'wordRight': moved = vertical ? block(-1) : word(towardsRight); break;
    case 'wordUp': moved = vertical ? word(-1) : block(-1); break;
    case 'wordDown': moved = vertical ? word(1) : block(1); break;
    case 'next': moved = logicalStep(doc, markdown, spot, 1, options); break;
    case 'previous': moved = logicalStep(doc, markdown, spot, -1, options); break;
    case 'nextWord': moved = wordStep(doc, markdown, spot, 1, options); break;
    case 'previousWord': moved = wordStep(doc, markdown, spot, -1, options); break;
    case 'lineBefore': moved = across(-1); break;
    case 'lineAfter': moved = across(1); break;
    case 'lineStart': moved = { offset: spotOffset(spot.block, first, 'downstream', markdown), affinity: 'downstream' }; break;
    case 'lineEnd': moved = { offset: spotOffset(spot.block, last, 'upstream', markdown), affinity: 'upstream', goal: Infinity }; break;
    case 'blockStart': moved = block(-1); break;
    case 'blockEnd': moved = block(1); break;
    case 'textStart': case 'textEnd': {
      const edge = textEdge(doc, move === 'textStart' ? 'start' : 'end', options);
      moved = edge ? atEdge(edge, markdown) : null;
      break;
    }
  }
  return moved ?? stay;
}

/** Options of {@link caretNear}. */
export interface CaretNearOptions {
  ownChapter?: number;
  /** The chapter's Markdown: lets an escape or a character reference before
   *  the caret count whole in the offset answered. */
  markdown?: string;
}

/**
 * The caret nearest a point of page `pageIndex` (sheet px): {@link caretAt}
 * on the text, and off it the nearest place of the nearest line of the
 * page, as a press in a margin, on a picture or under the last line of a
 * column lands.
 * Null on a page without text of the document's own file.
 */
export function caretNear(doc: VDTDocument, pageIndex: number, x: number, y: number, options?: CaretNearOptions): CaretHit | null {
  const hit = caretAt(doc, pageIndex, x, y, options);
  // A press on a picture or a table answers its directive, where no caret
  // is drawn: the nearest line takes it.
  const under = hit && !hit.affinity ? doc.blocks.find((b) => b.id === hit.blockId) : undefined;
  if (hit && hit.chapter === undefined && (!under || under.lines.some((l) => l.plainStart !== undefined))) return hit;
  const page = doc.pages[pageIndex];
  if (!page) return null;
  const flow = pageToFlow(page, x, y);
  const blocks = caretBlocks(doc);
  let best: { bi: number; li: number; x: number } | undefined;
  let distance = Infinity;
  for (let bi = 0; bi < blocks.length; bi++) {
    const block = blocks[bi]!;
    if (block.pageIndex !== pageIndex || !inCaretScope(block, options)) continue;
    const p = intoBlockFrame(doc, block, flow);
    block.lines.forEach((line, li) => {
      if (line.plainStart === undefined || line.plainEnd === undefined) return;
      // A line reaches across its block: a press beside a short last line
      // is that line's.
      const left = Math.min(block.bbox.x, line.bbox.x);
      const right = Math.max(block.bbox.x + block.bbox.width, line.bbox.x + line.bbox.width);
      const dx = p.x < left ? left - p.x : p.x > right ? p.x - right : 0;
      const dy = p.y < line.bbox.y ? line.bbox.y - p.y : p.y > line.bbox.y + line.bbox.height ? p.y - line.bbox.y - line.bbox.height : 0;
      const d = dx * dx + dy * dy;
      if (d < distance) { distance = d; best = { bi, li, x: p.x }; }
    });
  }
  if (!best) return null;
  const at = nearestOnLine(doc, best.bi, best.li, best.x, options?.markdown);
  return { offset: at.offset, affinity: at.affinity, pageIndex, blockId: blocks[best.bi]!.id };
}

/**
 * The line a caret stands on, as a range of the Markdown from its first
 * character to its last: what a reader of the screen is told when the
 * caret changes line. With `markdown`, `text` is the line as it reads,
 * its marks left out. Null when the caret is on no line of the pages.
 */
export function caretLineRange(doc: VDTDocument, at: CaretPosition, options?: CaretScope & { markdown?: string }): (TextRange & { text?: string }) | null {
  const spot = caretSpotNear(doc, at.offset, at.affinity, options);
  if (!spot) return null;
  const { first, last } = lineEdges(spot.runs);
  const start = spotOffset(spot.block, first, 'downstream');
  const range = { start, end: Math.max(start, spotOffset(spot.block, last, 'upstream')) };
  if (options?.markdown === undefined) return range;
  const prefix = spot.block.plainPrefixLen ?? 0;
  let text = '';
  for (let i = first; i < last; i++) text += options.markdown[spot.block.sourceMap![i - prefix]!] ?? '';
  return { ...range, text };
}
