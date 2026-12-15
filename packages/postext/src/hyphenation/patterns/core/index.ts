// The ten core hyphenation dictionaries (#2190), vendored directly from
// hyph-utf8 / hyphenation.* with deflate compression so the engine has zero
// runtime dependency on `hypher` or external `hyphenation.*` packages.
import type { HyphenationLanguage } from '../../liang.js';
import ca from './ca.js';
import de from './de.js';
import el from './elMonoton.js';
import grc from './elPolyton.js';
import enUs from './enUs.js';
import es from './es.js';
import fr from './fr.js';
import it from './it.js';
import nl from './nl.js';
import pt from './pt.js';
import type { HyphenationLocale } from '../../../types.js';

type CoreLocale = Extract<HyphenationLocale, 'en-us' | 'es' | 'fr' | 'de' | 'it' | 'pt' | 'ca' | 'nl' | 'el' | 'grc'>;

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

/** The ten core dictionaries by locale. */
export const CORE_PATTERNS: Record<CoreLocale, HyphenationLanguage> = {
  'en-us': enUs,
  'es': es,
  'fr': fr,
  'de': de,
  'it': it,
  'pt': pt,
  // The IEC leaves at least two letters on either side of the break (VI
  // § 1.6), as TeX does with these same patterns: `ter-ra`, `cai-xa`. The
  // upstream package ships three.
  'ca': { ...ca, leftmin: 2, rightmin: 2, exceptions: CATALAN_EXCEPTIONS },
  'nl': nl,
  // Monotonic and polytonic Greek, the TeX patterns of Dimitrios Filippou:
  // diphthongs kept whole (`ευ-χα-ρι-στώ`), word-initial clusters carried
  // over (`πε-τρέ-λαιο`), two letters at least on either side.
  'el': el,
  'grc': grc,
};
