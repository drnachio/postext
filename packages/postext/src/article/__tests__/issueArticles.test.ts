import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { resolvePlaceholders, isKnownPlaceholder, isMetadataPlaceholder } from '../../pipeline/pages/placeholders.js';
import { isAllowedPlaceholder } from '../../design/placeholders.js';
import { articlePlaceholderText, articleTranslationText, firstPageNumber, readArticle } from '../index.js';
import { crossrefDeposit } from '../../jats/index.js';
import { country } from '../../jats/front/contribs.js';
import { parseXml, all, text } from '../../jats/checks/dom.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { migrateConfig, pinLegacyArticlePageNumbers } from '../../bundle/configVersion.js';
import { stripPageDefaults } from '../../defaults/index.js';
import type { VDTPage } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';

// #2021: journal articles of one issue — a single page cited as one page,
// translated titles in design texts, page numbers from `article.fpage`,
// one Crossref deposit for the issue, and country names in the article's
// language.

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 5 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const front = (extra = '') => `---
title: Quinoa under salt
article:
  type: research-article
  lang: en
  journal: { title: Journal of Seeds, abbrev: J Seeds }
  volume: 7
  issue: 2
  fpage: 41
  lpage: 41
  doi: 10.5555/seeds.041
  dates: { published: 2026-06-30 }
  translations:
    pt: { title: Quinoa sob sal, abstract: Um resumo., keywords: [quinoa, sal] }
    es-MX: { title: Quinua bajo sal }
${extra}---

# Quinoa under salt

Body text of the note.`;

const metadata = extractFrontmatter(front()).metadata;
const page = { index: 0, pageLabel: '1' } as unknown as VDTPage;

describe('{citation} and {pages} (#2021)', () => {
  it('print one page when the article ends where it starts', () => {
    expect(articlePlaceholderText('citation', metadata)).toBe('J Seeds 7(2): 41');
    expect(articlePlaceholderText('pages', metadata)).toBe('41');
  });
});

describe('translation placeholders (#2021)', () => {
  it('print the title, abstract and keywords of a translation', () => {
    expect(articleTranslationText('translatedTitle.pt', metadata)).toBe('Quinoa sob sal');
    expect(articleTranslationText('translatedAbstract.pt', metadata)).toBe('Um resumo.');
    expect(articleTranslationText('translatedKeywords.pt', metadata)).toBe('quinoa, sal');
    // A tag matched without case, a language alone reading its one region.
    expect(articleTranslationText('translatedTitle.PT', metadata)).toBe('Quinoa sob sal');
    expect(articleTranslationText('translatedTitle.es', metadata)).toBe('Quinua bajo sal');
    expect(articleTranslationText('translatedTitle.fr', metadata)).toBe('');
  });

  it('are known in every slot and resolved in running heads, missing when unset', () => {
    expect(isKnownPlaceholder('translatedTitle.pt')).toBe(true);
    expect(isMetadataPlaceholder('translatedAbstract.de')).toBe(true);
    for (const kind of ['header', 'footer', 'heading', 'part', 'composed'] as const) expect(isAllowedPlaceholder('translatedTitle.pt', kind)).toBe(true);
    const ctx = { page, allPages: [page], metadata, chapterTitleByPageIndex: [] };
    expect(resolvePlaceholders('{title} / {translatedTitle.pt}', ctx)).toMatchObject({ text: 'Quinoa under salt / Quinoa sob sal', unknownPlaceholders: [] });
    expect(resolvePlaceholders('{translatedTitle.fr}', ctx).missingMetadata).toEqual(['translatedTitle.fr']);
  });

  it('print in a heading design', () => {
    const config: PostextConfig = {
      header: { elements: [] }, footer: { elements: [] },
      headings: { levels: [{ level: 1, advancedDesign: { enabled: true, minHeight: { value: 30, unit: 'mm' }, slot: { elements: [
        { kind: 'text', id: 't', content: '{translatedTitle.pt}', fontSize: { value: 10, unit: 'pt' }, overflow: 'wrap', placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: 'fill', height: 'auto' } } },
      ] } } }] },
    };
    const doc = buildDocument({ markdown: front() }, config, createMeasurementCache());
    const texts = JSON.stringify(doc.pages[0]);
    expect(texts).toContain('Quinoa sob sal');
  });
});

describe('page numbers from article.fpage (#2021)', () => {
  const build = (md: string, config: PostextConfig = {}) => buildDocument({ markdown: md }, { header: { elements: [] }, footer: { elements: [] }, ...config }, createMeasurementCache());

  it('start at the first page the front matter gives', () => {
    expect(build(front()).pages[0]!.pageLabel).toBe('41');
    expect(firstPageNumber({ startAt: 1 }, metadata)).toBe(41);
  });

  it('a startAt other than 1, fromArticle: false, or an fpage that is no number keep startAt', () => {
    expect(build(front(), { page: { pageNumbering: { startAt: 5 } } }).pages[0]!.pageLabel).toBe('5');
    expect(build(front(), { page: { pageNumbering: { fromArticle: false } } }).pages[0]!.pageLabel).toBe('1');
    expect(firstPageNumber({ startAt: 1 }, extractFrontmatter('---\narticle:\n  fpage: e12\n---\n').metadata)).toBe(1);
    expect(firstPageNumber({ startAt: 1 }, {})).toBe(1);
  });

  it('fromArticle: false is kept by strip, and pinned for books stored under 26', () => {
    expect(stripPageDefaults({ pageNumbering: { fromArticle: false } })).toEqual({ pageNumbering: { fromArticle: false } });
    expect(stripPageDefaults({ pageNumbering: { fromArticle: true } })).toBeUndefined();
    const cfg: PostextConfig = { layout: { layoutType: 'single' } };
    expect(migrateConfig(cfg, 25, { content: front() }).page?.pageNumbering?.fromArticle).toBe(false);
    expect(migrateConfig(cfg, 25, { content: '# No article\n' }).page).toBeUndefined();
    const named: PostextConfig = { page: { pageNumbering: { fromArticle: true } } };
    expect(pinLegacyArticlePageNumbers(named)).toBe(named);
  });
});

describe('crossrefDeposit for an issue (#2021)', () => {
  const article = (n: number, extra: Record<string, unknown> = {}) => readArticle({
    article: { type: 'research-article', journal: { title: 'Journal of Seeds' }, volume: '7', issue: '2', fpage: String(n), doi: `10.5555/seeds.${n}`,
      title: `Note ${n}`, dates: { published: `2026-06-${10 + n}` }, ...extra },
  }).article!;
  const OPTS = { depositor: { name: 'Seed Press', email: 'doi@example.org' }, registrant: 'Seed Press', timestamp: '20260630090000' };

  it('writes one journal_issue with a journal_article each, in order', () => {
    const xml = crossrefDeposit([1, 2, 3].map((n) => ({ article: article(n), resourceUrl: `https://example.org/${n}` })), OPTS);
    const root = parseXml(xml);
    expect(all(root, 'journal_issue')).toHaveLength(1);
    expect(all(root, 'journal_article')).toHaveLength(3);
    expect(all(root, 'doi_data').map((d) => text(all(d, 'doi')[0]!))).toEqual(['10.5555/seeds.1', '10.5555/seeds.2', '10.5555/seeds.3']);
    expect(all(root, 'resource').map(text)).toEqual(['https://example.org/1', 'https://example.org/2', 'https://example.org/3']);
    // The issue is dated by its first article out.
    expect(text(all(all(root, 'journal_issue')[0]!, 'day')[0]!)).toBe('11');
  });

  it('writes one article as before, and refuses an article of another issue', () => {
    const one = crossrefDeposit(article(1), { ...OPTS, resourceUrl: 'https://example.org/1' });
    expect(one).toBe(crossrefDeposit([{ article: article(1), resourceUrl: 'https://example.org/1' }], OPTS));
    expect(() => crossrefDeposit([{ article: article(1), resourceUrl: 'a' }, { article: article(2, { issue: '3' }), resourceUrl: 'b' }], OPTS)).toThrow(/issue/);
    expect(() => crossrefDeposit([], OPTS)).toThrow(/no article/);
  });
});

describe('country names in the article language (#2021)', () => {
  it('reads a country named in the article language', () => {
    expect(country('Brasil', 'pt')).toEqual({ name: 'Brasil', code: 'BR' });
    expect(country('Brazil')).toEqual({ name: 'Brazil', code: 'BR' });
    expect(country('Brasil')).toEqual({ name: 'Brasil' });
    expect(country('br', 'pt')).toEqual({ name: 'Brazil', code: 'BR', local: 'Brasil' });
  });
});
