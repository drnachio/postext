// The rest of a word a line break leaves: measured as the text that opens
// the next line (#770), with its break points, and the shift Knuth–Plass
// reads for it. Split out of wordBreaks.ts.
import { measureTextWidth } from '../canvas.js';
import { graphemeCount } from '../graphemes.js';
import { measuringVertically } from '../vertical.js';
import { type RichToken, tokenTextWidth, scriptOf, pieceScriptFields, type RichBreakPoint } from './tokens.js';

/** How many characters of the rest of a word are measured with what
 *  follows the break (see {@link ownRest}): past any kerned pair,
 *  ligature or contextual form a face draws across one cut. */
export const REST_WINDOW = 32;

/**
 * The rest of a word from the break at `from`, measured as the text a
 * line opens with (#770): the function gives the width of the word's
 * characters `[from, to)` set as a text of their own, `lead` (the hyphen
 * a compound repeats at the line's start) before them, with the tracking
 * the word was measured with.
 *
 * Up to postext 1.29 that rest was the whole word less what stayed on the
 * line above, and its pieces what the whole word grew by. The browser
 * measured those strings whole, so whatever the face draws across the
 * break stayed in the rest's box, and nothing paints it there. Crimson
 * Pro sets the dot of a Catalan `l·l` 0.586 em wide: `instal·lar` broken
 * as `instal-` | `lar` left `lar` a box of 28.54 px at 20 px for a text
 * painted 21.62 px wide. EB Garamond's `of-` | `fice` left 24.7 px for
 * 25.9 (the `ffi` ligature undone by the break), and Fira Sans's `lar`
 * 20.74 px for 24.36 (its `l·` ligature). Measured in Chrome 154.
 *
 * The pieces after the break are measured as that text grows, so a rest
 * that breaks again is right too, and the pieces a line carries add up to
 * the text painted. Only the first {@link REST_WINDOW} characters are
 * measured from the break; a piece that ends past them is what the word
 * grew by from there on, which no break before it changes. A word many
 * lines long then costs what a line of it does.
 *
 * `token` is the word as it stands (itself the rest of an earlier break,
 * or the whole word); a document that keeps the host's language never
 * asks.
 */
export function ownRest(token: RichToken, from: number, font: string, lead = ''): (to: number) => number {
  const text = token.text;
  const spacing = token.ownPieces ?? 0;
  const tracked = (width: number, piece: string): number => (spacing === 0 ? width : width + spacing * graphemeCount(piece));
  const whole = tokenTextWidth(token, font);
  const before = (idx: number): number => (idx >= text.length ? token.width : tracked(whole(text.slice(0, idx)), text.slice(0, idx)));
  const rest = tokenTextWidth({ ...scriptOf(token), ...pieceScriptFields(token, from, text.length) }, font);
  const own = (piece: string): number => tracked(rest(piece), piece);
  let end = Math.min(text.length, from + REST_WINDOW);
  // Not between the two halves of a character outside the BMP.
  if (end < text.length && (text.charCodeAt(end) & 0xFC00) === 0xDC00) end++;
  let window: number | undefined;
  let anchor: number | undefined;
  return (to) => {
    if (to <= end) return own(lead + text.slice(from, to));
    window ??= own(lead + text.slice(from, end));
    anchor ??= before(end);
    return window + before(to) - anchor;
  };
}

/** The break points of `token` after `at`, for its rest measured as a
 *  text of its own (`width`, see {@link ownRest}): each as far into that
 *  text as it is, the dot of an `l·l` measured there too. */
export function ownRestBreaks(token: RichToken, at: number, width: (to: number) => number, shift = 0): RichBreakPoint[] {
  return (token.breakPoints ?? [])
    .filter((b) => b.charIndex > at)
    .map((b) => {
      const { restShift: _shift, ...rest } = b;
      void _shift;
      const widthBefore = width(b.charIndex);
      return {
        ...rest,
        charIndex: b.charIndex - at + shift,
        widthBefore,
        ...(b.replacesWidth !== undefined ? { replacesWidth: widthBefore - width(b.charIndex - 1) } : {}),
      };
    });
}

/**
 * Knuth–Plass in a document shaped in its own language (#770): give each
 * break point of the words measured so ({@link RichToken.ownPieces}) what
 * the rest of its word is wider, opening the next line as a text of its
 * own, than the pieces after the break add up to
 * (`RichBreakPoint.restShift`). `lead`: the hyphen a compound repeats at
 * that line's start (`repeatHyphen`) is part of the text measured, and its
 * own width, which the breaker counts apart, is taken off.
 * One measure a break point, two for a rest longer than
 * {@link REST_WINDOW} characters.
 */
export function markRestShifts(tokens: readonly RichToken[], fontOf: (token: RichToken) => string, repeatHyphen: boolean): void {
  const isVertical = measuringVertically();
  for (let ti = 0; ti < tokens.length; ti++) {
    const token = tokens[ti]!;
    const bps = token.breakPoints;
    if (token.ownPieces === undefined || !bps) continue;
    const font = fontOf(token);
    const text = token.text;
    const textLen = text.length;
    const spacing = token.ownPieces;
    const fastPlain = !isVertical
      && token.lang === undefined
      && token.scriptContext === undefined
      && !token.scriptRtl
      && token.wordScript === undefined
      && !token.smallCaps;
    for (let bi = 0; bi < bps.length; bi++) {
      const bp = bps[bi]!;
      if (bp.greedyOnly) continue;
      const repeated = repeatHyphen && bp.bare === true && !token.bareBreaks;
      let own: number;
      if (fastPlain && textLen - bp.charIndex <= REST_WINDOW) {
        const piece = repeated ? `-${text.slice(bp.charIndex)}` : text.slice(bp.charIndex);
        own = measureTextWidth(piece, font) + (spacing === 0 ? 0 : spacing * graphemeCount(piece));
      } else {
        own = ownRest(token, bp.charIndex, font, repeated ? '-' : '')(textLen);
      }
      bp.restShift = own - (repeated ? token.hyphenWidth ?? 0 : 0) - (token.width - bp.widthBefore);
    }
  }
}

/** What is left of `token` after a cut at `at` (`cutWidth` px in): its text
 *  and width from there, the break points after the cut moved with it, and
 *  what they need (the hyphen's width; a web address's joints stay bare),
 *  so the next line breaks the rest where it could break the whole.
 *  With `font`, for a word whose halves are measured as the texts painted
 *  (`RichToken.ownPieces`, #770): the rest and its break points are
 *  measured from the cut on ({@link ownRest}), and `cutWidth` is not read. */
export function tailAfter(token: RichToken, at: number, cutWidth: number, font?: string): RichToken {
  const own = font !== undefined && token.ownPieces !== undefined ? ownRest(token, at, font) : undefined;
  const residual = own
    ? ownRestBreaks(token, at, own)
    : (token.breakPoints ?? [])
      .filter((b) => b.charIndex > at)
      .map((b) => ({ ...b, charIndex: b.charIndex - at, widthBefore: b.widthBefore - cutWidth }));
  return {
    text: token.text.slice(at),
    bold: token.bold,
    italic: token.italic,
    kind: 'text',
    width: own ? own(token.text.length) : token.width - cutWidth,
    ...(residual.length > 0 ? { breakPoints: residual, hyphenWidth: token.hyphenWidth } : {}),
    ...(token.bareBreaks ? { bareBreaks: true } : {}),
    ...(token.dashJoin ? { dashJoin: true } : {}),
    ...(own ? { ownPieces: token.ownPieces } : {}),
  };
}
