// `front` (#1964): the journal (`journal-meta`) and the article
// (`article-meta`) from the `article` front matter, in the order the DTD
// sets: ids, subjects, titles, authors, notes, dates, volume and pages,
// history, permissions, abstracts, keywords and funding.

import { licenseUrl } from '../../article/parse.js';
import type { ArticleMetadata } from '../../article/types.js';
import type { JatsContext } from '../context.js';
import { el, esc, textEl } from '../xml.js';
import { contribGroup, correspId } from './contribs.js';
import { dateXml } from './dates.js';

/** What the text gives the front: abstracts written as `:::abstract`, the
 *  conflict of interest statement and the title as the first heading. */
export interface FrontParts {
  /** The `abstract`'s content (title and paragraphs). */
  abstract?: string;
  transAbstracts: { lang: string; xml: string }[];
  /** `fn` elements of `author-notes` (conflict of interest). */
  notes: string[];
  /** The article title as inline markup. */
  title?: string;
}

function journalMeta(ctx: JatsContext, a: ArticleMetadata): string {
  const j = a.journal;
  const publishing = ctx.settings.tagSet === 'publishing';
  if (!j) {
    if (publishing) ctx.warn('missingIssn', 'The article names no journal: the Publishing tag set needs journal-meta with a journal id and an ISSN', 'article.journal');
    return '';
  }
  const ids = Object.entries(j.ids ?? {});
  if (!ids.length) ids.push(['publisher-id', j.abbrev ?? j.title]);
  let inner = ids.map(([type, v]) => el('journal-id', { 'journal-id-type': type }, esc(v))).join('');
  inner += el('journal-title-group', undefined, textEl('journal-title', j.title) + textEl('abbrev-journal-title', j.abbrev, { 'abbrev-type': 'publisher' }));
  const issn = (j.issn?.print ? el('issn', { 'publication-format': 'print' }, esc(j.issn.print)) : '')
    + (j.issn?.electronic ? el('issn', { 'publication-format': 'electronic' }, esc(j.issn.electronic)) : '');
  if (!issn && publishing) ctx.warn('missingIssn', 'The journal has no ISSN: the Publishing tag set requires one', 'article.journal.issn');
  inner += issn;
  if (j.publisher) inner += el('publisher', undefined, textEl('publisher-name', j.publisher));
  return el('journal-meta', undefined, inner);
}

function titleGroup(ctx: JatsContext, a: ArticleMetadata, parts: FrontParts): string {
  const title = parts.title ?? (a.title ? esc(a.title) : '');
  if (!title) ctx.warn('missingTitle', 'The article has no title (article.title, title, or a first heading)');
  let inner = el('article-title', undefined, title);
  inner += textEl('subtitle', a.subtitle);
  for (const [lang, t] of Object.entries(a.translations)) {
    if (t.title && ctx.settings.tagSet !== 'authoring') inner += el('trans-title-group', { 'xml:lang': lang }, el('trans-title', undefined, esc(t.title)));
  }
  if (a.shortTitle && ctx.settings.tagSet !== 'authoring') inner += el('alt-title', { 'alt-title-type': 'running-head' }, esc(a.shortTitle));
  return el('title-group', undefined, inner);
}

/** The corresponding authors' notes and the article's own notes. */
function authorNotes(ctx: JatsContext, a: ArticleMetadata, parts: FrontParts, equalNote: string | undefined): string {
  let inner = '';
  a.authors.forEach((author, i) => {
    if (!author.corresponding) return;
    const who = author.collab ?? [author.name.given, author.name.family].filter(Boolean).join(' ');
    inner += el('corresp', { id: correspId(ctx, i) }, el('label', undefined, '*') + esc(`Correspondence: ${who}`) + (author.email ? `, ${el('email', undefined, esc(author.email))}` : ''));
  });
  if (equalNote) inner += el('fn', { 'fn-type': 'equal', id: equalNote }, el('label', undefined, '†') + el('p', undefined, 'These authors contributed equally to this work.'));
  inner += parts.notes.join('');
  return inner ? el('author-notes', undefined, inner) : '';
}

function pubDates(ctx: JatsContext, a: ArticleMetadata): string {
  const d = a.dates;
  let out = '';
  if (d.epub) out += dateXml('pub-date', d.epub, { 'publication-format': 'electronic', 'date-type': 'pub' });
  if (d.published) out += dateXml('pub-date', d.published, { 'publication-format': d.epub ? 'print' : 'electronic', 'date-type': 'pub' });
  const year = (d.published ?? d.epub)?.slice(0, 4);
  if (year && (a.volume || a.issue)) out += dateXml('pub-date', year, { 'publication-format': 'electronic', 'date-type': 'collection' });
  if (!out) out = ctx.settings.tagSet === 'authoring' ? '' : '<pub-date-not-available/>';
  return out;
}

function permissions(a: ArticleMetadata): string {
  const c = a.copyright;
  const l = a.license;
  if (!c && !l) return '';
  let inner = '';
  if (c) {
    const year = c.year ?? a.dates.published?.slice(0, 4);
    const statement = c.statement ?? (c.holder ? `© ${year ? `${year} ` : ''}${c.holder}` : undefined);
    inner += textEl('copyright-statement', statement) + textEl('copyright-year', year) + textEl('copyright-holder', c.holder);
  }
  if (l) {
    const url = l.url ?? (l.type ? licenseUrl(l.type) : undefined);
    const p = l.statement ?? (l.type ? `This is an open access article distributed under the terms of the ${l.type} licence${url ? ` (${url})` : ''}.` : url ?? '');
    inner += el('license', { 'license-type': l.type?.toUpperCase().startsWith('CC') ? 'open-access' : undefined },
      (url ? el('ali:license_ref', undefined, esc(url)) : '') + el('license-p', undefined, esc(p)));
  }
  return el('permissions', undefined, inner);
}

function keywords(a: ArticleMetadata): string {
  let out = a.keywords.length ? el('kwd-group', { 'kwd-group-type': 'author' }, a.keywords.map((k) => el('kwd', undefined, esc(k))).join('')) : '';
  for (const [lang, t] of Object.entries(a.translations)) {
    if (t.keywords?.length) out += el('kwd-group', { 'kwd-group-type': 'author', 'xml:lang': lang }, t.keywords.map((k) => el('kwd', undefined, esc(k))).join(''));
  }
  return out;
}

/** `funding-group`: one `award-group` per award, its funder with the
 *  Funder Registry DOI or ROR id it names (JATS4R). */
function funding(ctx: JatsContext, a: ArticleMetadata): string {
  if (!a.funding.length) return '';
  const groups = a.funding.map((f, i) => {
    const fid = f.funderId?.trim();
    const idType = fid ? (/ror\.org/.test(fid) ? 'ror' : /^(https?:\/\/(dx\.)?doi\.org\/)?10\./.test(fid) ? 'doi' : 'other') : undefined;
    const source = el('funding-source', undefined, el('institution-wrap', undefined,
      el('institution', undefined, esc(f.funder)) + (fid ? el('institution-id', { 'institution-id-type': idType, vocab: idType === 'doi' ? 'open-funder-registry' : undefined }, esc(fid)) : '')));
    const recipients = (f.recipients ?? []).map((r) => {
      const n = Number(r);
      const author = Number.isInteger(n) && n >= 1 ? a.authors[n - 1] : a.authors.find((x) => x.orcid === r || x.email === r || x.name.family === r);
      if (!author) return '';
      return el('principal-award-recipient', undefined, author.collab ? esc(author.collab) : el('name', undefined, textEl('surname', author.name.family) + textEl('given-names', author.name.given)));
    }).join('');
    return el('award-group', { id: ctx.ids.fresh(`award${i + 1}`) }, source + textEl('award-id', f.award) + recipients);
  });
  return el('funding-group', undefined, groups.join(''));
}

function abstracts(ctx: JatsContext, a: ArticleMetadata, parts: FrontParts): string {
  let out = parts.abstract !== undefined ? el('abstract', undefined, parts.abstract) : a.abstract ? el('abstract', undefined, el('p', undefined, esc(a.abstract))) : '';
  if (!out && ctx.settings.tagSet === 'authoring') {
    ctx.warn('missingAbstract', 'The Article Authoring tag set requires an abstract: write a :::abstract block or article.abstract');
    out = el('abstract', undefined, el('p'));
  }
  if (ctx.settings.tagSet === 'authoring') return out;
  const done = new Set<string>();
  for (const t of parts.transAbstracts) {
    done.add(t.lang);
    out += el('trans-abstract', { 'xml:lang': t.lang }, t.xml);
  }
  for (const [lang, t] of Object.entries(a.translations)) {
    if (t.abstract && !done.has(lang)) out += el('trans-abstract', { 'xml:lang': lang }, el('p', undefined, esc(t.abstract)));
  }
  return out;
}

/** The whole `front`. */
export function frontXml(ctx: JatsContext, a: ArticleMetadata, parts: FrontParts): string {
  const authoring = ctx.settings.tagSet === 'authoring';
  const equalNote = a.authors.some((x) => x.equalContrib) && !authoring ? ctx.ids.fresh('equal-contrib') : undefined;
  if (authoring) {
    const meta = titleGroup(ctx, a, parts) + (contribGroup(ctx, a, undefined) || el('contrib-group', undefined, el('contrib', undefined, el('collab', undefined, 'Anonymous'))))
      + permissions(a) + abstracts(ctx, a, parts) + keywords(a) + funding(ctx, a);
    return el('front', undefined, el('article-meta', undefined, meta));
  }
  let meta = (a.doi ? el('article-id', { 'pub-id-type': 'doi' }, esc(a.doi)) : '') + (a.publisherId ? el('article-id', { 'pub-id-type': 'publisher-id' }, esc(a.publisherId)) : '');
  if (a.subjects.length) meta += el('article-categories', undefined, el('subj-group', { 'subj-group-type': 'heading' }, a.subjects.map((s) => el('subject', undefined, esc(s))).join('')));
  meta += titleGroup(ctx, a, parts) + contribGroup(ctx, a, equalNote) + authorNotes(ctx, a, parts, equalNote) + pubDates(ctx, a);
  meta += textEl('volume', a.volume) + textEl('issue', a.issue);
  if (a.fpage) meta += textEl('fpage', a.fpage) + textEl('lpage', a.lpage);
  else meta += textEl('elocation-id', a.elocation);
  const d = a.dates;
  const history = (d.received ? dateXml('date', d.received, { 'date-type': 'received' }) : '') + (d.revised ? dateXml('date', d.revised, { 'date-type': 'rev-recd' }) : '') + (d.accepted ? dateXml('date', d.accepted, { 'date-type': 'accepted' }) : '');
  if (history) meta += el('history', undefined, history);
  meta += permissions(a) + abstracts(ctx, a, parts) + keywords(a) + funding(ctx, a);
  return el('front', undefined, journalMeta(ctx, a) + el('article-meta', undefined, meta));
}
