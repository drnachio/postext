import { describe, expect, it } from 'vitest';
import { createBundle, fileNameNumber, fileNameTitle, gatherParts, inspectBundleJoin, joinBundleFiles, markdownFileText, type JoinSide } from '../../bundle/index.js';
import type { PostextConfig, Resource } from '../../types.js';

// Several files gathered into one part, as the Sandbox's Import chapters…, sandbox_import_chapters and
// `postext join` read them (#1886, #1923).

const config: PostextConfig = {};
const figure = (id: string, caption = ''): Resource => ({ id, typeId: 'figure', kind: 'bitmap', caption, bitmap: { fileId: `file-${id}`, format: 'png', width: 10, height: 10 }, createdAt: 0, updatedAt: 0 } as Resource);
const book: JoinSide = {
  chapters: [{ title: 'Uno', markdown: '# Uno\n' }, { title: 'Dos', markdown: '# Dos\n' }, { title: 'Bibliografía', markdown: 'Refs.\n' }],
  resources: [],
  config,
};

describe('file names', () => {
  it('give a number and a title', () => {
    expect(fileNameNumber('chapters/03-dusk.md')).toBe(3);
    expect(fileNameNumber('dusk.md')).toBeNull();
    expect(fileNameNumber('2024 notes.md')).toBe(2024);
    expect(fileNameTitle('00-dedicatoria.md')).toBe('Dedicatoria');
    expect(fileNameTitle('C:\\x\\07_la_casa.markdown')).toBe('La casa');
  });

  it('read Markdown text once: no byte-order mark, \\n line ends, NFC', () => {
    expect(markdownFileText(new TextEncoder().encode('\uFEFF# Cafe\u0301\r\nx\r'))).toBe('# Café\nx\n');
  });
});

describe('gatherParts', () => {
  it('numbers each Markdown file on its own: the heading, else the file name, else after the book', () => {
    const part = gatherParts(book, [
      { name: 'z-nuevo.md', markdown: '# Nuevo\n' },
      { name: '07-siete.md', markdown: '# Siete\n' },
      { name: 'cinco.md', markdown: '# Cinco {startAt=5}\n' },
      { name: '00-dedicatoria.md', markdown: 'A mis padres.\n' },
      { name: 'notas.md', markdown: '---\ntitle: Notas finales\n---\n\nSin título.\n' },
    ]);
    // In the order of the file names, numbers counted as they come.
    expect(part.sources).toEqual(['00-dedicatoria.md', '07-siete.md', 'cinco.md', 'notas.md', 'z-nuevo.md']);
    expect(part.chapters.map((c) => c.title)).toEqual(['Dedicatoria', 'Siete', 'Cinco', 'Notas finales', 'Nuevo']);
    expect(part.numbers).toEqual([null, 7, 5, null, 8]);
    expect(part.places).toEqual([{ number: 0 }, null, null, null, null]);
    expect(part.config).toEqual(config);
  });

  it('renames a later file\'s resource named as an earlier one\'s, and merges the font families', () => {
    const a: JoinSide = { chapters: [{ title: 'A', markdown: '# A {startAt=3}\n\n::resource{id="fig"}\n' }], resources: [figure('fig')], config: { customFonts: [{ name: 'Lora', variants: [] }] } as unknown as PostextConfig };
    const b: JoinSide = {
      chapters: [{ title: 'Pre', markdown: 'Antes.\n' }, { title: 'B', markdown: '# B {startAt=4}\n\n::resource{id="fig"}\n\nVer :ref{id="tab"}.\n' }],
      resources: [figure('fig'), figure('tab', 'Como :ref{id="fig"}.')],
      config: { customFonts: [{ name: 'lora', variants: [] }, { name: 'Barlow', variants: [] }] } as unknown as PostextConfig,
    };
    const part = gatherParts(book, [{ name: 'b.postext', side: b }, { name: 'a.postext', side: a }]);
    expect(part.order).toEqual([1, 0]);
    expect(part.resources.map((r) => [r.id, r.caption])).toEqual([['fig', ''], ['fig-2', ''], ['tab', 'Como :ref{id="fig-2"}.']]);
    expect(part.resourceSources).toEqual([1, 0, 0]);
    expect(part.chapters[2]!.markdown).toBe('# B {startAt=4}\n\n::resource{id="fig-2"}\n\nVer :ref{id="tab"}.\n');
    expect(part.numbers).toEqual([3, null, 4]);
    // The prologue opens chapter 4 in its file.
    expect(part.places).toEqual([null, { number: 4, before: true }, null]);
    expect(part.config.customFonts?.map((f) => f.name)).toEqual(['Lora', 'Barlow']);
  });
});

describe('joinBundleFiles with several parts', () => {
  const png = (seed: number) => new Uint8Array([0x89, 0x50, 0x4e, 0x47, seed]);
  const bitmap = (id: string, file: string): Resource => ({ id, typeId: 'figure', kind: 'bitmap', bitmap: { fileId: file, format: 'png', width: 10, height: 10 }, createdAt: 0, updatedAt: 0 } as Resource);
  const filesOf = (b: { files: Record<string, Uint8Array> }) => new Map(Object.entries(b.files));

  it('joins .postext books and Markdown chapters, each file\'s pictures kept apart', async () => {
    const bookFiles = filesOf(await createBundle({ name: 'Libro', locale: 'es', config, chapters: [...book.chapters], resources: [], files: {} }));
    // Two parts made apart whose pictures share a path and an id, with different bytes.
    const three = filesOf(await createBundle({ name: 'Tres', locale: 'es', config, chapters: [{ title: 'Tres', markdown: '# Tres {startAt=3}\n\n::resource{id="fig"}\n' }], resources: [bitmap('fig', 'x')], files: { x: png(3) } }));
    const four = filesOf(await createBundle({ name: 'Cuatro', locale: 'es', config, chapters: [{ title: 'Cuatro', markdown: '# Cuatro {startAt=4}\n\n::resource{id="fig"}\n' }], resources: [bitmap('fig', 'x')], files: { x: png(4) } }));
    const parts = [
      { name: 'cuatro.postext', files: four },
      { name: '00-dedicatoria.md', markdown: new TextEncoder().encode('A mis padres.\r\n') },
      { name: 'tres.postext', files: three },
      { name: 'bibliografia.md', markdown: 'Otras referencias.\n' },
    ];
    const seen = await inspectBundleJoin(bookFiles, parts, { placeUnnumbered: true });
    expect(seen.sources).toEqual(['00-dedicatoria.md', 'bibliografia.md', 'cuatro.postext', 'tres.postext']);
    expect(seen.part.map((c) => [c.title, c.number])).toEqual([['Dedicatoria', null], ['Bibliografia', null], ['Cuatro', 4], ['Tres', 3]]);
    // The bibliography takes the place of the book's (same title, accents aside).
    expect(seen.choices).toEqual([{ action: 'add', number: 1, at: -1 }, { action: 'replace', number: 1, at: 2 }, { action: 'add', number: 4 }, { action: 'add', number: 3 }]);

    const joined = await joinBundleFiles(bookFiles, parts, { placeUnnumbered: true });
    const manifest = JSON.parse(new TextDecoder().decode(joined.files.get('preset.json')!)) as { chapters: { title: string; file: string }[]; resources: { id: string; file?: string }[] };
    expect(manifest.chapters.map((c) => c.title)).toEqual(['Dedicatoria', 'Uno', 'Dos', 'Tres', 'Cuatro', 'Bibliografia']);
    expect(manifest.chapters[0]!.file).toBe('chapters/00-dedicatoria.md');
    expect(new TextDecoder().decode(joined.files.get('chapters/00-dedicatoria.md')!)).toBe('A mis padres.\n');
    const byId = new Map(manifest.resources.map((r) => [r.id, r.file!]));
    expect([...byId.keys()].sort()).toEqual(['fig', 'fig-2']);
    // Each picture is its own file's bytes, under a free name when the paths meet.
    expect(joined.files.get(byId.get('fig')!)).toEqual(png(4));
    expect(joined.files.get(byId.get('fig-2')!)).toEqual(png(3));
    expect(byId.get('fig')).not.toBe(byId.get('fig-2'));
    expect(new TextDecoder().decode(joined.files.get(manifest.chapters[3]!.file)!)).toContain('::resource{id="fig-2"}');
  });
});
