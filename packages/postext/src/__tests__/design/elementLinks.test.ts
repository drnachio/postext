import { describe, it, expect } from 'vitest';
import { buildDocument, renderToHtml, collectConfigWarnings } from '../../index.js';
import { linkTargetAtPixel, findLinkLocation } from '../../geometry/index.js';
import type { PostextConfig, Resource } from '../../index.js';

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

const logoResource = (link?: string): Resource => ({
  id: 'logo',
  typeId: 'figure',
  kind: 'bitmap',
  altText: 'Publisher logo',
  ...(link ? { link } : {}),
  bitmap: { fileId: 'file-logo', format: 'png', width: 120, height: 60 },
  placement: { position: 'here' },
  createdAt: 0,
  updatedAt: 0,
});

const filler = (n: number) =>
  Array.from({ length: n }, (_, i) => `Paragraph ${i} with enough words to fill the page and push the next chapter onto another sheet.`).join('\n\n');

describe('clickable links on design elements, folios, and images (#1948)', () => {
  it('links folio page numbers to built-in #toc and header elements to external URLs in VDT, HTML, and hit-testing', () => {
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(260), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
      header: {
        elements: [
          {
            kind: 'image',
            id: 'brand-logo',
            resourceId: 'logo',
            placement: { anchor: { to: 'container', edge: 'bottom-left' }, size: { width: pt(30), height: pt(15) } },
          },
          {
            kind: 'text',
            id: 'site',
            content: '{title}',
            fontSize: pt(8),
            link: 'https://postext.dev',
            placement: { anchor: { to: 'container', edge: 'bottom-right' }, size: { width: 'auto', height: 'auto' } },
          },
          {
            kind: 'box',
            id: 'badge',
            link: '#sec-two',
            style: { backgroundColor: { hex: '#eeeeee', model: 'hex' } },
            placement: { anchor: { to: 'container', edge: 'bottom' }, size: { width: pt(20), height: pt(10) } },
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
    const markdown = `:::toc\n\n# Chapter One\n\n${filler(8)}\n\n# Chapter Two {#sec-two}\n\n${filler(4)}`;
    const doc = buildDocument(
      { markdown, metadata: { title: 'Postext Manual' }, resources: [logoResource('https://example.org/brand')] },
      config,
    );
    expect(doc.pages.length).toBeGreaterThanOrEqual(2);
    // Built-in `#toc` anchor exists and points to page 0.
    const tocAnchor = doc.anchors?.find((a) => a.id === 'toc');
    expect(tocAnchor).toBeDefined();
    expect(tocAnchor!.pageIndex).toBe(0);

    // Every page's footer folio carries `#toc`, header text carries external URL,
    // header image inherits Resource.link, and header box carries `#sec-two`.
    for (const page of doc.pages) {
      const folio = page.footer?.blocks.find((b) => b.elementId === 'folio');
      expect(folio?.href).toBe('#toc');
      const site = page.header?.blocks.find((b) => b.elementId === 'site');
      expect(site?.href).toBe('https://postext.dev');
      const img = page.header?.blocks.find((b) => b.elementId === 'brand-logo');
      expect(img?.href).toBe('https://example.org/brand');
      const badge = page.header?.blocks.find((b) => b.elementId === 'badge');
      expect(badge?.href).toBe('#sec-two');
    }

    // HTML wraps design elements with anchors, pointer cursor, accessible names
    // for decorative elements, and resolves `#toc` to `#pt-a-toc`.
    const html = renderToHtml(doc, { resourceImageUrl: (id) => `https://cdn.example/${id}.png` });
    expect(html).toContain('id="pt-a-toc"');
    expect(html).toContain('<a class="pt-design-link" href="#pt-a-toc" style="color:inherit;text-decoration:none;cursor:pointer;">');
    expect(html).toContain('<a class="pt-design-link" href="https://postext.dev" rel="noopener noreferrer" style="color:inherit;text-decoration:none;cursor:pointer;">');
    expect(html).toContain('<a class="pt-design-link" href="https://example.org/brand" rel="noopener noreferrer" aria-label="https://example.org/brand" style="color:inherit;text-decoration:none;cursor:pointer;">');
    expect(html).toContain('<a class="pt-design-link" href="#pt-a-sec-two" aria-label="#sec-two" style="color:inherit;text-decoration:none;cursor:pointer;">');

    // Interactive hit-testing finds the folio link and resolves its location to page 0.
    const lastPage = doc.pages[doc.pages.length - 1]!;
    const folioBox = lastPage.footer!.blocks.find((b) => b.elementId === 'folio')!.bbox;
    const hit = linkTargetAtPixel(doc, lastPage.index, folioBox.x + folioBox.width / 2, folioBox.y + folioBox.height / 2);
    expect(hit).toEqual({ kind: 'anchor', id: 'toc' });
    expect(findLinkLocation(doc, hit!)?.pageIndex).toBe(0);

    const siteBox = lastPage.header!.blocks.find((b) => b.elementId === 'site')!.bbox;
    expect(linkTargetAtPixel(doc, lastPage.index, siteBox.x + siteBox.width / 2, siteBox.y + siteBox.height / 2))
      .toEqual({ kind: 'url', href: 'https://postext.dev' });
  });

  it('prefers an explicit {#toc} heading anchor over the implicit :::toc anchor', () => {
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(260), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
    };
    const doc = buildDocument({ markdown: `# Contents {#toc}\n\n:::toc\n\n# Chapter 1\n\nBody.` }, config);
    const tocs = (doc.anchors ?? []).filter((a) => a.id === 'toc');
    expect(tocs).toHaveLength(1);
    expect(tocs[0]!.kind).toBe('heading');
  });

  it('supports placeholders in design element link templates and DesignImageElement overriding Resource.link', () => {
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(260), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
      header: {
        elements: [
          {
            kind: 'text',
            id: 'source-link',
            content: 'Source',
            fontSize: pt(8),
            link: '{attr.sourceUrl}',
            placement: { anchor: { to: 'container', edge: 'bottom-left' }, size: { width: 'auto', height: 'auto' } },
          },
          {
            kind: 'image',
            id: 'brand',
            resourceId: 'logo',
            link: 'https://override.example',
            placement: { anchor: { to: 'container', edge: 'bottom-right' }, size: { width: pt(20), height: pt(10) } },
          },
        ],
      },
    };
    const doc = buildDocument(
      { markdown: '# Chapter {sourceUrl="https://example.org/ch1"}\n\nHello.', resources: [logoResource('https://example.org/default')] },
      config,
    );
    expect(doc.pages[0]!.header!.blocks.find((b) => b.elementId === 'source-link')?.href).toBe('https://example.org/ch1');
    expect(doc.pages[0]!.header!.blocks.find((b) => b.elementId === 'brand')?.href).toBe('https://override.example');
  });

  it('links bitmap/SVG resources via Resource.link, ::resource{id link}, :::figure{resource link}, and table cells', () => {
    const resA = logoResource('https://example.org/resource-a');
    const resB: Resource = {
      ...logoResource(),
      id: 'photo-b',
      bitmap: { fileId: 'file-b', format: 'png', width: 100, height: 50 },
    };
    const resTable: Resource = {
      id: 'tbl',
      typeId: 'table',
      kind: 'table',
      placement: { position: 'here' },
      table: {
        model: {
          rows: [[{ content: 'Logo', image: { resourceId: 'logo', width: 0.5 } }]],
        },
      },
      createdAt: 0,
      updatedAt: 0,
    };
    const config: PostextConfig = {
      page: { width: pt(420), height: pt(600), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
    };
    const markdown = [
      '# Gallery {#top}',
      '',
      '::resource{id="logo"}',
      '',
      '::resource{id="photo-b" link="#top"}',
      '',
      '::resource{id="tbl"}',
    ].join('\n');
    const doc = buildDocument({ markdown, resources: [resA, resB, resTable] }, config);
    const resBlocks = doc.blocks.filter((b) => b.resourceBlock);
    expect(resBlocks.find((b) => b.resourceBlock!.resource.id === 'logo')?.resourceBlock?.href).toBe('https://example.org/resource-a');
    expect(resBlocks.find((b) => b.resourceBlock!.resource.id === 'photo-b')?.resourceBlock?.href).toBe('#top');
    const cellImg = resBlocks.find((b) => b.resourceBlock!.resource.id === 'tbl')?.resourceBlock?.table?.cells[0]?.image;
    expect(cellImg?.href).toBe('https://example.org/resource-a');

    const html = renderToHtml(doc, { resourceImageUrl: (id) => `https://cdn.example/${id}.png` });
    expect(html).toContain('<a class="pt-image-link" href="https://example.org/resource-a" rel="noopener noreferrer" style="color:inherit;text-decoration:none;cursor:pointer;">');
    expect(html).toContain('<a class="pt-image-link" href="#pt-a-top" style="color:inherit;text-decoration:none;cursor:pointer;">');

    // Hit-testing clicks on the linked image body.
    const photoBlock = resBlocks.find((b) => b.resourceBlock!.resource.id === 'photo-b')!;
    const rb = photoBlock.resourceBlock!;
    const hit = linkTargetAtPixel(
      doc,
      photoBlock.pageIndex,
      photoBlock.bbox.x + rb.bodyRect.x + rb.bodyRect.width / 2,
      photoBlock.bbox.y + rb.bodyRect.y + rb.bodyRect.height / 2,
    );
    expect(hit).toEqual({ kind: 'anchor', id: 'top' });
  });

  it('rejects unsafe URL schemes and warns via collectConfigWarnings', () => {
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(260), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
      footer: {
        elements: [
          {
            kind: 'text',
            id: 'bad',
            content: '{pageNumber}',
            fontSize: pt(9),
            link: 'javascript:alert(1)',
            placement: { anchor: { to: 'container', edge: 'top' }, size: { width: 'auto', height: 'auto' } },
          },
        ],
      },
    };
    const doc = buildDocument({ markdown: '# Hello\n\nText.' }, config);
    expect(doc.pages[0]!.footer!.blocks[0]!.href).toBeUndefined();
    expect(renderToHtml(doc)).not.toContain('<a ');
    const warnings = collectConfigWarnings(config);
    expect(warnings.some((w) => w.kind === 'unknownConfigValue' && w.path === 'footer.elements[0].link')).toBe(true);
  });
});
