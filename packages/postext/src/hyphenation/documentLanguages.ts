// The document languages with built-in strings (#1965: split out of
// locale.ts).

/** A document language the engine has built-in strings for (figure and
 *  table names, continuation marks, index labels), with its name in the
 *  language itself. */
export interface DocumentLanguage {
  tag: string;
  name: string;
}

/** The document languages with built-in strings, in the order a language
 *  picker lists them: the languages written in Latin letters (those whose
 *  patterns ship first, then British English and the others of #1965:
 *  Czech, Hungarian, Latvian and Romanian have strings but no patterns,
 *  their files' licences keep them out), Greek, monotonic and polytonic,
 *  then the Cyrillic ones, then Chinese in
 *  Simplified characters, in Traditional characters (Taiwan) and in
 *  Traditional characters as set in Hong Kong, then Japanese, then Korean
 *  (#2013), then the Indic languages (#2014: Hindi, Bengali, Punjabi,
 *  Gujarati, Tamil, Telugu, Kannada, Malayalam), then Thai, Lao, Khmer and
 *  Myanmar (#2015), then Arabic
 *  — bare, as set in Egypt and as set in Morocco. The strings are the same
 *  in the three Arabic entries; the region decides what a regional default
 *  reads from the tag (digits: Arabic-Indic ٠–٩ in the Mashriq, European
 *  0–9 in the Maghreb; month names in dates). */
export const DOCUMENT_LANGUAGES: readonly DocumentLanguage[] = Object.freeze([
  { tag: 'en-us', name: 'English' },
  { tag: 'es', name: 'Español' },
  { tag: 'fr', name: 'Français' },
  { tag: 'de', name: 'Deutsch' },
  { tag: 'it', name: 'Italiano' },
  { tag: 'pt', name: 'Português' },
  { tag: 'ca', name: 'Català' },
  { tag: 'nl', name: 'Nederlands' },
  { tag: 'en-GB', name: 'English (UK)' },
  { tag: 'pl', name: 'Polski' },
  { tag: 'cs', name: 'Čeština' },
  { tag: 'sk', name: 'Slovenčina' },
  { tag: 'hu', name: 'Magyar' },
  { tag: 'sv', name: 'Svenska' },
  { tag: 'da', name: 'Dansk' },
  { tag: 'nb', name: 'Norsk bokmål' },
  { tag: 'nn', name: 'Norsk nynorsk' },
  { tag: 'fi', name: 'Suomi' },
  { tag: 'is', name: 'Íslenska' },
  { tag: 'et', name: 'Eesti' },
  { tag: 'lt', name: 'Lietuvių' },
  { tag: 'lv', name: 'Latviešu' },
  { tag: 'hr', name: 'Hrvatski' },
  { tag: 'sl', name: 'Slovenščina' },
  { tag: 'sr-Latn', name: 'Srpski (latinica)' },
  { tag: 'ro', name: 'Română' },
  { tag: 'tr', name: 'Türkçe' },
  { tag: 'cy', name: 'Cymraeg' },
  { tag: 'ga', name: 'Gaeilge' },
  { tag: 'eu', name: 'Euskara' },
  { tag: 'gl', name: 'Galego' },
  { tag: 'af', name: 'Afrikaans' },
  { tag: 'la', name: 'Latina' },
  { tag: 'el', name: 'Ελληνικά' },
  { tag: 'grc', name: 'Ἀρχαία ἑλληνικά' },
  { tag: 'ru', name: 'Русский' },
  { tag: 'uk', name: 'Українська' },
  { tag: 'be', name: 'Беларуская' },
  { tag: 'bg', name: 'Български' },
  { tag: 'sr', name: 'Српски' },
  { tag: 'mk', name: 'Македонски' },
  { tag: 'kk', name: 'Қазақша' },
  { tag: 'ky', name: 'Кыргызча' },
  { tag: 'tt', name: 'Татарча' },
  { tag: 'ba', name: 'Башҡортса' },
  { tag: 'tg', name: 'Тоҷикӣ' },
  { tag: 'mn', name: 'Монгол' },
  { tag: 'zh-Hans', name: '中文（简体）' },
  { tag: 'zh-Hant', name: '中文（繁體）' },
  { tag: 'zh-Hant-HK', name: '中文（香港）' },
  { tag: 'ja', name: '日本語' },
  { tag: 'ko', name: '한국어' },
  { tag: 'hi', name: 'हिन्दी' },
  { tag: 'bn', name: 'বাংলা' },
  { tag: 'pa', name: 'ਪੰਜਾਬੀ' },
  { tag: 'gu', name: 'ગુજરાતી' },
  { tag: 'ta', name: 'தமிழ்' },
  { tag: 'te', name: 'తెలుగు' },
  { tag: 'kn', name: 'ಕನ್ನಡ' },
  { tag: 'ml', name: 'മലയാളം' },
  { tag: 'th', name: 'ไทย' },
  { tag: 'lo', name: 'ລາວ' },
  { tag: 'km', name: 'ខ្មែរ' },
  { tag: 'my', name: 'မြန်မာ' },
  { tag: 'ar', name: 'العربية' },
  { tag: 'ar-EG', name: 'العربية (مصر)' },
  { tag: 'ar-MA', name: 'العربية (المغرب)' },
].map((l) => Object.freeze(l)));
