// Public contracts shared by the checkout and the packaged session.
import { describe, expect, it } from 'vitest';
import { jatsDocument, bitsDocument } from '../index.js';
import { ARTICLE_FILES, ARTICLE_RESOURCES } from '../__fixtures__/article.js';
import type { JatsDocumentOptions } from '../types.js';

const drawing = ARTICLE_RESOURCES.find(r => r.kind === 'svg')!;
const original = ARTICLE_FILES.get('resources/sensors.svg')!;

function source(): JatsDocumentOptions {
  const keys = ['a', 'b', 'c', 'unused'];
  return {
    chapters: [{ id: 'opaque:chapter', markdown: [
      '# Sources', 'Look at :ref{id="c"} and :ref{id="b"}.',
      '::resource{id="a"}', '::resource{id="b"}', '::resource{id="c"}', 'Again :ref{id="c"}.',
    ].join('\n\n') }],
    config: { locale: 'en' },
    resources: keys.map(id => ({
      ...drawing, id, caption: id, svg: { ...drawing.svg!, fileId: `gallery:../${id}${id}` },
    })),
  };
}

describe('host data in scholarly editions', () => {
  for (const kind of ['jats', 'bits'] as const) {
    it(`${kind} asks for each cited file once in order of first mention, independent of placement`, async () => {
      const requested: string[] = [];
      const options = source();
      options.resourceBytes = id => {
        requested.push(id);
        return original;
      };
      const result = kind === 'jats' ? await jatsDocument(options) : await bitsDocument(options);
      expect(requested).toEqual(['gallery:../cc', 'gallery:../bb', 'gallery:../aa']);
      expect(result.assets.map(a => a.resourceId)).toEqual(['c', 'b', 'a']);
      for (const asset of result.assets) expect(asset.bytes).toEqual(original);
      expect(result.xml).not.toContain('gallery:');
    });
  }

  it('keeps the original and reports a declined conversion, including a failed callback', async () => {
    const options = source();
    options.resourceBytes = () => original;
    options.jats = { figureFormat: 'png' };
    const kept = await jatsDocument(options);
    options.rasterize = async () => { throw new Error('Host cannot rasterize this SVG'); };
    const failed = await jatsDocument(options);
    expect(failed).toEqual(kept);
    expect(failed.assets.map(a => a.mediaType)).toEqual(Array(3).fill('image/svg+xml'));
    expect(failed.warnings.filter(w => w.code === 'figureFormatKept')).toHaveLength(3);
  });

  it('preserves the article metadata when the output language is overridden', async () => {
    const result = await jatsDocument({
      chapters: [{ id: 'one', markdown: '---\narticle:\n  lang: de\n  title: Ein Titel\n---\n\nEin Absatz.' }],
      config: { locale: 'fr' }, lang: 'es',
    });
    expect(result.xml).toContain('xml:lang="es"');
    expect(result.article.lang).toBe('de');
  });
});
