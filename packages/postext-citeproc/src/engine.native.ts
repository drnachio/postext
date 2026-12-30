// Distributed implementation. The book formatter and the standalone
// processor use the same Rust engine and the same WASM instance.
import { createCslProcessor, parseBibtex, type CitationEngine } from 'postext';
import { STYLE_CATALOG } from './catalog.js';
import { LOCALES } from './generated/locales.js';
import { STYLES } from './generated/styles.js';
import { pickLocale, type CslSources } from './sources.js';

export { pickLocale, type CslSources } from './sources.js';

/** Use a catalog identifier for bundled XML. An explicit selection or a
 * custom locale still reaches the processor, including a replacement
 * under an existing style or locale name. */
export function createCiteprocEngine({ styles, locales }: CslSources): CitationEngine {
  return {
    nativeCatalog: styles === STYLES && locales === LOCALES,
    styles: () => STYLE_CATALOG.filter((s) => Object.hasOwn(styles, s.id)),
    parseBibtex: (source: string) => parseBibtex(source),
    createProcessor(options) {
      const selector = options.style;
      const name = Object.hasOwn(styles, selector) ? selector : 'apa';
      const style = selector.trimStart().startsWith('<') ? selector : styles === STYLES ? name : styles[name]!;
      const locale = pickLocale(locales, options.locale);
      const xml = locales === LOCALES ? undefined : locales[locale] ?? locales['en-US'];
      return createCslProcessor({ ...options, style, locale }, xml);
    },
  };
}
