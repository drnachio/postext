import { describe, it, expect } from 'vitest';
import { hasIndicText, needsComplexShaping, isIndicCodePoint } from '../complexShaping.js';

// Thai, Lao, Khmer and Myanmar go through HarfBuzz as the Indic scripts do
// (#2015): reordered and split vowels, stacked consonants and lifted tone
// marks, and each word read back through /ActualText.
describe('Southeast Asian scripts in the PDF (#2015)', () => {
  it('shapes Thai, Lao, Khmer and Myanmar with HarfBuzz', () => {
    for (const text of ['ภาษาไทย', 'ພາສາລາວ', 'ភាសាខ្មែរ', 'မြန်မာစာ', 'ꩠ', 'ꧠ']) {
      expect(hasIndicText(text)).toBe(true);
      expect(needsComplexShaping(text)).toBe(true);
    }
    expect(isIndicCodePoint(0x17d2)).toBe(true);
    expect(isIndicCodePoint(0x19e0)).toBe(true);
  });

  it('leaves Latin, Tibetan and Han text alone', () => {
    for (const text of ['Thai', 'བོད་', '中文']) expect(hasIndicText(text)).toBe(false);
  });
});
