// The editing layout's reading of a text (`ParseOptions.editing`, #1788):
// what a person typed on the page that a book does not print, and the
// parser keeps so that the layout can give it a place.
//
// Spaces. Every space of a paragraph, a heading, a list item or a
// quotation stays in the block's text with its place in the source: the
// second of two, the ones before a line's end, and the ones the block
// opens with (#1805: after its marker, or where a paragraph's first line
// begins). The spaces that open any later source line are indentation, as
// ever, and so are the ones between a backslash and the end of its line. A
// blank line that is an empty paragraph holds the spaces typed on it.
//
// Empty paragraphs. Paragraphs are joined by one blank line (two line
// feeds), and what lies between two joins may be empty: `One`, three blank
// lines, `Two` is `One`, an empty paragraph, `Two`; 2N + 1 blank lines hold
// N empty paragraphs, and an even count reads as the odd count below it. A
// text that ends in a blank line ends in an empty paragraph, and one that
// opens with two blank lines opens with one. The empty paragraph is the
// blank line between the two joins: its place in the source is that
// line's.
//
// Forced breaks. A backslash that ends a paragraph's last line, with a
// line feed after it, is a forced break with an empty line after it; a
// break that opens a paragraph or follows another leaves an empty line
// too.
//
// Spaces after a forced break (#1809). The line a forced break opens
// begins with what was typed there: the spaces a source line begins with
// after a line that ends in a backslash (in a quotation, after its `>`
// and the one space of the mark), and the spaces after `\\` on its line
// past the first, which ends the break as it does in print.
import type { ContentBlock } from './types.js';
import { BREAK_PLACEHOLDER } from './inlineFormatting.js';
import { isBlankLine, openingSpaces, trimLineEnd, trimLineStart } from './edges.js';

/** A source line of a block as the editing layout reads it: its
 *  indentation off, the spaces that end it kept, unless it ends in a
 *  backslash (a forced break takes the spaces after it). `opens`: the
 *  block's text begins on it, or the line after a forced break does
 *  (#1809), and the spaces it begins with are text. `last`: the block
 *  ends on it. */
export function typedLine(rawLine: string, opens = false, last = false): string {
  const line = opens ? openingSpaces(rawLine) : trimLineStart(rawLine);
  const ended = trimLineEnd(line);
  if (!ended.endsWith('\\')) return line;
  // On a block's last line the spaces after `\\` are the ones typed on
  // the line that break opens (#1809).
  return last && ended.endsWith('\\\\') && line.length > ended.length + 1 ? line : ended;
}

/** The spaces typed on the blank line `rawLine` (#1809), the one after a
 *  line that ends in a forced break: what the line that break opens holds.
 *  Empty when the line holds none. */
export function typedOnBlankLine(rawLine: string): string {
  let text = '';
  const line = openingSpaces(rawLine);
  for (let i = 0; i < line.length; i++) if (line.charCodeAt(i) === 0x20 || line.charCodeAt(i) === 0x3000) text += line[i];
  return text;
}

const KEPT_SPACES_RE = /^ | {2}| $/;
const KEPT_BREAKS_RE = new RegExp(` ${BREAK_PLACEHOLDER}|${BREAK_PLACEHOLDER} |^${BREAK_PLACEHOLDER}|${BREAK_PLACEHOLDER}$|${BREAK_PLACEHOLDER}{2}`);

/** Whether a block's text holds spaces only the editing layout keeps: two
 *  in a row, or one at either end. */
export function keepsSpaces(text: string): boolean {
  return KEPT_SPACES_RE.test(text);
}

/** Whether a paragraph, list item or quotation read in the editing layout
 *  holds what only it keeps (`ContentBlock.editing`): no text, spaces in a
 *  row or at an end of a line, a forced break with an empty line beside
 *  it. */
export function keepsTyped(text: string): boolean {
  return text === '' || KEPT_SPACES_RE.test(text) || KEPT_BREAKS_RE.test(text);
}

/** Whether blank line `i` of `rawLines` is an empty paragraph: in its run
 *  of blank lines, the second, fourth… after a line of text (the first,
 *  third… of a run that opens the text), with a blank line after it or the
 *  end of the text. */
export function isEmptyParagraphLine(rawLines: readonly string[], i: number): boolean {
  if (i + 1 < rawLines.length && !isBlankLine(rawLines[i + 1]!)) return false;
  let start = i;
  while (start > 0 && isBlankLine(rawLines[start - 1]!)) start--;
  return (i - start) % 2 === (start === 0 ? 0 : 1);
}

/** The empty paragraph that blank line `i` is (see
 *  {@link isEmptyParagraphLine}). The spaces and ideographic spaces typed
 *  on the line (`rawLine`) are its text, each with its place (#1805). */
export function emptyParagraph(sourceStart: number, sourceEnd: number, rawLine = ''): ContentBlock {
  const sourceMap: number[] = [];
  let text = '';
  for (let i = 0; i < rawLine.length; i++) {
    const c = rawLine.charCodeAt(i);
    if (c !== 0x20 && c !== 0x3000) continue;
    sourceMap.push(sourceStart + i);
    text += rawLine[i];
  }
  return { type: 'paragraph', text, spans: [{ text, bold: false, italic: false }], sourceStart, sourceEnd, sourceMap, editing: true };
}

/**
 * The source range of a block read from lines, and its flag: as read
 * (`sourceStart` to `sourceEnd`) without the option. With it, a block that
 * ends in a forced break reaches past the line feed of that break (to
 * `nextLineStart`), where the empty line after the break is typed into,
 * and a block that keeps something is flagged.
 */
export function typedEnd(editing: boolean | undefined, text: string, sourceStart: number, sourceEnd: number, nextLineStart: number | undefined): Pick<ContentBlock, 'sourceStart' | 'sourceEnd' | 'editing'> {
  if (!editing || !keepsTyped(text)) return { sourceStart, sourceEnd };
  const end = text.endsWith(BREAK_PLACEHOLDER) && nextLineStart !== undefined ? nextLineStart : sourceEnd;
  return { sourceStart, sourceEnd: end, editing: true };
}
