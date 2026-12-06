// #1819: the caret of a title a design paints is placed by the width of
// the text before it. In a script that joins its letters that text is
// measured in the form its last letter takes inside the word, and letters
// a face sets as one glyph share its width.
import { describe, it, expect } from 'vitest';
import { prefixShares } from '../../geometry/bandPrefix.js';
import { bandCharAtX, bandPrefixX, type BandLineBox } from '../../geometry/index.js';

const TATWEEL = 'ـ';
const MARK = /[ً-ْ]/;
const ARABIC = /[ء-ي]/;
/** Letters joined only to the letter before them. */
const RIGHT = 'اأإآدذرزوؤة';

/**
 * A face as a canvas measures it: a letter joined to what follows is
 * 10 px wide and one that ends its word 30 px; a beh right before a hah
 * stands over it and adds nothing; a mark adds nothing.
 */
function advance(text: string): number {
  const chars = [...text];
  let width = 0;
  for (let i = 0; i < chars.length; i++) {
    const c = chars[i]!;
    if (MARK.test(c)) continue;
    if (c === TATWEEL) width += 5;
    else if (c === ' ') width += 8;
    else if (!ARABIC.test(c)) width += 7;
    else {
      let j = i + 1;
      while (j < chars.length && MARK.test(chars[j]!)) j++;
      const next = chars[j];
      const joined = !RIGHT.includes(c) && c !== 'ء' && next !== undefined && (next === TATWEEL || (ARABIC.test(next) && next !== 'ء'));
      width += joined ? (c === 'ب' && next === 'ح' ? 0 : 10) : 30;
    }
  }
  return width;
}

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: advance(s) }) };
  }
};

const FONT = '700 40px Stub';
const places = (text: string): number[] => {
  const shares = prefixShares('ar', text, FONT)!;
  return Array.from(shares, (s) => Math.round(s * advance(text) * 1000) / 1000);
};

describe('the places of the caret along a title (#1819)', () => {
  it('a letter that ends the text before the caret is measured as it stands in the word', () => {
    // seen, noon, dal: the first two joined, 10 px each; dal ends the word.
    expect(places('سند')).toEqual([0, 10, 20, 50]);
    // Measured alone, "س" is 30 px wide: the caret would stand past the noon.
    expect(advance('س')).toBe(30);
  });

  it('every letter of a title has a place of its own, in order', () => {
    const text = 'حكاية سندباد البحري';
    const at = places(text);
    for (let k = 1; k < at.length; k++) expect(at[k]!, `after ${k} of ${JSON.stringify(text)}: ${at.join(' ')}`).toBeGreaterThan(at[k - 1]! + 1);
    expect(at[at.length - 1]).toBe(advance(text));
  });

  it('two letters set as one share its width', () => {
    const text = 'البحري';
    const at = places(text);
    // Alef, lam, then beh over hah: 10 px for the two, 5 px each.
    expect(at.slice(0, 5)).toEqual([0, 30, 40, 45, 50]);
    // The text before the caret, measured alone, gave both carets one place.
    expect(advance('الب')).toBe(advance('البح'));
  });

  it('the marks set on a letter add nothing, and the place after them is the letter\'s end', () => {
    const text = 'البرِّي';
    const at = places(text);
    const r = text.indexOf('ر');
    expect(at[r + 1]).toBe(at[r + 3]);
    expect(at[r + 2]).toBe(at[r + 3]);
    expect(at[r + 1]!).toBeGreaterThan(at[r]!);
  });

  it('a text that joins no letters is measured as it was', () => {
    expect(places('Title')).toEqual([0, 7, 14, 21, 28, 35]);
  });

  it('the caret and the click of a line agree', () => {
    const text = 'حكاية سندباد البحري';
    const box: BandLineBox = { x: 100, y: 0, width: advance(text) * 2, height: 40, text, font: FONT, plainStart: 0, lang: 'ar' };
    for (let k = 0; k < text.length; k++) {
      const a = bandPrefixX(box, k);
      const b = bandPrefixX(box, k + 1);
      expect(bandCharAtX(box, a + (b - a) * 0.25), `left of letter ${k}`).toBe(k);
      expect(bandCharAtX(box, a + (b - a) * 0.75), `right of letter ${k}`).toBe(k + 1);
    }
  });
});
