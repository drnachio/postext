// Backslash escapes for the block markers a line of text can begin with
// (#1795): `\-`, `\#`, `\>`, a fence's colons (`\:::`) and an ordered
// item's delimiter (`1\.`, `1\)`) set the marker as text, as in CommonMark.
// `\*`, `\+`, `` \` `` and `\~` are inline escapes already (see
// `inlineFormatting/markup.ts`), so a bullet and a code fence need nothing
// of their own.
//
// The line is not a list item, a heading, a quotation or a fence to begin
// with: its first character is a backslash, or a backslash stands between
// the digits and their delimiter. What is left to do is to drop that
// backslash from the text. The marker goes behind the placeholder the
// inline escapes use, so that no inline reading takes it for markup (the
// colons of `\::ref{…}` open no reference), and comes back in the spans.
// The source map needs nothing: a plain character is looked for forward in
// the source, past the backslash, which has no place of its own.
//
// Backslashes before the escaping one are printed: `\\- x` is the text
// `\- x`, as `\\*` is `\*`.
import { ESCAPE_BASE } from '../inlineFormatting/markup.js';

/** Indentation, then either backslashes and a marker (`-`, `#`, `>`, two
 *  or more colons), or the digits of an ordered item (ASCII, Arabic-Indic
 *  or Persian, as `ORDERED_LIST_ITEM_RE` reads them), backslashes and the
 *  delimiter. The last backslash is the escape. */
const MARKER_ESCAPE_RE = /^([ \t]*)(?:(\\*)\\([-#>]|:{2,})|([0-9]+|[٠-٩]+|[۰-۹]+)(\\*)\\([.)]))/;

const protect = (marker: string): string => {
  let out = '';
  for (let i = 0; i < marker.length; i++) out += String.fromCharCode(ESCAPE_BASE + marker.charCodeAt(i));
  return out;
};

/** A line of text with the backslash that escapes the marker it begins
 *  with dropped and the marker protected; the line itself when it begins
 *  with none. */
export function markerEscaped(line: string): string {
  if (!line.includes('\\')) return line;
  const m = MARKER_ESCAPE_RE.exec(line);
  if (!m) return line;
  const head = m[3] !== undefined ? m[1]! + m[2]! + protect(m[3]) : m[1]! + m[4]! + m[5]! + protect(m[6]!);
  return head + line.slice(m[0].length);
}

/** Whether a line ends in the backslash of a forced break: the next line
 *  is joined to it with a line feed, which no inline code or formula
 *  crosses. */
const endsInBreak = (line: string): boolean => line.endsWith('\\');

/** Whether line `k` of a block begins inside inline code or a formula
 *  opened on a line before it and closed on it or after it (lines joined
 *  with a space are one run of text): its backslash is theirs
 *  (`\>` is a space in TeX), not an escape. */
function beginsInsideSpan(lines: readonly string[], k: number): boolean {
  let from = k;
  while (from > 0 && !endsInBreak(lines[from - 1]!)) from--;
  if (from === k) return false;
  let code = false;
  let math = false;
  for (let j = from; j < k; j++) {
    const line = lines[j]!;
    for (let i = 0; i < line.length; i++) {
      const c = line.charCodeAt(i);
      if (c === 0x5c) i++;
      else if (c === 0x60 && !math) code = !code;
      else if (c === 0x24 && !code) math = !math;
    }
  }
  if (!code && !math) return false;
  const close = code ? '`' : '$';
  for (let j = k; j < lines.length; j++) {
    if (lines[j]!.includes(close)) return true;
    if (endsInBreak(lines[j]!)) break;
  }
  return false;
}

/** The lines of a paragraph, a list item or a quotation with their marker
 *  escapes read ({@link markerEscaped}); the same array when none has one. */
export function markerEscapedLines(lines: readonly string[]): readonly string[] {
  let out: string[] | undefined;
  for (let k = 0; k < lines.length; k++) {
    const line = lines[k]!;
    const escaped = markerEscaped(line);
    if (escaped === line || beginsInsideSpan(lines, k)) continue;
    (out ??= lines.slice())[k] = escaped;
  }
  return out ?? lines;
}
