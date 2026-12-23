import { describe, expect, it } from 'vitest';
import { facsimileDocx } from '../formatted/index.js';
import { build, config } from '../formatted/formatted.test-helper.js';
import { semanticDocx } from '../semantic/index.js';
import { buildFixture, editDocx, plainOf } from './fixture.test-helper.js';
import { applyDocxEdits } from './index.js';

describe.each(['book', 'plain', 'facsimile'] as const)('literal code in %s (#2648)', design => {
  it.each(['~~~', '```rust'])('retains the exact text of a %s listing on repeated review', async fence => {
    const markdown = ['Before.', '', fence, 'let count = 8;', 'needle', 'end', fence.slice(0, 3), '', 'After.'].join('\n');
    const chapter = { id: 'one', title: '', markdown };
    const chapters = [chapter];
    const cfg = config({ codeStyle: { fontFamily: 'monospace' } });
    const date = '2026-01-01T00:00:00Z';
    const file = design === 'facsimile'
      ? await facsimileDocx({ chapters, docs: [build(markdown, cfg)], date })
      : await semanticDocx({ chapters, design, config: cfg, date });
    expect(applyDocxEdits(file, { chapters }).edits).toEqual([]);
    for (const value of ['next', 'a[2]*x_y', '$a$ ~~b~~', '`a` + C:\\path']) {
      const current = markdown.replace('needle', value).replace('After.', 'Later.');
      const returned = editDocx(file, body => body.replace('needle', value).replace('After.', 'Later.'));
      const first = applyDocxEdits(returned, { chapters });
      expect(first.chapters[0]!.markdown).toBe(current);
      expect(first.edits.every(e => e.status === 'applied' && e.kind === 'text')).toBe(true);
      const again = applyDocxEdits(returned, { chapters: [{ ...chapter, markdown: current }] });
      expect(again.edits).toEqual([]);
      expect(again.changed).toBe(false);
    }
  });
});

it('tells a monospaced word in prose from listing text in the same file', () => {
  const chapters = [{ id: 'one', title: '', markdown: '~~~\nInside\n~~~\n\nOutside' }];
  const target = { kind: 'markdown', chapter: 0 } as const;
  const { bytes } = buildFixture({
    variant: 'semantic', chapters, frags: [
      { block: 'a', part: 0, target, role: 'code:rust', range: [4, 10], plain: plainOf(chapters[0]!.markdown, 4, 10) },
      { block: 'b', part: 0, target, role: 'body', range: [16, 23], plain: plainOf(chapters[0]!.markdown, 16) },
    ],
  });
  const returned = editDocx(bytes, body => body.replaceAll('<w:r>', '<w:r><w:rPr><w:rFonts w:ascii="Courier New"/></w:rPr>'));
  const r = applyDocxEdits(returned, { chapters });
  expect(r.chapters[0]!.markdown).toBe('~~~\nInside\n~~~\n\n`Outside`');
  expect(r.edits).toHaveLength(1);
});

it('preserves listing whitespace, punctuation and hard line breaks', () => {
  const markdown = '~~~\nfirst  second\n~~~';
  const chapters = [{ id: 'one', title: '', markdown }];
  const plain = plainOf('first second');
  plain.map = [...Array(13).keys()].map(i => i + 4);
  plain.text = 'first  second';
  plain.flags.push('');
  plain.hrefs.push(undefined);
  const { bytes } = buildFixture({ variant: 'semantic', chapters, frags: [
    { block: 'a', part: 0, target: { kind: 'markdown', chapter: 0 }, range: [4, 17], plain, role: 'code' },
  ] });
  const file = editDocx(bytes, xml => xml.replace('first  second', 'first  </w:t><w:br/><w:t>second'));
  const r = applyDocxEdits(file, { chapters });
  expect(r.chapters[0]!.markdown).toBe('~~~\nfirst  \nsecond\n~~~');
});
