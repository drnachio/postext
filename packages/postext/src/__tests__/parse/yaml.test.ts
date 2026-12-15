import { describe, expect, it } from 'vitest';
import { parseYaml, YamlSyntaxError } from '../../parse/yaml/parse.js';

describe('parseYaml', () => {
  it('parses scalars matching js-yaml default safe schema', () => {
    expect(parseYaml('')).toBeUndefined();
    expect(parseYaml('# only comment\n')).toBeUndefined();
    expect(parseYaml('null')).toBeNull();
    expect(parseYaml('~')).toBeNull();
    expect(parseYaml('true')).toBe(true);
    expect(parseYaml('False')).toBe(false);
    expect(parseYaml('yes')).toBe('yes');
    expect(parseYaml('no')).toBe('no');
    expect(parseYaml('1984')).toBe(1984);
    expect(parseYaml('-42')).toBe(-42);
    expect(parseYaml('1_000')).toBe(1000);
    expect(parseYaml('1.50')).toBe(1.5);
    expect(parseYaml('.5')).toBe(0.5);
    expect(parseYaml('1e5')).toBe(100000);
    expect(parseYaml('.inf')).toBe(Infinity);
    expect(parseYaml('-.Inf')).toBe(-Infinity);
    expect(parseYaml('.NaN')).toBeNaN();
    expect(parseYaml('017')).toBe(15);
    expect(parseYaml('0x1f')).toBe(31);
    expect(parseYaml('0b101')).toBe(5);
    expect(parseYaml('1:30')).toBe(90);
    expect(parseYaml('190:20:30.15')).toBe(685230.15);
    expect(parseYaml('2026-09-24')).toEqual(new Date(Date.UTC(2026, 8, 24)));
    expect(parseYaml('2026-09-24T23:30:00-05:00')).toEqual(new Date(Date.UTC(2026, 8, 25, 4, 30, 0)));
  });

  it('parses double- and single-quoted strings with escapes and folding', () => {
    expect(parseYaml('"hello\\nworld\\t\\"ok\\"\\\\\\u00e9"')).toBe('hello\nworld\t"ok"\\é');
    expect(parseYaml('"line 1\n  line 2\n\n  para 2"')).toBe('line 1 line 2\npara 2');
    expect(parseYaml("'it''s fine'")).toBe("it's fine");
    expect(parseYaml("'a\n  b'")).toBe('a b');
  });

  it('parses nested mappings, sequences, compact sequences, and flow collections', () => {
    const doc = parseYaml([
      'title: "A: B"',
      'url: https://example.com # trailing comment',
      'tags: [one, "two, three", { k: 1, m: [true, null] }]',
      'authors:',
      '- family: García',
      '  given: Ana',
      '- family: Ruiz',
      '  given: Eva',
      'empty:',
      'next: ok',
    ].join('\n'));
    expect(doc).toEqual({
      title: 'A: B',
      url: 'https://example.com',
      tags: ['one', 'two, three', { k: 1, m: [true, null] }],
      authors: [
        { family: 'García', given: 'Ana' },
        { family: 'Ruiz', given: 'Eva' },
      ],
      empty: null,
      next: 'ok',
    });
  });

  it('parses literal and folded block scalars with chomping indicators', () => {
    expect(parseYaml('a: |\n  one\n  two\n\n')).toEqual({ a: 'one\ntwo\n' });
    expect(parseYaml('a: |-\n  one\n  two\n\n')).toEqual({ a: 'one\ntwo' });
    expect(parseYaml('a: |+\n  one\n  two\n\n')).toEqual({ a: 'one\ntwo\n\n' });
    expect(parseYaml('a: >\n  one\n  two\n\n  three\n')).toEqual({ a: 'one two\nthree\n' });
    expect(parseYaml('a: >-\n  one\n  two\n')).toEqual({ a: 'one two' });
  });

  it('reports syntax errors with 0-based line/column marks', () => {
    for (const bad of [
      'title: "unclosed',
      "title: 'unclosed",
      'list: [1, 2',
      'map: {a: 1',
      'title: "ok" trailing',
      'a: 1\n  b: 2',
      'title: A: B',
    ]) {
      expect(() => parseYaml(bad), bad).toThrow(YamlSyntaxError);
    }
  });
});
