// The ends of a source line (#1805). The space and the tab are
// indentation where a line begins and nothing where it ends; with them go
// the characters that are no text at all (a carriage return, a form feed,
// a byte order mark, a line or paragraph separator). The ideographic
// space (U+3000) goes with them in print, as it always has: a Chinese or
// Japanese source typed with it where its paragraphs begin is indented by
// the configuration alone. Every other space Unicode has (the no-break
// space, the em space, the thin space) is text wherever it is written, so
// `String.prototype.trim`, which takes them all, is not what reads a line.

const SPACE = 0x20;
const IDEOGRAPHIC_SPACE = 0x3000;

function isEdge(c: number): boolean {
  return c === SPACE || c === 0x09 || c === IDEOGRAPHIC_SPACE || c === 0x0a || c === 0x0d || c === 0x0b || c === 0x0c || c === 0xfeff || c === 0x2028 || c === 0x2029;
}

/** `line` without its indentation. */
export function trimLineStart(line: string): string {
  let a = 0;
  while (a < line.length && isEdge(line.charCodeAt(a))) a++;
  return a === 0 ? line : line.slice(a);
}

/** `line` without the spaces and tabs that end it. */
export function trimLineEnd(line: string): string {
  let b = line.length;
  while (b > 0 && isEdge(line.charCodeAt(b - 1))) b--;
  return b === line.length ? line : line.slice(0, b);
}

/** `line` without its indentation and the spaces and tabs that end it. */
export function trimLine(line: string): string {
  return trimLineEnd(trimLineStart(line));
}

/** Whether `line` holds no text: nothing, or what is no text at its ends. */
export function isBlankLine(line: string): boolean {
  for (let i = 0; i < line.length; i++) if (!isEdge(line.charCodeAt(i))) return false;
  return true;
}

/** Where the typed text of `text` begins in the editing layout, `text`
 *  being the start of a block's text in its source line: the spaces and
 *  ideographic spaces it opens with are typed, each with its place, and
 *  what stands before the last tab among them is indentation still. */
export function typedStart(text: string): number {
  let a = 0;
  let from = 0;
  while (a < text.length && isEdge(text.charCodeAt(a))) {
    const c = text.charCodeAt(a);
    a++;
    if (c !== SPACE && c !== IDEOGRAPHIC_SPACE) from = a;
  }
  return from;
}

/** `text` from where its typed text begins ({@link typedStart}). */
export function openingSpaces(text: string): string {
  const from = typedStart(text);
  return from === 0 ? text : text.slice(from);
}
