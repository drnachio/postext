// The edited paragraph, laid out ahead of the build (#1792).
//
// Nearly every keystroke changes one paragraph and leaves its line count
// as it was: the rest of the page is the same. A host that waits for the
// layout worker shows the letter tens of milliseconds after the key; this
// lays the one paragraph out again, here and now, and gives back the
// document with its new lines.
//
// The paragraph is not measured by a second set of rules. A slice of the
// Markdown (the block before it, for what that decides of its first line,
// and the paragraph) goes through the same build as a chapter, and two
// things are asked of the result:
//
// - the slice as it was before the edit gives the lines the document has
//   (same breaks, same widths, same marks): the paragraph can be laid out
//   alone. One that wraps a picture or prints a number the rest of the
//   chapter decides cannot, and is refused; one on a composed page is
//   refused before the slice is built;
// - the slice after the edit gives as many lines, as tall: nothing else on
//   the page moves, and the new lines take the places of the old ones.
//
// A paragraph a balancing lever set a line longer or shorter (#1824) is
// laid out alone with the same lever, and must come out with the line it
// gained or lost, before the edit and after it. A paragraph with no lever,
// where the build may ask a line of it, must answer after the edit as it
// did before (`linesAsked`): the key that lets it take the line, or no
// longer take it, is the key on which the build moves a lever.
//
// Anything else waits for the build, which is the layout in every case.
import type { LayoutContinuation, PostextConfig, PostextContent } from '../types.js';
import type { BoundingBox, VDTBlock, VDTDocument, VDTLine, VDTPage } from '../vdt.js';
import { flowRectToPage } from '../vdt.js';
import { buildDocument, continuationAfter } from '../pipeline/index.js';
import { withLooseParagraphs, withLooseProbe } from '../pipeline/build/passHelpers.js';
import { collectColumnGaps } from '../pipeline/columns/columnBalancing/columnGaps.js';
import { createMeasurementCache, type MeasurementCache } from '../measure/index.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import { parseMarkdown } from '../parse/index.js';
import { alike, near } from './alike.js';
import { withPlacesMoved } from './places.js';
import { layOutBreak, type BreakDeps } from './breaks.js';
import type { LayoutAhead, LayoutAheadOptions, LayoutAheadPaint, LayoutAheadRefusal, LayoutAheadResult, SourceEdit } from './types.js';

export const TEXT: ReadonlySet<string> = new Set(['paragraph', 'listItem', 'blockquote']);

/** What says where a block stands, or which block of its document it is:
 *  kept from the document's own block, and left out when a block laid out
 *  alone is compared with it. */
export const PLACE_OF_BLOCK: ReadonlySet<string> = new Set([
  'id', 'bbox', 'lines', 'pageIndex', 'columnIndex', 'contentIndex', 'containerId', 'calloutPath', 'balancing', 'dirty', 'snappedToGrid', 'regainsGrid',
  'sourceStart', 'sourceEnd', 'sourceMap', 'bulletOffsetX', 'bulletY', 'bulletBaselineY', 'separatorX', 'prefixX',
]);

/** What the text itself decides of its blocks: a paragraph whose last
 *  line is a runt is tracked to take it up (#733), one that is not is not.
 *  Every block of the paragraph has the same. */
const SET_BY_TEXT = ['letterSpacing', 'runtFix'] as const;
const PLACE_OR_TEXT: ReadonlySet<string> = new Set([...PLACE_OF_BLOCK, ...SET_BY_TEXT]);

/** What a line holds apart from its place. */
export const PLACE_OF_LINE: ReadonlySet<string> = new Set(['bbox', 'baseline', 'sourceStart', 'sourceEnd']);

/** A paragraph as a document holds it: one block, or one per column it
 *  runs through. */
export interface Paragraph {
  parts: VDTBlock[];
  start: number;
  end: number;
}

/** A slice laid out alone: the lines of its last paragraph, each with the
 *  left edge of its block, and that paragraph's first block. */
interface Alone {
  key: string;
  first: VDTBlock;
  lines: { line: VDTLine; x: number }[];
  /** The kinds of the blocks before the paragraph. */
  before: string;
  carried: LayoutContinuation | undefined;
  /** Whether the paragraph takes the line a lever may ask of it, by the
   *  ask (`linesAsked`): learnt in the same layout (#1842). */
  took: ReadonlyMap<number, boolean>;
}

/** The line a balancing lever gave a paragraph or took from it
 *  (`VDTBalancing.extraLines`), and whether it took it with no tracking. */
interface Lever {
  lines: number;
  untracked: boolean;
}

/** The lever of `part`'s paragraph and of `other`'s is the same one. */
const sameLever = (part: VDTBlock, other: VDTBlock): boolean =>
  part.balancing?.extraLines === other.balancing?.extraLines && near(part.balancing?.tracking ?? 0, other.balancing?.tracking ?? 0);

export const refuse = (refused: LayoutAheadRefusal): LayoutAheadResult => ({ document: null, refused });

/**
 * The lines the build may ask of `part`, a paragraph no lever was used on
 * (#1824): one more (1), and one fewer (-1) with `fillShortColumns`; none
 * where no lever asks.
 *
 * Column balancing offers a line to the paragraphs that stand whole in a
 * column that ends short, and keeps it on the first that takes it
 * (`proposeBalanceLines`, `measureLooseParagraph`). All it reads of a
 * paragraph is how many lines it has, as it is and with the line asked of
 * it. A key that leaves it on its lines changes the first of those for no
 * pass; where the second is the same too, every pass of the build decides
 * as it did, and the levers stay where they were. Where it is not (the
 * paragraph can take the line now, or no longer can), the build may bring
 * the lever here or take it elsewhere, which a paragraph laid out alone
 * does not tell: the caller asks both and waits for the build when they
 * differ.
 *
 * A column was offered levers if it ends short with this paragraph among
 * those it offers the line to (`collectColumnGaps`), or if a lever was
 * used on its page or on a page before it: what closed the column's gap
 * may be a line an earlier column passed on. A box moved down into the
 * room under its foot where it closes a column (`trailingCallout`) is not
 * one: it passes no line on, and a column whose box takes its room offers
 * its paragraphs no line (`takeBoxRoom` comes before them in either
 * `closingBox` order). Nor is one in a column after the paragraph's on
 * its page, where the columns share nothing but the page (no float, no
 * band cut level, no box across them): a later column passes no line
 * back. #1842: a box closing the chapter's last page had every paragraph
 * of the chapter asked, on every key, and a heading set lower in the
 * column beside, every paragraph of the column before it.
 */
function linesAsked(document: VDTDocument, part: VDTBlock): readonly number[] {
  const balancing = document.config?.headings?.balancing;
  if (!balancing?.enabled || !balancing.looseParagraphs || !document.config.bodyText?.optimalLineBreaking) return NO_LINES;
  if (part.type !== 'paragraph' || part.containerId !== undefined || part.lines.length < 2) return NO_LINES;
  if (!document.pages[part.pageIndex]?.columns[part.columnIndex]?.blocks.includes(part)) return NO_LINES;
  const asked = balancing.fillShortColumns ? LONGER_OR_SHORTER : LONGER;
  for (let p = 0; p <= part.pageIndex; p++) {
    const page = document.pages[p]!;
    const last = p === part.pageIndex && columnsApart(page) ? part.columnIndex : Infinity;
    if (page.floats?.some(levelled) || page.columns.some((c, i) => i <= last && c.blocks.some(levelled))) return asked;
  }
  const gap = collectColumnGaps(document, NO_PAGES).find((g) => g.pageIndex === part.pageIndex && g.columnIndex === part.columnIndex);
  return gap !== undefined && gap.gapLines > 0 && gap.candidates.some((c) => c.kind === 'looseParagraph' && c.contentIndex === part.contentIndex) ? asked : NO_LINES;
}

/** Whether a lever used on `b` may have closed a column's gap (see
 *  {@link linesAsked}): any but a box moved down where it closes its
 *  column. */
function levelled(b: VDTBlock): boolean {
  const levers = b.balancing?.levers;
  return levers !== undefined && !(levers.length > 0 && levers.every((lever) => lever === 'trailingCallout'));
}

/** Whether the text columns of `page` share nothing but the page: no
 *  float over them, no band cut level, no column but a text column. What
 *  is set in one of them then decides nothing of a column before it. */
function columnsApart(page: VDTPage): boolean {
  return !page.floats?.length && page.columns.every((c) => (c.kind ?? 'text') === 'text' && c.band === undefined && !c.bandCapped && !c.trailingCap);
}

const NO_PAGES: ReadonlySet<number> = new Set();
/** The first page that holds text at or after `at` (0 when none). */
function editedPage(doc: VDTDocument, at: number): number {
  let page = doc.pages.length;
  for (const block of doc.blocks) if (block.sourceEnd !== undefined && block.sourceEnd >= at && block.pageIndex < page) page = block.pageIndex;
  return page === doc.pages.length ? 0 : page;
}

/** `LayoutAheadOptions.wholePages` by default. */
const WHOLE_PAGES = 12;
const NO_LINES: readonly number[] = [];
const LONGER: readonly number[] = [1];
const LONGER_OR_SHORTER: readonly number[] = [1, -1];

/** The blocks of the paragraph that begins with `doc.blocks[i]`: itself
 *  and, when a column or a page cuts it, its continuations, which carry
 *  its id (`…-cont-1`). The children of a box share the box's content
 *  index, so that does not tell a paragraph's blocks. */
export function partsFrom(doc: VDTDocument, i: number): VDTBlock[] {
  const first = doc.blocks[i]!;
  const parts = [first];
  const base = `${first.id}-cont-`;
  for (let k = i + 1; k < doc.blocks.length && doc.blocks[k]!.id.startsWith(base) && doc.blocks[k]!.type === first.type; k++) parts.push(doc.blocks[k]!);
  return parts;
}

/** The paragraph of `doc` the text from `start` to `end` lies in. */
function paragraphAt(doc: VDTDocument, start: number, end: number): Paragraph | undefined {
  for (let i = 0; i < doc.blocks.length; i++) {
    const block = doc.blocks[i]!;
    if (!TEXT.has(block.type) || block.contentIndex === undefined || block.sourceStart === undefined || block.sourceStart > start || block.lines.length === 0) continue;
    const parts = partsFrom(doc, i);
    const last = parts[parts.length - 1]!;
    if (last.sourceEnd !== undefined && last.sourceEnd >= end) {
      // A continuation without its first block (a chapter continued from
      // another document) is not a whole paragraph.
      return CONTINUED.test(block.id) ? undefined : { parts, start: block.sourceStart, end: last.sourceEnd };
    }
    i += parts.length - 1;
  }
  return undefined;
}

export const CONTINUED = /-cont-\d+$/;

/** The most text taken before a paragraph for what it decides of it (a
 *  box, the items of its list): more than this and the paragraph is laid
 *  out from its own first line, and refused if that sets it otherwise. */
const MOST_BEFORE = 6000;

/** The text a paragraph is laid out alone from: the fences it stands in
 *  (a box, a style of paragraphs, a part: what sets its measure and its
 *  face) as `fences`, and where the text taken before it begins. */
export interface Slice {
  fences: string;
  from: number;
  /** What the slice takes from the chapter around it. */
  carried?: LayoutContinuation;
}

/**
 * What lays `paragraph` out alone. The block before it in the text goes
 * with it, for what that decides of its first line (an indent, the space
 * after a heading): a box that ends there whole, the items of its list
 * (which number it). The fences that are open where it begins are written
 * before, without what they hold.
 */
function sliceOf(markdown: string, body: number, paragraph: Paragraph, editing: boolean): Slice | undefined {
  const blocks = parseMarkdown(markdown.slice(body), editing ? { editing: true } : undefined);
  const at = blocks.findIndex((b) => b.sourceStart !== undefined && b.sourceStart + body === paragraph.start && TEXT.has(b.type));
  if (at < 0) return undefined;
  const own = blocks[at]!;
  const open: string[] = [];
  // Where the text taken before the paragraph begins; -1: at the paragraph.
  let before: number | undefined;
  // Still among the items of the paragraph's own list.
  let list = own.type === 'listItem';
  let closed = 0;
  for (let i = at - 1; i >= 0; i--) {
    const block = blocks[i]!;
    if (block.sourceStart === undefined || block.sourceEnd === undefined) continue;
    if (block.type === 'containerEnd') {
      closed++;
      list = false;
    } else if (block.type === 'containerStart') {
      if (closed > 0) {
        if (--closed > 0) continue;
        // A part's fence is not taken: what it sets comes with the
        // continuation (`carried`).
        if (block.containerName === 'part') {
          if (before === undefined) before = -1;
        } else if (before === undefined) before = block.sourceStart; // A box that ended before the paragraph: taken whole.
      } else {
        // A fence open where the paragraph begins.
        open.unshift(markdown.slice(body + block.sourceStart, body + block.sourceEnd));
        if (before === undefined) before = -1;
        list = false;
      }
    } else if (closed === 0) {
      if (before === undefined) before = block.sourceStart;
      else if (list && block.type === 'listItem') before = block.sourceStart;
      if (block.type !== 'listItem') list = false;
    }
  }
  let from = before !== undefined && before >= 0 ? body + before : paragraph.start;
  if (paragraph.start - from > MOST_BEFORE) from = paragraph.start;
  // From the start of its line: a marker, an indentation.
  from = Math.max(body, markdown.lastIndexOf('\n', from - 1) + 1);
  return { fences: open.map((fence) => `${fence}\n`).join(''), from };
}

class Ahead implements LayoutAhead {
  private readonly cache: MeasurementCache;
  private readonly content: Omit<PostextContent, 'markdown'>;
  private readonly config: PostextConfig;
  private readonly given: PostextConfig | undefined;
  /** The front matter of the text last seen. */
  private front = '';
  private body = -1;
  /** The slice of the paragraph last edited, and the text it was read in.
   *  `block`: the number of the paragraph among the blocks of the slice,
   *  once a layout of it has told. */
  private slice: { start: number; markdown: string; slice: Slice; block?: number } | undefined;
  /** The slice last laid out alone: the next key's "before". */
  private last: Alone | undefined;

  /** What Enter and the join are laid out with (`breaks.ts`). */
  private readonly breakDeps: BreakDeps;

  /** What a whole build is given (`wholePages`): the content as the
   *  worker has it, or nothing when no whole build is made. */
  private readonly whole: { content: Omit<PostextContent, 'markdown'>; pages: number } | undefined;
  /** A whole build has been made, and the measurements are warm. */
  private warm = false;

  constructor(options: LayoutAheadOptions) {
    this.cache = options.cache ?? createMeasurementCache();
    const pages = options.wholePages ?? WHOLE_PAGES;
    // A book in several chapter styles is not laid out as one chapter.
    this.whole = pages > 0 && !(options.content as { chapters?: unknown } | undefined)?.chapters ? { content: { ...options.content }, pages } : undefined;
    // A paragraph alone is not a book in several chapter styles.
    const content = { ...options.content } as Omit<PostextContent, 'markdown'> & { chapters?: unknown };
    delete content.chapters;
    this.content = content;
    // The slice ends where the paragraph does: a short last column is not
    // levelled with the others, which would cut the paragraph elsewhere.
    const config = options.config ?? {};
    this.given = options.config;
    this.config = { ...config, headings: { ...config.headings, balancing: { ...config.headings?.balancing, enabled: false } } } as PostextConfig;
    this.breakDeps = { content: this.content, config: this.config, cache: this.cache, front: () => this.front, sliceFor: (markdown, body, paragraph) => this.sliceFor(markdown, body, paragraph) };
  }

  /** `document` after `edit`, built whole on this thread: for a short
   *  chapter, what the worker will give. */
  private wholly(document: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadResult | undefined {
    if (!this.whole || document.pages.length > this.whole.pages) return undefined;
    const after = markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end);
    this.warm = true;
    const built = buildDocument({ ...this.whole.content, markdown: after }, this.given, this.cache);
    if (built.pages.length > this.whole.pages) return undefined;
    // Its pages are other objects: those from the page of the edit on are
    // painted again. The pages before it are the ones shown (a page an
    // edit further on changes, a reference's page number, is painted by
    // the worker's layout, which the viewer compares).
    const from = editedPage(document, edit.start);
    const paint = built.pages.flatMap((page, pageIndex) => (pageIndex < from ? [] : [{ pageIndex, box: { x: 0, y: 0, width: page.width, height: page.height } }]));
    return { document: built, markdown: after, paint, whole: true };
  }

  /** Where the text after the front matter begins. */
  private bodyOf(markdown: string): number {
    if (this.body < 0 || !markdown.startsWith(this.front)) {
      this.body = extractFrontmatter(markdown).contentOffset;
      this.front = markdown.slice(0, this.body);
    }
    return this.body;
  }

  /** What lays `paragraph` out alone: read from the whole text once per
   *  paragraph, then kept while the keys fall in it (the text this was
   *  given last is the text it gave back). */
  private sliceFor(markdown: string, body: number, paragraph: Paragraph): Slice | undefined {
    const kept = this.slice;
    if (kept && kept.start === paragraph.start && kept.markdown === markdown) return kept.slice;
    const slice = sliceOf(markdown, body, paragraph, this.content.editing === true);
    if (slice) {
      // The numbers the chapter gives its figures and tables (a reference
      // to one prints it) and the part it is in (its palette, its style):
      // the slice is laid out as text that continues the chapter.
      const { resourceNumbers, resourceCounters, statementCounters, part } = continuationAfter({ ...this.content, markdown }, this.given, this.content.continuation);
      slice.carried = { ...this.content.continuation, ...(resourceNumbers ? { resourceNumbers } : {}), ...(resourceCounters ? { resourceCounters } : {}), ...(statementCounters ? { statementCounters } : {}), ...(part ? { part } : {}) };
    }
    this.slice = slice ? { start: paragraph.start, markdown, slice } : undefined;
    return slice;
  }

  /** The number of the slice's paragraph among its blocks, which a lever
   *  is told by: the same while the keys fall in it. */
  private blockOf(content: PostextContent, at: number): number | undefined {
    if (this.slice?.block !== undefined) return this.slice.block;
    const block = buildDocument(content, this.config, this.cache).blocks.find((b) => b.sourceStart === at && TEXT.has(b.type))?.contentIndex;
    if (block !== undefined && this.slice) this.slice.block = block;
    return block;
  }

  /** The text from `from` to `to`, laid out alone, and its last paragraph
   *  when that begins at `start`; with whether that paragraph takes each
   *  line of `asked` a lever may ask of it, as the build that sets it
   *  learns (#1842: building the slice again with the lever, for each
   *  ask, had made a key half as slow again). */
  private alone(markdown: string, head: string, from: number, start: number, to: number, carried: LayoutContinuation | undefined, lever?: Lever, asked: readonly number[] = NO_LINES): Alone | undefined {
    const text = `${head.length - this.front.length}:${start - from}:${head.slice(this.front.length)}${markdown.slice(from, to)}`;
    const key = lever ? `${lever.lines}${lever.untracked ? 'u' : 't'}:${text}` : text;
    const last = this.last;
    if (last?.key === key && last.carried === carried && asked.every((lines) => last.took.has(lines))) return last;
    const content = { ...this.content, ...(carried ? { continuation: carried } : {}), markdown: `${head}${markdown.slice(from, to)}\n` };
    const at = head.length + start - from;
    let doc: VDTDocument;
    const took = new Map<number, boolean>();
    if (lever) {
      const block = this.blockOf(content, at);
      if (block === undefined) return undefined;
      const seed = { balanceLooseness: new Map([[block, lever.lines]]), ...(lever.untracked ? { balanceUntracked: new Set([block]) } : {}) };
      doc = withLooseParagraphs(seed, () => buildDocument(content, this.config, this.cache));
    } else if (asked.length > 0) doc = withLooseProbe({ at, lines: asked, took }, () => buildDocument(content, this.config, this.cache));
    else doc = buildDocument(content, this.config, this.cache);
    const i = doc.blocks.findIndex((b) => b.sourceStart === at && TEXT.has(b.type));
    if (i < 0) return undefined;
    const first = doc.blocks[i]!;
    if (!lever && this.slice && this.slice.block === undefined) this.slice.block = first.contentIndex;
    const lines: Alone['lines'] = [];
    const parts = partsFrom(doc, i);
    for (const part of parts) for (const line of part.lines) lines.push({ line, x: part.bbox.x });
    // Nothing of the slice comes after its paragraph.
    if (doc.blocks.slice(i + parts.length).some((b) => b.sourceStart !== undefined && b.sourceStart > at && b.lines.length > 0)) return undefined;
    const before = doc.blocks.slice(0, i).map((b) => b.type).join(',');
    return (this.last = { key, first, lines, before, carried, took });
  }

  edit(document: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadResult {
    const { start, end, text } = edit;
    if (!(start <= end) || text.includes('\r')) return refuse('edit');
    const breaks = text.includes('\n') || markdown.slice(start, end).includes('\n');
    const body = this.bodyOf(markdown);
    if (start < body) return refuse('edit');
    // A document of the other layout (`editing`) is not the one a slice gives.
    if (Boolean(document.editing) !== Boolean(this.content.editing)) return refuse('alone');
    // Enter, and the key that joins two paragraphs (#1843): in its column,
    // or else the whole chapter when it is short.
    if (breaks) {
      const local = layOutBreak(this.breakDeps, document, markdown, body, edit);
      return local.document ? local : this.wholly(document, markdown, edit) ?? local;
    }
    // Where the caret was put, while the host is idle: a short chapter is
    // built once, so that the first Enter finds its measurements.
    if (start === end && text === '' && !this.warm && this.whole && document.pages.length <= this.whole.pages) {
      this.warm = true;
      buildDocument({ ...this.whole.content, markdown }, this.given, this.cache);
    }
    const paragraph = paragraphAt(document, start, end);
    if (!paragraph) return refuse('paragraph');
    const { parts } = paragraph;
    // A paragraph a lever set a line longer or shorter stands whole in
    // its column: laid out alone with the same lever.
    const levered = parts[0]!.balancing;
    const lever: Lever | undefined = levered?.extraLines ? { lines: levered.extraLines, untracked: levered.extraLines < 0 && !levered.tracking } : undefined;
    if (lever && parts.length > 1) return refuse('lever');
    for (const part of parts) {
      if (!lever && (part.balancing?.extraLines || part.balancing?.tracking)) return refuse('lever');
      // In a column of its page, or in a box set outside the columns.
      const page = document.pages[part.pageIndex];
      if (part.turn || !page || !(page.columns[part.columnIndex]?.blocks.includes(part) || page.floats?.includes(part))) return refuse('paragraph');
      // On a composed page (#1824): the page keeps a key of what it was
      // laid out from (`composed.layoutKey`), its text among it, and may
      // hold the paragraph a second time (the copy a facing frame shows).
      // A slice gives neither, so what it gave differed from the build on
      // every key; and where the frame sets the paragraph round what it
      // holds, building the slice to learn it was 4 ms of every key.
      if (page.composed) return refuse('alone');
    }
    const slice = this.sliceFor(markdown, body, paragraph);
    if (!slice) return refuse('alone');
    const { from } = slice;
    const head = this.front + slice.fences;
    // Places of the slice laid out alone are those of the chapter less this.
    const shift = from - head.length;

    // The lines the build may ask of the paragraph.
    const asked = !lever && parts.length === 1 ? linesAsked(document, parts[0]!) : NO_LINES;
    // The paragraph as it was, alone: the lines the document has.
    const was = this.alone(markdown, head, from, paragraph.start, paragraph.end, slice.carried, lever, asked);
    if (!was) return refuse('alone');
    if (lever && !sameLever(was.first, parts[0]!)) return refuse('lever');
    const old = parts.flatMap((part) => part.lines.map((line) => ({ line, x: part.bbox.x })));
    // (A paragraph whose page takes its measure from the styled heading
    // that opens its section, a colophon or a page of credits, comes out
    // at the body's measure alone, and is refused here.)
    if (old.length !== was.lines.length || !near(was.first.bbox.width, parts[0]!.bbox.width) || !alike(was.first, parts[0], PLACE_OF_BLOCK)) return refuse('alone');
    for (let i = 0; i < old.length; i++) {
      const a = was.lines[i]!;
      const b = old[i]!;
      if (!sameSet(a.line, a.x, b.line, b.x) || a.line.sourceStart! + shift !== b.line.sourceStart || a.line.sourceEnd! + shift !== b.line.sourceEnd) return refuse('alone');
    }

    // An edit that changes nothing gives the document back. The paragraph
    // has been laid out alone on the way: a host calls this where the caret
    // was put, while nothing else is asked of it, and the first key there
    // is laid out as the ones after it are.
    if (start === end && text === '') return { document, markdown, paint: [] };

    // After the edit.
    const delta = text.length - (end - start);
    const after = markdown.slice(0, start) + text + markdown.slice(end);
    const now = this.alone(after, head, from, paragraph.start, paragraph.end + delta, slice.carried, lever, asked);
    if (!now || now.before !== was.before || !alike(now.first, was.first, PLACE_OR_TEXT)) return refuse('structure');
    // The lever no longer gains its line.
    if (lever && now.first.balancing?.extraLines !== lever.lines) return refuse('lever');
    if (now.lines.length !== old.length) return refuse('lines');
    // Where the build may ask a line of the paragraph, it takes it after
    // the edit as it did before, or not as it did not.
    // (With no answer, the probe did not reach the paragraph: the key waits.)
    if (asked.some((lines) => !was.took.has(lines) || was.took.get(lines) !== now.took.get(lines))) return refuse('lever');
    // The new lines, at the places of the old ones.
    const moved = now.lines.map(({ line }) => withPlacesMoved(line, 0, shift, new Map()));
    const lines: VDTLine[] = [];
    for (let i = 0; i < old.length; i++) {
      const a = now.lines[i]!;
      const b = old[i]!;
      if (!near(a.line.bbox.height, b.line.bbox.height) || !near(a.line.baseline - a.line.bbox.y, b.line.baseline - b.line.bbox.y)) return refuse('lines');
      lines.push({ ...moved[i]!, bbox: { x: b.x + (a.line.bbox.x - a.x), y: b.line.bbox.y, width: a.line.bbox.width, height: b.line.bbox.height }, baseline: b.line.baseline });
    }
    const sourceMap = now.first.sourceMap ? now.first.sourceMap.map((n) => n + shift) : undefined;
    const memo = new Map<object, unknown>();
    const paint: LayoutAheadPaint[] = [];
    let at = 0;
    for (let p = 0; p < parts.length; p++) {
      const part = parts[p]!;
      const own = lines.slice(at, at + part.lines.length);
      at += part.lines.length;
      // The line a column ends on ends as it did, and the notes called in
      // the column are the same ones.
      if (p < parts.length - 1 && own[own.length - 1]!.hyphenated !== part.lines[part.lines.length - 1]!.hyphenated) return refuse('column');
      if (parts.length > 1 && notesOf(own) !== notesOf(part.lines)) return refuse('column');
      const next: VDTBlock = { ...part, lines: own, sourceStart: own[0]!.sourceStart, sourceEnd: own[own.length - 1]!.sourceEnd, ...(sourceMap ? { sourceMap } : {}) };
      // The tracking that gains the line now.
      if (lever) next.balancing = { ...part.balancing!, tracking: now.first.balancing!.tracking };
      for (const key of SET_BY_TEXT) {
        if (!alike(part[key], parts[0]![key])) return refuse('alone');
        if (now.first[key] === undefined) delete next[key];
        else (next as { [k in typeof key]?: unknown })[key] = now.first[key];
      }
      memo.set(part, next);
      if (own.some((line, i) => !alike(line, part.lines[i], PLACE_OF_LINE_ONLY))) paint.push({ pageIndex: part.pageIndex, box: paintBox(document, part) });
    }
    // The keys after this one fall in the same paragraph, in this text.
    if (this.slice) this.slice.markdown = after;
    // The resolved configuration names no place in the source: kept as it
    // is, without a walk through it on every key (#1842).
    if (document.config) memo.set(document.config, document.config);
    return { document: withPlacesMoved(document, end, delta, memo), markdown: after, paint };
  }
}

/** Left out when two lines are compared for what they paint. */
const PLACE_OF_LINE_ONLY: ReadonlySet<string> = new Set(['sourceStart', 'sourceEnd', 'plainStart', 'plainEnd']);

/** The notes called in `lines`, in order. */
function notesOf(lines: readonly VDTLine[]): string {
  let out = '';
  for (const line of lines) for (const segment of line.segments ?? []) if (segment.footnoteId !== undefined) out += `${segment.footnoteId}\n`;
  return out;
}

/** Whether a line laid out alone (its block's left edge at `ax`) is the
 *  line `b` of the document (its block's at `bx`), set elsewhere. */
export function sameSet(a: VDTLine, ax: number, b: VDTLine, bx: number): boolean {
  return near(a.bbox.x - ax, b.bbox.x - bx) && near(a.bbox.width, b.bbox.width) && near(a.bbox.height, b.bbox.height)
    && near(a.baseline - a.bbox.y, b.baseline - b.bbox.y) && alike(a, b, PLACE_OF_LINE);
}

/** The area of its page a block paints on: its box and the room a glyph
 *  may take past it (an italic's overhang, a hung mark, a descender under
 *  the last line). */
export function paintBox(doc: VDTDocument, part: VDTBlock): BoundingBox {
  const pad = part.lines[0]?.bbox.height ?? 0;
  const { x, y, width, height } = part.bbox;
  const page = doc.pages[part.pageIndex]!;
  return flowRectToPage(page, { x: x - pad, y: y - pad, width: width + 2 * pad, height: height + 2 * pad });
}

/**
 * Lays an edited paragraph out ahead of the build (#1792): for a host
 * that shows the document while it is written and builds it on the layout
 * worker, the letter on the page in the frame of its key.
 *
 * ```ts
 * const ahead = createLayoutAhead({ content: { resources, editing: true }, config });
 * const next = ahead.edit(document, markdown, { start, end, text });
 * if (next.document) show(next.document, next.paint);
 * worker.build({ markdown: after, resources, editing: true }, config, { tapesKey });
 * ```
 *
 * Give it the content and the configuration the build is given. It keeps
 * the measurements of the paragraphs it lays out; make one per document
 * being written, and another when the configuration or the resources
 * change.
 */
export function createLayoutAhead(options: LayoutAheadOptions = {}): LayoutAhead {
  return new Ahead(options);
}
