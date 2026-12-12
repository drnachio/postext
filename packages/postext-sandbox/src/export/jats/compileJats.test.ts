import { describe, expect, it } from 'vitest';
import { unzipSync } from 'fflate';
import { compileJats, type JatsCompileInput } from './compileJats.js';
import { DEFAULT_JATS_CHOICES, jatsCompileOptions, JATS_NO_DOI, type JatsChoices } from './jatsOptions.js';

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
