import { describe, expect, it } from 'vitest';
import { parseMarkdownWithIssues } from '../../parse/index.js';
import type { Resource } from '../../types.js';
import { readExportMap } from '../anchors/exportMap.js';
import { buildFixture, editDocx, plainOf } from '../roundtrip/fixture.test-helper.js';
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
  const review = (edit: (xml: string) => string, live?: string) => applyDocxEdits(editDocx(bytes, edit), {
    chapters: live === undefined ? chapters : [{ ...chapters[0]!, markdown: live }], resources,
  });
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

describe.each(designs)('reviewing the boundaries of a figure in %s (#2645)', design => {
  it('retains the closing bracket while accepting a separate note and paragraph', async () => {
    const source = 'Before 🕯️.\n\n' + figure.replace('\n:::\n', '\n::note[Credit.]\n:::\n') + '\nAfter.';
    const { review } = await print([source], design);
    for (const [next, valid] of [['ocean]', false], ['river [', false], ['in] [a', false], ['[fjord]', true], ['coast}', true]] as const) {
      const result = review(body => body.replace('river', next).replace('Credit', 'Source').replace('After.', 'Later.'));
      const md = result.chapters[0]!.markdown;
      const expected = source.replace('After.', 'Later.').replace('Credit', 'Source');
      expect(md).toBe(valid ? expected.replace('river', next) : expected);
      const words = parseMarkdownWithIssues(md).blocks.find(b => b.resourceId === 'a')!.figure!.words!;
      expect(words.caption!.text).toBe('The **' + (valid ? next : 'river') + '** bends.');
      expect(words.note!.text).toBe('Source.');
      expect(result.edits.some(e => e.reason === 'figure-syntax')).toBe(!valid);
      expect(result.resources).toBeUndefined();
    }
  });

  it('verifies a shifted owner, property and delimiter and preserves empty quotes', async () => {
    const source = ':::figure{resource="a" caption="Hillside."}\n::note[Credit.]\n:::\n\nAfter.';
    const { review } = await print([source], design);
    for (const [live, valid] of [
      ['Local 🦉.\n\n' + source, true],
      [source.replace('resource="a"', 'resource="another"'), false],
      [source.replace('caption=', 'alt='), false],
      [source.replace('"Hillside."', "'Hillside.'"), false],
    ] as const) {
      const result = review(body => body.replace('Hillside', 'Day &quot;over&quot; sea').replace('After.', 'Later.'), live);
      const expected = live.replace('After.', 'Later.');
      expect(result.chapters[0]!.markdown).toBe(valid ? expected.replace('Hillside', 'Day “over” sea') : expected);
      expect(result.edits.some(e => e.reason === 'changed-since-export')).toBe(!valid);
    }
    const empty = review(body => body.replace('Hillside.', '')).chapters[0]!.markdown;
    expect(empty).toBe(source.replace('Hillside.', ''));
    expect(parseMarkdownWithIssues(empty).blocks[0]!.figure!.words!.caption!.text).toBe('');
  });
});

it.each(designs)('checks the parsed attribute across delimiter families in %s (#2645)', async design => {
  for (const [open, close, typed, safe] of [
    ['「', '」', 'Far」away', null], ['“', '”', 'Far”away', null],
    ["'", "'", 'A &apos;bay&apos;', 'A ‘bay’'],
    ['', '', 'Two peaks', null], ['', '', '', null], ['', '', '(Hill)', '(Hill)'],
  ] as const) {
    const source = ':::figure{resource="a" caption=' + open + 'Hillside' + close + ' note="Island."}\n:::';
    const { review } = await print([source], design);
    const result = review(body => body.replace('Hillside', typed));
    const md = result.chapters[0]!.markdown;
    expect(md).toBe(source.replace('Hillside', safe ?? 'Hillside'));
    const words = parseMarkdownWithIssues(md).blocks[0]!.figure!.words!;
    expect(words.caption!.text).toBe(safe ?? 'Hillside');
    expect(words.note!.text).toBe('Island.');
    expect(result.edits.some(e => e.reason === 'figure-syntax')).toBe(safe === null);
  }
});

it.each(['semantic', 'formatted'] as const)('rejects a %s caption mapped to ordinary prose (#2645)', variant => {
  const chapters = [{ id: 'one', title: '', markdown: 'River.\n\nAfter.' }];
  const { bytes } = buildFixture({
    variant, chapters, frags: [
      { block: 'a', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [0, 6], plain: plainOf('River.'), role: 'caption' },
      { block: 'b', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [8, 14], plain: plainOf(chapters[0]!.markdown, 8) },
    ],
  });
  const result = applyDocxEdits(editDocx(bytes, xml => xml.replace('River.', 'Ocean.').replace('After.', 'Later.')), { chapters });
  expect(result.chapters[0]!.markdown).toBe('River.\n\nLater.');
  expect(result.edits.some(e => e.reason === 'ambiguous-figure-map')).toBe(true);
});
