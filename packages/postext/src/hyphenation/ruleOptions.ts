import { normalizeHyphenationExceptions, normalizeExceptionsByLanguage } from './hyphenationExceptions.js';

/** What a document asks of its dictionary beyond the patterns
 *  (`bodyText.hyphenation.exceptions` and `capitalized`,
 *  `citations.hyphenateNames`). */
export interface HyphenationRules {
  /** Words the dictionary never divides (`'Alice'`) or divides only at the
   *  hyphens of the entry (`'You-Tube'`), as resolved
   *  (`normalizeHyphenationExceptions`). An entry in lower case matches the
   *  word in any case; one with an initial capital matches the occurrences
   *  that start with a capital. */
  exceptions?: readonly string[];
  /** Lists of one language each, keyed by its tag or its dictionary
   *  (`HyphenationLocale`), read as `exceptions` and applied only when that
   *  dictionary divides; an entry wins over the same word in
   *  `exceptions`. */
  exceptionsByLanguage?: Readonly<Record<string, readonly string[]>>;
  /** `false`: no break inside a word that starts with a capital. */
  capitalized?: boolean;
  /** Names never divided where they start with a capital (the authors a
   *  document cites, `citations.hyphenateNames: false`). Each is read run
   *  of letters by run of letters. */
  names?: readonly string[];
}

export function normalizedRules(rules?: HyphenationRules): HyphenationRules | undefined {
  const exceptions = normalizeHyphenationExceptions(rules?.exceptions);
  // Keyed by dictionary, as the build passes them; a host may pass tags.
  const byLanguage = normalizeExceptionsByLanguage(rules?.exceptionsByLanguage);
  const names = rules?.names && rules.names.length > 0 ? [...new Set(rules.names)].sort() : undefined;
  const keepCapitalised = rules?.capitalized === false;
  return exceptions || byLanguage || names || keepCapitalised
    ? { ...(exceptions ? { exceptions } : {}), ...(byLanguage ? { exceptionsByLanguage: byLanguage } : {}), ...(names ? { names } : {}), ...(keepCapitalised ? { capitalized: false } : {}) }
    : undefined;
}
