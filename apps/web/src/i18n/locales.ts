/** Per-locale facts every surface agrees on: the switcher's names, the
 *  BCP 47 tag pages declare, their writing direction, Open Graph's locale
 *  and the edition the sandbox's guide opens in. Route segments stay the
 *  short codes. */
export const LOCALE_INFO = {
  en: { name: "English", code: "EN", htmlLang: "en", dir: "ltr", ogLocale: "en_US" },
  es: { name: "Español", code: "ES", htmlLang: "es", dir: "ltr", ogLocale: "es_ES" },
  ca: { name: "Català", code: "CA", htmlLang: "ca", dir: "ltr", ogLocale: "ca_ES" },
  de: { name: "Deutsch", code: "DE", htmlLang: "de", dir: "ltr", ogLocale: "de_DE" },
  el: { name: "Ελληνικά", code: "EL", htmlLang: "el", dir: "ltr", ogLocale: "el_GR" },
  fr: { name: "Français", code: "FR", htmlLang: "fr", dir: "ltr", ogLocale: "fr_FR" },
  it: { name: "Italiano", code: "IT", htmlLang: "it", dir: "ltr", ogLocale: "it_IT" },
  pt: { name: "Português", code: "PT", htmlLang: "pt-BR", dir: "ltr", ogLocale: "pt_BR" },
  ru: { name: "Русский", code: "RU", htmlLang: "ru", dir: "ltr", ogLocale: "ru_RU" },
  zh: { name: "简体中文", code: "中", htmlLang: "zh-Hans", dir: "ltr", ogLocale: "zh_CN" },
  ja: { name: "日本語", code: "日", htmlLang: "ja", dir: "ltr", ogLocale: "ja_JP" },
  ar: { name: "العربية", code: "ع", htmlLang: "ar", dir: "rtl", ogLocale: "ar_AR" },
} as const;

export type SiteLocale = keyof typeof LOCALE_INFO;

/** Each locale's YouTube playlist, opened on the showreel
 *  so the rest of the list plays on in the same language. Ids come from the
 *  motion-graphics repo's `youtube/playlist-<locale>.json`. */
const YOUTUBE_PLAYLIST: Record<MediaLang, { video: string; list: string }> = {
  en: { video: "pTVl1TWvu-A", list: "PLXV_YSL9ROv0" },
  es: { video: "6uGoSgHsWzY", list: "PLakt0_XbZZ2c" },
  ca: { video: "s18kxneB05w", list: "PLbA04WsEy-wQ" },
  de: { video: "TF6eQ6SKgsY", list: "PLD4KpakehYQc" },
  el: { video: "4CXUikv9e7M", list: "PLLUaXOZ8BnHM" },
  fr: { video: "cEvTAYDjj-0", list: "PLcACcHL3NtPw" },
  it: { video: "NeWt96_fK4A", list: "PLDohi5agrPmY" },
  pt: { video: "MqlJ4SIP5Cg", list: "PLLpm6RSmJDLM" },
  zh: { video: "TZ6YM0t8QYw", list: "PLIfpGQLFoR8k" },
  ja: { video: "yl-Um6VMDYo", list: "PLMVee1AjFr18" },
  ar: { video: "TVRA-M8dhRE", list: "PLft7wmxPkdGo" },
  ru: { video: "Zm9NKpife4M", list: "PLQdJBCHVpRP8" },
};

/** The cuts of the narrated videos: one per site locale (#510; Brazilian
 *  Portuguese since #611; French, German and Italian since #843; Greek since
 *  #1737; Russian since #1754). */
export type MediaLang = SiteLocale;

/** The cut a route locale plays: its own, English for an unknown locale. */
export function mediaLang(locale: string): MediaLang {
  return siteLocale(locale);
}

/** The videos on the media CDN, each under `<video>/<version>/<lang>/`. */
export type MediaVideo = "showreel" | "tutorial";

/** The cuts not on the media CDN yet: those locales play the English one
 *  (the Russian tutorial, #1754). */
const CDN_PENDING: Record<MediaVideo, readonly MediaLang[]> = {
  showreel: [],
  tutorial: ["ru"],
};

/** The CDN cut of a video a route locale plays: its own, or the English one
 *  while its own is not up. */
export function mediaCut(video: MediaVideo, locale: string): MediaLang {
  const lang = mediaLang(locale);
  return CDN_PENDING[video].includes(lang) ? "en" : lang;
}

// Switch a language only after its dedicated channel has been verified.
const YOUTUBE_CHANNELS: Partial<Record<MediaLang, string>> = {
  en: "UCcHi3aoyQODhHdueLJv9G5Q",
  es: "UCKtO18oHxP2LH498S6TNFgA",
  pt: "UCxobZkX6eZTSW527iKiHijA",
  fr: "UCpKsHnnCtySERreV_sTsp6w",
  de: "UCcZUrZlc3-G1WIRYG5RgOog",
};

export function youtubeChannelUrl(locale: string): string {
  const id = YOUTUBE_CHANNELS[mediaLang(locale)];
  return id ? `https://www.youtube.com/channel/${id}` : youtubeUrl(locale);
}

/** Keep the localized playlist available throughout a channel migration. */
export function youtubeUrl(locale: string): string {
  const { video, list } = YOUTUBE_PLAYLIST[mediaLang(locale)];
  return `https://www.youtube.com/watch?v=${video}&list=${list}`;
}

export function isSiteLocale(value: string): value is SiteLocale {
  return Object.prototype.hasOwnProperty.call(LOCALE_INFO, value);
}

/** The site locale a route segment or a BCP 47 tag names, English otherwise. */
export function siteLocale(value: string | null | undefined): SiteLocale {
  const base = (value ?? "").toLowerCase().split(/[-_]/)[0];
  return isSiteLocale(base) ? base : "en";
}

/** The `lang` attribute for a route locale ("zh" → "zh-Hans"). */
export function htmlLang(locale: string): string {
  return isSiteLocale(locale) ? LOCALE_INFO[locale].htmlLang : locale;
}

/** The `dir` attribute for a route locale: "rtl" for Arabic, "ltr" otherwise. */
export function htmlDir(locale: string): "ltr" | "rtl" {
  return isSiteLocale(locale) ? LOCALE_INFO[locale].dir : "ltr";
}
