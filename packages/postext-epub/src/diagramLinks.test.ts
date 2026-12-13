import { describe, it, expect } from 'vitest';
import { renderToEpub, readEpub } from './index.js';
import type { ReadEpubResult, RenderToEpubOptions } from './types.js';
import { diagramSampleBook } from './__tests__/sampleBook.js';

// #1971: a diagram's linked nodes are links in both renditions, their
// tooltips as titles; a sequence diagram's steps stay an HTML-only matter.

const options = (layout: RenderToEpubOptions['layout']): RenderToEpubOptions => ({
  layout,
  metadata: { title: 'Diagrams', creators: ['Ada Lovelace'], language: 'en-US', modified: new Date(Date.UTC(2026, 11, 13)) },
});
const text = (book: ReadEpubResult, path: string): string => new TextDecoder().decode(book.files.get(path)!);
const all = (book: ReadEpubResult): string => book.spine.map((s) => text(book, s.path)).join('\n');

describe.each(['fixed', 'reflowable'] as const)('diagram links in a %s EPUB', (layout) => {
  it('links a node to the web and another into the book', async () => {
    const book = readEpub(await renderToEpub(diagramSampleBook(), options(layout)));
    const xhtml = all(book);
    expect(xhtml).toMatch(/<a class="pt-diagram-link" href="https:\/\/example\.org\/guide" rel="noopener noreferrer" title="Open the guide" aria-label="Guide"/);
    const inner = /<a class="pt-diagram-link" href="([^"]+)"[^>]*title="How search works"/.exec(xhtml);
    expect(inner).not.toBeNull();
    expect(inner![1]).toMatch(/sec-search/);
    expect(inner![1]).not.toBe('#sec-search');
    expect(xhtml).not.toContain('pt-dgs-r');
    expect(xhtml).not.toContain('target="_blank"');
  });
});
