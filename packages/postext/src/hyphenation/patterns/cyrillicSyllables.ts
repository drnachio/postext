/**
 * Hyphenation of the Cyrillic languages with no patterns under an open
 * licence, written from the syllable rules of each orthography (#1747):
 * Macedonian, Kazakh, Kyrgyz, Tatar, Bashkir and Tajik.
 *
 * Their orthographies divide a word by its syllables, with a consonant
 * opening the syllable it precedes: one consonant between two vowels goes to
 * the second (ба-ла, са-ат), and of several only the last does (мек-теп,
 * ұлт-тық), so a syllable never starts with two consonants. No line starts
 * with ь or ъ, and no letter is left alone. Two vowels in a row divide
 * (са-ат, по-ет). Macedonian keeps with the next vowel the clusters a
 * Macedonian word can start with (сес-тра, ја-бла-ко): an obstruent before
 * р, л or в.
 */
import type { HyphenationLanguage } from '../liang.js';

const MARKS = 'ьъ';

/** The patterns of a language with these vowels and consonants, built lazily on first use. */
function bySyllable(vowels: string, consonants: string, extra: readonly string[] = []): HyphenationLanguage {
  return {
    leftmin: 2,
    rightmin: 2,
    build: () => {
      const all: string[] = [];
      for (const c of consonants) for (const v of vowels) all.push(`1${c}${v}`);
      for (const a of vowels) for (const b of vowels) all.push(`${a}1${b}`);
      // Nothing divides before a sign.
      for (const m of MARKS) all.push(`8${m}`);
      // A consonant followed by a sign and a vowel opens the next syllable with
      // it (Kyrgyz and Tatar loans: ком-пью-тер).
      for (const c of consonants) for (const m of MARKS) for (const v of vowels) all.push(`1${c}${m}${v}`, `${c}${m}8${v}`);
      // A word starts with no break before its first vowel: the consonants in
      // front of it go together (план, страна).
      all.push(...extra);
      return all.join('\n');
    },
  };
}

/** `у` between two vowels is a consonant in Kazakh (та-уы, дә-уір): the
 *  break goes before it and not after. */
const semivowel = (letter: string, vowels: string): string[] =>
  [...vowels].flatMap((a) => [...vowels].filter((b) => b !== letter).map((b) => `${a}3${letter}4${b}`));

/** A vowel before `letter` and a consonant after it: `letter` closes the
 *  syllable (тау-лар). */
const closing = (letter: string, vowels: string, consonants: string): string[] =>
  [...vowels].flatMap((a) => [...consonants].map((c) => `${a}2${letter}${c}`)).concat([...vowels].map((a) => `${a}2${letter}_`));

const KAZAKH_VOWELS = 'аәеёиоөуұүыіэюя';
const KAZAKH_CONSONANTS = 'бвгғджзйкқлмнңпрстфхһцчшщ';
export const kazakh = bySyllable(KAZAKH_VOWELS, KAZAKH_CONSONANTS, [
  ...semivowel('у', KAZAKH_VOWELS.replace('у', '')),
  ...closing('у', KAZAKH_VOWELS.replace(/[иу]/g, ''), KAZAKH_CONSONANTS),
]);

/** A long vowel of Kyrgyz is written double and stays whole (саат is sa-at
 *  in speech, but аа in ата-аа is one long vowel: таа-лим, оо-ру). */
const KYRGYZ_VOWELS = 'аеёиоөуүыэюя';
export const kyrgyz = bySyllable(KYRGYZ_VOWELS, 'бвгджзйклмнңпрстфхцчшщ', ['аа', 'оо', 'өө', 'уу', 'үү', 'ээ'].map((v) => `${v[0]}4${v[1]}`));

export const tatar = bySyllable('аәеёиоөуүыэюя', 'бвгджҗзйклмнңпрстфхһцчшщ');
export const bashkir = bySyllable('аәеёиоөуүыэюя', 'бвгғдҙжзйкҡлмнңпрсҫтфхһцчшщ');
export const tajik = bySyllable('аеёиӣоуӯэюя', 'бвгғджзйкқлмнпрстфхҳчҷш');

const MACEDONIAN_VOWELS = 'аеиоу';
const MACEDONIAN_CONSONANTS = 'бвгдѓжзѕјклљмнњпрстќфхцчџш';
const OBSTRUENTS = 'бвгдѓжзѕкпстќфхцчџш';
export const macedonian = bySyllable(MACEDONIAN_VOWELS, MACEDONIAN_CONSONANTS, [
  ...[...OBSTRUENTS].flatMap((o) => [...'рлв'].filter((l) => l !== o).flatMap((l) => [...MACEDONIAN_VOWELS].map((v) => `1${o}2${l}${v}`))),
  // с and ш open a cluster with a stop and its liquid: се-стра keeps стр.
  // A syllabic р between consonants carries its own syllable (крв, прст,
  // дрво → др-во).
  ...[...OBSTRUENTS].flatMap((o) => [...OBSTRUENTS].map((c) => `${o}р1${c}`)),
]);
