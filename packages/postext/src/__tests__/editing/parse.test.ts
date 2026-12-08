import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import type { ContentBlock } from '../../parse/index.js';
import { wrapComicTextPanels } from '../../comics/textPanels.js';

// #1788: how a text is read with `ParseOptions.editing`: every space kept,
// empty paragraphs between paragraph joins, a forced break at a
// paragraph's end. Without the option, and for a text that holds none of
// these, the blocks are the ones the parser always gave.

const BREAK = ' ';
const typed = (markdown: string): ContentBlock[] => parseMarkdown(markdown, { editing: true });
const brief = (blocks: ContentBlock[]) => blocks.map((b) => [b.type, b.text, b.sourceStart, b.sourceEnd, b.editing === true]);

describe('a text without spaces to keep nor empty paragraphs', () => {
  const markdown = [
    '# A chapter {#one}',
    '',
    'A paragraph of two source lines,',
    'joined by a space, with **bold** and a break\\',
    'inside it.',
    '',
    '- An item',
    '- Another, with `code`',
    '',
    '> A quotation',
    '> of two lines',
    '',
    ':::callout{style="note"}',
    'Inside a box.',
    '',
    'And a second paragraph $x^2$.',
    ':::',
    '',
    '```js',
    'const a  =  1;  ',
    '',
    '',
    '',
    '```',
    '',
    '1. One',
    '2. Two',
    '',
    'The end.',
    '',
  ].join('\n');

  it('parses to the same blocks with the option', () => {
    expect(typed(markdown)).toEqual(parseMarkdown(markdown));
    expect(typed(markdown).some((b) => b.editing)).toBe(false);
  });
});

describe('spaces', () => {
  it('keeps the ones that end a block, each with its place in the source', () => {
    const [p] = typed('One two  ');
    expect(p).toMatchObject({ text: 'One two  ', sourceMap: [0, 1, 2, 3, 4, 5, 6, 7, 8], sourceStart: 0, sourceEnd: 9, editing: true });
    expect(parseMarkdown('One two  ')[0]).toMatchObject({ text: 'One two', sourceEnd: 9 });
    expect(parseMarkdown('One two  ')[0]!.editing).toBeUndefined();
  });

  it('keeps two in a row', () => {
    expect(typed('One  two')[0]).toMatchObject({ text: 'One  two', sourceMap: [0, 1, 2, 3, 4, 5, 6, 7], editing: true });
    expect(parseMarkdown('One  two')[0]).toMatchObject({ text: 'One two', sourceMap: [0, 1, 2, 3, 5, 6, 7] });
  });

  it('keeps the ones before a line feed and takes the indentation after it out', () => {
    // `One`, two spaces, a line feed (one space), two of indentation, `two`.
    expect(typed('One  \n  two')[0]).toMatchObject({ text: 'One   two', sourceMap: [0, 1, 2, 3, 4, 5, 8, 9, 10], editing: true });
    // The indentation of a later line keeps nothing. The spaces the block
    // opens with are typed text (#1805, `openingSpaces.test.ts`).
    expect(typed('One\n  two')).toEqual(parseMarkdown('One\n  two'));
  });

  it('keeps them in a list item, a heading and a quotation', () => {
    expect(brief(typed('- a  b '))).toEqual([['listItem', 'a  b ', 0, 7, true]]);
    expect(brief(typed('# T  u '))).toEqual([['heading', 'T  u ', 0, 7, true]]);
    expect(brief(typed('> q  r '))).toEqual([['blockquote', 'q  r ', 0, 7, true]]);
  });

  it('flags only the blocks that keep something', () => {
    expect(typed('One\n\nTwo \n\nThree').map((b) => b.editing === true)).toEqual([false, true, false]);
  });
});

describe('empty paragraphs', () => {
  const empties = (markdown: string) => typed(markdown).filter((b) => b.text === '').map((b) => [b.type, b.sourceStart, b.sourceEnd]);

  it('reads the blank line between two paragraph joins as one', () => {
    expect(brief(typed('One\n\n\n\nTwo'))).toEqual([
      ['paragraph', 'One', 0, 3, false],
      ['paragraph', '', 5, 5, true],
      ['paragraph', 'Two', 7, 10, false],
    ]);
    expect(parseMarkdown('One\n\n\n\nTwo').length).toBe(2);
  });

  it('counts one for every two blank lines past the first', () => {
    const between = (blank: number) => empties(`One${'\n'.repeat(blank + 1)}Two`).length;
    expect([1, 2, 3, 4, 5, 6, 7].map(between)).toEqual([0, 0, 1, 1, 2, 2, 3]);
    expect(empties('One\n\n\n\n\n\nTwo')).toEqual([['paragraph', 5, 5], ['paragraph', 7, 7]]);
  });

  it('reads one at the end of a text that ends in a blank line', () => {
    expect(empties('One\n')).toEqual([]);
    expect(empties('One\n\n')).toEqual([['paragraph', 5, 5]]);
    expect(empties('One\n\n\n')).toEqual([['paragraph', 5, 5]]);
    expect(empties('One\n\n\n\n')).toEqual([['paragraph', 5, 5], ['paragraph', 7, 7]]);
  });

  it('reads one at the start of a text that opens with two blank lines, and in a text of nothing', () => {
    expect(empties('\nOne')).toEqual([]);
    expect(brief(typed('\n\nOne'))).toEqual([['paragraph', '', 0, 0, true], ['paragraph', 'One', 2, 5, false]]);
    expect(brief(typed(''))).toEqual([['paragraph', '', 0, 0, true]]);
    expect(parseMarkdown('')).toEqual([]);
  });

  it('reads them inside a box, between its paragraphs', () => {
    const blocks = typed(':::callout\nOne\n\n\n\nTwo\n:::');
    expect(blocks.map((b) => b.type)).toEqual(['containerStart', 'paragraph', 'paragraph', 'paragraph', 'containerEnd']);
    expect(blocks[2]).toMatchObject({ text: '', sourceStart: 16, sourceEnd: 16, editing: true });
  });

  it('reads an empty list item and an empty quotation', () => {
    expect(brief(typed('- a\n- \n- b'))).toEqual([
      ['listItem', 'a', 0, 3, false],
      ['listItem', '', 4, 6, true],
      ['listItem', 'b', 7, 10, false],
    ]);
    expect(brief(typed('>'))).toEqual([['blockquote', '', 0, 1, true]]);
  });

  it('reads the blank lines of a code listing as the listing', () => {
    const blocks = typed('```\na\n\n\n\nb\n```');
    expect(blocks.map((b) => b.type)).toEqual(['code']);
  });
});

describe('forced breaks', () => {
  it('reads a backslash that ends a paragraph as a break, the block reaching past its line feed', () => {
    expect(brief(typed('One\\\n\nTwo'))).toEqual([
      ['paragraph', `One${BREAK}`, 0, 5, true],
      ['paragraph', 'Two', 6, 9, false],
    ]);
    // Without the option it is a backslash.
    expect(parseMarkdown('One\\\n\nTwo')[0]!.text).toBe('One\\');
    // With no line feed after it, it is one with the option too.
    expect(typed('One\\')[0]!.text).toBe('One\\');
  });

  it('keeps the spaces before a break and drops the ones after it', () => {
    expect(typed('One  \\  \nTwo')[0]).toMatchObject({ text: `One  ${BREAK}Two`, sourceMap: [0, 1, 2, 3, 4, 5, 9, 10, 11], editing: true });
  });

  it('keeps a break that meets another, and one that opens a block', () => {
    expect(typed('One\\\n\\\nTwo')[0]).toMatchObject({ text: `One${BREAK}${BREAK}Two`, editing: true });
    expect(typed('\\\nTwo')[0]).toMatchObject({ text: `${BREAK}Two`, editing: true });
    // Without the option two breaks in a row are one.
    expect(parseMarkdown('One\\\n\\\nTwo')[0]!.text).toBe(`One${BREAK}Two`);
  });

  it('reads one at the end of a list item and of a quotation', () => {
    expect(brief(typed('- c\\\n- d'))).toEqual([['listItem', `c${BREAK}`, 0, 5, true], ['listItem', 'd', 5, 8, false]]);
    expect(brief(typed('> q\\\n\nEnd'))).toEqual([['blockquote', `q${BREAK}`, 0, 5, true], ['paragraph', 'End', 6, 9, false]]);
  });
});

describe('a comic text panel (#1865)', () => {
  // The body of a `::panel{text}` is read from the source with what comes
  // before it blanked; its blank lines are not empty paragraphs.
  const strip = (body: string) => `One\n\nThe keeper walked.\n\n:::strip{split="* | *" aspect=2.5}\n::panel{text}\n${body}\n::panel\n:::\n\nThe keeper walked.\n`;

  it('parses to the same blocks with the option', () => {
    const markdown = strip('The strip says 1.');
    expect(typed(markdown)).toEqual(parseMarkdown(markdown));
  });

  it('keeps the empty paragraphs typed in the body, and only those', () => {
    const markdown = strip('First.\n\n\n\nSecond.');
    const at = markdown.indexOf('First.');
    expect(brief(typed(markdown)).slice(3)).toEqual([
      ['paragraph', 'First.', at, at + 6, false],
      ['paragraph', '', at + 8, at + 8, true],
      ['paragraph', 'Second.', at + 10, at + 17, false],
      ['paragraph', 'The keeper walked.', at + 31, at + 49, false],
    ]);
    expect(brief(parseMarkdown(markdown)).slice(3).map((b) => b[1])).toEqual(['First.', 'Second.', 'The keeper walked.']);
  });

  it('pours its body into the panel\'s frame', () => {
    const blocks = wrapComicTextPanels(typed(strip('The strip says 1.')), true).blocks;
    expect(blocks.map((b) => b.type)).toEqual(['paragraph', 'paragraph', 'directive', 'containerStart', 'paragraph', 'containerEnd', 'paragraph']);
  });
});
