// The hyphenation patterns of every bundled language (#1276: split out of
// hyphenate.ts; #2190: core 10 vendored and all 49 pattern sets compressed).
import type { HyphenationLanguage } from '../liang.js';
import { CORE_PATTERNS } from './core/index.js';
import ru from './ru.js';
import uk from './uk.js';
import be from './be.js';
import bg from './bg.js';
import sr from './sr.js';
import mn from './mn.js';
import { bashkir, kazakh, kyrgyz, macedonian, tajik, tatar } from './cyrillicSyllables.js';
import { LATIN_PATTERNS } from './latin/index.js';
import { INDIC_PATTERNS } from './indic/index.js';
import type { HyphenationLocale } from '../../types.js';

/** The patterns by dictionary. */
export const PATTERNS: Record<HyphenationLocale, HyphenationLanguage> = {
  ...CORE_PATTERNS,
  // The Cyrillic languages: the TeX patterns of the hyph-utf8 package
  // (Russian, Ukrainian, Belarusian, Bulgarian, Serbian, Mongolian), and the
  // syllable rules of each orthography for those with none under an open
  // licence.
  'ru': ru,
  'uk': uk,
  'be': be,
  'bg': bg,
  'sr': sr,
  'mk': macedonian,
  'kk': kazakh,
  'ky': kyrgyz,
  'tt': tatar,
  'ba': bashkir,
  'tg': tajik,
  'mn': mn,
  // The Latin-script languages of hyph-utf8 under a permissive licence
  // (#1965).
  ...LATIN_PATTERNS,
  // The Indic languages of hyph-utf8 (#2014), under the MIT licence.
  ...INDIC_PATTERNS,
};
