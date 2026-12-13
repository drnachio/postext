// A Crossref deposit for the article (#1964), schema 5.3.1: the journal,
// the issue and the article with its titles, authors (ORCID iDs and
// affiliations with their ROR ids), abstract as `jats:abstract`, dates,
// pages, funding (`fr:program`), licence (`ai:program`), DOI and the
// references. Written only; Postext deposits nothing.

import type { ArticleMetadata } from '../../article/types.js';
import type { CslItem } from '../../citations/types.js';
import { dateParts } from '../back/cslElement.js';
import { el, esc, textEl } from '../xml.js';

export interface CrossrefDepositOptions {
  depositor: { name: string; email: string };
  /** The organisation the DOIs are registered for. */
  registrant: string;
  /** Unique id of this submission; default the DOI and the timestamp. */
  batchId?: string;
  /** When the deposit was made: a newer timestamp updates the record.
   *  Default: now. */
  timestamp?: Date | number | string;
  /** The landing page the DOI resolves to. */
  resourceUrl: string;
  /** The works the article cites. */
  references?: readonly CslItem[];
  /** The abstract as plain paragraphs; default `article.abstract`. */
  abstract?: string[];
}

const NS = {
  xmlns: 'http://www.crossref.org/schema/5.3.1',
  'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance',
  'xmlns:jats': 'http://www.ncbi.nlm.nih.gov/JATS1',
  'xmlns:fr': 'http://www.crossref.org/fundref.xsd',
  'xmlns:ai': 'http://www.crossref.org/AccessIndicators.xsd',
  'xsi:schemaLocation': 'http://www.crossref.org/schema/5.3.1 https://www.crossref.org/schemas/crossref5.3.1.xsd',
  version: '5.3.1',
};

/** `yyyymmddhhmmss`, as Crossref reads timestamps. */
function stamp(t: CrossrefDepositOptions['timestamp']): string {
  if (typeof t === 'string' && /^\d{8,}$/.test(t)) return t;
  if (typeof t === 'number' && t > 1e13) return String(t);
  const d = t === undefined ? new Date() : new Date(t);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getUTCFullYear()}${p(d.getUTCMonth() + 1)}${p(d.getUTCDate())}${p(d.getUTCHours())}${p(d.getUTCMinutes())}${p(d.getUTCSeconds())}`;
}

function pubDate(iso: string | undefined, media: string, name = 'publication_date'): string {
  if (!iso) return '';
  const [y, m, d] = iso.split('-');
  return el(name, { media_type: media }, textEl('month', m) + textEl('day', d) + textEl('year', y));
}

function contributors(a: ArticleMetadata): string {
  const affs = new Map(a.affiliations.map((f) => [f.id, f]));
  const inner = a.authors.map((author, i) => {
    const sequence = i === 0 ? 'first' : 'additional';
    if (author.collab) return el('organization', { sequence, contributor_role: 'author' }, esc(author.collab));
    const institutions = author.affiliations.map((id) => affs.get(id)).filter((f) => !!f).map((f) => {
      const name = f!.institution ?? f!.text;
      const head = name ? textEl('institution_name', name) + textEl('institution_id', f!.ror, { type: 'ror' }) : f!.ror ? textEl('institution_id', f!.ror, { type: 'ror' }) : '';
      if (!head) return '';
      return el('institution', undefined, head + textEl('institution_place', [f!.city, f!.country].filter(Boolean).join(', ')) + textEl('institution_department', f!.department));
    }).join('');
    return el('person_name', { sequence, contributor_role: 'author' },
      textEl('given_name', author.name.given) + textEl('surname', author.name.family) + textEl('suffix', author.name.suffix)
      + (institutions ? el('affiliations', undefined, institutions) : '')
      + (author.orcid ? el('ORCID', { authenticated: 'false' }, esc(`https://orcid.org/${author.orcid}`)) : ''));
  }).join('');
  return inner ? el('contributors', undefined, inner) : '';
}

function funding(a: ArticleMetadata): string {
  if (!a.funding.length) return '';
  const groups = a.funding.map((f) => {
    const id = f.funderId ? (/^10\./.test(f.funderId) ? `https://doi.org/${f.funderId}` : f.funderId) : undefined;
    return el('fr:assertion', { name: 'fundgroup' },
      el('fr:assertion', { name: 'funder_name' }, esc(f.funder) + (id ? el('fr:assertion', { name: 'funder_identifier' }, esc(id)) : ''))
      + (f.award ? el('fr:assertion', { name: 'award_number' }, esc(f.award)) : ''));
  }).join('');
  return el('fr:program', { name: 'fundref' }, groups);
}

function licence(a: ArticleMetadata): string {
  const url = a.license?.url;
  if (!url) return '';
  const start = a.dates.published ?? a.dates.epub;
  return el('ai:program', { name: 'AccessIndicators' }, el('ai:license_ref', { applies_to: 'vor', start_date: start }, esc(url)));
}

function citation(item: CslItem, i: number): string {
  const s = (v: unknown) => (typeof v === 'string' && v.trim() ? v.trim() : typeof v === 'number' ? String(v) : undefined);
  const date = dateParts(item.issued);
  const journal = item.type.startsWith('article');
  const first = item.author?.[0];
  const author = first ? first.literal ?? first.family : undefined;
  const page = s(item.page)?.split(/[-–—]/)[0]?.trim();
  const inner = (journal ? textEl('journal_title', s(item['container-title'])) : textEl('volume_title', s(item['container-title']) ?? (journal ? undefined : s(item.title))))
    + textEl('author', s(author)) + textEl('volume', s(item.volume)) + textEl('issue', s(item.issue)) + textEl('first_page', page)
    + textEl('cYear', date.year) + textEl('doi', s(item.DOI)?.replace(/^https?:\/\/(dx\.)?doi\.org\//i, '')) + textEl('isbn', s(item.ISBN))
    + (journal || s(item['container-title']) ? textEl('article_title', s(item.title)) : '');
  return el('citation', { key: `ref${i + 1}` }, inner || textEl('unstructured_citation', s(item.title) ?? item.id));
}

/** One article of an issue's deposit (#2021): its metadata and what
 *  differs from article to article. */
export interface CrossrefDepositArticle {
  article: ArticleMetadata;
  /** The landing page the DOI resolves to. */
  resourceUrl: string;
  /** The works the article cites. */
  references?: readonly CslItem[];
  /** The abstract as plain paragraphs; default `article.abstract`. */
  abstract?: string[];
}

/** The options of an issue's deposit: what all its articles share. */
export type CrossrefIssueDepositOptions = Omit<CrossrefDepositOptions, 'resourceUrl' | 'references' | 'abstract'>;

/** The `journal_article` of one article. */
function journalArticle(item: CrossrefDepositArticle, timestamp: string): string {
  const { article } = item;
  if (!article.doi) throw new Error('The article has no DOI to deposit (article.doi)');
  const lang = article.lang?.split('-')[0];
  const published = article.dates.published ?? article.dates.epub;
  const paras = item.abstract ?? (article.abstract ? [article.abstract] : []);
  const abstract = paras.length ? el('jats:abstract', undefined, paras.map((p) => el('jats:p', undefined, esc(p))).join('')) : '';
  const pages = article.fpage ? el('pages', undefined, textEl('first_page', article.fpage) + textEl('last_page', article.lpage)) : '';
  const publisherItem = !article.fpage && article.elocation ? el('publisher_item', undefined, el('item_number', { item_number_type: 'article_number' }, esc(article.elocation))) : '';
  const titles = el('titles', undefined, textEl('title', article.title) + textEl('subtitle', article.subtitle));
  const refs = item.references?.length ? el('citation_list', undefined, item.references.map(citation).join('')) : '';
  return el('journal_article', { publication_type: 'full_text', language: lang },
    titles + contributors(article) + abstract + (pubDate(published, 'online') || el('publication_date', { media_type: 'online' }, el('year', undefined, timestamp.slice(0, 4))))
    + pubDate(article.dates.accepted, 'online', 'acceptance_date').replace(' media_type="online"', '')
    + pages + publisherItem + funding(article) + licence(article)
    + el('doi_data', undefined, textEl('doi', article.doi) + textEl('resource', item.resourceUrl)) + refs);
}

/** The deposit XML of an article, or of an issue (#2021): an array of
 *  articles of one journal issue, written as one `journal_issue` with a
 *  `journal_article` each, in the order given. The journal and the issue
 *  are the first article's; an article that names another journal title,
 *  volume or issue is an error. */
export function crossrefDeposit(article: ArticleMetadata, o: CrossrefDepositOptions): string;
export function crossrefDeposit(articles: readonly CrossrefDepositArticle[], o: CrossrefIssueDepositOptions): string;
export function crossrefDeposit(input: ArticleMetadata | readonly CrossrefDepositArticle[], o: CrossrefDepositOptions | CrossrefIssueDepositOptions): string {
  const items: readonly CrossrefDepositArticle[] = Array.isArray(input)
    ? input
    : [{ article: input as ArticleMetadata, resourceUrl: (o as CrossrefDepositOptions).resourceUrl, references: (o as CrossrefDepositOptions).references, abstract: (o as CrossrefDepositOptions).abstract }];
  const first = items[0]?.article;
  if (!first) throw new Error('The deposit holds no article');
  const j = first.journal;
  if (!first.doi) throw new Error('The article has no DOI to deposit (article.doi)');
  if (!j) throw new Error('The article names no journal (article.journal)');
  for (const { article: other } of items.slice(1)) {
    const where = other.doi ?? other.title ?? 'an article';
    if (other.journal && other.journal.title !== j.title) throw new Error(`${where} names another journal (${other.journal.title}) than the issue's (${j.title})`);
    if ((other.volume ?? '') !== (first.volume ?? '') || (other.issue ?? '') !== (first.issue ?? '')) throw new Error(`${where} is in another volume or issue than the first article`);
  }
  const timestamp = stamp(o.timestamp);
  const lang = first.lang?.split('-')[0];
  const head = el('head', undefined,
    el('doi_batch_id', undefined, esc(o.batchId ?? `${first.doi.replace(/[^\w.-]+/g, '-')}-${timestamp}`))
    + el('timestamp', undefined, timestamp)
    + el('depositor', undefined, textEl('depositor_name', o.depositor.name) + textEl('email_address', o.depositor.email))
    + textEl('registrant', o.registrant));
  const issns = (j.issn?.print ? el('issn', { media_type: 'print' }, esc(j.issn.print)) : '') + (j.issn?.electronic ? el('issn', { media_type: 'electronic' }, esc(j.issn.electronic)) : '');
  const journalMeta = el('journal_metadata', { language: lang }, textEl('full_title', j.title) + textEl('abbrev_title', j.abbrev) + issns);
  // The issue's date: the earliest an article of it was published.
  const dates = items.map(({ article: x }) => x.dates.published ?? x.dates.epub).filter((d): d is string => !!d).sort();
  const issue = first.volume || first.issue
    ? el('journal_issue', undefined, pubDate(dates[0], 'online') + (first.volume ? el('journal_volume', undefined, textEl('volume', first.volume)) : '') + textEl('issue', first.issue))
    : '';
  const body = el('body', undefined, el('journal', undefined, journalMeta + issue + items.map((item) => journalArticle(item, timestamp)).join('')));
  return `<?xml version="1.0" encoding="UTF-8"?>\n${el('doi_batch', NS, head + body)}\n`;
}
