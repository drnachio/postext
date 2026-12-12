// Reading the `article` key of the front matter (#1964): lenient on shape
// (a name as one string, a single author as an object, a Date from YAML),
// strict on identifiers (ORCID checksum, DOI, ISSN, ROR, ISO dates, CRediT
// roles, affiliation ids), each problem an `ArticleIssue`.

import {
  CREDIT_ROLES, type ArticleAffiliation, type ArticleAuthor, type ArticleFunding, type ArticleIssue,
  type ArticleMetadata, type ArticlePersonName, type CreditRole,
} from './types.js';

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => !!v && typeof v === 'object' && !Array.isArray(v) && !(v instanceof Date);

/** A scalar as trimmed text: numbers and YAML dates included. */
function str(v: unknown): string | undefined {
  if (v instanceof Date) return Number.isNaN(v.getTime()) ? undefined : v.toISOString().slice(0, 10);
  if (typeof v === 'number' || typeof v === 'bigint') return String(v);
  if (typeof v === 'string') { const s = v.trim(); return s || undefined; }
  return undefined;
}

const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : v === undefined || v === null ? [] : [v]);
const strList = (v: unknown): string[] => {
  if (typeof v === 'string') return v.split(/[;,]/).map((s) => s.trim()).filter(Boolean);
  return list(v).map(str).filter((s): s is string => !!s);
};

/** A YAML flag: `true`, or the strings "true"/"yes" a content file writes quoted (the Cookbook lint quotes every value). */
const yes = (v: unknown): boolean => v === true || (typeof v === 'string' && /^(true|yes)$/i.test(v.trim()));

/** ISO 7064 Mod 11-2, the ORCID check digit. */
export function orcidChecksumOk(orcid: string): boolean {
  const digits = orcid.replace(/-/g, '');
  if (!/^\d{15}[\dX]$/.test(digits)) return false;
  let total = 0;
  for (let i = 0; i < 15; i++) total = (total + Number(digits[i])) * 2;
  const result = (12 - (total % 11)) % 11;
  return digits[15] === (result === 10 ? 'X' : String(result));
}

/** The bare ORCID (`0000-0002-1825-0097`) of an id or an orcid.org URL. */
export function bareOrcid(v: string): string {
  return v.trim().replace(/^https?:\/\/(www\.)?orcid\.org\//i, '');
}

/** The bare DOI of `10.…`, `doi:10.…` or a doi.org URL. */
export function bareDoi(v: string): string {
  return v.trim().replace(/^(doi:\s*|https?:\/\/(dx\.)?doi\.org\/)/i, '');
}

const DOI_RE = /^10\.\d{4,9}\/\S+$/;
const ISSN_RE = /^\d{4}-\d{3}[\dX]$/;
const ROR_RE = /^https:\/\/ror\.org\/0[a-z0-9]{6}\d{2}$/;
const DATE_RE = /^\d{4}(-\d{2}(-\d{2})?)?$/;

/** One `@`, something before it, a dotted domain after it, no spaces. */
export function emailShaped(v: string): boolean {
  const at = v.indexOf('@');
  if (at < 1 || at !== v.lastIndexOf('@') || /\s/.test(v)) return false;
  const domain = v.slice(at + 1);
  const dot = domain.lastIndexOf('.');
  return dot > 0 && dot < domain.length - 1;
}

/** An ISSN check digit (mod 11). */
export function issnChecksumOk(issn: string): boolean {
  if (!ISSN_RE.test(issn)) return false;
  const d = issn.replace('-', '');
  let sum = 0;
  for (let i = 0; i < 7; i++) sum += Number(d[i]) * (8 - i);
  const check = (11 - (sum % 11)) % 11;
  return d[7] === (check === 10 ? 'X' : String(check));
}

/** `Ana Ruiz`, `Ruiz, Ana` or `{ given, family }`. */
function personName(v: unknown): ArticlePersonName | undefined {
  if (isObj(v)) {
    const family = str(v.family) ?? str(v.surname) ?? str(v.last);
    const given = str(v.given) ?? str(v['given-names']) ?? str(v.first);
    const literal = str(v.literal);
    if (family) return { family, ...(given ? { given } : {}), ...(str(v.suffix) ? { suffix: str(v.suffix)! } : {}) };
    return literal ? personName(literal) : undefined;
  }
  const s = str(v);
  if (!s) return undefined;
  const comma = s.indexOf(',');
  if (comma > 0) return { family: s.slice(0, comma).trim(), given: s.slice(comma + 1).trim() || undefined };
  const space = s.lastIndexOf(' ');
  return space > 0 ? { given: s.slice(0, space).trim(), family: s.slice(space + 1).trim() } : { family: s };
}

const roleId = (v: string): string => v.trim().toLowerCase().replace(/[\s_&]+/g, '-').replace(/-+/g, '-')
  .replace(/^writing-review-and-editing$/, 'writing-review-editing')
  .replace(/^writing-original-draft-preparation$/, 'writing-original-draft');

export interface ReadArticle {
  /** Null when the front matter has no `article` key. */
  article: ArticleMetadata | null;
  issues: ArticleIssue[];
}

/** The article metadata of a chapter's front matter. `fallback` fills what
 *  `article` leaves out from the plain keys (`title`, `author`, `subtitle`,
 *  `publishDate`, `keywords`, `abstract`/`description`, `doi`/`identifier`). */
export function readArticle(metadata: Readonly<Record<string, unknown>> | undefined): ReadArticle {
  const issues: ArticleIssue[] = [];
  const raw = metadata?.article;
  if (raw === undefined || raw === null || raw === false) return { article: null, issues };
  const a: Obj = isObj(raw) ? raw : {};
  if (!isObj(raw)) issues.push({ code: 'shape', path: 'article', message: 'article must be a map of fields' });
  const issue = (code: ArticleIssue['code'], path: string, value: string | undefined, message: string) =>
    issues.push({ code, path: `article.${path}`, ...(value !== undefined ? { value } : {}), message });

  // Affiliations first: authors refer to them by id.
  const affiliations: ArticleAffiliation[] = [];
  list(a.affiliations).forEach((v, i) => {
    if (typeof v === 'string') { affiliations.push({ id: `aff${i + 1}`, text: v.trim() }); return; }
    if (!isObj(v)) return;
    const id = str(v.id) ?? `aff${i + 1}`;
    const ror = str(v.ror);
    if (ror && !ROR_RE.test(ror)) issue('ror', `affiliations.${i}.ror`, ror, `"${ror}" is not a ROR id (https://ror.org/0xxxxxxNN)`);
    affiliations.push({
      id,
      ...(str(v.institution) ? { institution: str(v.institution)! } : {}),
      ...(str(v.department) ? { department: str(v.department)! } : {}),
      ...(str(v.city) ? { city: str(v.city)! } : {}),
      ...(str(v.country) ? { country: str(v.country)! } : {}),
      ...(ror ? { ror } : {}),
      ...(str(v.text) ? { text: str(v.text)! } : {}),
    });
  });
  const affIds = new Set(affiliations.map((x) => x.id));

  const authors: ArticleAuthor[] = [];
  list(a.authors).forEach((v, i) => {
    const o: Obj = isObj(v) ? v : { name: v };
    const collab = str(o.collab);
    const name = personName(o.name ?? (o.family || o.given ? o : undefined));
    if (!name && !collab) { issue('shape', `authors.${i}`, undefined, 'an author needs a name or collab'); return; }
    let orcid = str(o.orcid);
    if (orcid) {
      orcid = bareOrcid(orcid);
      if (!orcidChecksumOk(orcid)) issue('orcid', `authors.${i}.orcid`, orcid, `"${orcid}" is not a valid ORCID iD (format or check digit)`);
    }
    const email = str(o.email);
    if (email && !emailShaped(email)) issue('email', `authors.${i}.email`, email, `"${email}" is not an e-mail address`);
    const affs = strList(o.affiliations ?? o.affiliation);
    affs.forEach((id) => { if (!affIds.has(id)) issue('affiliationUndeclared', `authors.${i}.affiliations`, id, `affiliation "${id}" is not declared in article.affiliations`); });
    const roles: CreditRole[] = [];
    strList(o.roles ?? o.role).forEach((r) => {
      const id = roleId(r);
      if ((CREDIT_ROLES as readonly string[]).includes(id)) roles.push(id as CreditRole);
      else issue('creditRole', `authors.${i}.roles`, r, `"${r}" is not a CRediT role`);
    });
    authors.push({
      name: name ?? { family: collab! },
      affiliations: affs,
      roles,
      ...(orcid ? { orcid } : {}),
      ...(yes(o.corresponding) ? { corresponding: true } : {}),
      ...(email ? { email } : {}),
      ...(collab ? { collab } : {}),
      ...(yes(o.equalContrib) || yes(o['equal-contrib']) ? { equalContrib: true } : {}),
    });
  });

  const date = (key: string): string | undefined => {
    const d = str(isObj(a.dates) ? a.dates[key] : undefined);
    if (d && !DATE_RE.test(d)) { issue('date', `dates.${key}`, d, `"${d}" is not an ISO date (YYYY-MM-DD)`); return undefined; }
    return d;
  };
  const dates = Object.fromEntries(['received', 'revised', 'accepted', 'published', 'epub']
    .map((k) => [k, date(k)]).filter(([, v]) => v)) as ArticleMetadata['dates'];
  if (!dates.published) { const p = str(metadata?.publishDate); if (p && DATE_RE.test(p)) dates.published = p; }

  let doi = str(a.doi) ?? str(metadata?.doi);
  if (doi) {
    doi = bareDoi(doi);
    if (!DOI_RE.test(doi)) issue('doi', 'doi', doi, `"${doi}" is not a DOI (10.prefix/suffix)`);
  }

  let journal: ArticleMetadata['journal'];
  if (isObj(a.journal) || typeof a.journal === 'string') {
    const j: Obj = isObj(a.journal) ? a.journal : { title: a.journal };
    const issnRaw = j.issn;
    const issn = isObj(issnRaw)
      ? { ...(str(issnRaw.print) ? { print: str(issnRaw.print)! } : {}), ...(str(issnRaw.electronic) ? { electronic: str(issnRaw.electronic)! } : {}) }
      : str(issnRaw) ? { print: str(issnRaw)! } : undefined;
    for (const [k, v] of Object.entries(issn ?? {})) {
      if (!issnChecksumOk(v)) issue('issn', `journal.issn.${k}`, v, `"${v}" is not a valid ISSN (NNNN-NNNC)`);
    }
    journal = {
      title: str(j.title) ?? '',
      ...(str(j.abbrev) ? { abbrev: str(j.abbrev)! } : {}),
      ...(issn && Object.keys(issn).length ? { issn } : {}),
      ...(str(j.publisher) ? { publisher: str(j.publisher)! } : {}),
      ...(isObj(j.ids) ? { ids: Object.fromEntries(Object.entries(j.ids).map(([k, v]) => [k, str(v) ?? '']).filter(([, v]) => v)) } : {}),
    };
    if (!journal.title) issue('shape', 'journal.title', undefined, 'journal needs a title');
  }

  const license = typeof a.license === 'string'
    ? (/^https?:/.test(a.license) ? { url: a.license } : { type: a.license })
    : isObj(a.license) ? {
      ...(str(a.license.type) ? { type: str(a.license.type)! } : {}),
      ...(str(a.license.url) ? { url: str(a.license.url)! } : {}),
      ...(str(a.license.statement) ? { statement: str(a.license.statement)! } : {}),
    } : undefined;
  const lic = license && !license.url && license.type ? { ...license, url: licenseUrl(license.type) } : license;

  const funding: ArticleFunding[] = list(a.funding).flatMap((v) => {
    if (typeof v === 'string') return [{ funder: v.trim() }];
    if (!isObj(v) || !str(v.funder)) return [];
    return [{
      funder: str(v.funder)!,
      ...(str(v.funderId) ? { funderId: str(v.funderId)! } : {}),
      ...(str(v.award) ? { award: str(v.award)! } : {}),
      ...(v.recipients !== undefined ? { recipients: strList(v.recipients) } : {}),
    }];
  });

  const translations: ArticleMetadata['translations'] = {};
  if (isObj(a.translations)) {
    for (const [lang, t] of Object.entries(a.translations)) {
      if (!isObj(t)) continue;
      translations[lang] = {
        ...(str(t.title) ? { title: str(t.title)! } : {}),
        ...(str(t.abstract) ? { abstract: str(t.abstract)! } : {}),
        ...(t.keywords !== undefined ? { keywords: strList(t.keywords) } : {}),
      };
    }
  }

  const copyright = isObj(a.copyright) ? {
    ...(str(a.copyright.holder) ? { holder: str(a.copyright.holder)! } : {}),
    ...(str(a.copyright.year) ? { year: str(a.copyright.year)! } : {}),
    ...(str(a.copyright.statement) ? { statement: str(a.copyright.statement)! } : {}),
  } : typeof a.copyright === 'string' ? { statement: a.copyright.trim() } : undefined;

  const pick = (k: string) => str(a[k]);
  const article: ArticleMetadata = {
    type: pick('type') ?? 'research-article',
    dates,
    keywords: strList(a.keywords ?? metadata?.keywords),
    funding,
    authors,
    affiliations,
    subjects: strList(a.subjects),
    translations,
    ...(pick('title') ?? str(metadata?.title) ? { title: pick('title') ?? str(metadata?.title)! } : {}),
    ...(pick('subtitle') ?? str(metadata?.subtitle) ? { subtitle: pick('subtitle') ?? str(metadata?.subtitle)! } : {}),
    ...(pick('shortTitle') ? { shortTitle: pick('shortTitle')! } : {}),
    ...(journal ? { journal } : {}),
    ...(pick('volume') ? { volume: pick('volume')! } : {}),
    ...(pick('issue') ? { issue: pick('issue')! } : {}),
    ...(pick('fpage') ? { fpage: pick('fpage')! } : {}),
    ...(pick('lpage') ? { lpage: pick('lpage')! } : {}),
    ...(pick('elocation') ? { elocation: pick('elocation')! } : {}),
    ...(doi ? { doi } : {}),
    ...(pick('publisherId') ? { publisherId: pick('publisherId')! } : {}),
    ...(lic && Object.keys(lic).length ? { license: lic } : {}),
    ...(copyright && Object.keys(copyright).length ? { copyright } : {}),
    ...(pick('abstract') ?? str(metadata?.abstract) ?? str(metadata?.description)
      ? { abstract: pick('abstract') ?? str(metadata?.abstract) ?? str(metadata?.description)! } : {}),
    ...(pick('lang') ? { lang: pick('lang')! } : {}),
  };
  // Authors given only as the plain `author` key.
  if (!article.authors.length && metadata?.author !== undefined) {
    for (const n of strList(metadata.author)) {
      const name = personName(n);
      if (name) article.authors.push({ name, affiliations: [], roles: [] });
    }
  }
  return { article, issues };
}

const CC: Record<string, string> = {
  'CC-BY-4.0': 'https://creativecommons.org/licenses/by/4.0/',
  'CC-BY-SA-4.0': 'https://creativecommons.org/licenses/by-sa/4.0/',
  'CC-BY-NC-4.0': 'https://creativecommons.org/licenses/by-nc/4.0/',
  'CC-BY-NC-SA-4.0': 'https://creativecommons.org/licenses/by-nc-sa/4.0/',
  'CC-BY-ND-4.0': 'https://creativecommons.org/licenses/by-nd/4.0/',
  'CC-BY-NC-ND-4.0': 'https://creativecommons.org/licenses/by-nc-nd/4.0/',
  'CC0-1.0': 'https://creativecommons.org/publicdomain/zero/1.0/',
};

/** The canonical URL of a Creative Commons licence id, if it is one. */
export function licenseUrl(type: string): string | undefined {
  return CC[type.trim().toUpperCase().replace(/^CC0$/, 'CC0-1.0')];
}
