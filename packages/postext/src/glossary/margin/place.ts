// Margin definitions on the pages (#1989): each note set beside the line
// of its use, its first baseline level with the use's, in the page's
// margin or in the side column a layout keeps for floats. Notes on close
// lines stack downward; a note that would run past the foot of the text
// block moves up as far as the note above it lets it; one with no room
// left is returned for the fallback. Run after the passes, on the
// finished pages: the notes take no room from the text.

import type { BoundingBox, ResolvedConfig, VDTBlock, VDTDocument, VDTLine, VDTPage } from '../../vdt.js';
import { createBoundingBox, createVDTBlock } from '../../vdt.js';
import { pageIsVertical, pageRectToFlow } from '../../vdt/flowFrames.js';
import type { ResolvedGlossaryMarginConfig } from '../../types/structure/glossary.js';
import { dimensionToPx } from '../../units.js';
import { buildFontString, measureRichBlock } from '../../measure/index.js';
import { parseInlineFormatting } from '../../parse/inlineFormatting/parse.js';
import { standsAsMade } from '../../pipeline/build/passMade.js';
import type { MarginUse } from './select.js';

/** The id of a note's block: the prefix, then the use's key. */
export const MARGIN_NOTE_PREFIX = 'gls-margin:';

/** Why a note found no room (see the `glossaryMarginUnplaced` warning). */
export type MarginUnplacedReason = 'narrow' | 'long' | 'full' | 'vertical';

export interface MarginUnplaced {
  use: MarginUse;
  reason: MarginUnplacedReason;
  pageIndex?: number;
}

/** The face, size and leading the notes are set in. */
interface NoteStyle {
  normal: string;
  bold: string;
  italic: string;
  boldItalic: string;
  sizePx: number;
  lineHeightPx: number;
  color: string;
  boldColor?: string;
  italicColor?: string;
  textAlign: VDTBlock['textAlign'];
  hyphenate: boolean;
}

function lineHeightPxOf(lineHeight: { value: number; unit: string }, fontSizePx: number, dpi: number): number {
  if (lineHeight.unit === 'em' || lineHeight.unit === 'rem') return fontSizePx * lineHeight.value;
  return dimensionToPx(lineHeight as Parameters<typeof dimensionToPx>[0], dpi, fontSizePx);
}

/** The notes' style: the paragraph style the config names, else the body
 *  face at 80 % of its size and leading, ragged. */
function noteStyle(resolved: ResolvedConfig, margin: ResolvedGlossaryMarginConfig): NoteStyle {
  const dpi = resolved.page.dpi;
  const body = resolved.bodyText;
  const bodyPx = dimensionToPx(body.fontSize, dpi);
  const ps = margin.paragraphStyle ? resolved.paragraphStyles.find((s) => s.id === margin.paragraphStyle) : undefined;
  const family = ps?.fontFamily ?? body.fontFamily;
  const sizePx = ps ? dimensionToPx(ps.fontSize, dpi, bodyPx) : bodyPx * 0.8;
  const lineHeightPx = ps ? lineHeightPxOf(ps.lineHeight, sizePx, dpi) : lineHeightPxOf(body.lineHeight, bodyPx, dpi) * 0.8;
  const weight = ps?.fontWeight ?? body.fontWeight;
  const boldWeight = Math.max(weight, ps?.boldFontWeight ?? body.boldFontWeight);
  const slant = ps?.italic ? 'italic' : 'normal';
  const boldColor = ps?.boldColor ?? body.boldColor;
  const italicColor = ps?.italicColor ?? body.italicColor;
  return {
    normal: buildFontString(family, sizePx, String(weight), slant),
    bold: buildFontString(family, sizePx, String(boldWeight), slant),
    italic: buildFontString(family, sizePx, String(weight), 'italic'),
    boldItalic: buildFontString(family, sizePx, String(boldWeight), 'italic'),
    sizePx,
    lineHeightPx,
    color: (ps?.color ?? body.color).hex,
    ...(boldColor ? { boldColor: boldColor.hex } : {}),
    ...(italicColor ? { italicColor: italicColor.hex } : {}),
    textAlign: ps?.textAlign ?? 'left',
    hyphenate: ps?.hyphenation ?? body.hyphenation.enabled,
  };
}

/** A laid-out line of the text and where it is. */
interface PlacedLine {
  start: number;
  end: number;
  line: VDTLine;
  page: number;
}

/** The lines of `doc` by their place in the source. */
function sourceLines(doc: VDTDocument): PlacedLine[] {
  const out: PlacedLine[] = [];
  const add = (b: VDTBlock): void => {
    if (b.pageIndex < 0 || b.hidden || b.sourceChapter !== undefined || b.id.startsWith(MARGIN_NOTE_PREFIX)) return;
    for (const line of b.lines) {
      if (line.sourceStart !== undefined && line.sourceEnd !== undefined) out.push({ start: line.sourceStart, end: line.sourceEnd, line, page: b.pageIndex });
    }
  };
  for (const b of doc.blocks) add(b);
  for (const page of doc.pages) for (const f of page.floats ?? []) add(f);
  out.sort((a, b) => a.start - b.start || a.page - b.page);
  return out;
}

/** The line holding the character at `at` (the first page's, when a
 *  paragraph cut by a page holds it twice), else the first line after it. */
function lineAt(lines: readonly PlacedLine[], at: number): PlacedLine | undefined {
  let lo = 0;
  let hi = lines.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid]!.start <= at) lo = mid + 1;
    else hi = mid;
  }
  let found: PlacedLine | undefined;
  for (let j = lo - 1; j >= 0 && j > lo - 65; j--) {
    const l = lines[j]!;
    if (at >= l.start && at < l.end && (!found || l.page < found.page)) found = l;
  }
  return found ?? lines[lo];
}

/** The page each use landed on in `doc`. */
export function usePages(doc: VDTDocument, uses: readonly MarginUse[]): Map<string, number> {
  const lines = sourceLines(doc);
  const out = new Map<string, number>();
  for (const use of uses) {
    const at = lineAt(lines, use.at);
    if (at) out.set(use.key, at.page);
  }
  return out;
}

/** The physical side of the page the notes take. */
function physicalSide(margin: ResolvedGlossaryMarginConfig, page: VDTPage, resolved: ResolvedConfig, offset: number): 'left' | 'right' {
  if (margin.side === 'left' || margin.side === 'right') return margin.side;
  const recto = (page.index + offset) % 2 === 0;
  const outerRight = recto !== (resolved.page.binding === 'right');
  return (margin.side === 'outer') === outerRight ? 'right' : 'left';
}

/** Where the notes of a page stand, in its flow frame: their measure and
 *  the band of height they keep to, and the boxes they keep clear of. */
interface Lane {
  x: number;
  width: number;
  top: number;
  bottom: number;
  obstacles: BoundingBox[];
}

/** The running head's and the footer's elements, in the page's flow
 *  frame: they are painted after the notes, so a note keeps clear of
 *  those that reach into its lane (#2030). */
function furnitureOf(page: VDTPage): BoundingBox[] {
  const out: BoundingBox[] = [];
  for (const slot of [page.header, page.footer]) {
    for (const b of slot?.blocks ?? []) {
      if (b.bbox.width > 0 && b.bbox.height > 0) out.push(pageRectToFlow(page, b.bbox));
    }
  }
  return out;
}

function laneOf(page: VDTPage, doc: VDTDocument, margin: ResolvedGlossaryMarginConfig, style: NoteStyle, baseline: number): Lane {
  const resolved = doc.config;
  const furniture = furnitureOf(page);
  const dpi = resolved.page.dpi;
  const area = page.contentArea;
  // A side column kept for floats takes the notes, beside its floats.
  const sides = page.columns.filter((c) => c.kind === 'side');
  const side = sides.find((s) => baseline >= s.bbox.y && baseline <= s.bbox.y + s.bbox.height) ?? sides[0];
  if (side) {
    const r = side.bbox;
    const obstacles = [...[...side.blocks, ...(page.floats ?? [])].map((b) => b.bbox), ...furniture].filter((b) => b.x < r.x + r.width && r.x < b.x + b.width);
    return { x: r.x, width: r.width, top: r.y, bottom: r.y + r.height, obstacles };
  }
  const gap = dimensionToPx(margin.gap, dpi, style.sizePx);
  const t = doc.trimOffset;
  // The trim box in the flow frame: the sides of a mirrored page swap.
  const trim = pageRectToFlow(page, createBoundingBox(t, t, page.width - 2 * t, page.height - 2 * t));
  let right = physicalSide(margin, page, resolved, doc.pageIndexOffset ?? 0) === 'right';
  if (page.flow) right = !right;
  const wanted = margin.width ? dimensionToPx(margin.width, dpi, style.sizePx) : undefined;
  let x: number;
  let width: number;
  if (right) {
    x = area.x + area.width + gap;
    const room = trim.x + trim.width - x;
    width = wanted !== undefined ? Math.min(wanted, room) : room - gap;
  } else {
    const end = area.x - gap;
    const room = end - trim.x;
    width = wanted !== undefined ? Math.min(wanted, room) : room - gap;
    x = end - width;
  }
  const obstacles = [...(page.floats ?? []).map((b) => b.bbox), ...furniture].filter((b) => b.x < x + width && x < b.x + b.width);
  return { x, width: Math.max(0, width), top: area.y, bottom: area.y + area.height, obstacles };
}

/** The note's lines at the origin, and where its first baseline is. */
interface MeasuredNote {
  lines: VDTLine[];
  height: number;
  firstBaseline: number;
}

function measureNote(use: MarginUse, style: NoteStyle, width: number): MeasuredNote {
  const spans = parseInlineFormatting(use.markdown);
  const measured = measureRichBlock(spans, style.normal, style.bold, style.italic, style.boldItalic, width, style.lineHeightPx, { textAlign: style.textAlign, hyphenate: style.hyphenate });
  const lh = style.lineHeightPx;
  const lines = measured.lines.map((line, i) => {
    const off = line.baseline - line.bbox.y;
    const base = off > 0 && off <= lh ? off : lh * 0.8;
    return { ...line, bbox: createBoundingBox(line.bbox.x, i * lh, line.bbox.width, lh), baseline: i * lh + base };
  });
  return { lines, height: lines.length * lh, firstBaseline: lines[0] ? lines[0].baseline : lh * 0.8 };
}

/** The note set at `x`, `top`: its block, its lines moved there. */
function noteBlock(use: MarginUse, note: MeasuredNote, style: NoteStyle, page: VDTPage, x: number, top: number, width: number): VDTBlock {
  const block = createVDTBlock(`${MARGIN_NOTE_PREFIX}${use.key}`, 'paragraph', style.normal, style.color, style.textAlign);
  block.boldFontString = style.bold;
  block.italicFontString = style.italic;
  block.boldItalicFontString = style.boldItalic;
  if (style.boldColor) block.boldColor = style.boldColor;
  if (style.italicColor) block.italicColor = style.italicColor;
  block.bbox = createBoundingBox(x, top, width, note.height);
  block.lines = note.lines.map((line) => ({
    ...line,
    bbox: createBoundingBox(x + line.bbox.x, top + line.bbox.y, line.bbox.width, line.bbox.height),
    baseline: top + line.baseline,
  }));
  block.pageIndex = page.index;
  block.dirty = false;
  return block;
}

/** The least measure a note is set in: four of its ems. */
const MIN_MEASURE_EM = 4;

/**
 * Set the margin definitions of `uses` on the pages of `doc`
 * (`page.marginNotes`) and return those that found no room. A page kept
 * from the build before (it stands as made) keeps its notes when they are
 * the ones it would get; otherwise the build is done again from nothing
 * (a `TypeError`, as a write to a frozen page is).
 */
export function placeMarginNotes(doc: VDTDocument, uses: readonly MarginUse[], margin: ResolvedGlossaryMarginConfig): MarginUnplaced[] {
  const unplaced: MarginUnplaced[] = [];
  const style = noteStyle(doc.config, margin);
  const lines = sourceLines(doc);
  const byPage = new Map<number, { use: MarginUse; line: VDTLine }[]>();
  for (const use of uses) {
    const at = lineAt(lines, use.at);
    if (!at) continue;
    const list = byPage.get(at.page);
    if (list) list.push({ use, line: at.line });
    else byPage.set(at.page, [{ use, line: at.line }]);
  }
  const dpi = doc.config.page.dpi;
  const spacing = dimensionToPx(margin.spacing, dpi, style.sizePx);
  const measured = new Map<string, MeasuredNote>();
  for (const page of doc.pages) {
    const own = byPage.get(page.index) ?? [];
    if (standsAsMade(page)) {
      // The notes it has must be the ones it would get.
      const had = page.marginNotes.filter((b) => b.id.startsWith(MARGIN_NOTE_PREFIX)).map((b) => b.id).sort();
      const want = own.map((u) => `${MARGIN_NOTE_PREFIX}${u.use.key}`).sort();
      if (had.length > 0 || want.length > 0) {
        if (had.join('\n') !== want.join('\n')) throw new TypeError('The glossary notes of a page kept from the build before have changed');
      }
      continue;
    }
    if (page.marginNotes.some((b) => b.id.startsWith(MARGIN_NOTE_PREFIX))) page.marginNotes = page.marginNotes.filter((b) => !b.id.startsWith(MARGIN_NOTE_PREFIX));
    if (own.length === 0) continue;
    if (pageIsVertical(page)) {
      for (const { use } of own) unplaced.push({ use, reason: 'vertical', pageIndex: page.index });
      continue;
    }
    own.sort((a, b) => a.line.baseline - b.line.baseline || a.line.bbox.x - b.line.bbox.x);
    let cursor = -Infinity;
    for (const { use, line } of own) {
      const lane = laneOf(page, doc, margin, style, line.baseline);
      if (lane.width < MIN_MEASURE_EM * style.sizePx) {
        unplaced.push({ use, reason: 'narrow', pageIndex: page.index });
        continue;
      }
      const cacheKey = `${use.key}@${lane.width.toFixed(2)}`;
      let note = measured.get(cacheKey);
      if (!note) {
        note = measureNote(use, style, lane.width);
        measured.set(cacheKey, note);
      }
      if (note.lines.length === 0) continue;
      if (note.lines.length > margin.maxLines) {
        unplaced.push({ use, reason: 'long', pageIndex: page.index });
        continue;
      }
      const floor = Math.max(lane.top, cursor);
      const top = fitTop(Math.max(floor, line.baseline - note.firstBaseline), note.height, floor, lane, spacing);
      if (top === undefined) {
        unplaced.push({ use, reason: 'full', pageIndex: page.index });
        continue;
      }
      const block = noteBlock(use, note, style, page, lane.x, top, lane.width);
      page.marginNotes = [...page.marginNotes, block];
      cursor = top + note.height + spacing;
    }
  }
  return unplaced;
}

/** The first box of `obstacles` that meets the band `top`..`top + height`. */
const hitAt = (obstacles: readonly BoundingBox[], top: number, height: number): BoundingBox | undefined =>
  obstacles.find((o) => o.y < top + height && top < o.y + o.height);

/**
 * The top a note `height` tall takes in `lane`, from the `wanted` one: down
 * past what it meets, then, when it would run past the lane's foot, up as
 * far as `floor` (the note above it and the lane's head) lets it.
 * Undefined when it fits nowhere.
 */
function fitTop(wanted: number, height: number, floor: number, lane: Lane, spacing: number): number | undefined {
  let top = wanted;
  for (let guard = 0; guard < 64; guard++) {
    const hit = hitAt(lane.obstacles, top, height);
    if (!hit) break;
    top = hit.y + hit.height + spacing;
  }
  if (top + height <= lane.bottom + 0.5 && !hitAt(lane.obstacles, top, height)) return top;
  // Up from the foot, past what it meets, no higher than the floor.
  top = lane.bottom - height;
  for (let guard = 0; guard < 64 && top >= floor - 0.5; guard++) {
    const hit = hitAt(lane.obstacles, top, height);
    if (!hit) return Math.max(top, floor);
    top = hit.y - spacing - height;
  }
  return undefined;
}
