// The active chapter's `article` front matter read into the form and
// written back (#1964).

import { extractFrontmatter } from 'postext';
import { articleFormFrom, articleFromForm, type ArticleForm } from './articleForm.js';
import { setFrontmatterValue } from './frontmatterYaml.js';

/** The form for `markdown`'s `article`; `error` when its front matter does
 *  not parse (the form would write over what it cannot read). */
export function readArticleForm(markdown: string): { form: ArticleForm; error?: string } {
  const parsed = extractFrontmatter(markdown);
  if (parsed.error) return { form: articleFormFrom(undefined), error: parsed.error.message };
  return { form: articleFormFrom((parsed.metadata as Record<string, unknown>).article) };
}

/** `markdown` with its `article` written from `form`. */
export function writeArticleForm(markdown: string, form: ArticleForm): string {
  return setFrontmatterValue(markdown, 'article', articleFromForm(form));
}
