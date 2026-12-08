/**
 * A title a design paints, as text a caret walks (#1810).
 *
 * A heading set in a design keeps no line of its own on the page: the
 * band, or the heading's overlay, paints its title. The caret's index
 * holds such a title as a block of lines like any other, built from the
 * lines the design laid out, so the arrows, Home and End, a word and a
 * line at a time move through it as through a paragraph.
 */
import type { VDTBlock, VDTDocument, VDTLine } from '../vdt.js';
import { bandLineBoxes, bandLineEnd, bandPrefixX, bandTitleOwner, isEmptyPlace, type BandCaretTitle } from './bandTitle.js';
import { documentShapingLanguage } from './measureLanguage.js';
import type { CaretRun } from './caretText.js';

const graphemes = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;

/** Where a caret stops in `text`, as indices into it: every character, or
 *  every cluster where the text holds more than Latin letters. */
function stops(text: string): number[] {
  if (!graphemes || !/[^\u0000-˿]/.test(text)) return Array.from({ length: text.length + 1 }, (_, i) => i);
  const marks: number[] = [];
  for (const g of graphemes.segment(text)) marks.push(g.index);
  marks.push(text.length);
  return marks;
}

/** A title of a band as a walked block, and the runs of its lines. */
export interface WalkedTitle {
  block: VDTBlock;
  runs: Map<VDTLine, CaretRun[]>;
}

/**
 * The block a caret walks for `drawn`, a band text that mirrors a
 * heading's title: one line per line the design set, its places measured
 * as the band's caret measures them ({@link bandPrefixX}). What the design
 * prints before and after the title (a number, a point) is no place for a
 * caret. Null when the title has no character to stand at, unless it is
 * an empty text of the editing layout, whose one place it holds (#1863).
 */
export function walkedTitle(doc: VDTDocument, drawn: BandCaretTitle): WalkedTitle | null {
  const { title } = drawn;
  const map = title.sourceMap;
  if (!map || title.sourceStart === undefined || title.sourceEnd === undefined) return null;
  if (map.length === 0) return isEmptyPlace(title) ? emptyTitle(doc, drawn) : null;
  const prefix = Math.min(map.length, Math.max(0, title.sourcePrefixLen ?? 0));
  // What the design prints after the title is mapped to the title's end.
  let end = map.length;
  while (end > prefix && map[end - 1]! >= title.sourceEnd) end--;
  const runs = new Map<VDTLine, CaretRun[]>();
  const lines: VDTLine[] = [];
  for (const box of bandLineBoxes(title, documentShapingLanguage(doc))) {
    const from = Math.max(prefix, Math.min(end, box.plainStart));
    // The spaces typed at the title's end hang after its last line (#1858).
    const to = Math.max(from, Math.min(end, bandLineEnd(box)));
    // A line that holds only what the design prints is none of the title's.
    if (to === from && (box.plainStart + box.text.length <= prefix || box.plainStart >= end) && end > prefix) continue;
    const line: VDTLine = {
      text: box.text,
      bbox: { x: box.x, y: box.y, width: box.width, height: box.height },
      baseline: box.y + box.height * 0.8,
      hyphenated: false,
      plainStart: from,
      plainEnd: to,
    };
    const x = (plain: number): number => bandPrefixX(box, Math.max(from, Math.min(to, plain)) - box.plainStart);
    const lettersEnd = Math.max(from, Math.min(to, box.plainStart + box.text.length));
    // A label a reference prints ("Fig. 1.1") maps each of its characters
    // where the reference is written (#1864): the caret stands before it
    // or after it, never among them.
    const marks = stops(box.text.slice(from - box.plainStart, lettersEnd - box.plainStart)).map((m) => from + m)
      .filter((m) => m === from || m <= prefix || m >= end || map[m] !== map[m - 1]);
    for (let k = lettersEnd + 1; k <= to; k++) marks.push(k);
    const a = x(from);
    const b = x(to);
    runs.set(line, [{ from, to, reversed: false, marks, x, left: Math.min(a, b), right: Math.max(a, b) }]);
    lines.push(line);
  }
  if (lines.length === 0) return null;
  return { block: walkedBlock(drawn, lines, map.slice(prefix, end), prefix), runs };
}

/** An empty text a design draws (#1863): one line, one place, where the
 *  line the design set for it stands (the start of its text, by its
 *  alignment). */
function emptyTitle(doc: VDTDocument, drawn: BandCaretTitle): WalkedTitle | null {
  const box = bandLineBoxes(drawn.title, documentShapingLanguage(doc))[0];
  if (!box) return null;
  const line: VDTLine = {
    text: '',
    bbox: { x: box.x, y: box.y, width: 0, height: box.height },
    baseline: box.y + box.height * 0.8,
    hyphenated: false,
    plainStart: 0,
    plainEnd: 0,
  };
  const runs = new Map<VDTLine, CaretRun[]>([[line, [{ from: 0, to: 0, reversed: false, marks: [0], x: () => box.x, left: box.x, right: box.x, place: true }]]]);
  return { block: walkedBlock(drawn, [line], [], 0), runs };
}

/** The walked block of a title, of `lines`. */
function walkedBlock(drawn: BandCaretTitle, lines: VDTLine[], sourceMap: number[], prefix: number): VDTBlock {
  const { title, heading, pageIndex } = drawn;
  return {
    id: bandTitleOwner(title) ?? `band${pageIndex}`,
    type: heading || drawn.part ? 'heading' : 'paragraph',
    bbox: { ...title.bbox },
    lines,
    pageIndex,
    columnIndex: heading?.columnIndex ?? 0,
    dirty: false,
    snappedToGrid: false,
    fontString: title.fontString,
    sourceStart: drawn.start,
    sourceEnd: drawn.end,
    sourceMap,
    ...(prefix > 0 ? { plainPrefixLen: prefix } : {}),
    ...(heading?.headingLevel !== undefined ? { headingLevel: heading.headingLevel } : {}),
    ...(heading?.sourceChapter !== undefined ? { sourceChapter: heading.sourceChapter } : {}),
  } as VDTBlock;
}
