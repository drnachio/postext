// `book-meta` (#2005): the book's metadata from the first chapter's front
// matter (`title`, `subtitle`, `author`, `editor`, `translator`, `isbn`,
// `eisbn`, `doi`, `publisher`, `publishDate`, `edition`, `copyright`,
// `license`, `description`, `keywords`), the ISBN of each version of
// `production`, and its collection. An `article` key gives the
// contributors with their affiliations and ORCIDs, as JATS writes them.

import { licenseUrl } from '../../article/parse.js';
import type { ArticleMetadata } from '../../article/types.js';
import { metadataText } from '../../parse/frontmatter.js';
import { parseIsbn } from '../../production/isbn.js';
import type { PostextConfig } from '../../types.js';
import type { JatsContext } from '../context.js';
import { contribGroup } from '../front/contribs.js';
import { dateXml } from '../front/dates.js';
import { el, esc, textEl } from '../xml.js';
import type { BitsBookMeta, BitsContributor, BitsIsbn } from './types.js';

type Fm = Readonly<Record<string, unknown>>;

const text = (v: unknown): string | undefined => {
  if (Array.isArray(v)) return v.map((x) => metadataText(x)?.trim()).filter(Boolean).join(', ') || undefined;
  return metadataText(v)?.trim() || undefined;
};

const list = (v: unknown): string[] => (Array.isArray(v) ? v : v === undefined || v === null ? [] : [v])
  .map((x) => metadataText(x)?.trim() ?? '').filter(Boolean);

/** A front-matter date as ISO 8601 (a year, a month or a day). */
export function isoDate(v: unknown): string | undefined {
  if (v instanceof Date) return Number.isNaN(v.getTime()) ? undefined : v.toISOString().slice(0, 10);
  const s = typeof v === 'number' ? String(v) : typeof v === 'string' ? v.trim() : '';
  return /^\d{4}(?:-\d{2}(?:-\d{2})?)?/.exec(s)?.[0];
}

const ROLES: [BitsContributor['type'], string[]][] = [
  ['author', ['author', 'authors']],
  ['editor', ['editor', 'editors']],
  ['translator', ['translator', 'translators']],
  ['illustrator', ['illustrator', 'illustrators']],
];

/** The book's metadata. */
export function readBookMeta(fm: Fm, config: PostextConfig, lang: string, fallbackTitle?: string): BitsBookMeta {
  const contributors: BitsContributor[] = [];
  for (const [type, keys] of ROLES) for (const k of keys) for (const name of list(fm[k])) contributors.push({ type, name });
  const isbns: BitsIsbn[] = [];
  const add = (value: string | undefined, rest: Omit<BitsIsbn, 'value'> = {}) => {
    if (value && !isbns.some((i) => i.value === value)) isbns.push({ value, ...rest });
  };
  for (const v of list(fm.isbn)) add(v);
  for (const v of list(fm.eisbn)) add(v, { format: 'electronic' });
  for (const v of config.production?.versions ?? []) add(v.isbn?.trim(), { format: 'print', version: v.name });
  const c = config.production?.collection;
  const collectionIsbn = c?.isbn?.trim();
  const title = text(fm.title) ?? fallbackTitle?.trim();
  const keywords = Array.isArray(fm.keywords) ? list(fm.keywords) : (text(fm.keywords) ?? '').split(/[;\n]/).length > 1
    ? (text(fm.keywords) ?? '').split(/[;\n]/) : (text(fm.keywords) ?? '').split(',');
  const pick = <K extends keyof BitsBookMeta>(k: K, v: BitsBookMeta[K] | undefined) => (v ? { [k]: v } : {});
  return {
    ...pick('title', title),
    ...pick('subtitle', text(fm.subtitle)),
    contributors,
    isbns,
    ...pick('doi', text(fm.doi)),
    ...pick('publisher', text(fm.publisher)),
    ...pick('publisherLocation', text(fm.publisherLocation) ?? text(fm.place)),
    ...pick('date', isoDate(fm.publishDate ?? fm.date)),
    ...pick('edition', text(fm.edition)),
    ...pick('copyright', text(fm.copyright) ?? text(fm.rights)),
    ...pick('license', text(fm.license)),
    ...pick('abstract', text(fm.description) ?? text(fm.abstract)),
    keywords: keywords.map((k) => k.trim()).filter(Boolean),
    ...(c?.name ? { collection: { title: c.name, ...(collectionIsbn ? { isbn: collectionIsbn } : {}) } } : {}),
    lang,
  };
}

/** A name as `name` (surname and given names: `Ana Ruiz`, `Ruiz, Ana`),
 *  or `string-name` when it is one word. */
function nameXml(name: string): string {
  const comma = name.indexOf(',');
  if (comma > 0) return el('name', undefined, textEl('surname', name.slice(0, comma).trim()) + textEl('given-names', name.slice(comma + 1).trim()));
  const space = name.lastIndexOf(' ');
  if (space <= 0) return el('string-name', undefined, esc(name));
  return el('name', undefined, textEl('surname', name.slice(space + 1)) + textEl('given-names', name.slice(0, space)));
}

function contributors(ctx: JatsContext, meta: BitsBookMeta, article: ArticleMetadata | null): string {
  // No correspondence note in a book: its authors are listed only.
  if (article?.authors.length) return contribGroup(ctx, { ...article, authors: article.authors.map((a) => ({ ...a, corresponding: false })) }, undefined);
  if (!meta.contributors.length) return '';
  return el('contrib-group', undefined, meta.contributors.map((c) => el('contrib', { 'contrib-type': c.type }, nameXml(c.name))).join(''));
}

function isbnXml(ctx: JatsContext, i: BitsIsbn, path: string): string {
  if (!parseIsbn(i.value).ok) ctx.warn('isbnInvalid', `"${i.value}" is not a valid ISBN`, path);
  return el('isbn', { 'publication-format': i.format, 'content-type': i.version }, esc(i.value));
}

function permissions(meta: BitsBookMeta, article: ArticleMetadata | null): string {
  const year = meta.date?.slice(0, 4);
  const holder = article?.copyright?.holder;
  const statement = meta.copyright ?? article?.copyright?.statement ?? (holder ? `© ${year ? `${year} ` : ''}${holder}` : undefined);
  const type = meta.license ?? article?.license?.type;
  const url = article?.license?.url ?? (type ? licenseUrl(type) : undefined);
  const licenseP = article?.license?.statement ?? type;
  let inner = textEl('copyright-statement', statement) + textEl('copyright-year', statement || holder ? article?.copyright?.year ?? year : undefined) + textEl('copyright-holder', holder);
  if (licenseP || url) {
    inner += el('license', { 'license-type': type?.toUpperCase().startsWith('CC') ? 'open-access' : undefined },
      (url ? el('ali:license_ref', undefined, esc(url)) : '') + el('license-p', undefined, esc(licenseP ?? url ?? '')));
  }
  return inner ? el('permissions', undefined, inner) : '';
}

/** `collection-meta`, for a book of a collection. */
export function collectionMetaXml(meta: BitsBookMeta): string {
  const c = meta.collection;
  if (!c) return '';
  return el('collection-meta', undefined, el('title-group', undefined, el('title', undefined, esc(c.title))) + (c.isbn ? el('isbn', undefined, esc(c.isbn)) : ''));
}

/** The whole `book-meta`. */
export function bookMetaXml(ctx: JatsContext, meta: BitsBookMeta, article: ArticleMetadata | null): string {
  const doi = meta.doi ?? article?.doi;
  let inner = doi ? el('book-id', { 'book-id-type': 'doi' }, esc(doi)) : '';
  inner += el('book-title-group', undefined, el('book-title', undefined, esc(meta.title ?? '')) + textEl('subtitle', meta.subtitle));
  inner += contributors(ctx, meta, article);
  if (meta.date) inner += dateXml('pub-date', meta.date, { 'publication-format': 'print', 'date-type': 'pub' });
  inner += meta.isbns.map((i, n) => isbnXml(ctx, i, `isbn[${n + 1}]`)).join('');
  if (meta.publisher) inner += el('publisher', undefined, textEl('publisher-name', meta.publisher) + textEl('publisher-loc', meta.publisherLocation));
  inner += textEl('edition', meta.edition);
  inner += permissions(meta, article);
  if (meta.abstract) inner += el('abstract', undefined, el('p', undefined, esc(meta.abstract)));
  if (meta.keywords.length) inner += el('kwd-group', { 'kwd-group-type': 'author' }, meta.keywords.map((k) => el('kwd', undefined, esc(k))).join(''));
  return el('book-meta', undefined, inner);
}
