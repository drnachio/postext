import { describe, it, expect } from 'vitest';
import { hyphenateByDictionary, matchHyphenationLocale, HYPHENATION_LOCALES } from '../../hyphenation/hyphenate.js';
import { DOCUMENT_LANGUAGES } from '../../hyphenation/locale.js';
import { cutsBetweenGraphemes } from '../../measure/graphemes.js';
import { joinedWordPieces } from '../../paint/wordPieces.js';
import { defaultResourceTypes } from '../../defaults/resources/resourceTypes.js';
import { defaultTableContinuationStrings } from '../../defaults/resources/tableStyle.js';

// Issue #2014: Indic scripts. Patterns from hyph-utf8 (Santhosh
// Thottingal's files, MIT), cuts that never part a syllable, painted
// pieces joined so the word is shaped and read back whole, and built-in
// strings in eight languages.

const SHY = String.fromCharCode(0xad);
const divided = (word: string, locale: string): string => hyphenateByDictionary(word, locale).split(SHY).join('-');

describe('Indic hyphenation (#2014)', () => {
  it('matches the tags of the eleven languages, in their own script only', () => {
    for (const tag of ['hi', 'mr', 'bn', 'as', 'pa', 'gu', 'or', 'ta', 'te', 'kn', 'ml'] as const) {
      expect(matchHyphenationLocale(tag)).toBe(tag);
      expect(HYPHENATION_LOCALES).toContain(tag);
    }
    expect(matchHyphenationLocale('hi-IN')).toBe('hi');
    expect(matchHyphenationLocale('pa-Guru')).toBe('pa');
    // Punjabi in Shahmukhi, Hindi in Latin letters: not these patterns.
    expect(matchHyphenationLocale('pa-Arab')).toBeUndefined();
    expect(matchHyphenationLocale('hi-Latn')).toBeUndefined();
  });

  it('divides between syllables, never inside a conjunct', () => {
    expect(divided('विश्वविद्यालयों', 'hi')).toBe('वि-श्व-वि-द्या-ल-यों');
    expect(divided('अंतरराष्ट्रीय', 'hi')).toBe('अं-त-र-रा-ष्ट्रीय');
    expect(divided('বিশ্ববিদ্যালয়', 'bn')).toBe('বি-শ্ব-বি-দ্যা-ল-য়');
    expect(divided('பல்கலைக்கழகம்', 'ta')).toBe('பல்-க-லைக்-க-ழ-கம்');
    expect(divided('സർവ്വകലാശാല', 'ml')).toBe('സർ-വ്വ-ക-ലാ-ശാല');
  });

  it('lists the eight languages with built-in strings in the language picker', () => {
    const names = new Map(DOCUMENT_LANGUAGES.map((l) => [l.tag, l.name]));
    expect(names.get('hi')).toBe('हिन्दी');
    expect(names.get('ta')).toBe('தமிழ்');
    for (const tag of ['bn', 'pa', 'gu', 'te', 'kn', 'ml']) expect(names.has(tag), tag).toBe(true);
  });

  it('names figures and tables and marks continued tables in each', () => {
    expect(defaultResourceTypes('hi')[0]!.name).toBe('चित्र');
    expect(defaultResourceTypes('hi-IN')[1]!.name).toBe('तालिका');
    expect(defaultResourceTypes('ta')[1]!.name).toBe('அட்டவணை');
    expect(defaultTableContinuationStrings('bn').continuesMarker).toBe('ক্রমশ');
    for (const tag of ['pa', 'gu', 'te', 'kn', 'ml']) expect(defaultResourceTypes(tag)[0]!.name, tag).not.toBe('Figure');
  });
});

describe('cuts between graphemes in Indic text (#2014)', () => {
  it('never parts a consonant from its vowel sign, virama or nukta', () => {
    const word = 'क्षत्रिय';
    // क ् ष त ् र ि य
    expect(cutsBetweenGraphemes(word, 1)).toBe(false); // before the virama
    expect(cutsBetweenGraphemes(word, 2)).toBe(false); // after it: a conjunct
    expect(cutsBetweenGraphemes(word, 6)).toBe(false); // before the i sign
    expect(cutsBetweenGraphemes(word, 7)).toBe(true); // before य
    expect(cutsBetweenGraphemes('पेड़', 3)).toBe(false); // before the nukta
    expect(cutsBetweenGraphemes('क्‍ष', 2)).toBe(false); // around a ZWJ
    expect(cutsBetweenGraphemes('abc', 1)).toBe(true);
    expect(cutsBetweenGraphemes('a😀', 2)).toBe(false);
  });
});

describe('the pieces of an Indic word are set as one text (#2014)', () => {
  it('joins them when the whole word is as wide as measured, even where each piece is too', () => {
    const width = (text: string): number => text.length * 10;
    expect(joinedWordPieces([{ text: 'कि', width: 20 }, { text: 'नारे', width: 40 }], width)).toEqual([[0, 2]]);
    // A Latin word of the same kind stays in its pieces.
    expect(joinedWordPieces([{ text: 'ab', width: 20 }, { text: 'cd', width: 20 }], width)).toEqual([]);
    // Not when the whole word is not as wide.
    expect(joinedWordPieces([{ text: 'कि', width: 20 }, { text: 'नारे', width: 45 }], width)).toEqual([]);
  });
});
