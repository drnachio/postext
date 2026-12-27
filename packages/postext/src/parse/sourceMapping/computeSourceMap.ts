// Each character of a block's plain text matched against the raw source.
// Split out of sourceMapping.ts.
import { spaceBreakAt } from '../blockParser/spaceBreakAt.js';
import { MATH_PLACEHOLDER } from '../inlineMath.js';
import { GAP_PLACEHOLDER, gapCloseAt } from '../exerciseGaps.js';
import { BREAK_PLACEHOLDER, CHIP_PLACEHOLDER, FOOTNOTE_PLACEHOLDER, REF_PLACEHOLDER, SMALLCAPS_OPENER, SWATCH_PLACEHOLDER, TAB_PLACEHOLDER } from '../inlineFormatting.js';
import { pairPlaces } from '../inlineFormatting/escapes.js';
import { escapedAt, protectCodeSpans } from '../inlineFormatting/markup.js';
import { linkDestinationSkips } from '../inlineFormatting/links.js';
import { orientationOpenerAt } from '../orientationMarks.js';
import { annotationSourceSkips } from '../annotations.js';
import { typedStart } from '../edges.js';
import { CITATION_PLACEHOLDER, extractInlineCitations } from '../citations.js';
import { HAS_BACKTICK, HAS_BRACE, HAS_COLON, HAS_LINK_CLOSE, scanSkipDelimiters } from '../inlineFormatting/plainBlockMapping.js';
import { afterClosers, isSmallCapsOpenerAt, markSourceSkips, refOpenerAt, roleCodeSpans, sourceRefs } from './markup.js';

/** The characters that stand for markup in a block's plain text, by
 *  code, and the lowest of them. */
export const PLACEHOLDERS = new Set([MATH_PLACEHOLDER, REF_PLACEHOLDER, CITATION_PLACEHOLDER, FOOTNOTE_PLACEHOLDER, SWATCH_PLACEHOLDER, GAP_PLACEHOLDER, CHIP_PLACEHOLDER, TAB_PLACEHOLDER, BREAK_PLACEHOLDER].map((c) => c.charCodeAt(0)));
export const FIRST_PLACEHOLDER = Math.min(...PLACEHOLDERS);

/**
 * Build a per-character map from plain text to absolute source offsets.
 * Greedy matches each plain char against the raw source (delimited by
 * [blockSrcStart, blockSrcEnd)), skipping markdown markers and treating
 * newlines/tabs as spaces for paragraph line joins. Exported so inline
 * snippets (`inlineSnippet.ts`) share the exact same alignment rules.
 * `typed` (the editing layout, #1788): a backslash that ends a line may
 * have spaces after it, which the break takes. `quoted`: the block is a
 * quotation, and the `>` that opens each of its lines is its marker, not
 * text (a line that begins with an escaped one, `> \> x`, #1795).
 */
export function computeSourceMap(
  markdown: string,
  blockSrcStart: number,
  blockSrcEnd: number,
  plainText: string,
  typed = false,
  quoted = false,
  /** More source ranges that print nothing (a link's `[id]`, #1950). */
  extraSkips?: ReadonlyArray<readonly [number, number]>,
  /** The text's straight quotes may have been set as pairs
   *  (`typography.quotes`, #1965): a mark matches a `"` or `'`, and a space
   *  set inside a pair the mark beside it. */
  smartQuotes = false,
): number[] {
  const map = new Array<number>(plainText.length);
  let r = blockSrcStart;
  const delimFlags = scanSkipDelimiters(markdown, blockSrcStart, blockSrcEnd);
  const code = (delimFlags & (HAS_BACKTICK | HAS_COLON)) === (HAS_BACKTICK | HAS_COLON) ? roleCodeSpans(markdown, blockSrcStart, blockSrcEnd) : [];
  let ci = 0;
  const refs = plainText.includes(REF_PLACEHOLDER)
    ? sourceRefs(markdown, blockSrcStart, blockSrcEnd, plainText.includes(CHIP_PLACEHOLDER))
    : [];
  const annotationSkips = (delimFlags & (HAS_COLON | HAS_BRACE)) !== 0 ? annotationSourceSkips(markdown, blockSrcStart, blockSrcEnd, refs) : [];
  const markSkips: Array<readonly [number, number]> = [
    ...((delimFlags & HAS_COLON) !== 0 ? markSourceSkips(markdown, blockSrcStart, blockSrcEnd, code) : []),
    ...((delimFlags & HAS_LINK_CLOSE) !== 0 ? linkDestinationSkips(markdown, blockSrcStart, blockSrcEnd) : []),
    ...(extraSkips ?? []),
  ];
  const skips = markSkips.length > 0 ? [...annotationSkips, ...markSkips].sort((a, b) => a[0] - b[0]) : annotationSkips;
  let si = 0;
  // The citations of the block (#1215), read as the parser reads them:
  // each placeholder stands for the next one at or after the cursor.
  const citations = plainText.includes(CITATION_PLACEHOLDER)
    ? extractInlineCitations(markdown.slice(blockSrcStart, blockSrcEnd), blockSrcStart).citations
    : [];
  let cti = 0;
  // So are its references, whose cross-reference forms (`@sec:id`,
  // `[@fig:id]`) have no `:ref{` to look for.
  let rfi = 0;
  // The pairs of backslashes the body reads as one (#1801).
  let pairs: Set<number> | undefined;
  if (plainText.includes('\\')) {
    const slice = markdown.slice(blockSrcStart, blockSrcEnd);
    if (slice.includes('\\\\')) pairs = new Set(pairPlaces(protectCodeSpans(slice)).map((at) => blockSrcStart + at));
  }
  // The spaces a typed text opens with (#1805) are the source's after the
  // last tab of its indentation (`typedStart`).
  let lead = 0;
  if (typed) while (plainText.charCodeAt(lead) === 0x20) lead++;
  if (lead > 0) r += typedStart(markdown.slice(r, Math.min(blockSrcEnd, r + 64)));
  for (let p = 0; p < plainText.length; p++) {
    const cc = plainText.charCodeAt(p);
    // A placeholder stands for markup; any other character is looked for
    // as it is. Told apart by its code, so a letter is not compared with
    // each of them (#1608).
    const ch = cc >= FIRST_PLACEHOLDER && PLACEHOLDERS.has(cc) ? plainText[p]! : '';
    // Math placeholder: the plain char represents `$...$` in the markdown.
    // Advance to the opening `$`, map to it, then skip past the closing `$`
    // so subsequent plain chars can keep aligning with the source.
    if (ch === MATH_PLACEHOLDER) {
      while (r < blockSrcEnd && markdown[r] !== '$') r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      let j = r + 1;
      while (j < blockSrcEnd) {
        if (markdown[j] === '\\' && markdown[j + 1] === '$') { j += 2; continue; }
        if (markdown[j] === '$') { j++; break; }
        if (markdown[j] === '\n') break;
        j++;
      }
      r = j;
      continue;
    }
    // Ref placeholder: the plain char represents `:ref{…}` in the markdown.
    // Advance to the leading `:`, map to it, then skip past the closing `}`
    // so subsequent plain chars keep aligning with the source.
    // LaTeX's `\ref{…}` / `\eqref{…}` (#530) and the cross-references
    // (`@sec:id`, `[@fig:id]`) stand for one too: the next reference of
    // the block at or after the cursor (#1215).
    if (ch === REF_PLACEHOLDER) {
      while (rfi < refs.length && refs[rfi]!.sourceStart < r) rfi++;
      const ref = refs[rfi];
      if (ref) {
        rfi++;
        map[p] = ref.sourceStart;
        r = ref.sourceEnd;
        continue;
      }
      while (r < blockSrcEnd && !refOpenerAt(markdown, r)) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      let j = r;
      while (j < blockSrcEnd && markdown[j] !== '}') j++;
      if (j < blockSrcEnd) j++; // consume the closing `}`
      r = j;
      continue;
    }
    // Citation placeholder: the plain char represents `[@key]`, `@key`
    // or `[-@key]` (#1215). Map to its first character, skip past it.
    if (ch === CITATION_PLACEHOLDER) {
      while (cti < citations.length && citations[cti]!.sourceStart < r) cti++;
      const cite = citations[cti];
      if (!cite) {
        map[p] = blockSrcEnd;
        continue;
      }
      cti++;
      map[p] = cite.sourceStart;
      r = cite.sourceEnd;
      continue;
    }
    // Footnote placeholder: the plain char represents `[^id]`. Map to the
    // `[`, skip past the `]`.
    if (ch === FOOTNOTE_PLACEHOLDER) {
      while (r < blockSrcEnd && !markdown.startsWith('[^', r)) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      let j = r + 2;
      while (j < blockSrcEnd && markdown[j] !== ']') j++;
      if (j < blockSrcEnd) j++;
      r = j;
      continue;
    }
    // Swatch placeholder: the plain char represents `:swatch{…}`. Same
    // alignment rule as a ref: map to the leading `:`, skip past the `}`.
    if (ch === SWATCH_PLACEHOLDER) {
      // An inline symbol (`:icon[alt]{…}`, #1058) shares the placeholder:
      // its text in brackets is skipped, escapes included, then its braces.
      while (r < blockSrcEnd && !markdown.startsWith(':swatch{', r) && !markdown.startsWith(':icon[', r)) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      let j = r;
      if (markdown.startsWith(':icon[', r)) {
        j = r + ':icon['.length;
        while (j < blockSrcEnd && markdown[j] !== ']') j += markdown[j] === '\\' ? 2 : 1;
      }
      while (j < blockSrcEnd && markdown[j] !== '}') j++;
      if (j < blockSrcEnd) j++; // consume the closing `}`
      r = j;
      continue;
    }
    // An exercise's answer (`[[…]]`, #1225): map to its `[[` and skip past
    // the `]]` and the attribute braces right after it, when present.
    if (ch === GAP_PLACEHOLDER) {
      while (r < blockSrcEnd && !markdown.startsWith('[[', r)) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      const close = gapCloseAt(markdown, r + 2);
      let j = close < 0 ? blockSrcEnd : close + 2;
      if (markdown[j] === '{') {
        const stop = markdown.indexOf('}', j);
        if (stop >= 0 && stop < blockSrcEnd && !markdown.slice(j, stop).includes('\n')) j = stop + 1;
      }
      r = j;
      continue;
    }
    // Chip placeholder: the plain char represents `:chip[…]{…}`. Map to the
    // leading `:` and skip past the closing `]` (a `\]` stays inside) and
    // the attribute braces right after it, when present.
    if (ch === CHIP_PLACEHOLDER) {
      // `:conum[2]` (#2010) is a chip too.
      while (r < blockSrcEnd && !markdown.startsWith(':chip[', r) && !markdown.startsWith(':conum[', r)) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      let j = r + (markdown.startsWith(':conum[', r) ? 7 : 6);
      while (j < blockSrcEnd && markdown[j] !== ']') j += markdown[j] === '\\' ? 2 : 1;
      if (j < blockSrcEnd) j++; // consume the closing `]`
      if (markdown[j] === '{') {
        const close = markdown.indexOf('}', j);
        if (close >= 0 && close < blockSrcEnd && !markdown.slice(j, close).includes('\n')) j = close + 1;
      }
      r = j;
      continue;
    }
    // Tab placeholder (#622): a tab character, or `:tab` with its
    // attributes. Map to it and skip past it.
    if (ch === TAB_PLACEHOLDER) {
      const tabAt = (i: number): number => {
        if (markdown[i] === '\t') {
          // Tabs in a row are one (see `extractInlineTabs`).
          let j = i + 1;
          for (let k = j; k < blockSrcEnd && (markdown[k] === ' ' || markdown[k] === '\t'); k++) if (markdown[k] === '\t') j = k + 1;
          return j - i;
        }
        if (!markdown.startsWith(':tab', i)) return 0;
        let j = i + 4;
        if (markdown[j] === '{') {
          const close = markdown.indexOf('}', j);
          if (close >= 0 && close < blockSrcEnd && !markdown.slice(j, close).includes('\n')) j = close + 1;
        }
        return j - i;
      };
      while (r < blockSrcEnd && tabAt(r) === 0) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      r += tabAt(r);
      continue;
    }
    if (ch === BREAK_PLACEHOLDER) {
      // Forced break: the plain char stands for the `\\` pair (a title, a
      // snippet) with the spaces and one newline the break swallowed, not the
      // next line's indent; or a backslash or spaces ending a line.
      let typedAfter = 0;
      if (typed) while (plainText.charCodeAt(p + 1 + typedAfter) === 0x20) typedAfter++;
      const breakAt = (i: number): number => {
        // A pasted U+2028 is already a line separator. Searching for
        // another marker would move every following character (#2602).
        if (markdown[i] === BREAK_PLACEHOLDER) return 1;
        if (markdown[i] === ' ') return spaceBreakAt(markdown, i, blockSrcEnd); // #2431
        if (markdown[i] !== '\\') return 0;
        if (markdown[i + 1] === '\\') {
          let j = i + 2;
          while (j < blockSrcEnd && (markdown[j] === ' ' || markdown[j] === '\t')) j++;
          // The spaces typed after the break on its line, or that end the
          // block, are text (#1809): the last ones of the run.
          if (typed && (j >= blockSrcEnd || (markdown[j] !== '\n' && markdown[j] !== '\r'))) j = Math.max(i + 2, j - typedAfter);
          else if (markdown[j] === '\r' && markdown[j + 1] === '\n') j += 2;
          else if (markdown[j] === '\n') j++;
          return j - i;
        }
        let j = i + 1;
        if (typed) while (j < blockSrcEnd && (markdown[j] === ' ' || markdown[j] === '\t')) j++;
        if (markdown[j] === '\n') return j + 1 - i;
        if (markdown[j] === '\r' && markdown[j + 1] === '\n') return j + 2 - i;
        return 0;
      };
      while (r < blockSrcEnd && breakAt(r) === 0) r++;
      if (r >= blockSrcEnd) {
        map[p] = blockSrcEnd;
        continue;
      }
      map[p] = r;
      r += breakAt(r);
      // Those a line begins with stand after its indentation's last tab.
      if (typedAfter > 0 && !quoted && markdown.charCodeAt(r - 1) === 0x0a) r += typedStart(markdown.slice(r, Math.min(blockSrcEnd, r + 64)));
      continue;
    }
    // The tie of `Eq.~\eqref{…}` (#530) is the no-break space before the
    // reference.
    if (cc === 0xa0 && plainText[p + 1] === REF_PLACEHOLDER) {
      let j = r;
      while (j < blockSrcEnd && markdown[j] !== '\u00a0' && !(markdown[j] === '~' && refOpenerAt(markdown, j + 1))) j++;
      if (j < blockSrcEnd) {
        map[p] = j;
        r = j + 1;
        continue;
      }
    }
    const isSpace = cc === 0x20;
    const insideSpace = smartQuotes && (cc === 0x202f || cc === 0xa0);
    if (insideSpace && markdown.charCodeAt(r) !== cc && markdown.charCodeAt(r) !== 0x20) {
      if (p > 0 && QUOTE_MARKS.has(plainText.charCodeAt(p - 1))) { map[p] = Math.max(blockSrcStart, r - 1); continue; }
      if (QUOTE_MARKS.has(plainText.charCodeAt(p + 1))) { map[p] = r; continue; }
    }
    const quoteMark = smartQuotes && QUOTE_MARKS.has(cc);
    while (r < blockSrcEnd) {
      if (si < skips.length) {
        while (si < skips.length && skips[si]![1] <= r) si++;
        if (si < skips.length && r >= skips[si]![0]) {
          r = skips[si]![1];
          continue;
        }
      }
      const rc = markdown.charCodeAt(r);
      if (quoted && rc === 0x3e && opensLine(markdown, r, blockSrcStart)) {
        r++;
        // The space after the mark is the mark's (#1805).
        if (typed && (markdown.charCodeAt(r) === 0x20 || markdown.charCodeAt(r) === 0x09)) r++;
        if (p < lead || opensBrokenLine(plainText, p)) r += typedStart(markdown.slice(r, Math.min(blockSrcEnd, r + 64)));
        continue;
      }
      if (rc === 0x3a) {
        while (ci < code.length && code[ci]![1] <= r) ci++;
        const inCode = ci < code.length && r >= code[ci]![0];
        // The opener of a `:smallcaps[…]` run has no plain character: skip
        // it whole, so its letters never match the text inside. Not in
        // inline code, where it is printed.
        // Nor behind a backslash (#1801), where the colon is text.
        const escaped = !inCode && r > blockSrcStart && markdown.charCodeAt(r - 1) === 0x5c && escapedAt(markdown, r);
        if (!inCode && !escaped && isSmallCapsOpenerAt(markdown, r, blockSrcEnd)) {
          r += SMALLCAPS_OPENER.length;
          continue;
        }
        // So has the opener of `:tcy[…]`, `:upright[…]`, `:sideways[…]`.
        const orientationOpener = inCode || escaped ? 0 : orientationOpenerAt(markdown, r, blockSrcEnd);
        if (orientationOpener > 0) {
          r += orientationOpener;
          continue;
        }
      }
      if (rc === cc) {
        if ((cc === 0x2a || cc === 0x5f || cc === 0x5e || cc === 0x7e) &&
          r > blockSrcStart && markdown.charCodeAt(r - 1) !== cc && markdown.charCodeAt(r - 1) !== 0x5c) {
          r = afterClosers(markdown, r, blockSrcEnd, plainText, p);
        }
        break;
      }
      if (isSpace && (rc === 0x0a || rc === 0x09) && p >= lead) break;
      if ((quoteMark && (rc === 0x22 || rc === 0x27)) || (insideSpace && rc === 0x20)) break;
      r++;
    }
    if (r >= blockSrcEnd) {
      map[p] = blockSrcEnd;
    } else {
      map[p] = r;
      // Two backslashes read as one (#1801) are both this character's.
      r += cc === 0x5c && pairs?.has(r) ? 2 : 1;
    }
  }
  return map;
}

/** The marks `typography.quotes` sets for a straight quote (#1965). */
const QUOTE_MARKS: ReadonlySet<number> = new Set([...'“”‘’„‚«»‹›「」『』'].map((c) => c.charCodeAt(0)));

/** Whether character `p` of a text is one of the spaces typed right after
 *  a forced break (#1809). */
function opensBrokenLine(plainText: string, p: number): boolean {
  let k = p;
  while (k >= 0 && plainText.charCodeAt(k) === 0x20) k--;
  return k >= 0 && k < p && plainText[k] === BREAK_PLACEHOLDER;
}

/** Whether only indentation stands between `r` and the start of its line
 *  (or of the block). */
function opensLine(markdown: string, r: number, blockSrcStart: number): boolean {
  for (let k = r - 1; k >= blockSrcStart; k--) {
    const c = markdown.charCodeAt(k);
    if (c === 0x0a) return true;
    if (c !== 0x20 && c !== 0x09) return false;
  }
  return true;
}
