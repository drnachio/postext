// The source a line break written as trailing spaces takes (#2431): two
// spaces or more ending a line, with the line feed (or CRLF) after them.

/** The length of the trailing-space break at `i` in `markdown` (the spaces
 *  and the line feed), or 0 when none starts there. `end` bounds the run. */
export function spaceBreakAt(markdown: string, i: number, end: number): number {
  if (markdown[i] !== ' ' || markdown[i + 1] !== ' ') return 0;
  let j = i + 2;
  while (j < end && markdown[j] === ' ') j++;
  if (markdown[j] === '\r' && markdown[j + 1] === '\n') return j + 2 - i;
  return markdown[j] === '\n' ? j + 1 - i : 0;
}
