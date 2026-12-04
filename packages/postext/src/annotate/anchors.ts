/**
 * Text anchors (#1762): a range of a chapter's Markdown kept with its
 * words and some context, so that a note made against one version of the
 * text finds the same words in a later one, or says plainly that it
 * cannot. Pure string work, no layout and no DOM: a browser, a worker and
 * a server run the same search and find the same place.
 *
 * Offsets are UTF-16 indices in the Markdown file, front matter counted,
 * as `sourceAt` and `rangeRects` count them.
 */

/** A range of a Markdown file, `[start, end)`. */
export interface AnchorRange {
  start: number;
  end: number;
}

/** A range kept with its words and the text round them. */
export interface TextAnchor extends AnchorRange {
  /** The Markdown in the range when the anchor was made. */
  text: string;
  /** Up to `context` characters before the range, and after it. */
  before: string;
  after: string;
}

export interface TextAnchorOptions {
  /** Characters of context kept on each side. Default 32. */
  context?: number;
}

/** Where an anchor is in a Markdown file. */
export type AnchorResolution =
  /** At the offsets it says, with its text. */
  | ({ status: 'exact' } & AnchorRange)
  /** Elsewhere, at the only place its text fits with enough context. */
  | ({ status: 'moved' } & AnchorRange)
  /** Its text fits at several places and nothing tells them apart. */
  | { status: 'ambiguous'; candidates: AnchorRange[] }
  /** Its text is nowhere to be found. */
  | { status: 'orphaned' };

export const DEFAULT_ANCHOR_CONTEXT = 32;

const isHigh = (c: number) => c >= 0xd800 && c <= 0xdbff;
const isLow = (c: number) => c >= 0xdc00 && c <= 0xdfff;

/** `from`, moved off the second half of a surrogate pair. */
function snapStart(text: string, from: number): number {
  return from > 0 && from < text.length && isLow(text.charCodeAt(from)) && isHigh(text.charCodeAt(from - 1)) ? from + 1 : from;
}

/** `to`, moved off the second half of a surrogate pair. */
function snapEnd(text: string, to: number): number {
  return to > 0 && to < text.length && isLow(text.charCodeAt(to)) && isHigh(text.charCodeAt(to - 1)) ? to - 1 : to;
}

/**
 * An anchor for `range` of `markdown`: its text and up to `context`
 * characters on each side (never half a surrogate pair). A reversed range
 * is put the right way round; offsets past the file are clamped to it.
 */
export function textAnchor(markdown: string, range: AnchorRange, options?: TextAnchorOptions): TextAnchor {
  const context = Math.max(0, options?.context ?? DEFAULT_ANCHOR_CONTEXT);
  const start = Math.max(0, Math.min(markdown.length, Math.min(range.start, range.end)));
  const end = Math.max(start, Math.min(markdown.length, Math.max(range.start, range.end)));
  const from = snapStart(markdown, Math.max(0, start - context));
  const to = snapEnd(markdown, Math.min(markdown.length, end + context));
  return { start, end, text: markdown.slice(start, end), before: markdown.slice(from, start), after: markdown.slice(end, to) };
}

/** Every index where `needle` starts in `haystack`, overlapping ones too. */
function occurrences(haystack: string, needle: string, limit = 64): number[] {
  const out: number[] = [];
  if (needle.length === 0) return out;
  let at = haystack.indexOf(needle);
  while (at !== -1 && out.length < limit) {
    out.push(at);
    at = haystack.indexOf(needle, at + 1);
  }
  return out;
}

/** Whether the anchor is still where it says, with its context. */
function inPlace(markdown: string, a: TextAnchor): boolean {
  if (markdown.slice(a.start, a.end) !== a.text) return false;
  return markdown.slice(a.start - a.before.length, a.start) === a.before
    && markdown.slice(a.end, a.end + a.after.length) === a.after
    && a.start - a.before.length >= 0;
}

/** The context lengths tried, longest first: the anchor's own, then
 *  halved while at least `min` characters, then none (the text alone). */
function contextSteps(a: TextAnchor, min: number): Array<[number, number]> {
  const steps: Array<[number, number]> = [];
  for (let k = Math.max(a.before.length, a.after.length); k > 0 && k >= min; k = Math.floor(k / 2)) {
    steps.push([Math.min(k, a.before.length), Math.min(k, a.after.length)]);
  }
  if (a.text.length > 0) steps.push([0, 0]);
  return steps;
}

export interface ResolveAnchorOptions {
  /** The shortest context, per side, a search with context uses before it
   *  tries the text alone. Default 4. */
  minContext?: number;
}

/**
 * Where `anchor` is in `markdown`. First where it says, if its text and
 * its context are still there (`exact`). Else the one place of the file
 * where its context and its text appear together, trying shorter context
 * when the whole of it is not found, and last the text alone (`moved`).
 * It never picks between two places: as soon as a search finds more than
 * one, the answer is `ambiguous` with the candidates. `orphaned` when the
 * text is nowhere (an empty anchor, an insertion point, is found by its
 * context only).
 */
export function resolveAnchor(markdown: string, anchor: TextAnchor, options?: ResolveAnchorOptions): AnchorResolution {
  if (inPlace(markdown, anchor)) return { status: 'exact', start: anchor.start, end: anchor.end };
  const min = Math.max(0, options?.minContext ?? 4);
  for (const [b, f] of contextSteps(anchor, min)) {
    const before = anchor.before.slice(anchor.before.length - b);
    const after = anchor.after.slice(0, f);
    const needle = before + anchor.text + after;
    if (needle.length === 0) continue;
    const found = occurrences(markdown, needle);
    if (found.length === 0) continue;
    const ranges = found.map((at) => ({ start: at + before.length, end: at + before.length + anchor.text.length }));
    if (ranges.length === 1) {
      const [only] = ranges;
      const same = only!.start === anchor.start && only!.end === anchor.end;
      return { status: same ? 'exact' : 'moved', ...only! };
    }
    return { status: 'ambiguous', candidates: ranges };
  }
  return { status: 'orphaned' };
}
