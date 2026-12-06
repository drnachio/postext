import { describe, expect, it } from 'vitest';
import { blocks, edit, type } from './kit.js';

// #1809: a space typed where the line after a forced break begins is a
// character of the block as the engine reads it for the page: the caret
// `applyEdit` answers is after it, and taking it away takes it alone.
// After two backslashes one space ends the break, so a break written in a
// heading or a list item carries it, and what is typed after it is text.

const B = '\u2028';

type Row = [name: string, before: string, input: string, typed: string | undefined, after: string, reads: string[]];

function check(rows: Row[]) {
  it.each(rows)('%s', (_name, before, input, typed, after, reads) => {
    const out = edit(before, input, typed);
    expect(out).toBe(after);
    expect(blocks(out!)).toEqual(reads);
  });
}

describe('a space typed where the line after a forced break begins', () => {
  check([
    ['a paragraph', 'One\\\n|two', 'insertText', ' ', 'One\\\n |two', [`p: One${B} two`]],
    ['a second one', 'One\\\n |two', 'insertText', ' ', 'One\\\n  |two', [`p: One${B}  two`]],
    ['a quotation', '> One\\\n> |two', 'insertText', ' ', '> One\\\n>  |two', [`quote: One${B} two`]],
    ['a list item', '- One\\\\ |two', 'insertText', ' ', '- One\\\\  |two', [`ul: One${B} two`]],
    ['a heading', '# One\\\\ |two', 'insertText', ' ', '# One\\\\  |two', [`h1: One${B} two`]],
    ['a heading whose break has no space after it', '# One\\\\|two', 'insertText', ' ', '# One\\\\  |two', [`h1: One${B} two`]],
    ['a letter there in a heading', '# One\\\\|two', 'insertText', 'x', '# One\\\\x|two', [`h1: One${B}xtwo`]],
  ]);
});

describe('on the empty line a forced break opens where a block ends', () => {
  check([
    ['a space in a paragraph', 'One\\\n|\n\nTwo', 'insertText', ' ', 'One\\\n |\n\nTwo', [`p: One${B} `, 'p: Two']],
    ['a space in a list item', '- One\\\\ |\n- two', 'insertText', ' ', '- One\\\\  |\n- two', [`ul: One${B} `, 'ul: two']],
    ['a letter in a list item', '- One\\\\ |\n- two', 'insertText', 'x', '- One\\\\ x|\n- two', [`ul: One${B}x`, 'ul: two']],
    ['a letter in a list item whose break has no space after it', '- One\\\\|\n- two', 'insertText', 'x', '- One\\\\ x|\n- two', [`ul: One${B}x`, 'ul: two']],
    ['a letter in a heading', '# One\\\\ |\n\nTwo', 'insertText', 'x', '# One\\\\ x|\n\nTwo', [`h1: One${B}x`, 'p: Two']],
  ]);
});

describe('a line break (Shift + Enter) in a block of one line', () => {
  check([
    ['inside a word of a list item', '- On|e', 'insertLineBreak', undefined, '- On\\\\ |e', [`ul: On${B}e`]],
    ['before a space of a list item: the space stays', '- One| two', 'insertLineBreak', undefined, '- One\\\\ | two', [`ul: One${B} two`]],
    ['inside a word of a heading', '# On|e', 'insertLineBreak', undefined, '# On\\\\ |e', [`h1: On${B}e`]],
    ['where a list item ends', '- One|\n- two', 'insertLineBreak', undefined, '- One\\\\ |\n- two', [`ul: One${B}`, 'ul: two']],
  ]);

  it('and then a space and a word', () => {
    const broken = edit('- One|\n- two', 'insertLineBreak')!;
    const out = type(broken, ' x');
    expect(out).toBe('- One\\\\  x|\n- two');
    expect(blocks(out)).toEqual([`ul: One${B} x`, 'ul: two']);
  });
});

describe('taking it away', () => {
  check([
    ['Backspace after the space takes it alone, in a paragraph', 'One\\\n |two', 'deleteContentBackward', undefined, 'One\\\n|two', [`p: One${B}two`]],
    ['in a list item', '- One\\\\  |two', 'deleteContentBackward', undefined, '- One\\\\ |two', [`ul: One${B}two`]],
    ['in a heading', '# One\\\\  |two', 'deleteContentBackward', undefined, '# One\\\\ |two', [`h1: One${B}two`]],
    ['Backspace before it takes the break and leaves the space', '- One\\\\ | two', 'deleteContentBackward', undefined, '- One| two', ['ul: One two']],
    ['in a paragraph', 'One\\\n| two', 'deleteContentBackward', undefined, 'One| two', ['p: One two']],
  ]);
});
