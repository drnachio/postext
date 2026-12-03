import { describe, it, expect } from 'vitest';
import { formatNumeral, parseNumberFormat, CYRILLIC_NUMERAL_STYLES } from '../../index.js';
import { numberToWords, caseWords } from '../../numerals/numberWords.js';
import { formatCounter } from '../../numerals/numbering.js';

describe('Cyrillic letter numbering (#1747)', () => {
  const list = (style: string, n: number) => Array.from({ length: n }, (_, i) => formatNumeral(i + 1, parseNumberFormat(style)!)).join('');

  it('leaves out the letters lists leave out', () => {
    expect(list('lower-russian', 28)).toBe('абвгдежзиклмнопрстуфхцчшщэюя');
    expect(list('upper-ukrainian', 8)).toBe('АБВГДЕЄЖ');
    expect(list('lower-serbian', 6)).toBe('абвгдђ');
    expect(list('lower-macedonian', 6)).toBe('абвгдѓ');
    expect(list('lower-bulgarian', 10)).toBe('абвгдежзий');
    expect(list('lower-belorussian', 10)).toBe('абвгдеёжзі');
  });

  it('goes on in two letters', () => {
    expect(formatNumeral(29, 'lower-russian')).toBe('аа');
    expect(formatNumeral(0, 'lower-russian')).toBe('');
  });

  it('reads the tokens in the alphabet of the document', () => {
    expect(parseNumberFormat('а')).toBe('lower-russian');
    expect(parseNumberFormat('А', 'uk')).toBe('upper-ukrainian');
    expect(parseNumberFormat('а', 'sr-RS')).toBe('lower-serbian');
    // The Latin letters keep their series.
    expect(parseNumberFormat('a', 'ru')).toBe('lower-alpha');
    expect(CYRILLIC_NUMERAL_STYLES).toHaveLength(12);
  });
});

describe('Slavic number words (#1747)', () => {
  const ord = (n: number, locale: string, gender?: 'masculine' | 'feminine' | 'neuter') => numberToWords(n, 'ordinal', locale, gender ? { gender } : {});
  const card = (n: number, locale: string, gender?: 'masculine' | 'feminine' | 'neuter') => numberToWords(n, 'cardinal', locale, gender ? { gender } : {});

  it('numbers a chapter in the gender of its word', () => {
    expect(ord(1, 'ru')).toBe('первая');
    expect(ord(1, 'uk')).toBe('перший');
    expect(ord(1, 'be')).toBe('першы');
    expect(ord(1, 'bg')).toBe('първа');
    expect(ord(1, 'sr')).toBe('прво');
    expect(ord(1, 'mk')).toBe('прво');
    expect(ord(3, 'ru', 'masculine')).toBe('третий');
    expect(ord(3, 'uk', 'feminine')).toBe('третя');
    expect(ord(2, 'ru', 'neuter')).toBe('второе');
  });

  it('inflects the last word alone', () => {
    expect(ord(21, 'ru')).toBe('двадцать первая');
    expect(ord(40, 'ru')).toBe('сороковая');
    expect(ord(115, 'ru')).toBe('сто пятнадцатая');
    expect(ord(300, 'uk')).toBe('трьохсотий');
    expect(ord(57, 'be')).toBe('пяцьдзясят сёмы');
    expect(ord(21, 'bg')).toBe('двадесет и първа');
    expect(ord(121, 'bg')).toBe('сто двадесет и първа');
    expect(ord(100, 'bg')).toBe('стотна');
    expect(ord(25, 'sr')).toBe('двадесет пето');
    expect(ord(21, 'mk')).toBe('дваесет и прво');
  });

  it('counts', () => {
    expect(card(21, 'ru')).toBe('двадцать один');
    expect(card(22, 'ru', 'feminine')).toBe('двадцать две');
    expect(card(2024, 'ru')).toBe('две тысячи двадцать четыре');
    expect(card(21000, 'ru')).toBe('двадцать одна тысяча');
    expect(card(11000, 'uk')).toBe('одинадцять тисяч');
    expect(card(1200, 'bg')).toBe('хиляда и двеста');
    expect(card(2345, 'mk')).toBe('две илјади триста четириесет и пет');
    expect(card(5000, 'sr')).toBe('пет хиљада');
    expect(card(1000, 'sr')).toBe('хиљаду');
    expect(ord(1000, 'ru')).toBe('1000');
  });

  it('fills a heading template', () => {
    expect(formatCounter(1, 'Ordinal', 'ru')).toBe('Первая');
    expect(formatCounter(2, 'ORDINAL', 'uk')).toBe('ДРУГИЙ');
    expect(caseWords('девʼятий', 'upper', 'uk')).toBe('ДЕВʼЯТИЙ');
  });
});
