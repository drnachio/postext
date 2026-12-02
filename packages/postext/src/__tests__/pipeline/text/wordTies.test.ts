import { describe, it, expect } from 'vitest';
import { wordTies } from '../../../knuthPlass/wordTies.js';
import { spaceBreaking } from '../../../pipeline/text/spaceBreaks.js';
import { resolveBodyTextConfig, stripBodyTextDefaults } from '../../../index.js';

const ties = (text: string, language = 'ru') => wordTies(text, language).map((t) => `${t.strict ? '!' : ''}${t.text}`);

describe('word ties (#1747)', () => {
  it('keeps a preposition or a conjunction with the next word', () => {
    expect(ties('Он жил в лесу и пел')).toEqual(['в лесу', 'и пел']);
    expect(ties('«В лесу было тихо»')).toEqual(['!«В лесу']);
    expect(ties('Жив у лісі з мамою', 'uk')).toEqual(['у лісі', 'з мамою']);
    expect(ties('Къща на хълма', 'bg')).toEqual(['на хълма']);
    expect(ties('Кућа на брду', 'sr')).toEqual(['на брду']);
  });

  it('holds a short word that opens a sentence', () => {
    expect(ties('Он ушёл. В лесу тихо')).toEqual(['!В лесу']);
    expect(ties('Он ушёл в лес. И пел')).toEqual(['в лес.', '!И пел']);
    expect(ties('(слово). Но вышло. Над лесом')).toEqual(['!Но вышло.', 'Над лесом']);
  });

  it('keeps a particle with the word before it', () => {
    expect(ties('Сказал бы кто раньше')).toContain('Сказал бы');
    expect(ties('Он же, знаешь ли, прав')).toEqual(['Он же,', 'знаешь ли,']);
  });

  it('keeps initials with the surname, on either side', () => {
    expect(ties('А. С. Пушкин родился')).toEqual(['!А. С.', '!С. Пушкин']);
    expect(ties('Пушкин А. С. Стихотворения')).toContain('!Пушкин А.');
    expect(ties('Л.Н. Толстой')).toEqual(['!Л.Н. Толстой']);
  });

  it('keeps a number with its unit, sign or abbreviation', () => {
    expect(ties('вес 5 кг ровно')).toEqual(['!5 кг']);
    expect(ties('дом № 7 рядом')).toEqual(['!№ 7']);
    expect(ties('1812 г. начался, XIX в. прошёл')).toEqual(['!1812 г.', '!XIX в.']);
    expect(ties('тираж 1 000 000 экз.')).toEqual(['!1 000', '!000 000', '!000 экз.']);
    expect(ties('см. рис. 5 здесь')).toContain('!рис. 5');
    expect(ties('театр им. Чехова')).toEqual(['!им. Чехова']);
    expect(ties('1812 г. Наполеон')).toEqual(['!1812 г.']);
  });

  it('keeps an abbreviation whole', () => {
    expect(ties('хлеб и т. д.')).toEqual(['и т.', '!т. д.']);
    expect(ties('до 5 в. до н. э.').filter((t) => t.includes('н.'))).toEqual(['до н.', '!н. э.']);
  });

  it('starts no line with a dash', () => {
    expect(ties('Москва — столица')).toEqual(['!Москва —']);
    expect(ties('Мова – код', 'uk')).toEqual(['!Мова –']);
    expect(ties('Қала — орталық', 'kk')).toEqual(['!Қала —']);
  });

  it('leaves the words of other languages alone', () => {
    const rules = resolveBodyTextConfig(undefined, 'en');
    expect(rules.wordTies).toBe('allow');
    expect(spaceBreaking(rules)).toBeUndefined();
    expect(spaceBreaking(resolveBodyTextConfig({ wordTies: 'avoid' }, 'es'))).toBeUndefined();
  });

  it('is avoided by default in a document written in Cyrillic', () => {
    expect(spaceBreaking(resolveBodyTextConfig(undefined, 'ru'))).toEqual({ citations: 0, operators: 0, ties: 50000, tieLanguage: 'ru' });
    expect(spaceBreaking(resolveBodyTextConfig({ wordTies: 'allow' }, 'ru'))).toBeUndefined();
    expect(resolveBodyTextConfig(undefined, 'sr-Latn').wordTies).toBe('allow');
    expect(stripBodyTextDefaults({ wordTies: 'avoid' }, 'ru')).toBeUndefined();
    expect(stripBodyTextDefaults({ wordTies: 'allow' }, 'ru')).toEqual({ wordTies: 'allow' });
    expect(stripBodyTextDefaults({ wordTies: 'avoid' }, 'en')).toEqual({ wordTies: 'avoid' });
  });
});
