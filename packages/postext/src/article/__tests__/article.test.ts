import { describe, expect, it } from 'vitest';
import { readArticle, orcidChecksumOk, issnChecksumOk, authorsText, affiliationsText, citationLine } from '../index.js';

const fm = {
  title: 'Bees in winter',
  article: {
    type: 'research-article',
    journal: { title: 'Journal of Apiculture', abbrev: 'J Apic', issn: { electronic: '2049-3630' } },
    volume: 12, issue: 3, fpage: 181, lpage: 190,
    doi: 'https://doi.org/10.5555/apic.2026.012',
    dates: { received: new Date('2026-03-01'), accepted: '2026-05-02' },
    license: 'CC-BY-4.0',
    keywords: ['bees', 'winter'],
    authors: [
      { name: 'Ana Ruiz', orcid: '0000-0002-1825-0097', affiliations: ['a1'], corresponding: true, roles: ['Conceptualization', 'writing - original draft'] },
      { name: { given: 'Luis', family: 'Pérez' }, affiliations: ['a1', 'a2'], roles: ['software', 'baking'] },
      { name: 'Eva Gil', orcid: '0000-0002-1825-0098', affiliations: ['a9'] },
    ],
    affiliations: [
      { id: 'a1', institution: 'University of Northvale', country: 'ES', ror: 'https://ror.org/02gfys938' },
      { id: 'a2', department: 'Biology', institution: 'Southmoor College', country: 'GB' },
    ],
  },
};

describe('article metadata', () => {
  it('reads the schema, leniently on shape and strictly on identifiers', () => {
    const { article, issues } = readArticle(fm);
    expect(article?.title).toBe('Bees in winter');
    expect(article?.doi).toBe('10.5555/apic.2026.012');
    expect(article?.volume).toBe('12');
    expect(article?.dates).toEqual({ received: '2026-03-01', accepted: '2026-05-02' });
    expect(article?.license?.url).toBe('https://creativecommons.org/licenses/by/4.0/');
    expect(article?.authors[0]!.roles).toEqual(['conceptualization', 'writing-original-draft']);
    expect(issues.map((i) => `${i.code} ${i.path}`)).toEqual([
      'orcid article.authors.2.orcid',
      'affiliationUndeclared article.authors.2.affiliations',
      'creditRole article.authors.1.roles',
    ].sort((a, b) => fmOrder(a) - fmOrder(b)));
  });

  it('checks ORCID and ISSN check digits', () => {
    expect(orcidChecksumOk('0000-0002-1825-0097')).toBe(true);
    expect(orcidChecksumOk('0000-0001-5109-3700')).toBe(true);
    expect(orcidChecksumOk('0000-0002-1694-233X')).toBe(true);
    expect(orcidChecksumOk('0000-0002-1825-0098')).toBe(false);
    expect(issnChecksumOk('2049-3630')).toBe(true);
    expect(issnChecksumOk('0317-8471')).toBe(true);
    expect(issnChecksumOk('2049-3631')).toBe(false);
  });

  it('prints authors with affiliation numbers, and the citation line', () => {
    const { article } = readArticle(fm);
    expect(authorsText(article!)).toBe('Ana Ruiz¹*, Luis Pérez¹,², Eva Gil');
    expect(affiliationsText(article!)).toBe('¹ University of Northvale, ES · ² Biology, Southmoor College, GB');
    expect(citationLine(article!)).toBe('J Apic 12(3): 181–190');
  });

  it('falls back to the plain author key', () => {
    const { article } = readArticle({ author: 'Ana Ruiz; Luis Pérez', article: { doi: '10.1/x' } });
    expect(article?.authors.map((a) => a.name.family)).toEqual(['Ruiz', 'Pérez']);
    expect(readArticle({ title: 'x' }).article).toBeNull();
  });
});

// Issues come out in reading order: authors 1 then 2.
function fmOrder(s: string): number { return s.includes('authors.1') ? 0 : s.includes('orcid') ? 1 : 2; }

describe('articleMetadata warning', () => {
  it('lists each problem of the article key, pointing at the value', async () => {
    const { collectContentWarnings, formatWarning } = await import('../../pipeline/contentWarnings.js');
    const md = '---\narticle:\n  doi: 11.2/x\n  authors:\n    - { name: Ana Ruiz, orcid: 0000-0002-1825-0098 }\n---\n\n# One\n';
    const found = collectContentWarnings(md).filter((w) => w.kind === 'articleMetadata');
    expect(found.map((w) => w.kind === 'articleMetadata' && w.code)).toEqual(['doi', 'orcid']);
    const doi = found.find((w) => w.kind === 'articleMetadata' && w.code === 'doi')!;
    expect(md.slice(doi.sourceStart, doi.sourceEnd)).toBe('11.2/x');
    expect(formatWarning(doi)).toContain('article.doi');
    expect(collectContentWarnings('# One\n').some((w) => w.kind === 'articleMetadata')).toBe(false);
  });
});
