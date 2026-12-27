// How a word is cut in two: the emergency split of one wider than its
// line, a token split at a break with its hyphen, and the hyphen a compound
// repeats at the start of the next line. Split out of wordBreaks.ts.
import { getHyphenationRulesKey, withHyphenationLanguage } from '../../hyphenation/hyphenate.js';
import { measureTextWidth, getMeasureLanguage } from '../canvas.js';
import { cjkJoinBreaks, hasCJK } from '../cjk/cjk.js';
import { graphemeCount, cutsBetweenGraphemes } from '../graphemes.js';
import { measuringVertically } from '../vertical.js';
import { IDEOGRAPHIC_SPACE, NO_BREAK_SPACES } from '../spaces.js';
import { getSlashBreaks } from '../breakRules.js';
import { isNumberWord } from './numbers.js';
import { syllabify } from './syllables.js';
import { endsInsideGeminate, withLineEndHyphen } from '../geminate.js';
import { joiningScriptIn, insideJoiningWord } from '../rtl/joining.js';
import { scriptContextUntracked } from '../script.js';
import { type RichToken, tokenTextWidth, scriptOf, pieceScriptFields, type RichBreakPoint } from './tokens.js';
import { REST_WINDOW, ownRest, ownRestBreaks, tailAfter } from './wordRest.js';

/**
 * A word wider than the whole line (a table cell, a narrow column): divide
 * it at the last no-break space that leaves a head that fits ("300 000 |
 * 000", nothing added), else at the last syllable that fits — the
 * dictionary's, a hyphen added — or, when none does, at the last character
 * that fits, so no word ever runs past its measure. A cut next to a hyphen
 * the word carries falls after it and adds none (`hard`): never "fisica-" |
 * "-universitaria" nor "fisica--". Null when not even one character fits,
 * or, with `syllablesOnly`, when no no-break space or syllable does.
 *
 * A word of a joining script (Arabic…) is never cut between its letters,
 * and no hyphen marks a cut in it: only at a no-break space, or where it
 * touches a run of another script (`ABCكتاب`), with nothing added. Null
 * when no such place fits: the word then runs past the measure, and the
 * line says so (`VDTLine.wordOverflow`).
 *
 * Before a syllable, it is divided after a slash or at a zero-width space
 * the author typed, nothing added (#1164).
 *
 * `divided` says how a word was cut (#1150): at a syllable (`'syllable'`)
 * or between two characters (`'character'`); absent for a cut at a
 * no-break space, after a slash, at a zero-width space, at the edge of a run of another script, or next to an
 * ideograph, which divide no word.
 */
export function emergencySplit(
  token: RichToken,
  font: string,
  letterSpacingPx: number,
  lineMaxWidth: number,
  syllablesOnly = false,
): { head: RichToken; tail: RichToken; hard?: boolean; divided?: 'syllable' | 'character' } | null {
  const text = token.text;
  if (text.length < 2) return null;
  // Styled runs of one Arabic word (`RichToken.runs`) are one shaped word.
  if (token.runs) return null;
  const joining = joiningScriptIn(text);
  // The word was measured untracked (`wordLetterSpacing`): its pieces too.
  // So was a word with no letter shaped in the Arabic script (#725).
  const spacing = joining || scriptContextUntracked(token.scriptContext) ? 0 : letterSpacingPx;
  const hyphenW = measureTextWidth('-', font) + spacing;
  const measure = tokenTextWidth(token, font);
  const widthBefore = (idx: number): number => measure(text.slice(0, idx)) + (spacing === 0 ? 0 : spacing * graphemeCount(text.slice(0, idx)));
  const flags = { bold: token.bold, italic: token.italic, captionLabel: token.captionLabel, ...scriptOf(token) };
  // In a document shaped in its own language the rest is measured as the
  // text that opens the next line (#770, `ownRest`), with the tracking
  // this division measures the word with.
  const inDocument = getMeasureLanguage() !== undefined && !measuringVertically();
  const cjkText = hasCJK(text);
  const own = inDocument && !cjkText ? { ...token, ownPieces: spacing } : undefined;
  const restFrom = (at: number): RichToken => {
    if (own) return tailAfter(own, at, 0, font);
    const cut = widthBefore(at);
    const tail = tailAfter(token, at, cut);
    if (!inDocument || !cjkText || joining) return tail;
    // A word can contain full-em cells and kerned letters (#2548).
    // Only reshape letters at the cut. Later cells keep their existing
    // advances and opportunities, even in a very long mixed word.
    const space = text.indexOf(IDEOGRAPHIC_SPACE, at);
    if (space <= at || hasCJK(text.slice(at - 1, at + 1))) return tail;
    let end = Math.min(space, at + REST_WINDOW);
    while (end > at && !cutsBetweenGraphemes(text, end)) end--;
    if (end === at || hasCJK(text.slice(at, end))) return tail;
    const painted = ownRest({ ...token, ownPieces: spacing }, at, font);
    const before = widthBefore(end);
    const delta = painted(end) - (before - cut);
    // Preserve the original coordinates if only the order of the
    // additions changed.
    const noise = 8 * Number.EPSILON * Math.max(1, before, cut);
    const shift = Math.abs(delta) > noise ? delta : 0;
    tail.width += shift;
    for (const bp of tail.breakPoints ?? []) {
      const to = bp.charIndex + at;
      const change = to < end ? painted(to) - bp.widthBefore : shift;
      if (Math.abs(change) > noise) bp.widthBefore += change;
      if (bp.replacesWidth !== undefined && to <= end) {
        bp.replacesWidth = bp.widthBefore - painted(to - 1);
      }
    }
    return tail;
  };
  // A group glued by no-break spaces too wide for any line: the space is
  // the least bad place to part it (EF-66). The line ends before it and the
  // next one opens after it.
  for (let idx = text.length - 2; idx >= 1; idx--) {
    if (!NO_BREAK_SPACES.includes(text[idx]!) || NO_BREAK_SPACES.includes(text[idx - 1]!)) continue;
    const headWidth = widthBefore(idx);
    if (headWidth > lineMaxWidth) continue;
    return {
      head: { ...flags, ...pieceScriptFields(token, 0, idx), text: text.slice(0, idx), kind: 'text', width: headWidth },
      tail: { ...restFrom(idx + 1), ...flags, ...pieceScriptFields(token, idx + 1, text.length) },
    };
  }
  // A number (`3,600`, `−12.5 %`, `1.2e-3`) is never divided as a word
  // (#1549): `3,60-` | `0` reads as two numbers. Only the no-break space
  // between its groups above parts it; else it runs past the measure, and
  // the line says so (`VDTLine.numberOverflow`).
  if (isNumberWord(text)) return null;
  // After a slash ("ACC/" | "AHA/AAPA"), any slash but the `//` of an
  // address (with `bodyText.breakAfterSlashes`), or at a free break of the
  // token's (a zero-width space the author typed, a dash): no word is
  // divided and nothing is added (#1164). The
  // last one that leaves a head that fits wins over a syllable and over a
  // cut between letters.
  const joints = new Set<number>();
  if (getSlashBreaks()) for (let idx = 2; idx < text.length; idx++) {
    if (text[idx - 1] === '/' && text[idx] !== '/' && text[idx - 2] !== '/') joints.add(idx);
  }
  for (const bp of token.breakPoints ?? []) if (bp.free && !bp.cjk && !token.bareBreaks) joints.add(bp.charIndex);
  if (joints.size > 0 && !cjkText) {
    const sorted = [...joints].filter((idx) => idx > 0 && idx < text.length).sort((a, b) => b - a);
    for (const idx of sorted) {
      const headWidth = widthBefore(idx);
      if (headWidth > lineMaxWidth) continue;
      return {
        head: { ...flags, ...pieceScriptFields(token, 0, idx), text: text.slice(0, idx), kind: 'text', width: headWidth },
        tail: { ...restFrom(idx), ...flags, ...pieceScriptFields(token, idx, text.length) },
      };
    }
  }
  // No hyphen where the cut falls next to an ideograph, or right after a
  // hyphen of the text.
  const afterHyphen = (idx: number): boolean => text[idx - 1] === '-';
  const markW = (idx: number): number => (joining || afterHyphen(idx) || hasCJK(text.slice(idx - 1, idx + 1)) ? 0 : hyphenW);
  const fits = (idx: number): boolean => widthBefore(idx) + markW(idx) <= lineMaxWidth;
  // The longest prefix that fits without its mark, found by doubling then
  // halving (prefix widths grow with their length): no cut past it fits,
  // so a word many lines long costs what one line of it does, not a
  // measurement of every prefix.
  let reach = 0;
  let over = text.length;
  for (let step = 1; reach + step < text.length; step *= 2) {
    if (widthBefore(reach + step) > lineMaxWidth) {
      over = reach + step;
      break;
    }
    reach += step;
  }
  while (over - reach > 1) {
    const mid = (reach + over) >> 1;
    if (widthBefore(mid) <= lineMaxWidth) reach = mid;
    else over = mid;
  }
  let at = 0;
  let divided: 'syllable' | 'character' | undefined;
  // The dictionary's syllables, as offsets into the text: `syllabify` maps
  // them past anything else the dictionary might put in.
  // In the dictionary of the passage the word is of (#1547).
  const { clean, soft } = withHyphenationLanguage(token.hyphenLang, () => syllabify(text, true));
  if (clean === text) {
    for (const s of soft) {
      if (s.index > 0 && s.index <= reach && fits(s.index)) at = s.index;
    }
  }
  if (at > 0) divided = 'syllable';
  // A word the document keeps whole (`hyphenation.exceptions`, capitalised
  // words, cited names) is still divided when it is wider than its measure:
  // at its entry's points above, else at the dictionary's syllables (#699).
  if (at === 0 && getHyphenationRulesKey() !== '') {
    const whole = withHyphenationLanguage(token.hyphenLang, () => syllabify(text, true, true));
    if (whole.clean === text) {
      for (const s of whole.soft) {
        if (s.index > 0 && s.index <= reach && fits(s.index)) at = s.index;
      }
    }
    if (at > 0) divided = 'syllable';
  }
  if (at === 0 && !syllablesOnly) {
    // A word with CJK text (a Korean 어절 under `keep-all`, #2013) is cut
    // first where the line-break rules allow it, so no line opens on a
    // closing mark (`”라고`) nor ends on an opening one; else anywhere.
    for (const kinsoku of cjkText ? [true, false] : [false]) {
      for (let idx = reach; idx >= 1; idx--) {
        // Not right before a hyphen of the text: the next line would open
        // on it.
        if (text[idx] === '-') continue;
        // Never between the letters of a word of a joining script.
        if (joining && insideJoiningWord(text, idx)) continue;
        // Never inside a grapheme: a letter and its marks, an Indic
        // conjunct (#2014).
        if (!cutsBetweenGraphemes(text, idx)) continue;
        if (kinsoku && !cjkJoinBreaks(text.slice(0, idx), text.slice(idx))) continue;
        if (fits(idx)) { at = idx; break; }
      }
      if (at > 0) break;
    }
    // Between two letters of one word: not where a word of a joining script
    // meets another run, nor beside an ideograph, nor after a hyphen.
    if (at > 0 && !joining && !afterHyphen(at) && !hasCJK(text.slice(at - 1, at + 1))) divided = 'character';
  }
  if (at === 0) return null;
  const mark = markW(at) > 0 ? '-' : '';
  // A syllable inside an `l·l`: the hyphen takes the dot's place.
  const geminate = mark !== '' && endsInsideGeminate(text.slice(0, at));
  return {
    head: geminate
      ? { ...flags, text: withLineEndHyphen(text.slice(0, at)), kind: 'text', width: widthBefore(at - 1) + markW(at) }
      : { ...flags, ...pieceScriptFields(token, 0, at), text: text.slice(0, at) + mark, kind: 'text', width: widthBefore(at) + markW(at) },
    tail: { ...restFrom(at), ...flags, ...pieceScriptFields(token, at, text.length) },
    ...(afterHyphen(at) ? { hard: true } : {}),
    ...(divided && !afterHyphen(at) ? { divided } : {}),
  };
}

/** Cut a word at one of its break points: the head ends the line (with
 *  `mark`, `markWidth` px wide, appended — or in place of the middle dot of
 *  an `l·l`), the tail keeps the break points after the cut. */
export function splitToken(token: RichToken, bp: RichBreakPoint, mark: string, markWidth: number, font?: string): { head: RichToken; tail: RichToken } {
  const flags = { bold: token.bold, italic: token.italic, captionLabel: token.captionLabel, ...scriptOf(token) };
  // The rest measured as the text that opens the next line (#770).
  const own = font !== undefined && token.ownPieces !== undefined ? ownRest(token, bp.charIndex, font) : undefined;
  const residual = own
    ? ownRestBreaks(token, bp.charIndex, own)
    : (token.breakPoints ?? [])
      .filter((b) => b.charIndex > bp.charIndex)
      .map((b) => ({ ...b, charIndex: b.charIndex - bp.charIndex, widthBefore: b.widthBefore - bp.widthBefore }));
  return {
    head: mark !== '' && bp.replacesWidth !== undefined
      ? { ...flags, text: withLineEndHyphen(token.text.slice(0, bp.charIndex)), kind: 'text', width: bp.widthBefore - bp.replacesWidth + markWidth }
      : { ...flags, ...pieceScriptFields(token, 0, bp.charIndex), text: token.text.slice(0, bp.charIndex) + mark, kind: 'text', width: bp.widthBefore + markWidth },
    tail: {
      ...flags,
      ...pieceScriptFields(token, bp.charIndex, token.text.length),
      text: token.text.slice(bp.charIndex),
      kind: 'text',
      width: own ? own(token.text.length) : token.width - bp.widthBefore,
      ...(residual.length > 0 ? { breakPoints: residual, hyphenWidth: token.hyphenWidth } : {}),
      ...(token.bareBreaks ? { bareBreaks: true } : {}),
      ...(token.dashJoin ? { dashJoin: true } : {}),
      ...(own ? { ownPieces: token.ownPieces } : {}),
    },
  };
}

/** `token` (the tail of a compound broken after its hyphen) opening with
 *  that hyphen repeated, `hyphenWidth` px wide; its break points move with
 *  it. */
export function withLeadingHyphen(token: RichToken, hyphenWidth: number, font?: string): RichToken {
  // A word measured as the text painted (#770): the hyphen is part of the
  // text the line opens with, and the word is measured with it.
  if (font !== undefined && token.ownPieces !== undefined) {
    const own = ownRest(token, 0, font, '-');
    const breakPoints = ownRestBreaks(token, 0, own, 1);
    const { breakPoints: _points, ...rest } = token;
    void _points;
    return { ...rest, text: `-${token.text}`, width: own(token.text.length), ...(breakPoints.length > 0 ? { breakPoints } : {}) };
  }
  return {
    ...token,
    text: `-${token.text}`,
    width: token.width + hyphenWidth,
    ...(token.breakPoints
      ? { breakPoints: token.breakPoints.map((bp) => ({ ...bp, charIndex: bp.charIndex + 1, widthBefore: bp.widthBefore + hyphenWidth })) }
      : {}),
  };
}
