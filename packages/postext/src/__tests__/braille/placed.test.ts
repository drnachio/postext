// The figures and tables that the print places from a `:ref`, in a braille
// edition (#2802).
import { describe, expect, it } from 'vitest';
import { BRAILLE_TABLES, brailleAscii, renderToBrf, translateText } from '../../braille/index.js';
import type { PostextConfig, Resource } from '../../types.js';

const cells = (text: string): string => brailleAscii(translateText(text, { table: BRAILLE_TABLES.ueb, grade: 1 })).replace(/\s+/g, ' ').trim();
const made = { createdAt: 0, updatedAt: 0 };
const map: Resource = { id: 'map', typeId: 'figure', kind: 'bitmap', caption: 'A map', note: 'A source.', altText: 'Roads', ...made };
const tree: Resource = { id: 'tree', typeId: 'figure', kind: 'bitmap', caption: 'A tree', ...made };
const tab: Resource = {
  id: 'tab', typeId: 'table', kind: 'table', caption: 'Values', ...made,
  table: { model: { headerRowCount: 1, rows: [[{ content: 'Name' }, { content: 'Mass' }], [{ content: 'Salt' }, { content: 'Ten' }]] } },
} as Resource;

async function book(markdown: string | string[], config: PostextConfig = {}, resources: Resource[] = [map, tree, tab]) {
  const chapters = [markdown].flat().map((m, i) => ({ id: `${i}`, markdown: m }));
  const r = await renderToBrf({ chapters, config: { locale: 'en', ...config }, resources, lang: 'en' });
  // The last line of a page has its number.
  const text = r.pages.flatMap((p) => p.slice(0, -1)).map(brailleAscii).join(' ').replace(/\s+/g, ' ').trim();
  return { ...r, text };
}

/** Each of the words is written once, in this order. */
async function inOrder(markdown: string | string[], words: string[], config?: PostextConfig, resources?: Resource[]) {
  const { text } = await book(markdown, config, resources);
  const at = words.map((w) => {
    expect(text.split(cells(w)), `${w} in ${text}`).toHaveLength(2);
    return text.indexOf(cells(w));
  });
  expect(at, text).toEqual([...at].sort((a, b) => a - b));
}

describe('figures and tables placed from a reference', () => {
  it('writes each once, after the block with its first reference', async () => {
    await inOrder('One :ref{id="map"} and :ref{id="tab"}.\n\nTwo :ref{id="map"}.', ['One', 'A map. Roads', 'A source.', 'Values', 'Salt', 'Ten', 'Two']);
    await inOrder(['One :ref{id="map"}.\n\nTwo.', 'Three :ref{id="map"}.'], ['One', 'A map', 'Two', 'Three']);
  });

  it('leaves one with a place of its own there', async () => {
    await inOrder('One :ref{id="map"}.\n\nTwo.\n\n::resource{id="map"}\n\nLast.', ['One', 'Two', 'A map', 'Last']);
    await inOrder(['One :ref{id="map"}.\n\nTwo.', 'Three.\n\n::resource{id="map"}'], ['One', 'Two', 'Three', 'A map']);
  });

  it.each([
    ['a list', '- One :ref{id="map"}\n- Two\n\nLast.', ['One', 'Two', 'A map', 'Last']],
    ['a heading', '# One :ref{id="map"}\n\nTwo.\n\nLast.', ['One', 'Two', 'A map', 'Last']],
    ['a box', ':::callout\nOne :ref{id="map"}.\n\nTwo.\n:::\n\nLast.', ['One', 'Two', 'A map', 'Last']],
    ['a quotation', '> One :ref{id="map"}.\n\nLast.', ['One', 'A map', 'Last']],
    ['a verse', ':::verse\nOne :ref{id="map"}\nTwo\n:::\n\nLast.', ['One', 'Two', 'A map', 'Last']],
    ['a paragraph with a formula', 'One :ref{id="map"}\n$$\nx\n$$\ntwo.\n\nLast.', ['One', 'two', 'A map', 'Last']],
  ])('places one cited in %s', async (_, markdown, words) => {
    await inOrder(markdown, words);
  });

  it('places one cited in a note only where the notes end the chapter', async () => {
    const markdown = 'One[^n].\n\nTwo.\n\n[^n]: Three :ref{id="map"}.';
    await inOrder(markdown, ['One', 'Two', 'Three', 'A map'], { footnotes: { placement: 'chapterEnd' } });
    expect((await book(markdown)).text).not.toContain(cells('A map'));
  });

  it('does not write one that the print does not place', async () => {
    const here = { ...map, placement: { position: 'here' } } as Resource;
    expect((await book('One :ref{id="map"}.', {}, [here])).text).not.toContain(cells('A map'));
    expect((await book('One [a link](#map).')).text).not.toContain(cells('A map'));
  });

  it('keeps the numbers of the print, and those of short references', async () => {
    const r = await book('One :ref{id="tree"} and :ref{id="map"}.');
    expect(r.text).toContain(cells('One Fig. 1 and Fig. 2.'));
    expect(r.text).toContain(cells('Figure 2: A map'));
    expect((await book('One @fig:tree.', { markdown: { compat: 'gfm' } } as PostextConfig)).text).toContain(cells('One Fig. 1.'));
  });

  it('writes the images and the diagrams of the Markdown', async () => {
    const file = { ...map, bitmap: { fileId: 'p.png', format: 'png', width: 40, height: 20 } } as Resource;
    await inOrder('One.\n\n![Hills](p.png "A title")\n\nLast.', ['One', 'A title. Hills', 'Last'], {}, [file]);
    await inOrder('One.\n\n```mermaid {#flow caption="A flow" alt="A to B"}\ngraph TD; A-->B\n```\n\nLast.', ['One', 'A flow. A to B', 'Last']);
  });

  it('tells what a composed page shows and braille has no place for', async () => {
    const config = {
      pageTemplates: [{ id: 't', frames: [{ name: 'main', flow: true }], decoration: { elements: [{ id: 'art', kind: 'image', resourceId: 'map', placement: { anchor: { to: 'page' } } }] } }],
    } as unknown as PostextConfig;
    const page = '::::page{template="t"}\nFlow :ref{id="tree"}.\n::::';
    const told = await book(page, config);
    expect(told.text).toContain(cells('A tree'));
    expect(told.warnings.map((w) => w.message)).toEqual(['The pictures of the design of a page are left out of the braille edition']);
    // One without a description is an ornament.
    expect((await book(page, config, [{ ...map, altText: undefined }, tree])).warnings).toEqual([]);
  });

  it('writes a figure that floats at its first place only', async () => {
    await inOrder('One.\n\n::resource{id="map"}\n\nTwo.\n\n::resource{id="map"}\n\nLast.', ['One', 'A map', 'Two', 'Last']);
    // The print sets this one wherever a block stands.
    const here = { ...map, placement: { position: 'here' } } as Resource;
    const twice = await book('::resource{id="map"}\n\n::resource{id="map"}', {}, [here]);
    expect(twice.text.split(cells('A map'))).toHaveLength(3);
  });

  it('writes the words that a figure gives its resource', async () => {
    const { text } = await book(':::figure{resource="map" caption="Mine" alt="Hills"}\n:::');
    expect(text).toContain(cells('Mine. Hills'));
    expect(text).not.toContain(cells('A map'));
  });

  it('tells of labels, of pictures in cells and of the pictures of a design', async () => {
    const messages = async (...args: Parameters<typeof book>): Promise<string[]> => (await book(...args)).warnings.map((w) => w.message);
    expect(await messages(':::figure{resource="map"}\n::label[Peak]{at="10,10"}\n:::')).toEqual(['The labels on a picture are left out of the braille edition']);
    const table = { ...tree, id: 'tab', typeId: 'table', kind: 'table', table: { model: { rows: [[{ content: 'A', image: { resourceId: 'map' } }]] } } } as unknown as Resource;
    expect(await messages('::resource{id="tab"}', {}, [map, table])).toEqual(['The pictures in the cells of a table are left out of the braille edition']);
    const slot = { elements: [{ id: 'art', kind: 'image', resourceId: '{attr.art}', placement: { anchor: { to: 'page' } } }] };
    const config = { headingStyles: [{ id: 'opener', advancedDesign: { enabled: true, slot } }] } as unknown as PostextConfig;
    expect(await messages('# One {style="opener" art="map"}\n\nTwo.', config)).toEqual(['The pictures of the design of a page are left out of the braille edition']);
    expect(await messages('# One {style="opener"}\n\nTwo.', config)).toEqual([]);
  });

  it('tells of a picture without words', async () => {
    const bare = { ...map, typeId: 'plain', caption: undefined, altText: undefined, note: undefined } as Resource;
    const { warnings } = await book('One.\n\n::resource{id="map"}', {}, [bare]);
    expect(warnings).toHaveLength(1);
    expect(warnings[0]!.message).toContain('"map" has no caption');
  });
});
