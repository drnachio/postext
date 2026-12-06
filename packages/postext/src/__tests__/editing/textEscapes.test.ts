import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import type { ContentBlock } from '../../parse/index.js';
import { parseInlineSnippetSpans } from '../../parse/inlineSnippet.js';
import { readEscapes, restoreEscapes, unreadEscapes } from '../../parse/inlineFormatting.js';
import { installSizedStub } from '../vertical/stub.js';

// #1801: a backslash sets a bracket, the mark of an image, a directive's
// colon and the backslash itself as text. The backslash has no place of
// its own: the character keeps its offset in the source.

installSizedStub();

const BR = '\u2028';
const only = (markdown: string, editing = false): ContentBlock => {
  const blocks = parseMarkdown(markdown, editing ? { editing: true } : undefined);
  expect(blocks, markdown).toHaveLength(1);
  return blocks[0]!;
};
const hrefs = (b: ContentBlock): string[] => b.spans.flatMap((s) => s.links ?? []).filter((l) => l.href).map((l) => l.href);
const both = (markdown: string, check: (b: ContentBlock) => void): void => {
  for (const editing of [false, true]) check(only(markdown, editing));
};

describe('the rows of the issue', () => {
  it('a bracket behind a backslash opens no link', () => {
    both('\\[a](b)', (b) => {
      expect(b).toMatchObject({ text: '[a](b)', sourceMap: [1, 2, 3, 4, 5, 6] });
      expect(hrefs(b)).toEqual([]);
    });
    both('[a\\](b)', (b) => {
      expect(b).toMatchObject({ text: '[a](b)', sourceMap: [0, 1, 3, 4, 5, 6] });
      expect(hrefs(b)).toEqual([]);
    });
    both('\\[a\\](b)', (b) => expect(b).toMatchObject({ text: '[a](b)', sourceMap: [1, 2, 4, 5, 6, 7] }));
  });

  it('the mark of an image behind a backslash is text, and the link after it a link', () => {
    both('\\![a](b)', (b) => {
      expect(b).toMatchObject({ type: 'paragraph', text: '!a', sourceMap: [1, 3] });
      expect(hrefs(b)).toEqual(['b']);
    });
    // Elsewhere the backslash escapes nothing, and is printed.
    both('wow\\! yes', (b) => expect(b.text).toBe('wow\\! yes'));
  });

  it('a note mark behind a backslash is no note', () => {
    const blocks = parseMarkdown('x\\[^n] y\n\n[^n]: note');
    expect(blocks[0]).toMatchObject({ text: 'x[^n] y', sourceMap: [0, 2, 3, 4, 5, 6, 7] });
    expect(blocks[0]!.spans.some((s) => s.footnote)).toBe(false);
  });

  it('a colon behind a backslash opens no directive, and the backslash is not printed', () => {
    both('a \\:index[x]', (b) => expect(b).toMatchObject({ text: 'a :index[x]', sourceMap: [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11] }));
    both('x \\:chip[y] z', (b) => {
      expect(b.text).toBe('x :chip[y] z');
      expect(b.spans.some((s) => s.chip)).toBe(false);
    });
    both('x \\:ref{id="f"} z', (b) => {
      expect(b.text).toBe('x :ref{id="f"} z');
      expect(b.spans.some((s) => s.ref)).toBe(false);
    });
    both('a \\:mark[x] \\:smallcaps[y]', (b) => {
      expect(b.text).toBe('a :mark[x] :smallcaps[y]');
      expect(b.sourceMap).toEqual([0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25]);
      expect(b.spans.some((s) => s.smallCaps || s.links)).toBe(false);
    });
    // Before anything but a letter the backslash escapes nothing.
    both('a \\: b', (b) => expect(b.text).toBe('a \\: b'));
  });

  it('two backslashes before a mark are one, and the mark is read', () => {
    both('a \\\\*b* c', (b) => {
      expect(b).toMatchObject({ text: 'a \\b c', sourceMap: [0, 1, 2, 5, 7, 8] });
      expect(b.spans.filter((s) => s.italic).map((s) => s.text)).toEqual(['b']);
    });
    both('a \\\\[b](c) d', (b) => {
      expect(b.text).toBe('a \\b d');
      expect(hrefs(b)).toEqual(['c']);
    });
    // Three: one backslash, and the escape.
    both('a \\\\\\[b](c) d', (b) => {
      expect(b).toMatchObject({ text: 'a \\[b](c) d', sourceMap: [0, 1, 2, 5, 6, 7, 8, 9, 10, 11, 12] });
      expect(hrefs(b)).toEqual([]);
    });
    both('a \\\\\\*b* c', (b) => expect(b.text).toBe('a \\*b* c'));
  });

  it('a paragraph ends with a backslash written three times', () => {
    for (const markdown of ['end\\\\\\', 'end\\\\\\\n']) both(markdown, (b) => expect(b).toMatchObject({ text: 'end\\', sourceMap: [0, 1, 2, 3] }));
    both('end\\\\\\\\\\', (b) => expect(b).toMatchObject({ text: 'end\\\\', sourceMap: [0, 1, 2, 3, 5] }));
    expect(only('- item \\[x\\]\\\\\\')).toMatchObject({ type: 'listItem', text: 'item [x]\\' });
    expect(only('> quote\\\\\\', true)).toMatchObject({ type: 'blockquote', text: 'quote\\' });
    // One and two are what they were: printed, and in the editing layout
    // the forced break (one, when a line feed follows it).
    expect(only('end\\').text).toBe('end\\');
    expect(only('end\\\\').text).toBe('end\\\\');
    expect(only('end\\\n', true).text).toBe(`end${BR}`);
    expect(only('end\\\\', true).text).toBe(`end${BR}`);
    expect(only('- item\\\\', true).text).toBe(`item${BR}`);
    // Four: a backslash, and the break.
    expect(only('end\\\\\\\\', true).text).toBe(`end\\${BR}`);
  });
});

describe('the forced break keeps its two backslashes', () => {
  it('before a space and at the end of a line', () => {
    both('a\\\\ b', (b) => expect(b).toMatchObject({ text: `a${BR}b`, sourceMap: [0, 1, 4] }));
    both('a\\\\\nb', (b) => expect(b).toMatchObject({ text: `a${BR}b`, sourceMap: [0, 1, 4] }));
    both('a\\\nb', (b) => expect(b.text).toBe(`a${BR}b`));
  });

  it('glued to a letter they are both printed', () => {
    both('C:\\\\path', (b) => expect(b).toMatchObject({ text: 'C:\\\\path', sourceMap: [0, 1, 2, 3, 4, 5, 6, 7] }));
  });

  it('backslashes before a break read in pairs', () => {
    // Four: a backslash and the break. Three: two backslashes and a space.
    both('a\\\\\\\\ b', (b) => expect(b).toMatchObject({ text: `a\\${BR}b`, sourceMap: [0, 1, 3, 6] }));
    both('a\\\\\\\\\nb', (b) => expect(b).toMatchObject({ text: `a\\${BR}b`, sourceMap: [0, 1, 3, 6] }));
    both('a\\\\\\ b', (b) => expect(b).toMatchObject({ text: 'a\\\\ b', sourceMap: [0, 1, 3, 4, 5] }));
    both('a\\ b', (b) => expect(b.text).toBe('a\\ b'));
  });

  it('a title and a caption keep the pair as their break wherever it stands', () => {
    expect(only('# head \\[a\\](b) \\\\ two')).toMatchObject({ type: 'heading', text: `head [a](b)${BR}two`, sourceMap: [2, 3, 4, 5, 6, 8, 9, 11, 12, 13, 14, 16, 19, 20, 21] });
    expect(parseInlineSnippetSpans('one\\\\*two* \\[a\\](b)').map((s) => s.text).join('')).toBe(`one${BR}two [a](b)`);
  });
});

describe('what is data keeps its characters', () => {
  it('a formula', () => {
    const b = only('$x\\:y \\[2\\] \\\\[2pt] \\!\\left[a\\right]$ and \\[z\\]');
    expect(b.spans.filter((s) => s.math).map((s) => s.math!.tex)).toEqual(['x\\:y \\[2\\] \\\\[2pt] \\!\\left[a\\right]']);
    expect(b.text.endsWith(' and [z]')).toBe(true);
  });

  it('inline code', () => {
    both('`\\[code\\]` and `a \\\\*b*`', (b) => expect(b.text).toBe('\\[code\\] and a \\\\*b*'));
    // Two backslashes before the backtick are one, and the code is code.
    both('\\\\`c\\[`', (b) => expect(b.text).toBe('\\c\\['));
  });

  it("a directive's attributes and a link's destination", () => {
    const ref = only('see :ref{id="f" text="a\\[b"} now');
    expect(ref.spans.find((s) => s.ref)?.ref).toMatchObject({ text: 'a\\[b' });
    const link = only('[a\\]b](http://x.org/\\[y\\\\*)');
    expect(link.text).toBe('a]b');
    expect(hrefs(link)).toEqual(['http://x.org/[y\\*']);
  });

  it("a chip's label takes the bracket as before", () => {
    const b = only(':chip[a\\]b] \\:tab x');
    expect(b.spans.find((s) => s.chip)?.chip?.spans.map((s) => s.text).join('')).toBe('a]b');
    expect(b.text.endsWith(' :tab x')).toBe(true);
    expect(b.spans.some((s) => s.tab)).toBe(false);
  });
});

describe('readEscapes', () => {
  it('reads nothing twice', () => {
    for (const text of ['a \\\\*b* \\[c\\] \\\\\\[d \\:e \\![f] g\\\\\\\\ h\\\\\\ i \\\\', 'x\\\\', '\\\\\\']) {
      const once = readEscapes(text, true);
      expect(readEscapes(once, true), text).toBe(once);
      expect(readEscapes(readEscapes(text))).toBe(readEscapes(text));
    }
  });

  it('gives the source back', () => {
    for (const text of ['a \\\\*b* \\[c\\] \\\\\\[d \\:e \\![f] g\\\\\\\\ h\\\\\\ i \\\\', '\\[\\]\\:x\\![']) {
      expect(unreadEscapes(readEscapes(text, true))).toBe(text);
      expect(unreadEscapes(readEscapes(text))).toBe(text);
    }
    expect(restoreEscapes(readEscapes('\\[a\\] \\:b \\![c] \\\\*', true))).toBe('[a] :b ![c] \\*');
  });

  it('leaves a title the pairs that are its breaks', () => {
    expect(readEscapes('a \\\\[b] \\\\\\[c]')).toBe('a \\\\[b] \\\\\ue25bc]');
  });
});
