import { describe, expect, it } from 'vitest';
import { extractFrontmatter, readArticle } from 'postext';
import { articleFormFrom, articleFromForm, emptyAffiliation, emptyAuthor, emptyFunding } from './articleForm.js';
import { readArticleForm, writeArticleForm } from './articleEdit.js';
import { articleFieldErrors, doiOk, orcidOk } from './articleValidation.js';
import { setFrontmatterValue, yamlEntry } from './frontmatterYaml.js';

const DOC = `---
title: A study of things
# the running head
chapterStyle: article
article:
  type: research-article
  journal:
    title: Journal of Things
    issn: 1234-5679
    ids: { nlm-ta: J Things }
  volume: 12
  dates:
    received: 2024-01-05
    revised: 2024-02-01
  authors:
    - name: Ana Ruiz
      orcid: https://orcid.org/0000-0002-1825-0097
      affiliations: aff1
      roles: [Conceptualization, Writing - review & editing, Translation]
      equalContrib: true
  affiliations:
    - id: aff1
      institution: Universidad de Prueba
  translations:
    es: { title: Un estudio }
  license: CC-BY-4.0
lang: en
---
# A study of things

Body text: with a colon.
`;

describe('article form round trip', () => {
  it('reads the front matter into the form', () => {
    const { form, error } = readArticleForm(DOC);
    expect(error).toBeUndefined();
    expect(form.journal.title).toBe('Journal of Things');
    expect(form.journal.issnPrint).toBe('1234-5679');
    expect(form.volume).toBe('12');
    expect(form.dates.received).toBe('2024-01-05');
    expect(form.authors[0]).toMatchObject({ given: 'Ana', family: 'Ruiz', affiliations: ['aff1'], roles: ['conceptualization', 'writing-review-editing'], otherRoles: ['Translation'] });
    expect(form.license.choice).toBe('CC-BY-4.0');
  });

  it('writes back without touching the rest of the front matter or the body', () => {
    const { form } = readArticleForm(DOC);
    form.doi = '10.1234/things.5';
    form.authors[0]!.corresponding = true;
    form.authors[0]!.email = 'ana@example.org';
    form.keywords = 'things, stuff';
    form.abstract = 'First line.\n\nSecond: paragraph.';
    form.funding.push({ ...emptyFunding(), funder: 'Agencia Estatal', award: 'PID2020-1' });
    const out = writeArticleForm(DOC, form);
    // Other keys, their comment and the body are as they were.
    expect(out).toContain('title: A study of things\n# the running head\nchapterStyle: article\n');
    expect(out).toContain('lang: en\n---\n# A study of things\n\nBody text: with a colon.\n');
    const parsed = extractFrontmatter(out);
    expect(parsed.error).toBeUndefined();
    const meta = parsed.metadata as Record<string, unknown>;
    expect(meta.chapterStyle).toBe('article');
    const { article, issues } = readArticle(meta);
    // The role that is not CRediT's is kept, and still reported.
    expect(issues.map((i) => i.code)).toEqual(['creditRole']);
    expect(article).toMatchObject({
      doi: '10.1234/things.5', volume: '12', keywords: ['things', 'stuff'], abstract: 'First line.\n\nSecond: paragraph.',
      journal: { title: 'Journal of Things', issn: { print: '1234-5679' }, ids: { 'nlm-ta': 'J Things' } },
      dates: { received: '2024-01-05', revised: '2024-02-01' },
      license: { type: 'CC-BY-4.0', url: 'https://creativecommons.org/licenses/by/4.0/' },
      funding: [{ funder: 'Agencia Estatal', award: 'PID2020-1' }],
      translations: { es: { title: 'Un estudio' } },
    });
    expect(article!.authors[0]).toMatchObject({
      name: { given: 'Ana', family: 'Ruiz' }, orcid: '0000-0002-1825-0097', corresponding: true, email: 'ana@example.org',
      affiliations: ['aff1'], roles: ['conceptualization', 'writing-review-editing'], equalContrib: true,
    });
    // Read again, the form is the same.
    const again = readArticleForm(out).form;
    expect(articleFromForm(again)).toEqual(articleFromForm(readArticleForm(out).form));
    expect(writeArticleForm(out, again)).toBe(out);
  });

  it('keeps the order keys were written in, new ones after them', () => {
    const form = articleFormFrom({ doi: '10.1/x', zeta: 1, title: 'T' });
    form.volume = '3';
    expect(Object.keys(articleFromForm(form))).toEqual(['doi', 'zeta', 'title', 'type', 'volume']);
  });

  it('adds a block to a text without front matter, and an article key to one without it', () => {
    const form = articleFormFrom(undefined);
    form.title = 'New: one';
    form.authors.push({ ...emptyAuthor(), given: 'Li', family: 'Wei', affiliations: ['aff1'] });
    form.affiliations.push({ ...emptyAffiliation('aff1'), institution: 'Uni' });
    const bare = writeArticleForm('# Text\n', form);
    expect(bare.startsWith('---\narticle:\n')).toBe(true);
    expect(bare.endsWith('---\n# Text\n')).toBe(true);
    const read = readArticle(extractFrontmatter(bare).metadata as Record<string, unknown>);
    expect(read.issues).toEqual([]);
    expect(read.article).toMatchObject({ title: 'New: one', authors: [{ name: { given: 'Li', family: 'Wei' }, affiliations: ['aff1'] }] });
    const withOther = writeArticleForm('---\ntitle: X\n\n---\nBody\n', form);
    expect(withOther.startsWith('---\ntitle: X\narticle:\n')).toBe(true);
    expect(withOther).toContain('\n\n---\nBody\n');
  });

  it('replaces an article written with its list at the margin', () => {
    const md = '---\narticle:\n  authors:\n  - name: A B\n- x\nother: 1\n---\n';
    expect(setFrontmatterValue(md, 'article', { title: 'T' })).toBe('---\narticle:\n  title: T\nother: 1\n---\n');
  });

  it('takes the key out, and an emptied block with it', () => {
    expect(setFrontmatterValue('---\narticle:\n  title: T\n---\nBody', 'article', undefined)).toBe('Body');
    expect(setFrontmatterValue('---\na: 1\narticle:\n  title: T\n# note\nb: 2\n---\n', 'article', undefined)).toBe('---\na: 1\n# note\nb: 2\n---\n');
  });

  it('quotes what YAML would read otherwise', () => {
    expect(yamlEntry('a', { orcid: '0000-0002-1825-0097', t: 'yes', c: 'a: b', n: '12', e: '' })).toEqual([
      'a:', "  orcid: '0000-0002-1825-0097'", "  t: 'yes'", "  c: 'a: b'", "  n: '12'", "  e: ''",
    ]);
    expect(yamlEntry('x', [{ a: 1, b: [2] }, 'z'])).toEqual(['x:', '  - a: 1', '    b:', '      - 2', '  - z']);
  });

  it('leaves the text alone when its front matter does not parse', () => {
    expect(readArticleForm('---\narticle: [\n---\n').error).toBeTruthy();
  });
});

describe('article form checks', () => {
  it('checks the ORCID iD check digit and the DOI shape', () => {
    expect(orcidOk('0000-0002-1825-0097')).toBe(true);
    expect(orcidOk('https://orcid.org/0000-0002-1825-0097')).toBe(true);
    expect(orcidOk('0000-0002-1825-0098')).toBe(false);
    expect(orcidOk('')).toBe(true);
    expect(doiOk('10.1234/abc.5')).toBe(true);
    expect(doiOk('https://doi.org/10.1234/abc')).toBe(true);
    expect(doiOk('doi:10.12/x')).toBe(false);
    expect(doiOk('11.1234/abc')).toBe(false);
  });

  it('names each field in error', () => {
    const form = articleFormFrom(undefined);
    form.doi = 'nope';
    form.journal.issnElectronic = '1234-5678';
    form.dates.accepted = '5 May 2024';
    form.authors.push({ ...emptyAuthor(), orcid: '0000-0002-1825-0098', email: 'x@' });
    form.affiliations.push(emptyAffiliation('aff1'), emptyAffiliation('aff1'));
    form.license.choice = 'other';
    form.license.url = 'example.org';
    expect(Object.fromEntries(articleFieldErrors(form))).toEqual({
      doi: 'doi', 'journal.issnElectronic': 'issn', 'dates.accepted': 'date', 'license.url': 'url',
      'authors.0.orcid': 'orcid', 'authors.0.email': 'email', 'affiliations.1.id': 'affiliationId',
    });
  });
});
