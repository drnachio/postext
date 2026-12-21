/**
 * The letters of a chip, as places a caret stops at (#1811).
 *
 * A chip is one character of its block's plain text, set as a box. Its
 * words are text a person writes: each has its offset in the source
 * (`VDTChip.sourceOffsets`, counted from the chip's own) and its place in
 * the box. A caret among them is a plain offset between the chip's own
 * and the next: the two are the places before and after the box.
 */
import type { VDTBlock, VDTChip, VDTLine } from '../vdt.js';
import { INLINE_CODE_CHIP_STYLE } from '../vdt/segments.js';
import { letterEdges } from './chipLetters.js';
import { addsHyphen, opensWithRepeatedHyphen, plainSpans, segmentPlainLength } from './segmentText.js';

/** The stops of a chip's text: before each of its characters and after
 *  the last. */
export interface ChipStops {
  /** Where each stop stands in the source, counted from the chip's own
   *  offset: a character's, and one past the last character's. */
  offsets: number[];
  /** Where each stop stands across the chip, px from its segment's left. */
  xs: number[];
}

/** Where the letters of a chip are written: its stops without their
 *  places, which nothing is measured for. */
export type ChipOffsets = Pick<ChipStops, 'offsets'>;

/** The stops of each chip asked for, with the language they were measured
 *  in: a chip is of one document, and is measured in its language. */
const STOPS = [new WeakMap<VDTChip, { lang: string | undefined; stops: ChipStops | null }>(), new WeakMap<VDTChip, { lang: string | undefined; stops: ChipStops | null }>()];
const graphemes = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;

/**
 * The stops of `chip`, null when its text is no place for a caret: a chip
 * that does not read as written (no `sourceOffsets`), a blank, which
 * prints nothing. An empty chip that reads as written (`sourceOffsets`
 * empty: a word of a bank with nothing written yet, the place of an empty
 * part of an exercise, #1863) has one stop, inside its box. `mirrored`: the chip stands on a page set
 * right to left in a mirrored frame, where a run that reads from right to
 * left goes with the frame's x and one that reads from left to right
 * against it. `lang`: the language the document's text is measured in
 * (`documentShapingLanguage`), which the letters are measured in too.
 *
 * Each stop stands at the edge of its letter as the chip is painted
 * (#1825): the letters of a run are measured in the run's face
 * ({@link letterEdges}). Where nothing can measure (no canvas) a run's
 * width is shared evenly over its letters.
 */
export function chipStops(chip: VDTChip, mirrored = false, lang?: string): ChipStops | null {
  const cache = STOPS[mirrored ? 1 : 0]!;
  const held = cache.get(chip);
  if (held !== undefined && held.lang === lang) return held.stops;
  const written = writtenIn(chip);
  const stops = written ? stopsOf(chip, written, mirrored, lang) : null;
  cache.set(chip, { lang, stops });
  return stops;
}

/** The chip's words and where each character is written, null when its
 *  text is no place for a caret. */
function writtenIn(chip: VDTChip): { text: string; source: number[] } | null {
  const source = chip.sourceOffsets;
  const text = chip.runs.map((r) => r.text).join('');
  if (!source || chip.blank || source.length !== text.length) return null;
  for (let i = 1; i < source.length; i++) if (source[i]! <= source[i - 1]!) return null;
  return { text, source };
}

/** Where each stop of `text` begins: a letter with the marks set on it is
 *  one. */
function letterStarts(text: string): number[] {
  const starts: number[] = [];
  if (graphemes && /[^\u0000-˿]/.test(text)) for (const g of graphemes.segment(text)) starts.push(g.index);
  else for (let i = 0; i < text.length; i++) starts.push(i);
  return starts;
}

/** The offsets of a chip's stops, null when its text is no place for a
 *  caret: what {@link chipStops} answers, without the places. */
export function chipOffsets(chip: VDTChip): ChipOffsets | null {
  const written = writtenIn(chip);
  if (!written) return null;
  const { text, source } = written;
  if (text.length === 0) return { offsets: [0] };
  return { offsets: [...letterStarts(text).map((i) => source[i]!), source[source.length - 1]! + 1] };
}

/** Whether a chip's stops are the one of an empty chip (#1863): a place
 *  with no letters, before and after its box alike. */
export function isEmptyChip(stops: ChipOffsets): boolean {
  return stops.offsets.length === 1;
}

const CODE = new WeakMap<VDTChip, { mirrored: boolean; lang: string | undefined; stops: ChipStops }>();

/** Inline code keeps the letters of the label in the plain paragraph.
 * Its offsets count UTF-16 units from the segment's start. The paragraph
 * source map already knows the delimiters, links and emphasis around it. */
export function codeStops(chip: VDTChip, length: number, mirrored: boolean, lang?: string): ChipStops | undefined {
  if (chip.styleId !== INLINE_CODE_CHIP_STYLE || chip.blank || length === 0) return undefined;
  const held = CODE.get(chip);
  if (held && held.mirrored === mirrored && held.lang === lang && held.stops.offsets.at(-1) === length) return held.stops;
  const text = chip.runs.map((r) => r.text).join('');
  if (text.length !== length) return undefined;
  const stops = stopsOf(chip, { text }, mirrored, lang);
  CODE.set(chip, { mirrored, lang, stops });
  return stops;
}

function stopsOf(chip: VDTChip, written: { text: string; source?: number[] }, mirrored: boolean, lang: string | undefined): ChipStops {
  const { text, source } = written;
  // An empty chip: one stop, where its words begin (the middle of its box).
  if (text.length === 0) return { offsets: [0], xs: [chip.marginLeft + chip.borderWidth + chip.paddingX] };
  // Each run from where the painter sets it: after the box's margin, border
  // and padding, in the order the runs are painted.
  const left: number[] = [];
  let x = chip.marginLeft + chip.borderWidth + chip.paddingX;
  for (const k of chip.order ?? chip.runs.map((_, i) => i)) {
    left[k] = x;
    x += chip.runs[k]!.width;
  }
  // Where the letters of each run begin, measured once.
  const edges: Array<Float64Array | null | undefined> = [];
  // The side of character `at` (an index into the joined text) nearest the
  // start of its run's text, or the far side of the one before it.
  const edge = (at: number, far: boolean): number => {
    let first = 0;
    for (let k = 0; k < chip.runs.length; k++) {
      const run = chip.runs[k]!;
      const n = run.text.length;
      if (n > 0 && at < first + n) {
        const within = at - first + (far ? 1 : 0);
        const dx = (edges[k] ??= letterEdges(lang, run.text, run.fontString, run.width))?.[within] ?? (within / n) * run.width;
        return left[k]! + ((run.rtl === true) !== mirrored ? run.width - dx : dx);
      }
      first += n;
    }
    return x;
  };
  const starts = letterStarts(text);
  return {
    offsets: source ? [...starts.map((i) => source[i]!), source[source.length - 1]! + 1] : [...starts, text.length],
    xs: [...starts.map((i) => edge(i, false)), edge(text.length - 1, true)],
  };
}

interface BlockChips {
  stops: Map<number, ChipOffsets>;
  closed: Set<number>;
  written: Map<number, VDTChip>;
}

const CHIPS = new WeakMap<VDTBlock, BlockChips>();

function chipsOf(block: VDTBlock): BlockChips {
  let chips = CHIPS.get(block);
  if (chips) return chips;
  chips = { stops: new Map(), closed: new Set(), written: new Map() };
  for (const line of block.lines) lineChips(line, chips);
  CHIPS.set(block, chips);
  return chips;
}

/** The chips of a block that take a caret among their letters, by the
 *  plain offset of each chip's character. */
export function blockChips(block: VDTBlock): ReadonlyMap<number, ChipOffsets> {
  return chipsOf(block).stops;
}

/** The plain offsets of the chips of a block that take no caret among
 *  their letters: what they print is not read from the source in order (a
 *  blank, a letter the engine writes, a copy of an answer). */
export function closedChips(block: VDTBlock): ReadonlySet<number> {
  return chipsOf(block).closed;
}

/** The chips of a block that take a caret among their letters, as they
 *  were set: their words and where each character is in the source. */
export function writtenChips(block: VDTBlock): ReadonlyMap<number, VDTChip> {
  return chipsOf(block).written;
}

function lineChips(line: VDTLine, into: BlockChips): void {
  const segs = line.segments;
  if (!segs || line.plainStart === undefined) return;
  // A chip after a character its line does not print stands past it.
  const spans = line.unprinted ? plainSpans(line) : undefined;
  let plain = line.plainStart;
  for (let i = 0; i < segs.length; i++) {
    const seg = segs[i]!;
    const len = spans ? spans[i]!.len : segmentPlainLength(seg, i === segs.length - 1 && addsHyphen(line), opensWithRepeatedHyphen(line, i));
    if (spans) plain = line.plainStart + spans[i]!.start;
    if (seg.kind === 'chip' && seg.chip && len === 1 && seg.chip.styleId !== INLINE_CODE_CHIP_STYLE) {
      const stops = chipOffsets(seg.chip);
      if (stops) {
        into.stops.set(plain, stops);
        into.written.set(plain, seg.chip);
      } else into.closed.add(plain);
    }
    plain += len;
  }
}

/** The plain offset of stop `k` of a chip whose character is at `plain`:
 *  between the chip's own offset (before its box) and the next (after
 *  it), each stop its share of the way. */
export function chipPlain(plain: number, stops: ChipOffsets, k: number): number {
  return plain + (k + 1) / (stops.offsets.length + 1);
}

/** The stop of a chip a plain offset inside its character names; null at
 *  the chip's own offset and at the next. */
export function chipStopAt(plain: number, stops: ChipOffsets, at: number): number | null {
  const share = at - plain;
  if (!(share > 0 && share < 1)) return null;
  return Math.max(0, Math.min(stops.offsets.length - 1, Math.round(share * (stops.offsets.length + 1)) - 1));
}

/** The first stop of a chip at or after `rel`, a source offset counted
 *  from the chip's own: the last stop for what follows its words (the
 *  bracket that closes them, its attributes). */
export function chipStopFor(stops: ChipOffsets, rel: number): number {
  const k = stops.offsets.findIndex((o) => o >= rel);
  return k < 0 ? stops.offsets.length - 1 : k;
}

/** The stop of a chip nearest `dx`, px from the left of its segment,
 *  `width` wide: null when a side of the box is nearer than any of its
 *  letters (the point names the place before the box, or after it). */
export function chipStopNear(stops: ChipStops, dx: number, width: number): number | null {
  const best = nearestLetter(stops, dx);
  return Math.min(dx, width - dx) < Math.abs(stops.xs[best]! - dx) ? null : best;
}

/** A click in the padding of inline code names the nearest glyph boundary. */
export function nearestLetter(stops: ChipStops, dx: number): number {
  let best = 0;
  for (let k = 1; k < stops.xs.length; k++) if (Math.abs(stops.xs[k]! - dx) < Math.abs(stops.xs[best]! - dx)) best = k;
  return best;
}
