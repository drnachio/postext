import { describe, expect, it } from 'vitest';
import { parseMarkdown, mapInlineSnippet } from '../../parse/index.js';
import { smartQuoteText } from '../../parse/quotes/text.js';
import { quotePairsFor, quotePairsInPassage, resolveTypographyConfig } from '../../defaults/text/typography.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { chapterConfig } from '../../defaults/chapterStyles.js';
import { spaceBreakDemerits } from '../../knuthPlass/spaceBreaks.js';
import { spaceBreaking } from '../../pipeline/text/spaceBreaks.js';
import { buildDocument } from '../../pipeline/index.js';
import type { PostextConfig, ResolvedQuotePairs } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';

installSizedStub();

const auto = (tag: string): ResolvedQuotePairs => resolveTypographyConfig({ quotes: 'auto' }, tag)!.quotes;
const texts = (md: string, pairs: ResolvedQuotePairs) => parseMarkdown(md, { quotes: pairs }).filter((b) => b.text !== '').map((b) => b.text);

describe('quotation marks by the passage\'s language (#2012)', () => {
  it('names the language of the pairs under auto, not for pairs a book names', () => {
    expect(auto('pl')).toEqual({ primary: ['„', '”'], secondary: ['«', '»'], spaceInside: 'none', language: 'pl' });
    expect(resolveTypographyConfig({ quotes: { primary: ['»', '«'], secondary: ['›', '‹'] } }, 'pl')!.quotes.language).toBeUndefined();
    expect(quotePairsFor('pl')!.language).toBeUndefined();
    expect(quotePairsInPassage(auto('pl'), 'en')!.primary).toEqual(['“', '”']);
    const pl = auto('pl');
    expect(quotePairsInPassage(pl, 'pl-PL')).toBe(pl);
    expect(quotePairsInPassage(auto('pl'), 'la')).toBeUndefined();
  });

  it('sets an English run in a Polish book with English pairs', () => {
    const [text] = texts('Powiedział "to :ltr[is "fine" and \'so\']{lang=en} dobrze".', auto('pl'));
    expect(text).toBe('Powiedział „to is “fine” and ‘so’ dobrze”.');
  });

  it('sets a block inside a container that names its language with that language\'s pairs', () => {
    const md = 'Rzekł "tak".\n\n:::paragraphs{lang=en}\n> He said "it\'s \'fine\'".\n\nAnd "more".\n:::\n\nI "dalej".';
    expect(texts(md, auto('pl'))).toEqual(['Rzekł „tak”.', 'He said “it’s ‘fine’”.', 'And “more”.', 'I „dalej”.']);
    expect(parseMarkdown(md, { quotes: auto('pl') }).find((b) => b.type === 'blockquote')!.lang).toBe('en');
  });

  it('closes a quote with the pair it opened with across a change of language', () => {
    expect(texts('A :ltr["English words]{lang=en} then Polish".', auto('pl'))).toEqual(['A “English words then Polish”.']);
    expect(texts('Ona "mówi :ltr[and English]{lang=en}" tak.', auto('pl'))).toEqual(['Ona „mówi and English” tak.']);
    expect(texts('Il dit "oui :ltr[and "yes"]{lang=en}" ici.', auto('fr'))).toEqual(['Il dit « oui and “yes” » ici.']);
  });

  it('keeps the quotes of a passage in a language with no pairs as typed', () => {
    expect(texts('Rzekł :ltr["ave"]{lang=la} "tak".', auto('pl'))).toEqual(['Rzekł "ave" „tak”.']);
  });

  it('holds the pairs a book names in every passage', () => {
    const own: ResolvedQuotePairs = { primary: ['»', '«'], secondary: ['›', '‹'], spaceInside: 'none' };
    expect(texts('A "b" :ltr["c"]{lang=en}.', own)).toEqual(['A »b« »c«.']);
  });

  it('keeps the source map in step in a run that names its language', () => {
    const md = 'Tak :ltr["yes"]{lang=en} i "nie".';
    const [block] = parseMarkdown(md, { quotes: auto('pl') });
    expect(block!.text).toBe('Tak “yes” i „nie”.');
    expect(block!.sourceMap.length).toBe(block!.text.length);
    expect(md[block!.sourceMap[block!.text.indexOf('“')]!]).toBe('"');
    expect(md[block!.sourceMap[block!.text.indexOf('„')]!]).toBe('"');
    expect(md[block!.sourceMap[block!.text.indexOf('y')]!]).toBe('y');
    const caption = mapInlineSnippet('Mapa :ltr["map"]{lang=en}', { quotes: auto('pl') });
    expect(caption.text).toBe('Mapa “map”');
    expect(caption.sourceMap.length).toBe(caption.text.length);
  });

  it('prints the docs example as the docs say', () => {
    const md = 'Napisał "list" do brata.\n\n:::paragraphs{lang=en}\n"Dear brother," it began, "\'tis the season."\n:::\n\nI dodał :ltr["see you soon"]{lang=en} na końcu.';
    expect(texts(md, auto('pl'))).toEqual(['Napisał „list” do brata.', '“Dear brother,” it began, “’tis the season.”', 'I dodał “see you soon” na końcu.']);
  });

  it('sets a chapter style that hyphenates in another language with its pairs', () => {
    const book: PostextConfig = {
      locale: 'pl',
      typography: { quotes: 'auto' },
      chapterStyles: [{ id: 'letter', name: 'Letter', config: { bodyText: { hyphenation: { locale: 'en-GB' } } } }],
    };
    expect(resolveAllConfig(book).typography?.quotes.primary).toEqual(['„', '”']);
    expect(resolveAllConfig(chapterConfig(book, 'letter')).typography?.quotes).toMatchObject({ primary: ['‘', '’'], language: 'en-GB' });
  });
});

describe('apostrophes that open a word (#2012)', () => {
  const set = (text: string, pairs: ResolvedQuotePairs) => smartQuoteText(text, pairs)?.text ?? text;

  it('sets ’ for the English elisions and before digits', () => {
    const en = auto('en');
    expect(set("'Tis the season, 'twas said, rock 'n' roll, let 'em go in the '90s.", en)).toBe('’Tis the season, ’twas said, rock ’n’ roll, let ’em go in the ’90s.');
    expect(set("He said 'twas 'fine'.", en)).toBe('He said ’twas ‘fine’.');
    expect(set("'Tisket' is no elision", en)).toBe('‘Tisket’ is no elision');
  });

  it('follows the language of the passage', () => {
    expect(texts(":ltr['tis]{lang=en} i 'nie'", auto('pl'))).toEqual(['’tis i «nie»']);
    expect(set("Hij kwam 's avonds", auto('nl'))).toBe('Hij kwam ’s avonds');
    expect(set("So 'n Ding", auto('de'))).toBe('So ’n Ding');
    expect(set("'n bietjie", { primary: ['“', '”'], secondary: ['‘', '’'], spaceInside: 'none' })).toBe('’n bietjie');
  });
});

describe('word ties by the passage\'s language (#2012)', () => {
  const pieces = (text: string) => text.split(/( )/).filter((p) => p !== '');
  const costs = { citations: 0, operators: 0, ties: 100, tieLanguage: 'pl' };

  it('ties no Polish words in an English run of a Polish paragraph', () => {
    const p = pieces('Szedł w las and a dog i kot');
    const isSpace = (i: number) => p[i] === ' ';
    const en = new Set([6, 7, 8, 9, 10, 11]); // the run "and a dog "
    const all = spaceBreakDemerits(p, isSpace, costs)!;
    const ruled = spaceBreakDemerits(p, isSpace, costs, (i) => (en.has(i) ? 'en' : undefined))!;
    expect(p[8]).toBe('a');
    expect(all.has(9)).toBe(true);
    expect(ruled.has(9)).toBe(false);
    expect(ruled.has(3)).toBe(true); // "w las"
    expect(ruled.has(13)).toBe(true); // "i kot"
  });

  it('ties a Czech run in a Polish paragraph by the Czech rules', () => {
    const p = pieces('Szedł k řece a šel k mostu');
    const isSpace = (i: number) => p[i] === ' ';
    expect(spaceBreakDemerits(p, isSpace, costs)!.has(3)).toBe(false);
    const ruled = spaceBreakDemerits(p, isSpace, costs, (i) => (i >= 2 && i <= 5 ? 'cs' : undefined))!;
    expect(ruled.has(3)).toBe(true); // "k řece", Czech
    expect(ruled.has(7)).toBe(true); // "a šel", Polish
    expect(ruled.has(11)).toBe(false); // "k mostu" in Polish text
    expect(spaceBreaking(resolveAllConfig({ locale: 'en', bodyText: { wordTies: 'avoid' } }).bodyText)).toBeUndefined();
  });

  it('ties the words of a chapter style\'s language', () => {
    const book: PostextConfig = {
      locale: 'cs',
      chapterStyles: [
        { id: 'en', name: 'English', config: { bodyText: { hyphenation: { locale: 'en' } } } },
        { id: 'pl', name: 'Polish', config: { bodyText: { hyphenation: { locale: 'pl' } } } },
      ],
    };
    expect(resolveAllConfig(book).bodyText.wordTieLanguage).toBe('cs');
    expect(resolveAllConfig(chapterConfig(book, 'en')).bodyText.wordTieLanguage).toBeUndefined();
    expect(resolveAllConfig(chapterConfig(book, 'pl')).bodyText).toMatchObject({ wordTieLanguage: 'pl', wordTies: 'avoid' });
    const english: PostextConfig = { locale: 'en', chapterStyles: [{ id: 'pl', name: 'Polish', config: { bodyText: { hyphenation: { locale: 'pl' } } } }] };
    expect(resolveAllConfig(chapterConfig(english, 'pl')).bodyText).toMatchObject({ wordTieLanguage: 'pl', wordTies: 'avoid' });
  });

  it('lays out a Polish book with English passages', () => {
    const doc = buildDocument(
      { markdown: 'Powiedział "tak" w domu i :ltr[said "yes" in a house]{lang=en}.\n\n:::paragraphs{lang=en}\nA "letter" in a book.\n:::' },
      { locale: 'pl', typography: { quotes: 'auto' }, bodyText: { hyphenation: { enabled: false } } },
    );
    const text = doc.blocks.flatMap((b) => b.lines.map((l) => l.text)).join(' ');
    expect(text).toContain('„tak”');
    expect(text).toContain('“yes”');
    expect(text).toContain('“letter”');
  });
});
