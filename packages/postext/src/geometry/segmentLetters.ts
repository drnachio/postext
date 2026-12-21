/**
 * The letters of a placed segment (#1828): how far along it each plain
 * character begins, and the character boundary nearest a point of it.
 *
 * A segment of text is a word, or the part of one between two places it
 * may be divided at, with its width. Its letters are measured in the face
 * the segment is painted in ({@link letterEdges}), once: a caret, a
 * selection and a click then read the same edges. A segment whose letters
 * are not measured (a reference's label, Chinese or Japanese text, whose
 * characters are set in cells, a warichu note, an environment without a
 * canvas) shares its width evenly, as every segment did.
 *
 * Two characters a segment paints are none of its plain text and take no
 * caret of their own: the hyphen a line repeats where it begins (the
 * caret before the first plain character stands at the segment's start)
 * and the hyphen a break added where it ends (the caret after the last
 * plain character stands at the segment's end, as the line's does). A
 * click is told by the letters themselves: the right half of the last
 * letter and the hyphen after it name the same offset. The tatweels of a
 * kashida are painted and counted in the letter they lengthen.
 */
import type { VDTBlock } from '../vdt.js';
import { hasCJK } from '../measure/cjk/cjk.js';
import { letterEdges } from './chipLetters.js';
import type { PlacedSegment } from './placement.js';
import { offsetWithinSegment, xWithinSegment, type VDTSegment } from './segmentText.js';

/** What measuring the letters of a segment needs. */
export interface SegmentLetters {
  /** The face the segment is painted in, a CSS font shorthand. */
  font: string;
  /** The language its text is measured in (`documentShapingLanguage`). */
  lang: string | undefined;
  /** Characters its text opens with that are none of the plain text: the
   *  hyphen a line repeats. */
  lead: number;
}

/** The faces a block's segments pick from. */
type BlockFaces = Pick<VDTBlock, 'fontString' | 'boldFontString' | 'italicFontString' | 'boldItalicFontString'>;

/** Whether the letters of a segment are measured: text set as it is
 *  written, each letter at its own width. */
function measuresLetters(seg: VDTSegment): boolean {
  if (seg.kind !== 'text' || seg.refResourceId !== undefined || seg.footnoteId !== undefined) return false;
  if (seg.warichu || seg.tcy || seg.ruby || seg.inkScale !== undefined || seg.orientation === 'upright') return false;
  // A proportional word can carry an ideographic space at its end.
  // Its letters still have individual advances (#2541).
  return !hasCJK(seg.text) || (seg.text.includes('\u3000') && !hasCJK(seg.text.replaceAll('\u3000', '')));
}

/**
 * What measuring the letters of `seg` needs, when they are measured: a
 * segment of `count` plain characters (two at least) in a block that says
 * its faces. `repeated`: the segment opens with the hyphen its line
 * repeats.
 */
export function segmentLetters(block: BlockFaces, seg: VDTSegment, count: number, repeated: boolean, lang: string | undefined): SegmentLetters | undefined {
  if (count < 2 || !measuresLetters(seg)) return undefined;
  const font = seg.fontString
    ?? (seg.bold && seg.italic ? block.boldItalicFontString : undefined)
    ?? (seg.bold ? block.boldFontString : undefined)
    ?? (seg.italic ? block.italicFontString : undefined)
    ?? block.fontString;
  if (!font) return undefined;
  return { font, lang, lead: repeated && seg.text.startsWith('-') ? 1 : 0 };
}

interface Held extends SegmentLetters {
  width: number;
  count: number;
  /** Where the caret before each plain character stands, and after the
   *  last: `count + 1` places from 0 to the segment's width. */
  edges: Float64Array | null;
  /** Where the first plain letter begins and the last one ends, when a
   *  hyphen of the line stands before the one or after the other. */
  first: number;
  last: number;
}

/** The edges of each segment asked for, with what they were measured by. */
const EDGES = new WeakMap<VDTSegment, Held>();

/** How many characters of its line's text `p` prints: its plain
 *  characters, less the ones the line does not print (#1815). */
function printedCount(p: PlacedSegment): number {
  return p.printed ? p.printed[p.printed.length - 1]! : p.plainLen;
}

/** The letters of `p`, measured once: null when they are not measured. */
function lettersOf(p: PlacedSegment): Held | null {
  const letters = p.letters;
  if (!letters) return null;
  const count = printedCount(p);
  const held = EDGES.get(p.seg);
  if (held && held.font === letters.font && held.lang === letters.lang && held.lead === letters.lead && held.width === p.width && held.count === count) return held;
  const painted = letterEdges(letters.lang, p.seg.text, letters.font, p.width);
  const made: Held = { ...letters, width: p.width, count, edges: null, first: 0, last: p.width };
  if (painted) {
    const edges = new Float64Array(count + 1);
    const added = p.seg.kashida;
    let at = letters.lead;
    for (let j = 0; j < count; j++) {
      while (added?.includes(at)) at++;
      edges[j] = painted[Math.min(at, painted.length - 1)]!;
      at++;
    }
    while (added?.includes(at)) at++;
    made.first = edges[0]!;
    made.last = painted[Math.min(at, painted.length - 1)]!;
    edges[0] = 0;
    edges[count] = p.width;
    made.edges = edges;
  }
  EDGES.set(p.seg, made);
  return made;
}

/**
 * How far along `p` plain offset `within` (up to `p.plainLen`) stands, px
 * from where its text starts: at the edge of its letter where the letters
 * are measured, else at its even share of the segment.
 */
export function alongPlaced(p: PlacedSegment, within: number): number {
  // The two ends of a segment are its own, whatever its letters measure.
  if (p.letters && within <= 0) return 0;
  if (p.letters && within >= p.plainLen) return p.width;
  // A character the line does not print takes no width: the offset after
  // it stands where the offset before it does.
  const count = printedCount(p);
  const k = p.printed ? p.printed[Math.max(0, Math.min(p.plainLen, Math.floor(within)))]! : within;
  const edges = lettersOf(p)?.edges;
  if (!edges) return xWithinSegment(p.seg, k, count, p.width);
  const at = Math.max(0, Math.min(count, k));
  const lo = Math.floor(at);
  return lo === at ? edges[lo]! : edges[lo]! + (edges[lo + 1]! - edges[lo]!) * (at - lo);
}

/** The plain offset into `p` of the boundary before printed character
 *  `k`: before the characters the line does not print there. */
function withinOf(p: PlacedSegment, k: number): number {
  if (!p.printed) return k;
  const within = p.printed.indexOf(k);
  return within < 0 ? p.plainLen : within;
}

/**
 * The plain offset into `p` (at most `p.plainLen`) of the character
 * boundary nearest `along`, px from where its text starts: the left half
 * of a letter names the offset before it, its right half the one after.
 */
export function offsetInPlaced(p: PlacedSegment, along: number): number {
  const held = lettersOf(p);
  const edges = held?.edges;
  const count = printedCount(p);
  if (!held || !edges) return withinOf(p, offsetWithinSegment(p.seg, along, count, p.width));
  const edge = (j: number): number => (j === 0 ? held.first : j === count ? held.last : edges[j]!);
  // The first of the boundaries that stand at one place: never inside a
  // letter, which begins where its first character does.
  let k = 0;
  for (let j = 1; j <= count; j++) if (Math.abs(edge(j) - along) < Math.abs(edge(k) - along)) k = j;
  return withinOf(p, k);
}

const graphemes = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;

/** The offsets 0 to `n`: a stop at every character. */
export function everyUnit(n: number): number[] {
  return Array.from({ length: n + 1 }, (_, i) => i);
}

/** Where the caret stops inside a placed segment, as offsets into its
 *  plain characters. */
export function segmentStops(p: PlacedSegment): number[] {
  if (p.code) return p.code.offsets;
  const seg = p.seg;
  if (seg.kind !== 'text' || seg.warichu || seg.refResourceId !== undefined || seg.footnoteId !== undefined || !graphemes) return everyUnit(p.plainLen);
  // The segment's text as the plain text holds it: without the tatweels a
  // kashida added and the hyphen a break added or repeated.
  let text = seg.text;
  if (seg.kashida?.length) {
    const cut = new Set(seg.kashida);
    text = Array.from({ length: text.length }, (_, i) => (cut.has(i) ? '' : text[i])).join('');
  }
  // A character the line does not print (#1815) is a stop of its own,
  // at the place of the character after it.
  const count = p.printed ? p.printed[p.printed.length - 1]! : p.plainLen;
  if (text.length === count + 1 && text.endsWith('-')) text = text.slice(0, -1);
  else if (text.length === count + 1 && text.startsWith('-')) text = text.slice(1);
  if (text.length !== count || !/[^\u0000-˿]/.test(text)) return everyUnit(p.plainLen);
  const marks: number[] = [];
  for (const g of graphemes.segment(text)) marks.push(g.index);
  marks.push(text.length);
  if (!p.printed) return marks;
  const starts = new Set(marks);
  return everyUnit(p.plainLen).filter((w) => starts.has(p.printed![w]!));
}
