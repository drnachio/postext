import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { resolvePlaceholders, isMetadataPlaceholder, metadataPlaceholderText, isKnownPlaceholder } from '../../pipeline/pages/placeholders.js';
import { allowedPlaceholdersFor, isAllowedPlaceholder, resolveDesignPlaceholders } from '../../design/placeholders.js';
import { ARTICLE_PLACEHOLDER_NAMES, articleDateText, articlePlaceholderText } from '../index.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import type { VDTPage } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';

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

const FRONT = `---
title: Bees in winter
article:
  type: research-article
  journal: { title: Journal of Apiculture, abbrev: J Apic, issn: { electronic: 2049-3630 } }
  volume: 12
  issue: 3
  fpage: 181
  lpage: 190
  doi: 10.5555/apic.2026.012
  dates: { received: 2026-03-01, accepted: 2026-05-02, published: 2026-06 }
  license: { type: CC-BY-4.0, statement: "© 2026 The authors. CC BY 4.0." }
  keywords: [bees, winter]
  authors:
    - { name: Ana Ruiz, affiliations: [a1], corresponding: true, email: ana@example.org }
    - { name: Luis Pérez, affiliations: [a1, a2] }
  affiliations:
    - { id: a1, institution: University of Northvale, country: ES }
    - { id: a2, department: Biology, institution: Southmoor College, country: GB }
---

# One

Body.`;

const metadata = extractFrontmatter(FRONT).metadata;
const page = { index: 0, pageLabel: '1' } as unknown as VDTPage;

describe('article placeholders', () => {
  it('print the article metadata', () => {
    const at = (n: (typeof ARTICLE_PLACEHOLDER_NAMES)[number], locale?: string) => articlePlaceholderText(n, metadata, locale);
    expect(at('authors')).toBe('Ana Ruiz¹*, Luis Pérez¹,²');
    expect(at('affiliations')).toBe('¹ University of Northvale, ES · ² Biology, Southmoor College, GB');
    expect(at('correspondence')).toBe('Ana Ruiz, ana@example.org');
    expect(at('doi')).toBe('10.5555/apic.2026.012');
    expect(at('doiUrl')).toBe('https://doi.org/10.5555/apic.2026.012');
    expect(at('journal')).toBe('Journal of Apiculture');
    expect(at('journalAbbrev')).toBe('J Apic');
    expect([at('volume'), at('issue'), at('pages')]).toEqual(['12', '3', '181–190']);
    expect(at('citation')).toBe('J Apic 12(3): 181–190');
    expect(at('received')).toBe('2026-03-01');
    expect(at('received', 'en')).toBe('March 1, 2026');
    expect(at('accepted', 'es')).toBe('2 de mayo de 2026');
    expect(at('published', 'en')).toBe('June 2026');
    expect(at('license')).toBe('© 2026 The authors. CC BY 4.0.');
    expect(at('keywords')).toBe('bees, winter');
    expect(at('articleType')).toBe('research-article');
  });

  it('a year alone prints as written', () => {
    expect(articleDateText('2026', 'en')).toBe('2026');
  });

  it('are known in every design slot and count as metadata', () => {
    for (const name of ARTICLE_PLACEHOLDER_NAMES) {
      expect(isKnownPlaceholder(name)).toBe(true);
      expect(isMetadataPlaceholder(name)).toBe(true);
      for (const kind of ['header', 'footer', 'heading', 'part', 'composed'] as const) expect(isAllowedPlaceholder(name, kind)).toBe(true);
    }
    expect(allowedPlaceholdersFor('composed').has('doi')).toBe(true);
  });

  it('report a value the article leaves out as missing metadata', () => {
    const ctx = { page, allPages: [page], metadata: { article: { doi: '10.1/x' } }, chapterTitleByPageIndex: [] };
    const r = resolvePlaceholders('{doi} {volume} {authors}', ctx);
    expect(r.text).toBe('10.1/x  ');
    expect(r.missingMetadata).toEqual(['volume', 'authors']);
    expect(r.unknownPlaceholders).toEqual([]);
    expect(metadataPlaceholderText('volume', ctx.metadata)).toBe('');
    expect(metadataPlaceholderText('title', { title: 'T' })).toBe('T');
    expect(metadataPlaceholderText('chapterTitle', {})).toBeUndefined();
  });

  it('resolve in heading designs, dates in the heading locale', () => {
    const r = resolveDesignPlaceholders('{titleText} · {received}', {
      kind: 'heading', page, allPages: [page], metadata, chapterTitleByPageIndex: [],
      heading: { titleText: 'One', formattedNumber: '', locale: 'es' },
    });
    expect(r.text).toBe('One · 1 de marzo de 2026');
  });

  it('print in a running head of a laid-out document', () => {
    const pt = (value: number) => ({ value, unit: 'pt' as const });
    const config: PostextConfig = {
      locale: 'en',
      page: { width: pt(520), height: pt(240), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
      header: {
        elements: [{
          kind: 'text', id: 'meta', content: '{citation} | {doiUrl} | {received}', fontSize: pt(8), overflow: 'ellipsis-end',
          placement: { anchor: { to: 'container', edge: 'bottom-left' }, size: { width: 'auto', height: 'auto' } },
        }],
      },
    };
    const doc = buildDocument({ markdown: FRONT }, config);
    const block = doc.pages[0]!.header?.blocks[0] as { lines?: Array<{ text: string }> } | undefined;
    expect((block?.lines ?? []).map((l) => l.text).join(' ')).toBe('J Apic 12(3): 181–190 | https://doi.org/10.5555/apic.2026.012 | March 1, 2026');
  });
});
