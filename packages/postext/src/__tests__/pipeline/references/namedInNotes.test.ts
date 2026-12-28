// What the notes at the end of a chapter name is numbered after the text
// (#2803), and the words of a `:::figure` cite in the place of those of its
// resource.
import { describe, expect, it } from 'vitest';
import { bookCitationContexts } from '../../../citations/context.js';
import { parseMarkdown } from '../../../parse/index.js';
import { notesAsPrinted } from '../../../pipeline/references/footnotes.js';
import type { Resource } from '../../../types.js';

describe('notesAsPrinted', () => {
  const blocks = parseMarkdown('# One\n\nA[^b] and[^a].\n\n[^a]: First.\n\n[^b]: Second[^c].\n\n[^c]: Third.\n\n# Two\n\nB[^a].');
  const text = (placement: string) => notesAsPrinted(blocks, placement).map((b) => b.text);

  it('puts the called notes after their chapter, in the order of the calls', () => {
    const printed = text('chapterEnd');
    const at = (word: string) => printed.findIndex((t) => t.includes(word));
    expect(at('Second')).toBeGreaterThan(at('A'));
    expect(at('First')).toBeGreaterThan(at('Second'));
    expect(at('Two')).toBeGreaterThan(at('First'));
    // Only another note calls it, so no page prints it.
    expect(at('Third')).toBe(-1);
  });

  it('leaves the blocks of a book with notes in its columns', () => {
    expect(notesAsPrinted(blocks, 'column')).toBe(blocks);
  });
});

describe('the words of a figure that cite', () => {
  const references = ['ann', 'bob'].map((id) => ({ id, type: 'book', title: id }));
  const resource: Pick<Resource, 'id' | 'caption' | 'note'> = { id: 'map', caption: 'Theirs [@ann]', note: 'By [@ann]' };
  const cited = (...chapters: string[]) =>
    bookCitationContexts(chapters.map((md) => ({ metadata: { references }, blocks: parseMarkdown(md) })), [resource])
      .map((c) => c.clusters.map((cluster) => cluster.items.map((i) => i.id).join()));

  it('take the place of those of the resource', () => {
    expect(cited('::resource{id="map"}')).toEqual([['ann', 'ann']]);
    expect(cited(':::figure{resource="map" caption="Mine [@bob]" note="Own"}\n:::')).toEqual([['bob']]);
    expect(cited(':::figure{resource="map" caption="Mine [@bob]"}\n:::')).toEqual([['bob', 'ann']]);
  });

  it('are those of each chapter', () => {
    const all = cited('::resource{id="map"}', ':::figure{resource="map" caption="Mine [@bob]" note="Own"}\n:::');
    expect(all.flat()).toEqual(expect.arrayContaining(['ann', 'bob']));
  });
});
