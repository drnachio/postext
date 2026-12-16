// Post-tokenization passes over RichToken arrays: styled joining-script runs,
// bidi level cuts, dash joins, SEA word-list joins, and stacked scripts.
import { graphemeCount } from '../graphemes.js';
import { isBreakingSpaceRun } from '../spaces.js';
import { isDash, breaksAfterDash } from '../breakRules.js';
import { insideJoiningWord } from '../rtl/joining.js';
import type { BidiParagraph } from '../../writing/bidi.js';
import { type RichToken, pickSpanFont, scriptMetrics, tokenFont, rtlWordWidth, stackedScriptPairs } from './tokens.js';
import { hasWordListScript, wordListBreaks } from '../wordLists/index.js';

/** The breaks of a word of a script written without spaces (`typed`, its
 *  author's zero-width spaces, and the boundaries of its words), ascending. */
export function withWordListBreaks(clean: string, typed: readonly number[]): number[] {
  const found = wordListBreaks(clean);
  if (typed.length === 0) return found;
  return [...new Set([...typed, ...found])].sort((a, b) => a - b);
}

/** A token that may be one run of a word set in several styles: plain
 *  text, nothing set as a whole (a reference, a note marker, a chip, a
 *  formula, a swatch), no script, small capitals, vertical run or marks. */
function isStyledRunPart(t: RichToken | undefined): t is RichToken {
  return t !== undefined && t.kind === 'text' && !t.mathRender && !t.swatch && !t.chip && t.refResourceId === undefined
    && t.footnoteId === undefined && !t.labelTab && !t.script && !t.stacked && !t.smallCaps && !t.tcy && !t.orientation
    && !t.cjkMarks && !t.charStyle && !t.inserted && !t.runs;
}

/** Whether two runs that touch (no space between) are pieces of one word
 *  of a joining script: the cut between them falls between two of its
 *  letters, or before a mark (see `insideJoiningWord`). */
function joinsAcross(a: string, b: string): boolean {
  if (a.length === 0 || b.length === 0) return false;
  if (a.charCodeAt(a.length - 1) < 0x0600 && b.charCodeAt(0) < 0x0600) return false;
  return insideJoiningWord(a + b, a.length);
}

/**
 * Join the runs a style change cuts a word of a joining script into
 * (`كتا**ب**`, a coloured letter or vowel sign in a primer) back into one
 * token. Measured in pieces, each piece would be shaped alone: the letters
 * at the cut would take their isolated or final forms, the widths would be
 * off by a fifth or more (engine-ltr-audit §1.4), and the renderers would
 * paint a broken word. The token is measured whole in the style of its
 * longest run (an approximation when the runs differ in weight, never in
 * joining) and keeps each run's text and style (`runs`), so the renderers
 * shape the word once and give each run its style. It never breaks.
 */
export function joinStyledRuns(
  tokens: RichToken[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
): void {
  for (let i = 0; i + 1 < tokens.length; i++) {
    if (!isStyledRunPart(tokens[i])) continue;
    // Each next run is read against the whole word so far: a run of marks
    // alone (`ب**َ**يت`, a coloured fatha) has no letter of its own to join
    // from, the letter it sits on does.
    let j = i + 1;
    let word = tokens[i]!.text;
    while (j < tokens.length && isStyledRunPart(tokens[j]) && joinsAcross(word, tokens[j]!.text)) {
      word += tokens[j]!.text;
      j++;
    }
    if (j === i + 1) continue;
    const parts = tokens.slice(i, j);
    const runs: { text: string; bold?: boolean; italic?: boolean }[] = [];
    let dominant = parts[0]!;
    let most = -1;
    for (const p of parts) {
      const last = runs[runs.length - 1];
      if (last && !!last.bold === p.bold && !!last.italic === p.italic) last.text += p.text;
      else runs.push({ text: p.text, ...(p.bold ? { bold: true } : {}), ...(p.italic ? { italic: true } : {}) });
      const n = graphemeCount(p.text);
      if (n > most) { most = n; dominant = p; }
    }
    const text = parts.map((p) => p.text).join('');
    const merged: RichToken = {
      text,
      bold: dominant.bold,
      italic: dominant.italic,
      ...(parts[0]!.captionLabel ? { captionLabel: true } : {}),
      kind: 'text',
      width: rtlWordWidth(text, tokenFont(dominant, normalFont, boldFont, italicFont, boldItalicFont)),
      ...(dominant.faceFont ? { faceFont: dominant.faceFont } : {}),
      ...(runs.length > 1 ? { runs } : {}),
      ...(parts[parts.length - 1]!.dashJoin ? { dashJoin: true } : {}),
    };
    tokens.splice(i, j - i, merged);
  }
}

/** The words of a span (`parts`, starting at `from` in the paragraph) cut
 *  where their bidi level changes, never between two letters of a joining
 *  script. Spaces are left whole. */
export function cutAtLevels(parts: string[], from: number, spanLen: number, bidi: BidiParagraph): string[] {
  const levels = bidi.levels;
  if (spanLen <= 1) return parts;
  const lv0 = levels[from]!;
  let uniform = true;
  for (let i = 1; i < spanLen; i++) {
    if (levels[from + i] !== lv0) {
      uniform = false;
      break;
    }
  }
  if (uniform) return parts;
  const out: string[] = [];
  let at = from;
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i]!;
    const start = at;
    at += part.length;
    if (isBreakingSpaceRun(part)) {
      out.push(part);
      continue;
    }
    let piece = 0;
    for (let k = 1; k < part.length; k++) {
      if (levels[start + k] === levels[start + k - 1] || insideJoiningWord(part, k)) continue;
      const c = part.charCodeAt(k);
      if (c >= 0xDC00 && c <= 0xDFFF) continue;
      out.push(part.slice(piece, k));
      piece = k;
    }
    out.push(piece === 0 ? part : part.slice(piece));
  }
  return out;
}

/** A run of words a dash break may read across: not a formula, a swatch,
 *  a chip or one of two stacked scripts. */
function isWordRun(t: RichToken | undefined): t is RichToken {
  return t !== undefined && t.kind === 'text' && !t.mathRender && !t.swatch && !t.chip && !t.stacked;
}

/** Flag `dashJoin` on each word run that ends on a closed dash (as
 *  `breaksAfterDash` reads it) touched by the next word run: the dash
 *  closes one run and the next one opens in another style ("riddles—*and*",
 *  "say—**that**"). A dash inside a run, or opening one, is a break point
 *  of its own word (see {@link wordBreakPoints}). */
export function markDashJoins(tokens: RichToken[]): void {
  for (let t = 0; t + 1 < tokens.length; t++) {
    const a = tokens[t]!;
    const b = tokens[t + 1]!;
    if (!isWordRun(a) || !isWordRun(b) || a.refResourceId !== undefined) continue;
    const dash = a.text[a.text.length - 1];
    if (!isDash(dash)) continue;
    // The dash and the two characters before it, read back into the run
    // before when this one is shorter.
    const tail = (isWordRun(tokens[t - 1]) ? tokens[t - 1]!.text.slice(-2) : '') + a.text.slice(-3);
    if (breaksAfterDash(tail[tail.length - 2], dash!, b.text[0], tail[tail.length - 3])) a.dashJoin = true;
  }
}

/** Flag `dashJoin` on each word run of Thai, Lao, Khmer or Myanmar that
 *  ends where the next run, touching it, starts a word of the two read
 *  together (#2015): "ภาษา**ไทย**" may break before the bold word, as a
 *  word break inside one run does. */
export function markWordListJoins(tokens: RichToken[]): void {
  for (let t = 0; t + 1 < tokens.length; t++) {
    const a = tokens[t]!;
    const b = tokens[t + 1]!;
    if (a.dashJoin || !isWordRun(a) || !isWordRun(b) || a.refResourceId !== undefined || b.refResourceId !== undefined || a.footnoteId !== undefined) continue;
    if (a.text === '' || b.text === '' || !hasWordListScript(a.text.slice(-1) + b.text[0]!)) continue;
    // A few characters either side are enough to tell the words apart.
    const left = a.text.slice(-24);
    if (wordListBreaks(left + b.text.slice(0, 24)).includes(left.length)) a.dashJoin = true;
  }
}

/** Set every subscript and superscript that touch one over the other (see
 *  {@link stackedScriptPairs}): the first token of a pair advances nothing,
 *  the second the pair's advance; the subscript drops to its stacked
 *  position; neither keeps a break point, so the pair never parts. Words
 *  only: a script reference, or one in small capitals, sets as it is. */
export function stackScriptTokens(
  tokens: RichToken[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
): void {
  const scripts = tokens.map((t) => (
    t.kind === 'text' && t.script && !t.smallCaps && t.refResourceId === undefined && t.footnoteId === undefined && !t.chip && !t.mathRender && !t.swatch
      ? t.script
      : undefined
  ));
  for (const i of stackedScriptPairs(scripts)) {
    const pair = [tokens[i]!, tokens[i + 1]!];
    for (const t of pair) {
      delete t.breakPoints;
      delete t.hyphenWidth;
      delete t.bareBreaks;
    }
    const sub = pair[0]!.script === 'sub' ? pair[0]! : pair[1]!;
    sub.baselineShift = scriptMetrics(pickSpanFont(sub.bold, sub.italic, normalFont, boldFont, italicFont, boldItalicFont), 'sub', true).baselineShift;
    pair[1]!.width = Math.max(pair[0]!.width, pair[1]!.width);
    pair[0]!.width = 0;
    pair[0]!.stacked = 'first';
    pair[1]!.stacked = 'second';
  }
}
