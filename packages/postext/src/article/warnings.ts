// The `articleMetadata` content warning (#1964): one per problem found
// reading the `article` key of the front matter (an ORCID iD whose check
// digit fails, a DOI or ISSN of the wrong shape, a role CRediT does not
// name, an affiliation id no entry declares, a date that is not ISO).

import { readArticle } from './parse.js';
import type { ArticleIssueCode } from './types.js';

export interface ArticleMetadataWarning {
  kind: 'articleMetadata';
  code: ArticleIssueCode;
  /** Where in the front matter: `article.authors.1.orcid`. */
  path: string;
  value?: string;
  message: string;
  sourceStart?: number;
  sourceEnd?: number;
}

/** The warnings of a document's `article` metadata. `markdown` is the
 *  whole text and `blockEnd` where its front matter ends: each warning
 *  points at the value at fault when it can be found there, else at the
 *  `article:` line. */
export function articleMetadataWarnings(metadata: Readonly<Record<string, unknown>>, markdown: string, blockEnd: number): ArticleMetadataWarning[] {
  if (metadata.article === undefined) return [];
  const { issues } = readArticle(metadata);
  if (issues.length === 0) return [];
  const front = markdown.slice(0, blockEnd);
  const key = /^article[ \t]*:/m.exec(front);
  return issues.map((i) => {
    const at = i.value ? front.indexOf(i.value, key?.index ?? 0) : -1;
    const range = at >= 0
      ? { sourceStart: at, sourceEnd: at + i.value!.length }
      : key ? { sourceStart: key.index, sourceEnd: key.index + key[0].length } : {};
    return { kind: 'articleMetadata' as const, code: i.code, path: i.path, ...(i.value !== undefined ? { value: i.value } : {}), message: i.message, ...range };
  });
}

/** The warning's text: what is wrong and where. */
export function articleMetadataWarningText(w: Pick<ArticleMetadataWarning, 'path' | 'message'>): string {
  return `Article metadata, ${w.path}: ${w.message}`;
}
