import { afterEach, expect, it } from 'vitest';
import * as packaged from '../dist/index.js';
import * as reference from '../src/hyphenation/hyphenate.js';
import { useWasmHyphenator } from '../src/hyphenation/liang.js';
import { EDGE_CASES, LOCALE_SAMPLES } from '../src/__tests__/hyphenation/samples.js';

const both = [packaged, reference] as const;
afterEach(() => {
  for (const api of both) {
    api.setHyphenationLimits(undefined);
    api.setHyphenationRules();
  }
  useWasmHyphenator(true);
});

it('matches the checkout for each language, including original hyphens and slash breaks', () => {
  useWasmHyphenator(false);
  expect(packaged.HYPHENATION_LOCALES).toEqual(reference.HYPHENATION_LOCALES);
  for (const locale of reference.HYPHENATION_LOCALES) {
    expect(packaged.hyphenationLanguageLimits(locale)).toEqual(reference.hyphenationLanguageLimits(locale));
    const words = LOCALE_SAMPLES[locale]!;
    expect(words?.length, locale).toBeGreaterThan(0);
    for (const limits of [undefined, { leftMin: 3, rightMin: 3, minWordLength: 7 }, { leftMin: 1, rightMin: 1, minWordLength: 3 }]) {
      for (const api of both) api.setHyphenationLimits(limits);
      for (const text of [...words, ...EDGE_CASES, '📖 ' + words.join('\u00a0') + '\t' + words.join(' / ')]) {
        expect.soft(packaged.hyphenateByDictionary(text, locale), `${locale} ${text} ${JSON.stringify(limits)}`)
          .toEqual(reference.hyphenateByDictionary(text, locale));
      }
    }
  }
});

it('applies document overrides without storing them in the dictionary or leaking them to the next book', () => {
  useWasmHyphenator(false);
  const passage = 'Extraordinary extraordinary. Middleton California internationalization internacionalización. Barcelona';
  for (const rules of [
    { exceptions: ['ex-traordinary', 'Barce-lona'], exceptionsByLanguage: { en: ['extraordi-nary'], es: ['Barcelona'] } },
    { names: ['J. Middleton', 'California'], capitalized: false },
    { exceptions: ['Extraordinary', 'Cali-for-nia'], names: ['Middleton', 'California'] },
    undefined,
  ]) {
    for (const api of both) api.setHyphenationRules(rules);
    for (const locale of ['en-us', 'es', 'fr', 'en-gb']) {
      expect.soft(packaged.hyphenateText(passage, locale)).toEqual(reference.hyphenateText(passage, locale));
      expect.soft(packaged.hyphenateByDictionary(passage, locale)).toEqual(reference.hyphenateByDictionary(passage, locale));
    }
  }
});
