import { describe, expect, it } from 'vitest';
import { zipBundle } from 'postext/bundle';
import { chapterHash, normalizeChapterText, sha256Hex, sortedJson } from './chapterHash.js';
import { buildOrigin, ORIGIN_FILE, parseOrigin, SANDBOX_TOOL, stampBundle } from './origin.js';
import { readChapterUpdate } from './readUpdate.js';

// A bundle's origin stamp (`origin.json`) and the chapter fingerprints both
// sides of an exchange compute alike (the sending tool and the Sandbox).

const enc = (s: string) => new TextEncoder().encode(s);

describe('chapterHash', () => {
  it('is the SHA-256 of the UTF-8 text, in lowercase hex', async () => {
    expect(await sha256Hex(enc('abc'))).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
    expect(await chapterHash('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
    expect(await chapterHash('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
  });

  it('reads CRLF and CR line ends as LF, and leaves trailing whitespace out', async () => {
    expect(normalizeChapterText('# A\r\n\r\nTexto.\r\n  \n\t')).toBe('# A\n\nTexto.');
    expect(normalizeChapterText('a\rb')).toBe('a\nb');
    const base = await chapterHash('# Cráneo\n\nTexto.');
    expect(await chapterHash('# Cráneo\r\n\r\nTexto.\r\n')).toBe(base);
    expect(await chapterHash('# Cráneo\n\nTexto.\n\n\n')).toBe(base);
    // Leading whitespace and whitespace inside the text count.
    expect(await chapterHash('\n# Cráneo\n\nTexto.')).not.toBe(base);
    expect(await chapterHash('# Cráneo\n\nTexto. ')).toBe(base);
    expect(await chapterHash('# Cráneo \n\nTexto.')).not.toBe(base);
  });

  it('fingerprints the contract’s fixed vector as the sending tool does', async () => {
    expect(await chapterHash('Hola\r\nmundo  \n\n')).toBe(await sha256Hex(enc('Hola\nmundo')));
    expect(await chapterHash('Hola\r\nmundo  \n\n')).toBe('0c8c90c4df35862d4911707c5541d79607c03d39242126daf17fccb7f67fcc67');
  });

  it('writes JSON with sorted keys at every depth, no spaces', () => {
    expect(sortedJson({ b: 1, a: { d: [{ z: 1, y: 2 }], c: 'x' } })).toBe('{"a":{"c":"x","d":[{"y":2,"z":1}]},"b":1}');
    expect(sortedJson({ caption: 'Cráneo «fetal»' })).toBe('{"caption":"Cráneo «fetal»"}');
  });
});

describe('origin.json', () => {
  const manifest = {
    version: 2, id: 'prueba', name: 'Prueba', locale: 'es', config: {},
    chapters: [
      { title: 'Capítulo 1', file: 'chapters/es/01-capitulo-1.md' },
      { title: 'Capítulo 2', file: 'chapters/es/02-capitulo-2.md' },
    ],
    resources: [
      { id: 'fig-1-1', typeId: 'figure', kind: 'bitmap', file: 'resources/c1-1.png' },
      { typeId: 'table', id: 'tab-1-1', kind: 'table', table: { rows: [['a']] } },
    ],
  };
  const files = () => ({
    'preset.json': enc(JSON.stringify(manifest)),
    'chapters/es/01-capitulo-1.md': enc('# Capítulo 1\r\n\r\nTexto.\r\n'),
    'chapters/es/02-capitulo-2.md': enc('# Capítulo 2\n'),
    'resources/c1-1.png': new Uint8Array([1, 2, 3]),
  });

  it('records the tool, the date, the book, and each chapter and resource fingerprint', async () => {
    const origin = await buildOrigin(files(), manifest, { at: new Date('2026-11-25T15:02:00.123Z') });
    expect(origin).toEqual({
      version: 1,
      tool: SANDBOX_TOOL,
      at: '2026-11-25T15:02:00Z',
      book: 'prueba',
      chapters: [
        { file: 'chapters/es/01-capitulo-1.md', title: 'Capítulo 1', sha256: await chapterHash('# Capítulo 1\n\nTexto.') },
        { file: 'chapters/es/02-capitulo-2.md', title: 'Capítulo 2', sha256: await chapterHash('# Capítulo 2') },
      ],
      resources: [
        { id: 'fig-1-1', sha256: await sha256Hex(new Uint8Array([1, 2, 3])) },
        { id: 'tab-1-1', sha256: await sha256Hex(enc('{"id":"tab-1-1","kind":"table","table":{"rows":[["a"]]},"typeId":"table"}')) },
      ],
    });
    expect(origin).not.toHaveProperty('by');
    expect(SANDBOX_TOOL).toMatch(/^Postext Sandbox \d+\.\d+\.\d+/);
  });

  it('lists every language’s chapters of a bundle in several', async () => {
    const two = { ...manifest, chapters: { es: [manifest.chapters[0]], en: [{ title: 'Chapter 2', file: 'chapters/es/02-capitulo-2.md' }] } };
    const origin = await buildOrigin(files(), two);
    expect(origin.chapters.map((c) => c.title)).toEqual(['Capítulo 1', 'Chapter 2']);
  });

  it('goes into the bundle at its root, and an update reads where it comes from', async () => {
    const f: Record<string, Uint8Array> = files();
    await stampBundle(f, manifest, { by: 'Reyes', at: new Date('2026-11-25T15:02:00Z') });
    expect(JSON.parse(new TextDecoder().decode(f[ORIGIN_FILE]))).toMatchObject({ tool: SANDBOX_TOOL, by: 'Reyes', book: 'prueba' });
    const read = await readChapterUpdate({ name: 'prueba.postext', bytes: zipBundle(f) }, { locale: 'es', untitled: (n) => `Capítulo ${n}` });
    expect(read.origin).toEqual({ tool: SANDBOX_TOOL, by: 'Reyes', at: new Date('2026-11-25T15:02:00Z') });
    // Without one, the bundle reads as before.
    const bare = await readChapterUpdate({ name: 'prueba.postext', bytes: zipBundle(files()) }, { locale: 'es', untitled: (n) => `Capítulo ${n}` });
    expect(bare).not.toHaveProperty('origin');
  });

  it('reads no origin from a stamp it cannot use', () => {
    expect(parseOrigin(undefined)).toBeUndefined();
    expect(parseOrigin(enc('not json'))).toBeUndefined();
    expect(parseOrigin(enc('{"version":1}'))).toBeUndefined();
    expect(parseOrigin(enc('{"tool":"Manuscript Tool 3.0.13","at":"nonsense"}'))).toEqual({ tool: 'Manuscript Tool 3.0.13' });
  });
});

describe('parseOrigin: chapters sent unchanged', () => {
  it('lists the fingerprints whose previous one is the same', () => {
    const bytes = new TextEncoder().encode(JSON.stringify({
      version: 1, tool: 'Manuscript Tool 3.0.14', at: '2026-11-25T15:00:00Z', book: 'b',
      chapters: [
        { file: 'a.md', title: 'A', sha256: 'aaa', previousSha256: 'aaa' },
        { file: 'b.md', title: 'B', sha256: 'bbb', previousSha256: 'old' },
        { file: 'c.md', title: 'C', sha256: 'ccc' },
      ],
      resources: [],
    }));
    expect([...(parseOrigin(bytes)?.steady ?? [])]).toEqual(['aaa']);
  });
});
