import { describe, it, expect } from 'vitest';
import { wordTies, wordTieLanguageOf } from '../../../knuthPlass/wordTies.js';
import { spaceBreaking } from '../../../pipeline/text/spaceBreaks.js';
import { resolveBodyTextConfig } from '../../../index.js';

const ties = (text: string, language: string) => wordTies(text, language).map((t) => `${t.strict ? '!' : ''}${t.text}`);

describe('word ties in Latin-script languages (#1965)', () => {
  it('keeps a Polish one-letter word with the next one', () => {
    expect(ties('Szedł w las i spał z psem', 'pl')).toEqual(['w las', 'i spał', 'z psem']);
    expect(ties('Był tam. W lesie cicho', 'pl')).toEqual(['!W lesie']);
    expect(ties('Ala ma kota', 'pl')).toEqual([]);
  });

  it('keeps the Czech, Slovak, Slovenian and Croatian one-letter words with the next one', () => {
    expect(ties('Šel k řece s otcem v lese', 'cs')).toEqual(['k řece', 's otcem', 'v lese']);
    expect(ties('Išiel k rieke s otcom', 'sk')).toEqual(['k rieke', 's otcom']);
    expect(ties('Šel je k reki z očetom', 'sl')).toEqual(['k reki', 'z očetom']);
    expect(ties('Išao je u grad s ocem', 'hr')).toEqual(['u grad', 's ocem']);
  });

  it('keeps the Hungarian articles with their noun', () => {
    expect(ties('Láttam a házat és az erdőt', 'hu')).toEqual(['a házat', 'az erdőt']);
  });

  it('keeps a number with its unit or abbreviation', () => {
    expect(ties('waży 5 kg i kosztuje 10 zł', 'pl')).toEqual(['!5 kg', 'i kosztuje', '!10 zł']);
    expect(ties('w XIX w. i 1990 r.', 'pl')).toEqual(['w XIX', '!XIX w.', 'i 1990', '!1990 r.']);
    expect(ties('zob. rys. 5 tutaj', 'pl')).toContain('!rys. 5');
    expect(ties('stojí 100 Kč', 'cs')).toEqual(['!100 Kč']);
    expect(ties('ára 300 Ft', 'hu')).toEqual(['!300 Ft']);
  });

  it('keeps initials with the surname', () => {
    expect(ties('J. Kowalski pisał', 'pl')).toEqual(['!J. Kowalski']);
  });

  it('reads the language from the tag', () => {
    expect(wordTieLanguageOf('pl-PL')).toBe('pl');
    expect(wordTieLanguageOf('cs')).toBe('cs');
    expect(wordTieLanguageOf('hu')).toBe('hu');
    expect(wordTieLanguageOf('ru')).toBe('ru');
    expect(wordTieLanguageOf('sv')).toBeUndefined();
    expect(wordTieLanguageOf('sr-Latn')).toBeUndefined();
  });

  it('is avoided by default in those languages, Czech and Hungarian included (no patterns ship for them)', () => {
    for (const tag of ['pl', 'cs', 'sk', 'sl', 'hr', 'hu']) {
      expect(resolveBodyTextConfig(undefined, tag).wordTies, tag).toBe('avoid');
      expect(spaceBreaking(resolveBodyTextConfig(undefined, tag))?.tieLanguage, tag).toBe(tag);
    }
    expect(resolveBodyTextConfig(undefined, 'sv').wordTies).toBe('allow');
    expect(spaceBreaking(resolveBodyTextConfig({ wordTies: 'allow' }, 'pl'))).toBeUndefined();
  });
});
