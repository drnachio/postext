import { describe, expect, it } from 'vitest';
import type { Resource } from '../../types.js';
import { readExportMap } from '../anchors/exportMap.js';
import { editDocx } from '../roundtrip/fixture.test-helper.js';
import { applyDocxEdits } from '../roundtrip/index.js';
import { semanticDocx } from '../semantic/index.js';
import { build, config, documentXml, unzip } from './formatted.test-helper.js';
import { facsimileDocx } from './index.js';

const png = Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='), c => c.charCodeAt(0));
const designs = ['book', 'plain', 'facsimile'] as const;

async function print(sources: string[], design: typeof designs[number], position: 'here' | 'paragraph' = 'here') {
  const chapters = sources.map((markdown, i) => ({ id: `ch${i}`, title: '', markdown }));
  const resources: Resource[] = [{
    id: 'a', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, placement: { position },
    caption: 'Catalog entry.', note: 'Source.', altText: 'Brass lantern',
    bitmap: { fileId: 'a.png', format: 'png', width: 40, height: 24 },
  }];
  const common = { chapters, resources, resourceBytes: () => png, date: '2026-01-01T00:00:00Z' };
  const bytes = design === 'facsimile'
    ? await facsimileDocx({ ...common, docs: sources.map(md => build(md, config(), resources)) })
    : await semanticDocx({ ...common, design, config: config() });
  const files = unzip(bytes);
  const review = (edit: (xml: string) => string) => applyDocxEdits(editDocx(bytes, edit), { chapters, resources });
  return { review, resources, xml: documentXml(files), map: readExportMap(files)! };
}

const figure = ':::figure{resource="a" alt="Sea"}\n::caption[The **river** bends.]\n:::\n';
const reference = '::resource{id="a"}';

describe.each(designs)('chapter figure words in %s (#2643)', design => {
  it.each([0, 1])('keeps the catalog when the override is in chapter %i', async chapter => {
    const md = '---\ntitle: Moon\n---\n\nBefore 🦉.\n\n' + figure;
    const sources = chapter ? [reference, md] : [md, reference];
    const { review, map } = await print(sources, design);
    const captions = map.fragments.filter(f => f.role === 'caption');
    expect(captions).toHaveLength(2);
    expect(captions[chapter]!.target).toEqual({ kind: 'markdown', chapter });
    expect(captions[chapter]!.map).toContain(md.indexOf('river'));
    expect(captions[1 - chapter]!.target).toEqual({ kind: 'resource', resourceId: 'a', field: 'caption' });
    if (design === 'facsimile') expect(captions[1 - chapter]!.figureChapter).toBe(1 - chapter);
    const result = review(body => body.replace('river', 'ocean').replace('entry', 'item'));
    expect(result.edits).toHaveLength(2);
    expect(result.chapters[chapter]!.markdown).toBe(md.replace('river', 'ocean'));
    expect(result.chapters[1 - chapter]!.markdown).toBe(reference);
    expect(result.resources![0]!.caption).toBe('Catalog item.');
  });

  it('moves a late paragraph picture with its declaration and editable words', async () => {
    const md = '- See :ref{id="fig:a"}.\n- Last.\n\nBetween.\n\n' + figure;
    const { review, resources, xml } = await print([md], design, 'paragraph');
    expect(xml.indexOf('Last.')).toBeLessThan(xml.indexOf('river'));
    expect(xml.indexOf('river')).toBeLessThan(xml.indexOf('Between.'));
    expect(xml).toContain('descr="Sea"');
    const result = review(body => body.replace('river', 'ocean').replace('Source.', 'Credit.'));
    expect(result.chapters[0]!.markdown).toBe(md.replace('river', 'ocean'));
    expect(result.resources![0]!.note).toBe('Credit.');
    expect(result.resources![0]!.caption).toBe(resources[0]!.caption);
  });

  it('distinguishes a repeated print from independent identical source ranges', async () => {
    const md = figure + '\nBetween.\n\n' + figure;
    const { review } = await print([md], design);
    const result = review(body => body.replace('river', 'ocean').replace('river', 'stream'));
    if (design === 'facsimile') {
      expect(result.edits).toHaveLength(2);
      expect(result.edits.every(e => e.reason === 'figure-copies')).toBe(true);
      expect(result.chapters[0]!.markdown).toBe(md);
    } else {
      expect(result.chapters[0]!.markdown).toBe(md.replace('river', 'ocean').replace('river', 'stream'));
    }
  });
});
