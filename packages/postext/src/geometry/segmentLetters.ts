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
  return !hasCJK(seg.text);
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

/** The letters of `p`, measured once: null when they are not measured. */
function lettersOf(p: PlacedSegment): Held | null {
  const letters = p.letters;
  if (!letters) return null;
  const count = p.plainLen;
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
  const edges = lettersOf(p)?.edges;
  if (!edges) return xWithinSegment(p.seg, within, p.plainLen, p.width);
  const at = Math.max(0, Math.min(p.plainLen, within));
  const lo = Math.floor(at);
  return lo === at ? edges[lo]! : edges[lo]! + (edges[lo + 1]! - edges[lo]!) * (at - lo);
}

/**
 * The plain offset into `p` (at most `p.plainLen`) of the character
 * boundary nearest `along`, px from where its text starts: the left half
 * of a letter names the offset before it, its right half the one after.
 */
export function offsetInPlaced(p: PlacedSegment, along: number): number {
  const held = lettersOf(p);
  const edges = held?.edges;
  if (!held || !edges) return offsetWithinSegment(p.seg, along, p.plainLen, p.width);
  const count = p.plainLen;
  const edge = (j: number): number => (j === 0 ? held.first : j === count ? held.last : edges[j]!);
  // The first of the boundaries that stand at one place: never inside a
  // letter, which begins where its first character does.
  let k = 0;
  for (let j = 1; j <= count; j++) if (Math.abs(edge(j) - along) < Math.abs(edge(k) - along)) k = j;
  return k;
}
