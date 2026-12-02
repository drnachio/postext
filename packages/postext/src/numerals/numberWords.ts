/**
 * Numbers spelled out in words — "twenty-one", "twenty-first", "veintiuno",
 * "vigesimoprimero", 二十一, 第二十一, الحادي والعشرون — for heading numbering
 * templates (`{1:words}`, `{1:ordinal}`) and the `{numberWords}` /
 * `{numberOrdinalWords}` design placeholders. English, Spanish, French,
 * Italian, German, Catalan, Portuguese, Greek, the Slavic languages of the Cyrillic script
 * (Russian, Ukrainian, Belarusian, Bulgarian, Serbian, Macedonian), Chinese (in the document's
 * script: 一万 / 一萬), Japanese (百一, where Chinese writes 一百零一) and Arabic;
 * any other language takes the English words, like the other localised
 * strings (table continuation labels). Masculine forms by default, as a
 * chapter or a part is numbered ("capítulo primero", « chapitre premier »,
 * الفصل الأول); the Romance languages and Arabic also have the feminine
 * ("lección primera", الليلة الأولى), German the strong endings of a
 * heading without an article ("Erstes Kapitel", see
 * {@link NumberWordsOptions}). Greek is neuter by default, as a κεφάλαιο
 * is numbered ("Κεφάλαιο πρώτο"), and has the other two genders;
 * the Slavic ordinals take the gender of their chapter («Глава первая»,
 * «Розділ перший», «Поглавље прво») and have all three.
 */
import { stringsKeyOf } from '../hyphenation/locale.js';
import { chineseNumeral } from './chineseNumerals.js';
import { japaneseNumeral } from './japaneseNumerals.js';
import { arabicCardinal, arabicOrdinal, type ArabicSpelling } from './arabicNumberWords.js';
import {
  catalanCardinal, catalanOrdinal, frenchCardinal, frenchOrdinal, italianCardinal, italianOrdinal,
  portugueseCardinal, portugueseOrdinal, type RomanceGender,
} from './romanceNumberWords.js';
import { germanCardinal, germanOrdinal } from './germanNumberWords.js';
import { slavicCardinal, slavicOrdinal, SLAVIC_HEADING_GENDER, type SlavicLanguage } from './slavicNumberWords.js';
import { greekCardinal, greekOrdinal, type GreekGender } from './greekNumberWords.js';
import { toCapitals } from '../pipeline/text/greekCaps.js';

/** Cardinal ("twenty-one") or ordinal ("twenty-first"). */
export type NumberWordsKind = 'cardinal' | 'ordinal';

/** The gender of the counted noun. `'neuter'` is German's, Greek's and the
 *  Slavic languages';
 *  the other languages read it as masculine. */
export type NumberWordsGender = 'masculine' | 'feminine' | 'neuter';

/** How a language that inflects its number words writes them. Arabic reads
 *  both fields, the Romance languages, German and the Slavic languages the gender; English,
 *  Chinese and Japanese ignore them. */
export interface NumberWordsOptions {
  /** The gender of the counted noun: الفصل الأول but الليلة الأولى, واحد
   *  وعشرون but إحدى عشرة; « chapitre premier » but « partie première »,
   *  "capitolo primo" but "parte prima". Default `'masculine'`, except in
   *  German, where no gender gives the weak ordinal after the article
   *  ("das erste Kapitel") and a gender the strong one ("Erster Teil",
   *  "Erste Lektion", "Erstes Kapitel"), and in Greek, where it is
   *  `'neuter'` («κεφάλαιο πρώτο», but «ενότητα πρώτη», «τόμος πρώτος»), and in the
   *  Slavic ordinals, where it is the gender of the chapter («Глава
   *  первая», «Розділ перший», «Поглавље прво»). */
  gender?: NumberWordsGender;
  /** `'classical'` spells the Arabic hundreds مائة (Bulaq orthography);
   *  default `'modern'`, مئة. */
  spelling?: ArabicSpelling;
}

/** Largest number spelled out; anything past it prints in digits. */
const MAX_CARDINAL = 999_999;
/** Largest Spanish, Catalan, Portuguese, Greek and Slavic ordinal spelled out. */
const MAX_ORDINAL_IBERIAN = 999;

type Language = 'en' | 'es' | 'fr' | 'it' | 'de' | 'ca' | 'pt' | 'el' | 'zh-hans' | 'zh-hant' | 'ja' | 'ar' | SlavicLanguage;

const LANGUAGES: ReadonlySet<string> = new Set<Language>(['es', 'fr', 'it', 'de', 'ca', 'pt', 'el', 'zh-hans', 'zh-hant', 'ja', 'ar', 'ru', 'uk', 'be', 'bg', 'sr', 'mk']);

function language(locale: string | undefined): Language {
  const key = stringsKeyOf(locale ?? 'en');
  // Ancient Greek takes the modern Greek words, as for the other strings.
  if (key === 'grc') return 'el';
  return LANGUAGES.has(key) ? key as Language : 'en';
}

/** Portuguese as Portugal and Africa write it (`pt-PT`, `pt-AO`…): any
 *  region but Brazil's; bare `pt` is Brazilian, as in CLDR. */
function europeanPortuguese(locale: string | undefined): boolean {
  const region = /^pt[-_]([a-z]{2})\b/i.exec(locale ?? '')?.[1];
  return region !== undefined && region.toUpperCase() !== 'BR';
}

// --- English ---------------------------------------------------------------

const EN_ONES = [
  '', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten',
  'eleven', 'twelve', 'thirteen', 'fourteen', 'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen',
];
const EN_TENS = ['', '', 'twenty', 'thirty', 'forty', 'fifty', 'sixty', 'seventy', 'eighty', 'ninety'];

function enBelow1000(n: number): string {
  const hundreds = Math.floor(n / 100);
  const rest = n % 100;
  const tail = rest < 20
    ? EN_ONES[rest]!
    : EN_TENS[Math.floor(rest / 10)]! + (rest % 10 ? `-${EN_ONES[rest % 10]}` : '');
  if (hundreds === 0) return tail;
  return `${EN_ONES[hundreds]} hundred${tail ? ` ${tail}` : ''}`;
}

function enCardinal(n: number): string {
  const thousands = Math.floor(n / 1000);
  const rest = n % 1000;
  if (thousands === 0) return enBelow1000(rest);
  return `${enBelow1000(thousands)} thousand${rest ? ` ${enBelow1000(rest)}` : ''}`;
}

const EN_IRREGULAR_ORDINALS: Record<string, string> = {
  one: 'first', two: 'second', three: 'third', five: 'fifth', eight: 'eighth', nine: 'ninth', twelve: 'twelfth',
};

/** The cardinal with its last word made ordinal: "twenty-one" → "twenty-first". */
function enOrdinal(n: number): string {
  const cardinal = enCardinal(n);
  const cut = Math.max(cardinal.lastIndexOf(' '), cardinal.lastIndexOf('-')) + 1;
  const last = cardinal.slice(cut);
  const ordinal = EN_IRREGULAR_ORDINALS[last]
    ?? (last.endsWith('y') ? `${last.slice(0, -1)}ieth` : `${last}th`);
  return cardinal.slice(0, cut) + ordinal;
}

// --- Spanish ---------------------------------------------------------------

const ES_BELOW_30 = [
  '', 'uno', 'dos', 'tres', 'cuatro', 'cinco', 'seis', 'siete', 'ocho', 'nueve', 'diez',
  'once', 'doce', 'trece', 'catorce', 'quince', 'dieciséis', 'diecisiete', 'dieciocho', 'diecinueve',
  'veinte', 'veintiuno', 'veintidós', 'veintitrés', 'veinticuatro', 'veinticinco', 'veintiséis',
  'veintisiete', 'veintiocho', 'veintinueve',
];
const ES_TENS = ['', '', '', 'treinta', 'cuarenta', 'cincuenta', 'sesenta', 'setenta', 'ochenta', 'noventa'];
const ES_HUNDREDS = [
  '', 'ciento', 'doscientos', 'trescientos', 'cuatrocientos', 'quinientos', 'seiscientos',
  'setecientos', 'ochocientos', 'novecientos',
];

/** Each word of a Spanish cardinal in the feminine: una, veintiuna,
 *  doscientas, veintiuna mil. */
function esFeminineCardinal(words: string): string {
  return words.replace(/[^ ]+/g, (w) => {
    if (w === 'uno' || w === 'un') return 'una';
    if (w === 'veintiuno' || w === 'veintiún') return 'veintiuna';
    return w.endsWith('ientos') ? `${w.slice(0, -2)}as` : w;
  });
}

function esBelow100(n: number): string {
  if (n < 30) return ES_BELOW_30[n]!;
  const unit = n % 10;
  return ES_TENS[Math.floor(n / 10)]! + (unit ? ` y ${ES_BELOW_30[unit]}` : '');
}

function esBelow1000(n: number): string {
  if (n === 100) return 'cien';
  const hundreds = Math.floor(n / 100);
  const rest = n % 100;
  if (hundreds === 0) return esBelow100(rest);
  return ES_HUNDREDS[hundreds]! + (rest ? ` ${esBelow100(rest)}` : '');
}

function esCardinal(n: number): string {
  const thousands = Math.floor(n / 1000);
  const rest = n % 1000;
  if (thousands === 0) return esBelow1000(rest);
  // "mil", "dos mil"; a final "uno" shortens before "mil": "veintiún mil",
  // "treinta y un mil".
  const head = thousands === 1
    ? 'mil'
    : `${esBelow1000(thousands).replace(/veintiuno$/, 'veintiún').replace(/uno$/, 'un')} mil`;
  return head + (rest ? ` ${esBelow1000(rest)}` : '');
}

const ES_ORDINAL_UNITS = ['', 'primero', 'segundo', 'tercero', 'cuarto', 'quinto', 'sexto', 'séptimo', 'octavo', 'noveno'];
const ES_ORDINAL_TENS = [
  '', 'décimo', 'vigésimo', 'trigésimo', 'cuadragésimo', 'quincuagésimo', 'sexagésimo',
  'septuagésimo', 'octogésimo', 'nonagésimo',
];
const ES_ORDINAL_HUNDREDS = [
  '', 'centésimo', 'ducentésimo', 'tricentésimo', 'cuadringentésimo', 'quingentésimo',
  'sexcentésimo', 'septingentésimo', 'octingentésimo', 'noningentésimo',
];

/** One word, as the RAE prefers from 13 to 29: "decimotercero",
 *  "vigesimoprimero", "decimoctavo". */
function esJoinedOrdinal(prefix: 'decimo' | 'vigesimo', unit: number): string {
  const word = ES_ORDINAL_UNITS[unit]!;
  return word.startsWith('o') ? prefix + word.slice(1) : prefix + word;
}

function esOrdinalBelow100(n: number): string {
  if (n < 10) return ES_ORDINAL_UNITS[n]!;
  if (n === 11) return 'undécimo';
  if (n === 12) return 'duodécimo';
  const tens = Math.floor(n / 10);
  const unit = n % 10;
  if (unit === 0) return ES_ORDINAL_TENS[tens]!;
  if (tens === 1) return esJoinedOrdinal('decimo', unit);
  if (tens === 2) return esJoinedOrdinal('vigesimo', unit);
  return `${ES_ORDINAL_TENS[tens]} ${ES_ORDINAL_UNITS[unit]}`;
}

function esOrdinal(n: number): string {
  const hundreds = Math.floor(n / 100);
  const rest = n % 100;
  if (hundreds === 0) return esOrdinalBelow100(rest);
  return ES_ORDINAL_HUNDREDS[hundreds]! + (rest ? ` ${esOrdinalBelow100(rest)}` : '');
}

/**
 * `n` spelled out in lower case, in the document language (`locale`:
 * `'es'` or a Spanish tag gives Spanish, and likewise French, Italian,
 * German, Catalan, Portuguese — Brazilian unless the tag names another
 * region; German with *ss* in Switzerland — and Greek (`grc` too), the Slavic languages of the Cyrillic script, a Chinese tag Chinese numerals
 * in its script, a Japanese tag Japanese kanji numerals, an Arabic tag
 * Arabic words in the spelling of `options`, anything else English; the
 * inflecting languages in the gender of `options`). Numbers past 999 999
 * (Spanish, Catalan, Portuguese, Greek and Slavic ordinals: past 999; Chinese and
 * Japanese: past 10¹⁶ − 1; Arabic: cardinals past 99 999, ordinals past
 * 9 999) print in digits; zero and below print nothing, like the other
 * numeral formats.
 */
export function numberToWords(n: number, kind: NumberWordsKind = 'cardinal', locale?: string, options: NumberWordsOptions = {}): string {
  if (!Number.isInteger(n) || n < 1) return n > 0 ? String(n) : '';
  const lang = language(locale);
  const gender: RomanceGender = options.gender === 'feminine' ? 'feminine' : 'masculine';
  if (lang === 'ar') {
    const arabic = { ...options, gender };
    return kind === 'ordinal' ? arabicOrdinal(n, arabic) : arabicCardinal(n, arabic);
  }
  if (lang === 'zh-hans' || lang === 'zh-hant') {
    // Informal numerals; the ordinal is 第 before them (第十二).
    const numeral = chineseNumeral(n, 'informal', lang === 'zh-hant');
    return kind === 'ordinal' ? `第${numeral}` : numeral;
  }
  if (lang === 'el') {
    // Neuter unless the template names another gender: κεφάλαιο πρώτο.
    const greek: GreekGender = options.gender ?? 'neuter';
    if (kind === 'ordinal') return n > MAX_ORDINAL_IBERIAN ? String(n) : greekOrdinal(n, greek);
    return n > MAX_CARDINAL ? String(n) : greekCardinal(n, greek);
  }
  if (lang in SLAVIC_HEADING_GENDER) {
    const slavic = lang as SlavicLanguage;
    if (kind === 'ordinal') return n > MAX_ORDINAL_IBERIAN ? String(n) : slavicOrdinal(n, slavic, options.gender ?? SLAVIC_HEADING_GENDER[slavic]);
    return n > MAX_CARDINAL ? String(n) : slavicCardinal(n, slavic, options.gender);
  }
  if (lang === 'ja') {
    // The counted kanji numerals as they are read (二十一, 百一, 一万一:
    // no 一 before 十百千, no 零 for a gap); the ordinal is 第 before
    // them (第一, 第二十一), as chapters are numbered (第一章).
    const numeral = japaneseNumeral(n, 'informal');
    return kind === 'ordinal' ? `第${numeral}` : numeral;
  }
  if (kind === 'ordinal') {
    if (lang === 'es' || lang === 'ca' || lang === 'pt') {
      if (n > MAX_ORDINAL_IBERIAN) return String(n);
      if (lang === 'ca') return catalanOrdinal(n, gender);
      if (lang === 'pt') return portugueseOrdinal(n, gender);
      // Every word of a Spanish ordinal ends in -o: vigesimoprimera,
      // trigésima cuarta.
      return gender === 'feminine' ? esOrdinal(n).replace(/o(?= |$)/g, 'a') : esOrdinal(n);
    }
    if (n > MAX_CARDINAL) return String(n);
    if (lang === 'fr') return frenchOrdinal(n, gender);
    if (lang === 'it') return italianOrdinal(n, gender);
    if (lang === 'de') return germanOrdinal(n, options.gender, locale);
    return enOrdinal(n);
  }
  if (n > MAX_CARDINAL) return String(n);
  switch (lang) {
    case 'es': return gender === 'feminine' ? esFeminineCardinal(esCardinal(n)) : esCardinal(n);
    case 'fr': return frenchCardinal(n, gender);
    case 'it': return italianCardinal(n, gender);
    case 'ca': return catalanCardinal(n, gender);
    case 'pt': return portugueseCardinal(n, gender, europeanPortuguese(locale));
    // The counting form, alike for every gender: eins, einundzwanzig.
    case 'de': return germanCardinal(n, locale);
    default: return enCardinal(n);
  }
}

/** Letter case of spelled-out words: as spelled, first letter capital, or
 *  all capitals. */
export type WordsCase = 'lower' | 'capital' | 'upper';

export function caseWords(words: string, wordsCase: WordsCase, locale?: string): string {
  // Han and Arabic characters have no case: the variants print alike.
  // German capitals follow the language's own rules: ß becomes SS; Greek
  // capitals drop the accents (ΕΙΚΟΣΤΟ ΠΡΩΤΟ).
  const lang = language(locale);
  const tag = lang === 'zh-hans' || lang === 'zh-hant' || lang === 'ja' || lang === 'ar' ? 'en' : lang;
  if (wordsCase === 'upper') return toCapitals(words, tag);
  // A Greek capital before lower-case letters keeps its accent (Ένα), which
  // the Greek locale's uppercasing would drop.
  if (wordsCase === 'capital') return words.charAt(0).toLocaleUpperCase(lang === 'el' ? 'en' : tag) + words.slice(1);
  return words;
}
