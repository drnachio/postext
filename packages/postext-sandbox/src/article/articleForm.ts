// The article metadata form (#1964): the `article` key of a chapter's
// front matter as the fields the form edits, and back. What the form does
// not edit (translations, subjects, an author's suffix, a journal's ids…)
// rides along untouched in each part's `rest`, and the keys keep the order
// they were written in.

import { CREDIT_ROLES, licenseUrl, type CreditRole } from 'postext';

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => !!v && typeof v === 'object' && !Array.isArray(v) && !(v instanceof Date);

/** A scalar as text: numbers and YAML dates included. */
export function scalarText(v: unknown): string {
  if (v instanceof Date) return Number.isNaN(v.getTime()) ? '' : v.toISOString().slice(0, 10);
  if (typeof v === 'number' || typeof v === 'bigint') return String(v);
  return typeof v === 'string' ? v.trim() : '';
}
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : v === undefined || v === null ? [] : [v]);
const strList = (v: unknown): string[] =>
  typeof v === 'string' ? v.split(/[;,]/).map((s) => s.trim()).filter(Boolean) : list(v).map(scalarText).filter(Boolean);
const without = (o: Obj, keys: readonly string[]): Obj => Object.fromEntries(Object.entries(o).filter(([k]) => !keys.includes(k)));

/** The Creative Commons licences the picker offers, by SPDX id. */
export const LICENSE_IDS = ['CC-BY-4.0', 'CC-BY-SA-4.0', 'CC-BY-NC-4.0', 'CC-BY-NC-SA-4.0', 'CC-BY-ND-4.0', 'CC-BY-NC-ND-4.0', 'CC0-1.0'] as const;
export type LicenseChoice = '' | (typeof LICENSE_IDS)[number] | 'other';

/** JATS `@article-type` values the type picker offers (a type written
 *  otherwise is kept and shown as it is). */
export const ARTICLE_TYPES = [
  'research-article', 'review-article', 'brief-report', 'case-report', 'editorial', 'letter', 'correction', 'book-review',
] as const;

let nextKey = 1;
const freshKey = (): string => `row${nextKey++}`;

export interface AuthorRow {
  key: string;
  given: string;
  family: string;
  orcid: string;
  email: string;
  corresponding: boolean;
  affiliations: string[];
  roles: CreditRole[];
  /** Roles written that are not CRediT's: kept as they were. */
  otherRoles: string[];
  /** The author's other keys (collab, equalContrib…). */
  rest: Obj;
  /** The name's other keys (suffix). */
  nameRest: Obj;
}

export interface AffiliationRow {
  key: string;
  id: string;
  department: string;
  institution: string;
  city: string;
  country: string;
  ror: string;
  rest: Obj;
}

export interface FundingRow {
  key: string;
  funder: string;
  funderId: string;
  award: string;
  rest: Obj;
}

export interface ArticleForm {
  type: string;
  title: string;
  shortTitle: string;
  journal: { title: string; abbrev: string; issnPrint: string; issnElectronic: string; publisher: string; rest: Obj };
  volume: string;
  issue: string;
  fpage: string;
  lpage: string;
  elocation: string;
  doi: string;
  dates: { received: string; accepted: string; published: string; rest: Obj };
  license: { choice: LicenseChoice; url: string; rest: Obj };
  copyright: { holder: string; year: string; rest: Obj };
  /** Comma separated. */
  keywords: string;
  abstract: string;
  authors: AuthorRow[];
  affiliations: AffiliationRow[];
  funding: FundingRow[];
  /** The article's keys the form does not edit. */
  rest: Obj;
  /** The order the keys were written in. */
  order: string[];
}

const MANAGED = [
  'type', 'title', 'shortTitle', 'journal', 'volume', 'issue', 'fpage', 'lpage', 'elocation', 'doi', 'dates',
  'license', 'copyright', 'keywords', 'abstract', 'authors', 'affiliations', 'funding',
] as const;

export function emptyAuthor(): AuthorRow {
  return { key: freshKey(), given: '', family: '', orcid: '', email: '', corresponding: false, affiliations: [], roles: [], otherRoles: [], rest: {}, nameRest: {} };
}
export function emptyAffiliation(id: string): AffiliationRow {
  return { key: freshKey(), id, department: '', institution: '', city: '', country: '', ror: '', rest: {} };
}
export function emptyFunding(): FundingRow {
  return { key: freshKey(), funder: '', funderId: '', award: '', rest: {} };
}

/** A fresh affiliation id not taken by `rows`. */
export function nextAffiliationId(rows: readonly AffiliationRow[]): string {
  const taken = new Set(rows.map((r) => r.id));
  let n = rows.length + 1;
  while (taken.has(`aff${n}`)) n++;
  return `aff${n}`;
}

const roleId = (v: string): string => v.trim().toLowerCase().replace(/[\s_&]+/g, '-').replace(/-+/g, '-')
  .replace(/^writing-review-and-editing$/, 'writing-review-editing')
  .replace(/^writing-original-draft-preparation$/, 'writing-original-draft');

function readName(o: Obj): { given: string; family: string; nameRest: Obj } {
  const n = o.name ?? (o.family !== undefined || o.given !== undefined ? { given: o.given, family: o.family } : undefined);
  if (isObj(n)) {
    return {
      given: scalarText(n.given ?? n['given-names'] ?? n.first),
      family: scalarText(n.family ?? n.surname ?? n.last ?? n.literal),
      nameRest: without(n, ['given', 'given-names', 'first', 'family', 'surname', 'last', 'literal']),
    };
  }
  const s = scalarText(n);
  const comma = s.indexOf(',');
  if (comma > 0) return { family: s.slice(0, comma).trim(), given: s.slice(comma + 1).trim(), nameRest: {} };
  const space = s.lastIndexOf(' ');
  return space > 0 ? { given: s.slice(0, space).trim(), family: s.slice(space + 1).trim(), nameRest: {} } : { given: '', family: s, nameRest: {} };
}

function readLicense(v: unknown): ArticleForm['license'] {
  const o: Obj = typeof v === 'string' ? (/^https?:/i.test(v.trim()) ? { url: v.trim() } : { type: v.trim() }) : isObj(v) ? v : {};
  const type = scalarText(o.type);
  const url = scalarText(o.url);
  const known = LICENSE_IDS.find((id) => (type && licenseUrl(type) === licenseUrl(id)) || (!type && url && licenseUrl(id) === url.replace(/^http:/, 'https:')));
  if (known) return { choice: known, url: '', rest: without(o, ['type', 'url']) };
  if (!type && !url) return { choice: '', url: '', rest: without(o, ['type', 'url']) };
  // Another licence: its URL edited here, its type kept.
  return { choice: 'other', url, rest: without(o, ['url']) };
}

/** The form for the front matter's `article` value (`undefined` when the
 *  chapter has none: an empty form). */
export function articleFormFrom(raw: unknown): ArticleForm {
  const a: Obj = isObj(raw) ? raw : {};
  const j: Obj = isObj(a.journal) ? a.journal : typeof a.journal === 'string' ? { title: a.journal } : {};
  const issn = j.issn;
  const issnObj: Obj = isObj(issn) ? issn : scalarText(issn) ? { print: issn } : {};
  const d: Obj = isObj(a.dates) ? a.dates : {};
  const c: Obj = isObj(a.copyright) ? a.copyright : typeof a.copyright === 'string' ? { statement: a.copyright } : {};
  const affiliations: AffiliationRow[] = list(a.affiliations).map((v, i) => {
    const o: Obj = isObj(v) ? v : { text: v };
    return {
      key: freshKey(), id: scalarText(o.id) || `aff${i + 1}`,
      department: scalarText(o.department), institution: scalarText(o.institution), city: scalarText(o.city),
      country: scalarText(o.country), ror: scalarText(o.ror),
      rest: without(o, ['id', 'department', 'institution', 'city', 'country', 'ror']),
    };
  });
  const authors: AuthorRow[] = list(a.authors).map((v) => {
    const o: Obj = isObj(v) ? v : { name: v };
    const name = readName(o);
    const written = strList(o.roles ?? o.role);
    const isCredit = (r: string): boolean => (CREDIT_ROLES as readonly string[]).includes(roleId(r));
    const roles = written.filter(isCredit).map((r) => roleId(r) as CreditRole);
    const otherRoles = written.filter((r) => !isCredit(r));
    return {
      key: freshKey(), given: name.given, family: name.family, nameRest: name.nameRest,
      orcid: scalarText(o.orcid), email: scalarText(o.email), corresponding: o.corresponding === true,
      affiliations: strList(o.affiliations ?? o.affiliation), roles, otherRoles,
      rest: without(o, ['name', 'given', 'family', 'orcid', 'email', 'corresponding', 'affiliations', 'affiliation', 'roles', 'role']),
    };
  });
  const funding: FundingRow[] = list(a.funding).map((v) => {
    const o: Obj = isObj(v) ? v : { funder: v };
    return { key: freshKey(), funder: scalarText(o.funder), funderId: scalarText(o.funderId), award: scalarText(o.award), rest: without(o, ['funder', 'funderId', 'award']) };
  });
  return {
    type: scalarText(a.type) || 'research-article',
    title: scalarText(a.title),
    shortTitle: scalarText(a.shortTitle),
    journal: {
      title: scalarText(j.title), abbrev: scalarText(j.abbrev), publisher: scalarText(j.publisher),
      issnPrint: scalarText(issnObj.print), issnElectronic: scalarText(issnObj.electronic),
      rest: without(j, ['title', 'abbrev', 'issn', 'publisher']),
    },
    volume: scalarText(a.volume), issue: scalarText(a.issue), fpage: scalarText(a.fpage), lpage: scalarText(a.lpage),
    elocation: scalarText(a.elocation), doi: scalarText(a.doi),
    dates: { received: scalarText(d.received), accepted: scalarText(d.accepted), published: scalarText(d.published), rest: without(d, ['received', 'accepted', 'published']) },
    license: readLicense(a.license),
    copyright: { holder: scalarText(c.holder), year: scalarText(c.year), rest: without(c, ['holder', 'year']) },
    keywords: strList(a.keywords).join(', '),
    abstract: typeof a.abstract === 'string' ? a.abstract.replace(/\s+$/, '') : scalarText(a.abstract),
    authors,
    affiliations,
    funding,
    rest: without(a, MANAGED),
    order: Object.keys(a),
  };
}

/** `entries` as an object without its empty values. */
function compact(entries: readonly (readonly [string, unknown])[]): Obj | undefined {
  const out: Obj = {};
  for (const [k, v] of entries) {
    if (v === undefined || v === '' || v === false) continue;
    if (Array.isArray(v) && v.length === 0) continue;
    if (isObj(v) && Object.keys(v).length === 0) continue;
    out[k] = v;
  }
  return Object.keys(out).length > 0 ? out : undefined;
}
const t = (s: string): string => s.trim();

/** The `article` value the form writes: empty fields left out, the keys
 *  in the order they were read, the new ones after them. */
export function articleFromForm(f: ArticleForm): Obj {
  const issn = compact([['print', t(f.journal.issnPrint)], ['electronic', t(f.journal.issnElectronic)]]);
  const journal = compact([['title', t(f.journal.title)], ['abbrev', t(f.journal.abbrev)], ['issn', issn], ['publisher', t(f.journal.publisher)], ...Object.entries(f.journal.rest)]);
  const license = f.license.choice === 'other'
    ? compact([...Object.entries(f.license.rest), ['url', t(f.license.url)]])
    : f.license.choice
      ? compact([['type', f.license.choice], ['url', licenseUrl(f.license.choice)], ...Object.entries(f.license.rest)])
      : compact(Object.entries(f.license.rest));
  const managed: Obj = {
    type: t(f.type) || 'research-article',
    title: t(f.title),
    shortTitle: t(f.shortTitle),
    journal,
    volume: t(f.volume), issue: t(f.issue), fpage: t(f.fpage), lpage: t(f.lpage), elocation: t(f.elocation),
    doi: t(f.doi),
    dates: compact([['received', t(f.dates.received)], ['accepted', t(f.dates.accepted)], ['published', t(f.dates.published)], ...Object.entries(f.dates.rest)]),
    license,
    copyright: compact([['holder', t(f.copyright.holder)], ['year', t(f.copyright.year)], ...Object.entries(f.copyright.rest)]),
    keywords: f.keywords.split(/[;,]/).map((k) => k.trim()).filter(Boolean),
    abstract: f.abstract.trim(),
    authors: f.authors.map((a) => compact([
      ['name', compact([['given', t(a.given)], ['family', t(a.family)], ...Object.entries(a.nameRest)])],
      ['orcid', t(a.orcid)],
      ['email', t(a.email)],
      ['corresponding', a.corresponding],
      ['affiliations', a.affiliations],
      ['roles', [...a.roles, ...a.otherRoles]],
      ...Object.entries(a.rest),
    ])).filter((a): a is Obj => !!a),
    affiliations: f.affiliations.map((r) => compact([
      ['id', t(r.id)], ['department', t(r.department)], ['institution', t(r.institution)], ['city', t(r.city)],
      ['country', t(r.country)], ['ror', t(r.ror)], ...Object.entries(r.rest),
    ])).filter((r): r is Obj => !!r),
    funding: f.funding.map((r) => compact([['funder', t(r.funder)], ['funderId', t(r.funderId)], ['award', t(r.award)], ...Object.entries(r.rest)]))
      .filter((r): r is Obj => !!r),
  };
  const out: Obj = {};
  const put = (k: string) => {
    if (k in out) return;
    if ((MANAGED as readonly string[]).includes(k)) {
      const v = compact([[k, managed[k]]]);
      if (v) out[k] = v[k];
    } else if (k in f.rest) {
      out[k] = f.rest[k];
    }
  };
  for (const k of f.order) put(k);
  for (const k of MANAGED) put(k);
  for (const k of Object.keys(f.rest)) put(k);
  return out;
}
