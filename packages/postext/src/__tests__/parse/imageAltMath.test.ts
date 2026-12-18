import { describe, it, expect } from 'vitest';
import { parseMarkdownWithIssues } from '../../parse/index.js';
import { extractInlineMath, mathFreeRanges } from '../../parse/inlineMath.js';
import type { ContentBlock } from '../../parse/types.js';

// #2430: a `$` in the alt text of an image (`![… $85/hr …](fig.svg)`) is a
// price, not the start of a formula, wherever the image stands; nor is one
// in a link destination.

const mathIssues = (md: string, gfm = true) =>
  parseMarkdownWithIssues(md, gfm ? { gfm: true } : undefined).issues.filter((i) => i.kind === 'unclosedMath');

const mathSpans = (blocks: ContentBlock[]): string[] =>
  blocks.flatMap((b) => (b.spans ?? []).filter((s) => s.math).map((s) => s.math!.tex));

describe('dollar signs in image alt text (#2430)', () => {
  const cases: Record<string, string> = {
    'alone on its line': 'Text before.\n\n![Costs at $85/hr rework.](fig.svg)\n\nAfter.',
    'right after a paragraph line': 'Text before.\n![Costs at $85/hr rework.](fig.svg)\n\nAfter.',
    'inside a list item': '- item\n  ![Costs at $85/hr](fig.svg)\n',
    'inside a blockquote': '> ![Costs at $85/hr](fig.svg)\n',
    'inside a sentence': 'See ![Costs from $5 to $10](fig.svg) here.',
    'with a title': 'Text.\n![Costs at $85/hr](fig.svg "Labour $ costs")\n',
  };
  for (const [name, md] of Object.entries(cases)) {
    it(`raises no unclosedMath and sets no formula: ${name}`, () => {
      for (const gfm of [true, false]) {
        const { blocks, issues } = parseMarkdownWithIssues(md, gfm ? { gfm: true } : undefined);
        expect(issues.filter((i) => i.kind === 'unclosedMath')).toEqual([]);
        expect(mathSpans(blocks)).toEqual([]);
      }
    });
  }

  it('keeps the alt text of a block image whole', () => {
    const { blocks } = parseMarkdownWithIssues('![Costs at $85/hr and $5 to $10.](fig.svg)', { gfm: true });
    const gfm = blocks[0]!.gfm as { construct: string; alt?: string };
    expect(gfm.construct).toBe('image');
    expect(gfm.alt).toBe('Costs at $85/hr and $5 to $10.');
  });

  it('still reads a formula beside the image', () => {
    const { blocks, issues } = parseMarkdownWithIssues('Then $x + y$ and ![Costs at $85/hr](fig.svg) and $z$.', { gfm: true });
    expect(issues).toEqual([]);
    expect(mathSpans(blocks)).toEqual(['x + y', 'z']);
  });

  it('still warns about a formula left open, which closes before an image', () => {
    expect(mathIssues('Real $x + y here.')).toHaveLength(1);
    const before = mathIssues('Open $x + ![a $b](fig.svg) after.');
    expect(before).toHaveLength(1);
    expect(before[0]!.sourceStart).toBe(5);
  });

  it('reads no formula in a link destination', () => {
    const { blocks, issues } = parseMarkdownWithIssues('A [price list](https://example.com/$5/list) and $a$.');
    expect(issues).toEqual([]);
    expect(mathSpans(blocks)).toEqual(['a']);
  });

  it('keeps a formula in a link label', () => {
    expect(mathSpans(parseMarkdownWithIssues('See [the case $n = 1$](#base).').blocks)).toEqual(['n = 1']);
  });
});

describe('mathFreeRanges', () => {
  it('covers whole images and link destinations', () => {
    const text = 'a ![x $1](p.svg) b [c](d$) e';
    const ranges = mathFreeRanges(text).map(([s, e]) => text.slice(s, e));
    expect(ranges).toEqual(['![x $1](p.svg)', 'd$)']);
  });

  it('passes over an image that does not close on its line', () => {
    const text = '![a $b\n](c)';
    // Only the destination is left: the image is not one across a line end.
    expect(mathFreeRanges(text).map(([s, e]) => text.slice(s, e))).toEqual(['c)']);
  });

  it('leaves text without images or links as it was', () => {
    const r = extractInlineMath('cost $x$ only', null, 0, 13);
    expect(r.maths.map((m) => m.tex)).toEqual(['x']);
    expect(r.cleaned).toBe('cost ￼ only');
  });
});
