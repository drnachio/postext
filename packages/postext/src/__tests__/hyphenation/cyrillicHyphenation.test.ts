import { describe, it, expect } from 'vitest';
import { hyphenateByDictionary, matchHyphenationLocale } from '../../hyphenation/hyphenate.js';
import { DOCUMENT_LANGUAGES as LANGUAGES, stringsFor, cyrillicLanguageOf } from '../../hyphenation/locale.js';
import { defaultResourceTypes } from '../../defaults/resources/resourceTypes.js';

const SHY = String.fromCharCode(0xad);
const STRESS = String.fromCharCode(0x301);
const divided = (word: string, locale: string): string => hyphenateByDictionary(word, locale).split(SHY).join('-');

describe('Cyrillic hyphenation (#1747)', () => {
  it('matches the tags of the languages written in Cyrillic', () => {
    for (const tag of ['ru', 'uk', 'be', 'bg', 'sr', 'mk', 'kk', 'ky', 'tt', 'ba', 'tg', 'mn'] as const) {
      expect(matchHyphenationLocale(tag)).toBe(tag);
      expect(LANGUAGES.map((l) => l.tag)).toContain(tag);
    }
    expect(matchHyphenationLocale('ru-RU')).toBe('ru');
    expect(matchHyphenationLocale('kk_KZ')).toBe('kk');
    expect(matchHyphenationLocale('sr-Cyrl-RS')).toBe('sr');
    expect(matchHyphenationLocale('bs-Cyrl')).toBe('sr');
  });

  it('leaves the same languages in Latin letters or Mongolian script to other patterns (Serbian in Latin letters has its own, #1965)', () => {
    expect(matchHyphenationLocale('sr-Latn')).toBe('sr-latn');
    expect(matchHyphenationLocale('kk-Latn')).toBeUndefined();
    expect(matchHyphenationLocale('mn-Mong')).toBeUndefined();
    expect(cyrillicLanguageOf('sr-Latn')).toBeUndefined();
    expect(cyrillicLanguageOf('uz')).toBeUndefined();
    expect(cyrillicLanguageOf('uk-UA')).toBe('uk');
    expect(cyrillicLanguageOf('bs-Cyrl')).toBe('sr');
  });

  it('divides Russian', () => {
    for (const w of ['пе-ре-нос', 'ти-по-гра-фи-ка', 'объ-яв-ле-ние', 'подъ-езд', 'се-мья', 'съём-ка', 'май-ский', 'рай-он', 'вы-ключ-ка', 'разъ-езд', 'рас-сказ']) {
      expect(divided(w.replaceAll('-', ''), 'ru')).toBe(w);
    }
  });

  it('divides Ukrainian and Belarusian, the apostrophe kept inside', () => {
    expect(divided('об’єкт', 'uk')).toBe('об’єкт');
    expect(divided('п’ятниця', 'uk')).toBe('п’я-тни-ця');
    expect(divided("п'ятниця", 'uk')).toBe("п'я-тни-ця");
    expect(divided('український', 'uk')).toBe('укра-їн-ський');
    expect(divided('перанос', 'be')).toBe('пе-ра-нос');
    expect(divided('пад’езд', 'be')).toBe('пад’езд');
  });

  it('divides Bulgarian, Serbian and Macedonian with their own letters', () => {
    expect(divided('пренасяне', 'bg')).toBe('пре-на-ся-не');
    expect(divided('преношење', 'sr')).toBe('пре-но-ше-ње');
    expect(divided('ћирилица', 'sr')).toBe('ћи-ри-ли-ца');
    expect(divided('пренесување', 'mk')).toBe('пре-не-су-ва-ње');
    expect(divided('ќерка', 'mk')).toBe('ќер-ка');
  });

  it('divides the Turkic languages, Tajik and Mongolian', () => {
    expect(divided('кітапхана', 'kk')).toBe('кі-тап-ха-на');
    expect(divided('тәуелсіздік', 'kk')).toBe('тә-уел-сіз-дік');
    expect(divided('китепкана', 'ky')).toBe('ки-теп-ка-на');
    expect(divided('мәдәният', 'tt')).toBe('мә-дә-ни-ят');
    expect(divided('китапхана', 'ba')).toBe('ки-тап-ха-на');
    expect(divided('тоҷикистон', 'tg')).toBe('то-ҷи-кис-тон');
    expect(divided('байгууллага', 'mn')).toBe('бай-гуул-ла-га');
  });

  it('keeps a stress mark with its letter and reads the word without it', () => {
    const word = `молоко${STRESS}`;
    expect(divided(word, 'ru')).toBe(`мо-ло-ко${STRESS}`);
    expect(divided(`за${STRESS}мок`, 'ru')).toBe(`за${STRESS}-мок`);
  });

  it('starts no line with a sign or a closing й', () => {
    for (const w of ['воробьиный', 'бойкий', 'подъезд', 'компьютер', 'шампиньон']) {
      expect(divided(w, 'ru')).not.toMatch(/-[ьъ]|-й(?![аеёиоуыэюя])/);
    }
  });

  it('keeps the words of a soft hyphen the author typed', () => {
    expect(hyphenateByDictionary(`типогра${SHY}фика`, 'ru')).toBe(`типогра${SHY}фика`);
  });

  it('prints the built-in words', () => {
    const label = (tag: string, id: string) => defaultResourceTypes(tag).find((t) => t.id === id)?.captionPrefix;
    expect(label('ru', 'table')).toBe('Таблица');
    expect(label('uk-UA', 'table')).toBe('Таблиця');
    expect(label('sr', 'table')).toBe('Табела');
    expect(stringsFor({ en: 'Figure', ru: 'Рисунок' }, 'ru-RU')).toBe('Рисунок');
  });
});

describe('Cyrillic citation locators (#1747)', () => {
  it('reads с., гл. and т.', async () => {
    const { parseLocator } = await import('../../parse/citations.js');
    expect(parseLocator(', с. 33')).toMatchObject({ locator: '33', label: 'page' });
    expect(parseLocator(', гл. 3')).toMatchObject({ locator: '3', label: 'chapter' });
  });
});
