// The literary codes the braille writer knows (#1977): Unified English
// Braille, the Spanish code (ONCE, Comisión Braille Española) and the
// French unified code (2008). Each table gives its letters, digits,
// indicators and punctuation as cells.

import { cell, cells } from './cells.js';
import type { ResolvedBrailleConfig } from '../types.js';

export type BrailleCodeId = ResolvedBrailleConfig['code'];

/** An emphasis's indicators: before one word, before a passage, and the
 *  terminator that ends a passage (or the emphasis inside a word). */
export interface EmphasisSigns {
  word: string;
  passage: string;
  end: string;
}

export interface CodeTable {
  id: BrailleCodeId;
  /** Lower-case letters, accented ones included, as cells. */
  letters: Record<string, string>;
  /** Before a capital letter. */
  capital: string;
  /** Before a word in capitals, and the terminator when lower case follows
   *  inside the word; absent when each capital is marked on its own. */
  capitalWord?: { start: string; end: string };
  numberSign: string;
  /** '0'–'9'. */
  digits: Record<string, string>;
  /** Signs that keep a number going when a digit follows them. */
  numberPunctuation: Record<string, string>;
  /** Before a letter a number would read as a digit (a–j), right after a
   *  number; absent when the code needs none. */
  letterAfterNumber?: string;
  /** The letters that need it. */
  digitLetters: string;
  punctuation: Record<string, string>;
  /** A double quotation mark that opens and one that closes, for `"`. */
  quoteOpen: string;
  quoteClose: string;
  apostrophe: string;
  hyphen: string;
  /** UEB's accent signs, written before the letter they mark, by the
   *  combining mark of the letter's decomposition. */
  accents?: Record<string, string>;
  emphasis?: { italic: EmphasisSigns; bold: EmphasisSigns };
  /** Before a letter standing alone that grade 2 would read as a word, and
   *  before a whole word kept uncontracted. */
  grade1?: { symbol: string; word: string };
  /** A transcriber's note's opening and closing signs. */
  noteOpen: string;
  noteClose: string;
  bullet: string;
  /** The Nemeth Code switch indicators (UEB text only). */
  nemeth?: { open: string; close: string };
}

const LATIN = 'abcdefghijklmnopqrstuvwxyz';
const LATIN_DOTS = ['1', '12', '14', '145', '15', '124', '1245', '125', '24', '245', '13', '123', '134', '1345', '135', '1234', '12345', '1235', '234', '2345', '136', '1236', '2456', '1346', '13456', '1356'];
const letters = (): Record<string, string> => Object.fromEntries([...LATIN].map((l, i) => [l, cell(LATIN_DOTS[i]!)]));
/** The digits written as the letters a–j (1 = a … 0 = j). */
const LETTER_DIGITS: Record<string, string> = Object.fromEntries([...'1234567890'].map((d, i) => [d, cell(LATIN_DOTS[i]!)]));

/** The Greek letters with no Latin letter of their own: theta, eta, chi. */
const GREEK_ODD: Record<string, string> = { '?': '1456', '!': '156', '&': '12346' };
/** UEB's Greek letters: dots 46 before a Latin letter. */
const GREEK: Record<string, string> = Object.fromEntries(
  Object.entries({ α: 'a', β: 'b', γ: 'g', δ: 'd', ε: 'e', ζ: 'z', η: '!', θ: '?', ι: 'i', κ: 'k', λ: 'l', μ: 'm', ν: 'n', ξ: 'x', ο: 'o', π: 'p', ρ: 'r', σ: 's', ς: 's', τ: 't', υ: 'u', φ: 'f', χ: '&', ψ: 'y', ω: 'w' })
    .map(([g, l]) => [g, cell('46') + cell(GREEK_ODD[l] ?? LATIN_DOTS[LATIN.indexOf(l)]!)]),
);

const UEB: CodeTable = {
  id: 'ueb',
  letters: { ...letters(), ...GREEK },
  capital: cell('6'),
  capitalWord: { start: cells('6-6'), end: cells('6-3') },
  numberSign: cell('3456'),
  digits: LETTER_DIGITS,
  numberPunctuation: { '.': cell('256'), ',': cell('2') },
  letterAfterNumber: cell('56'),
  digitLetters: 'abcdefghij',
  punctuation: {
    ',': cell('2'), '.': cell('256'), '?': cell('236'), '!': cell('235'), ';': cell('23'), ':': cell('25'),
    '–': cells('6-36'), '—': cells('5-6-36'), '…': cells('256-256-256'),
    '(': cells('5-126'), ')': cells('5-345'), '[': cells('46-126'), ']': cells('46-345'), '{': cells('456-126'), '}': cells('456-345'),
    '/': cells('456-34'), '\\': cells('456-16'), '*': cells('5-35'), '&': cells('4-12346'), '@': cells('4-1'), '#': cells('456-1456'),
    '%': cells('46-356'), '+': cells('5-235'), '=': cells('5-2356'), '<': cells('4-126'), '>': cells('4-345'), '×': cells('5-236'), '÷': cells('5-34'),
    '−': cells('5-36'), '$': cells('4-234'), '€': cells('4-15'), '£': cells('4-123'), '¢': cells('4-14'), '°': cells('45-245'),
    '_': cells('46-36'), '~': cells('4-35'), '|': cells('456-1256'), '^': cells('4-26'), '`': cells('4-16'), '•': cells('456-256'),
    '©': cells('45-14'), '®': cells('45-1235'), '™': cells('45-2345'), '§': cells('45-234'), '¶': cells('45-1234'),
    '“': cells('45-236'), '”': cells('45-356'), '‘': cells('6-236'), '’': cells('6-356'), '«': cell('236'), '»': cell('356'),
  },
  quoteOpen: cell('236'),
  quoteClose: cell('356'),
  apostrophe: cell('3'),
  hyphen: cell('36'),
  accents: {
    '\u0301': cells('45-34'), '\u0300': cells('45-16'), '\u0302': cells('45-146'), '\u0308': cells('45-25'),
    '\u0303': cells('45-12456'), '\u0327': cells('45-12346'), '\u030a': cells('45-1246'), '\u0306': cells('45-346'), '\u0304': cells('45-36'),
  },
  emphasis: {
    italic: { word: cells('46-2'), passage: cells('46-2356'), end: cells('46-3') },
    bold: { word: cells('45-2'), passage: cells('45-2356'), end: cells('45-3') },
  },
  grade1: { symbol: cell('56'), word: cells('56-56') },
  noteOpen: cells('4-46-126'),
  noteClose: cells('4-46-345'),
  bullet: cells('456-256'),
  nemeth: { open: cells('456-146'), close: cells('456-156') },
};

const SPANISH: CodeTable = {
  id: 'es',
  letters: { ...letters(), á: cell('12356'), é: cell('2346'), í: cell('34'), ó: cell('346'), ú: cell('23456'), ü: cell('1256'), ñ: cell('12456') },
  capital: cell('46'),
  numberSign: cell('3456'),
  digits: LETTER_DIGITS,
  // The decimal comma and the thousands point.
  numberPunctuation: { ',': cell('2'), '.': cell('3') },
  letterAfterNumber: cell('5'),
  digitLetters: 'abcdefghij',
  punctuation: {
    '.': cell('3'), ',': cell('2'), ';': cell('23'), ':': cell('25'), '¿': cell('26'), '?': cell('26'), '¡': cell('235'), '!': cell('235'),
    '“': cell('236'), '”': cell('236'), '«': cell('236'), '»': cell('236'), '(': cell('126'), ')': cell('345'),
    '—': cells('36-36'), '–': cells('36-36'), '…': cells('3-3-3'), '*': cell('35'),
  },
  quoteOpen: cell('236'),
  quoteClose: cell('236'),
  apostrophe: cell('3'),
  hyphen: cell('36'),
  noteOpen: cell('126'),
  noteClose: cell('345'),
  bullet: cells('36'),
};

/** French digits: Antoine notation (the letters a–j with dot 6). */
const ANTOINE: Record<string, string> = { '1': cell('16'), '2': cell('126'), '3': cell('146'), '4': cell('1456'), '5': cell('156'), '6': cell('1246'), '7': cell('12456'), '8': cell('1256'), '9': cell('246'), '0': cell('3456') };

const FRENCH: CodeTable = {
  id: 'fr',
  letters: {
    ...letters(), é: cell('123456'), à: cell('12356'), è: cell('2346'), ù: cell('23456'), â: cell('16'), ê: cell('126'), î: cell('146'), ô: cell('1456'),
    û: cell('156'), ë: cell('1246'), ï: cell('12456'), ü: cell('1256'), ç: cell('12346'), œ: cell('246'),
  },
  capital: cell('46'),
  numberSign: cell('6'),
  digits: ANTOINE,
  numberPunctuation: { ',': cell('2') },
  digitLetters: '',
  punctuation: {
    ',': cell('2'), ';': cell('23'), ':': cell('25'), '.': cell('256'), '?': cell('26'), '!': cell('235'),
    '«': cell('2356'), '»': cell('2356'), '“': cell('2356'), '”': cell('2356'), '(': cell('236'), ')': cell('356'),
    '—': cells('36-36'), '–': cells('36-36'), '…': cells('256-256-256'),
  },
  quoteOpen: cell('2356'),
  quoteClose: cell('2356'),
  apostrophe: cell('3'),
  hyphen: cell('36'),
  noteOpen: cell('236'),
  noteClose: cell('356'),
  bullet: cells('36'),
};

export const CODE_TABLES: Readonly<Record<BrailleCodeId, CodeTable>> = { ueb: UEB, es: SPANISH, fr: FRENCH };

/** UEB's grade 2 whole-word contractions: the alphabetic wordsigns, the
 *  strong wordsigns and the strong contractions, used only standing alone. */
export const UEB_WORDSIGNS: Readonly<Record<string, string>> = {
  but: cell('12'), can: cell('14'), do: cell('145'), every: cell('15'), from: cell('124'), go: cell('1245'), have: cell('125'),
  just: cell('245'), knowledge: cell('13'), like: cell('123'), more: cell('134'), not: cell('1345'), people: cell('1234'),
  quite: cell('12345'), rather: cell('1235'), so: cell('234'), that: cell('2345'), us: cell('136'), very: cell('1236'),
  will: cell('2456'), it: cell('1346'), you: cell('13456'), as: cell('1356'),
  child: cell('16'), shall: cell('146'), this: cell('1456'), which: cell('156'), out: cell('1256'), still: cell('34'),
  and: cell('12346'), for: cell('123456'), of: cell('12356'), the: cell('2346'), with: cell('23456'),
};
