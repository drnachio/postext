import { describe, expect, it } from 'vitest';
import { createSorter, deleteMoves, keyCommand, keyInput, type Told } from '../edit/sort.js';

// #1791: what a browser sends while a person writes, sorted into edits.
// The sequences are the ones Chrome 158 sends to an editable element and
// to an EditContext, and the orders Safari and Firefox are documented to
// use; the two paths run whole in Chrome (e2e/edit.mjs).

const key = (k: string, mods: Partial<Record<'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey', boolean>> = {}) =>
  ({ key: k, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, ...mods });
const brief = (told: Told[]) => told.map((t) => [t.inputType, t.text ?? null, t.composing, t.replaces]);
const sorter = (mode: 'steps' | 'commit' = 'steps', mac = true) => createSorter({ mac, mode: () => mode });
const data = (text: string) => ({ getData: (type: string) => (type === 'text/plain' ? text : '') }) as unknown as DataTransfer;

describe('keys that are edits by themselves', () => {
  it.each([
    ['b', { metaKey: true }, true, 'formatBold'],
    ['B', { metaKey: true }, true, 'formatBold'],
    ['i', { metaKey: true }, true, 'formatItalic'],
    ['z', { metaKey: true }, true, 'historyUndo'],
    ['z', { metaKey: true, shiftKey: true }, true, 'historyRedo'],
    ['y', { metaKey: true }, true, null],
    ['b', { ctrlKey: true }, true, null],
    ['b', { ctrlKey: true }, false, 'formatBold'],
    ['z', { ctrlKey: true }, false, 'historyUndo'],
    ['y', { ctrlKey: true }, false, 'historyRedo'],
    ['z', { ctrlKey: true, shiftKey: true }, false, 'historyRedo'],
    ['b', { ctrlKey: true, altKey: true }, false, null],
    ['b', {}, false, null],
  ] as const)('%s %o (mac: %s) asks for %s', (k, mods, mac, command) => {
    expect(keyCommand(key(k, mods), mac)).toBe(command);
  });

  it.each([
    ['Enter', {}, true, 'insertParagraph'],
    ['Enter', { shiftKey: true }, true, 'insertLineBreak'],
    ['Enter', { metaKey: true }, true, null],
    ['Backspace', {}, true, 'deleteContentBackward'],
    ['Backspace', { altKey: true }, true, 'deleteWordBackward'],
    ['Backspace', { metaKey: true }, true, 'deleteSoftLineBackward'],
    ['Delete', { altKey: true }, true, 'deleteWordForward'],
    ['Backspace', { ctrlKey: true }, false, 'deleteWordBackward'],
    ['Delete', { ctrlKey: true }, false, 'deleteWordForward'],
    ['Delete', {}, false, 'deleteContentForward'],
    ['a', {}, false, null],
  ] as const)('%s %o (mac: %s) stands for %s', (k, mods, mac, input) => {
    expect(keyInput(key(k, mods), mac)).toBe(input);
  });

  it('a format key is told once, whether or not the browser sends its input event', () => {
    const s = sorter();
    const pressed = s.key(key('b', { metaKey: true }));
    expect(pressed.handled).toBe(true);
    expect(brief(pressed.told)).toEqual([['formatBold', null, false, 'selection']]);
    expect(s.beforeInput({ inputType: 'formatBold' })).toEqual([]);
    expect(s.expired()).toEqual([]);
    // Asked for from a menu, with no key.
    expect(brief(s.beforeInput({ inputType: 'formatBold' }))).toEqual([['formatBold', null, false, 'selection']]);
  });

  it('Enter and Backspace are told from the key when no input event follows', () => {
    const s = sorter();
    expect(s.key(key('Backspace'))).toEqual({ told: [], handled: false, expect: 'deleteContentBackward' });
    expect(brief(s.expired())).toEqual([['deleteContentBackward', null, false, 'selection']]);
    expect(s.key(key('Enter')).expect).toBe('insertParagraph');
    expect(brief(s.beforeInput({ inputType: 'insertParagraph' }))).toEqual([['insertParagraph', null, false, 'selection']]);
    expect(s.expired()).toEqual([]);
  });
});

describe('input events', () => {
  it('typing, a paragraph, a delete', () => {
    const s = sorter();
    s.key(key('a'));
    expect(brief(s.beforeInput({ inputType: 'insertText', data: 'a' }))).toEqual([['insertText', 'a', false, 'selection']]);
    expect(brief(s.beforeInput({ inputType: 'insertParagraph' }))).toEqual([['insertParagraph', null, false, 'selection']]);
    expect(brief(s.beforeInput({ inputType: 'deleteWordBackward' }))).toEqual([['deleteWordBackward', null, false, 'selection']]);
    expect(s.beforeInput({ inputType: 'insertText', data: '' })).toEqual([]);
  });

  it('a paste carries the clipboard and no text of its own', () => {
    const clip = data('a *b*');
    const [told] = sorter().beforeInput({ inputType: 'insertFromPaste', dataTransfer: clip });
    expect(told).toEqual({ inputType: 'insertFromPaste', dataTransfer: clip, composing: false, replaces: 'selection' });
  });

  it('a correction replaces the range the browser names, with the text from its data', () => {
    const told = sorter().beforeInput({ inputType: 'insertReplacementText', data: null, dataTransfer: data('their'), target: { start: 4, end: 9 } });
    expect(brief(told)).toEqual([['insertReplacementText', 'their', false, { start: 4, end: 9 }]]);
  });

  it('text that arrives with no input event (an EditContext) is an insertion, or a replacement of a range', () => {
    const s = sorter();
    expect(brief(s.inserted('😀', null))).toEqual([['insertText', '😀', false, 'selection']]);
    expect(brief(s.inserted('the', { start: 2, end: 5 }))).toEqual([['insertReplacementText', 'the', false, { start: 2, end: 5 }]]);
    expect(s.inserted('', null)).toEqual([]);
  });

  it.each([
    ['deleteContentBackward', ['previous']],
    ['deleteContentForward', ['next']],
    ['deleteWordBackward', ['previousWord']],
    ['deleteWordForward', ['nextWord']],
    ['deleteSoftLineBackward', ['lineStart']],
    ['deleteSoftLineForward', ['lineEnd']],
    ['deleteHardLineBackward', ['blockStart']],
    ['deleteEntireSoftLine', ['lineStart', 'lineEnd']],
    ['deleteByCut', []],
    ['insertText', []],
  ])('%s reaches by %j', (inputType, moves) => {
    expect(deleteMoves(inputType)).toEqual(moves);
  });
});

describe('a composition, each state told (steps)', () => {
  it('Japanese through an editable element: the first state takes the selection, the next ones what the one before put', () => {
    const s = sorter();
    expect(s.key({ ...key('k'), isComposing: false, keyCode: 229 })).toEqual({ told: [], handled: false, expect: null });
    expect(s.compositionStart()).toEqual([]);
    expect(s.composing).toBe(true);
    expect(brief(s.compositionUpdate('k'))).toEqual([['insertCompositionText', 'k', true, 'selection']]);
    expect(s.beforeInput({ inputType: 'insertCompositionText', data: 'k' })).toEqual([]);
    expect(brief(s.compositionUpdate('か'))).toEqual([['insertCompositionText', 'か', true, 'composition']]);
    expect(s.compositionUpdate('か')).toEqual([]);
    expect(brief(s.compositionUpdate('漢'))).toEqual([['insertCompositionText', '漢', true, 'composition']]);
    expect(s.key({ ...key('Enter'), isComposing: true })).toEqual({ told: [], handled: false, expect: null });
    expect(brief(s.compositionEnd('漢'))).toEqual([['insertFromComposition', '漢', false, 'composition']]);
    expect(s.composing).toBe(false);
  });

  it('cancelled: the end takes back what the states put', () => {
    const s = sorter();
    s.compositionStart();
    s.compositionUpdate('か');
    expect(brief(s.compositionEnd(''))).toEqual([['insertFromComposition', '', false, 'composition']]);
  });

  it('a dead key: the accent, then the letter with it', () => {
    const s = sorter();
    s.compositionStart();
    expect(brief(s.compositionUpdate('´'))).toEqual([['insertCompositionText', '´', true, 'selection']]);
    expect(brief(s.compositionUpdate('á'))).toEqual([['insertCompositionText', 'á', true, 'composition']]);
    expect(brief(s.compositionEnd('á'))).toEqual([['insertFromComposition', 'á', false, 'composition']]);
  });

  it('Safari: the input events after the end say nothing new', () => {
    const s = sorter();
    s.compositionStart();
    s.compositionUpdate('か');
    expect(s.beforeInput({ inputType: 'deleteCompositionText' })).toEqual([]);
    s.compositionEnd('か');
    expect(s.beforeInput({ inputType: 'insertFromComposition', data: 'か' })).toEqual([]);
    expect(brief(s.beforeInput({ inputType: 'insertText', data: 'a' }))).toEqual([['insertText', 'a', false, 'selection']]);
  });

  it('an update with no start before it opens the composition', () => {
    const s = sorter();
    expect(brief(s.compositionUpdate('a'))).toEqual([['insertCompositionText', 'a', true, 'selection']]);
    expect(brief(s.compositionEnd('a'))).toEqual([['insertFromComposition', 'a', false, 'composition']]);
  });

  it('dropped: nothing more is told of it', () => {
    const s = sorter();
    s.compositionStart();
    s.compositionUpdate('か');
    s.drop();
    expect(s.composing).toBe(false);
    expect(s.compositionEnd('か')).toEqual([]);
  });
});

describe('a composition, only its end told (commit)', () => {
  it('one edit with the text committed, in place of the selection', () => {
    const s = sorter('commit');
    s.compositionStart();
    expect(s.compositionUpdate('´')).toEqual([]);
    expect(s.composed).toBe('´');
    expect(s.compositionUpdate('á')).toEqual([]);
    expect(brief(s.compositionEnd('á'))).toEqual([['insertFromComposition', 'á', false, 'selection']]);
  });

  it('cancelled: nothing', () => {
    const s = sorter('commit');
    s.compositionStart();
    s.compositionUpdate('か');
    expect(s.compositionEnd('')).toEqual([]);
  });
});
