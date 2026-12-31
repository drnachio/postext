import { describe, expect, it } from 'vitest';
import { unzipSync } from 'fflate';
import { buildJats } from '../../viewport/jats/jatsBuild.js';
import { jatsSpec, sameSpec } from '../../viewport/jats/jatsInputs.js';
import { compileBits, compileJats, type JatsCompileInput } from './compileJats.js';
import { bitsCompileOptions, DEFAULT_JATS_CHOICES, jatsCompileOptions, JATS_NO_DOI, type JatsChoices } from './jatsOptions.js';

const MD = `---
article:
  title: Tides of the inner sea
  doi: 10.1234/tides.7
  journal: { title: Journal of Tides, issn: { electronic: 1234-5679 } }
  authors:
    - name: { given: Ana, family: Ruiz }
      orcid: 0000-0002-1825-0097
---
# Tides of the inner sea

The water rises twice a day.
`;

const input = (over: Partial<JatsChoices> = {}, markdown = MD): JatsCompileInput => ({
  chapters: [{ id: 'c1', markdown }],
  config: {},
  resources: [],
  locale: 'en',
  options: jatsCompileOptions({ ...DEFAULT_JATS_CHOICES, ...over, crossref: { depositorName: 'Ana', depositorEmail: 'ana@example.org', registrant: 'Press', resourceUrl: '' } }),
  baseName: 'tides',
  rasterizeSvg: async () => null,
  pdf: async () => new Uint8Array([37, 80, 68, 70]),
  onProgress: () => {},
});

describe('a book written as JATS in the compile worker', () => {
  it('writes the XML alone when it names no figure', async () => {
    const out = await compileJats(input({ version: '1.3' }));
    expect(out.fileName).toBe('tides.xml');
    const xml = new TextDecoder().decode(out.bytes);
    expect(xml).toContain('dtd-version="1.3"');
    expect(xml).toContain('<article-id pub-id-type="doi">10.1234/tides.7</article-id>');
    expect(xml).toContain('xml:lang="en"');
  });

  it('packs the book\'s PDF for PMC', async () => {
    const out = await compileJats(input({ output: 'pmc' }));
    expect(out.fileName).toBe('tides-pmc.zip');
    expect(Object.keys(unzipSync(out.bytes)).sort()).toEqual(['tides.pdf', 'tides.xml']);
  });

  it('writes the Crossref deposit, and says when there is no DOI', async () => {
    const out = await compileJats(input({ output: 'crossref' }));
    expect(out.fileName).toBe('tides-crossref.xml');
    expect(new TextDecoder().decode(out.bytes)).toContain('10.1234/tides.7');
    await expect(compileJats(input({ output: 'crossref' }, MD.replace('  doi: 10.1234/tides.7\n', '')))).rejects.toThrow(JATS_NO_DOI);
  });
});

describe('a book written as BITS in the compile worker (#2005)', () => {
  it('writes the whole book as one BITS file, each chapter a book-part', async () => {
    const book = `---
title: Inner seas
author: Ana Ruiz
isbn: 978-3-16-148410-0
---
# Tides

The water rises twice a day.[^a]

[^a]: Twice, near the coast.
`;
    const out = await compileBits({
      chapters: [{ id: 'c1', markdown: book }, { id: 'c2', markdown: '# Currents\n\nThe water moves.[^b]\n\n[^b]: Slowly.\n' }],
      config: {}, resources: [], locale: 'en',
      options: bitsCompileOptions({ ...DEFAULT_JATS_CHOICES, bitsVersion: '2.1' }),
      baseName: 'inner-seas', rasterizeSvg: async () => null, onProgress: () => {},
    });
    expect(out.fileName).toBe('inner-seas-bits.xml');
    const xml = new TextDecoder().decode(out.bytes);
    expect(xml).toContain('BITS Book Interchange DTD v2.1');
    expect(xml).toContain('<book-title>Inner seas</book-title>');
    expect(xml).toContain('<isbn>978-3-16-148410-0</isbn>');
    expect(xml.match(/<book-part /g)).toHaveLength(2);
    expect(xml.match(/<label>1<\/label>/g)?.length).toBeGreaterThanOrEqual(2);
  });
});

describe('a book that opens on chapter three (#2793)', () => {
  const chapters = [{ id: 'one', markdown: '# Tides\n\n::resource{id="table"}\n' }];
  const resources: JatsCompileInput['resources'] = [{
    id: 'table', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
    table: { model: { headerRowCount: 1, rows: [[{ content: 'Name' }], [{ content: 'Lee' }]] } },
  }];
  const start = { headings: { h1: 2, h2: 0, h3: 0, h4: 0, h5: 0, h6: 0 } };

  it('uses the heading counter in both exported files', async () => {
    const source = { ...input(), chapters, resources, start };
    const jats = await compileJats(source);
    const bits = await compileBits({ ...source, options: bitsCompileOptions(DEFAULT_JATS_CHOICES) });
    for (const { bytes } of [jats, bits]) {
      expect(new TextDecoder().decode(bytes)).toContain('<label>Table 3.1</label>');
    }
  });

  it.each(['article', 'book', 'chapter'] as const)('keys the %s preview by its starting counters', async (scope) => {
    const make = (h1: number) => jatsSpec('', chapters, scope, 'one', undefined, { headings: { ...start.headings, h1 } });
    const spec = make(2);
    expect(sameSpec(spec, make(2))).toBe(true);
    expect(sameSpec(spec, make(0))).toBe(false);
    const result = await buildJats(spec, {}, resources, 'en');
    expect(result.xml).toContain('<label>Table 3.1</label>');
  });
});
