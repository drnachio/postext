import { describe, expect, it } from 'vitest';
import { escapeLine, escapeText } from '../index.js';
import { blocks, edit, type } from './kit.js';

// #1801: brackets, the mark of an image, a directive's colon and the
// backslash typed on the page show as what was typed.

describe('typed one character at a time', () => {
  const rows: [typed: string, markdown: string][] = [
    ['[a](b)', 'x [a\\](b)|'],
    ['![a](b)', 'x ![a\\](b)|'],
    ['a[^1]', 'x a[^1\\]|'],
    [':ref{id="f"}', 'x \\:ref{id="f"}|'],
    [':index[k]', 'x :index[k\\]|'],
    [':chip[y]', 'x :chip[y\\]|'],
    [':mark[y]{style="a"}', 'x :mark[y\\]{style="a"}|'],
    ['[@key]', 'x [\\@key]|'],
    ['a: b, 10:30, see [1] and [2]!', 'x a: b, 10:30, see [1] and [2]!|'],
    ['\\[a](b)', 'x \\\\[a\\](b)|'],
    ['C:\\dir\\file', 'x C:\\dir\\file|'],
    ['a\\ b', 'x a\\ b|'],
    ['\\*a*', 'x \\\\*a\\*|'],
  ];
  it.each(rows)('%s', (typed, markdown) => {
    const out = type('x |', typed);
    expect(out).toBe(markdown);
    expect(blocks(out)).toEqual([`p: x ${typed}`]);
  });

  it('a backslash at the end of a paragraph that another follows', () => {
    const out = type('end|\n\nTwo', '\\');
    expect(out).toBe('end\\\\\\|\n\nTwo');
    expect(blocks(out)).toEqual(['p: end\\', 'p: Two']);
    // A letter after it: the backslash is written once again.
    const more = type(out, 'a');
    expect(more).toBe('end\\a|\n\nTwo');
    expect(blocks(more)).toEqual(['p: end\\a', 'p: Two']);
    // A mark after it: twice, and the mark behind its own.
    const star = type(type(out, '*'), 'b*');
    expect(blocks(star)).toEqual(['p: end\\*b*', 'p: Two']);
  });

  it('a mark typed before a link that is there', () => {
    const out = edit('see |[a](b)', 'insertText', '!')!;
    expect(out).toBe('see \\!|[a](b)');
    expect(blocks(out)).toEqual(['p: see !a']);
    // A colon before a word is a colon; before a directive that would
    // be read, the brackets after it are the text they were.
    expect(edit('a |index', 'insertText', ':')).toBe('a :|index');
    const colon = edit('a |index[k]', 'insertText', ':')!;
    expect(colon).toBe('a :|index\\[k\\]');
    expect(blocks(colon)).toEqual(['p: a :index[k]']);
  });

  it('a backslash typed before a mark, a space and a letter that are there', () => {
    expect(edit('a |*b* c', 'insertText', '\\')).toBe('a \\\\|*b* c');
    expect(blocks('a \\\\*b* c')).toEqual(['p: a \\<i>b</i> c']);
    expect(edit('a| b', 'insertText', '\\')).toBe('a\\| b');
    expect(edit('a\\| b', 'insertText', '\\')).toBe('a\\\\\\| b');
    expect(blocks('a\\\\\\ b')).toEqual(['p: a\\\\ b']);
    expect(edit('a|b', 'insertText', '\\')).toBe('a\\|b');
  });
});

describe('deleting beside a backslash', () => {
  it('the backslash is written again by what follows it now', () => {
    // The letter between the backslash and a mark goes.
    const out = edit('a \\x|*b* c', 'deleteContentBackward')!;
    expect(out).toBe('a \\\\|*b* c');
    expect(blocks(out)).toEqual(['p: a \\<i>b</i> c']);
    // What stood after it goes, and it ends the paragraph.
    const end = edit('end\\a|\n\nTwo', 'deleteContentBackward')!;
    expect(end).toBe('end\\\\\\|\n\nTwo');
    expect(blocks(end)).toEqual(['p: end\\', 'p: Two']);
  });

  it('a backslash written twice or three times goes whole', () => {
    expect(edit('a \\\\|*b* c', 'deleteContentBackward')).toBe('a |*b* c');
    expect(edit('end\\\\\\|\n\nTwo', 'deleteContentBackward')).toBe('end|\n\nTwo');
    expect(edit('a \\[|b', 'deleteContentBackward')).toBe('a |b');
  });
});

describe('a paste', () => {
  const rows: [pasted: string, markdown: string][] = [
    ['[a](b)', 'x \\[a\\](b)|'],
    ['![a](b) and x[^n]', 'x !\\[a\\](b) and x\\[\\^n\\]|'],
    [':ref{id="f"} :tab :D', 'x \\:ref{id="f"} \\:tab \\:D|'],
    ['a\\*b', 'x a\\\\\\*b|'],
  ];
  it.each(rows)('%s', (pasted, markdown) => {
    const out = edit('x |', 'insertFromPaste', pasted);
    expect(out).toBe(markdown);
    expect(blocks(out!)).toEqual([`p: x ${pasted}`]);
  });
});

describe('escapeText and escapeLine', () => {
  it('escapeText: a piece of a line', () => {
    expect(escapeText('[a](b)')).toBe('\\[a\\](b)');
    expect(escapeText('![a](b)')).toBe('!\\[a\\](b)');
    expect(escapeText(':ref{x} a: b 10:30')).toBe('\\:ref{x} a: b 10:30');
    expect(escapeText('a\\b \\*')).toBe('a\\b \\\\\\*');
    expect(escapeText('a\\\\ b')).toBe('a\\\\\\ b');
  });

  it('escapeLine: a paragraph of its own', () => {
    const rows: [text: string, markdown: string][] = [
      ['end\\', 'end\\\\\\'],
      ['end\\\\', 'end\\\\\\\\\\'],
      ['- x', '\\- x'],
      ['\\- x', '\\\\- x'],
      ['1\\. x', '1\\\\. x'],
      ['[^n]: x', '\\[\\^n\\]: x'],
      ['![a](b)', '!\\[a\\](b)'],
      [':::note', '::\\:note'],
      ['::: note', '\\::: note'],
    ];
    for (const [text, markdown] of rows) {
      expect(escapeLine(text), text).toBe(markdown);
      expect(blocks(`${markdown}\n\nTwo`), text).toEqual([`p: ${text}`, 'p: Two']);
    }
  });
});
