import { describe, expect, it } from 'vitest';
import { layOut } from '../reflowable/__tests__/vdt.js';
import { readEpub, renderToEpub } from '../index.js';

// #2414: a draft renamed between reviews keeps the identifier it declares,
// so reading systems keep the reader's highlights and notes.

const doc = layOut('# One\n\nA chapter.\n');
const modified = new Date(Date.UTC(2026, 11, 18));

async function identifierOf(title: string, identifier?: string, layout: 'fixed' | 'reflowable' = 'reflowable'): Promise<string> {
  const bytes = await renderToEpub([doc], { layout, metadata: { title, language: 'en', creators: ['Ada'], modified, ...(identifier ? { identifier } : {}) } });
  return readEpub(bytes).metadata.identifier;
}

describe('dc:identifier across a change of title', () => {
  it('keeps a declared identifier, in both layouts', async () => {
    for (const layout of ['fixed', 'reflowable'] as const) {
      const id = 'urn:uuid:0b5c8f4e-6f1a-5d2c-9a43-1c2d3e4f5a6b';
      expect(await identifierOf('Working title', id, layout)).toBe(id);
      expect(await identifierOf('The final title', id, layout)).toBe(id);
    }
  });

  it('writes a declared ISBN as a URN, whatever the title', async () => {
    expect(await identifierOf('Draft 1', '978-84-376-0494-7')).toBe('urn:isbn:9788437604947');
    expect(await identifierOf('Draft 2', '978-84-376-0494-7')).toBe('urn:isbn:9788437604947');
  });

  it('derives one from the title when none is declared, so it moves with it', async () => {
    expect(await identifierOf('Draft 1')).not.toBe(await identifierOf('Draft 2'));
  });
});
