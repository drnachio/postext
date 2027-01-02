// The number and the title of a `:::part` in a braille edition, and the
// figures that only a note names (#2803).
import { describe, expect, it } from 'vitest';
import { BRAILLE_TABLES, brailleAscii, renderToBrf, translateText } from '../../braille/index.js';
import type { PostextConfig, Resource } from '../../types.js';

const cells = (text: string): string => brailleAscii(translateText(text, { table: BRAILLE_TABLES.ueb, grade: 1 })).trim();
const figure = (id: string): Resource => ({ id, typeId: 'figure', kind: 'bitmap', caption: `The ${id}`, createdAt: 0, updatedAt: 0 });
const words = (id: string, content: string) => ({ id, kind: 'text', content, placement: { anchor: { to: 'page', edge: 'top-left' } } });
const design = (...elements: object[]) => ({ parts: { design: { elements } } }) as unknown as PostextConfig;

/** The lines of the book, without those that are empty or have the number of a page. */
async function lines(markdown: string, config: PostextConfig = {}): Promise<string[]> {
  const r = await renderToBrf({ chapters: [{ id: 'a', markdown }], config: { locale: 'en', ...config }, resources: [figure('map'), figure('tree')], lang: 'en' });
  return r.pages.flatMap((p) => p.slice(0, -1)).map((l) => brailleAscii(l).trim()).filter(Boolean);
}

describe('parts in braille', () => {
  const part = ':::part{number="II" title="The river"}\nFirst.\n:::\n\nText.';

  it('writes the number and the title of the page of a part before its words', async () => {
    expect(await lines(part)).toEqual([cells('II The river'), cells('First.'), cells('Text.')]);
    expect(await lines(':::part{title="After \\\\ all"}\n:::\n\nText.')).toEqual([cells('After all'), cells('Text.')]);
  });

  it('writes each text of the design that names one of them', async () => {
    const own = design(words('a', 'Part {number}'), words('b', '{titleText}'), words('c', 'A book'));
    expect(await lines(part, own)).toEqual([cells('Part II'), cells('The river'), cells('First.'), cells('Text.')]);
    expect(await lines(part, design(words('b', '{titleText}')))).toEqual([cells('The river'), cells('First.'), cells('Text.')]);
  });

  it('writes nothing for a part without a page', async () => {
    expect(await lines(part, { parts: { page: false } })).not.toContain(cells('II The river'));
    const withoutPage = ':::part{number="II" title="The river" page=false}\nFirst.\n:::\n\nText.';
    expect(await lines(withoutPage)).toEqual([cells('First.'), cells('Text.')]);
  });
});

describe('figures of notes in braille', () => {
  it('numbers those of the last notes in the order of the calls', async () => {
    const md = 'One[^b] two[^a].\n\n[^a]: A :ref{id="map"}.\n\n[^b]: B :ref{id="tree"}.';
    const text = (await lines(md, { footnotes: { placement: 'chapterEnd' } })).join(' ');
    expect(text).toContain(cells('B Fig. 1.'));
    expect(text).toContain(cells('A Fig. 2.'));
  });

  it('says that one of a note in a column has no number', async () => {
    const text = (await lines('One[^a].\n\n[^a]: A :ref{id="map"}.')).join(' ');
    expect(text).toContain(`${cells('A Fig.')} 8`);
  });
});
