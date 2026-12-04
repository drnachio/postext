/**
 * Selection arithmetic over the Markdown: ranges in order, the selected
 * text, and a caret step of one grapheme for the keyboard.
 */
import type { TextRange } from 'postext';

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
