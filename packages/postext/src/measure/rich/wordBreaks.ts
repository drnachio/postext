// Where a word may break: its syllables, dashes, slashes and ideographs, and
// the breaks inside a line's last group of tokens (#1276: split out of
// rich.ts). The rest of a word a break leaves is in wordRest.ts, and how a
// word is cut in wordSplit.ts.
import type { CjkWordBreaks } from '../cjk/cjkCompose.js';
import { graphemeCount } from '../graphemes.js';
import { isDash, breaksAfterDash, breaksAfterHardHyphen, slashBreakIndices } from '../breakRules.js';
import type { SoftBreak } from './syllables.js';
import { endsInsideGeminate, GEMINATE_DOT } from '../geminate.js';
import { type RichToken, type RichBreakPoint, textWidth } from './tokens.js';
export { URL_LIKE_RE, urlBreakIndices, syllabify, dropZeroWidthSpaces, compoundMask } from './syllables.js';
export { ownRest, markRestShifts } from './wordRest.js';
export { emergencySplit, splitToken, withLeadingHyphen } from './wordSplit.js';

/** Break opportunities inside a word (`clean`, the text as laid out):
 *  - after each soft hyphen, the dictionary's or the author's (`soft`); a
 *    hyphen is added when the line ends there;
 *  - after a hard hyphen between two letters — "enseñanza-aprendizaje" —
 *    where the line ends on the hyphen the word already carries;
 *  - after an em or en dash: with `dashBreaks`, one set closed between words
 *    as `breaksAfterDash` reads it ("say—that’s", "riddles.—I"), for both
 *    breakers — `touching` is the end (the last two characters) of the word
 *    run this word touches, with no space in between, which a dash at the
 *    start of the word needs; without it, one between two letters
 *    ("largas—separadas"), for the greedy breaker only, as pretext breaks a
 *    plain paragraph there;
 *  - next to CJK characters, under the line-break rules of the document's
 *    `cjk.lineBreak` (`cjk`: the word's units, measured once each, whose
 *    running sums give the widths before its breaks);
 *  - in a word with no CJK character, after a slash between two words
 *    ("and/or", "ACC/AHA", see `slashBreakIndices`) and where the author
 *    typed a zero-width space (`zeroWidthBreaks`, offsets into `clean`,
 *    which no longer holds the character), #1164: the line ends as it is
 *    and nothing is added. */
const EMPTY_BREAK_POINTS: RichBreakPoint[] = [];

export function wordBreakPoints(
  clean: string,
  soft: SoftBreak[],
  font: string,
  letterSpacingPx: number,
  smallCaps?: boolean,
  dashBreaks = false,
  touching?: string,
  cjk?: CjkWordBreaks,
  /** How the word's pieces are measured when not as any text: in the
   *  script of a word with no letter (#725). */
  measure?: (text: string) => number,
  /** A document shaped in its own language (#770): the head of a break
   *  inside an `l·l` is as wide as the text painted, `col` and its hyphen.
   *  Taking the dot's own width off `col·` is short of it where the face
   *  draws the two together: Lora ligates `l·`, and left `col-` 1.32 px
   *  narrower than painted at 20 px (36.14 px for 37.46); Fira Sans,
   *  0.2 px. */
  ownHeads = false,
  zeroWidthBreaks: readonly number[] = [],
): RichBreakPoint[] {
  // Fast scan for inline punctuation break chars (`-`, `/`, `–`, `—`).
  let hasBreakChar = false;
  if (cjk === undefined && zeroWidthBreaks.length === 0) {
    for (let i = 0, n = clean.length; i < n; i++) {
      const c = clean.charCodeAt(i);
      if (c === 0x2D || c === 0x2F || c === 0x2013 || c === 0x2014) {
        hasBreakChar = true;
        break;
      }
    }
    if (!hasBreakChar) {
      if (soft.length === 0) return EMPTY_BREAK_POINTS;
      // Soft-hyphen-only fast path (common case for hyphenated Latin words):
      // avoids Map, closure, and sort allocations.
      const out: RichBreakPoint[] = [];
      let prevIdx = 0;
      const cleanLen = clean.length;
      for (let i = 0; i < soft.length; i++) {
        const s = soft[i]!;
        const idx = s.index;
        if (idx <= prevIdx || idx >= cleanLen) continue;
        prevIdx = idx;
        const head = clean.slice(0, idx);
        const wb = (measure ? measure(head) : textWidth(head, font, smallCaps))
          + (letterSpacingPx === 0 ? 0 : letterSpacingPx * graphemeCount(head));
        const isGem = idx >= 2 && clean.charCodeAt(idx - 1) === 0x00B7 && (clean.charCodeAt(idx - 2) === 0x6C || clean.charCodeAt(idx - 2) === 0x4C);
        const bp: RichBreakPoint = { charIndex: idx, widthBefore: wb };
        if (s.author) bp.author = true;
        if (isGem) {
          if (ownHeads) {
            const prevHead = clean.slice(0, idx - 1);
            const prevWb = (measure ? measure(prevHead) : textWidth(prevHead, font, smallCaps))
              + (letterSpacingPx === 0 ? 0 : letterSpacingPx * graphemeCount(prevHead));
            bp.replacesWidth = wb - prevWb;
          } else {
            bp.replacesWidth = textWidth(GEMINATE_DOT, font, smallCaps) + letterSpacingPx;
          }
        }
        out.push(bp);
      }
      return out.length === 0 ? EMPTY_BREAK_POINTS : out;
    }
  }
  const widthBefore = cjk
    ? cjk.widthBefore
    : (idx: number): number => (measure ? measure(clean.slice(0, idx)) : textWidth(clean.slice(0, idx), font, smallCaps)) + (letterSpacingPx === 0 ? 0 : letterSpacingPx * graphemeCount(clean.slice(0, idx)));
  const byIndex = new Map<number, RichBreakPoint>();
  const add = (bp: Omit<RichBreakPoint, 'widthBefore'>): void => {
    if (bp.charIndex <= 0 || bp.charIndex >= clean.length) return;
    // One break per position; the word's own hyphen wins over a soft one.
    const existing = byIndex.get(bp.charIndex);
    if (existing && !(bp.bare && !existing.bare)) return;
    byIndex.set(bp.charIndex, { ...bp, widthBefore: widthBefore(bp.charIndex) });
  };
  // The character at `k`, reading back into the run this word touches.
  const charAt = (k: number): string | undefined => (k >= 0 ? clean[k] : touching?.[touching.length + k]);
  for (let i = dashBreaks ? 0 : 1; i < clean.length - 1; i++) {
    const ch = clean[i]!;
    if (ch !== '-' && !isDash(ch)) continue;
    if (dashBreaks && ch !== '-') {
      if (breaksAfterDash(charAt(i - 1), ch, clean[i + 1], charAt(i - 2))) add({ charIndex: i + 1, free: true });
      continue;
    }
    if (i === 0 || !breaksAfterHardHyphen(clean[i - 1], clean[i + 1])) continue;
    add(ch === '-' ? { charIndex: i + 1, bare: true } : { charIndex: i + 1, free: true, greedyOnly: true });
  }
  for (const s of soft) {
    const geminate = endsInsideGeminate(clean.slice(0, s.index))
      ? { replacesWidth: ownHeads ? widthBefore(s.index) - widthBefore(s.index - 1) : textWidth(GEMINATE_DOT, font, smallCaps) + letterSpacingPx }
      : {};
    add(s.author ? { charIndex: s.index, author: true, ...geminate } : { charIndex: s.index, ...geminate });
  }
  if (cjk) for (const idx of cjk.breaks) add({ charIndex: idx, free: true, cjk: true });
  else {
    for (const idx of slashBreakIndices(clean)) add({ charIndex: idx, free: true });
    for (const idx of zeroWidthBreaks) add({ charIndex: idx, free: true, zeroWidth: true });
  }
  if (byIndex.size === 0) return EMPTY_BREAK_POINTS;
  if (byIndex.size === 1) return [byIndex.values().next().value!];
  return [...byIndex.values()].sort((a, b) => a.charIndex - b.charIndex);
}

/** Ragged hyphenation: at most this many lines in a row end on a
 *  dictionary syllable (a "ladder" of hyphens down the edge). */
export const MAX_RAGGED_HYPHEN_RUN = 2;

/** Width of the spaces a line's tokens end with (trimmed when it is set). */
export function trailingSpaceWidth(tokens: RichToken[]): number {
  let w = 0;
  for (let k = tokens.length - 1; k >= 0 && tokens[k]!.kind === 'space'; k--) w += tokens[k]!.width;
  return w;
}

/** How many of a line's last tokens touch the next one with no space in
 *  between (two runs of one word, "**Nota**:"): the line may not break
 *  inside that group. */
export function gluedTailLength(tokens: RichToken[]): number {
  let k = 0;
  for (let i = tokens.length - 1; i >= 0 && tokens[i]!.kind !== 'space'; i--) k++;
  return k;
}

/** A token the emergency division may cut: a word, not an atomic box nor
 *  one of two stacked scripts. */
export function isDivisible(token: RichToken): boolean {
  return token.kind === 'text' && !token.mathRender && !token.swatch && !token.chip && token.refResourceId === undefined && token.footnoteId === undefined && !token.stacked;
}

/** The latest break inside a line's last `glued` tokens that adds nothing
 *  to the line — between ideographs, after a dash, a hard hyphen, a URL
 *  joint — with the token's position in the line. `join`: the break falls
 *  after that whole token, at a dash that closes it (`dashJoin`); the
 *  group's last token joins the token that did not fit. */
export function lastPlainBreakInGroup(
  lineTokens: RichToken[],
  glued: number,
): { at: number; token: RichToken; bp: RichBreakPoint } | { at: number; join: true } | null {
  for (let at = lineTokens.length - 1; at >= lineTokens.length - glued; at--) {
    const token = lineTokens[at]!;
    if (token.dashJoin) return { at, join: true };
    const points = token.breakPoints ?? [];
    for (let k = points.length - 1; k >= 0; k--) {
      const bp = points[k]!;
      if (token.bareBreaks || bp.bare || bp.free) return { at, token, bp };
    }
  }
  return null;
}

/** The latest syllable (the dictionary's or the author's soft hyphen)
 *  inside a line's last `glued` tokens where the line, with the hyphen it
 *  adds, still fits `lineMaxWidth`, with the token's position in the
 *  line. */
export function lastSyllableInGroup(lineTokens: RichToken[], glued: number, lineMaxWidth: number): { at: number; token: RichToken; bp: RichBreakPoint } | null {
  let before = 0;
  for (let k = 0; k < lineTokens.length - glued; k++) before += lineTokens[k]!.width;
  const widthsBefore: number[] = [];
  for (let at = lineTokens.length - glued; at < lineTokens.length; at++) {
    widthsBefore[at] = before;
    before += lineTokens[at]!.width;
  }
  for (let at = lineTokens.length - 1; at >= lineTokens.length - glued; at--) {
    const token = lineTokens[at]!;
    if (!isDivisible(token) || token.bareBreaks) continue;
    const points = token.breakPoints ?? [];
    for (let k = points.length - 1; k >= 0; k--) {
      const bp = points[k]!;
      if (bp.bare || bp.free || bp.greedyOnly) continue;
      if (widthsBefore[at]! + bp.widthBefore + (token.hyphenWidth ?? 0) - (bp.replacesWidth ?? 0) <= lineMaxWidth) return { at, token, bp };
    }
  }
  return null;
}
