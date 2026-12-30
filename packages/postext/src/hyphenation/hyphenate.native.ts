// The public language API uses the same dictionary and document rules
// as the Rust paragraph composer, without a second set of pattern files.
import type { HyphenationLimits, HyphenationLocale, LocaleTag } from '../types.js';
import { readyLanguageSession } from '../session/language.js';
import type { NativeSession } from '../session/index.js';
import { dictionaryInForce } from './dictionary.js';
import { activeLimits } from './limits.js';
import { hyphenationLocaleFor } from './locale.js';
import { lengths } from './lengths.generated.js';
import { keepingCompounds } from './boundaries.js';
import { normalizedRules, type HyphenationRules } from './ruleOptions.js';

export type { HyphenationRules } from './ruleOptions.js';
export { HYPHENATION_LOCALES, matchHyphenationLocale, hyphenationLocaleFor } from './locale.js';
export { normalizeHyphenationExceptions, normalizeExceptionsByLanguage } from './hyphenationExceptions.js';
export { ALL_LANGUAGES_KEY, parseHyphenationExceptionsFile, formatHyphenationExceptionsFile, mergeHyphenationExceptions, mergeHyphenationExceptionsFile, hyphenationExceptionsFor, withHyphenationExceptions } from './exceptionsFile.js';
export type { HyphenationExceptionsFile, HyphenationExceptionsMerge, HyphenationExceptionsFileMerge } from './exceptionsFile.js';
export { setHyphenationLimits, hyphenationLimitsId } from './limits.js';
export { setHyphenationLocale, getHyphenationLocale, dictionaryInForce, hyphenationDictionaryKey, withHyphenationLanguage, enterHyphenationLanguage } from './dictionary.js';

/** A Greek Extended letter (U+1F00–U+1FFF): a word with one is polytonic,
 *  which the monotonic patterns do not read. */
export { softHyphenBreaks, withoutEdgeSoftHyphens, withoutSlashJoints } from './boundaries.js';

export function hyphenateTextKeepingCompounds(text: string): string {
  return keepingCompounds(text, hyphenateText);
}

/** The settings panel reads these even while the module is starting. */
export function hyphenationLanguageLimits(locale: HyphenationLocale): Required<HyphenationLimits> {
  const [leftMin, rightMin] = lengths[locale] ?? [2, 2];
  return { leftMin, rightMin, minWordLength: locale === 'ca' ? 4 : 5 };
}

type Rules = { key: string; settings: HyphenationRules };
const interned = new Map<string, Rules>();
let serial = 0;
let active: Rules | undefined;

export function setHyphenationRules(rules?: HyphenationRules): void {
  const settings = normalizedRules(rules);
  if (!settings) {
    active = undefined;
    return;
  }
  const key = JSON.stringify(settings);
  active = interned.get(key);
  if (!active) {
    if (interned.size >= 256) interned.clear();
    active = { key: `r${++serial}`, settings };
    interned.set(key, active);
  }
}

export function getHyphenationRulesKey(): string {
  return active?.key ?? '';
}

const sent = new WeakMap<NativeSession, { rules: Rules | undefined; limits: number }>();

// Keep a reader while its limits are in use. The session itself can be
// replaced after a worker restarts, so only retain strings in this cache.
function reader(tag: HyphenationLocale, current: ReturnType<typeof activeLimits>) {
  const words = new Map<string, string>();
  return (text: string, dictionaryOnly: boolean): string => {
    const cache = text.length <= 128 && (!active || dictionaryOnly);
    if (cache) {
      const known = words.get(text);
      if (known !== undefined) return known;
    }
    const session = readyLanguageSession();
    const held = sent.get(session);
    if (!held || held.rules !== active || held.limits !== current.id) {
      session.setHyphenationRules({ ...active?.settings, limits: current.limits });
      sent.set(session, { rules: active, limits: current.id });
    }
    const value = session.hyphenate(text, tag, dictionaryOnly);
    if (cache) {
      if (words.size >= 4096) words.clear();
      words.set(text, value);
    }
    return value;
  };
}

function divide(text: string, locale: LocaleTag | undefined, dictionaryOnly: boolean): string {
  if (!text) return text;
  const tag = typeof locale === 'string' && locale.trim() !== '' ? hyphenationLocaleFor(locale) : dictionaryInForce();
  if (tag === null) return text;
  const current = activeLimits();
  let query = current.hyphenators.get(tag);
  if (typeof query !== 'function') {
    query = reader(tag, current);
    current.hyphenators.set(tag, query);
  }
  return query(text, dictionaryOnly);
}

/** Add discretionary breaks according to the active limits and exceptions. */
export function hyphenateText(text: string, locale?: LocaleTag): string {
  return divide(text, locale, false);
}

/** Apply the dictionary and limits without language or document overrides. */
export function hyphenateByDictionary(text: string, locale?: LocaleTag): string {
  return divide(text, locale, true);
}

// Session dictionaries are owned by Rust. The older rich measurement
// adapter cannot borrow a raw dictionary handle from a session.
export function activeWasmHyphenDict(): null | undefined {
  return dictionaryInForce() === null ? null : undefined;
}
