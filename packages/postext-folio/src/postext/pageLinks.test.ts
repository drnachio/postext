import { describe, it, expect, vi } from 'vitest';
import { buildDocument, type PostextConfig, type Resource } from 'postext';
import { resolveFolioPageLink, followFolioPageLink } from './pageLinks.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });

describe('Folio Canvas page links (#1948)', () => {
  it('resolves and follows internal #toc folio links, external header links, and linked figures', () => {
    const logo: Resource = {
      id: 'logo',
      typeId: 'figure',
      kind: 'bitmap',
      altText: 'Brand',
      link: 'https://postext.dev',
      bitmap: { fileId: 'file-logo', format: 'png', width: 40, height: 20 },
      placement: { position: 'here', width: 0.4 },
      createdAt: 0,
      updatedAt: 0,
    };
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(240), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
      header: {
        elements: [
          {
            kind: 'image',
            id: 'hdr-logo',
            resourceId: 'logo',
            placement: { anchor: { to: 'container', edge: 'bottom-left' }, size: { width: pt(24), height: pt(12) } },
          },
        ],
      },
      footer: {
        elements: [
          {
            kind: 'text',
            id: 'folio',
            content: '{pageNumber}',
            fontSize: pt(9),
            link: '#toc',
            placement: { anchor: { to: 'container', edge: 'top' }, size: { width: 'auto', height: 'auto' } },
          },
        ],
      },
    };
    const filler = Array.from({ length: 10 }, (_, i) => `Paragraph ${i + 1} `.repeat(12)).join('\n\n');
    const doc = buildDocument(
      { markdown: `:::toc\n\n# Chapter One {#ch1}\n\n${filler}\n\n# Chapter Two\n\n::resource{id="logo" link="#ch1"}`, resources: [logo] },
      config,
    );
    const lastPage = doc.pages[doc.pages.length - 1]!;
    const inset = Math.max(0, doc.trimOffset);
    const norm = (page: typeof lastPage, bx: number, by: number) => ({
      page: page.index,
      x: (bx - inset) / (page.width - 2 * inset),
      y: (by - inset) / (page.height - 2 * inset),
    });

    // Folio `#toc` resolves to page 0.
    const folioBox = lastPage.footer!.blocks.find((b) => b.elementId === 'folio')!.bbox;
    const folioPt = norm(lastPage, folioBox.x + folioBox.width / 2, folioBox.y + folioBox.height / 2);
    expect(resolveFolioPageLink(doc, folioPt)).toEqual({ kind: 'page', pageIndex: 0 });
    const goToPage = vi.fn();
    expect(followFolioPageLink(doc, folioPt, goToPage)).toBe(true);
    expect(goToPage).toHaveBeenCalledWith(0);

    // Header emblem inherits Resource.link -> external URL.
    const logoBox = lastPage.header!.blocks.find((b) => b.elementId === 'hdr-logo')!.bbox;
    const logoPt = norm(lastPage, logoBox.x + logoBox.width / 2, logoBox.y + logoBox.height / 2);
    expect(resolveFolioPageLink(doc, logoPt)).toEqual({ kind: 'url', href: 'https://postext.dev' });

    // Body figure with per-embed `link="#ch1"` jumps to chapter 1's page.
    const figBlock = doc.blocks.find((b) => b.resourceBlock?.resource.id === 'logo')!;
    const rb = figBlock.resourceBlock!;
    const figPage = doc.pages[figBlock.pageIndex]!;
    const figPt = norm(figPage, figBlock.bbox.x + rb.bodyRect.x + rb.bodyRect.width / 2, figBlock.bbox.y + rb.bodyRect.y + rb.bodyRect.height / 2);
    const ch1Page = doc.anchors!.find((a) => a.id === 'ch1')!.pageIndex;
    expect(resolveFolioPageLink(doc, figPt)).toEqual({ kind: 'page', pageIndex: ch1Page });

    // Empty margin area returns null so page turns stay unaffected.
    expect(resolveFolioPageLink(doc, { page: lastPage.index, x: 0.01, y: 0.5 })).toBeNull();
  });
});
