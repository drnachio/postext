// The languages the built-in Postext guide is published in.

/** An edition of the built-in Postext guide. */
export type GuideLang = 'en' | 'es' | 'zh-Hans' | 'ca' | 'ar' | 'ja' | 'pt-BR' | 'fr' | 'de' | 'it' | 'el' | 'ru';

/** Every edition of the built-in guide. */
export const GUIDE_LANGS: readonly GuideLang[] = ['en', 'es', 'zh-Hans', 'ca', 'ar', 'ja', 'pt-BR', 'fr', 'de', 'it', 'el', 'ru'];

/** The edition of the guide for a locale tag: Spanish for any `es` tag,
 *  Catalan for any `ca` tag, Simplified Chinese for any Chinese tag,
 *  Arabic for any `ar` tag (Modern Standard Arabic), Japanese for any `ja`
 *  tag, Brazilian Portuguese for any `pt` tag, French for any `fr` tag,
 *  German for any `de` tag, Italian for any `it` tag, Greek for any `el`
 *  tag, Russian for any `ru` tag, and English for everything else. */
export function guideLang(locale: string): GuideLang {
  const tag = locale.toLowerCase().replace(/_/g, '-');
  if (tag.startsWith('es')) return 'es';
  if (tag === 'ca' || tag.startsWith('ca-')) return 'ca';
  if (tag === 'zh' || tag.startsWith('zh-')) return 'zh-Hans';
  if (tag === 'ar' || tag.startsWith('ar-')) return 'ar';
  if (tag === 'ja' || tag.startsWith('ja-')) return 'ja';
  if (tag === 'pt' || tag.startsWith('pt-')) return 'pt-BR';
  if (tag === 'fr' || tag.startsWith('fr-')) return 'fr';
  if (tag === 'de' || tag.startsWith('de-')) return 'de';
  if (tag === 'it' || tag.startsWith('it-')) return 'it';
  if (tag === 'el' || tag.startsWith('el-')) return 'el';
  if (tag === 'ru' || tag.startsWith('ru-')) return 'ru';
  return 'en';
}
