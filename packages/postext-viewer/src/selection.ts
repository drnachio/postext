/**
 * Selection arithmetic over the Markdown: ranges in order, the selected
 * text, and a caret step of one grapheme for the keyboard.
 */
import type { TextRange } from 'postext';
import type { CaretInput, ViewerCaret, ViewerSelectionEvent, ViewerSource } from './types.js';

export function ordered(anchor: number, focus: number): TextRange {
  return anchor <= focus ? { start: anchor, end: focus } : { start: focus, end: anchor };
}

export function sameRange(a: TextRange | null, b: TextRange | null): boolean {
  return a === b || (!!a && !!b && a.start === b.start && a.end === b.end);
}

export function selectedText(markdown: string | undefined, range: TextRange | null): string {
  if (!markdown || !range) return '';
  return markdown.slice(Math.max(0, range.start), Math.min(markdown.length, range.end));
}

export function sameCaret(a: ViewerCaret | null, b: ViewerCaret | null): boolean {
  return a === b || (!!a && !!b && a.anchor === b.anchor && a.focus === b.focus && a.affinity === b.affinity);
}

/** The range between a caret's anchor and focus; null when they are the
 *  same place. */
export function rangeOf(caret: ViewerCaret | null): TextRange | null {
  return caret && caret.anchor !== caret.focus ? ordered(caret.anchor, caret.focus) : null;
}

/** A caret as a host gives it, whole. */
export function readCaret(given: CaretInput | number | null): ViewerCaret | null {
  if (given === null) return null;
  if (typeof given === 'number') return { anchor: given, focus: given, affinity: 'downstream' };
  return { anchor: given.anchor ?? given.focus, focus: given.focus, affinity: given.affinity ?? 'downstream' };
}

/**
 * A selection as a host gives it: an anchor and a focus, or a range with
 * the end its focus is at. An empty range or null leaves the caret held
 * at its focus.
 */
export function readSelection(given: TextRange | CaretInput | null, held: ViewerCaret | null, backward = false): ViewerCaret | null {
  if (given && 'focus' in given) return readCaret(given);
  if (given && given.end > given.start) {
    return backward ? { anchor: given.end, focus: given.start, affinity: 'downstream' } : { anchor: given.start, focus: given.end, affinity: 'upstream' };
  }
  return held ? { ...held, anchor: held.focus } : null;
}

/** What `selectionchange` and `select` carry for the state held. */
export function selectionEvent(
  s: { selection: TextRange | null; caret: ViewerCaret | null; markdown: string | undefined; selectionRects: ReadonlyMap<number, ViewerSelectionEvent['rects']> },
  source: ViewerSource,
  pageIndex?: number,
): ViewerSelectionEvent {
  return {
    range: s.selection,
    text: selectedText(s.markdown, s.selection),
    rects: [...s.selectionRects.values()].flat(),
    anchor: s.caret?.anchor ?? null,
    focus: s.caret?.focus ?? null,
    source,
    ...(pageIndex !== undefined ? { pageIndex } : {}),
  };
}

let graphemes: Intl.Segmenter | null = null;

/** The offset one grapheme before or after `offset`. */
export function stepOffset(markdown: string, offset: number, direction: 1 | -1): number {
  if (direction < 0 && offset <= 0) return 0;
  if (direction > 0 && offset >= markdown.length) return markdown.length;
  graphemes ??= new Intl.Segmenter(undefined, { granularity: 'grapheme' });
  const from = Math.max(0, offset - 16);
  const to = Math.min(markdown.length, offset + 16);
  let before = from;
  for (const s of graphemes.segment(markdown.slice(from, to))) {
    const at = from + s.index;
    if (direction > 0 && at > offset) return at;
    if (direction < 0 && at >= offset) return before;
    before = at;
  }
  return direction > 0 ? to : before;
}
