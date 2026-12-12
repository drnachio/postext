// The article metadata form's checks (#1964), field by field, as the
// engine reads them (`readArticle`): an ORCID iD's check digit, a DOI's
// shape, an ISSN's check digit, ISO dates, e-mail and ROR addresses, and
// affiliation ids that are given once.

import { bareDoi, bareOrcid, issnChecksumOk, orcidChecksumOk } from 'postext';
import type { ArticleForm } from './articleForm.js';

export type ArticleFieldError = 'orcid' | 'doi' | 'issn' | 'date' | 'email' | 'ror' | 'url' | 'affiliationId' | 'year';

const DOI_RE = /^10\.\d{4,9}\/\S+$/;
const ROR_RE = /^https:\/\/ror\.org\/0[a-z0-9]{6}\d{2}$/;
const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const DATE_RE = /^\d{4}(-\d{2}(-\d{2})?)?$/;

/** An ORCID iD (bare or as an orcid.org address) with its check digit
 *  right; an empty value is not checked. */
export const orcidOk = (v: string): boolean => !v.trim() || orcidChecksumOk(bareOrcid(v));
/** `10.prefix/suffix`, bare, `doi:` or a doi.org address. */
export const doiOk = (v: string): boolean => !v.trim() || DOI_RE.test(bareDoi(v));
export const issnOk = (v: string): boolean => !v.trim() || issnChecksumOk(v.trim().toUpperCase());
export const dateOk = (v: string): boolean => !v.trim() || DATE_RE.test(v.trim());
export const emailOk = (v: string): boolean => !v.trim() || EMAIL_RE.test(v.trim());
export const rorOk = (v: string): boolean => !v.trim() || ROR_RE.test(v.trim());
export const urlOk = (v: string): boolean => !v.trim() || /^https?:\/\/\S+$/i.test(v.trim());

/** Every field in error, by its path in the form (`authors.0.orcid`). */
export function articleFieldErrors(f: ArticleForm): Map<string, ArticleFieldError> {
  const out = new Map<string, ArticleFieldError>();
  const check = (path: string, ok: boolean, code: ArticleFieldError) => { if (!ok) out.set(path, code); };
  check('doi', doiOk(f.doi), 'doi');
  check('journal.issnPrint', issnOk(f.journal.issnPrint), 'issn');
  check('journal.issnElectronic', issnOk(f.journal.issnElectronic), 'issn');
  for (const k of ['received', 'accepted', 'published'] as const) check(`dates.${k}`, dateOk(f.dates[k]), 'date');
  check('license.url', f.license.choice !== 'other' || urlOk(f.license.url), 'url');
  check('copyright.year', !f.copyright.year.trim() || /^\d{4}$/.test(f.copyright.year.trim()), 'year');
  f.authors.forEach((a, i) => {
    check(`authors.${i}.orcid`, orcidOk(a.orcid), 'orcid');
    check(`authors.${i}.email`, emailOk(a.email), 'email');
  });
  const seen = new Set<string>();
  f.affiliations.forEach((r, i) => {
    const id = r.id.trim();
    check(`affiliations.${i}.id`, !!id && !seen.has(id) && !/[\s,;]/.test(id), 'affiliationId');
    seen.add(id);
    check(`affiliations.${i}.ror`, rorOk(r.ror), 'ror');
  });
  return out;
}
