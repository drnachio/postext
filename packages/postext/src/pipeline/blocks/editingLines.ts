// The lines of the editing layout (`PostextContent.editing`, #1788): what
// a block the parser flagged (`ContentBlock.editing`) needs on top of the
// lines every block gets. A block without the flag never comes here, so a
// text that keeps nothing is laid out as it is without the option.
//
// Empty lines. The breakers set no line for a paragraph without text, nor
// for a forced break with nothing after it. Such a line is measured
// through a placeholder (a span the layout adds, `inserted`, on a line of
// its own) and the placeholder is emptied once the lines are cut: the line
// stays, with its leading, its indent and its place in the measure, and
// holds one segment without text or width, which the renderers and the
// geometry place by the block's alignment.
//
// Spaces in a row. The breakers take a run of spaces as one space as wide
// as the run. Inside a line it is cut back into its spaces, so that a
// justified line gives each its share and the caret stops between them.
//
// Spaces at a line's end. The breakers drop them, and the line's breaks
// and justification are those of the text without them. Each line says
// how many hang past its end and how far each advances
// (`VDTLine.hangingSpaces`), for the caret and the selection.
//
// Spaces a block opens with (#1805). The breakers drop them too. They are
// measured as no-break spaces, which a line keeps where it starts, each as
// wide as a space and never stretched, and set back to spaces once the
// lines are cut. A line that holds nothing but spaces is an empty line
// whose spaces hang.
//
// Spaces after a forced break (#1809). The line a forced break opens is
// broken on its own, as a paragraph is, so the spaces typed where it
// begins go the same way: no-break spaces while the lines are cut, spaces
// again once they are.
import type { ContentBlock, InlineSpan } from '../../parse/index.js';
import { BREAK_PLACEHOLDER } from '../../parse/inlineFormatting.js';
import type { MeasuredBlock } from '../../measure/index.js';
import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { textWidth } from '../../measure/rich/tokens.js';

/** What an empty line is measured with: one letter every face has. */
const FILL = 'x';

const SPACE = 0x20;
const NO_BREAK_SPACE = '\u00a0';

/** How many spaces `text` opens with. */
function openingSpaces(text: string): number {
  let n = 0;
  while (text.charCodeAt(n) === SPACE) n++;
  return n;
}

/** The plain offsets of `text` where a line with nothing on it starts: the
 *  start of a text without characters, or that opens with a forced break
 *  or holds only spaces before it, and after a forced break that ends the
 *  text or meets another. */
function emptyLineStarts(text: string): number[] {
  const at: number[] = [];
  const lead = openingSpaces(text);
  if (lead === text.length || text[lead] === BREAK_PLACEHOLDER) at.push(0);
  for (let i = text.indexOf(BREAK_PLACEHOLDER); i !== -1; i = text.indexOf(BREAK_PLACEHOLDER, i + 1)) {
    const next = i + 1 + spacesAt(text, i + 1);
    if (next === text.length || text[next] === BREAK_PLACEHOLDER) at.push(i + 1);
  }
  return at;
}

/** How many spaces `text` holds from `from` on. */
function spacesAt(text: string, from: number): number {
  let n = 0;
  while (text.charCodeAt(from + n) === SPACE) n++;
  return n;
}

/** The spaces typed where a line begins after each forced break of
 *  `text`, in order (#1809): none where the line holds nothing else, and
 *  its spaces hang. */
function brokenLineSpaces(text: string): number[] {
  const counts: number[] = [];
  for (let i = text.indexOf(BREAK_PLACEHOLDER); i !== -1; i = text.indexOf(BREAK_PLACEHOLDER, i + 1)) {
    const n = spacesAt(text, i + 1);
    const next = i + 1 + n;
    counts.push(next === text.length || text[next] === BREAK_PLACEHOLDER ? 0 : n);
  }
  return counts;
}

/** Characters `[from, to)` of `span`, its links cut to them. */
function sliceSpan(span: InlineSpan, from: number, to: number): InlineSpan {
  const part: InlineSpan = { ...span, text: span.text.slice(from, to) };
  if (span.links) {
    const links = span.links
      .filter((l) => l.end > from && l.start < to)
      .map((l) => ({ ...l, start: Math.max(0, l.start - from), end: Math.min(to, l.end) - from }));
    if (links.length > 0) part.links = links;
    else delete part.links;
  }
  return part;
}

/**
 * `block` as the measurers take it: a placeholder span wherever one of its
 * lines would hold nothing (see the module comment). Its text is the
 * block's own: a span the layout adds is no character of it. Returns
 * `block` itself when every line holds something.
 */
export function withEmptyLineFills(block: ContentBlock): ContentBlock {
  const starts = emptyLineStarts(block.text);
  if (starts.length === 0) return block;
  const fill: InlineSpan = { text: FILL, bold: false, italic: false, inserted: true };
  // Each placeholder after a break is named by the break's rank: the
  // spans are walked by their own text, and one set whole (a reference, a
  // citation) holds other characters than the block's text does at its
  // place, so an offset of the text would drift inside them (#1867).
  const afterBreak = new Set<number>();
  let leading = false;
  for (const at of starts) {
    if (at === 0) leading = true;
    else afterBreak.add(breaksBefore(block.text, at));
  }
  const spans: InlineSpan[] = [];
  let rank = 0;
  let placed = 0;
  for (const span of block.spans) {
    if (span.inserted) {
      spans.push(span);
      continue;
    }
    if (leading) {
      spans.push(fill);
      leading = false;
      placed++;
    }
    let from = 0;
    for (let k = span.text.indexOf(BREAK_PLACEHOLDER); k !== -1; k = span.text.indexOf(BREAK_PLACEHOLDER, k + 1)) {
      if (!afterBreak.has(++rank)) continue;
      spans.push(sliceSpan(span, from, k + 1), fill);
      from = k + 1;
      placed++;
    }
    if (from > 0) {
      if (from < span.text.length) spans.push(sliceSpan(span, from, span.text.length));
    } else if (span.text.length > 0) spans.push(span);
  }
  // A placeholder no span's text took goes after the text's last.
  while (placed++ < starts.length) spans.push(fill);
  return { ...block, spans };
}

/** How many forced breaks `text` holds before `at`. */
function breaksBefore(text: string, at: number): number {
  let n = 0;
  for (let i = text.indexOf(BREAK_PLACEHOLDER); i !== -1 && i < at; i = text.indexOf(BREAK_PLACEHOLDER, i + 1)) n++;
  return n;
}

/** `block` with the `count` spaces its text opens with, and the `broken`
 *  ones after each of its forced breaks, as no-break spaces: what a line
 *  keeps where it starts. */
function withOpeningSpaces(block: ContentBlock, count: number, broken: readonly number[]): ContentBlock {
  const text = block.text.split('');
  for (let k = 0; k < count; k++) text[k] = NO_BREAK_SPACE;
  let n = 0;
  for (let i = block.text.indexOf(BREAK_PLACEHOLDER); i !== -1; i = block.text.indexOf(BREAK_PLACEHOLDER, i + 1)) {
    for (let k = 0; k < (broken[n] ?? 0); k++) text[i + 1 + k] = NO_BREAK_SPACE;
    n++;
  }
  // The spans are walked by their own text: one set whole (a reference)
  // holds other characters than the block's text does at its place.
  let left = count;
  let nth = 0;
  const spans = block.spans.map((span) => {
    if (span.inserted || (left === 0 && !span.text.includes(BREAK_PLACEHOLDER))) return span;
    const chars = span.text.split('');
    let changed = false;
    for (let k = 0; k < chars.length; k++) {
      if (chars[k] === BREAK_PLACEHOLDER) left = broken[nth++] ?? 0;
      else if (left > 0 && chars[k] === ' ') {
        chars[k] = NO_BREAK_SPACE;
        left--;
        changed = true;
      } else left = 0;
    }
    return changed ? { ...span, text: chars.join('') } : span;
  });
  return { ...block, text: text.join(''), spans };
}

/** A run of spaces, or a space before a forced break: spaces a line of
 *  the block's body keeps. */
const INNER_SPACES_RE = new RegExp(` {2}| ${BREAK_PLACEHOLDER}`);

/**
 * How a flagged block goes to the measurers. One that keeps nothing but
 * the spaces at its end goes without them, down the path it would take
 * had they not been typed: the plain and the formatted measurers do not
 * break every paragraph alike, and a space typed at a paragraph's end
 * must not set its lines another way. Any other (a run of spaces inside
 * it, spaces before a forced break, an empty line) is set by the
 * formatted measurer (`formatted`), which keeps its spaces, with a
 * placeholder on its empty lines. The spaces the text opens with
 * (`opening` of them) go as no-break spaces down either path: one typed
 * where a paragraph begins moves its text and sets its lines no other way.
 */
export function editingMeasure(block: ContentBlock): { block: ContentBlock; formatted: boolean; opening: number; broken: number[] } {
  const text = block.text;
  const empty = emptyLineStarts(text).length > 0;
  // The spaces of a first line that holds nothing else hang after it.
  const opening = empty && emptyLineStarts(text)[0] === 0 ? 0 : openingSpaces(text);
  const broken = brokenLineSpaces(text);
  const opened = opening > 0 || broken.some((n) => n > 0) ? withOpeningSpaces(block, opening, broken) : block;
  let end = text.length;
  while (end > 0 && text.charCodeAt(end - 1) === SPACE) end--;
  if (end > 0 && (end < text.length || opening > 0) && !INNER_SPACES_RE.test(text.slice(opening, end)) && !empty) {
    if (end === text.length) return { block: opened, formatted: false, opening, broken };
    const spans = withoutEndSpaces(opened.spans, text.length - end);
    if (spans) return { block: { ...opened, text: opened.text.slice(0, end), spans }, formatted: false, opening, broken };
  }
  return { block: withEmptyLineFills(withoutSpacesBeforeBreaks(opened)), formatted: true, opening, broken };
}

/** The spaces right before a forced break, in `text`: the indices. */
function spacesBeforeBreaks(text: string): Set<number> {
  const gone = new Set<number>();
  for (let i = text.indexOf(BREAK_PLACEHOLDER); i !== -1; i = text.indexOf(BREAK_PLACEHOLDER, i + 1)) {
    for (let k = i - 1; k >= 0 && text.charCodeAt(k) === SPACE; k--) gone.add(k);
  }
  return gone;
}

/** `span` without the characters at `gone` (indices of its text), its
 *  links moved with the text. */
function withoutChars(span: InlineSpan, gone: ReadonlySet<number>): InlineSpan {
  const before = (at: number): number => {
    let n = 0;
    for (const k of gone) if (k < at) n++;
    return n;
  };
  const text = [...span.text].filter((_, k) => !gone.has(k)).join('');
  const part: InlineSpan = { ...span, text };
  if (span.links) part.links = span.links.map((l) => ({ ...l, start: l.start - before(l.start), end: l.end - before(l.end) }));
  return part;
}

/**
 * `block` without the spaces typed right before each forced break (#1867):
 * the break takes them, and they hang past the end of the line it ends
 * (`stampHangingSpaces`, read from the block's own text). Measured with
 * them, a line that the spaces make too wide breaks at the space instead,
 * and the forced break then opens a line with nothing on it. The lines'
 * places are read against the block's own text, which keeps them. The
 * spans are walked by their own text (a reference holds other
 * characters than the block's text does at its place), from the last: a
 * span may end in the spaces before a break the next one opens with.
 */
export function withoutSpacesBeforeBreaks(block: ContentBlock): ContentBlock {
  const gone = spacesBeforeBreaks(block.text);
  if (gone.size === 0) return block;
  const text = [...block.text].filter((_, k) => !gone.has(k)).join('');
  const sourceMap = block.sourceMap.length === block.text.length ? block.sourceMap.filter((_, k) => !gone.has(k)) : block.sourceMap;
  const spans = [...block.spans];
  let taking = false;
  for (let s = spans.length - 1; s >= 0; s--) {
    const span = spans[s]!;
    if (span.inserted) continue;
    const drop = new Set<number>();
    for (let k = span.text.length - 1; k >= 0; k--) {
      const c = span.text.charCodeAt(k);
      if (span.text[k] === BREAK_PLACEHOLDER) taking = true;
      else if (taking && c === SPACE) drop.add(k);
      else taking = false;
    }
    if (drop.size > 0) spans[s] = withoutChars(span, drop);
  }
  return { ...block, text, sourceMap, spans: spans.filter((span) => span.text.length > 0 || span.inserted) };
}

/** `spans` without the `count` spaces that end their text, or undefined
 *  when the text's last characters are not in spans of their own text. */
function withoutEndSpaces(spans: readonly InlineSpan[], count: number): InlineSpan[] | undefined {
  const out = [...spans];
  for (let i = out.length - 1; i >= 0 && count > 0; i--) {
    const span = out[i]!;
    if (span.inserted) continue;
    const cut = Math.min(count, span.text.length);
    const keep = span.text.length - cut;
    if (span.text.slice(keep).trim() !== '') return undefined;
    if (keep === 0 && out.length > 1) out.splice(i, 1);
    else out[i] = sliceSpan(span, 0, keep);
    count -= cut;
  }
  return count === 0 ? out : undefined;
}

/** Whether `line` is one measured through the placeholder alone. */
function isFillLine(line: VDTLine): boolean {
  const segs = line.segments;
  if (!segs) return false;
  let fills = 0;
  for (const seg of segs) {
    if (seg.kind === 'space') continue;
    if (!seg.inserted || seg.text !== FILL) return false;
    fills++;
  }
  return fills === 1;
}

/** `line`'s segments with every run of spaces as one segment a space, and
 *  its paint order (`order`) counted over them: the spaces of a run set
 *  right to left are advanced through from its last to its first. */
function splitSpaceRuns(line: VDTLine): void {
  const segs = line.segments;
  if (!segs || !segs.some((s) => s.kind === 'space' && s.text.length > 1 && /^ +$/.test(s.text))) return;
  const out: VDTLineSegment[] = [];
  const firstOf: number[] = [];
  const countOf: number[] = [];
  for (const seg of segs) {
    firstOf.push(out.length);
    const n = seg.kind === 'space' && /^ +$/.test(seg.text) ? seg.text.length : 1;
    countOf.push(n);
    if (n === 1) out.push(seg);
    else for (let i = 0; i < n; i++) out.push({ ...seg, text: ' ', width: seg.width / n });
  }
  if (line.order && line.order.length === segs.length) {
    line.order = line.order.flatMap((i) => Array.from({ length: countOf[i]! }, (_, k) => firstOf[i]! + (segs[i]!.rtl ? countOf[i]! - 1 - k : k)));
  }
  line.segments = out;
}

/** Whether `seg` is a plain run of text: one whose characters carry
 *  nothing counted by their place in it. */
function isPlainRun(seg: VDTLineSegment): boolean {
  return seg.kind === 'text' && !seg.runs && !seg.kashida && !seg.ruby && !seg.kunten && !seg.warichu && !seg.cjkMarks && !seg.charStyle
    && seg.sourceText === undefined && seg.tracking === undefined && !seg.tcy && !seg.stacked && !seg.tab && seg.refResourceId === undefined;
}

/** The first `count` characters of `line`, measured as no-break spaces
 *  (`withOpeningSpaces`), as the spaces they are, in a segment of their
 *  own: a measurer glues them to the word after them, and a caret is
 *  placed inside a segment by its share of the characters, so a space
 *  left in the word's segment would stand as wide as one of its letters.
 *  `advance` is the width of one of them in the block's face. */
function restoreOpeningSpaces(line: VDTLine, count: number, advance: number): void {
  if (!line.text.startsWith(NO_BREAK_SPACE)) return;
  const spaces = (text: string, n: number): string => ' '.repeat(n) + text.slice(n);
  const lead = (text: string, most: number): number => {
    let n = 0;
    while (n < most && text[n] === NO_BREAK_SPACE) n++;
    return n;
  };
  line.text = spaces(line.text, lead(line.text, count));
  const segs = line.segments;
  if (!segs) return;
  let left = count;
  let split = -1;
  // The segments are the measurer's own, kept for the next layout.
  const out: VDTLineSegment[] = [];
  for (const seg of segs) {
    const n = left === 0 || seg.inserted || seg.leader !== undefined ? 0 : lead(seg.text, left);
    if (n === 0) {
      out.push(seg);
      continue;
    }
    left = n === seg.text.length ? left - n : 0;
    const width = Math.min(n * advance, seg.width);
    if (n === seg.text.length || !isPlainRun(seg) || !(width > 0)) {
      out.push({ ...seg, text: spaces(seg.text, n) });
      continue;
    }
    split = out.length;
    out.push({ ...seg, text: ' '.repeat(n), width }, { ...seg, text: seg.text.slice(n), width: seg.width - width });
  }
  // The paint order (`order`: the visual one, left to right) counts the
  // two halves: the spaces before their word, or after it where the run
  // is set right to left. A line without one is painted as written.
  if (split >= 0 && (line.order?.length === segs.length || (!line.order && out[split]!.rtl))) {
    const rtl = out[split]!.rtl === true;
    const order = line.order ?? segs.map((_, i) => i);
    line.order = order.flatMap((i) => (i < split ? [i] : i > split ? [i + 1] : rtl ? [i + 1, i] : [i, i + 1]));
  }
  line.segments = out;
}

/**
 * The lines of a flagged block as cut by a measurer, set for the editing
 * layout: the placeholder lines emptied, the runs of spaces in single
 * spaces, the `opening` spaces the text opens with and the `broken` ones
 * after each forced break as spaces again, each as wide as a no-break
 * space of the block's face (`font`, `tracking`).
 * Before the lines are mirrored, shifted, linked and stamped.
 */
export function settleEditingLines(measured: MeasuredBlock, opening = 0, font = '', tracking = 0, broken: readonly number[] = []): MeasuredBlock {
  const advance = font === '' ? 0 : textWidth(NO_BREAK_SPACE, font, false) + tracking;
  if (opening > 0 && measured.lines.length > 0) restoreOpeningSpaces(measured.lines[0]!, opening, advance);
  // The line after the nth forced break is the one after the nth line
  // that ends at one (`hardBreak`).
  let nth = 0;
  for (let i = 0; i + 1 < measured.lines.length && nth < broken.length; i++) {
    if (!measured.lines[i]!.hardBreak) continue;
    if (broken[nth]! > 0) restoreOpeningSpaces(measured.lines[i + 1]!, broken[nth]!, advance);
    nth++;
  }
  for (const line of measured.lines) {
    if (isFillLine(line)) {
      line.segments = [{ kind: 'text', text: '', width: 0, inserted: true }];
      line.text = '';
      line.bbox = { ...line.bbox, width: 0 };
      delete line.order;
      continue;
    }
    splitSpaceRuns(line);
  }
  return measured;
}

/** How many characters after a line of a flagged block are not the next
 *  line's (`stampSourceRanges`): the spaces that follow it and the forced
 *  break after them, or the line feed that ends a line of verse (#1860),
 *  or undefined where the text goes on without either. */
export function editingSeparator(plain: string, lineEnd: number): number | undefined {
  let i = lineEnd;
  while (plain.charCodeAt(i) === SPACE) i++;
  if (plain[i] === BREAK_PLACEHOLDER || plain[i] === '\n') i++;
  return i > lineEnd ? i - lineEnd : undefined;
}

/**
 * Stamps `hangingSpaces` on the lines of a flagged block, once their plain
 * ranges are known: the spaces after a line's last character that are not
 * the next line's, each as wide as a space of the block's face (`font`,
 * with its `tracking`). Before a forced break and at the text's end all of
 * them hang; where the text wraps, the caret after the last one opens the
 * next line, so one fewer does. An empty line carries the stamp too,
 * without spaces: its selection is one advance wide.
 *
 * `plain` is the text the lines' plain offsets index: `raw`'s, after the
 * prefix the layout set before it (a heading's number). A line's place in
 * the source then reaches past its hanging spaces, and the last line's to
 * the block's end, so the block's own range holds every space typed in it.
 */
export function stampHangingSpaces(lines: readonly VDTLine[], plain: string, raw: ContentBlock, bodyOffset: number, font: string, tracking: number): void {
  const advance = textWidth(' ', font, false) + tracking;
  const prefix = plain.length - raw.text.length;
  const toSource = (p: number): number => {
    const idx = p - prefix;
    if (idx >= raw.sourceMap.length) return (raw.breakEnd ?? raw.sourceEnd) + bodyOffset;
    return (idx <= 0 ? raw.sourceStart : raw.sourceMap[idx]!) + bodyOffset;
  };
  for (let li = 0; li < lines.length; li++) {
    const line = lines[li]!;
    if (line.plainStart === undefined || line.plainEnd === undefined) continue;
    const limit = li + 1 < lines.length ? lines[li + 1]!.plainStart ?? line.plainEnd : plain.length;
    let spaces = 0;
    while (line.plainEnd + spaces < limit && plain.charCodeAt(line.plainEnd + spaces) === SPACE) spaces++;
    const wraps = li + 1 < lines.length && line.plainEnd + spaces === limit;
    const count = wraps ? Math.max(0, spaces - 1) : spaces;
    if (count === 0 && line.plainEnd > line.plainStart) continue;
    line.hangingSpaces = { count, advance };
    line.sourceEnd = toSource(line.plainEnd + count);
  }
}
