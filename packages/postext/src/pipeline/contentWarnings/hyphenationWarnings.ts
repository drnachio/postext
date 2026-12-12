// The languages a document asks to hyphenate that no patterns ship for
// (#1965): the text falls back to the US English ones.
import type { PostextConfig } from '../../types.js';
import type { ContentWarning } from '../../vdt.js';
import { resolveAllConfig } from '../config.js';
import { hyphenationFallbackOf } from '../../hyphenation/locale.js';

/**
 * A `hyphenationFallback` warning for each language of `configs` (the
 * book's, or each chapter style's in a book of several) that hyphenation
 * is on for and no patterns ship for: one per language asked for.
 */
export function hyphenationFallbackWarnings(configs: readonly (PostextConfig | undefined)[]): ContentWarning[] {
  const out: ContentWarning[] = [];
  const seen = new Set<string>();
  for (const config of configs) {
    const { enabled, locale, tag } = resolveAllConfig(config).bodyText.hyphenation;
    const fallback = enabled ? hyphenationFallbackOf(tag ?? locale) : undefined;
    if (!fallback || seen.has(fallback.asked)) continue;
    seen.add(fallback.asked);
    out.push({ kind: 'hyphenationFallback', locale: fallback.asked, used: fallback.used });
  }
  return out;
}
