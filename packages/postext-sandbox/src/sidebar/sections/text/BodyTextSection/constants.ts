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
 *  (the engine's `DOCUMENT_LANGUAGES`: the hyphenation languages plus
 *  Chinese in Simplified and Traditional characters, Japanese and Arabic), each named
 *  in its own language. Written out, not mapped, so the settings search
 *  indexes the names (a test keeps the list equal to the engine's). */
export const DOCUMENT_LOCALE_OPTIONS: { value: string; label: string }[] = [
  ...LOCALE_OPTIONS,
  { value: 'zh-Hans', label: '中文（简体）' },
  { value: 'zh-Hant', label: '中文（繁體）' },
  { value: 'zh-Hant-HK', label: '中文（香港）' },
  { value: 'ja', label: '日本語' },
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
  if (patterns) return DOCUMENT_LANGUAGES.find((l) => l.tag === patterns);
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
