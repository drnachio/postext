import { describe, expect, it } from 'vitest';
import type { CslItem } from 'postext';
import { createCiteprocEngine, LOCALES, pickLocale, STYLES } from '../index.js';

const engine = createCiteprocEngine({ styles: STYLES, locales: LOCALES });
const items: CslItem[] = [
  { id: 'knuth', type: 'book', language: 'en', author: [{ family: 'Knuth', given: 'Donald' }], title: 'Digital Typography', issued: { 'date-parts': [[1999]] }, publisher: 'CSLI', 'publisher-place': 'Stanford' },
  { id: 'tschichold', type: 'book', language: 'ru', author: [{ family: 'Чихольд', given: 'Ян' }], title: 'Облик книги', issued: { 'date-parts': [[1980]] }, publisher: 'Книга', 'publisher-place': 'М.', 'number-of-pages': '239' },
  { id: 'gilenson', type: 'article-journal', language: 'ru', author: [{ family: 'Гиленсон', given: 'Павел Григорьевич' }], title: 'О переносах', 'container-title': 'Полиграфия', volume: '3', issue: '4', page: '12-19', issued: { 'date-parts': [[1974]] } },
  { id: 'all', type: 'article-journal', language: 'ru', author: ['Иванов', 'Петров', 'Сидоров', 'Орлов', 'Козлов'].map((family) => ({ family, given: 'Иван' })), title: 'Набор', 'container-title': 'Полиграфия', page: '1-2', issued: { 'date-parts': [[1975]] } },
];

describe('the Cyrillic locales and the GOST styles (#1747)', () => {
  it('picks the locale of each language, Serbian in either script', () => {
    const picked = ['ru', 'uk', 'bg', 'sr', 'sr-Cyrl', 'sr-Latn', 'sr-Latn-ME', 'mn'].map((t) => pickLocale(LOCALES, t));
    expect(picked).toEqual(['ru-RU', 'uk-UA', 'bg-BG', 'sr-Cyrl-RS', 'sr-Cyrl-RS', 'sr-Latn-RS', 'sr-Latn-RS', 'mn-MN']);
  });

  const bibliography = (style: string) => {
    const p = engine.createProcessor({ style, locale: 'ru-RU', items });
    const cites = p.cite([
      { mode: 'parenthetical', items: [{ id: 'knuth', locator: '12', label: 'page' }] },
      { mode: 'parenthetical', items: [{ id: 'tschichold' }, { id: 'gilenson' }] },
      { mode: 'parenthetical', items: [{ id: 'all' }] },
    ]);
    const plain = (t: string) => t.replace(/\p{Zs}/gu, ' ');
    return { cites: cites.map(plain), entries: p.bibliography().entries.map((e) => plain(e.html)) };
  };

  it('author-date: Cyrillic names before Latin ones, Russian terms', () => {
    const { cites, entries } = bibliography('gost-r-7-0-5-2008');
    expect(cites).toEqual(['[Knuth, 1999, с. 12]', '[Гиленсон, 1974; Чихольд, 1980]', '[Иванов и др., 1975]']);
    expect(entries.map((e) => /[А-ЯA-Z]\p{L}+/u.exec(e)![0])).toEqual(['Гиленсон', 'Иванов', 'Чихольд', 'Knuth']);
    expect(entries[0]).toContain('О переносах // Полиграфия. 1974. Т. 3. № 4. С. 12–19.');
    expect(entries[2]).toContain('М.: Книга, 1980. 239 с.');
  });

  it('numeric: in citation order, with «и др.» from four authors', () => {
    const { cites, entries } = bibliography('gost-r-7-0-5-2008-numeric');
    expect(cites[0]).toBe('[1, с. 12]');
    expect(entries[3]).toContain('Иванов И. и др. Набор // Полиграфия. 1975. С. 1–2.');
  });
});
