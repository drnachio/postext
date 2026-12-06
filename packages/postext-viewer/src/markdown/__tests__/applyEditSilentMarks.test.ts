import { describe, expect, it } from 'vitest';
import { edit } from './kit.js';

// #1829: a directive that prints nothing (`:index{…}`) stands between two
// characters of a block's text. Nothing inside it is a mark, and where a
// block opens with it the directive goes with the block's first words.

const M = ':index{term="x"}';

describe('Enter beside a directive that prints nothing', () => {
  it('at the first letter of a paragraph that opens with one, the empty paragraph goes before the directive', () => {
    expect(edit(`First.\n\n${M}|Second one.`, 'insertParagraph')).toBe(`First.\n\n\n\n${M}|Second one.`);
    expect(edit(`First.\n\n|${M}Second one.`, 'insertParagraph')).toBe(`First.\n\n\n\n${M}|Second one.`);
  });

  it('the same in a list item, a quotation and a heading', () => {
    expect(edit(`First.\n\n- ${M}|two.`, 'insertParagraph')).toBe(`First.\n\n- \n- ${M}|two.`);
    expect(edit(`First.\n\n> ${M}|two.`, 'insertParagraph')).toBe(`First.\n\n> \n\n> ${M}|two.`);
    expect(edit(`First.\n\n## ${M}|two`, 'insertParagraph')).toBe(`First.\n\n\n\n## ${M}|two`);
  });

  it('in the middle of a paragraph the directive stays with the words before it', () => {
    expect(edit(`First.\n\nOne ${M}|two.`, 'insertParagraph')).toBe(`First.\n\nOne ${M}\n\n|two.`);
    expect(edit(`First.\n\nOne |${M}two.`, 'insertParagraph')).toBe(`First.\n\nOne ${M}\n\n|two.`);
  });

  it('a letter further on the paragraph is cut at the caret', () => {
    expect(edit(`First.\n\n${M}Sec|ond one.`, 'insertParagraph')).toBe(`First.\n\n${M}Sec\n\n|ond one.`);
    expect(edit(`First.\n\nOne ${M}t|wo.`, 'insertParagraph')).toBe(`First.\n\nOne ${M}t\n\n|wo.`);
  });
});

describe('typing and deleting beside a directive that prints nothing', () => {
  it('Backspace at the first letter of a paragraph that opens with one joins it to the paragraph before, the directive kept', () => {
    expect(edit(`First.\n\n${M}|Second one.`, 'deleteContentBackward')).toBe(`First.|${M}Second one.`);
    expect(edit(`First.|\n\n${M}Second one.`, 'deleteContentForward')).toBe(`First.|${M}Second one.`);
  });

  it('Backspace after the first letter takes the letter', () => {
    expect(edit(`First.\n\n${M}S|econd one.`, 'deleteContentBackward')).toBe(`First.\n\n${M}|econd one.`);
  });

  it('in the middle of a paragraph Backspace takes the character before the directive', () => {
    expect(edit(`First.\n\nOne ${M}|two.`, 'deleteContentBackward')).toBe(`First.\n\nOne|${M}two.`);
  });

  it('a letter goes in at the caret, on either side of the directive', () => {
    expect(edit(`First.\n\n${M}|Second one.`, 'insertText', 'A')).toBe(`First.\n\n${M}A|Second one.`);
    expect(edit(`First.\n\n|${M}Second one.`, 'insertText', 'A')).toBe(`First.\n\nA|${M}Second one.`);
    expect(edit(`First.\n\nOne ${M}|two.`, 'insertText', 'A')).toBe(`First.\n\nOne ${M}A|two.`);
  });
});
