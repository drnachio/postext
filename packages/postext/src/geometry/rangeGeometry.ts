/**
 * Text on the page (#1761): where a range of the Markdown is painted, and
 * the caret, the word and the block under a point. The reverse of
 * {@link sourceAt} at the precision of a character, for a host that draws
 * marks over the pages (a highlight, a struck word, a caret) or turns a
 * press on the page into a range of its text.
 *
 * Everything is read from what the layout stamped on the VDT, with the
 * same placement the canvas, the HTML and the PDF paint with
 * ({@link placeLineSegments}): justified spacing, bidi lines, right-to-left
 * and vertical pages, warichu, drop caps, opener band titles, composed
 * frames turned and scaled, comic balloons, text a story carried in from
 * another chapter.
 *
 * Offsets are UTF-16 indices in the chapter's Markdown file, front matter
 * counted, as every `sourceStart` of the VDT and `sourceAt` count them.
 * Coordinates are page px on the sheet, from its top-left corner.
 */
import type { BoundingBox, VDTBlock, VDTComicBalloon, VDTComicPage, VDTDesignTextBlock, VDTDocument, VDTLine, VDTPage } from '../vdt.js';
import { flowToPage, pageToFlow } from '../vdt.js';
import { pageComics } from '../comics/index.js';
import { boxAround } from './caretBox.js';
import { affinityAt, caretBlocks, caretPieces, caretSpot, isWrittenNote, sidedCaretRect, spotCaret, writtenSpot, type CaretAffinity, plainOf, plainSpanX } from './caretText.js';
import { pieceOrigin } from './caretPieces.js';
import { bandCaretTitles, bandLineBoxes, bandLineEnd, bandPrefixX, bandSourceToPlain, bandTitleBlocks, bandTitleOwner, isHiddenUnderBand } from './bandTitle.js';
import { balloonTextAt, balloonTextDistance, balloonTextNearest, balloonTextRangeRects } from './balloonText.js';
import { blockFrameMatrix, fromBalloonFrame, fromBlockSpace, type FramePoint } from './frameSpace.js';
import { documentShapingLanguage } from './measureLanguage.js';
import { isMirroredPage } from './placement.js';
import { plainRangeInLine, sourceHitAt, sourceToPlainIndex } from './textGeometry.js';
import { caretPlaceInLine, hangRangeInLine, lineCaretEnd } from './hangingSpaces.js';
import { fontPx } from './fontPx.js';

/** A range of a chapter's Markdown, `[start, end)`. */
export interface TextRange {
  start: number;
  end: number;
}

/** Which chapter's Markdown the offsets are in. */
export interface TextGeometryOptions {
  /** The position in the book of the chapter the offsets are in. Absent:
   *  the document's own file. Set it to reach text a story carried in from
   *  another chapter (`VDTBlock.sourceChapter`, #943). */
  chapter?: number;
  /** The position in the book of the chapter `doc` lays out, when the host
   *  knows it: a `chapter` equal to it means the document's own file. */
  ownChapter?: number;
  /** Only these pages, `[from, to)`: a document stitched from several
   *  chapters holds every chapter's offsets, so a host looks a range up
   *  among its chapter's pages. */
  pages?: { from: number; to: number };
}

/** Four corners on the sheet, in the order of the text's own frame: the
 *  top-left, top-right, bottom-right and bottom-left of the piece as the
 *  line runs (on a vertical page the line's "top" is its right side). */
export type TextQuad = [FramePoint, FramePoint, FramePoint, FramePoint];

/** One piece of a range: a run of a line painted side by side. */
export interface TextRect {
  pageIndex: number;
  /** The block the piece is in (a balloon's id for comic lettering). */
  blockId: string;
  /** The piece's bounds on the sheet, axis-aligned. */
  rect: BoundingBox;
  /** Its corners on the sheet; differs from `rect` when the piece is
   *  turned (a vertical page, a turned frame, a leaned balloon). */
  quad: TextQuad;
  /** The baseline under the piece, from its left end to its right end in
   *  the line's frame, on the sheet. */
  baseline: [FramePoint, FramePoint];
  /** Set when the piece is upright on the sheet (`rect` is the piece). */
  upright?: true;
  /** The size of the text (px, its em), as far as the block says: marks
   *  that set text of their own are sized from it. */
  fontSize: number;
}

/** A caret: a line across the text at a character boundary, on the sheet. */
export interface CaretLine {
  pageIndex: number;
  blockId: string;
  /** Where the caret's line starts (the top of the text line in its own
   *  frame) and ends (its foot). */
  from: FramePoint;
  to: FramePoint;
}

/** What {@link caretAt} found under a point. */
export interface CaretHit {
  /** The Markdown offset of the character boundary nearest the point. */
  offset: number;
  /** The position in the book of the chapter whose Markdown `offset` is
   *  in, when that is not the document's own (text carried in, #943). */
  chapter?: number;
  pageIndex: number;
  blockId: string;
  /** Which side of the offset the point names (#1790): the end of a line
   *  or the start of the next where a line wraps at the offset, one run or
   *  the other where the direction of the text turns. Absent off the flow
   *  (comic lettering, a title an opener band paints). */
  affinity?: CaretAffinity;
}

/** Options of {@link caretRect}. */
export interface CaretRectOptions extends TextGeometryOptions {
  /** The side of the offset the caret stays with (#1790). Absent: the end
   *  of the line where a line wraps at the offset, and the character after
   *  the offset where the direction of the text turns. */
  affinity?: CaretAffinity;
}

type Mapper = (x: number, y: number) => FramePoint;

/** The text's own frame → the sheet: a composed frame's matrix, then the
 *  page's flow frame. */
function blockToSheet(page: VDTPage | undefined, blockId: string | undefined): Mapper {
  const m = page && blockId !== undefined ? blockFrameMatrix(page, blockId) : null;
  return (x, y) => {
    const f = fromBlockSpace(m, x, y);
    return page ? flowToPage(page, f.x, f.y) : f;
  };
}

/** The px size a CSS font shorthand names, else `fallback`. */
function emOf(font: string | undefined, fallback: number): number {
  return fontPx(font) ?? fallback;
}

function piece(pageIndex: number, blockId: string, map: Mapper, x1: number, x2: number, top: number, bottom: number, baseline: number, fontSize: number): TextRect {
  const quad: TextQuad = [map(x1, top), map(x2, top), map(x2, bottom), map(x1, bottom)];
  const xs = quad.map((p) => p.x);
  const ys = quad.map((p) => p.y);
  const rect = { x: Math.min(...xs), y: Math.min(...ys), width: Math.max(...xs) - Math.min(...xs), height: Math.max(...ys) - Math.min(...ys) };
  const upright = quad[0].x === quad[3].x && quad[0].y === quad[1].y && quad[0].x <= quad[1].x;
  return { pageIndex, blockId, rect, quad, baseline: [map(x1, baseline), map(x2, baseline)], ...(upright ? { upright: true as const } : {}), fontSize };
}

/** Whether `block`'s Markdown is the file the options name. */
function inChapter(block: Pick<VDTBlock, 'sourceChapter'>, options: TextGeometryOptions | undefined): boolean {
  const own = options?.ownChapter;
  const want = options?.chapter === undefined || options.chapter === own ? undefined : options.chapter;
  const has = block.sourceChapter === undefined || block.sourceChapter === own ? undefined : block.sourceChapter;
  return want === has;
}

function onPages(pageIndex: number, options: TextGeometryOptions | undefined): boolean {
  const p = options?.pages;
  return !p || (pageIndex >= p.from && pageIndex < p.to);
}

/** The pages that hold text of the range: the pages of its blocks. */
function pagesOf(doc: VDTDocument, range: TextRange, options: TextGeometryOptions | undefined): number[] {
  const pages = new Set<number>();
  for (const b of doc.blocks) {
    if (b.sourceStart === undefined || b.sourceEnd === undefined) continue;
    if (b.sourceEnd < range.start || b.sourceStart > range.end) continue;
    if (!inChapter(b, options) || !onPages(b.pageIndex, options)) continue;
    pages.add(b.pageIndex);
  }
  for (const b of caretBlocks(doc)) {
    if (pieceOrigin(b) && b.sourceEnd! >= range.start && b.sourceStart! <= range.end && inChapter(b, options) && onPages(b.pageIndex, options)) pages.add(b.pageIndex);
  }
  // Lettering and band titles live on pages of their own blocks too, but a
  // comic page may hold no flow block of the range: every page is asked
  // when the range reaches no block.
  if (pages.size === 0) doc.pages.forEach((_, i) => { if (onPages(i, options)) pages.add(i); });
  return [...pages].sort((a, b) => a - b);
}

function bandRects(doc: VDTDocument, pageIndex: number, titles: VDTDesignTextBlock[], range: TextRange, lang: string | undefined): TextRect[] {
  const page = doc.pages[pageIndex];
  const out: TextRect[] = [];
  for (const title of titles) {
    if (title.sourceStart === undefined || title.sourceEnd === undefined) continue;
    if (title.sourceEnd <= range.start || title.sourceStart > range.end) continue;
    const from = bandSourceToPlain(title, range.start);
    const to = bandSourceToPlain(title, range.end);
    const owner = bandTitleOwner(title);
    const map = blockToSheet(page, owner);
    for (const box of bandLineBoxes(title, lang)) {
      const lo = Math.max(from, box.plainStart);
      const hi = Math.min(to, bandLineEnd(box));
      if (hi <= lo || bandLineEnd(box) === box.plainStart) continue;
      const x1 = bandPrefixX(box, lo - box.plainStart);
      const x2 = bandPrefixX(box, hi - box.plainStart);
      // A band title's box spans its leading; the baseline sits at about
      // four fifths of it, as the band paints a line.
      out.push(piece(pageIndex, owner ?? `band${pageIndex}`, map, Math.min(x1, x2), Math.max(x1, x2), box.y, box.y + box.height, box.y + box.height * 0.8, emOf(box.font, box.height * 0.75)));
    }
  }
  return out;
}

function balloonRects(doc: VDTDocument, pageIndex: number, range: TextRange, lang: string | undefined): TextRect[] {
  const page = doc.pages[pageIndex];
  if (!page) return [];
  const out: TextRect[] = [];
  for (const comic of pageComics(page)) {
    for (const balloon of comic.balloons) {
      for (const r of balloonTextRangeRects(balloon, range.start, range.end, { lang })) {
        const map: Mapper = (x, y) => fromBalloonFrame(balloon, { x, y });
        out.push(piece(pageIndex, balloon.id, map, r.x, r.x + r.width, r.y, r.y + r.height, r.y + r.height * 0.8, r.height * 0.8));
      }
    }
  }
  return out;
}

function lineRects(doc: VDTDocument, block: VDTBlock, range: TextRange, mirrored: boolean): TextRect[] {
  if (block.sourceStart === undefined || block.sourceEnd === undefined) return [];
  const prefixLen = block.plainPrefixLen ?? 0;
  const plainEnd = prefixLen + (block.sourceMap?.length ?? 0);
  // An end among the letters of a chip stands between two plain offsets
  // (#1811): the whole characters first, then the letters of that chip.
  let from = range.start <= block.sourceStart ? prefixLen : plainOf(block, range.start);
  let to = range.end >= block.sourceEnd ? plainEnd : plainOf(block, range.end);
  // The generated edges share the body's insertion points, including
  // on a line of their own. A split block retains the whole map (#2657).
  if (block.statementEdges) {
    from = Math.max(from, prefixLen + block.statementEdges.lead);
    to = Math.min(to, plainEnd - block.statementEdges.tail);
  }
  const plainFrom = Math.ceil(from);
  const plainTo = Math.floor(to);
  const letters: [number, number][] = [];
  if (from < plainFrom) letters.push([from, Math.min(to, plainFrom)]);
  if (to > plainTo && plainTo >= plainFrom) letters.push([plainTo, to]);
  const map = blockToSheet(doc.pages[block.pageIndex], block.id);
  const out: TextRect[] = [];
  for (const line of block.lines) {
    if (line.plainStart === undefined || line.plainEnd === undefined) continue;
    const lo = Math.max(plainFrom, line.plainStart);
    const hi = Math.min(plainTo, line.plainEnd);
    const put = (x1: number, x2: number) => out.push(piece(block.pageIndex, block.id, map, x1, x2, line.bbox.y, line.bbox.y + line.bbox.height, line.baseline, emOf(block.fontString, line.bbox.height * 0.7)));
    const spans = hi > lo ? plainRangeInLine(block, line, lo - line.plainStart, hi - line.plainStart, mirrored, documentShapingLanguage(doc)) : [];
    for (const [a, b] of letters) {
      const span = Math.floor(a) >= line.plainStart && Math.floor(a) < line.plainEnd ? plainSpanX(doc, block, line, a, b) : null;
      if (span && span.x2 > span.x1) spans.push(span);
    }
    if (letters.length > 0) spans.sort((u, v) => u.x1 - v.x1);
    spans.forEach((span, k) => {
      // The letters of a chip go on from the characters beside it.
      const before = letters.length > 0 ? spans[k - 1] : undefined;
      if (before && span.x1 <= before.x2 + 0.5) [span.x1, span.x2] = [before.x1, Math.max(before.x2, span.x2)];
      const after = letters.length > 0 ? spans[k + 1] : undefined;
      if (!after || after.x1 > span.x2 + 0.5) put(span.x1, span.x2);
    });
    // The editing layout (#1788): the spaces that hang past the line's
    // end, and a line without text the range runs over.
    if (!line.hangingSpaces) continue;
    const over = line.sourceStart !== undefined && range.start <= line.sourceStart && range.end > line.sourceStart;
    const hang = hangRangeInLine(block, line, plainFrom, plainTo, over, mirrored);
    if (hang) put(hang.x1, hang.x2);
  }
  return out;
}

/**
 * The pieces a Markdown range covers on the pages: one per run of a line
 * painted side by side (a bidi line shows a range as the pieces its
 * characters are painted in), in page order and, within a page, in the
 * order of the text. Empty when no text of the range is on the pages (a
 * range of front matter, of a resource's own text, of a chapter the
 * document does not lay out).
 */
export function rangeRects(doc: VDTDocument, range: TextRange, options?: TextGeometryOptions): TextRect[] {
  if (range.end < range.start) return rangeRects(doc, { start: range.end, end: range.start }, options);
  if (range.end === range.start) return [];
  const lang = documentShapingLanguage(doc);
  const own = options?.chapter === undefined || options.chapter === options.ownChapter;
  const out: TextRect[] = [];
  for (const pageIndex of pagesOf(doc, range, options)) {
    const mirrored = isMirroredPage(doc, pageIndex);
    // Band titles, comic lettering: the document's own text only.
    const titles = own ? bandTitleBlocks(doc, pageIndex) : [];
    const drawn = own ? bandCaretTitles(doc).filter((t) => t.pageIndex === pageIndex).map((t) => t.title) : [];
    if (own) out.push(...bandRects(doc, pageIndex, drawn, range, lang), ...balloonRects(doc, pageIndex, range, lang));
    for (const block of doc.blocks) {
      if (block.pageIndex !== pageIndex || block.type === 'callout' || block.designOverlay) continue;
      if (isHiddenUnderBand(block, titles) || !inChapter(block, options)) continue;
      if (block.sourceStart === undefined || block.sourceEnd === undefined) continue;
      // In the editing layout a block that ends where the range starts may
      // end in an empty line the range runs over.
      // A paragraph an exercise composed: each stretch a person wrote, on
      // the paragraph's own lines.
      for (const piece of caretPieces(doc, block) ?? []) {
        if (piece.sourceEnd! > range.start && piece.sourceStart! < range.end) out.push(...lineRects(doc, { ...piece, lines: block.lines }, range, mirrored));
      }
      if (block.sourceEnd < range.start || (block.sourceEnd === range.start && !doc.editing) || block.sourceStart > range.end) continue;
      if (!caretPieces(doc, block)) out.push(...lineRects(doc, block, range, mirrored));
    }
  }
  return out;
}

/** The line of `block` the caret at plain index `plain` stands on: the
 *  first whose range holds it, so the end of a line wins over the start of
 *  the next, as the Sandbox shows it. A line's range reaches past the
 *  spaces that hang after it (`VDTLine.hangingSpaces`). */
function caretLineOf(block: VDTBlock, plain: number): VDTLine | undefined {
  for (const line of block.lines) {
    if (line.plainStart === undefined || line.plainEnd === undefined) continue;
    if (plain >= line.plainStart && plain <= lineCaretEnd(line)) return line;
  }
  return undefined;
}

/**
 * Where a caret at Markdown offset `offset` is painted: a line across the
 * text line at that character boundary, on the sheet. Null when no text of
 * the offset is on the pages. An offset between two blocks goes to the
 * nearer one (the one before it on a tie), and one off a title printed in
 * a band to that title when no block holds text. Where a line wraps at the
 * offset, or the direction of the text turns there, `affinity` says which
 * of the two places is meant.
 */
export function caretRect(doc: VDTDocument, offset: number, options?: CaretRectOptions): CaretLine | null {
  const own = options?.chapter === undefined || options.chapter === options.ownChapter;
  const lang = documentShapingLanguage(doc);
  // A title printed in a band (a chapter opener's): the one the offset is
  // in, or, when no other text answers, the one nearest it.
  const inBand = (pageIndex: number, title: VDTDesignTextBlock): CaretLine | null => {
    const boxes = bandLineBoxes(title, lang);
    const plain = bandSourceToPlain(title, offset);
    const box = boxes.find((b) => plain >= b.plainStart && plain <= bandLineEnd(b)) ?? boxes[boxes.length - 1];
    if (!box) return null;
    const owner = bandTitleOwner(title);
    const map = blockToSheet(doc.pages[pageIndex], owner);
    const x = bandPrefixX(box, plain - box.plainStart);
    return { pageIndex, blockId: owner ?? `band${pageIndex}`, from: map(x, box.y), to: map(x, box.y + box.height) };
  };
  let nearestTitle: { pageIndex: number; title: VDTDesignTextBlock; distance: number } | undefined;
  if (own) {
    // The text that mirrors the offset's character first; then the title
    // of the heading the offset is in (its marker, the space after it),
    // never the number or the label the design writes over that heading's
    // range (#1810).
    const titles = bandCaretTitles(doc).filter((t) => onPages(t.pageIndex, options));
    for (const reach of [false, true]) {
      for (const t of titles) {
        const start = reach ? t.start : t.title.sourceStart!;
        const end = reach ? t.end : t.title.sourceEnd!;
        const distance = offset < start ? start - offset : offset > end ? offset - end : 0;
        if (distance > 0) {
          if (reach && (!nearestTitle || distance < nearestTitle.distance)) nearestTitle = { pageIndex: t.pageIndex, title: t.title, distance };
          continue;
        }
        const caret = inBand(t.pageIndex, t.title);
        if (caret) return caret;
      }
    }
  }
  // Comic lettering (#1817), where no text of the flow holds the offset:
  // the start edge of the character there, and for an offset of a comic's
  // script that paints no letter (a speaker's name, a `::panel` line) the
  // lettering of that comic nearest it. Never the paragraph beside it.
  if (own) {
    const inComic = letteringCaret(doc, offset, lang, options);
    if (inComic && !caretSpot(doc, offset, options?.affinity, options)) return inComic;
  }
  const sided = options?.affinity ? sidedCaretRect(doc, offset, options.affinity, options) : null;
  if (sided) return sided;
  // Text only the walked places know: a piece of a paragraph an exercise
  // composed, the letters of a chip.
  const written = own ? writtenSpot(doc, offset, options?.affinity, options) : null;
  if (written) return spotCaret(doc, written);
  let best: { block: VDTBlock; distance: number } | undefined;
  // An offset in the marks of a box stands in a text of the box (#1827):
  // the blocks inside it first, then all of them.
  const box = own ? boxAround(doc, offset, options) : undefined;
  // A note the layout wrote (a printed link's address) takes the range of
  // the block that calls it and is no text of the source: it answers only
  // where no other text does (#1820).
  for (const notes of [false, true]) for (const within of box ? [box, undefined] : [undefined]) for (const block of best ? [] : doc.blocks) {
    if (block.lines.length === 0 || block.type === 'callout' || block.designOverlay || caretPieces(doc, block) || isWrittenNote(block) !== notes) continue;
    if (within && (block.sourceStart === undefined || block.sourceEnd === undefined || block.sourceStart < within.start || block.sourceEnd > within.end)) continue;
    // A block whose lines are no text of the source (a figure, a formula)
    // holds no caret: an offset in it or next to it goes to the text
    // nearest it.
    if (block.lines[0]!.plainStart === undefined) continue;
    if (!inChapter(block, options) || !onPages(block.pageIndex, options)) continue;
    if (block.sourceStart === undefined || block.sourceEnd === undefined) continue;
    // Only a heading is printed in a band: the titles of its page are
    // looked up for it alone (they are found by reading every block).
    if (own && block.type === 'heading' && isHiddenUnderBand(block, bandTitleBlocks(doc, block.pageIndex))) continue;
    const distance = offset < block.sourceStart ? block.sourceStart - offset : offset > block.sourceEnd ? offset - block.sourceEnd : 0;
    if (distance === 0) {
      // A paragraph split over pages is one block per page: the one whose
      // lines hold the caret.
      const plain = sourceToPlainIndex(block, offset);
      const prefixLen = block.plainPrefixLen ?? 0;
      const at = offset < block.sourceStart ? prefixLen : plain ?? prefixLen;
      if (!caretLineOf(block, at)) continue;
      best = { block, distance };
      break;
    }
    if (!best || distance < best.distance) best = { block, distance };
  }
  if (best) {
    const { block } = best;
    const prefixLen = block.plainPrefixLen ?? 0;
    const plainLen = prefixLen + (block.sourceMap?.length ?? 0);
    const mapped = offset < block.sourceStart! ? prefixLen : sourceToPlainIndex(block, offset);
    const plain = mapped === null ? prefixLen : Math.min(mapped, plainLen);
    const line = caretLineOf(block, plain) ?? (plain <= prefixLen ? block.lines[0] : block.lines[block.lines.length - 1]);
    if (line && line.plainStart !== undefined && line.plainEnd !== undefined) {
      const within = Math.max(0, Math.min(plain, lineCaretEnd(line)) - line.plainStart);
      const at = caretPlaceInLine(block, line, within, isMirroredPage(doc, block.pageIndex), lang, offset);
      const map = blockToSheet(doc.pages[block.pageIndex], block.id);
      return { pageIndex: block.pageIndex, blockId: block.id, from: map(at.x, at.top), to: map(at.x, at.bottom) };
    }
  }
  if (!own) return null;
  // No text at the offset: the lettering or the band title nearest it.
  const lettering = nearestLettering(doc, offset, lang, options);
  if (lettering && (!nearestTitle || lettering.distance <= nearestTitle.distance)) return lettering.caret;
  return nearestTitle ? inBand(nearestTitle.pageIndex, nearestTitle.title) : null;
}

/** Whether a document holds a comic: most hold none, and are not asked. */
const LETTERED = new WeakMap<VDTDocument, boolean>();

/** The caret of an offset of a comic's script: the start edge of the
 *  character painted at it, else the lettering of its comic nearest it. */
function letteringCaret(doc: VDTDocument, offset: number, lang: string | undefined, options: TextGeometryOptions | undefined): CaretLine | undefined {
  let any = LETTERED.get(doc);
  if (any === undefined) LETTERED.set(doc, (any = doc.pages.some((p) => pageComics(p).length > 0)));
  if (!any) return undefined;
  for (let pageIndex = 0; pageIndex < doc.pages.length; pageIndex++) {
    if (!onPages(pageIndex, options)) continue;
    const [first] = balloonRects(doc, pageIndex, { start: offset, end: offset + 1 }, lang);
    if (first) return { pageIndex, blockId: first.blockId, from: first.quad[0], to: first.quad[3] };
  }
  return nearestLettering(doc, offset, lang, options, true)?.caret;
}

/** The caret an offset outside every balloon's painted text takes: before
 *  the first character painted after it in the balloon nearest it, or
 *  after the last one before it. With `own`, among the comics whose
 *  script holds the offset. */
function nearestLettering(doc: VDTDocument, offset: number, lang: string | undefined, options: TextGeometryOptions | undefined, own = false): { caret: CaretLine; distance: number } | undefined {
  let best: { caret: CaretLine; distance: number } | undefined;
  for (let pageIndex = 0; pageIndex < doc.pages.length; pageIndex++) {
    const page = doc.pages[pageIndex]!;
    if (!onPages(pageIndex, options)) continue;
    for (const comic of pageComics(page)) {
      if (own && (offset < comic.sourceStart || offset > comic.sourceEnd)) continue;
      for (const balloon of comic.balloons) {
        const distance = offset < balloon.sourceStart ? balloon.sourceStart - offset : offset > balloon.sourceEnd ? offset - balloon.sourceEnd : 0;
        if (best && distance >= best.distance) continue;
        const map: Mapper = (x, y) => fromBalloonFrame(balloon, { x, y });
        const [after] = balloonTextRangeRects(balloon, Math.max(offset, balloon.sourceStart), balloon.sourceEnd, { lang });
        const before = after ? undefined : balloonTextRangeRects(balloon, balloon.sourceStart, Math.min(offset, balloon.sourceEnd), { lang }).pop();
        const r = after ?? before;
        if (!r) continue;
        const x = after ? r.x : r.x + r.width;
        best = { caret: { pageIndex, blockId: balloon.id, from: map(x, r.y), to: map(x, r.y + r.height) }, distance };
      }
    }
  }
  return best;
}

/**
 * The caret under a point of page `pageIndex` (sheet px): the Markdown
 * offset of the character boundary nearest it, in the text line nearest
 * it within the block under it. Null off the text. A point on a drop cap
 * lands before it, or after it on its right half.
 */
export function caretAt(doc: VDTDocument, pageIndex: number, x: number, y: number, options?: Pick<TextGeometryOptions, 'ownChapter'>): CaretHit | null {
  const page = doc.pages[pageIndex];
  if (!page) return null;
  // Comic lettering is on the sheet, over the flow: a point on its
  // letters is theirs, and a point on a comic, off its letters, goes to
  // the lettering of that comic nearest it. Any other point of a page
  // that holds a strip is the flow's (#1817).
  const lang = documentShapingLanguage(doc);
  const comics = pageComics(page);
  for (const comic of comics) {
    for (const balloon of comic.balloons) {
      const at = balloonTextAt(balloon, x, y, { lang, slop: 2 });
      if (at !== null) return { offset: at, pageIndex, blockId: balloon.id };
    }
  }
  const lettering = (of: readonly VDTComicPage[]): CaretHit | null => {
    let best: { balloon: VDTComicBalloon; d: number } | undefined;
    for (const comic of of) {
      for (const balloon of comic.balloons) {
        const d = balloonTextDistance(balloon, x, y, { lang });
        if (d < (best?.d ?? Infinity)) best = { balloon, d };
      }
    }
    const at = best ? balloonTextNearest(best.balloon, x, y, { lang }) : null;
    return at !== null ? { offset: at, pageIndex, blockId: best!.balloon.id } : null;
  };
  const inside = (c: VDTComicPage) => x >= c.frame.x && x <= c.frame.x + c.frame.width && y >= c.frame.y && y <= c.frame.y + c.frame.height;
  const onComic = lettering(comics.filter(inside));
  if (onComic) return onComic;
  const flow = pageToFlow(page, x, y);
  const hit = sourceHitAt(doc, pageIndex, flow.x, flow.y);
  // A comic page holds no other text: its margins are its lettering's.
  if (!hit) return page.comic ? lettering(comics.slice(0, 1)) : null;
  const chapter = hit.chapter !== undefined && hit.chapter !== options?.ownChapter ? hit.chapter : undefined;
  const affinity = chapter === undefined && hit.blockId !== undefined ? affinityAt(doc, hit.blockId, hit.offset, flow) : undefined;
  return { offset: hit.offset, pageIndex, blockId: hit.blockId ?? `p${pageIndex}`, ...(chapter !== undefined ? { chapter } : {}), ...(affinity ? { affinity } : {}) };
}

/** What {@link blockAt} found: the block's whole range of Markdown. */
export interface BlockHit extends TextRange {
  pageIndex: number;
  blockId: string;
  chapter?: number;
}

/**
 * The block under a point (sheet px): its range of Markdown, for a triple
 * click that selects a paragraph. A paragraph split over pages answers
 * with its whole range.
 */
export function blockAt(doc: VDTDocument, pageIndex: number, x: number, y: number, options?: Pick<TextGeometryOptions, 'ownChapter'>): BlockHit | null {
  const hit = caretAt(doc, pageIndex, x, y, options);
  if (!hit) return null;
  const source = doc.blocks.find((b) => b.id === hit.blockId);
  if (!source || source.sourceStart === undefined || source.sourceEnd === undefined) {
    return { start: hit.offset, end: hit.offset, pageIndex, blockId: hit.blockId, ...(hit.chapter !== undefined ? { chapter: hit.chapter } : {}) };
  }
  return { start: source.sourceStart, end: source.sourceEnd, pageIndex, blockId: hit.blockId, ...(hit.chapter !== undefined ? { chapter: hit.chapter } : {}) };
}

/** Options of {@link wordRangeAt}. */
export interface WordRangeOptions {
  /** The language of the text, for word segmentation (a BCP 47 tag). */
  locale?: string;
  /** Keep the word inside these bounds (a block's range). */
  within?: TextRange;
}

/**
 * The word of `markdown` at `offset`: the word-like segment (`Intl.
 * Segmenter`, by `locale`) that holds the offset or ends at it, else the
 * one that starts at it; null between words. Markdown syntax round a word
 * (`**`, `_`) is not part of it.
 */
export function wordRangeAt(markdown: string, offset: number, options?: WordRangeOptions): TextRange | null {
  const lo = Math.max(0, options?.within?.start ?? 0);
  const hi = Math.min(markdown.length, options?.within?.end ?? markdown.length);
  if (offset < lo || offset > hi) return null;
  // Segment a window round the offset: a paragraph is enough for a word.
  const from = Math.max(lo, offset - 256);
  const to = Math.min(hi, offset + 256);
  const text = markdown.slice(from, to);
  const Segmenter = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: 'word' }) => { segment(t: string): Iterable<{ segment: string; index: number; isWordLike?: boolean }> } }).Segmenter;
  const words: TextRange[] = [];
  if (Segmenter) {
    for (const s of new Segmenter(options?.locale, { granularity: 'word' }).segment(text)) {
      if (!s.isWordLike) continue;
      // `_` joins words in Unicode's rules; round a word it is emphasis.
      const lead = /^_+/.exec(s.segment)?.[0].length ?? 0;
      const trail = /_+$/.exec(s.segment)?.[0].length ?? 0;
      if (lead + trail < s.segment.length) words.push({ start: from + s.index + lead, end: from + s.index + s.segment.length - trail });
    }
  } else {
    for (const m of text.matchAll(/[\p{L}\p{N}\p{M}'’]+/gu)) words.push({ start: from + m.index!, end: from + m.index! + m[0].length });
  }
  return words.find((w) => offset > w.start && offset < w.end)
    ?? words.find((w) => offset === w.start)
    ?? words.find((w) => offset === w.end)
    ?? null;
}

/**
 * The word under a point (sheet px), as a range of the chapter's Markdown:
 * {@link caretAt} then {@link wordRangeAt} inside the block hit. The host
 * passes the Markdown of the chapter the hit names (`chapter`), which the
 * laid-out document does not keep.
 */
export function wordAt(
  doc: VDTDocument,
  pageIndex: number,
  x: number,
  y: number,
  markdown: string | ((chapter: number | undefined) => string | undefined),
  options?: Pick<TextGeometryOptions, 'ownChapter'> & { locale?: string },
): (TextRange & { pageIndex: number; blockId: string; chapter?: number }) | null {
  const hit = caretAt(doc, pageIndex, x, y, options);
  if (!hit) return null;
  const text = typeof markdown === 'string' ? markdown : markdown(hit.chapter);
  if (text === undefined) return null;
  const block = doc.blocks.find((b) => b.id === hit.blockId);
  const within = block?.sourceStart !== undefined && block.sourceEnd !== undefined ? { start: block.sourceStart, end: block.sourceEnd } : undefined;
  const word = wordRangeAt(text, hit.offset, { locale: options?.locale ?? doc.config?.locale, within });
  if (!word) return null;
  return { ...word, pageIndex, blockId: hit.blockId, ...(hit.chapter !== undefined ? { chapter: hit.chapter } : {}) };
}
