// The areas of the pages an edit laid out ahead changes, told apart
// (#1848): those that hold the same lines as the painting before at
// another place (a move: copied, not painted) and those to paint.
//
// Enter shifts every line after the caret down by a line, into the next
// column and the next page; a join shifts them up. Most of what changes
// on those pages is a line that stands somewhere else, with the same
// glyphs. A run of such lines is a move when everything that paints near
// it moves with it:
//
// - the lines are paired by their place in the source (moved by the
//   edit), and paint the same: the same line, block style and measure;
// - they stand one after the other in their column before and after the
//   edit, with nothing between them, and move by the same offset;
// - both columns are as wide, their painting is clipped where a plain
//   column's is (no design, caption or hung mark reaching past it), and
//   both pages have the same paper, no flow frame, no grid on screen;
// - nothing else of either page (a float, a note, a box, another column,
//   a running head) comes within a line of them.
//
// A move takes the lines inside the run: its first and last lines are
// painted, since what stands next to them may be another line now (the
// ink of a descender reaches the line under it). Where the run begins or
// ends its column in both places it is taken whole. Everything of a page
// that changed outside the moves is listed to paint.
import type { BoundingBox, VDTBlock, VDTColumn, VDTDocument, VDTLine, VDTPage } from '../vdt.js';
import { columnClipRect } from '../paint/columnClip.js';
import { columnRuleSegments, pageColumnRule } from '../paint/columnRule.js';
import { dimensionToPx } from '../units.js';
import { SOURCE_KEYS } from '../pipeline/build/passMade.js';
import { alike, near } from './alike.js';
import type { LayoutAheadPaint, SourceEdit } from './types.js';

/** Blocks whose lines alone paint them (with a bullet or a number on the
 *  first line, which is then not moved). */
const PLAIN: ReadonlySet<string> = new Set(['paragraph', 'heading', 'blockquote', 'listItem']);

/** Left out when two lines are compared for what they paint, at any depth:
 *  where they stand, and where they come from in the source. */
const LINE_PLACE: ReadonlySet<string> = new Set([...SOURCE_KEYS, 'bbox', 'baseline', 'measure', 'plainStart', 'plainEnd', 'unprinted']);

/** What a block gives the painting of its lines. */
const BLOCK_STYLE = ['type', 'fontString', 'boldFontString', 'italicFontString', 'boldItalicFontString', 'color', 'boldColor', 'italicColor', 'refColor', 'letterSpacing', 'textAlign'] as const;

/** Members of a page beside its columns that a painting reads, compared to
 *  tell whether anything outside the columns changed. */
const NOT_OUTSIDE: ReadonlySet<string> = new Set(['columns', 'index']);

/** A line of a column, or something else that stands between lines. */
interface Item {
  line?: VDTLine;
  block?: VDTBlock;
  /** May move: plain, and nothing else of the page near it. */
  free?: boolean;
}

/** A column of a page, read for moves. */
interface ColumnRead {
  column: VDTColumn;
  clip: BoundingBox;
  /** The clip is a plain column's: the column and 2pt each side. */
  plain: boolean;
  items: Item[];
}

/** A page, read for moves. */
interface PageRead {
  page: VDTPage;
  /** Lines may move to or from it. */
  movable: boolean;
  paper: string;
  columns: ColumnRead[];
}

/** Where a line stands. */
interface Spot {
  page: number;
  column: number;
  item: number;
}

const intersects = (a: BoundingBox, b: BoundingBox): boolean => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

const pad = (r: BoundingBox, d: number): BoundingBox => ({ x: r.x - d, y: r.y - d, width: r.width + 2 * d, height: r.height + 2 * d });

/** Whether `block` paints nothing but its lines. */
function plain(block: VDTBlock): boolean {
  return PLAIN.has(block.type) && !block.hidden && !block.designOverlay && !block.dropCap && !block.strikethroughText && !block.comic && !block.turn
    && !block.stripCaption && block.tocEntry === undefined && !block.tocPart && block.containerId === undefined && !block.callout && block.lines.length > 0;
}

/** Whether the line at `index` of a plain block paints only itself. */
function lineAlone(block: VDTBlock, index: number, line: VDTLine): boolean {
  if (index === 0 && (block.bulletText !== undefined || block.prefixText !== undefined || block.separatorText !== undefined || block.bulletBox !== undefined || block.bulletChip !== undefined || block.type === 'listItem')) return false;
  const h = line.bbox.height;
  // Marks that reach past the line by more than a line.
  if (line.markInk && (line.markInk.above > h || line.markInk.below > h)) return false;
  return h > 0;
}

/** What else of the page paints, where lines may not move near it. */
function obstacles(page: VDTPage): BoundingBox[] {
  const out: BoundingBox[] = [];
  for (const b of page.floats ?? []) out.push(pad(b.bbox, 4));
  for (const b of page.marginNotes) out.push(pad(b.bbox, 4));
  for (const a of page.footnoteAreas ?? []) out.push(pad(a.bbox, 4));
  // A slot paints its elements alone; one without a box of its own is
  // taken as the whole slot.
  for (const slot of [page.header, page.footer, page.openerBand]) {
    if (!slot) continue;
    for (const b of slot.blocks) out.push('bbox' in b && b.bbox ? (b.bbox as BoundingBox) : slot.bbox);
  }
  return out;
}

function readPage(doc: VDTDocument, page: VDTPage): PageRead {
  const config = doc.config;
  const movable = !page.flow && !page.composed && !page.comic && !page.dieCut && !page.lineNumbers && !page.lineNumberMarks?.length
    && !config.page.baselineGrid.enabled && !config.cjk?.grid?.show;
  const dpi = config.page.dpi;
  const overhang = dimensionToPx({ value: 2, unit: 'pt' }, dpi);
  const hanging = config.cjk?.hangingPunctuation !== 'none';
  const around = obstacles(page);
  const clips = page.columns.map((c) => columnClipRect(c, dpi, hanging));
  const columns = page.columns.map((column, ci): ColumnRead => {
    const clip = clips[ci]!;
    const plainClip = near(clip.x, column.bbox.x - overhang) && near(clip.width, column.bbox.width + 2 * overhang);
    const items: Item[] = [];
    const others = [...around, ...clips.filter((_, k) => k !== ci)];
    for (const block of column.blocks) {
      if (!plain(block)) {
        items.push({ block });
        // A block that paints more than lines: no line near it moves.
        const room = block.lines[0]?.bbox.height ?? 12;
        others.push(pad(block.bbox, room));
        continue;
      }
      block.lines.forEach((line, k) => items.push({ line, block, free: lineAlone(block, k, line) }));
    }
    if (movable && plainClip && (column.kind === undefined || column.kind === 'text') && column.band === undefined) {
      for (const item of items) {
        if (!item.free) continue;
        const { y, height } = item.line!.bbox;
        // The line and a line's room above and below it, across the clip.
        const reach = { x: clip.x, y: y - height, width: clip.width, height: 3 * height };
        if (others.some((o) => intersects(o, reach))) item.free = false;
      }
    } else for (const item of items) item.free = false;
    return { column, clip, plain: plainClip, items };
  });
  return { page, movable, paper: page.background ?? '', columns };
}

/** A line's place in the source after `edit`, or undefined when the
 *  edit cuts through it. */
function placeAfter(start: number | undefined, end: number | undefined, edit: SourceEdit | undefined): string | undefined {
  if (start === undefined || end === undefined) return undefined;
  if (!edit) return `${start}:${end}`;
  const delta = edit.text.length - (edit.end - edit.start);
  if (end <= edit.start) return `${start}:${end}`;
  if (start >= edit.end) return `${start + delta}:${end + delta}`;
  return undefined;
}

/** Whether two lines (each with its block) paint the same, wherever they stand. */
function paintSame(a: VDTLine, ab: VDTBlock, b: VDTLine, bb: VDTBlock): boolean {
  if (!near(a.bbox.width, b.bbox.width) || !near(a.bbox.height, b.bbox.height) || !near(a.baseline - a.bbox.y, b.baseline - b.bbox.y)) return false;
  if (!near(a.bbox.x - ab.bbox.x, b.bbox.x - bb.bbox.x) || !near(ab.bbox.width, bb.bbox.width)) return false;
  for (const key of BLOCK_STYLE) if (!alike(ab[key], bb[key])) return false;
  const ma = a.measure;
  const mb = b.measure;
  if (ma || mb) {
    if (!ma || !mb || !near(ma.x - a.bbox.x, mb.x - b.bbox.x) || !near(ma.width, mb.width) || ma.wrap !== mb.wrap) return false;
  }
  return alike(a, b, LINE_PLACE);
}

/** Whether the members of two pages outside their columns paint the same,
 *  and their columns stand where they stood. A column's foot follows its
 *  text: it paints nothing of its own but the rule beside it. */
function outsideSame(a: VDTPage, b: VDTPage, doc: VDTDocument): boolean {
  if (a.columns.length !== b.columns.length) return false;
  for (let i = 0; i < a.columns.length; i++) {
    const p = a.columns[i]!.bbox;
    const q = b.columns[i]!.bbox;
    if (!near(p.x, q.x) || !near(p.y, q.y) || !near(p.width, q.width)) return false;
  }
  const rule = pageColumnRule(b, doc);
  if (rule.enabled && b.columns.length > 1 && !alike(columnRuleSegments(a.columns, a.footnoteAreas), columnRuleSegments(b.columns, b.footnoteAreas))) return false;
  const x = a as unknown as Record<string, unknown>;
  const y = b as unknown as Record<string, unknown>;
  for (const key of new Set([...Object.keys(x), ...Object.keys(y)])) {
    if (NOT_OUTSIDE.has(key)) continue;
    if (!alike(x[key], y[key], SOURCE_KEYS)) return false;
  }
  return true;
}

const bound = (a: BoundingBox, b: BoundingBox): BoundingBox => {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, width: Math.max(a.x + a.width, b.x + b.width) - x, height: Math.max(a.y + a.height, b.y + b.height) - y };
};

/** `base` less `holes`, as rectangles: cut in bands at the holes' top and
 *  bottom edges, each band less the holes across it, bands of the same
 *  span joined. */
export function subtract(base: BoundingBox, holes: readonly BoundingBox[]): BoundingBox[] {
  const inside = holes.filter((h) => intersects(h, base));
  if (inside.length === 0) return [base];
  const bottom = base.y + base.height;
  const edges = [...new Set([base.y, bottom, ...inside.flatMap((h) => [h.y, h.y + h.height])])].filter((e) => e >= base.y && e <= bottom).sort((a, b) => a - b);
  const out: BoundingBox[] = [];
  const open = new Map<string, BoundingBox>();
  for (let k = 0; k + 1 < edges.length; k++) {
    const y0 = edges[k]!;
    const y1 = edges[k + 1]!;
    if (y1 - y0 <= 0) continue;
    const across = inside.filter((h) => h.y <= y0 && h.y + h.height >= y1).map((h) => [Math.max(base.x, h.x), Math.min(base.x + base.width, h.x + h.width)] as const).sort((a, b) => a[0] - b[0]);
    const spans: [number, number][] = [];
    let x = base.x;
    for (const [h0, h1] of across) {
      if (h0 > x) spans.push([x, h0]);
      x = Math.max(x, h1);
    }
    if (x < base.x + base.width) spans.push([x, base.x + base.width]);
    const now = new Map<string, BoundingBox>();
    for (const [s0, s1] of spans) {
      const key = `${s0}:${s1}`;
      const going = open.get(key);
      if (going && near(going.y + going.height, y0)) {
        going.height = y1 - going.y;
        now.set(key, going);
      } else {
        const rect = { x: s0, y: y0, width: s1 - s0, height: y1 - y0 };
        out.push(rect);
        now.set(key, rect);
      }
    }
    open.clear();
    for (const [key, rect] of now) open.set(key, rect);
  }
  return out;
}

/** The lines of the pages before, by their place in the source after the edit. */
function indexOf(reads: Map<number, PageRead>): Map<string, Spot> {
  const index = new Map<string, Spot>();
  for (const [p, read] of reads) {
    read.columns.forEach((c, ci) => c.items.forEach((item, k) => {
      if (!item.free) return;
      const key = `${item.line!.sourceStart}:${item.line!.sourceEnd}`;
      if (index.has(key)) index.set(key, { page: -1, column: -1, item: -1 });
      else index.set(key, { page: p, column: ci, item: k });
    }));
  }
  return index;
}

/** A run of lines that move together. */
interface Run {
  from: number;
  to: number;
  source: Spot;
  dx: number;
  dy: number;
}

/**
 * The paint areas of page `pageIndex` of `after`, laid out from the text
 * after `edit`, against the painting of `before`: moves (`from`) and the
 * areas to paint. `reads` holds the pages read so far.
 */
function pageAreas(before: VDTDocument, after: VDTDocument, pageIndex: number, edit: SourceEdit | undefined, cache: Reads): LayoutAheadPaint[] {
  const page = after.pages[pageIndex]!;
  const was = before.pages[pageIndex];
  const whole: LayoutAheadPaint[] = [{ pageIndex, box: { x: 0, y: 0, width: page.width, height: page.height } }];
  if (!was || was.width !== page.width || was.height !== page.height) return whole;
  const now = readPage(after, page);
  const then = cache.before(pageIndex);
  if (!now.movable || !then?.movable) return whole;
  const index = cache.index(pageIndex);
  const out: LayoutAheadPaint[] = [];
  const holes: BoundingBox[] = [];
  const bases: BoundingBox[] = [];
  const outside = outsideSame(was, page, after);

  now.columns.forEach((col, ci) => {
    const old = then.columns[ci];
    if (outside && old && col.items.length === old.items.length && col.items.every((item, k) => item.line === old.items[k]!.line && item.block === old.items[k]!.block)) return;
    const base = old ? bound(col.clip, old.clip) : col.clip;
    if (!col.plain || (old && (!near(col.clip.x, old.clip.x) || !near(col.clip.width, old.clip.width)))) {
      bases.push(base);
      return;
    }
    // Runs of lines that come from one column, one after the other, by one offset.
    const runs: Run[] = [];
    col.items.forEach((item, k) => {
      if (!item.free) return;
      const key = placeAfter(item.line!.sourceStart, item.line!.sourceEnd, undefined);
      const spot = key !== undefined ? index.get(key) : undefined;
      if (!spot || spot.page < 0) return;
      const source = cache.before(spot.page)!;
      if (source.paper !== now.paper) return;
      const sourceCol = source.columns[spot.column]!;
      const was = sourceCol.items[spot.item]!;
      if (!near(sourceCol.clip.width, col.clip.width) || !near(sourceCol.clip.x - sourceCol.column.bbox.x, col.clip.x - col.column.bbox.x)) return;
      if (!paintSame(was.line!, was.block!, item.line!, item.block!)) return;
      const dx = item.line!.bbox.x - was.line!.bbox.x;
      const dy = item.line!.bbox.y - was.line!.bbox.y;
      const last = runs[runs.length - 1];
      if (last && last.to === k - 1 && last.source.page === spot.page && last.source.column === spot.column
        && last.source.item + (k - last.from) === spot.item && near(last.dx, dx) && near(last.dy, dy)) {
        last.to = k;
        return;
      }
      runs.push({ from: k, to: k, source: spot, dx, dy });
    });
    // A column whose lines all stand where they stood paints nothing new.
    const only = runs[0];
    if (outside && old && runs.length === 1 && only!.source.page === pageIndex && only!.source.column === ci && near(only!.dx, 0) && near(only!.dy, 0)
      && only!.from === 0 && only!.source.item === 0 && only!.to === col.items.length - 1 && old.items.length === col.items.length) return;
    bases.push(base);
    for (const run of runs) {
      const sourceCol = cache.before(run.source.page)!.columns[run.source.column]!;
      const sourceEnd = run.source.item + (run.to - run.from);
      // Whole at an end it shares with its column in both places.
      const head = run.from === 0 && run.source.item === 0 ? run.from : run.from + 1;
      const tail = run.to === col.items.length - 1 && sourceEnd === sourceCol.items.length - 1 ? run.to : run.to - 1;
      if (tail < head) continue;
      const top = col.items[head]!.line!.bbox.y;
      const lastLine = col.items[tail]!.line!.bbox;
      const box = { x: col.clip.x, y: top, width: col.clip.width, height: lastLine.y + lastLine.height - top };
      if (box.height <= 0) continue;
      holes.push(box);
      const still = run.source.page === pageIndex && near(run.dx, 0) && near(run.dy, 0);
      if (!still) out.push({ pageIndex, box, from: { pageIndex: run.source.page, x: box.x - run.dx, y: box.y - run.dy } });
    }
  });
  const areas = outside ? bases.flatMap((b) => subtract(b, holes)) : subtract(whole[0]!.box, holes);
  for (const box of areas) if (box.width > 0 && box.height > 0) out.push({ pageIndex, box });
  return out;
}

/** The pages of `before` read once, and their lines by place. */
class Reads {
  private readonly read = new Map<number, PageRead>();
  private readonly lines = new Map<number, Map<string, Spot>>();

  constructor(private readonly doc: VDTDocument, private readonly edit: SourceEdit | undefined) {}

  before(pageIndex: number): PageRead | undefined {
    let read = this.read.get(pageIndex);
    if (read) return read;
    const page = this.doc.pages[pageIndex];
    if (!page) return undefined;
    read = readPage(this.doc, page);
    this.read.set(pageIndex, read);
    return read;
  }

  /** The lines of the page before and of its neighbours, keyed by their
   *  place in the source after the edit. */
  index(pageIndex: number): Map<string, Spot> {
    let found = this.lines.get(pageIndex);
    if (found) return found;
    const reads = new Map<number, PageRead>();
    for (let p = pageIndex - 1; p <= pageIndex + 1; p++) {
      const read = this.before(p);
      if (read?.movable) reads.set(p, read);
    }
    found = new Map();
    for (const [key, spot] of indexOf(reads)) {
      const [s, e] = key.split(':').map(Number);
      const moved = placeAfter(s, e, this.edit);
      if (moved === undefined) continue;
      if (found.has(moved)) found.set(moved, { page: -1, column: -1, item: -1 });
      else found.set(moved, spot);
    }
    this.lines.set(pageIndex, found);
    return found;
  }
}

/**
 * The areas of `pages` of `after` (laid out from the text after `edit`) to
 * paint over a painting of `before`: moves, where a page holds lines of
 * the painting before at another place, and the rest to paint. A page
 * read whole when its lines cannot be told apart.
 */
export function pagesAreas(before: VDTDocument, after: VDTDocument, pages: Iterable<number>, edit?: SourceEdit): LayoutAheadPaint[] {
  const cache = new Reads(before, edit);
  const out: LayoutAheadPaint[] = [];
  for (const pageIndex of pages) out.push(...pageAreas(before, after, pageIndex, edit, cache));
  return out;
}
