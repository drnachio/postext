// Article metadata as printable text (#1964), for the design placeholders
// `{authors}`, `{affiliations}`, `{doi}`, `{journal}`, `{received}`… :
// affiliation numbers follow the order in which the authors first cite them.

import type { ArticleAuthor, ArticleMetadata, ArticlePersonName } from './types.js';

const SUP = '⁰¹²³⁴⁵⁶⁷⁸⁹';
/** 12 → ¹² */
export const superscriptNumber = (n: number): string => String(n).split('').map((d) => SUP[Number(d)]).join('');

export const personText = (n: ArticlePersonName): string =>
  [n.given, n.family].filter(Boolean).join(' ') + (n.suffix ? ` ${n.suffix}` : '');

export const authorText = (a: ArticleAuthor): string => a.collab ?? personText(a.name);

/** Affiliation ids numbered in the order the authors cite them, then the
 *  declared ones nobody cites. Undeclared ids get no number. */
export function affiliationNumbers(article: ArticleMetadata): Map<string, number> {
  const out = new Map<string, number>();
  const declared = new Set(article.affiliations.map((f) => f.id));
  for (const a of article.authors) {
    for (const id of a.affiliations) if (declared.has(id) && !out.has(id)) out.set(id, out.size + 1);
  }
  for (const f of article.affiliations) if (!out.has(f.id)) out.set(f.id, out.size + 1);
  return out;
}

export interface AuthorsTextOptions {
  /** Between authors; default `, `. */
  separator?: string;
  /** Before the last author; default the separator. */
  lastSeparator?: string;
  /** Raised affiliation numbers after each name; default true when there
   *  are two or more affiliations. */
  affiliationMarks?: boolean;
  /** Mark for the corresponding author; default `*`, '' for none. */
  correspondingMark?: string;
}

/** "Ana Ruiz¹*, Luis Pérez¹,²": the affiliation numbers are Unicode
 *  superscript digits (U+00B9, U+00B2, U+00B3, U+2070–U+2079), which the
 *  text faces of most books carry; a face without them takes the
 *  document's `symbolFont`. */
export function authorsText(article: ArticleMetadata, o: AuthorsTextOptions = {}): string {
  const nums = affiliationNumbers(article);
  const marks = o.affiliationMarks ?? nums.size > 1;
  const star = o.correspondingMark ?? '*';
  const names = article.authors.map((a) => {
    const n = marks ? a.affiliations.map((id) => nums.get(id)).filter((x): x is number => !!x)
      .map(superscriptNumber).join(',') : '';
    return authorText(a) + n + (a.corresponding && star ? star : '');
  });
  const sep = o.separator ?? ', ';
  if (names.length < 2) return names.join('');
  return names.slice(0, -1).join(sep) + (o.lastSeparator ?? sep) + names[names.length - 1];
}

/** One affiliation as a line: department, institution, city, country. */
export function affiliationLine(article: ArticleMetadata, id: string): string {
  const f = article.affiliations.find((x) => x.id === id);
  if (!f) return '';
  return f.text ?? [f.department, f.institution, f.city, f.country].filter(Boolean).join(', ');
}

/** "¹ Department, University, City, ES · ² …", numbered as in `authorsText`. */
export function affiliationsText(article: ArticleMetadata, separator = ' · '): string {
  const nums = affiliationNumbers(article);
  const many = nums.size > 1;
  return [...nums.entries()].sort((x, y) => x[1] - y[1])
    .map(([id, n]) => (many ? `${superscriptNumber(n)} ` : '') + affiliationLine(article, id))
    .filter((s) => s.trim()).join(separator);
}

/** "Journal Title 12(3): 181–190", one page alone when the article ends
 *  where it starts (#2021). */
export function citationLine(article: ArticleMetadata): string {
  const j = article.journal?.abbrev ?? article.journal?.title ?? '';
  const vi = (article.volume ?? '') + (article.issue ? `(${article.issue})` : '');
  const pages = article.fpage ? (article.lpage && article.lpage !== article.fpage ? `${article.fpage}–${article.lpage}` : article.fpage) : article.elocation ?? '';
  return [j, [vi, pages].filter(Boolean).join(': ')].filter(Boolean).join(' ');
}
