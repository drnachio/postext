// Counts of the whole-book editing check (`check-editing.ts --carets`),
// on what `caretRect` and `caretAt` answer for every offset of a chapter.
//
// - Sides (#1826): without an affinity the caret of an offset stands at
//   the place of one of its two sides. Where a paragraph goes on in the
//   next column the offset that closes the column was answered with the
//   start of the next, a place neither side has.
// - Strays (#1827, #1829): an offset inside the source of a block stands
//   in a text of that block. A box (an exercise, a callout) holds the
//   offsets of its marks too: the line that opens it, the arrow of a pair
//   to join, the bar of a word bank. A block of text holds the marks that
//   print nothing at its two ends (`:index{…}`).
import { caretAt, caretRect, type VDTDocument } from 'postext';
import { caretBlocks, caretSpot } from 'postext/geometry';

const same = (a: ReturnType<typeof caretRect>, b: ReturnType<typeof caretRect>): boolean =>
  !!a && !!b && a.pageIndex === b.pageIndex && a.blockId === b.blockId && Math.abs(a.from.x - b.from.x) < 0.01 && Math.abs(a.from.y - b.from.y) < 0.01 && Math.abs(a.to.x - b.to.x) < 0.01 && Math.abs(a.to.y - b.to.y) < 0.01;

const around = (markdown: string, offset: number): string => `…${JSON.stringify(markdown.slice(Math.max(0, offset - 24), offset))}¦${JSON.stringify(markdown.slice(offset, offset + 24))}…`;

/** Where the body of a chapter begins: after its front matter. */
function bodyStart(markdown: string): number {
  const lines = markdown.split('\n');
  return lines[0] === '---' ? lines.slice(0, lines.indexOf('---', 1) + 1).join('\n').length + 1 : 0;
}

/** How many offsets of the body have a caret that is the place of
 *  neither of their sides. */
export function sideFaults(doc: VDTDocument, markdown: string): { sided: number; first?: string } {
  let sided = 0;
  let first: string | undefined;
  for (let offset = bodyStart(markdown); offset <= markdown.length; offset++) {
    const plain = caretRect(doc, offset);
    if (!plain || same(plain, caretRect(doc, offset, { affinity: 'downstream' })) || same(plain, caretRect(doc, offset, { affinity: 'upstream' }))) continue;
    sided++;
    first ??= `without an affinity the caret of ${offset} stands at neither of its sides (${plain.blockId}, page ${plain.pageIndex + 1}): ${around(markdown, offset)}`;
  }
  return { sided, ...(first ? { first } : {}) };
}

/** A block's id without the mark of a part set in a later column. */
const whole = (id: string): string => id.replace(/-cont-\d+$/, '');

/**
 * How many offsets inside the source of a box, or of a block of text, are
 * answered with a place outside it. A box counts when it holds text a
 * caret walks; the boxes inside it are asked on their own. A block of
 * text is asked whole, the parts it is set in over columns and pages
 * together.
 */
export function strayFaults(doc: VDTDocument, markdown: string): { held: number; stray: number; first?: string } {
  const walked = caretBlocks(doc).filter((b) => b.sourceChapter === undefined);
  let held = 0;
  let stray = 0;
  let first: string | undefined;
  const seen = new Set<string>();
  // Where each block is written, its parts together: a text a box draws
  // answers with the id of the box that draws it.
  const ranges = new Map<string, [number, number]>();
  for (const b of doc.blocks) {
    if (b.sourceStart === undefined || b.sourceEnd === undefined) continue;
    const at = ranges.get(whole(b.id));
    ranges.set(whole(b.id), at ? [Math.min(at[0], b.sourceStart), Math.max(at[1], b.sourceEnd)] : [b.sourceStart, b.sourceEnd]);
  }
  for (const box of doc.blocks) {
    if (box.type !== 'callout' || box.sourceChapter !== undefined) continue;
    const [start, end] = [box.sourceStart, box.sourceEnd];
    if (start === undefined || end === undefined || end <= start) continue;
    const id = whole(box.id);
    if (seen.has(id)) continue;
    seen.add(id);
    if (!walked.some((b) => b.sourceStart! >= start && b.sourceEnd! <= end)) continue;
    for (let offset = start; offset <= end; offset++) {
      const c = caretRect(doc, offset);
      if (!c) continue;
      held++;
      const at = ranges.get(whole(c.blockId));
      if (!at || (at[0] >= start && at[1] <= end)) continue;
      stray++;
      first ??= `offset ${offset} of the box ${id} is answered in ${c.blockId}: ${around(markdown, offset)}`;
    }
  }
  for (const block of walked) {
    const id = whole(block.id);
    if (seen.has(id)) continue;
    seen.add(id);
    // A text a box draws is no block of the document: its own range.
    const [start, end] = ranges.get(id) ?? [block.sourceStart!, block.sourceEnd!];
    for (let offset = start; offset <= end; offset++) {
      const c = caretRect(doc, offset);
      if (!c) continue;
      held++;
      const at = ranges.get(whole(c.blockId));
      // The block itself, a text written inside it, or one that holds the
      // offset too (the box that draws it, the block that begins there).
      if (!at || (at[0] >= start && at[1] <= end) || (at[0] <= offset && at[1] >= offset)) continue;
      stray++;
      first ??= `offset ${offset} of the block ${id} is answered in ${c.blockId}: ${around(markdown, offset)}`;
    }
  }
  return { held, stray, ...(first ? { first } : {}) };
}

/** Every offset of the body a block of text holds: how many clicks on
 *  its caret answer another one, and how many answer nothing. */
export function clickFaults(doc: VDTDocument, markdown: string, rtlBlocks: ReadonlySet<string>): { clicks: number; astray: number; unanswered: number; first?: string } {
  const from = bodyStart(markdown);
  const near = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.abs(a.x - b.x) < 0.01 && Math.abs(a.y - b.y) < 0.01;
  let clicks = 0;
  let astray = 0;
  let unanswered = 0;
  let first: string | undefined;
  // Right-to-left text is left out, as it is of the carets' order: the
  // letters of a joining script change width with their neighbours, and
  // a caret inside a word is not where a click between two letters falls.
  for (let offset = from; offset <= markdown.length; offset++) {
    // Only the offsets a block of text holds: one in the syntax between
    // two blocks, or in the front matter, is answered by the nearest text,
    // whose own offset a click there gives.
    if (!caretSpot(doc, offset)) continue;
    const c = caretRect(doc, offset);
    if (!c || rtlBlocks.has(c.blockId)) continue;
    clicks++;
    // The click is on the caret's middle, then a quarter of a pixel to
    // either side of it along the line: a caret at a line's end stands on
    // the edge of its block, where a point is neither in nor out.
    const length = Math.hypot(c.to.x - c.from.x, c.to.y - c.from.y) || 1;
    const along = { x: -(c.to.y - c.from.y) / length, y: (c.to.x - c.from.x) / length };
    let hit: ReturnType<typeof caretAt> = null;
    let found = false;
    for (const step of [0, 0.25, -0.25]) {
      const at = caretAt(doc, c.pageIndex, (c.from.x + c.to.x) / 2 + along.x * step, (c.from.y + c.to.y) / 2 + along.y * step);
      if (!at) continue;
      hit ??= at;
      const back = at.offset === offset ? c : caretRect(doc, at.offset, at.affinity ? { affinity: at.affinity } : undefined);
      if (back && back.pageIndex === c.pageIndex && near(back.from, c.from) && near(back.to, c.to)) {
        found = true;
        break;
      }
    }
    if (found) continue;
    if (!hit) {
      unanswered++;
      first ??= `a click on the caret of ${offset} answers nothing: …${JSON.stringify(markdown.slice(Math.max(0, offset - 20), offset + 20))}…`;
      continue;
    }
    astray++;
    first ??= `a click on the caret of ${offset} answers ${hit.offset}: …${JSON.stringify(markdown.slice(Math.max(0, offset - 20), offset + 20))}…`;
  }
  return { clicks, astray, unanswered, ...(first ? { first } : {}) };
}
