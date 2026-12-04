import { resolveBodyTextConfig, shapingLanguageOf } from 'postext';
import type { PostextConfig } from 'postext';
import { withHyphenationLocale } from './hyphenation.js';

/** The language a document's text is measured and painted in, and a
 *  measure in it: in the engine since #1761 (`postext/geometry`). */
export { documentShapingLanguage, measureInLanguage } from 'postext/geometry';

/**
 * The same for a configuration as written, before any layout: the
 * language the layout of `config` will measure its text in, in a Sandbox
 * whose interface language is `appLocale` (a document that names no
 * language is read in the interface's, `withHyphenationLocale`).
 * Undefined for the host's.
 */
export function configShapingLanguage(config: PostextConfig, appLocale: string): string | undefined {
  let byLocale = byWrittenConfig.get(config);
  if (!byLocale) {
    byLocale = new Map();
    byWrittenConfig.set(config, byLocale);
  }
  if (byLocale.has(appLocale)) return byLocale.get(appLocale);
  let lang: string | undefined;
  // Resolved first: the default of `shapingLanguage` is the engine's to
  // decide, not read off the key here.
  const shaped = resolveBodyTextConfig(config.bodyText, config.locale).shapingLanguage;
  if (shaped !== 'host') {
    const effective = withHyphenationLocale(config, appLocale);
    lang = shapingLanguageOf({ locale: effective.locale, bodyText: { hyphenation: effective.bodyText?.hyphenation } });
  }
  byLocale.set(appLocale, lang);
  return lang;
}

/** {@link configShapingLanguage} of each written config and interface
 *  language: a settings card asks at every change of the store. */
const byWrittenConfig = new WeakMap<PostextConfig, Map<string, string | undefined>>();

