// The article placeholders of design texts (#1964): `{authors}`,
// `{affiliations}`, `{doi}`, `{received}`… print the `article` key of the
// front matter in running heads, heading and part designs and composed
// pages. A value the article leaves out prints nothing and counts as
// missing metadata, as `{title}` does.

import { dateLocaleOf, metadataText } from '../parse/frontmatter.js';
import { readArticle } from './parse.js';
import { affiliationsText, authorText, authorsText, citationLine } from './text.js';
import type { ArticleMetadata } from './types.js';

/** Every article placeholder, in the order a picker lists them. */
export const ARTICLE_PLACEHOLDER_NAMES = [
  'authors', 'affiliations', 'correspondence', 'doi', 'doiUrl', 'journal', 'journalAbbrev',
  'volume', 'issue', 'pages', 'citation', 'received', 'accepted', 'published', 'license',
  'keywords', 'articleType',
] as const;
export type ArticlePlaceholderName = (typeof ARTICLE_PLACEHOLDER_NAMES)[number];

const NAMES: ReadonlySet<string> = new Set(ARTICLE_PLACEHOLDER_NAMES);

export function isArticlePlaceholder(name: string): name is ArticlePlaceholderName {
  return NAMES.has(name);
}

// One reading per metadata object: a page's slots ask for several names.
const read = new WeakMap<object, ArticleMetadata | null>();
function articleOf(metadata: Readonly<Record<string, unknown>>): ArticleMetadata | null {
  let a = read.get(metadata);
  if (a === undefined) {
    a = readArticle(metadata).article;
    read.set(metadata, a);
  }
  return a;
}

/** An ISO date of the article (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`) as the
 *  document prints `publishDate`: the long form in `locale` (a month and
 *  year for `YYYY-MM`), the date as written without a locale. */
export function articleDateText(iso: string, locale?: string): string {
  if (!locale || !/^\d{4}-\d{2}(-\d{2})?$/.test(iso)) return iso;
  const day = iso.length === 10;
  const date = new Date(`${day ? iso : `${iso}-01`}T00:00:00Z`);
  if (Number.isNaN(date.getTime())) return iso;
  if (day) return metadataText(date, locale) ?? iso;
  try {
    return new Intl.DateTimeFormat(dateLocaleOf(locale), { year: 'numeric', month: 'long', timeZone: 'UTC' }).format(date);
  } catch {
    return iso;
  }
}

/** The page range (`181–190`), the first page alone, or the article
 *  number when there are no pages. */
export function pagesText(a: ArticleMetadata): string {
  if (a.fpage) return a.lpage && a.lpage !== a.fpage ? `${a.fpage}–${a.lpage}` : a.fpage;
  return a.elocation ?? '';
}

/** The number the first page takes (#2021): the article's first page
 *  (`article.fpage`, a whole number) while `pageNumbering.startAt` is 1 and
 *  `fromArticle` is not `false`, else `startAt`. */
export function firstPageNumber(numbering: { startAt: number; fromArticle?: boolean }, metadata: Readonly<Record<string, unknown>> | undefined): number {
  if (numbering.startAt !== 1 || numbering.fromArticle === false || !metadata?.article) return numbering.startAt;
  const fpage = articleOf(metadata)?.fpage?.trim();
  const n = fpage && /^\d+$/.test(fpage) ? Number(fpage) : NaN;
  return Number.isSafeInteger(n) && n >= 1 ? n : numbering.startAt;
}

/** The corresponding authors, each as name and e-mail address. */
export function correspondenceText(a: ArticleMetadata): string {
  return a.authors.filter((x) => x.corresponding)
    .map((x) => (x.email ? `${authorText(x)}, ${x.email}` : authorText(x)))
    .join('; ');
}

function valueOf(name: ArticlePlaceholderName, a: ArticleMetadata, locale: string | undefined): string {
  switch (name) {
    case 'authors': return authorsText(a);
    case 'affiliations': return affiliationsText(a);
    case 'correspondence': return correspondenceText(a);
    case 'doi': return a.doi ?? '';
    case 'doiUrl': return a.doi ? `https://doi.org/${a.doi}` : '';
    case 'journal': return a.journal?.title ?? '';
    case 'journalAbbrev': return a.journal?.abbrev ?? a.journal?.title ?? '';
    case 'volume': return a.volume ?? '';
    case 'issue': return a.issue ?? '';
    case 'pages': return pagesText(a);
    case 'citation': return citationLine(a);
    case 'received':
    case 'accepted':
    case 'published': {
      const d = a.dates[name];
      return d ? articleDateText(d, locale) : '';
    }
    case 'license': return a.license?.statement ?? a.license?.type ?? a.license?.url ?? '';
    case 'keywords': return metadataText(a.keywords, locale) ?? '';
    case 'articleType': return a.type;
  }
}

/** The translated fields of an article a placeholder prints (#2021):
 *  `{translatedTitle.pt}`, `{translatedAbstract.pt}` and
 *  `{translatedKeywords.pt}` read `article.translations.pt`. */
const TRANSLATION_PLACEHOLDERS = { translatedTitle: 'title', translatedAbstract: 'abstract', translatedKeywords: 'keywords' } as const;
export type ArticleTranslationField = (typeof TRANSLATION_PLACEHOLDERS)[keyof typeof TRANSLATION_PLACEHOLDERS];

/** The prefixes of the translation placeholders, for a picker. */
export const ARTICLE_TRANSLATION_PLACEHOLDERS = Object.keys(TRANSLATION_PLACEHOLDERS) as (keyof typeof TRANSLATION_PLACEHOLDERS)[];

/** The field and language a translation placeholder names
 *  (`translatedTitle.pt` → title in `pt`); `undefined` for any other name. */
export function articleTranslationPlaceholder(name: string): { field: ArticleTranslationField; lang: string } | undefined {
  const dot = name.indexOf('.');
  if (dot < 0) return undefined;
  const field = (TRANSLATION_PLACEHOLDERS as Record<string, ArticleTranslationField | undefined>)[name.slice(0, dot)];
  const lang = name.slice(dot + 1);
  return field && lang ? { field, lang } : undefined;
}

/** What a translation placeholder prints: the field of
 *  `article.translations[lang]` (a language tag matched without regard to
 *  case, `pt` reading `pt-BR` when it is the only Portuguese one), its
 *  keywords joined as `{keywords}` joins the article's; `''` when the
 *  article gives no such translation. */
export function articleTranslationText(name: string, metadata: Readonly<Record<string, unknown>> | undefined, locale?: string): string {
  const ph = articleTranslationPlaceholder(name);
  if (!ph || !metadata) return '';
  const a = articleOf(metadata);
  if (!a) return '';
  const want = ph.lang.toLowerCase();
  const langs = Object.keys(a.translations);
  const key = langs.find((l) => l.toLowerCase() === want)
    ?? (() => { const near = langs.filter((l) => l.toLowerCase().split('-')[0] === want.split('-')[0]); return near.length === 1 ? near[0] : undefined; })();
  const t = key !== undefined ? a.translations[key] : undefined;
  if (!t) return '';
  if (ph.field === 'keywords') return t.keywords?.length ? metadataText(t.keywords, locale) ?? '' : '';
  return t[ph.field] ?? '';
}

/** What an article placeholder prints for a document's metadata: `''`
 *  when the front matter has no `article` key or the article leaves the
 *  value out. Dates are written in `locale`. */
export function articlePlaceholderText(name: ArticlePlaceholderName, metadata: Readonly<Record<string, unknown>> | undefined, locale?: string): string {
  if (!metadata) return '';
  const a = articleOf(metadata);
  return a ? valueOf(name, a, locale) : '';
}
