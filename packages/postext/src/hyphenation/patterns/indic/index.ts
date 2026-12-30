// The Indic languages whose TeX patterns (hyph-utf8, Santhosh Thottingal's,
// under the MIT licence) ship with the engine (#2014). The patterns break
// between syllables, never next to a virama or a zero-width joiner, never
// before a vowel sign, an anusvara or a visarga; two characters at least
// stay on either side (the files name no typesetting limits).
import type { HyphenationLanguage } from '../../liang.js';
import as from './as.js';
import bn from './bn.js';
import gu from './gu.js';
import hi from './hi.js';
import kn from './kn.js';
import ml from './ml.js';
import mr from './mr.js';
import or from './or.js';
import pa from './pa.js';
import ta from './ta.js';
import te from './te.js';
import type { IndicLocale } from '../../indic.js';

/** The patterns by dictionary. */
export const INDIC_PATTERNS: Record<IndicLocale, HyphenationLanguage> = { hi, mr, bn, as, pa, gu, or, ta, te, kn, ml };
