import { describe, expect, it } from 'vitest';
import { parseMarkdownWithIssues } from '../../parse/index.js';
import { build, config } from '../formatted/formatted.test-helper.js';
import { facsimileDocx } from '../formatted/index.js';
import { exportDocx, exportProblems } from '../semantic/fixtures/harness.js';
import { buildFixture, editDocx, plainOf, withBreaks } from './fixture.test-helper.js';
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

it.each(['formatted', 'semantic'] as const)('checks protected line endings in a %s proof', variant => {
  // A 1.x worksheet marked exercise answers as a callout, with no
  // editable title. A change of alignment starts a new Word paragraph.
  const markdown = 'Versickerung';
  const chapters = [{ id: 'one', title: '', markdown }];
  const target = { kind: 'markdown', chapter: 0 } as const;
  const plain = withBreaks(plainOf(markdown), [{ after: 2, hyphen: true }, { after: 10 }]);
  const { bytes } = buildFixture({ variant, chapters, frags: [
    { block: 'row', part: 0, role: 'callout', target, plain, range: [0, markdown.length] },
  ] });
  const review = (change: (s: string) => string) => applyDocxEdits(editDocx(bytes, xml => change(
    xml.replaceAll('sickerun</w:t></w:r><w:r><w:br/></w:r>', 'sickerun</w:t></w:r></w:p><w:p>'),
  )), { chapters });
  const rejected = [{ status: 'rejected', reason: 'ambiguous-callout-map' }];
  const same = review(s => s);
  expect(same.edits).toMatchObject(variant === 'formatted' ? [] : rejected);
  for (const edit of [review(s => s.replaceAll('sickerun', 'sickern')), review(s => s.replaceAll('</w:p><w:p>', ''))]) {
    expect(edit.edits).toMatchObject(rejected);
    expect(edit.chapters[0]!.markdown).toBe(markdown);
  }
});

describe('fixed titles in capitals (#2651)', () => {
  it.each([
    ['Straße coast', 'STRAßE COAST', 'STRAxE COAST', 'Straxe coast'],
    ['The coast', 'THE COAST', 'THE BAY', 'The BAY'],
    ['Café', 'CAFÉ', 'CAxÉ', 'Caxé'],
    ['Καλημέρα', 'ΚΑΛΗΜΕΡΑ', 'ΚΑΛΗxΕΡΑ', 'Καληxέρα'],
    ['Cafe 🦉', 'CAFE 🦉', 'CAFE 🍋', 'Cafe 🍋'],
  ])('preserves untouched letters of %s', (raw, painted, corrected, expected) => {
    const markdown = box.replace('At the bend', raw);
    const chapters = [{ id: 'one', title: '', markdown }];
    const start = markdown.indexOf(raw);
    const end = start + raw.length;
    const plain = plainOf(markdown, start, end);
    plain.text = painted;
    const { bytes } = buildFixture({
      variant: 'formatted', chapters, frags: [{
        block: 'call', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [start, end], role: 'callout', plain,
      }],
    });
    const file = editDocx(bytes, xml => xml.replace(painted, corrected));
    const review = applyDocxEdits(file, { chapters });
    expect(review.chapters[0]!.markdown).toBe(markdown.replace(raw, expected));
    expect(review.edits).toHaveLength(1);
    expect(review.edits[0]!.status).toBe('applied');
    const changed = markdown.replace(raw, 'Local');
    const stale = applyDocxEdits(file, { chapters: [{ ...chapters[0]!, markdown: changed }] });
    expect(stale.chapters[0]!.markdown).toBe(changed);
    expect(stale.edits[0]!.reason).toBe('changed-since-export');
  });
});

it('cannot recover a mixed title by guessing the case of individual letters', () => {
  const markdown = box.replace('At the bend', 'Straße coast');
  const chapters = [{ id: 'one', title: '', markdown }];
  const start = markdown.indexOf('Straße');
  const end = start + 'Straße coast'.length;
  const plain = plainOf(markdown, start, end);
  plain.text = 'STRAßE Xoast';
  const { bytes } = buildFixture({
    variant: 'formatted', chapters, frags: [{
      block: 'call', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [start, end], role: 'callout', plain,
    }],
  });
  const result = applyDocxEdits(editDocx(bytes, xml => xml.replace('STRAßE Xoast', 'SHORE Xoast')), { chapters });
  expect(result.chapters[0]!.markdown).toBe(markdown);
  expect(result.edits[0]!.reason).toBe('ambiguous-callout-map');
});
