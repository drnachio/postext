// Small capitals (`:smallcaps[…]`) in the reflowable rendition: synthesised
// lowercase runs from `expandSmallCaps` keep their small-caps presentation
// (`.pt-sc`, `font-variant: small-caps`) instead of printing as full-size
// capitals (#2279).

import { describe, expect, it } from 'vitest';
import { layOut } from './__tests__/vdt.js';
import { checkXml } from './__tests__/xml.js';
import { buildReflowablePublication } from './index.js';

async function chapterOf(markdown: string): Promise<string> {
  const pub = await buildReflowablePublication([layOut(markdown)], {
    layout: 'reflowable',
    metadata: { title: 'Statute', language: 'en', modified: new Date(Date.UTC(2026, 11, 16)) },
  });
  const chapter = pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data as string;
  expect(checkXml(chapter).errors).toEqual([]);
  return /<body>([\s\S]*)<\/body>/.exec(chapter)![1]!.replace(/\n/g, '');
}

describe('small caps in the reflowable EPUB', () => {
  it('wraps synthesised lowercase runs in .pt-sc with lowercase text', async () => {
    const body = await chapterOf('(a) :smallcaps[In General].—Copyright subsists from creation.');
    expect(body).toContain('(a) I<span class="pt-sc">n</span> G<span class="pt-sc">eneral</span>.—Copyright');
  });

  it('preserves strikethrough and underline over small caps', async () => {
    const body = await chapterOf('~~:smallcaps[Old Title].—Removed.~~ :underline[:smallcaps[New Title].—Added.]');
    expect(body).toContain('<s>O</s><s><span class="pt-sc">ld</span></s>');
    expect(body).toContain('<u>N</u><u><span class="pt-sc">ew</span></u>');
  });

  it('leaves genuine full-size uppercase runs untouched', async () => {
    const body = await chapterOf('The NASA report cites EU law.');
    expect(body).toContain('NASA');
    expect(body).not.toContain('pt-sc');
  });
});
