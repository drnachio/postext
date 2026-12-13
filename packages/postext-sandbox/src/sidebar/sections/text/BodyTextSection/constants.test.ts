import { describe, it, expect } from 'vitest';
import { DOCUMENT_LANGUAGES } from 'postext';
import { DOCUMENT_LOCALE_OPTIONS, LOCALE_OPTIONS, documentLocaleLabel, documentLocaleOptionsFor, groupedLocaleOptions, localeOptionsFor } from './constants.js';

describe('localeOptionsFor', () => {
  it('offers the bundled languages when the value is one of them', () => {
    expect(localeOptionsFor('es')).toBe(LOCALE_OPTIONS);
    expect(localeOptionsFor(undefined)).toBe(LOCALE_OPTIONS);
  });

  it('adds a tag the engine accepts but the list lacks, so the select shows it', () => {
    // A region tag, named after the language whose patterns it uses.
    expect(localeOptionsFor('es-ES').at(-1)).toEqual({ value: 'es-ES', label: 'Español (es-ES)' });
    expect(localeOptionsFor('en').at(-1)).toEqual({ value: 'en', label: 'English (en)' });
    // A language without patterns, as written.
    expect(localeOptionsFor('cs').at(-1)).toEqual({ value: 'cs', label: 'cs' });
    expect(localeOptionsFor('cs')).toHaveLength(LOCALE_OPTIONS.length + 1);
  });
});

describe('documentLocaleOptionsFor', () => {
  it('offers the hyphenation languages, Greek in both systems, the Cyrillic ones, Chinese in both scripts, Japanese, Korean, the Indic languages, the Southeast Asian ones and Arabic', () => {
    expect(DOCUMENT_LOCALE_OPTIONS.map((o) => o.value)).toEqual(['en-us', 'es', 'fr', 'de', 'it', 'pt', 'ca', 'nl',
      'en-GB', 'pl', 'cs', 'sk', 'hu', 'sv', 'da', 'nb', 'nn', 'fi', 'is', 'et', 'lt', 'lv', 'hr', 'sl', 'sr-Latn', 'ro', 'tr', 'cy', 'ga', 'eu', 'gl', 'af', 'la', 'el', 'grc', 'ru', 'uk', 'be', 'bg', 'sr', 'mk', 'kk', 'ky', 'tt', 'ba', 'tg', 'mn', 'zh-Hans', 'zh-Hant', 'zh-Hant-HK', 'ja', 'ko', 'hi', 'bn', 'pa', 'gu', 'ta', 'te', 'kn', 'ml', 'th', 'lo', 'km', 'my', 'ar', 'ar-EG', 'ar-MA']);
    expect(DOCUMENT_LOCALE_OPTIONS.slice(47, 52).map((o) => o.label)).toEqual(['中文（简体）', '中文（繁體）', '中文（香港）', '日本語', '한국어']);
    expect(DOCUMENT_LOCALE_OPTIONS.slice(-3).map((o) => o.label)).toEqual(['العربية', 'العربية (مصر)', 'العربية (المغرب)']);
    expect(documentLocaleOptionsFor('ar-MA')).toBe(DOCUMENT_LOCALE_OPTIONS);
    expect(documentLocaleOptionsFor('zh-Hant')).toBe(DOCUMENT_LOCALE_OPTIONS);
    expect(documentLocaleOptionsFor('ja')).toBe(DOCUMENT_LOCALE_OPTIONS);
    // The engine's list, name for name.
    expect(DOCUMENT_LOCALE_OPTIONS).toEqual(DOCUMENT_LANGUAGES.map((l) => ({ value: l.tag, label: l.name })));
  });

  it('names a stored tag after the language it reads as', () => {
    expect(documentLocaleOptionsFor('zh-TW').at(-1)).toEqual({ value: 'zh-TW', label: '中文（繁體） (zh-TW)' });
    expect(documentLocaleOptionsFor('zh-MO').at(-1)).toEqual({ value: 'zh-MO', label: '中文（香港） (zh-MO)' });
    expect(documentLocaleOptionsFor('zh-CN').at(-1)).toEqual({ value: 'zh-CN', label: '中文（简体） (zh-CN)' });
    expect(documentLocaleOptionsFor('es-ES').at(-1)).toEqual({ value: 'es-ES', label: 'Español (es-ES)' });
    expect(documentLocaleOptionsFor('sv-FI').at(-1)).toEqual({ value: 'sv-FI', label: 'Svenska (sv-FI)' });
    expect(documentLocaleOptionsFor('sr-Latn-RS').at(-1)).toEqual({ value: 'sr-Latn-RS', label: 'Srpski (latinica) (sr-Latn-RS)' });
    expect(documentLocaleOptionsFor('cs-CZ').at(-1)).toEqual({ value: 'cs-CZ', label: 'Čeština (cs-CZ)' });
    expect(documentLocaleOptionsFor('ar-SA').at(-1)).toEqual({ value: 'ar-SA', label: 'العربية (ar-SA)' });
    // Japanese is not Chinese: ja-JP reads as 日本語, never as a Chinese option.
    expect(documentLocaleOptionsFor('ja-JP').at(-1)).toEqual({ value: 'ja-JP', label: '日本語 (ja-JP)' });
    expect(documentLocaleOptionsFor('fa').at(-1)).toEqual({ value: 'fa', label: 'fa' });
  });
});

describe('documentLocaleLabel', () => {
  it('names a document language in its own language', () => {
    expect(documentLocaleLabel('es')).toBe('Español');
    expect(documentLocaleLabel('en')).toBe('English');
    expect(documentLocaleLabel('zh-Hans')).toBe('中文（简体）');
    expect(documentLocaleLabel('zh-TW')).toBe('中文（繁體）');
    expect(documentLocaleLabel('zh-HK')).toBe('中文（香港）');
    expect(documentLocaleLabel('zh-CN')).toBe('中文（简体）');
    expect(documentLocaleLabel('sv')).toBe('Svenska');
    expect(documentLocaleLabel('en-GB')).toBe('English (UK)');
    expect(documentLocaleLabel('fa')).toBe('fa');
    expect(documentLocaleLabel('ar-EG')).toBe('العربية (مصر)');
    expect(documentLocaleLabel('ar_SA')).toBe('العربية');
    expect(documentLocaleLabel('ja')).toBe('日本語');
    expect(documentLocaleLabel('ja_JP')).toBe('日本語');
  });
});

describe('groupedLocaleOptions', () => {
  const groups = { latin: 'Latin', greek: 'Greek', cyrillic: 'Cyrillic', cjk: 'CJK', indic: 'Indic', sea: 'Southeast Asian', arabic: 'Arabic' };
  it('lists the languages under their writing system, and notes those without patterns', () => {
    const grouped = groupedLocaleOptions(DOCUMENT_LOCALE_OPTIONS, groups, 'English patterns');
    expect([...new Set(grouped.map((o) => o.group))]).toEqual(['Latin', 'Greek', 'Cyrillic', 'CJK', 'Indic', 'Southeast Asian', 'Arabic']);
    expect(grouped.find((o) => o.value === 'hi')!.group).toBe('Indic');
    expect(grouped.find((o) => o.value === 'ml')!.group).toBe('Indic');
    expect(grouped.find((o) => o.value === 'th')!.group).toBe('Southeast Asian');
    expect(grouped.find((o) => o.value === 'my')!.group).toBe('Southeast Asian');
    expect(grouped.find((o) => o.value === 'sr-Latn')!.group).toBe('Latin');
    expect(grouped.find((o) => o.value === 'sr')!.group).toBe('Cyrillic');
    expect(grouped.filter((o) => o.description).map((o) => o.value)).toEqual(['cs', 'hu', 'lv', 'ro']);
    expect(groupedLocaleOptions(LOCALE_OPTIONS, groups).some((o) => o.description)).toBe(false);
  });
});
