import { describe, expect, it } from 'vitest';
import { parseMarkdownWithIssues } from '../../parse/index.js';
import { build, config } from '../formatted/formatted.test-helper.js';
import { facsimileDocx } from '../formatted/index.js';
import { exportDocx, exportProblems } from '../semantic/fixtures/harness.js';
import { buildFixture, editDocx, plainOf } from './fixture.test-helper.js';
import { applyDocxEdits } from './index.js';

const designs = ['book', 'plain', 'facsimile'] as const;
const box = ':::callout{type="aside" title="At the bend"}\nInside.\n:::\n\nAfter.';

async function print(source: string, design: typeof designs[number]) {
  const chapters = [{ id: 'ch1', title: 'Chapter 1', markdown: source }];
  const cfg = config({ calloutStyles: [{ id: 'aside', title: '' }] });
  const bytes = design === 'facsimile'
    ? await facsimileDocx({ chapters, docs: [build(source, cfg)], date: '2026-01-01T00:00:00Z' })
    : (await exportDocx([source], { design, config: cfg })).bytes;
  return (value: string, live = source) => {
    const file = editDocx(bytes, body => body.replace(/<w:t\b[^>]*>[^<]*<\/w:t>/g,
      run => run.replace('At the bend', value).replace('After.', 'Later.')));
    return applyDocxEdits(file, { chapters: [{ ...chapters[0]!, markdown: live }] });
  };
}

describe.each(designs)('callout properties in %s (#2646)', design => {
  it('preserves the rest of the line and reparses the reviewed title', async () => {
    const review = await print(box, design);
    for (const [typed, expected] of [['', ''], ['A "day"', 'A “day”'], ['New *edge*', 'New *edge*'], ['A}B', null]] as const) {
      const result = review(typed);
      const markdown = result.chapters[0]!.markdown;
      const title = expected ?? 'At the bend';
      expect(markdown).toBe(box.replace('At the bend', title).replace('After.', 'Later.'));
      expect(parseMarkdownWithIssues(markdown).blocks[0]!.containerAttrs?.title).toBe(title);
      expect(result.edits.some(e => e.reason === 'callout-syntax')).toBe(expected === null);
    }
  });

  it('distinguishes a preceding insertion from a different owner or token', async () => {
    const review = await print(box, design);
    const before = 'Added 🦉.\n\n';
    expect(review('Port', before + box).chapters[0]!.markdown).toBe(before + box.replace('At the bend', 'Port').replace('After.', 'Later.'));
    for (const live of [box.replace('aside', 'other'), box.replace('title=', 'label='),
      box.replace('callout', 'paragraphs'), box.replace('"At the bend"', "'At the bend'")]) {
      const result = review('Port', live);
      expect(result.chapters[0]!.markdown).toBe(live.replace('After.', 'Later.'));
      expect(result.edits.some(e => e.reason === 'changed-since-export')).toBe(true);
    }
  });
});

it.each(['book', 'plain'] as const)('uses the parser-selected title in %s instead of the first matching string', async design => {
  const source = '---\ntitle: 🦉\n---\n\n:::callout{type="aside" title="Old" title＝「The 🦉 sea」}\nInside.\n:::';
  const file = await exportDocx([source], { design });
  expect(exportProblems(file, [source])).toEqual([]);
  const title = file.map.fragments.find(f => f.role === 'attr:callout:title')!;
  expect(title.text).toBe('The 🦉 sea');
  expect(title.range).toEqual([source.indexOf('The 🦉 sea'), source.indexOf('」')]);
  const chapters = [{ id: 'ch1', title: 'Chapter 1', markdown: source }];
  const result = applyDocxEdits(editDocx(file.bytes, xml => xml.replace('>The 🦉 sea<', '>Lake<')), { chapters });
  expect(result.chapters[0]!.markdown).toBe(source.replace('The 🦉 sea', 'Lake'));
});

it('arbitrates repeated titles and rejects a property over a body paragraph', () => {
  const target = { kind: 'markdown', chapter: 0 } as const;
  const chapters = [{ id: 'one', title: '', markdown: box }];
  const frags = ['At the bend', 'At the bend', 'Inside.'].map((value, i) => {
    const start = box.indexOf(value);
    const end = start + value.length;
    return { block: 'same', part: i, role: 'callout', target, plain: plainOf(box, start, end), range: [start, end] as [number, number] };
  });
  const { bytes } = buildFixture({ variant: 'semantic', chapters, frags });
  const file = editDocx(bytes, xml => xml.replace('At the bend', 'North').replace('At the bend', 'South').replace('Inside.', 'Outside.'));
  const result = applyDocxEdits(file, { chapters });
  expect(result.chapters[0]!.markdown).toBe(box);
  expect(result.edits.filter(e => e.reason === 'callout-copies')).toHaveLength(2);
  expect(result.edits.some(e => e.reason === 'ambiguous-callout-map')).toBe(true);
});
