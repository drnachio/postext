// #1931: a `.postext` built outside Postext may give two resources one id.
// Hosts key resources by id (the Sandbox stores them so), and the second
// silently took the first one's place. The reader keeps both and says so.

import { describe, expect, it } from 'vitest';
import { readBundle } from '../../bundle/index.js';
import type { BundleManifest } from '../../bundle/index.js';

const SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>';
const files: Record<string, string> = {
  'chapters/01.md': '# One\n\n:ref{id="fig-1"}',
  'resources/a.svg': SVG,
  'resources/b.svg': SVG,
};
const readFile = async (path: string): Promise<ArrayBuffer> => {
  const text = files[path];
  if (text === undefined) throw new Error(`missing ${path}`);
  return new TextEncoder().encode(text).buffer as ArrayBuffer;
};

const figure = (id: string, file: string, caption: string) => ({ id, kind: 'svg' as const, typeId: 'figure', file, caption, width: 10, height: 10 });

describe('readBundle with ids given twice (#1931)', () => {
  it('keeps a different resource under a fresh id, drops an exact copy, and says so', async () => {
    const manifest = {
      version: 2, id: 'dups', name: 'Dups', locale: 'es',
      chapters: [{ title: 'One', file: 'chapters/01.md' }],
      resources: [
        figure('fig-1', 'resources/a.svg', 'First'),
        figure('fig-1', 'resources/b.svg', 'Second'),
        // The same as the first, keys in another order.
        { caption: 'First', file: 'resources/a.svg', height: 10, id: 'fig-1', kind: 'svg', typeId: 'figure', width: 10 },
        figure('fig-1-2', 'resources/a.svg', 'Taken already'),
      ],
    } as unknown as BundleManifest;
    const warnings: string[] = [];
    const result = await readBundle(manifest, readFile, { onWarning: (w) => warnings.push(w) });
    expect(result.resources.map((r) => [r.id, r.caption])).toEqual([
      ['fig-1', 'First'],
      ['fig-1-3', 'Second'],
      ['fig-1-2', 'Taken already'],
    ]);
    expect(warnings).toEqual([
      'fig-1: two different resources share this id; the second ("resources/b.svg") is kept as "fig-1-3", and the text still cites the first',
      'fig-1: listed twice with the same file and wording, the copy is left out',
    ]);
  });

  it('keeps the first of two resource types with one id and names types that share a name', async () => {
    const type = (id: string, name: string) => ({ id, name, numberingTemplate: '{n}', resetOn: 'none', counterFormat: 'decimal', captionPrefix: '' });
    const manifest = {
      version: 2, id: 'types', name: 'Types', locale: 'es',
      chapters: [{ title: 'One', file: 'chapters/01.md' }],
      config: { resourceTypes: [type('figure', 'Figura'), type('icon-a', 'Icono'), type('icon-b', 'Icono'), type('figure', 'Otra')] },
    } as unknown as BundleManifest;
    const warnings: string[] = [];
    const result = await readBundle(manifest, readFile, { onWarning: (w) => warnings.push(w) });
    expect(result.config.resourceTypes?.map((t) => [t.id, t.name])).toEqual([['figure', 'Figura'], ['icon-a', 'Icono'], ['icon-b', 'Icono']]);
    expect(warnings).toEqual([
      'resource type figure: listed twice, the second is left out',
      'resource types icon-a, icon-b share the name "Icono"',
    ]);
  });

  it('says nothing about a book whose ids are all its own', async () => {
    const manifest = {
      version: 2, id: 'clean', name: 'Clean', locale: 'es',
      chapters: [{ title: 'One', file: 'chapters/01.md' }],
      resources: [figure('fig-1', 'resources/a.svg', 'First'), figure('fig-2', 'resources/b.svg', 'Second')],
    } as unknown as BundleManifest;
    const warnings: string[] = [];
    await readBundle(manifest, readFile, { onWarning: (w) => warnings.push(w) });
    expect(warnings).toEqual([]);
  });
});
