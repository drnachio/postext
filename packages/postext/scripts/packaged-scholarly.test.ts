// The 1.x writer skips Markdown images entirely (#2819). Exercise the
// installed writer against the authored descriptions and original bytes.
import { expect, it } from 'vitest';
import { bitsDocument, jatsDocument, type JatsDocumentOptions } from '../dist/jats/index.js';
import { ARTICLE_FILES, ARTICLE_RESOURCES } from '../src/jats/__fixtures__/article.js';

const drawing = ARTICLE_RESOURCES.find(r => r.kind === 'svg')!;
const original = ARTICLE_FILES.get('resources/sensors.svg')!;

for (const kind of ['jats', 'bits'] as const) {
  it(`${kind} reuses one original for two Markdown figures with different descriptions`, async () => {
    const requested: string[] = [];
    const key = 'gallery:../opaque';
    const options: JatsDocumentOptions = {
      chapters: [{ id: 'proofs', markdown: [
        '# Proofs', '![Left strip](chart.svg)', '![Right strip](./chart.svg)',
      ].join('\n\n') }],
      config: { locale: 'en' },
      resources: [{ ...drawing, id: 'chart', altText: 'Catalogue', svg: { ...drawing.svg!, fileId: key } }],
      resourceBytes: id => {
        requested.push(id);
        return id === key ? original : undefined;
      },
    };
    const result = kind === 'jats' ? await jatsDocument(options) : await bitsDocument(options);
    expect(requested).toEqual([key]);
    expect(result.assets.map(a => a.resourceId)).toEqual(['chart', 'chart']);
    expect(new Set(result.assets.map(a => a.path)).size).toBe(2);
    for (const asset of result.assets) {
      expect(asset.bytes).toEqual(original);
      expect(result.xml).toContain(`xlink:href="${asset.path}"`);
    }
    expect(result.xml).toContain('<alt-text>Left strip</alt-text>');
    expect(result.xml).toContain('<alt-text>Right strip</alt-text>');
    expect(result.xml).not.toContain('Catalogue');
    expect(result.xml).not.toContain(key);
    expect(result.warnings.filter(w => w.code === 'figureMissing')).toEqual([]);
  });
}
