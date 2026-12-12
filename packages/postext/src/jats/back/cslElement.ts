// A CSL item as a JATS `element-citation` (#1964): the work's parts in
// their own elements, as JATS4R and SciELO ask (authors in a
// `person-group`, the article and journal titles, year, volume, pages,
// DOI and PMID as `pub-id`).

import type { CslDate, CslItem, CslName } from '../../citations/types.js';
import { el, esc, textEl } from '../xml.js';

/** JATS `@publication-type` of a CSL type. */
const TYPES: Record<string, string> = {
  'article-journal': 'journal', article: 'journal', review: 'journal', 'review-book': 'journal',
  'article-magazine': 'magazine', 'article-newspaper': 'newspaper',
  book: 'book', chapter: 'book', 'entry-encyclopedia': 'book', 'entry-dictionary': 'book', classic: 'book',
  'paper-conference': 'confproc', thesis: 'thesis', report: 'report', patent: 'patent',
  webpage: 'webpage', 'post-weblog': 'webpage', post: 'webpage', dataset: 'data', software: 'software',
  standard: 'standard', legislation: 'legal-doc', legal_case: 'legal-doc', manuscript: 'manuscript',
  preprint: 'preprint', speech: 'other', interview: 'other',
};

export const publicationType = (item: CslItem): string => TYPES[item.type] ?? 'other';

const str = (v: unknown): string | undefined => (typeof v === 'string' && v.trim() ? v.trim() : typeof v === 'number' ? String(v) : undefined);

function nameXml(n: CslName): string {
  if (n.literal) return textEl('collab', String(n.literal));
  if (!n.family) return '';
  const given = [n.given, n['dropping-particle']].filter(Boolean).join(' ');
  const surname = [n['non-dropping-particle'], n.family].filter(Boolean).join(' ');
  return el('name', undefined, textEl('surname', surname) + textEl('given-names', given) + textEl('suffix', str(n.suffix)));
}

function people(type: string, names: CslName[] | undefined): string {
  const inner = (names ?? []).map(nameXml).join('');
  return inner ? el('person-group', { 'person-group-type': type }, inner) : '';
}

/** The year, month and day of a CSL date. */
export function dateParts(d: CslDate | undefined): { year?: string; month?: string; day?: string } {
  const p = d?.['date-parts']?.[0];
  if (p && p[0] !== undefined) {
    const pad = (n: number | string | undefined) => (n === undefined ? undefined : String(n).padStart(2, '0'));
    return { year: String(p[0]), ...(p[1] !== undefined ? { month: pad(p[1]) } : {}), ...(p[2] !== undefined ? { day: pad(p[2]) } : {}) };
  }
  const lit = str(d?.literal) ?? str(d?.raw);
  const y = lit?.match(/\d{4}/)?.[0];
  return y ? { year: y } : {};
}

/** `12–34` as first and last page; an article number when it is not a
 *  range of numbers. */
function pages(page: string | undefined): string {
  if (!page) return '';
  const m = /^\s*([A-Za-z]?\d+)\s*(?:[-–—]+\s*([A-Za-z]?\d+))?\s*$/.exec(page);
  if (!m) return textEl('elocation-id', page);
  return textEl('fpage', m[1]) + textEl('lpage', m[2]);
}

/** Whether the item has what a structured reference needs: who, what and when. */
export function isStructured(item: CslItem): boolean {
  const who = (item.author?.length ?? 0) > 0 || (item.editor?.length ?? 0) > 0 || !!str(item.publisher);
  return who && !!str(item.title) && !!dateParts(item.issued).year;
}

/** The `element-citation` of a work. */
export function elementCitation(item: CslItem): string {
  const type = publicationType(item);
  const container = str(item['container-title']);
  const title = str(item.title);
  const date = dateParts(item.issued);
  let out = people('author', item.author) + people('editor', item.editor) + people('translator', item.translator);
  switch (type) {
    case 'book':
      if (item.type === 'chapter' || item.type.startsWith('entry')) out += textEl('chapter-title', title) + textEl('source', container);
      else out += textEl('source', title);
      break;
    case 'confproc':
      out += textEl('article-title', title) + textEl('source', container) + textEl('conf-name', str(item['event-title']) ?? str(item.event));
      break;
    case 'data':
      out += textEl('data-title', title) + textEl('source', container ?? str(item.publisher));
      break;
    case 'thesis':
    case 'report':
    case 'webpage':
    case 'software':
    case 'standard':
    case 'patent':
    case 'other':
    case 'manuscript':
    case 'legal-doc':
      out += container ? textEl('article-title', title) + textEl('source', container) : textEl('source', title);
      break;
    default:
      out += textEl('article-title', title) + textEl('source', container);
  }
  out += textEl('edition', str(item.edition));
  out += textEl('publisher-loc', str(item['publisher-place']));
  out += textEl('publisher-name', str(item.publisher));
  out += textEl('year', date.year) + textEl('month', date.month) + textEl('day', date.day);
  out += textEl('volume', str(item.volume)) + textEl('issue', str(item.issue));
  out += pages(str(item.page));
  if (!str(item.page) && str(item.number) && type === 'journal') out += textEl('elocation-id', str(item.number));
  out += textEl('version', str(item.version));
  const doi = str(item.DOI)?.replace(/^https?:\/\/(dx\.)?doi\.org\//i, '');
  if (doi) out += el('pub-id', { 'pub-id-type': 'doi' }, esc(doi));
  if (str(item.PMID)) out += el('pub-id', { 'pub-id-type': 'pmid' }, esc(str(item.PMID)!));
  if (str(item.PMCID)) out += el('pub-id', { 'pub-id-type': 'pmcid' }, esc(str(item.PMCID)!));
  if (str(item.ISBN)) out += textEl('isbn', str(item.ISBN));
  const url = str(item.URL);
  if (url && !doi) out += el('ext-link', { 'ext-link-type': 'uri', 'xlink:href': url }, esc(url));
  const accessed = dateParts(item.accessed);
  if (accessed.year && url) out += el('date-in-citation', { 'content-type': 'access-date', 'iso-8601-date': [accessed.year, accessed.month, accessed.day].filter(Boolean).join('-') }, esc([accessed.year, accessed.month, accessed.day].filter(Boolean).join('-')));
  return el('element-citation', { 'publication-type': type }, out);
}

/** A plain reference written from the item, for `mixed-citation` when no
 *  citation processor formatted the list: "Ruiz A, Pérez L. Title.
 *  Journal. 2024;12(3):181–90." */
export function plainCitation(item: CslItem): string {
  const names = (item.author ?? item.editor ?? []).map((n) => n.literal ?? [n.family, (n.given ?? '').split(/[\s-]+/).map((g) => g[0] ?? '').join('')].filter(Boolean).join(' ')).join(', ');
  const date = dateParts(item.issued);
  const vi = (str(item.volume) ?? '') + (str(item.issue) ? `(${str(item.issue)})` : '');
  const tail = [date.year, vi ? `${vi}${str(item.page) ? `:${str(item.page)}` : ''}` : str(item.page)].filter(Boolean).join(';');
  return [names, str(item.title), str(item['container-title']) ?? str(item.publisher), tail].filter(Boolean).map((s) => s!.replace(/\.$/, '')).join('. ') + '.';
}
