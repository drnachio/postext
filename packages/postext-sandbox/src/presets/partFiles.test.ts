import { describe, expect, it } from 'vitest';
import { planPartJoin, proposeChoices } from 'postext/bundle';
import type { SandboxState } from '../context/SandboxContext.js';
import { partSide } from './partBundle.js';
import { fileNameNumber, readPartFiles } from './partFiles.js';

// "Import chapters": loose Markdown chapters gathered into one part, each counted on its own.

const text = (s: string) => new TextEncoder().encode(s);
const chapter = (id: string, title: string, markdown: string) => ({ id, title, markdown, createdAt: 0, updatedAt: 0 });
const state = {
  locale: 'es',
  chapters: [
    chapter('a', 'Portadilla', 'Patrones clínicos\n'),
    chapter('b', 'Uno', '# Uno\n'),
    chapter('c', 'Dos', '# Dos\n'),
    chapter('d', 'Bibliografía', 'Referencias.\n'),
  ],
  activeChapterId: 'a',
  markdown: 'Patrones clínicos\n',
  resources: [],
  config: {},
} as unknown as SandboxState;

describe('fileNameNumber', () => {
  it('reads the number a chapter file is named after', () => {
    expect(fileNameNumber('03-noche.md')).toBe(3);
    expect(fileNameNumber('carpeta/00_portada.md')).toBe(0);
    expect(fileNameNumber('capitulo.md')).toBeNull();
    expect(fileNameNumber('2024informe.md')).toBeNull();
  });
});

describe('readPartFiles', () => {
  it('numbers loose chapters by their file, else after the book, and places the rest', async () => {
    const { part, failed } = await readPartFiles([
      { name: 'nuevo.md', bytes: text('# Cuatro\r\n\r\nTexto.\r\n') },
      { name: '00-dedicatoria.md', bytes: text('﻿A mis padres.\n') },
      { name: '02-dos.md', bytes: text('# Dos, revisado\n') },
      { name: 'bibliografia.md', bytes: text('Referencias nuevas.\n') },
      { name: 'roto.postext', bytes: text('no es un zip') },
    ], state, (n) => `Capítulo ${n}`);
    expect(failed).toEqual(['roto.postext']);
    expect(part!.chapters.map((c) => c.title)).toEqual(['Dedicatoria', 'Dos, revisado', 'Bibliografia', 'Cuatro']);
    expect(part!.chapters[0]!.markdown).toBe('A mis padres.\n');
    expect(part!.chapters[3]!.markdown).toBe('# Cuatro\n\nTexto.\n');
    expect(part!.numbers).toEqual([null, 2, null, 3]);
    // A loose file with no number of its own has no place to go by: it is not placed after its neighbour in the list.
    expect(part!.places).toEqual([{ number: 0 }, null, null, null]);
    expect(part!.sources).toEqual(['00-dedicatoria.md', '02-dos.md', 'bibliografia.md', 'nuevo.md']);

    const book = { chapters: state.chapters, resources: [], config: {} };
    const choices = proposeChoices(book, partSide(part!), { placeUnnumbered: true });
    expect(choices).toEqual([{ action: 'add', number: 1, at: 0 }, { action: 'replace', number: 2 }, { action: 'replace', number: 1, at: 3 }, { action: 'add', number: 3 }]);
    // A replace names the book's chapter by its position before the join (the Sandbox, by its id).
    const rows = state.chapters.map((c, orig) => ({ orig, title: c.title }));
    for (const step of planPartJoin(book, partSide(part!), choices).steps) {
      if (step.kind === 'replace') rows.find((r) => r.orig === step.at)!.title = step.title;
      else rows.splice(step.index, 0, { orig: -1, title: step.title });
    }
    const titles = rows.map((r) => r.title);
    expect(titles).toEqual(['Portadilla', 'Dedicatoria', 'Uno', 'Dos, revisado', 'Cuatro', 'Bibliografia']);
  });
});
