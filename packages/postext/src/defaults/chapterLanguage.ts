// The language a chapter style sets its text in (#2012): the one it
// hyphenates in (`bodyText.hyphenation.locale`), which the chapter's
// quotation marks (`typography.quotes: 'auto'`) and word ties follow as
// its hyphenation does. Kept beside the chapter's merged configuration,
// since `locale` stays the book's.
import type { PostextConfig } from '../types.js';
import { presentTag } from '../hyphenation/locale.js';

const languages = new WeakMap<PostextConfig, string>();

/** Note that the chapter configuration `config` was merged from a style
 *  whose own `override` names the language it hyphenates in. */
export function noteChapterLanguage(config: PostextConfig, override: PostextConfig): void {
  const lang = presentTag(override.bodyText?.hyphenation?.locale);
  if (lang !== undefined) languages.set(config, lang);
}

/** The language of a chapter configuration's text when its style names
 *  one; `undefined` for the book's own and for a style that names none. */
export function chapterTextLanguage(config: PostextConfig | undefined): string | undefined {
  return config ? languages.get(config) : undefined;
}
