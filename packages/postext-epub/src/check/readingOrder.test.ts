import { describe, expect, it } from 'vitest';
import type { Resource } from 'postext';
import { baseConfig, layOut, layOutBook } from '../reflowable/__tests__/vdt.js';
import { epubReadingOrderIssues } from './readingOrder.js';

// #2414: what a reflowable EPUB reads between two parts of one sentence,
// and the headings that skip a level, each with its place in the source.

const PNG = 'map.png';
const picture: Resource = {
  id: 'map', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, altText: 'A map', caption: 'The map',
  bitmap: { fileId: PNG, format: 'png', width: 200, height: 100 },
};

const plan: Resource = { ...picture, id: 'plan', altText: 'A plan', caption: 'The plan', bitmap: { ...picture.bitmap!, fileId: 'plan.png' } };

const lineOf = (markdown: string, offset: number | undefined) => (offset === undefined ? undefined : markdown.slice(0, offset).split('\n').length);

describe('epubReadingOrderIssues', () => {
  it('finds a box and a figure set in the middle of a sentence', () => {
    const md = [
      '# Results', // 1
      '',
      'The measurements we took over the three summers show that', // 3
      '',
      ':::callout{title="Note"}', // 5
      'A sidebar on the instruments.',
      ':::',
      '',
      'the river rose every year.', // 9
      '',
      'A whole sentence ends here.', // 11
      '',
      '::resource{id="map"}', // 13
      '',
      'Another sentence starts here.', // 15
      '',
      'This paragraph runs on past', // 17
      '',
      '::resource{id="plan"}',
      '',
      'its figure, and the figure cuts it.', // 21
    ].join('\n');
    const issues = epubReadingOrderIssues([layOut(md, baseConfig, [picture, plan])]);
    expect(issues.map((i) => ({ kind: i.kind, line: lineOf(md, i.sourceStart), ...(i.kind === 'interruptedParagraph' ? { what: i.interruption, after: i.after } : {}) }))).toEqual([
      { kind: 'interruptedParagraph', line: 5, what: 'box', after: 'the river rose every year.' },
      { kind: 'interruptedParagraph', line: 21, what: 'figure', after: 'its figure, and the figure cuts it.' },
    ]);
  });

  it('finds a heading that skips a level, in the chapter it is in', () => {
    const one = '# One\n\nText.\n\n## Two\n\nText.\n';
    const two = '# Three\n\nText.\n\n### Five\n\nText.\n\n#### Six\n\nText.\n';
    const issues = epubReadingOrderIssues(layOutBook([one, two]));
    expect(issues).toHaveLength(1);
    expect(issues[0]).toMatchObject({ kind: 'headingSkip', doc: 1, from: 1, to: 3, text: 'Five' });
    expect(lineOf(two, issues[0]!.sourceStart)).toBe(5);
  });

  it('has nothing to say about a book read in order', () => {
    const md = '# One\n\nA paragraph that ends.\n\n:::callout\nA box.\n:::\n\nAnother one.\n\n## Two\n\nText:\n\n::resource{id="map"}\n\nwhich the list introduces.\n';
    expect(epubReadingOrderIssues([layOut(md, baseConfig, [picture])])).toEqual([]);
  });
});
