import { describe, it, expect } from 'vitest';
import { buildDocument } from 'postext';
import type { PostextConfig, Resource } from 'postext';
import { renderToEpub, readEpub } from './index.js';
import { PNG } from './__tests__/sampleBook.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const filler = (n: number) =>
  Array.from({ length: n }, (_, i) => `Paragraph ${i} with enough words to fill the page and push the second chapter onto another leaf.`).join('\n\n');

const logo: Resource = {
  id: 'logo',
  typeId: 'figure',
  kind: 'bitmap',
  altText: 'Publisher logo',
  link: 'https://postext.dev',
  bitmap: { fileId: 'f1.png', format: 'png', width: 80, height: 40 },
  placement: { position: 'here' },
  createdAt: 0,
  updatedAt: 0,
};

const config: PostextConfig = {
  page: { width: pt(360), height: pt(260), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
  layout: { layoutType: 'single' },
  locale: 'en-us',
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

describe('EPUB links on folios and images (#1948)', () => {
  it('rewrites folio #toc links across pages in fixed-layout EPUB and links images in both renditions', async () => {
    const markdown = `:::toc\n\n# Chapter One\n\n::resource{id="logo"}\n\n${filler(8)}\n\n# Chapter Two\n\n${filler(4)}`;
    const doc = buildDocument({ markdown, resources: [logo] }, config);
    expect(doc.pages.length).toBeGreaterThanOrEqual(2);

    const fixed = readEpub(await renderToEpub(doc, {
      layout: 'fixed',
      metadata: { title: 'Linked Book', language: 'en-US', modified: new Date(Date.UTC(2026, 11, 11)) },
      resourceBytes: (id) => (id === 'f1.png' ? { bytes: PNG, mediaType: 'image/png' } : undefined),
    }));
    const dec = new TextDecoder();
    const lastPageXhtml = dec.decode(fixed.files.get(fixed.spine[fixed.spine.length - 1]!.path)!);
    expect(lastPageXhtml).toContain('href="page-0001.xhtml#pt-a-toc"');
    const allFixed = fixed.spine.map((s) => dec.decode(fixed.files.get(s.path)!)).join('\n');
    expect(allFixed).toContain('class="pt-image-link"');
    expect(allFixed).toContain('href="https://postext.dev"');

    const reflowable = readEpub(await renderToEpub(doc, {
      layout: 'reflowable',
      metadata: { title: 'Linked Book', language: 'en-US', modified: new Date(Date.UTC(2026, 11, 11)) },
      resourceBytes: (id) => (id === 'f1.png' ? { bytes: PNG, mediaType: 'image/png' } : undefined),
    }));
    const allReflowable = reflowable.spine.map((s) => dec.decode(reflowable.files.get(s.path)!)).join('\n');
    expect(allReflowable).toContain('<a class="pt-image-link" href="https://postext.dev">');
  });
});
