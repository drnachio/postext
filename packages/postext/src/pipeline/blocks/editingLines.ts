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
import type { ContentBlock, InlineSpan } from '../../parse/index.js';
import { BREAK_PLACEHOLDER } from '../../parse/inlineFormatting.js';
import type { MeasuredBlock } from '../../measure/index.js';
import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { textWidth } from '../../measure/rich/tokens.js';

/** What an empty line is measured with: one letter every face has. */
const FILL = 'x';

const SPACE = 0x20;

/** The plain offsets of `text` where a line with nothing on it starts: the
 *  start of a text without characters or that opens with a forced break,
 *  and after a forced break that ends the text or meets another. */
function emptyLineStarts(text: string): number[] {
  const at: number[] = [];
  if (text === '' || text[0] === BREAK_PLACEHOLDER) at.push(0);
  for (let i = text.indexOf(BREAK_PLACEHOLDER); i !== -1; i = text.indexOf(BREAK_PLACEHOLDER, i + 1)) {
    if (i + 1 === text.length || text[i + 1] === BREAK_PLACEHOLDER) at.push(i + 1);
  }
  return at;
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
  const spans: InlineSpan[] = [];
  let next = 0;
  let offset = 0;
  for (const span of block.spans) {
    if (span.inserted) {
      spans.push(span);
      continue;
    }
    const end = offset + span.text.length;
    let from = 0;
    // A placeholder at a span's end goes before the span after it, or
    // after the text's last.
    while (next < starts.length && starts[next]! < end) {
      const cut = starts[next]! - offset;
      if (cut > from) spans.push(sliceSpan(span, from, cut));
      spans.push(fill);
      from = cut;
      next++;
    }
    if (from > 0) spans.push(sliceSpan(span, from, span.text.length));
    else if (span.text.length > 0) spans.push(span);
    offset = end;
  }
  while (next++ < starts.length) spans.push(fill);
  return { ...block, spans };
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
 * placeholder on its empty lines.
 */
export function editingMeasure(block: ContentBlock): { block: ContentBlock; formatted: boolean } {
  const text = block.text;
  let end = text.length;
  while (end > 0 && text.charCodeAt(end - 1) === SPACE) end--;
  if (end > 0 && end < text.length && !INNER_SPACES_RE.test(text.slice(0, end)) && emptyLineStarts(text).length === 0) {
    const spans = withoutEndSpaces(block.spans, text.length - end);
    if (spans) return { block: { ...block, text: text.slice(0, end), spans }, formatted: false };
  }
  return { block: withEmptyLineFills(block), formatted: true };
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

/**
 * The lines of a flagged block as cut by a measurer, set for the editing
 * layout: the placeholder lines emptied, the runs of spaces in single
 * spaces. Before the lines are mirrored, shifted, linked and stamped.
 */
export function settleEditingLines(measured: MeasuredBlock): MeasuredBlock {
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
 *  break after them, or undefined where the text goes on without either. */
export function editingSeparator(plain: string, lineEnd: number): number | undefined {
  let i = lineEnd;
  while (plain.charCodeAt(i) === SPACE) i++;
  if (plain[i] === BREAK_PLACEHOLDER) i++;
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
    if (idx >= raw.sourceMap.length) return raw.sourceEnd + bodyOffset;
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
