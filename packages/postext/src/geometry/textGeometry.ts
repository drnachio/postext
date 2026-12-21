import type { VDTDesignTextBlock, VDTDocument } from '../vdt.js';
import { bandTitleBlocks, bandTitleOwner, bandLineBoxes, bandPlainToSource, bandCharAtX, isHiddenUnderBand } from './bandTitle.js';
import { intoBlockSpace, blockFrameMatrix, blockPointShown } from './frameSpace.js';
import { documentShapingLanguage } from './measureLanguage.js';
import { placeLineSegments, xInPlaced, isMirroredPage } from './placement.js';
import { warichuOffset } from './segmentText.js';
import { offsetInPlaced } from './segmentLetters.js';
import { stackedAt } from './scriptCaret.js';
import { hangingSpacesAt, overHangingSpaces, overHungMark } from './hangingSpaces.js';
import { chipStopNear, chipStops, nearestLetter } from './chipText.js';
import { stretchEnd } from './caretPieces.js';


/**
 * Convert an absolute source offset (in the original markdown) to a plain-text
 * character index within the given block's plain text. Returns null if the
 * offset is before the block, and the end of the block's text for one past
 * it. Uses the block's per-char sourceMap plus any numbering prefix length.
 */
export function sourceToPlainIndex(
  block: VDTDocument['blocks'][number],
  srcOffset: number,
): number | null {
  if (!block.sourceMap || block.sourceStart === undefined || block.sourceEnd === undefined) return null;
  const prefixLen = block.plainPrefixLen ?? 0;
  if (srcOffset < block.sourceStart) return null;
  if (srcOffset >= block.sourceEnd) {
    // A paragraph that goes on in the next column or page is one block for
    // each part, each with the paragraph's whole map and its own range
    // (#1826): an offset at a part's end, or past it, names where the part
    // ends, not where the paragraph does.
    const last = block.sourceMap[block.sourceMap.length - 1];
    if (last === undefined || last < block.sourceEnd) return prefixLen + block.sourceMap.length;
    srcOffset = block.sourceEnd;
  }
  // Binary search: smallest i with sourceMap[i] >= srcOffset
  let lo = 0;
  let hi = block.sourceMap.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (block.sourceMap[mid]! < srcOffset) lo = mid + 1;
    else hi = mid;
  }
  return prefixLen + lo;
}

/**
 * Given a line and an in-line plain-char offset, compute the exact x
 * coordinate (in the page's flow frame, px) where the renderers paint that
 * character boundary (see {@link placeLineSegments}): per-segment widths,
 * justified slack over the spaces, the line's alignment and its bidi
 * order. `mirrored`: the line is on a right-to-left page. Inside a word
 * the boundary stands at the edge of its letter, measured in the word's
 * face in `lang` (`documentShapingLanguage`; absent, the host's language).
 */
export function xForPlainInLine(
  block: VDTDocument['blocks'][number],
  line: VDTDocument['blocks'][number]['lines'][number],
  inLineOffset: number,
  mirrored = false,
  lang?: string,
): number {
  const placed = placeLineSegments(block, line, mirrored, true, lang);
  if (!placed) {
    const blockRight = block.bbox.x + block.bbox.width;
    const lineLen = Math.max(0, (line.plainEnd ?? 0) - (line.plainStart ?? 0));
    const justifyFill = block.textAlign === 'justify' && line.isLastLine === false && !line.ragged && !line.tabbed;
    const renderedWidth = justifyFill
      ? Math.max(line.bbox.width, blockRight - line.bbox.x)
      : line.bbox.width;
    const ratio = lineLen > 0 ? inLineOffset / lineLen : 0;
    // A plain line is one left-to-right text: on a mirrored page it runs
    // from the right of its box in the flow frame.
    return mirrored ? line.bbox.x + (1 - ratio) * renderedWidth : line.bbox.x + ratio * renderedWidth;
  }
  // The caret stands before the character at the offset, where that
  // character is painted; past the line's last one, after it. In a bidi
  // line the end of one segment and the start of the next can be far apart.
  for (const p of placed) {
    if (inLineOffset >= p.plainStart && inLineOffset < p.plainStart + p.plainLen) return xInPlaced(p, inLineOffset - p.plainStart);
  }
  let end = placed[placed.length - 1]!;
  for (const p of placed) if (p.plainLen > 0 && p.plainStart + p.plainLen <= inLineOffset) end = p;
  return xInPlaced(end, end.plainLen);
}

/**
 * The x extents (flow frame, left to right) that a plain range
 * `[from, to)` of a line covers: one per run of segments painted side by
 * side, so a selection across a bidi line shows as the pieces the
 * characters are painted in rather than one bar from the range's first x
 * to its last.
 */
export function plainRangeInLine(
  block: VDTDocument['blocks'][number],
  line: VDTDocument['blocks'][number]['lines'][number],
  from: number,
  to: number,
  mirrored = false,
  lang?: string,
): { x1: number; x2: number }[] {
  const placed = placeLineSegments(block, line, mirrored, true, lang);
  if (!placed) {
    const a = xForPlainInLine(block, line, from, mirrored);
    const b = xForPlainInLine(block, line, to, mirrored);
    return [{ x1: Math.min(a, b), x2: Math.max(a, b) }];
  }
  const pieces: { x1: number; x2: number }[] = [];
  for (const p of placed) {
    const lo = Math.max(from, p.plainStart);
    const hi = Math.min(to, p.plainStart + p.plainLen);
    if (hi <= lo) continue;
    const a = xInPlaced(p, lo - p.plainStart);
    const b = xInPlaced(p, hi - p.plainStart);
    pieces.push({ x1: Math.min(a, b), x2: Math.max(a, b) });
  }
  pieces.sort((u, v) => u.x1 - v.x1);
  const merged: { x1: number; x2: number }[] = [];
  for (const piece of pieces) {
    const last = merged[merged.length - 1];
    if (last && piece.x1 <= last.x2 + 0.5) last.x2 = Math.max(last.x2, piece.x2);
    else merged.push({ ...piece });
  }
  return merged;
}

/**
 * Reverse hit-test: given page-space pixel coordinates, find the source offset
 * in the markdown document that corresponds to the clicked glyph. Returns null
 * when the click lands on page background (outside any block).
 */
export function pixelToSourceOffset(
  doc: VDTDocument,
  pageIndex: number,
  xFlow: number,
  yFlow: number,
): number | null {
  return sourceHitAt(doc, pageIndex, xFlow, yFlow)?.offset ?? null;
}

/** What {@link sourceHitAt} found: the Markdown offset of the character
 *  boundary under the point, the id of the block whose text it is (the
 *  heading a band title paints, for a band title), and the chapter of
 *  that text when a story carried it in (`VDTBlock.sourceChapter`). */
export interface SourceHit {
  offset: number;
  blockId?: string;
  chapter?: number;
}

const hitOf = (offset: number | null | undefined, block: VDTDocument['blocks'][number] | VDTDesignTextBlock): SourceHit | null => {
  if (offset === null || offset === undefined) return null;
  if ('kind' in block) {
    const owner = bandTitleOwner(block);
    return owner === undefined ? { offset } : { offset, blockId: owner };
  }
  return block.sourceChapter === undefined ? { offset, blockId: block.id } : { offset, blockId: block.id, chapter: block.sourceChapter };
};

/** Where the frame holding block `blockId` stands in a composed page's
 *  paint order (by layer, then by order: higher is painted later, on
 *  top); -1 for a block in no frame. */
function frameRank(page: VDTDocument['pages'][number] | undefined, blockId: string): number {
  const frames = page?.composed?.frames;
  if (!frames || frames.length === 0) return -1;
  let rank = -1;
  let found: { layer: number; order: number } | undefined;
  frames.forEach((f, order) => { if (f.blockIds.includes(blockId)) found = { layer: f.layer, order }; });
  if (!found) return -1;
  rank = 0;
  frames.forEach((f, order) => {
    if (f.layer < found!.layer || (f.layer === found!.layer && order < found!.order)) rank++;
  });
  return rank;
}

/**
 * {@link pixelToSourceOffset} with the block it read (#1761): the block
 * says which chapter's Markdown the offset is in (`sourceChapter`) and
 * which frame holds it. Page flow coordinates.
 */
export function sourceHitAt(
  doc: VDTDocument,
  pageIndex: number,
  xFlow: number,
  yFlow: number,
): SourceHit | null {
  // A composed frame's blocks (and the design overlays they carry) keep
  // the frame's own coordinates, put on the page by its matrix (text
  // scale, turn): the point is read in the frame of each block (#910).
  const page = doc.pages[pageIndex];
  const local = (blockId: string | undefined) =>
    blockId === undefined ? { x: xFlow, y: yFlow } : intoBlockSpace(blockFrameMatrix(page, blockId), xFlow, yFlow);

  // 0. Opener bands render the heading / part title through a design slot.
  //    Those text blocks carry the title's source map, so a click on them
  //    lands the cursor on the clicked glyph — and takes precedence over the
  //    heading's invisible lines hidden under the band.
  const bandTitles = bandTitleBlocks(doc, pageIndex);
  for (const b of bandTitles) {
    const { x, y } = local(bandTitleOwner(b));
    // Their characters are measured in the language the page paints them
    // in (#770).
    const boxes = bandLineBoxes(b, documentShapingLanguage(doc));
    // Hit either the element box or any of its line boxes (a small author
    // line has a thin element box; the line box covers the full leading).
    const inside = (r: { x: number; y: number; width: number; height: number }) =>
      x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height;
    if (!inside(b.bbox) && !boxes.some(inside)) continue;
    if (boxes.length === 0) return hitOf(b.sourceStart ?? null, b);
    let box = boxes[0]!;
    let best = Infinity;
    for (const candidate of boxes) {
      const dy = y < candidate.y ? candidate.y - y : y > candidate.y + candidate.height ? y - candidate.y - candidate.height : 0;
      if (dy < best) { best = dy; box = candidate; }
    }
    return hitOf(bandPlainToSource(b, box.plainStart + bandCharAtX(box, x)), b);
  }

  // 1. Find a block on this page whose bbox contains the click.
  let hitBlock: VDTDocument['blocks'][number] | undefined;
  let hitRank = -1;
  let xPage = xFlow;
  let yPage = yFlow;
  const mirrored = isMirroredPage(doc, pageIndex);
  // A point off every block may be over what hangs past a line's end,
  // outside its block's box: the spaces typed there in the editing layout,
  // or a mark hung past the measure (#1832). A second pass.
  for (const pass of [0, 1]) for (const b of doc.blocks) {
    if (hitBlock && pass === 1) break;
    if (b.pageIndex !== pageIndex) continue;
    if (isHiddenUnderBand(b, bandTitles)) continue;
    // A heading drawn through an advanced design keeps invisible in-column
    // lines; its glyphs belong to the overlay's text blocks (handled above).
    if (b.designOverlay) continue;
    // A callout frame spans its whole box but carries no text of its own;
    // its children follow in `doc.blocks` and own the clickable glyphs.
    if (b.type === 'callout') continue;
    const p = local(b.id);
    // Text a frame clips at its foot is not painted, so not clicked.
    if (!blockPointShown(page, b.id, p)) continue;
    const bx = b.bbox.x;
    const by = b.bbox.y;
    if (pass === 1) {
      // A caret built by adding the individual glyph advances can land
      // a few floating-point steps past the edge used to align it. Only
      // recover it after ruling out exact hits in neighboring blocks.
      const right = bx + b.bbox.width;
      const bottom = by + b.bbox.height;
      const dx = 8 * Number.EPSILON * Math.max(1, Math.abs(bx), Math.abs(right));
      const dy = 8 * Number.EPSILON * Math.max(1, Math.abs(by), Math.abs(bottom));
      const edge = p.x >= bx - dx && p.x <= right + dx && p.y >= by - dy && p.y <= bottom + dy;
      if (!edge && !overHangingSpaces(b, p.x, p.y, mirrored) && !overHungMark(b, p.x, p.y, mirrored)) continue;
    } else {
      if (p.x < bx || p.x > bx + b.bbox.width) continue;
      if (p.y < by || p.y > by + b.bbox.height) continue;
    }
    // On a composed page frames overlap: the one painted on top wins
    // (#1761), the first in the document on a tie.
    const rank = frameRank(page, b.id);
    if (hitBlock && rank <= hitRank) continue;
    hitBlock = b;
    hitRank = rank;
    // The rest of the hit test reads the block's lines in its frame.
    xPage = p.x;
    yPage = p.y;
    if (!page?.composed) break;
  }
  if (!hitBlock) return null;

  // A drop cap (#623): a click on the initial lands before it, or after
  // it on its right half (the start of the rest of the word).
  const cap = hitBlock.dropCap;
  if (cap && cap.sourceStart !== undefined && xPage >= cap.x && xPage <= cap.x + cap.width
    && yPage >= cap.baselineY - cap.fontSizePx && yPage <= cap.baselineY) {
    const after = xPage > cap.x + cap.width / 2;
    if (!after) return hitOf(cap.sourceStart, hitBlock);
    return hitOf(hitBlock.sourceMap?.[cap.plainEnd - (hitBlock.plainPrefixLen ?? 0)] ?? cap.sourceEnd ?? null, hitBlock);
  }

  // 2. Find the line whose vertical band contains yPage; snap to nearest if
  //    click is in the gap between lines.
  let hitLine: VDTDocument['blocks'][number]['lines'][number] | undefined;
  let bestDy = Infinity;
  for (const line of hitBlock.lines) {
    const top = line.bbox.y;
    const bot = top + line.bbox.height;
    if (yPage >= top && yPage <= bot) {
      hitLine = line;
      break;
    }
    const dy = yPage < top ? top - yPage : yPage - bot;
    if (dy < bestDy) {
      bestDy = dy;
      hitLine = line;
    }
  }
  if (!hitLine || hitLine.plainStart === undefined || hitLine.plainEnd === undefined) {
    return hitOf(hitBlock.sourceStart ?? null, hitBlock);
  }

  // 3. Find the segment painted under the click (see placeLineSegments,
  //    which xForPlainInLine reads too) and the plain-char offset in it.
  const placed = placeLineSegments(hitBlock, hitLine, mirrored, true, documentShapingLanguage(doc));
  const lineLen = Math.max(0, hitLine.plainEnd - hitLine.plainStart);
  let inLineOffset: number;
  /** After the last letter of a script the point is on: how far on the
   *  next character is written when only the script's marks part them. */
  let closes = 0;

  if (!placed) {
    const blockRight = hitBlock.bbox.x + hitBlock.bbox.width;
    const justifyFill = hitBlock.textAlign === 'justify' && hitLine.isLastLine === false && !hitLine.ragged;
    const renderedWidth = justifyFill
      ? Math.max(hitLine.bbox.width, blockRight - hitLine.bbox.x)
      : hitLine.bbox.width;
    const rel = Math.max(0, Math.min(renderedWidth, xPage - hitLine.bbox.x));
    const ratio = renderedWidth > 0 ? rel / renderedWidth : 0;
    inLineOffset = Math.round((mirrored ? 1 - ratio : ratio) * lineLen);
  } else {
    // Clamp the click to the line's painted extent, then take the segment
    // it falls in, by x: in a bidi line that is not the logical order.
    let left = Infinity;
    let right = -Infinity;
    for (const p of placed) {
      left = Math.min(left, p.x);
      right = Math.max(right, p.x + p.width);
    }
    const clampedX = Math.max(left, Math.min(xPage, right));
    // A turn or mirror can put a caret a few ulps past a shared edge.
    // Keep the first logical segment there. A pointer inside either
    // neighbour still selects that segment, including nested digits.
    const roundoff = 8 * Number.EPSILON * Math.max(1, Math.abs(left), Math.abs(right), page?.width ?? 0, page?.height ?? 0);
    let hit = placed[0]!;
    let best = Infinity;
    for (const p of placed) {
      const d = clampedX < p.x ? p.x - clampedX : clampedX > p.x + p.width ? clampedX - p.x - p.width : 0;
      if (d < best) { best = d; hit = p; }
      if (d <= roundoff) break;
    }
    // In a bidi paragraph, a final visible gap after closing Markdown
    // can start on the same stroke as a much earlier word. The closing
    // edge stays editable even when it follows a hidden link target.
    const last = placed[placed.length - 1]!;
    if (last !== hit && hitBlock.sourceMap && last.plainLen === 1 &&
        /^\s$/u.test(last.seg.text) && Math.abs(clampedX - (hit.reversed ? hit.x + hit.width : hit.x)) <= roundoff &&
        Math.abs(clampedX - (last.reversed ? last.x + last.width : last.x)) <= roundoff) {
      const first = hitLine.plainStart + last.plainStart - (hitBlock.plainPrefixLen ?? 0);
      const current = hitBlock.sourceMap[first], previous = hitBlock.sourceMap[first - 1];
      if (current !== undefined && previous !== undefined && current > previous + 1) hit = last;
    }
    // Two scripts set one over the other share their place along the
    // line: the one the point is over (#1816).
    hit = stackedAt(placed, hit, clampedX, yPage);
    // A chip's letters (#1811): the stop nearest the point, through the
    // chip's own map.
    const stops = hit.seg.kind === 'chip' && hit.seg.chip && hit.plainLen === 1 ? chipStops(hit.seg.chip, mirrored, documentShapingLanguage(doc)) : null;
    const chipAt = stops ? hitBlock.sourceMap?.[hitLine.plainStart + hit.plainStart - (hitBlock.plainPrefixLen ?? 0)] : undefined;
    const dx = Math.max(0, Math.min(hit.width, clampedX - hit.x));
    const stop = stops && chipAt !== undefined ? chipStopNear(stops, dx, hit.width) : null;
    if (stop !== null) return hitOf(chipAt! + stops!.offsets[stop]!, hitBlock);
    if (hit.code && hitBlock.sourceMap) {
      const within = hit.code.offsets[nearestLetter(hit.code, dx)]!;
      const first = hitLine.plainStart + hit.plainStart - (hitBlock.plainPrefixLen ?? 0);
      // The next segment can follow a closing backtick and a link target.
      // Keep clicks on the last letter inside the Markdown delimiters.
      const last = within === hit.plainLen;
      const at = hitBlock.sourceMap[first + within - (last ? 1 : 0)];
      if (at !== undefined) return hitOf(last ? at + 1 : at, hitBlock);
    }
    const along = hit.reversed ? hit.width - dx : dx;
    inLineOffset = hit.plainStart + (hit.seg.warichu
      ? Math.min(hit.plainLen, warichuOffset(hit.seg, along, yPage - hitLine.baseline))
      : offsetInPlaced(hit, along));
    inLineOffset = Math.min(inLineOffset, lineLen);
    if (hit.box && inLineOffset === hit.plainStart + hit.plainLen && yPage >= hit.box.top && yPage <= hit.box.bottom) closes = hit.seg.stacked ? 3 : 2;
    // A point past the line's end, over the spaces that hang there
    // (`VDTLine.hangingSpaces`, the editing layout): after the nearest.
    if (inLineOffset === lineLen && hitLine.hangingSpaces) inLineOffset += hangingSpacesAt(hitBlock, hitLine, xPage, mirrored);
  }

  const plainCharIndex = hitLine.plainStart + inLineOffset;
  // An empty line of verse (#1868) answers its place, its backslash: the
  // last line of a poem's last stanza runs on to the closing fence, past
  // the block's text (#1875).
  if (hitLine.verseLine?.empty && hitLine.sourceStart !== undefined) return hitOf(hitLine.sourceStart, hitBlock);

  // 4. Map plain-char back to source offset via the block's sourceMap.
  const prefixLen = hitBlock.plainPrefixLen ?? 0;
  const mapIdx = plainCharIndex - prefixLen;
  if (!hitBlock.sourceMap) return hitOf(hitBlock.sourceStart ?? null, hitBlock);
  if (mapIdx < 0) return hitOf(hitBlock.sourceStart ?? null, hitBlock);
  // After the last of the words a person wrote in a paragraph the layout
  // composed (#1812): past that word, not at what the layout writes next.
  const ended = stretchEnd(hitBlock, mapIdx);
  if (ended !== undefined) return hitOf(ended, hitBlock);
  if (mapIdx >= hitBlock.sourceMap.length) return hitOf(hitBlock.sourceEnd ?? null, hitBlock);
  // After the last letter of a superscript or a subscript, on the script
  // (#1816): the offset right after that letter, inside the script's
  // marks, where the source writes the letter as one character and only
  // the marks follow (the one that closes the script, and the one that
  // opens the script set over it). The offset of the next character is
  // outside the script.
  const last = hitBlock.sourceMap[mapIdx - 1];
  if (closes > 0 && last !== undefined && hitBlock.sourceMap[mapIdx] === last + closes) return hitOf(last + 1, hitBlock);
  return hitOf(hitBlock.sourceMap[mapIdx] ?? null, hitBlock);
}

let spaceMeasurer: CanvasRenderingContext2D | null | undefined;

/** The advance of a space in `font` (a CSS font string), `fallback` where
 *  it cannot be measured. */
export function spaceWidth(font: string | undefined, fallback: number): number {
  if (typeof document === 'undefined' || !font) return fallback;
  if (spaceMeasurer === undefined) spaceMeasurer = document.createElement('canvas').getContext('2d');
  if (!spaceMeasurer) return fallback;
  spaceMeasurer.font = font;
  const measured = spaceMeasurer.measureText(' ').width;
  return measured > 0 ? measured : fallback;
}

/**
 * The advance of one space at the end of a line, signed along the flow
 * frame's x: in the font of the line's last text, leftwards when that text
 * runs right to left. For a caret that stands past spaces the layout
 * dropped (the ones that end a paragraph, #1714).
 */
export function lineEndSpaceAdvance(
  block: VDTDocument['blocks'][number],
  line: VDTDocument['blocks'][number]['lines'][number],
  mirrored = false,
): number {
  const placed = placeLineSegments(block, line, mirrored);
  let last = placed?.[placed.length - 1];
  for (const p of placed ?? []) if (p.plainLen > 0) last = p;
  const font = (last?.seg as { fontString?: string } | undefined)?.fontString ?? block.fontString;
  const width = spaceWidth(font, line.bbox.height * 0.2);
  return (last ? last.reversed : mirrored) ? -width : width;
}
