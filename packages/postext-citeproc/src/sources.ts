/** The XML of the styles and locales an engine can use. */
export interface CslSources {
  /** Style id → CSL XML. */
  styles: Readonly<Record<string, string>>;
  /** Locale (`en-US`, `zh-CN`…) → CSL locale XML. */
  locales: Readonly<Record<string, string>>;
}

/** The locale of `wanted` the sources hold: the tag itself, the first one
 *  of its language (`es` → `es-ES`, `zh-Hant` → `zh-TW`), else `en-US`. */
export function pickLocale(locales: Readonly<Record<string, string>>, wanted: string | undefined): string {
  const tag = (wanted ?? 'en-US').replace(/_/g, '-');
  if (Object.hasOwn(locales, tag)) return tag;
  const lower = tag.toLowerCase();
  if (lower.startsWith('zh')) return /hant|tw|hk|mo/.test(lower) ? 'zh-TW' : 'zh-CN';
  if (lower === 'pt-br') return 'pt-BR';
  if (/^sr-latn/.test(lower) && Object.hasOwn(locales, 'sr-Latn-RS')) return 'sr-Latn-RS';
  const lang = lower.split('-')[0]!;
  const hit = Object.keys(locales).find((k) => k.toLowerCase().split('-')[0] === lang);
  return hit ?? 'en-US';
}
