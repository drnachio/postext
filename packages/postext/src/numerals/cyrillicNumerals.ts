// The letter series of list items in the Cyrillic alphabets, named as in the
// W3C "Ready-made Counter Styles" (#1747).
import { languageOf } from '../hyphenation/locale.js';

/** The alphabets a numbering counts in, each without the letters its lists
 *  leave out (Russian ё, й, ъ, ы, ь). */
const ALPHABETS = {
  russian: 'абвгдежзиклмнопрстуфхцчшщэюя',
  ukrainian: 'абвгдеєжзиіклмнопрстуфхцчшюя',
  belorussian: 'абвгдеёжзійклмнопрстуўфхцчшыьэюя',
  bulgarian: 'абвгдежзийклмнопрстуфхцчшщъюя',
  serbian: 'абвгдђежзијклљмнњопрстћуфхцчџш',
  macedonian: 'абвгдѓежзѕијклљмнњопрстќуфхцчџш',
} as const;

type Alphabet = keyof typeof ALPHABETS;

/** The Cyrillic letter series: `lower-russian` а, б, в…, and the capitals. */
export type CyrillicNumeralStyle = `lower-${Alphabet}` | `upper-${Alphabet}`;

/** Every {@link CyrillicNumeralStyle}, in the order a picker lists them. */
export const CYRILLIC_NUMERAL_STYLES: readonly CyrillicNumeralStyle[] = Object.freeze(
  (Object.keys(ALPHABETS) as Alphabet[]).flatMap((a): CyrillicNumeralStyle[] => [`lower-${a}`, `upper-${a}`]),
);

const NAMES: ReadonlySet<string> = new Set(CYRILLIC_NUMERAL_STYLES);

export function isCyrillicNumeralStyle(style: string): style is CyrillicNumeralStyle {
  return NAMES.has(style);
}

/** The `n`th letter of the series; past the last one it goes on in two
 *  letters (яа, аа…), as `lower-alpha` does. Zero and below print nothing. */
export function cyrillicLettering(n: number, style: CyrillicNumeralStyle): string {
  if (!Number.isSafeInteger(n) || n < 1) return '';
  const letters = ALPHABETS[style.slice(6) as Alphabet];
  let s = '';
  for (let x = n; x > 0; x = Math.floor(x / letters.length)) {
    x -= 1;
    s = letters[x % letters.length]! + s;
  }
  return style.startsWith('upper') ? s.toUpperCase() : s;
}

const BY_LANGUAGE: Readonly<Record<string, Alphabet>> = {
  uk: 'ukrainian', be: 'belorussian', bg: 'bulgarian', sr: 'serbian', mk: 'macedonian',
};

/** The series of the document's language, what the tokens `а` and `А` name:
 *  the Russian one for a language with no series of its own. */
export function cyrillicLetterStyle(locale: string | undefined, upper = false): CyrillicNumeralStyle {
  const alphabet = BY_LANGUAGE[languageOf(locale) ?? ''] ?? 'russian';
  return `${upper ? 'upper' : 'lower'}-${alphabet}`;
}
