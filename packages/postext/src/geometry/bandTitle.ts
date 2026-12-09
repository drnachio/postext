import type { VDTBlock, VDTDesignTextBlock, VDTDocument } from '../vdt.js';
import { prefixShares } from './bandPrefix.js';
import { fontPx } from './fontPx.js';
import { measureInLanguage } from './measureLanguage.js';

/**
 * Geometry and source mapping for design-band text that mirrors document
 * text — the `{titleText}` of a chapter opener or a `:::part` page. Shared
 * by the caret/selection overlay and the click-to-source hit test.
 */

export interface BandLineBox {
  x: number;
  y: number;
  width: number;
  height: number;
  text: string;
  font: string;
  /** Index of the line's first character in the block's title text. */
  plainStart: number;
  /** The language the layout measured the line in and the page paints it
   *  in (`documentShapingLanguage`), which its characters are measured in
   *  here (#770). Absent: the host's. */
  lang?: string;
  /** The spaces of the title after the last line's text, typed at its end
   *  in the editing layout (#1856): no text the band prints, they hang
   *  past the line, `advance` wide each, and a caret stands after each
   *  (#1858). Set on the last line alone. */
  hang?: { count: number; advance: number };
}

/** Design text blocks of a page that carry a source range: the opener
 *  band, the running heads, and the advanced-design overlays of the page's
 *  headings (cover pages, in-column openers, `:::toc` part rows). */
export function bandTitleBlocks(doc: VDTDocument, pageIndex: number): VDTDesignTextBlock[] {
  const page = doc.pages[pageIndex];
  if (!page) return [];
  const slots: Array<{ slot: VDTBlock['designOverlay']; owner?: string }> = [page.openerBand, page.header, page.footer].map((slot) => ({ slot }));
  for (const b of doc.blocks) {
    if (b.pageIndex === pageIndex && b.designOverlay) slots.push({ slot: b.designOverlay, owner: b.id });
  }
  for (const b of page.floats ?? []) {
    if (b.designOverlay) slots.push({ slot: b.designOverlay, owner: b.id });
  }
  const out: VDTDesignTextBlock[] = [];
  for (const { slot, owner } of slots) {
    if (!slot) continue;
    for (const b of slot.blocks) {
      if (b.kind !== 'text' || b.sourceStart === undefined || b.sourceEnd === undefined) continue;
      out.push(b);
      if (owner !== undefined) owners.set(b, owner);
    }
  }
  return out;
}

/** The block whose design overlay draws each title {@link bandTitleBlocks}
 *  returned (a heading, a box), by title. */
const owners = new WeakMap<VDTDesignTextBlock, string>();

/** The id of the block whose design overlay draws `title` (one
 *  {@link bandTitleBlocks} returned): the overlay is painted in that
 *  block's composed frame, if any (#910). Undefined for the opener band
 *  and the running heads. */
export function bandTitleOwner(title: VDTDesignTextBlock): string | undefined {
  return owners.get(title);
}

/** Whether a band text mirrors the characters of its source: it carries
 *  a map of them. A text the design writes over a range (a chapter's
 *  number, a label above the title) has none (#1810). An empty text of
 *  the editing layout mirrors the place its words are typed at (#1863). */
export function mirrorsSource(title: VDTDesignTextBlock): boolean {
  return title.sourceMap !== undefined && (title.sourceMap.length > 0 || isEmptyPlace(title));
}

/** Whether a band text is an empty text of the editing layout (#1863): no
 *  character, and the one place its words are typed at (a side of a pair
 *  to join drawn in a box, with none yet). */
export function isEmptyPlace(title: VDTDesignTextBlock): boolean {
  return title.sourceText === '' && title.sourceMap?.length === 0 && title.sourceStart !== undefined && title.sourceStart === title.sourceEnd;
}

/** A band text a caret and a selection are drawn on. */
export interface BandCaretTitle {
  pageIndex: number;
  title: VDTDesignTextBlock;
  /** The offsets whose caret is the title's: its own range, and for a
   *  title that mirrors a heading the whole of the heading's, so the
   *  marker written before the title goes to the title's start. */
  start: number;
  end: number;
  /** The heading the design paints in the title's place: the one hidden
   *  under the band, or the one whose overlay draws it. */
  heading?: VDTBlock;
  /** The title of a part, painted by the band of the part's page: no
   *  heading stands for it among the blocks. */
  part?: true;
}

const CARET_TITLES = new WeakMap<VDTDocument, BandCaretTitle[]>();

/**
 * The band texts of the document a caret and a selection are drawn on, in
 * page order: those that mirror their characters, and one the design
 * writes over a range only when no text of its page mirrors a piece of
 * that range. The number and the label of a chapter opener take the
 * heading's range, as its title does: the caret of the title's offsets is
 * the title's (#1810).
 */
export function bandCaretTitles(doc: VDTDocument): readonly BandCaretTitle[] {
  const held = CARET_TITLES.get(doc);
  if (held) return held;
  const headings = new Map<number, VDTBlock[]>();
  for (const b of doc.blocks) {
    if (b.type !== 'heading' || b.sourceStart === undefined || b.sourceEnd === undefined) continue;
    const list = headings.get(b.pageIndex);
    if (list) list.push(b);
    else headings.set(b.pageIndex, [b]);
  }
  const out: BandCaretTitle[] = [];
  for (let pageIndex = 0; pageIndex < doc.pages.length; pageIndex++) {
    const page = doc.pages[pageIndex]!;
    const titles = bandTitleBlocks(doc, pageIndex);
    const mirrored = titles.filter(mirrorsSource);
    for (const title of titles) {
      const start = title.sourceStart!;
      const end = title.sourceEnd!;
      if (!mirrorsSource(title)) {
        if (!mirrored.some((m) => m.sourceStart! >= start && m.sourceEnd! <= end)) out.push({ pageIndex, title, start, end });
        continue;
      }
      const owner = bandTitleOwner(title);
      const heading = headings.get(pageIndex)?.find((b) => (owner === undefined || b.id === owner) && b.sourceStart! <= start && b.sourceEnd! >= end);
      if (heading) out.push({ pageIndex, title, start: Math.min(start, heading.sourceStart!), end: Math.max(end, heading.sourceEnd!), heading });
      else if (page.partInfo && page.openerBand?.blocks.includes(title)) out.push({ pageIndex, title, start, end, part: true });
      else out.push({ pageIndex, title, start, end });
    }
  }
  CARET_TITLES.set(doc, out);
  return out;
}

/** A flow heading rendered through an opener band keeps invisible lines
 *  under the band; its text is drawn by the band, so caret, selection and
 *  clicks should be routed through the band block instead. */
export function isHiddenUnderBand(block: VDTBlock, titles: readonly VDTDesignTextBlock[]): boolean {
  return block.type === 'heading'
    && block.sourceStart !== undefined
    && block.sourceEnd !== undefined
    && titles.some((t) => block.sourceStart! <= t.sourceStart! && block.sourceEnd! >= t.sourceEnd!);
}

/** The title text the block renders: `sourceText` when known, else the
 *  laid-out lines joined by newlines. */
function titleTextOf(block: VDTDesignTextBlock): string {
  return block.sourceText ?? block.lines.map((l) => l.text).join('\n');
}

/** Approximate line boxes for a design text block. The band layout keeps
 *  absolute baselines only, so the line pitch comes from consecutive
 *  baselines (or lineHeight × fontSize for a single line). Each box also
 *  records where its text starts in the title text, so characters can be
 *  mapped to source offsets, and `lang`, the language the document's text
 *  was measured in (`documentShapingLanguage(doc)`; undefined: the
 *  host's), which the caret and the hit test measure its characters in. */
export function bandLineBoxes(block: VDTDesignTextBlock, lang?: string): BandLineBox[] {
  const lines = block.lines;
  const fontSizePx = fontPx(block.fontString) ?? block.bbox.height;
  const pitch = lines.length > 1 ? lines[1]!.baselineY - lines[0]!.baselineY : fontSizePx * 1.2;
  const ascent = pitch * 0.8;
  const title = titleTextOf(block);
  let pos = 0;
  const boxes = lines.map((l, i): BandLineBox => {
    // Wrapping trims spaces and breaks at newlines: skip them, then find the
    // line's text at (or after) the cursor. A line that opens with spaces
    // of the title (the editing layout's, #1805, #1809) keeps them. An
    // empty line (a forced break's, #1877) stands after the newline that
    // ends the line before it, and before its own.
    const opens = /^[^\S\n]/.test(l.text);
    if (l.text.length === 0) {
      while (i > 0 && pos < title.length && /[^\S\n]/.test(title[pos]!)) pos++;
      if (i > 0 && title[pos] === '\n') pos++;
    } else while (pos < title.length && /\s/.test(title[pos]!) && !(opens && title.startsWith(l.text, pos))) pos++;
    const at = l.text.length > 0 ? title.indexOf(l.text, pos) : pos;
    const plainStart = at >= 0 ? at : pos;
    pos = plainStart + l.text.length;
    return {
      x: block.bbox.x + l.xOffset,
      y: l.baselineY - ascent,
      width: l.width,
      height: pitch,
      text: l.text,
      font: block.fontString,
      plainStart,
      ...(lang !== undefined ? { lang } : {}),
    };
  });
  const last = boxes[boxes.length - 1];
  const rest = last ? title.slice(last.plainStart + last.text.length) : '';
  if (last && rest.length > 0 && /^ +$/.test(rest)) last.hang = { count: rest.length, advance: spaceAdvance(last, fontSizePx) };
  return boxes;
}

/** How wide a space of `box`'s line is set: measured in its font and
 *  language, scaled as its letters are ({@link prefixWidth}); a quarter of
 *  the font's size where nothing measures. */
function spaceAdvance(box: BandLineBox, fontSizePx: number): number {
  const space = measureInLanguage(box.lang, ' ', box.font);
  const whole = box.text.length > 0 ? measureInLanguage(box.lang, box.text, box.font) : null;
  if (space === null || !(space > 0)) return fontSizePx * 0.25;
  return whole !== null && whole > 0 && box.width > 0 ? space * (box.width / whole) : space;
}

/** The characters a caret stands after on `box`: its text and the spaces
 *  that hang after it ({@link BandLineBox.hang}). */
export function bandLineEnd(box: BandLineBox): number {
  return box.plainStart + box.text.length + (box.hang?.count ?? 0);
}

/** Width of the first `chars` characters of a line, measured with its font
 *  in the language the layout measured the line in ({@link BandLineBox.lang})
 *  and scaled so the whole text spans the laid-out line width (absorbing
 *  letter-spacing or kerning applied by the layout). Joined letters are
 *  measured in the form they take inside the word ({@link prefixShares}). */
function prefixWidth(box: BandLineBox, chars: number): number {
  const n = Math.max(0, Math.min(box.text.length, chars));
  if (box.text.length === 0) return 0;
  const shares = prefixShares(box.lang, box.text, box.font);
  return (shares ? shares[n]! : n / box.text.length) * box.width;
}

/** X coordinate of the caret placed before character `chars` of the line. */
export function bandPrefixX(box: BandLineBox, chars: number): number {
  const hung = Math.min(box.hang?.count ?? 0, chars - box.text.length);
  return box.x + prefixWidth(box, chars) + (hung > 0 ? hung * box.hang!.advance : 0);
}

/** Character index (0..text.length) closest to an x coordinate on the line. */
export function bandCharAtX(box: BandLineBox, x: number): number {
  const rel = x - box.x;
  if (rel <= 0) return 0;
  // Past the line, over the spaces that hang after it: the nearest place.
  if (rel >= box.width) return box.text.length + (box.hang ? Math.min(box.hang.count, Math.round((rel - box.width) / box.hang.advance)) : 0);
  // Smallest caret position whose following glyph's midpoint lies past x.
  let lo = 0;
  let hi = box.text.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    const midpoint = (prefixWidth(box, mid) + prefixWidth(box, mid + 1)) / 2;
    if (midpoint < rel) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** Source offset of character `plainIdx` of the title text (clamped). */
export function bandPlainToSource(block: VDTDesignTextBlock, plainIdx: number): number {
  const map = block.sourceMap;
  if (map && map.length > 0) {
    if (plainIdx >= map.length) return (block.sourceEnd ?? map[map.length - 1]! + 1);
    return map[Math.max(0, plainIdx)]!;
  }
  const len = titleTextOf(block).length || 1;
  const ratio = Math.max(0, Math.min(1, plainIdx / len));
  return (block.sourceStart ?? 0) + Math.round(ratio * ((block.sourceEnd ?? 0) - (block.sourceStart ?? 0)));
}

/** Index of the first title character whose source offset is ≥ `offset`
 *  (the title's end when the offset lies past the title). What the design
 *  prints before the title (a heading number, #546) is never reached: the
 *  title starts after it. */
export function bandSourceToPlain(block: VDTDesignTextBlock, offset: number): number {
  const map = block.sourceMap;
  const len = titleTextOf(block).length;
  if (map && map.length > 0) {
    const end = block.sourceEnd ?? Infinity;
    // Past the title: where it ends, before what the design prints after it.
    if (offset >= end) offset = end;
    let lo = Math.min(map.length, Math.max(0, block.sourcePrefixLen ?? 0));
    let hi = map.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (map[mid]! < offset) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }
  const start = block.sourceStart ?? 0;
  const end = block.sourceEnd ?? start + len;
  const ratio = end > start ? (offset - start) / (end - start) : 0;
  return Math.max(0, Math.min(len, Math.round(ratio * len)));
}
