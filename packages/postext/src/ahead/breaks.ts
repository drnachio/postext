// Enter, and the key that joins two paragraphs, laid out ahead of the
// build (#1843).
//
// A letter leaves its paragraph on its lines (`layoutAhead.ts`). Enter cuts
// a paragraph in two and the join makes one of two: the paragraphs it
// touches are laid out again, and everything after them in their column
// moves down or up by what they gained or lost. That is the layout when
// the column still holds all of it and nothing else of the page reads its
// height:
//
// - the run of paragraphs the edit touches stands whole in one column of a
//   page of flowing text (no box, no float, no note, no number in the
//   margin) and is laid out alone as a slice of the text, before the edit
//   as the document has it and after it;
// - what follows in the column is text, and moves down by no more than the
//   room left under it: the column breaks where it did (with less room
//   nothing more fits in it). It moves up only in the last column of the
//   chapter: anywhere else what the next column holds may come back;
// - the run does not open its column (grown, it may now be cut so as to
//   begin in the column before), and holds no list item (an item more or
//   fewer numbers the whole list again);
// - column balancing has nothing to offer the column, before the edit or
//   after it.
//
// Where the edit changes more than its column, the chapter is built whole
// on the page's thread when that build fits the time a host gives it
// (`LayoutAheadOptions.budget`, in `whole.ts`): what the worker will give,
// sooner.
//
// Every block after the edit takes the number the build gives it (one more
// after Enter, one fewer after a join), and every place in the source
// after the edit moves by its length. Anything else waits for the build
// (`pages`: the lines after the edit would cross a column or a page).
import type { LayoutContinuation, PostextConfig, PostextContent } from '../types.js';
import type { BoundingBox, VDTBlock, VDTDocument, VDTPage } from '../vdt.js';
import { flowRectToPage } from '../vdt.js';
import { buildDocument } from '../pipeline/index.js';
import { collectColumnGaps } from '../pipeline/columns/columnBalancing/columnGaps.js';
import { idAfter, type Renumber } from '../pipeline/build/passRenumber.js';
import { SOURCE_KEYS } from '../pipeline/build/passMade.js';
import type { MeasurementCache } from '../measure/index.js';
import { alike, near } from './alike.js';
import { withPlacesMoved } from './places.js';
import { CONTINUED, PLACE_OF_BLOCK, TEXT, partsFrom, refuse, sameSet, type Paragraph, type Slice } from './layoutAhead.js';
import type { LayoutAheadRefusal, LayoutAheadResult, SourceEdit } from './types.js';

/** What the layout ahead of a letter lends this one. */
export interface BreakDeps {
  content: Omit<PostextContent, 'markdown'>;
  /** The configuration slices are laid out with. */
  config: PostextConfig;
  cache: MeasurementCache;
  front: () => string;
  sliceFor: (markdown: string, body: number, paragraph: Paragraph) => Slice | undefined;
}

/** Blocks that move with the column when what is before them grows. */
const MOVES: ReadonlySet<string> = new Set(['paragraph', 'listItem', 'blockquote', 'heading']);

/** Members of a block that hold a place across the page, and of a line. */
const Y_KEYS = ['bulletY', 'bulletBaselineY'] as const;
const X_KEYS = ['separatorX', 'prefixX'] as const;

/** `block` moved by `dx`, `dy` on its page. */
function shifted(block: VDTBlock, dx: number, dy: number): VDTBlock {
  if (dx === 0 && dy === 0) return { ...block };
  const out: VDTBlock = {
    ...block,
    bbox: { ...block.bbox, x: block.bbox.x + dx, y: block.bbox.y + dy },
    lines: block.lines.map((line) => ({ ...line, bbox: { ...line.bbox, x: line.bbox.x + dx, y: line.bbox.y + dy }, baseline: line.baseline + dy })),
  };
  const o = out as unknown as Record<string, unknown>;
  for (const key of Y_KEYS) if (typeof o[key] === 'number') o[key] = (o[key] as number) + dy;
  for (const key of X_KEYS) if (typeof o[key] === 'number') o[key] = (o[key] as number) + dx;
  return out;
}

/** The number in a block's name (`block-12` → 12). */
const idNumber = (id: string): number | undefined => {
  const found = /^block-(\d+)$/.exec(id);
  return found ? Number(found[1]) : undefined;
};

/** Members that name a block by its name, beside those the pass names. */
const NAMES: ReadonlySet<string> = new Set(['id', 'childIds', 'resourceId', 'containerId', 'calloutPath', 'blockId']);

/** `value` with every block number at or after the edit's tail told as it
 *  is now; copied down to what changes, the rest shared. `stale.found`: a
 *  number of a block the edit changed is held by something it did not
 *  make (a figure called from the paragraph cut in two), which only the
 *  build tells. */
function renumbered<T>(value: T, r: Renumber, memo: Map<object, unknown>, stale: { found: boolean }, named = false): T {
  if (typeof value !== 'object' || value === null) return value;
  const done = memo.get(value);
  if (done !== undefined) return done as T;
  memo.set(value, value);
  let out: unknown;
  if (Array.isArray(value)) {
    let copy: unknown[] | undefined;
    for (let i = 0; i < value.length; i++) {
      const item: unknown = value[i];
      let now: unknown = item;
      if (typeof item === 'string') {
        if (named) now = idAfter(item, r) ?? ((stale.found = true), item);
      } else now = renumbered(item, r, memo, stale, named);
      if (now !== item) (copy ??= value.slice())[i] = now;
    }
    out = copy ?? value;
  } else {
    const object = value as Record<string, unknown>;
    let copy: Record<string, unknown> | undefined;
    for (const key in object) {
      if (key === 'segments' || SOURCE_KEYS.has(key)) continue;
      const member = object[key];
      let now: unknown = member;
      if (typeof member === 'string') {
        if (NAMES.has(key)) now = idAfter(member, r) ?? ((stale.found = true), member);
      } else if (typeof member === 'number') {
        if (key === 'contentIndex' && member >= r.cut) {
          if (member < r.tail) stale.found = true;
          else now = member + r.shift;
        }
      } else now = renumbered(member, r, memo, stale, NAMES.has(key));
      if (now !== member) (copy ??= { ...object })[key] = now;
    }
    out = copy ?? value;
  }
  memo.set(value, out);
  return out as T;
}

/** The index in `doc.blocks` of the text block that holds `at`, as a
 *  whole block (no column cuts it). */
function holding(doc: VDTDocument, at: number): number | undefined {
  for (let i = 0; i < doc.blocks.length; i++) {
    const block = doc.blocks[i]!;
    if (!TEXT.has(block.type) || block.sourceStart === undefined || block.sourceEnd === undefined || block.contentIndex === undefined) continue;
    if (block.sourceStart <= at && at <= block.sourceEnd) return i;
  }
  return undefined;
}

/** A slice laid out alone: its blocks from the first that begins at
 *  `start`, and the kinds of those before. */
interface Run {
  blocks: VDTBlock[];
  before: string;
}

function laidRun(deps: BreakDeps, markdown: string, head: string, from: number, start: number, to: number, carried: LayoutContinuation | undefined): Run | undefined {
  const content = { ...deps.content, ...(carried ? { continuation: carried } : {}), markdown: `${head}${markdown.slice(from, to)}\n` };
  const doc = buildDocument(content, deps.config, deps.cache);
  const at = head.length + start - from;
  const i = doc.blocks.findIndex((b) => b.sourceStart === at && TEXT.has(b.type));
  if (i < 0) return undefined;
  return { blocks: doc.blocks.slice(i), before: doc.blocks.slice(0, i).map((b) => b.type).join(',') };
}

/** The area of a column from `top` down, with room for what a glyph
 *  takes past it. */
function columnBox(page: VDTPage, column: VDTPage['columns'][number], top: number, pad: number): BoundingBox {
  const { x, width } = column.bbox;
  const bottom = column.bbox.y + column.bbox.height;
  return flowRectToPage(page, { x: x - pad, y: top - pad, width: width + 2 * pad, height: bottom - top + 2 * pad });
}

/** The blocks an edit that makes or takes a paragraph touches, standing
 *  whole one after the other in one column of the flow, and where. */
interface Touched {
  run: VDTBlock[];
  page: VDTPage;
  column: VDTPage['columns'][number];
  /** The run's place among the column's blocks. */
  at: number;
}

/** What `edit` touches, or why it is not laid out in its column: read
 *  from the document alone, nothing laid out. */
function touched(document: VDTDocument, edit: SourceEdit): Touched | LayoutAheadRefusal {
  const i1 = holding(document, edit.start);
  const i2 = holding(document, edit.end);
  if (i1 === undefined || i2 === undefined || i2 < i1) return 'paragraph';
  const run = document.blocks.slice(i1, i2 + 1);
  const first = run[0]!;
  const page = document.pages[first.pageIndex];
  if (!page || page.composed || page.comic) return 'paragraph';
  const column = page.columns[first.columnIndex];
  if (!column || (column.kind !== undefined && column.kind !== 'text')) return 'paragraph';
  const at = column.blocks.indexOf(first);
  if (at < 0) return 'paragraph';
  for (let k = 0; k < run.length; k++) {
    const block = run[k]!;
    // Whole, in the column, one after the other.
    if (!TEXT.has(block.type) || block.turn || block.containerId !== undefined || CONTINUED.test(block.id) || partsFrom(document, i1 + k).length !== 1) return 'paragraph';
    if (column.blocks[at + k] !== block || block.contentIndex !== first.contentIndex! + k) return 'paragraph';
    if (block.balancing?.extraLines || block.balancing?.tracking) return 'lever';
  }
  // Nothing on the page reads where a line of the column stands.
  if (page.floats?.length || page.marginNotes.length || page.footnoteAreas?.length || page.lineNumbers || page.lineNumberMarks?.length || column.band !== undefined) return 'pages';
  const after = column.blocks.slice(at + run.length);
  if (after.some((b) => !MOVES.has(b.type) || b.containerId !== undefined || b.turn)) return 'pages';
  // At the head of a column, the run may come out cut so as to begin in
  // the column before (a paragraph that grew past what keeps it whole).
  if (at === 0 && document.blocks.indexOf(first) > 0) return 'pages';
  return { run, page, column, at };
}

/** Whether anything is laid out after the column of `block`. */
function laterThan(document: VDTDocument, page: VDTPage, block: VDTBlock): boolean {
  for (let c = block.columnIndex + 1; c < page.columns.length; c++) if (page.columns[c]!.blocks.length > 0) return true;
  for (let p = block.pageIndex + 1; p < document.pages.length; p++) {
    const other = document.pages[p]!;
    if (other.columns.some((c) => c.blocks.length > 0) || other.floats?.length) return true;
  }
  return false;
}

/**
 * Whether `edit` may be laid out in its column, read from the document
 * without laying anything out: what it touches stands whole in one column,
 * Enter finds room there for a line more, and a join leaves nothing after
 * the column to come back. A key that may not is not worth the slices
 * `layOutBreak` lays out when no whole build follows it.
 */
export function mayStayInColumn(document: VDTDocument, markdown: string, edit: SourceEdit): boolean {
  const found = touched(document, edit);
  if (typeof found === 'string') return false;
  const { run, page, column } = found;
  const adds = edit.text.includes('\n');
  const takes = markdown.slice(edit.start, edit.end).includes('\n');
  if (adds && !takes) {
    const line = run[0]!.lines[0];
    return line !== undefined && column.availableHeight + 1e-6 >= line.bbox.height;
  }
  return !(takes && !adds && laterThan(document, page, run[0]!));
}

/**
 * `document`, laid out from `markdown`, after `edit`, an edit that makes a
 * paragraph or takes one (it puts a line feed in or takes one out), when
 * only the column it is in changes.
 */
export function layOutBreak(deps: BreakDeps, document: VDTDocument, markdown: string, body: number, edit: SourceEdit): LayoutAheadResult {
  const { start, end, text } = edit;
  const found = touched(document, edit);
  if (typeof found === 'string') return refuse(found);
  const { run, page, column, at } = found;
  const first = run[0]!;
  const last = run[run.length - 1]!;

  const paragraph: Paragraph = { parts: [first], start: first.sourceStart!, end: last.sourceEnd! };
  const slice = deps.sliceFor(markdown, body, paragraph);
  if (!slice) return refuse('alone');
  const { from } = slice;
  const head = deps.front() + slice.fences;
  const shift = from - head.length;

  // The run as it was, alone: the blocks the document has.
  const was = laidRun(deps, markdown, head, from, paragraph.start, paragraph.end, slice.carried);
  if (!was || was.blocks.length !== run.length) return refuse('alone');
  const w0 = was.blocks[0]!;
  for (let k = 0; k < run.length; k++) {
    const a = was.blocks[k]!;
    const b = run[k]!;
    if (a.lines.length !== b.lines.length || !alike(a, b, PLACE_OF_BLOCK)) return refuse('alone');
    if (!near(a.bbox.y - w0.bbox.y, b.bbox.y - first.bbox.y) || !near(a.bbox.x - w0.bbox.x, b.bbox.x - first.bbox.x) || !near(a.bbox.height, b.bbox.height) || !near(a.bbox.width, b.bbox.width)) return refuse('alone');
    for (let l = 0; l < a.lines.length; l++) {
      const la = a.lines[l]!;
      const lb = b.lines[l]!;
      if (!sameSet(la, a.bbox.x, lb, b.bbox.x) || !near(la.bbox.y - a.bbox.y, lb.bbox.y - b.bbox.y) || la.sourceStart! + shift !== lb.sourceStart || la.sourceEnd! + shift !== lb.sourceEnd) return refuse('alone');
    }
  }

  // After the edit.
  const delta = text.length - (end - start);
  const next = markdown.slice(0, start) + text + markdown.slice(end);
  const now = laidRun(deps, next, head, from, paragraph.start, paragraph.end + delta, slice.carried);
  if (!now || now.before !== was.before || now.blocks.length === 0) return refuse('structure');
  const n0 = now.blocks[0]!;
  if (!near(n0.bbox.y, w0.bbox.y)) return refuse('structure');
  // An item more or fewer numbers a list again and may widen its markers:
  // every item of it changes.
  if (run.some((block) => block.type === 'listItem') || now.blocks.some((block) => block.type === 'listItem')) return refuse('structure');
  for (const block of now.blocks) {
    if (!TEXT.has(block.type) || block.containerId !== undefined || CONTINUED.test(block.id) || block.pageIndex !== n0.pageIndex || block.columnIndex !== n0.columnIndex || block.lines.length === 0) return refuse('structure');
  }
  const bottom = (blocks: readonly VDTBlock[]): number => blocks[blocks.length - 1]!.bbox.y + blocks[blocks.length - 1]!.bbox.height;
  const dy = (bottom(now.blocks) - n0.bbox.y) - (bottom(was.blocks) - w0.bbox.y);

  // The column still holds it all, and breaks where it did.
  if (dy > column.availableHeight + 1e-6) return refuse('pages');
  if (dy < -1e-6 && laterThan(document, page, first)) return refuse('pages');

  // The blocks of now, numbered as the build numbers them.
  const firstId = idNumber(first.id);
  const lastId = idNumber(last.id);
  if (firstId === undefined || lastId === undefined || lastId - firstId !== run.length - 1) return refuse('paragraph');
  const grow = now.blocks.length - run.length;
  const r: Renumber = { cut: first.contentIndex!, tail: first.contentIndex! + run.length, shift: grow, idCut: firstId, idTail: lastId + 1, idShift: grow };
  const dx = first.bbox.x - n0.bbox.x;
  const dy0 = first.bbox.y - n0.bbox.y;
  const made = now.blocks.map((block, k): VDTBlock => {
    const placed = withPlacesMoved(shifted(block, dx, dy0), 0, shift, new Map());
    return { ...placed, id: `block-${firstId + k}`, contentIndex: first.contentIndex! + k, pageIndex: first.pageIndex, columnIndex: first.columnIndex };
  });

  // Column balancing offers this column nothing, before or after.
  const balancing = document.config?.headings?.balancing;
  const balances = balancing?.enabled === true;

  // The document after: places after the edit moved, the run replaced,
  // what follows in the column moved by `dy`, the numbers after it told.
  const memo = new Map<object, unknown>();
  const GONE = {};
  memo.set(first, made[0]);
  for (let k = 1; k < run.length; k++) memo.set(run[k]!, GONE);
  for (const block of column.blocks.slice(at + run.length)) memo.set(block, withPlacesMoved(shifted(block, 0, dy), end, delta, new Map()));
  const moved = withPlacesMoved(document, end, delta, memo);
  const splice = (list: VDTBlock[]): VDTBlock[] => list.flatMap((b) => (b === made[0] ? made : b === (GONE as VDTBlock) ? [] : [b]));
  const kept = new Map<object, unknown>();
  for (const block of made) kept.set(block, block);
  const pages = moved.pages.map((p, index) => {
    if (index !== first.pageIndex) return p;
    const columns = p.columns.map((c, ci) => (ci === first.columnIndex ? { ...c, blocks: splice(c.blocks), availableHeight: c.availableHeight - dy } : c));
    return { ...p, columns };
  });
  const stale = { found: false };
  const result = renumbered({ ...moved, pages, blocks: splice(moved.blocks) }, r, kept, stale);
  if (stale.found) return refuse('pages');
  if (balances && (leversBefore(document, first.pageIndex) || offered(document, first.pageIndex) || offered(result, first.pageIndex))) return refuse('lever');

  const top = Math.min(first.bbox.y, made[0]!.bbox.y);
  const pad = first.lines[0]?.bbox.height ?? 0;
  return { document: result, markdown: next, paint: [{ pageIndex: first.pageIndex, box: columnBox(page, column, top, pad) }] };
}

/** Column balancing would offer a column of the page a line. */
function offered(doc: VDTDocument, pageIndex: number): boolean {
  return collectColumnGaps(doc, NO_PAGES).some((g) => g.pageIndex === pageIndex && g.gapLines > 0);
}

const NO_PAGES: ReadonlySet<number> = new Set();

/** A lever was used on the page or on one before it. */
function leversBefore(doc: VDTDocument, pageIndex: number): boolean {
  for (let p = 0; p <= pageIndex; p++) {
    const page = doc.pages[p]!;
    if (page.floats?.some((b) => b.balancing) || page.columns.some((c) => c.blocks.some((b) => b.balancing))) return true;
  }
  return false;
}
