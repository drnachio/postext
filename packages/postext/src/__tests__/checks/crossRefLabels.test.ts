import { describe, expect, it } from 'vitest';
import { bookCrossRefTargets, crossRefLabelIssues } from '../../checks/crossRefLabels.js';
import type { PostextConfig, Resource } from '../../types.js';

const picture = (id: string): Resource => ({
  id, typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, altText: id, caption: id,
  bitmap: { fileId: `${id}.png`, format: 'png', width: 200, height: 100 },
});
const table = (id: string): Resource => ({
  id, typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0, caption: id,
  table: { model: { headerRowCount: 1, rows: [[{ content: 'A', isHeader: true }], [{ content: '1' }]] } },
});

const resources = [picture('map'), picture('plan'), table('rates')];
const config: PostextConfig = { headings: { levels: [{ level: 1, numberingTemplate: '{1}' }, { level: 2, numberingTemplate: '{1}.{2}' }] } } as PostextConfig;

const chapters = [
  { markdown: '---\ntitle: Book\n---\n\n# One {#ch-one}\n\nSee :ref{id="map"} and :ref{id="plan"}.\n\n## Method {#sec-method}\n\nText.\n' },
  {
    markdown: [
      '# Two',
      '',
      'Tables: :ref{id="rates"}.',
      '',
      'As [Figure 1.1](#map) shows, and [Figure 1.3](#plan) does not.', // line 5: plan is 1.2
      '',
      'The words :ref{id="map" text="Fig. 1.2"} disagree.', // line 7
      '',
      'Read [Table 1.2](#plan) again.', // line 9: plan is a figure
      '',
      'See [section 1.1](#sec-method) and [section 1.2](#sec-method).', // line 11
      '',
      'Figure :ref{id="rates" style=number} is a table.', // line 13
      '',
      '```md',
      '[Figure 9.9](#map)',
      '```',
      '',
      'In `[Figure 9.9](#map)` code.',
      '',
      'Back in [3 cases](#map), [the map](#map), [Figure 1.1a](#nowhere), [Figure 1–1](#map).',
    ].join('\n'),
  },
];

const lineOf = (text: string, offset: number) => text.slice(0, offset).split('\n').length;

describe('crossRefLabelIssues', () => {
  const targets = bookCrossRefTargets(chapters, config, resources);

  it('numbers the targets as the book does', () => {
    expect(targets.byId.get('map')).toMatchObject({ kind: 'resource', number: '1.1', prefix: 'Figure', chapter: 0 });
    expect(targets.byId.get('plan')).toMatchObject({ number: '1.2' });
    expect(targets.byId.get('rates')).toMatchObject({ number: '2.1', typeId: 'table' });
    expect(targets.byId.get('sec-method')).toMatchObject({ kind: 'heading', number: '1.1' });
  });

  it('reports the words that name another number or type, with their place', () => {
    const issues = crossRefLabelIssues(chapters, targets);
    const found = issues.map((i) => ({ kind: i.kind, line: lineOf(chapters[i.chapter]!.markdown, i.sourceStart), written: i.written, expected: i.expected, id: i.id }));
    expect(found).toEqual([
      { kind: 'numberMismatch', line: 5, written: 'Figure 1.3', expected: 'Figure 1.2', id: 'plan' },
      { kind: 'numberMismatch', line: 7, written: 'Fig. 1.2', expected: 'Figure 1.1', id: 'map' },
      { kind: 'typeMismatch', line: 9, written: 'Table 1.2', expected: 'Figure 1.2', id: 'plan' },
      { kind: 'numberMismatch', line: 11, written: 'section 1.2', expected: '1.1', id: 'sec-method' },
      { kind: 'typeMismatch', line: 13, written: 'Figure', expected: 'Table 2.1', id: 'rates' },
    ]);
  });

  it('leaves a book whose words agree alone', () => {
    const clean = [{ markdown: '# One\n\nSee :ref{id="map"}, [Figure 1.1](#map) and [fig. 1.1](#map).\n' }];
    expect(crossRefLabelIssues(clean, bookCrossRefTargets(clean, config, resources))).toEqual([]);
  });
});
