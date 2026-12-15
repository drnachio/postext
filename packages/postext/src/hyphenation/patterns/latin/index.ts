// The Latin-script languages whose TeX patterns (hyph-utf8) ship under a
// permissive licence (#1965). Each module keeps its file's notice and the
// least letters TeX leaves before and after a break in that language
// (`hyphenmins: typesetting`). Czech (GPL), Hungarian (MPL/GPL/LGPL),
// Latvian (LGPL/GPL) and Romanian (no licence) are not among them: see
// scripts/hyphenation-patterns.mjs.
import type { HyphenationLanguage } from '../../liang.js';
import af from './af.js';
import cy from './cy.js';
import da from './da.js';
import enGb from './enGb.js';
import et from './et.js';
import eu from './eu.js';
import fi from './fi.js';
import ga from './ga.js';
import gl from './gl.js';
import hr from './hr.js';
import is from './is.js';
import la from './la.js';
import lt from './lt.js';
import nb from './nb.js';
import nn from './nn.js';
import pl from './pl.js';
import sk from './sk.js';
import sl from './sl.js';
import srLatn from './srLatn.js';
import sv from './sv.js';
import tr from './tr.js';
import type { HyphenationLocale } from '../../../types.js';

type LatinLocale = Extract<HyphenationLocale, 'en-gb' | 'pl' | 'sk' | 'sv' | 'da' | 'nb' | 'nn' | 'fi' | 'is' | 'et' | 'lt' | 'hr' | 'sl' | 'sr-latn' | 'tr' | 'cy' | 'ga' | 'eu' | 'gl' | 'af' | 'la'>;

/** The patterns by dictionary. */
export const LATIN_PATTERNS: Record<LatinLocale, HyphenationLanguage> = {
  'en-gb': enGb,
  'pl': pl,
  'sk': sk,
  'sv': sv,
  'da': da,
  'nb': nb,
  'nn': nn,
  'fi': fi,
  'is': is,
  'et': et,
  'lt': lt,
  'hr': hr,
  'sl': sl,
  'sr-latn': srLatn,
  'tr': tr,
  'cy': cy,
  'ga': ga,
  'eu': eu,
  'gl': gl,
  'af': af,
  'la': la,
};
