import { describe, expect, it } from 'vitest';
import { mapOffset } from 'postext/annotate';
import { applyEdit } from '../applyEdit.js';
import { blocks, edit, mark, type } from './kit.js';

// #1791: what a person does on the page, written into the Markdown.
// Each row gives the text before with the caret in it (`|`, or `‹…›` for
// a selection), the input, the text after, and the blocks the engine's
// parser reads in it: what the person sees.

type Row = [name: string, before: string, input: string, typed: string | undefined, after: string, reads: string[]];

function check(rows: Row[]) {
  it.each(rows)('%s', (_name, before, input, typed, after, reads) => {
    const out = edit(before, input, typed);
    expect(out).toBe(after);
    expect(blocks(out!)).toEqual(reads);
  });
}

describe('typing', () => {
  check([
    ['a letter', 'One|', 'insertText', 'x', 'Onex|', ['p: Onex']],
    ['a letter inside a bold word stays in it', 'a **bo|ld** c', 'insertText', 'x', 'a **box|ld** c', ['p: a <b>boxld</b> c']],
    ['after a bold word, before its mark closes', 'a **bold|** c', 'insertText', 's', 'a **bolds|** c', ['p: a <b>bolds</b> c']],
    ['over a selection', 'One ‹two› three', 'insertText', 'x', 'One x| three', ['p: One x three']],
    ['over a selection that crosses blocks', 'On‹e\n\nTw›o', 'insertText', 'x', 'Onx|o', ['p: Onxo']],
    ['a composition step replaces the one before', 'a‹に›b', 'insertCompositionText', 'にほ', 'aにほ|b', ['p: aにほb']],
    ['at the end of a heading with attributes', '# Title| {a="b"}', 'insertText', 's', '# Titles| {a="b"}', ['h1: Titles']],
    ['in an empty list item', '- one\n- |', 'insertText', 'a', '- one\n- a|', ['ul: one', 'ul: a']],
    ['in a quotation written with its mark alone', '>|', 'insertText', 'a', '> a|', ['quote: a']],
    ['in an empty text', '|', 'insertText', 'a', 'a|', ['p: a']],
    ['in a listing nothing is escaped', '```\na|\n```', 'insertText', '*b*', '```\na*b*|\n```', ['code: a*b*']],
  ]);

  it('a space at the end of a paragraph, then a letter', () => {
    const out = type('One|\n\nTwo', ' x');
    expect(out).toBe('One x|\n\nTwo');
    expect(blocks(out)).toEqual(['p: One x', 'p: Two']);
  });

  it('what is typed is what shows: marks are escaped when they would be read', () => {
    const rows: [typed: string, markdown: string][] = [
      ['*a*', 'x *a\\*|'],
      ['**a**', 'x **a\\*\\*|'],
      ['_a_ b_c', 'x _a\\_ b\\_c|'],
      ['~a~ ^b^', 'x ~a\\~ ^b\\^|'],
      ['$a$', 'x \\$a\\$|'],
      ['`a`', 'x \\`a\\`|'],
      ['me@x.com @key', 'x me@x.com \\@key|'],
      ['2 * 3 = 6', 'x 2 * 3 = 6|'],
      ['snake_case', 'x snake_case|'],
      ['\\*', 'x \\\\*|'],
    ];
    for (const [typed, markdown] of rows) {
      const out = type('x |', typed);
      expect(out, typed).toBe(markdown);
      expect(blocks(out), typed).toEqual([`p: x ${typed}`]);
    }
  });

  it('a marker typed at the start of a line is escaped', () => {
    const rows: [typed: string, markdown: string][] = [
      ['* x', '\\* x|'],
      ['+ x', '\\+ x|'],
      ['# x', '\\# x|'],
      ['- x', '\\- x|'],
      ['1. x', '1\\. x|'],
      ['> x', '\\> x|'],
    ];
    for (const [typed, markdown] of rows) {
      const out = type('|', typed);
      expect(out, typed).toBe(markdown);
      expect(blocks(out), typed).toEqual([`p: ${typed}`]);
    }
  });

  it("`syntax: 'markdown'` writes what is typed as it comes", () => {
    expect(type('|', '**a**', { syntax: 'markdown' })).toBe('**a**|');
    expect(blocks(type('|', '**a**', { syntax: 'markdown' }))).toEqual(['p: <b>a</b>']);
    expect(type('|', '# T', { syntax: 'markdown' })).toBe('# T|');
    expect(edit('a|', 'insertFromPaste', '\n\n- x\n- y', { syntax: 'markdown' })).toBe('a\n\n- x\n- y|');
  });
});

describe('Enter', () => {
  check([
    ['in a paragraph', 'One| two', 'insertParagraph', undefined, 'One\n\n|two', ['p: One', 'p: two']],
    ['at the end of a paragraph', 'One|\n\nTwo', 'insertParagraph', undefined, 'One\n\n|\n\nTwo', ['p: One', 'p: ', 'p: Two']],
    ['at the end of the text', 'One|', 'insertParagraph', undefined, 'One\n\n|', ['p: One', 'p: ']],
    ['at the start of a paragraph', 'A\n\n|One', 'insertParagraph', undefined, 'A\n\n\n\n|One', ['p: A', 'p: ', 'p: One']],
    ['in an empty paragraph', 'One\n\n|\n\nTwo', 'insertParagraph', undefined, 'One\n\n\n\n|\n\nTwo', ['p: One', 'p: ', 'p: ', 'p: Two']],
    ['before spaces that end the paragraph', 'One|  ', 'insertParagraph', undefined, 'One  \n\n|', ['p: One  ', 'p: ']],
    ['over a selection', 'One ‹two› three', 'insertParagraph', undefined, 'One \n\n|three', ['p: One ', 'p: three']],
    ['inside a bold word', 'a **bo|ld** c', 'insertParagraph', undefined, 'a **bo**\n\n**|ld** c', ['p: a <b>bo</b>', 'p: <b>ld</b> c']],
    ['inside inline code', 'a `co|de` c', 'insertParagraph', undefined, 'a `co`\n\n`|de` c', ['p: a co', 'p: de c']],
    ['inside a link: after it', 'a [li|nk](http://x.y) c', 'insertParagraph', undefined, 'a [link](http://x.y)\n\n|c', ['p: a link', 'p: c']],
    ['in a list item: the next item', '- one|\n- two', 'insertParagraph', undefined, '- one\n- |\n- two', ['ul: one', 'ul: ', 'ul: two']],
    ['in a numbered item: the numbers after it follow', '1. on|e\n2. two', 'insertParagraph', undefined, '1. on\n2. |e\n3. two', ['ol: on', 'ol: e', 'ol: two']],
    ['in a nested item', '- one\n  - de|ep\n- two', 'insertParagraph', undefined, '- one\n  - de\n  - |ep\n- two', ['ul: one', '  ul: de', '  ul: ep', 'ul: two']],
    ['in a task: an empty box', '- [x] do|ne', 'insertParagraph', undefined, '- [x] do\n- [ ] |ne', ['task: do', 'task: ne']],
    ['on an empty item: out of the list', '- one\n- |\n- three', 'insertParagraph', undefined, '- one\n\n|\n\n- three', ['ul: one', 'p: ', 'ul: three']],
    ['on an empty last item', '- one\n- |', 'insertParagraph', undefined, '- one\n\n|', ['ul: one', 'p: ']],
    ['at the end of a heading: a paragraph', '# Title|\n\nText', 'insertParagraph', undefined, '# Title\n\n|\n\nText', ['h1: Title', 'p: ', 'p: Text']],
    ['inside a heading: the rest is a paragraph', '# Ti|tle {a="b"}\n\nText', 'insertParagraph', undefined, '# Ti {a="b"}\n\n|tle\n\nText', ['h1: Ti', 'p: tle', 'p: Text']],
    ['at the start of a heading: a paragraph before it', 'A\n\n# |Title', 'insertParagraph', undefined, 'A\n\n\n\n# |Title', ['p: A', 'p: ', 'h1: Title']],
    ['in a quotation: two quotations', '> one| two', 'insertParagraph', undefined, '> one\n\n> |two', ['quote: one', 'quote: two']],
    ['at the end of a quotation', '> one|', 'insertParagraph', undefined, '> one\n\n> |', ['quote: one', 'quote: ']],
    ['on an empty quotation: a paragraph', '> one\n\n> |', 'insertParagraph', undefined, '> one\n\n|', ['quote: one', 'p: ']],
    ['on the empty paragraph that ends a box: out of the box', ':::callout\nInside\n\n|\n\n:::\n\nAfter', 'insertParagraph', undefined, ':::callout\nInside\n:::\n\n|\n\nAfter', ['<callout>: ', 'p: Inside', '</callout>: ', 'p: ', 'p: After']],
    ['in a listing: a line, indented as the one before', '```js\n  a|b\n```', 'insertParagraph', undefined, '```js\n  a\n  |b\n```', ['code:   a\n  b']],
  ]);

  it('twice, then a letter', () => {
    const out = type('One|', '\n\nx');
    expect(out).toBe('One\n\n\n\nx|');
    expect(blocks(out)).toEqual(['p: One', 'p: ', 'p: x']);
  });

  it('before text that opens with a marker: the marker is escaped', () => {
    const out = edit('a |- b', 'insertParagraph')!;
    expect(out).toBe('a \n\n|\\- b');
    expect(blocks(out)).toEqual(['p: a ', 'p: - b']);
  });
});

describe('a line break (Shift + Enter)', () => {
  it('in a paragraph, a quotation, a list item and a heading', () => {
    expect(edit('One| two', 'insertLineBreak')).toBe('One\\\n| two');
    expect(edit('> a| b', 'insertLineBreak')).toBe('> a\\\n> | b');
    // After two backslashes a space ends the break (#1809): the one typed
    // before the next word stays that line's.
    expect(edit('- One| two', 'insertLineBreak')).toBe('- One\\\\ | two');
    expect(edit('# a| b', 'insertLineBreak')).toBe('# a\\\\ | b');
    for (const [before, kind] of [['One| two', 'p'], ['> a| b', 'quote'], ['- One| two', 'ul'], ['# a| b', 'h1']] as const) {
      const read = blocks(edit(before, 'insertLineBreak')!);
      expect(read).toHaveLength(1);
      expect(read[0]!.startsWith(`${kind}: `)).toBe(true);
    }
  });

  it('in a listing it is a line', () => {
    expect(edit('```\na|b\n```', 'insertLineBreak')).toBe('```\na\n|b\n```');
  });
});

describe('a paste', () => {
  check([
    ['plain text with asterisks', 'One |two', 'insertFromPaste', '2 *b* c', 'One 2 \\*b\\* c|two', ['p: One 2 *b* ctwo']],
    ['each line end is an Enter', 'a|', 'insertFromPaste', 'x\r\ny', 'ax\n\ny|', ['p: ax', 'p: y']],
    ['a line that reads as a marker', 'One |two', 'insertFromPaste', 'a\n# c\nd', 'One a\n\n\\# c\n\nd|two', ['p: One a', 'p: # c', 'p: dtwo']],
    ['many lines, an empty one among them', 'One\n\nT|wo', 'insertFromPaste', 'a\nb\n- c\n\nd\ne', 'One\n\nTa\n\nb\n\n\\- c\n\n\n\nd\n\ne|wo', ['p: One', 'p: Ta', 'p: b', 'p: - c', 'p: ', 'p: d', 'p: ewo']],
    ['into a list: each line an item', '- a|', 'insertFromPaste', 'x\ny', '- ax\n- y|', ['ul: ax', 'ul: y']],
  ]);

  it("reads the clipboard's plain text when no text is given", () => {
    const { markdown, start, end } = mark('a|');
    const out = applyEdit(markdown, { inputType: 'insertFromPaste', range: { start, end }, dataTransfer: { getData: (kind: string) => (kind === 'text/plain' ? 'b' : '') } });
    expect(out?.markdown).toBe('ab');
  });
});

describe('what applyEdit answers', () => {
  it('null when nothing changes', () => {
    expect(edit('a|', 'historyUndo')).toBeNull();
    expect(edit('|One', 'deleteContentBackward')).toBeNull();
    expect(edit('One|', 'deleteContentForward')).toBeNull();
    expect(edit('One|', 'insertText', '')).toBeNull();
  });

  it('how the offsets before map to the offsets after', () => {
    const before = 'One two\n\nThree';
    const typed = applyEdit(before, { inputType: 'insertText', range: { start: 3, end: 3 }, text: 'x' })!;
    expect(typed.edits).toEqual([{ start: 3, end: 3, text: 'x' }]);
    // Another caret after the place moves with the text; one before stays.
    expect(mapOffset(typed.map, 9)).toBe(10);
    expect(mapOffset(typed.map, 1)).toBe(1);
    const joined = applyEdit(before, { inputType: 'deleteContentBackward', range: { start: 7, end: 9 } })!;
    expect(joined.markdown).toBe('One twoThree');
    expect(mapOffset(joined.map, 12)).toBe(10);
    expect(joined.selection).toEqual({ anchor: 7, focus: 7, affinity: 'upstream' });
    const cut = applyEdit('a **bold** c', { inputType: 'insertParagraph', range: { start: 6, end: 6 } })!;
    expect(cut.markdown).toBe('a **bo**\n\n**ld** c');
    expect(mapOffset(cut.map, 7)).toBe(13);
    expect(mapOffset(cut.map, 2)).toBe(2);
  });

  it('a hundred characters typed one by one are all there', () => {
    const text = 'The keeper walked the hives at dawn, lifting each lid with care: 3 * 4 frames, a_b, `x`, ~y~ and $z$.';
    const out = type('Before.\n\n|\n\nAfter.', text);
    expect(blocks(out)).toEqual(['p: Before.', `p: ${text}`, 'p: After.']);
  });
});
