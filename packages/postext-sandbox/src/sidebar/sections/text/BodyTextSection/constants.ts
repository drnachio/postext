import { cjkRegionOf, DOCUMENT_LANGUAGES, matchHyphenationLocale, sameContentLocale } from 'postext';
import type { DimensionUnit } from 'postext';

export const TEXT_SIZE_UNITS: DimensionUnit[] = ['pt', 'px', 'em', 'rem'];
export const LINE_HEIGHT_UNITS: DimensionUnit[] = ['em', 'pt', 'px'];
export const INDENT_UNITS: DimensionUnit[] = ['em', 'pt', 'px'];
export const HYPHENATION_ZONE_UNITS: DimensionUnit[] = ['em', 'pt', 'mm'];

export const LOCALE_OPTIONS = [
  { value: 'en-us', label: 'English' },
  { value: 'es', label: 'Español' },
  { value: 'fr', label: 'Français' },
  { value: 'de', label: 'Deutsch' },
  { value: 'it', label: 'Italiano' },
  { value: 'pt', label: 'Português' },
  { value: 'ca', label: 'Català' },
  { value: 'nl', label: 'Nederlands' },
  { value: 'en-gb', label: 'English (UK)' },
  { value: 'pl', label: 'Polski' },
  { value: 'sk', label: 'Slovenčina' },
  { value: 'sv', label: 'Svenska' },
  { value: 'da', label: 'Dansk' },
  { value: 'nb', label: 'Norsk bokmål' },
  { value: 'nn', label: 'Norsk nynorsk' },
  { value: 'fi', label: 'Suomi' },
  { value: 'is', label: 'Íslenska' },
  { value: 'et', label: 'Eesti' },
  { value: 'lt', label: 'Lietuvių' },
  { value: 'hr', label: 'Hrvatski' },
  { value: 'sl', label: 'Slovenščina' },
  { value: 'sr-latn', label: 'Srpski (latinica)' },
  { value: 'tr', label: 'Türkçe' },
  { value: 'cy', label: 'Cymraeg' },
  { value: 'ga', label: 'Gaeilge' },
  { value: 'eu', label: 'Euskara' },
  { value: 'gl', label: 'Galego' },
  { value: 'af', label: 'Afrikaans' },
  { value: 'la', label: 'Latina' },
  { value: 'el', label: 'Ελληνικά' },
  { value: 'grc', label: 'Ἀρχαία ἑλληνικά' },
  { value: 'ru', label: 'Русский' },
  { value: 'uk', label: 'Українська' },
  { value: 'be', label: 'Беларуская' },
  { value: 'bg', label: 'Български' },
  { value: 'sr', label: 'Српски' },
  { value: 'mk', label: 'Македонски' },
  { value: 'kk', label: 'Қазақша' },
  { value: 'ky', label: 'Кыргызча' },
  { value: 'tt', label: 'Татарча' },
  { value: 'ba', label: 'Башҡортса' },
  { value: 'tg', label: 'Тоҷикӣ' },
  { value: 'mn', label: 'Монгол' },
  { value: 'hi', label: 'हिन्दी' },
  { value: 'mr', label: 'मराठी' },
  { value: 'bn', label: 'বাংলা' },
  { value: 'as', label: 'অসমীয়া' },
  { value: 'pa', label: 'ਪੰਜਾਬੀ' },
  { value: 'gu', label: 'ગુજરાતી' },
  { value: 'or', label: 'ଓଡ଼ିଆ' },
  { value: 'ta', label: 'தமிழ்' },
  { value: 'te', label: 'తెలుగు' },
  { value: 'kn', label: 'ಕನ್ನಡ' },
  { value: 'ml', label: 'മലയാളം' },
];

/** The options of a language select whose value is `value`: the bundled
 *  languages, plus the stored tag itself when it is not one of them — a
 *  region tag such as `es-ES`, or a language without hyphenation patterns —
 *  so the select shows what the document says. The extra option is named
 *  after the bundled language the tag maps to, else shown as written. */
export function localeOptionsFor(value: string | undefined): { value: string; label: string }[] {
  if (!value || LOCALE_OPTIONS.some((o) => o.value === value)) return LOCALE_OPTIONS;
  const match = matchHyphenationLocale(value);
  const base = match ? LOCALE_OPTIONS.find((o) => o.value === match)?.label : undefined;
  return [...LOCALE_OPTIONS, { value, label: base ? `${base} (${value})` : value }];
}

/** The Document language options: every language with built-in strings
 *  (the engine's `DOCUMENT_LANGUAGES`: the hyphenation languages, the Latin
 *  ones without patterns (Czech, Hungarian, Latvian, Romanian, #1965), and
 *  Chinese in Simplified and Traditional characters, Japanese, Korean, the
 *  Indic languages of #2014, Thai, Lao, Khmer and Myanmar (#2015) and
 *  Arabic), each named
 *  in its own language. Written out, not mapped, so the settings search
 *  indexes the names (a test keeps the list equal to the engine's). */
export const DOCUMENT_LOCALE_OPTIONS: { value: string; label: string }[] = [
  { value: 'en-us', label: 'English' },
  { value: 'es', label: 'Español' },
  { value: 'fr', label: 'Français' },
  { value: 'de', label: 'Deutsch' },
  { value: 'it', label: 'Italiano' },
  { value: 'pt', label: 'Português' },
  { value: 'ca', label: 'Català' },
  { value: 'nl', label: 'Nederlands' },
  { value: 'en-GB', label: 'English (UK)' },
  { value: 'pl', label: 'Polski' },
  { value: 'cs', label: 'Čeština' },
  { value: 'sk', label: 'Slovenčina' },
  { value: 'hu', label: 'Magyar' },
  { value: 'sv', label: 'Svenska' },
  { value: 'da', label: 'Dansk' },
  { value: 'nb', label: 'Norsk bokmål' },
  { value: 'nn', label: 'Norsk nynorsk' },
  { value: 'fi', label: 'Suomi' },
  { value: 'is', label: 'Íslenska' },
  { value: 'et', label: 'Eesti' },
  { value: 'lt', label: 'Lietuvių' },
  { value: 'lv', label: 'Latviešu' },
  { value: 'hr', label: 'Hrvatski' },
  { value: 'sl', label: 'Slovenščina' },
  { value: 'sr-Latn', label: 'Srpski (latinica)' },
  { value: 'ro', label: 'Română' },
  { value: 'tr', label: 'Türkçe' },
  { value: 'cy', label: 'Cymraeg' },
  { value: 'ga', label: 'Gaeilge' },
  { value: 'eu', label: 'Euskara' },
  { value: 'gl', label: 'Galego' },
  { value: 'af', label: 'Afrikaans' },
  { value: 'la', label: 'Latina' },
  { value: 'el', label: 'Ελληνικά' },
  { value: 'grc', label: 'Ἀρχαία ἑλληνικά' },
  { value: 'ru', label: 'Русский' },
  { value: 'uk', label: 'Українська' },
  { value: 'be', label: 'Беларуская' },
  { value: 'bg', label: 'Български' },
  { value: 'sr', label: 'Српски' },
  { value: 'mk', label: 'Македонски' },
  { value: 'kk', label: 'Қазақша' },
  { value: 'ky', label: 'Кыргызча' },
  { value: 'tt', label: 'Татарча' },
  { value: 'ba', label: 'Башҡортса' },
  { value: 'tg', label: 'Тоҷикӣ' },
  { value: 'mn', label: 'Монгол' },
  { value: 'zh-Hans', label: '中文（简体）' },
  { value: 'zh-Hant', label: '中文（繁體）' },
  { value: 'zh-Hant-HK', label: '中文（香港）' },
  { value: 'ja', label: '日本語' },
  { value: 'ko', label: '한국어' },
  { value: 'hi', label: 'हिन्दी' },
  { value: 'bn', label: 'বাংলা' },
  { value: 'pa', label: 'ਪੰਜਾਬੀ' },
  { value: 'gu', label: 'ગુજરાતી' },
  { value: 'ta', label: 'தமிழ்' },
  { value: 'te', label: 'తెలుగు' },
  { value: 'kn', label: 'ಕನ್ನಡ' },
  { value: 'ml', label: 'മലയാളം' },
  { value: 'th', label: 'ไทย' },
  { value: 'lo', label: 'ລາວ' },
  { value: 'km', label: 'ខ្មែរ' },
  { value: 'my', label: 'မြန်မာ' },
  { value: 'ar', label: 'العربية' },
  { value: 'ar-EG', label: 'العربية (مصر)' },
  { value: 'ar-MA', label: 'العربية (المغرب)' },
];

/** The document language a tag that is not one of the options reads as:
 *  for Chinese, the option of the same script, and of the same region when
 *  one is (Hong Kong), else the region's script option; for Japanese
 *  (`ja-JP`), 日本語; for a hyphenation
 *  language, its patterns' option (`es-ES` → Español); else the option that
 *  is the bare language (`ar-SA` → العربية). */
function documentLanguageOf(tag: string): { tag: string; name: string } | undefined {
  const region = cjkRegionOf(tag);
  if (region !== undefined) {
    return DOCUMENT_LANGUAGES.find((l) => sameContentLocale(l.tag, tag) && cjkRegionOf(l.tag) === region)
      ?? DOCUMENT_LANGUAGES.find((l) => sameContentLocale(l.tag, tag));
  }
  const patterns = matchHyphenationLocale(tag);
  if (patterns) return DOCUMENT_LANGUAGES.find((l) => l.tag.toLowerCase() === patterns);
  return DOCUMENT_LANGUAGES.find((l) => !l.tag.includes('-') && sameContentLocale(l.tag, tag));
}

/** The options of the Document language select whose value is `value`: the
 *  document languages, plus the stored tag itself when it is not one of them
 *  (`zh-TW`, `es-ES`, `ar-SA`, `sv`), named after the language it reads as
 *  (`中文（繁體） (zh-TW)`, `العربية (ar-SA)`), else shown as written. */
export function documentLocaleOptionsFor(value: string | undefined): { value: string; label: string }[] {
  if (!value || DOCUMENT_LOCALE_OPTIONS.some((o) => o.value === value)) return DOCUMENT_LOCALE_OPTIONS;
  const same = documentLanguageOf(value);
  return [...DOCUMENT_LOCALE_OPTIONS, { value, label: same ? `${same.name} (${value})` : value }];
}

/** The name of a document language, in its own language, as the Document
 *  language select shows it: `中文（繁體）` for `zh-Hant` and `zh-TW`,
 *  `English` for `en` and `en-us`, the tag itself when nothing matches. */
export function documentLocaleLabel(tag: string): string {
  const exact = DOCUMENT_LOCALE_OPTIONS.find((o) => o.value === tag);
  if (exact) return exact.label;
  return documentLanguageOf(tag)?.name ?? tag;
}

/** The writing system a language option is listed under. */
export type LocaleScript = 'latin' | 'greek' | 'cyrillic' | 'cjk' | 'indic' | 'sea' | 'arabic';

/** The writing system of an option's tag (#1965): the picker groups the
 *  languages by it. */
export function localeScriptOf(tag: string): LocaleScript {
  const t = tag.toLowerCase();
  if (/^(el|grc)(-|$)/.test(t)) return 'greek';
  if (/^(zh|ja|ko)(-|$)/.test(t)) return 'cjk';
  if (/^(hi|mr|bn|as|pa|gu|or|ta|te|kn|ml)(-|$)/.test(t) && !/-(arab|latn)(-|$)/.test(t)) return 'indic';
  if (/^(th|lo|km|my)(-|$)/.test(t)) return 'sea';
  if (/^ar(-|$)/.test(t)) return 'arabic';
  if (/^(ru|uk|be|bg|mk|kk|ky|tt|ba|tg|mn)(-|$)/.test(t) || t === 'sr' || t.startsWith('sr-cyrl')) return 'cyrillic';
  return 'latin';
}

/** Whether text in `tag` is hyphenated with patterns of its own: a Latin,
 *  Greek or Cyrillic language without them (Czech, Hungarian, Latvian,
 *  Romanian) takes the English ones; Chinese, Japanese, Korean, Thai, Lao,
 *  Khmer, Myanmar and Arabic are not hyphenated at all. */
export function hasOwnPatterns(tag: string): boolean {
  const script = localeScriptOf(tag);
  // Thai, Lao, Khmer and Myanmar divide no word (#2015): nothing falls back.
  return script === 'cjk' || script === 'arabic' || script === 'sea' || matchHyphenationLocale(tag) !== undefined;
}

/** `options` with the heading of their writing system, and a note on a
 *  language whose text takes the English patterns: what the language
 *  pickers list. */
export function groupedLocaleOptions(
  options: readonly { value: string; label: string }[],
  groups: Readonly<Record<LocaleScript, string>>,
  noPatterns?: string,
): { value: string; label: string; group: string; description?: string }[] {
  const order: LocaleScript[] = ['latin', 'greek', 'cyrillic', 'cjk', 'indic', 'sea', 'arabic'];
  return [...options]
    .map((o, i) => ({ o, i, script: localeScriptOf(o.value) }))
    .sort((a, b) => order.indexOf(a.script) - order.indexOf(b.script) || a.i - b.i)
    .map(({ o, script }) => ({ ...o, group: groups[script], ...(noPatterns && !hasOwnPatterns(o.value) ? { description: noPatterns } : {}) }));
}

/** The headings of the writing systems, from the interface's words. */
export function localeGroupLabels(labels: { localeGroupLatin: string; localeGroupGreek: string; localeGroupCyrillic: string; localeGroupCjk: string; localeGroupIndic: string; localeGroupSoutheastAsian: string; localeGroupArabic: string }): Record<LocaleScript, string> {
  return { latin: labels.localeGroupLatin, greek: labels.localeGroupGreek, cyrillic: labels.localeGroupCyrillic, cjk: labels.localeGroupCjk, indic: labels.localeGroupIndic, sea: labels.localeGroupSoutheastAsian, arabic: labels.localeGroupArabic };
}
