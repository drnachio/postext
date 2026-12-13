// The authors (#1964): `contrib-group` with each author's ORCID, name or
// collaboration, CRediT roles (`role vocab="credit"`, JATS4R), e-mail and
// links to affiliations and the correspondence note; `aff` with the
// institution, its ROR id, the city and the country with its ISO code.

import { affiliationNumbers } from '../../article/text.js';
import type { ArticleAffiliation, ArticleAuthor, ArticleMetadata, CreditRole } from '../../article/types.js';
import type { JatsContext } from '../context.js';
import { el, esc, textEl } from '../xml.js';

/** CRediT terms as NISO lists them (https://credit.niso.org). */
export const CREDIT_TERMS: Record<CreditRole, string> = {
  conceptualization: 'Conceptualization', 'data-curation': 'Data curation', 'formal-analysis': 'Formal analysis',
  'funding-acquisition': 'Funding acquisition', investigation: 'Investigation', methodology: 'Methodology',
  'project-administration': 'Project administration', resources: 'Resources', software: 'Software',
  supervision: 'Supervision', validation: 'Validation', visualization: 'Visualization',
  'writing-original-draft': 'Writing – original draft', 'writing-review-editing': 'Writing – review & editing',
};

export function creditRole(role: CreditRole): string {
  return el('role', {
    vocab: 'credit',
    'vocab-identifier': 'https://credit.niso.org/',
    'vocab-term': CREDIT_TERMS[role],
    'vocab-term-identifier': `https://credit.niso.org/contributor-roles/${role}/`,
  }, esc(CREDIT_TERMS[role]));
}

/** The region names of a language, or `undefined` where Intl has none. */
function regionNames(lang: string): Intl.DisplayNames | undefined {
  try { return new Intl.DisplayNames([lang], { type: 'region' }); } catch { return undefined; }
}

/** A country's name and its ISO 3166-1 code, from either: a code gives its
 *  English name (and its name in `lang`, `local`); a name is matched in
 *  English and, when given, in `lang`, the article's language (#2021:
 *  "Brasil" in a Portuguese or Spanish article is BR). */
export function country(value: string, lang?: string): { name: string; code?: string; local?: string } {
  const v = value.trim();
  const names = regionNames('en');
  const own = lang && !/^en\b/i.test(lang) ? regionNames(lang) : undefined;
  if (/^[A-Za-z]{2}$/.test(v)) {
    const code = v.toUpperCase();
    const name = names?.of(code);
    const local = own?.of(code);
    return { name: name && name !== code ? name : code, code, ...(local && local !== code ? { local } : {}) };
  }
  const wanted = v.toLocaleLowerCase();
  for (const table of [names, own]) {
    if (!table) continue;
    for (let a = 65; a <= 90; a++) {
      for (let b = 65; b <= 90; b++) {
        const code = String.fromCharCode(a, b);
        const name = table.of(code);
        if (name && name !== code && name.toLocaleLowerCase() === wanted) return { name: v, code };
      }
    }
  }
  return { name: v };
}

export const personName = (a: ArticleAuthor): string =>
  el('name', undefined, textEl('surname', a.name.family) + textEl('given-names', a.name.given) + textEl('suffix', a.name.suffix));

/** One affiliation as `aff`. SciELO's profile names the parts by
 *  `content-type` (`original`, `orgname`, `orgdiv1`). */
export function affXml(ctx: JatsContext, f: ArticleAffiliation, id: string | undefined, label: string | undefined): string {
  const scielo = ctx.settings.profile === 'scielo';
  const c = f.country ? country(f.country, ctx.article?.lang ?? ctx.lang) : undefined;
  const countryXml = c ? el('country', { country: c.code }, esc(c.name)) : '';
  let inner = label ? el('label', undefined, esc(label)) : '';
  if (scielo) {
    // The line as printed names the country, in the article's language,
    // where the front matter gives its code (#2021).
    const original = f.text ?? [f.department, f.institution, f.city, c ? c.local ?? c.name : undefined].filter(Boolean).join(', ');
    inner += el('institution', { 'content-type': 'original' }, esc(original));
    inner += textEl('institution', f.institution, { 'content-type': 'orgname' });
    inner += textEl('institution', f.department, { 'content-type': 'orgdiv1' });
    if (f.city) inner += el('addr-line', undefined, el('city', undefined, esc(f.city)));
    inner += countryXml;
    return el('aff', { id }, inner);
  }
  if (!f.institution && !f.department && f.text) return el('aff', { id }, inner + esc(f.text) + (countryXml ? `, ${countryXml}` : ''));
  const wrap = (f.ror ? el('institution-id', { 'institution-id-type': 'ror' }, esc(f.ror)) : '')
    + textEl('institution', f.department, { 'content-type': 'dept' })
    + textEl('institution', f.institution);
  const parts = [wrap ? el('institution-wrap', undefined, wrap) : '', f.city ? textEl('city', f.city) : '', countryXml].filter(Boolean);
  return el('aff', { id }, inner + parts.join(', '));
}

/** The author notes' ids: one correspondence note per corresponding author. */
export const correspId = (ctx: JatsContext, i: number): string => ctx.ids.for('corresp', String(i));

/** `contrib-group`, with the affiliations after the authors; in the
 *  Authoring tag set each author holds its own `aff`. */
export function contribGroup(ctx: JatsContext, a: ArticleMetadata, equalNote: string | undefined): string {
  if (!a.authors.length) return '';
  const authoring = ctx.settings.tagSet === 'authoring';
  const nums = affiliationNumbers(a);
  const declared = new Map(a.affiliations.map((f) => [f.id, f]));
  const affId = (id: string) => ctx.ids.for('aff', id);
  const many = nums.size > 1;
  const contribs = a.authors.map((author, i) => {
    let inner = author.orcid ? el('contrib-id', { 'contrib-id-type': 'orcid', authenticated: 'false' }, esc(`https://orcid.org/${author.orcid}`)) : '';
    inner += author.collab ? textEl('collab', author.collab) : personName(author);
    inner += author.roles.map(creditRole).join('');
    const affs = author.affiliations.filter((id) => declared.has(id));
    if (authoring) {
      inner += affs.map((id) => affXml(ctx, declared.get(id)!, undefined, undefined)).join('');
      inner += textEl('email', author.email);
    } else {
      inner += textEl('email', author.email);
      inner += affs.map((id) => el('xref', { 'ref-type': 'aff', rid: affId(id) }, many ? el('sup', undefined, String(nums.get(id) ?? '')) : '')).join('');
      if (author.corresponding) inner += el('xref', { 'ref-type': 'corresp', rid: correspId(ctx, i) }, el('sup', undefined, '*'));
      if (author.equalContrib && equalNote) inner += el('xref', { 'ref-type': 'fn', rid: equalNote }, el('sup', undefined, '†'));
    }
    return el('contrib', {
      'contrib-type': 'author',
      corresp: author.corresponding && !authoring ? 'yes' : undefined,
      'equal-contrib': author.equalContrib && !authoring ? 'yes' : undefined,
    }, inner);
  }).join('');
  const affs = authoring ? '' : [...nums.entries()].sort((x, y) => x[1] - y[1])
    .map(([id, n]) => declared.get(id) ? affXml(ctx, declared.get(id)!, affId(id), many ? String(n) : undefined) : '').join('');
  return el('contrib-group', { 'content-type': 'authors' }, contribs + affs);
}
