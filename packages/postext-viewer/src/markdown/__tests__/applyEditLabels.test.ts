import { describe, expect, it } from 'vitest';
import { applyEdit } from '../applyEdit.js';
import { edit, type } from './kit.js';

// #1818: among the letters of a chip, and of a word of an exercise's
// bank, text goes into the brackets and comes out of them by the letter.

describe('typing among the letters of a chip', () => {
  it('a letter goes in at the caret, inside the brackets', () => {
    expect(edit('One :chip[al|low] two.', 'insertText', 'x')).toBe('One :chip[alx|low] two.');
    expect(edit('One :chip[|allow] two.', 'insertText', 'x')).toBe('One :chip[x|allow] two.');
    expect(edit('One :chip[allow|] two.', 'insertText', 'x')).toBe('One :chip[allowx|] two.');
    expect(edit('One :chip[allow|]{style="key"} two.', 'insertText', 'x')).toBe('One :chip[allowx|]{style="key"} two.');
  });

  it('before the box and after it the letter is the paragraph\'s', () => {
    expect(edit('One |:chip[allow] two.', 'insertText', 'x')).toBe('One x|:chip[allow] two.');
    expect(edit('One :chip[allow]| two.', 'insertText', 'x')).toBe('One :chip[allow]x| two.');
  });

  it('a character Markdown would read is escaped, a bracket too', () => {
    expect(edit('One :chip[al|low] two.', 'insertText', ']')).toBe('One :chip[al\\]|low] two.');
    expect(type('One :chip[al|low] two.', '*a*')).toBe('One :chip[al*a\\*|low] two.');
    expect(type('One :chip[al|low] two.', 'a b')).toBe('One :chip[ala b|low] two.');
  });

  it('with `syntax: markdown` the text is written as it comes', () => {
    expect(edit('One :chip[al|low] two.', 'insertText', '*', { syntax: 'markdown' })).toBe('One :chip[al*|low] two.');
  });

  it('inside a mark of the chip the letter takes the mark', () => {
    expect(edit('One :chip[allow *i|t*] two.', 'insertText', 'x')).toBe('One :chip[allow *ix|t*] two.');
  });

  it('a pasted text of several lines goes in as one', () => {
    expect(edit('One :chip[al|low] two.', 'insertFromPaste', 'a\nb')).toBe('One :chip[ala b|low] two.');
    // The spaces and tabs beside a line end go with it; the others stay.
    expect(edit('One :chip[al|low] two.', 'insertFromPaste', ' a \t\r\n\t b\rc ')).toBe('One :chip[al a b c |low] two.');
  });

  it('text typed over letters selected takes their place, and over all of them keeps the chip', () => {
    expect(edit('One :chip[a‹ll›ow] two.', 'insertText', 'x')).toBe('One :chip[ax|ow] two.');
    expect(edit('One :chip[‹allow›]{style="key"} two.', 'insertText', 'x')).toBe('One :chip[x|]{style="key"} two.');
  });

  it('a composition among the letters replaces what it has put', () => {
    const first = edit('One :chip[al|low] two.', 'insertCompositionText', 'k');
    expect(first).toBe('One :chip[alk|low] two.');
    expect(edit('One :chip[al‹k›low] two.', 'insertCompositionText', 'か')).toBe('One :chip[alか|low] two.');
  });

  it('Enter among the letters opens a paragraph after the chip', () => {
    expect(edit('One :chip[al|low] two.', 'insertParagraph')).toBe('One :chip[allow]\n\n|two.');
  });
});

describe('deleting among the letters of a chip', () => {
  it('Backspace and Delete take the letter next to the caret', () => {
    expect(edit('One :chip[al|low] two.', 'deleteContentBackward')).toBe('One :chip[a|low] two.');
    expect(edit('One :chip[al|low] two.', 'deleteContentForward')).toBe('One :chip[al|ow] two.');
    expect(edit('One :chip[allow|] two.', 'deleteContentBackward')).toBe('One :chip[allo|] two.');
    expect(edit('One :chip[|allow] two.', 'deleteContentForward')).toBe('One :chip[|llow] two.');
  });

  it('the range the page gives for a Backspace takes its letter', () => {
    expect(edit('One :chip[a‹l›low] two.', 'deleteContentBackward')).toBe('One :chip[a|low] two.');
  });

  it('a word goes as far as the chip\'s edge', () => {
    expect(edit('One :chip[allow it|] two.', 'deleteWordBackward')).toBe('One :chip[allow |] two.');
    expect(edit('One :chip[al|low] two.', 'deleteHardLineBackward')).toBe('One :chip[|low] two.');
  });

  it('the chip goes with its last letter', () => {
    expect(edit('One :chip[a|]{style="key"} two.', 'deleteContentBackward')).toBe('One | two.');
    expect(edit('One :chip[‹allow›] two.', 'deleteContentBackward')).toBe('One | two.');
  });

  it('a mark left empty goes with its letters', () => {
    expect(edit('One :chip[allow *‹it›*] two.', 'deleteContentBackward')).toBe('One :chip[allow |] two.');
  });

  it('the edge of the box is no character: a Backspace after the box takes the last letter', () => {
    expect(edit('One :chip[allow‹]›two.', 'deleteContentBackward')).toBe('One :chip[allo|]two.');
    expect(edit('One :chip[allow‹]{style="key"}› two.', 'deleteContentBackward')).toBe('One :chip[allo|]{style="key"} two.');
  });

  it('a Backspace at the first letter takes what stands before the box', () => {
    expect(edit('One ‹:chip[›allow] two.', 'deleteContentBackward')).toBe('One:chip[|allow] two.');
    expect(edit('One :chip[|allow] two.', 'deleteContentBackward')).toBe('One:chip[|allow] two.');
  });

  it('a Delete before the box takes the first letter, and at the last letter what stands after the box', () => {
    expect(edit('One ‹:chip[›allow] two.', 'deleteContentForward')).toBe('One :chip[|llow] two.');
    expect(edit('One :chip[allow‹]› two.', 'deleteContentForward')).toBe('One :chip[allow|]two.');
    expect(edit('One :chip[allow|] two.', 'deleteContentForward')).toBe('One :chip[allow|]two.');
  });

  it('a selection from the text into a chip takes the text and the letters selected', () => {
    expect(edit('O‹ne :chip[al›low] two.', 'deleteContentBackward')).toBe('O|:chip[low] two.');
    expect(edit('One :chip[al‹low] tw›o.', 'deleteContentBackward')).toBe('One :chip[al|]o.');
    expect(edit('O‹ne :chip[allow›] two.', 'deleteContentBackward')).toBe('O| two.');
    expect(edit('One :chip[al‹low] and :chip[ot›her] two.', 'deleteContentBackward')).toBe('One :chip[al|]:chip[her] two.');
  });

  it('text typed over such a selection goes where the caret is left', () => {
    expect(edit('O‹ne :chip[al›low] two.', 'insertText', 'x')).toBe('Ox|:chip[low] two.');
  });
});

const bank = (line: string) => `:::exercise{bank}\nFill the [[gap]].\n\n${line}\n:::\n`;

/** As `edit` of the kit, the caret written `¦`: a bank has bars of its own. */
function bedit(text: string, inputType: string, typed?: string): string | null {
  const a = text.indexOf('‹');
  const at = text.indexOf('¦');
  const markdown = text.replace(/[‹›¦]/g, '');
  const range = a >= 0 ? { start: a, end: text.indexOf('›') - 1 } : { start: at, end: at };
  const out = applyEdit(markdown, { inputType, range, ...(typed !== undefined ? { text: typed } : {}) });
  if (!out) return null;
  const { anchor, focus } = out.selection;
  if (anchor !== focus) throw new Error('a selection left');
  return out.markdown.slice(0, focus) + '¦' + out.markdown.slice(focus);
}

describe('the words of a bank', () => {
  it('a letter goes in at the caret', () => {
    expect(bedit(bank('::bank[sto¦ne | wind]'), 'insertText', 'x')).toBe(bank('::bank[stox¦ne | wind]'));
    expect(bedit(bank('::bank[¦stone | wind]'), 'insertText', 'x')).toBe(bank('::bank[x¦stone | wind]'));
    expect(bedit(bank('::bank[stone¦ | wind]'), 'insertText', 'x')).toBe(bank('::bank[stonex¦ | wind]'));
    expect(bedit(bank('::bank[stone | wind¦]'), 'insertText', 'x')).toBe(bank('::bank[stone | windx¦]'));
  });

  it('a bar typed is a bar: the word becomes two', () => {
    expect(bedit(bank('::bank[sto¦ne | wind]'), 'insertText', '|')).toBe(bank('::bank[sto|¦ne | wind]'));
  });

  it('Backspace and Delete take a letter of the word', () => {
    expect(bedit(bank('::bank[sto¦ne | wind]'), 'deleteContentBackward')).toBe(bank('::bank[st¦ne | wind]'));
    expect(bedit(bank('::bank[sto¦ne | wind]'), 'deleteContentForward')).toBe(bank('::bank[sto¦e | wind]'));
    expect(bedit(bank('::bank[stone | w‹i›nd]'), 'deleteContentBackward')).toBe(bank('::bank[stone | w¦nd]'));
  });

  it('at the edge of a word a delete takes nothing', () => {
    expect(bedit(bank('::bank[stone | ¦wind]'), 'deleteContentBackward')).toBeNull();
    expect(bedit(bank('::bank[stone‹ | ›wind]'), 'deleteContentBackward')).toBeNull();
    expect(bedit(bank('::bank[stone¦ | wind]'), 'deleteContentForward')).toBeNull();
    expect(bedit(bank('::bank[stone | wind¦]'), 'deleteContentForward')).toBeNull();
    expect(bedit(bank('::bank[¦stone | wind]'), 'deleteContentBackward')).toBeNull();
  });

  it('a word goes with its last letter, and the bar with it', () => {
    expect(bedit(bank('::bank[stone | w¦ | fire]'), 'deleteContentBackward')).toBe(bank('::bank[stone | ¦fire]'));
    expect(bedit(bank('::bank[stone | ‹wind›]'), 'deleteContentBackward')).toBe(bank('::bank[stone¦]'));
  });

  it('a selection over two words takes their letters and leaves the bar', () => {
    expect(bedit(bank('::bank[sto‹ne | wi›nd]'), 'deleteContentBackward')).toBe(bank('::bank[sto¦ | nd]'));
  });

  it('Enter and a line break do nothing there', () => {
    expect(bedit(bank('::bank[sto¦ne | wind]'), 'insertParagraph')).toBeNull();
    expect(bedit(bank('::bank[sto¦ne | wind]'), 'insertLineBreak')).toBeNull();
  });

  it('the text round the exercise is written as before', () => {
    expect(bedit(bank('::bank[stone | wind]').replace('Fill', 'Fi¦ll'), 'insertText', 'x')).toBe(bank('::bank[stone | wind]').replace('Fill', 'Fix¦ll'));
  });
});
