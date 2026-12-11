// Thematic breaks (#1950): three or more `-`, `*` or `_` alone on a line,
// spaces between them allowed.

/** A thematic break line (CommonMark §4.1): up to three spaces in, then
 *  three or more of one of `-`, `*`, `_`, with spaces or tabs between. */
export const THEMATIC_BREAK_RE = /^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$/;

/** Whether `line` is a thematic break. */
export function isThematicBreak(line: string): boolean {
  return THEMATIC_BREAK_RE.test(line.replace(/\r$/, ''));
}
