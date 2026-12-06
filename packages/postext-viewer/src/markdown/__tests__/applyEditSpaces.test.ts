import { describe, expect, it } from 'vitest';
import { blocks, edit, type } from './kit.js';

// #1805: a space typed where a block begins, or in a paragraph that is
// still empty, is a character of the block as the engine reads it for
// the page: the caret `applyEdit` answers is after it, and taking it
// away takes it alone.

type Row = [name: string, before: string, input: string, typed: string | undefined, after: string, reads: string[]];

function check(rows: Row[]) {
  it.each(rows)('%s', (_name, before, input, typed, after, reads) => {
    const out = edit(before, input, typed);
    expect(out).toBe(after);
    expect(blocks(out!)).toEqual(reads);
  });
}

describe('a space typed where a block begins', () => {
  check([
    ['a paragraph', 'One two.\n\n|Three four.\n', 'insertText', ' ', 'One two.\n\n |Three four.\n', ['p: One two.', 'p:  Three four.']],
    ['a second one', 'One two.\n\n |Three four.\n', 'insertText', ' ', 'One two.\n\n  |Three four.\n', ['p: One two.', 'p:   Three four.']],
    ['a heading: after the one space of its marker', '# |Title', 'insertText', ' ', '#  |Title', ['h1:  Title']],
    ['a list item', '- |item\n- two', 'insertText', ' ', '-  |item\n- two', ['ul:  item', 'ul: two']],
    ['a numbered item', '1. |item', 'insertText', ' ', '1.  |item', ['ol:  item']],
    ['a quotation', '> |quoted', 'insertText', ' ', '>  |quoted', ['quote:  quoted']],
    ['the first paragraph of a text', '|One', 'insertText', ' ', ' |One', ['p:  One']],
    ['over the first word', '‹One› two', 'insertText', ' ', ' | two', ['p:   two']],
    ['pasted with a word', 'One two.\n\n|Three', 'insertFromPaste', ' pasted ', 'One two.\n\n pasted |Three', ['p: One two.', 'p:  pasted Three']],
    ['an ideographic space', 'One two.\n\n|Three', 'insertText', '　', 'One two.\n\n　|Three', ['p: One two.', 'p: 　Three']],
    ['a no-break space', 'One two.\n\n|Three', 'insertText', ' ', 'One two.\n\n |Three', ['p: One two.', 'p:  Three']],
  ]);
});

describe('a space typed in an empty paragraph', () => {
  check([
    ['between two paragraphs', 'One two.\n\n|\n\nThree.', 'insertText', ' ', 'One two.\n\n |\n\nThree.', ['p: One two.', 'p:  ', 'p: Three.']],
    ['a second one', 'One two.\n\n |\n\nThree.', 'insertText', ' ', 'One two.\n\n  |\n\nThree.', ['p: One two.', 'p:   ', 'p: Three.']],
    ['then a letter', 'One two.\n\n |\n\nThree.', 'insertText', 'x', 'One two.\n\n x|\n\nThree.', ['p: One two.', 'p:  x', 'p: Three.']],
    ['at the end of the text', 'One two.\n\n|', 'insertText', ' ', 'One two.\n\n |', ['p: One two.', 'p:  ']],
    ['in a text of nothing', '|', 'insertText', ' ', ' |', ['p:  ']],
    ['an ideographic space', 'One two.\n\n|\n\nThree', 'insertText', '　', 'One two.\n\n　|\n\nThree', ['p: One two.', 'p: 　', 'p: Three']],
    ['in an empty list item', '- |', 'insertText', ' ', '-  |', ['ul:  ']],
  ]);

  it('Enter and then a space', () => {
    expect(type('One.|', '\n ')).toBe('One.\n\n |');
    expect(type('One.|', '\n two')).toBe('One.\n\n two|');
    expect(blocks(type('|', ' a\n  b'))).toEqual(['p:  a', 'p:   b']);
  });
});

describe('taking that space away', () => {
  check([
    ['Backspace after it', 'One two.\n\n‹ ›Three four.\n', 'deleteContentBackward', undefined, 'One two.\n\n|Three four.\n', ['p: One two.', 'p: Three four.']],
    ['Delete before it', 'One two.\n\n‹ ›Three four.\n', 'deleteContentForward', undefined, 'One two.\n\n|Three four.\n', ['p: One two.', 'p: Three four.']],
    ['Delete at the end of the paragraph before takes the join and leaves the space', 'One two.‹\n\n› Three four.\n', 'deleteContentForward', undefined, 'One two.| Three four.\n', ['p: One two. Three four.']],
    ['Backspace where the paragraph begins does the same', 'One two.‹\n\n›  Three four.\n', 'deleteContentBackward', undefined, 'One two.|  Three four.\n', ['p: One two.  Three four.']],
    ['in a paragraph of one space', 'One two.\n\n‹ ›\n\nThree.', 'deleteContentBackward', undefined, 'One two.\n\n|\n\nThree.', ['p: One two.', 'p: ', 'p: Three.']],
    ['at the end of the text', 'One two.\n\n‹ ›', 'deleteContentBackward', undefined, 'One two.\n\n|', ['p: One two.', 'p: ']],
    ['in a heading', '# ‹ ›Title', 'deleteContentBackward', undefined, '# |Title', ['h1: Title']],
    ['in a list item', '- ‹ ›item\n- two', 'deleteContentBackward', undefined, '- |item\n- two', ['ul: item', 'ul: two']],
    ['in a quotation', '> ‹ ›quoted', 'deleteContentBackward', undefined, '> |quoted', ['quote: quoted']],
  ]);
});

describe('what a marker typed after that space is', () => {
  check([
    ['a hyphen and a space: text, the hyphen escaped', 'One two.\n\n -|Three', 'insertText', ' ', 'One two.\n\n \\- |Three', ['p: One two.', 'p:  - Three']],
    ['pasted whole', 'One two.\n\n|Three', 'insertText', ' - x', 'One two.\n\n \\- x|Three', ['p: One two.', 'p:  - xThree']],
    ['a hash and a space in a paragraph of one space: no heading yet', 'One two.\n\n #|\n\nThree', 'insertText', ' ', 'One two.\n\n # |\n\nThree', ['p: One two.', 'p:  # ', 'p: Three']],
    ['and then a letter: the hash escaped', 'One two.\n\n # |\n\nThree', 'insertText', 'x', 'One two.\n\n \\# x|\n\nThree', ['p: One two.', 'p:  # x', 'p: Three']],
  ]);

  it('Enter between two of them keeps the one before the caret', () => {
    expect(edit('One two.\n\n | Three', 'insertParagraph')).toBe('One two.\n\n \n\n|Three');
    expect(blocks('One two.\n\n \n\nThree')).toEqual(['p: One two.', 'p:  ', 'p: Three']);
  });
});
