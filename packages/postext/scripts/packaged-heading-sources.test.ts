import { expect, it } from 'vitest';
import { parseMarkdown } from '../dist/index.js';

it('maps bare, quoted and shorthand heading attributes to their exact UTF-16 values', () => {
  for (const [attrs, name, word] of [
    ['author=Doe', 'author', 'Doe'],
    ['#id', 'id', 'id'],
    ['id=owl', 'id', 'owl'],
    ['draft', 'draft', 'draft'],
    ['author="J. Doe"', 'author', 'J. Doe'],
    ['author=old author=New', 'author', 'New'],
  ] as const) {
    const source = `# Title {${attrs}}`;
    const block = parseMarkdown(source)[0]!;
    const start = source.lastIndexOf(word);
    expect(block.attrSources).toEqual({ [name]: { start, end: start + word.length } });
    expect(block.attrs?.[name]).toBe(name === 'draft' ? '' : word);
    expect(block.sourceEnd).toBe('# Title'.length);
  }
  expect(parseMarkdown('# Title')[0]!.attrSources).toBeUndefined();
});

it('preserves the slot, the spelling of a flag and the last value after non-BMP text', () => {
  const source = 'Intro 🐚\r\n\r\n## 🦉 {#d author=Doe draft x="李 明" slot=spot}';
  const ranges = parseMarkdown(source).at(-1)!;
  const words = Object.entries(ranges.attrSources!).map(([k, r]) => [k, source.slice(r.start, r.end)]);
  expect(Object.fromEntries(words)).toEqual({ id: 'd', author: 'Doe', draft: 'draft', x: '李 明', slot: 'spot' });
  const start = source.indexOf('spot');
  expect(ranges.slot).toEqual({ name: 'spot', sourceStart: start, sourceEnd: start + 4 });
});
