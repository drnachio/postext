import { describe, expect, it } from 'vitest';
import { createHistory, groupOf, type HistoryState } from '../editor/history.js';

// #1791: the page editor's history. What a person does in one go is one
// step of undo.

const at = (markdown: string, focus = markdown.length): HistoryState => ({ markdown, selection: { anchor: focus, focus, affinity: 'upstream' } });

/** Type `text` a character at a time from `start`, `gap` ms apart. */
function type(history: ReturnType<typeof createHistory>, start: string, text: string, now: number, gap = 100, inputType = 'insertText') {
  let held = start;
  for (const ch of text) {
    history.push(at(held), at(held + ch), inputType, (now += gap));
    held += ch;
  }
  return { markdown: held, now };
}

describe('groupOf', () => {
  it.each([
    ['insertText', 'type'],
    ['insertCompositionText', 'compose'],
    ['insertFromComposition', 'compose'],
    ['deleteContentBackward', 'back'],
    ['deleteContentForward', 'forward'],
    ['insertParagraph', null],
    ['insertFromPaste', null],
    ['formatBold', null],
    ['deleteWordBackward', null],
  ])('%s joins %s', (inputType, group) => {
    expect(groupOf(inputType)).toBe(group);
  });
});

describe('the history', () => {
  it('typing in one go is one step, and redo brings it back', () => {
    const h = createHistory();
    const { markdown } = type(h, 'One', ' two', 0);
    expect(h.canUndo).toBe(true);
    expect(h.undo()).toEqual(at('One'));
    expect(h.canUndo).toBe(false);
    expect(h.redo()).toEqual(at(markdown));
    expect(h.canRedo).toBe(false);
  });

  it('a pause starts another step', () => {
    const h = createHistory({ groupMs: 500 });
    const first = type(h, '', 'ab', 0);
    type(h, first.markdown, 'cd', first.now + 2000);
    expect(h.undo()).toEqual(at('ab'));
    expect(h.undo()).toEqual(at(''));
    expect(h.undo()).toBeNull();
  });

  it('another kind of edit starts another step: typing, a paragraph, Backspaces', () => {
    const h = createHistory();
    const typed = type(h, '', 'abc', 0);
    h.push(at('abc'), at('abc\n\n'), 'insertParagraph', typed.now + 50);
    h.push(at('abc\n\n'), at('abc\n\nd'), 'insertText', typed.now + 100);
    h.push(at('abc\n\nd'), at('abc\n\n'), 'deleteContentBackward', typed.now + 150);
    h.push(at('abc\n\n'), at('abc'), 'deleteContentBackward', typed.now + 200);
    expect(h.undo()).toEqual(at('abc\n\nd'));
    expect(h.undo()).toEqual(at('abc\n\n'));
    expect(h.undo()).toEqual(at('abc'));
    expect(h.undo()).toEqual(at(''));
  });

  it('typing somewhere else, or after the caret was moved, is another step', () => {
    const h = createHistory();
    h.push(at('ab', 2), at('abc', 3), 'insertText', 10);
    // The caret was put at the start in between.
    h.push(at('abc', 0), at('xabc', 1), 'insertText', 20);
    expect(h.undo()).toEqual(at('abc', 0));
    const sealed = createHistory();
    sealed.push(at('a'), at('ab'), 'insertText', 10);
    sealed.seal();
    sealed.push(at('ab'), at('abc'), 'insertText', 20);
    expect(sealed.undo()).toEqual(at('ab'));
  });

  it('a composition is one step from its first state to its end, however long it takes', () => {
    const h = createHistory({ groupMs: 100 });
    h.push(at('a'), at('ak'), 'insertCompositionText', 0);
    h.push(at('ak'), at('aか'), 'insertCompositionText', 5000);
    h.push(at('aか'), at('a漢'), 'insertFromComposition', 9000);
    // Typing right after it is not part of it.
    h.push(at('a漢'), at('a漢b'), 'insertText', 9010);
    expect(h.undo()).toEqual(at('a漢'));
    expect(h.undo()).toEqual(at('a'));
    expect(h.undo()).toBeNull();
  });

  it('a composition taken back is no step', () => {
    const h = createHistory();
    h.push(at(''), at('a'), 'insertText', 0);
    h.push(at('a'), at('aか'), 'insertCompositionText', 2000);
    h.push(at('aか'), at('a'), 'insertCompositionText', 2100);
    expect(h.undo()).toEqual(at(''));
    expect(h.undo()).toBeNull();
  });

  it('an edit after an undo drops what was undone', () => {
    const h = createHistory();
    h.push(at(''), at('a'), 'insertParagraph', 0);
    h.push(at('a'), at('ab'), 'insertParagraph', 10);
    h.undo();
    h.push(at('a'), at('ac'), 'insertText', 20);
    expect(h.canRedo).toBe(false);
    expect(h.undo()).toEqual(at('a'));
    // What an undo went back over takes no more typing into it.
    h.redo();
    h.push(at('ac'), at('acd'), 'insertText', 30);
    expect(h.undo()).toEqual(at('ac'));
  });

  it('keeps no more steps than its limit', () => {
    const h = createHistory({ limit: 2 });
    for (let i = 0; i < 5; i++) h.push(at(`${i}`), at(`${i + 1}`), 'formatBold', i);
    expect(h.undo()).toEqual(at('4'));
    expect(h.undo()).toEqual(at('3'));
    expect(h.undo()).toBeNull();
  });
});
