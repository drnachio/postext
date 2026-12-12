// `typography.quotes` (#1965): the quotation marks of each language, and the
// pairs a document's straight quotes become.
import type { LocaleTag, TypographyConfig, ResolvedTypographyConfig, ResolvedQuotePairs, QuotePairsConfig, QuoteSpacing } from '../../types.js';
import { chineseScriptOf, languageOf, localeScript, presentTag } from '../../hyphenation/locale.js';

type Pairs = readonly [open: string, close: string, secondOpen: string, secondClose: string, space?: QuoteSpacing];

/**
 * The primary and secondary quotation marks by language (and by region or
 * script where they differ: `en-gb`, `de-ch`, `pt-pt`, `zh-hant`,
 * `sr-latn`), as the language's style guides and CLDR give them. A
 * language missing here keeps its quotes as typed under `'auto'`.
 */
export const QUOTE_PAIRS: Readonly<Record<string, Pairs>> = {
  'en': ['“', '”', '‘', '’'],
  'en-gb': ['‘', '’', '“', '”'],
  'de': ['„', '“', '‚', '‘'],
  'de-ch': ['«', '»', '‹', '›'],
  'nl': ['“', '”', '‘', '’'],
  'af': ['“', '”', '‘', '’'],
  'fr': ['«', '»', '“', '”', 'thin'],
  'es': ['«', '»', '“', '”'],
  'ca': ['«', '»', '“', '”'],
  'gl': ['«', '»', '“', '”'],
  'eu': ['«', '»', '“', '”'],
  'it': ['«', '»', '“', '”'],
  'pt': ['“', '”', '‘', '’'],
  'pt-pt': ['«', '»', '“', '”'],
  'pl': ['„', '”', '«', '»'],
  'cs': ['„', '“', '‚', '‘'],
  'sk': ['„', '“', '‚', '‘'],
  'sl': ['„', '“', '‚', '‘'],
  'hr': ['„', '”', '‚', '’'],
  'sr-latn': ['„', '“', '‘', '’'],
  'hu': ['„', '”', '»', '«'],
  'ro': ['„', '”', '«', '»'],
  'sv': ['”', '”', '’', '’'],
  'fi': ['”', '”', '’', '’'],
  'da': ['»', '«', '›', '‹'],
  'nb': ['«', '»', '‘', '’'],
  'nn': ['«', '»', '‘', '’'],
  'is': ['„', '“', '‚', '‘'],
  'et': ['„', '“', '‚', '‘'],
  'lt': ['„', '“', '‚', '‘'],
  'tr': ['“', '”', '‘', '’'],
  'cy': ['‘', '’', '“', '”'],
  'ga': ['“', '”', '‘', '’'],
  'el': ['«', '»', '“', '”'],
  'ru': ['«', '»', '„', '“'],
  'uk': ['«', '»', '„', '“'],
  'be': ['«', '»', '„', '“'],
  'zh-hans': ['“', '”', '‘', '’'],
  'zh-hant': ['「', '」', '『', '』'],
  'ja': ['「', '」', '『', '』'],
  'ko': ['“', '”', '‘', '’'],
};

/** The key of {@link QUOTE_PAIRS} for a tag: the language with its region
 *  or script where those have pairs of their own. */
function pairsKeyOf(tag: string): string | undefined {
  const t = tag.trim().toLowerCase().replace(/_/g, '-');
  const language = languageOf(t);
  if (language === 'zh') return chineseScriptOf(tag) === 'Hant' ? 'zh-hant' : 'zh-hans';
  if (language === 'sr' || language === 'sh' || language === 'bs') return localeScript(tag) === 'Latn' ? 'sr-latn' : undefined;
  if (language === 'no') return 'nb';
  for (const regional of ['en-gb', 'de-ch', 'pt-pt']) {
    const [lang, region] = regional.split('-');
    if (language === lang && new RegExp(`(?:^|-)${region}(?:-|$)`).test(t.slice(language.length))) return regional;
  }
  return language;
}

/** The pairs of the language of `tag`, or `undefined` when it has none
 *  listed. */
export function quotePairsFor(tag: LocaleTag | undefined): ResolvedQuotePairs | undefined {
  if (typeof tag !== 'string' || tag.trim() === '') return undefined;
  const key = pairsKeyOf(tag);
  const pairs = key === undefined ? undefined : QUOTE_PAIRS[key];
  return pairs ? { primary: [pairs[0], pairs[1]], secondary: [pairs[2], pairs[3]], spaceInside: pairs[4] ?? 'none' } : undefined;
}

const isPair = (p: unknown): p is [string, string] => Array.isArray(p) && p.length === 2 && p.every((m) => typeof m === 'string' && m.length > 0);

/** A pairs object as a config writes it, or `undefined` when it is not
 *  one. */
function explicitPairs(q: QuotePairsConfig): ResolvedQuotePairs | undefined {
  if (!isPair(q.primary) || !isPair(q.secondary)) return undefined;
  const spaceInside = q.spaceInside === 'thin' || q.spaceInside === 'nbsp' ? q.spaceInside : 'none';
  return { primary: [q.primary[0], q.primary[1]], secondary: [q.secondary[0], q.secondary[1]], spaceInside };
}

/**
 * `typography` resolved for a text in `locale` (the document's, or the
 * language a chapter style hyphenates in): present only when its quotes
 * change (`quotes: 'auto'` in a language with pairs, or pairs of its own),
 * so a configuration that keeps them resolves (and hashes) as it did before
 * #1965. Under `'auto'` the pairs name their language, so a passage in
 * another takes its own (#2012).
 */
export function resolveTypographyConfig(typography: TypographyConfig | undefined, locale: LocaleTag | undefined): ResolvedTypographyConfig | undefined {
  const q = typography?.quotes;
  if (q === undefined || q === 'keep') return undefined;
  const auto = q === 'auto' ? quotePairsFor(locale) : undefined;
  const quotes = auto ? { ...auto, language: presentTag(locale)! } : typeof q === 'object' && q !== null ? explicitPairs(q) : undefined;
  return quotes ? { quotes } : undefined;
}

const passagePairs = new Map<string, ResolvedQuotePairs | null>();

/**
 * The pairs a passage in `lang` sets its quotes with (#2012): under
 * `'auto'` (`pairs.language` set), those of `lang`, or none (quotes kept as
 * typed) when it has none listed; `pairs` themselves for a passage that
 * names no language or the same pairs' language, and for pairs a book
 * names, which hold in every passage.
 */
export function quotePairsInPassage(pairs: ResolvedQuotePairs, lang: string | undefined): ResolvedQuotePairs | undefined {
  if (lang === undefined || pairs.language === undefined) return pairs;
  const key = pairsKeyOf(lang);
  if (key === undefined || key === pairsKeyOf(pairs.language)) return key === undefined ? undefined : pairs;
  let hit = passagePairs.get(key);
  if (hit === undefined) {
    const own = quotePairsFor(lang);
    hit = own ? { ...own, language: lang } : null;
    passagePairs.set(key, hit);
  }
  return hit ?? undefined;
}

/** `typography` without the fields that hold their default (`quotes:
 *  'keep'`); undefined when none is left. */
export function stripTypographyDefaults(typography: TypographyConfig | undefined): TypographyConfig | undefined {
  if (!typography || typography.quotes === undefined || typography.quotes === 'keep') return undefined;
  return { quotes: typography.quotes };
}
