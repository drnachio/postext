// The hyphenation patterns of every bundled language (#1276: split out of
// hyphenate.ts).
import type { HyphenationLanguage } from 'hypher';
import enUs from 'hyphenation.en-us';
import es from 'hyphenation.es';
import fr from 'hyphenation.fr';
import de from 'hyphenation.de';
import it from 'hyphenation.it';
import pt from 'hyphenation.pt';
import ca from 'hyphenation.ca';
import nl from 'hyphenation.nl';
import el from 'hyphenation.el-monoton';
import grc from 'hyphenation.el-polyton';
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


/** Catalan words the IEC divides at their prefix rather than by syllable
 *  (*Llibre d'estil*, VI § 2.7): `vos-altres`, not `vo-saltres`. */
const CATALAN_EXCEPTIONS = [
  'nos‧al‧tres', 'vos‧al‧tres', 'ben‧es‧tar', 'mal‧es‧tar', 'mal‧en‧tès', 'mal‧en‧te‧sa', 'mal‧en‧te‧sos',
  'mal‧en‧te‧ses', 'mal‧au‧rat', 'mal‧au‧ra‧da', 'mal‧au‧rats', 'mal‧au‧ra‧des', 'des‧en‧gany',
  'des‧en‧ga‧nys', 'des‧en‧ga‧nyar', 'des‧en‧ga‧nyat', 'des‧en‧ga‧nya‧da', 'des‧i‧gual', 'des‧i‧guals',
  'des‧i‧gual‧tat', 'cel‧o‧bert', 'cel‧o‧berts', 'bes‧a‧vi', 'bes‧a‧via', 'bes‧a‧vis', 'bes‧a‧vies',
  'trans‧at‧làn‧tic', 'trans‧at‧làn‧ti‧ca', 'trans‧at‧làn‧tics', 'trans‧at‧làn‧ti‧ques', 'sub‧rat‧llar',
  'sub‧rat‧lla‧da', 'sub‧rat‧llat',
].join(', ');

/** The patterns by dictionary. */
export const PATTERNS: Record<HyphenationLocale, HyphenationLanguage> = {
  'en-us': enUs,
  'es': es,
  'fr': fr,
  'de': de,
  'it': it,
  'pt': pt,
  // The IEC leaves at least two letters on either side of the break (VI
  // § 1.6), as TeX does with these same patterns: `ter-ra`, `cai-xa`. The
  // package ships three.
  'ca': { ...ca, leftmin: 2, rightmin: 2, exceptions: CATALAN_EXCEPTIONS },
  'nl': nl,
  // Monotonic and polytonic Greek, the TeX patterns of Dimitrios Filippou:
  // diphthongs kept whole (`ευ-χα-ρι-στώ`), word-initial clusters carried
  // over (`πε-τρέ-λαιο`), two letters at least on either side.
  'el': el,
  'grc': grc,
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
