import { describe, expect, it } from 'vitest';
import { applyDocxEdits } from './index.js';
import { buildFixture, editDocx, plainOf, withBreaks, type FragSpec } from './fixture.test-helper.js';

const target = { kind: 'markdown', chapter: 0 } as const;

function review(first: string, last: string, gap = ' ', left = 'the', right = 'coast') {
  const markdown = left + gap + right;
  const chapters = [{ id: 'one', markdown }];
  const at = left.length + gap.length;
  const head = plainOf(markdown, 0, left.length);
  const frags: FragSpec[] = [
    { block: 'body', role: 'body', target, part: 0, range: [0, left.length],
      plain: withBreaks(head, [{ after: head.text.length - 1 }]) },
    { block: 'body', role: 'body', target, part: 1, range: [at, markdown.length],
      plain: plainOf(markdown, at) },
  ];
  const { bytes } = buildFixture({ variant: 'formatted', chapters, frags, pages: [[0], [1]] });
  const saved = editDocx(bytes, body => body.replaceAll('<w:r><w:br/></w:r>', '')
    .replaceAll('>' + left + '<', '>' + first + '<').replaceAll('>' + right + '<', '>' + last + '<'));
  return applyDocxEdits(saved, { chapters });
}

describe('a closing justification break lost during a save (#2667)', () => {
  it.each([' ', '   ', '\t', '\n', '\u00a0'])('keeps the original source gap %j', gap => {
    const result = review('Sea🦉', 'land', gap, 'Sea🦉', 'land');
    expect(result.edits).toEqual([]);
    expect(result.chapters[0]!.markdown).toBe('Sea🦉' + gap + 'land');
  });
  it.each([['the', 'shore'], ['our', 'coast'], ['our', 'shore']])('retains the corrections in %s %s', (left, right) => {
    const result = review(left, right);
    expect(result.chapters[0]!.markdown).toBe(left + ' ' + right);
    expect(result.edits.every(e => e.status === 'applied')).toBe(true);
  });
  it.each([true, false])('distinguishes a split word from an authored hard break, hyphenated %s', hyphen => {
    const markdown = hyphen ? 'international' : 'inter\\\nnational';
    const chapters = [{ id: 'one', markdown }];
    const at = markdown.indexOf('national');
    const plain = withBreaks(plainOf('inter'), [{ after: 4, hyphen }]);
    if (!hyphen) plain.atoms.push({ at: 5, start: 5, end: at, kind: 'break' });
    const frags: FragSpec[] = [
      { block: 'body', role: 'body', target, part: 0, range: [0, at], plain },
      { block: 'body', role: 'body', target, part: 1, range: [at, markdown.length], plain: plainOf(markdown, at) },
    ];
    const { bytes } = buildFixture({ variant: 'formatted', chapters, frags, pages: [[0], [1]] });
    const saved = editDocx(bytes, body => body.replaceAll('<w:r><w:br/></w:r>', ''));
    const result = applyDocxEdits(saved, { chapters });
    expect(result.chapters[0]!.markdown).toBe('international');
    expect(result.edits).toHaveLength(hyphen ? 0 : 1);
  });
  it('still permits a real join inside one frame', () => {
    const markdown = 'day light';
    const chapters = [{ id: 'one', markdown }];
    const plain = withBreaks(plainOf('daylight'), [{ after: 2 }]);
    for (let i = 4; i < plain.map.length; i++) plain.map[i]!++;
    const frags: FragSpec[] = [{ block: 'body', role: 'body', target, part: 0, range: [0, markdown.length], plain }];
    const { bytes } = buildFixture({ variant: 'formatted', chapters, frags });
    const saved = editDocx(bytes, body => body.replaceAll('<w:r><w:br/></w:r>', ''));
    expect(applyDocxEdits(saved, { chapters }).chapters[0]!.markdown).toBe('daylight');
  });
});
