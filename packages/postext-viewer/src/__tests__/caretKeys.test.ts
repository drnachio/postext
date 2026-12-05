import { describe, expect, it } from 'vitest';
import { caretBox, keyMove, leastScroll, nearestPagePoint } from '../caretKeys.js';

const key = (k: string, mods: Partial<{ altKey: boolean; ctrlKey: boolean; metaKey: boolean }> = {}) =>
  ({ key: k, altKey: false, ctrlKey: false, metaKey: false, ...mods });
const rtl = { writingMode: 'horizontal-tb', direction: 'rtl' } as never;
const vertical = { writingMode: 'vertical-rl' } as never;

describe('the move a key asks for', () => {
  it('moves by a character along the line and by a line across it', () => {
    expect(keyMove(key('ArrowLeft'), undefined, true)).toMatchObject({ kind: 'move', move: 'left', backward: true, collapses: true, across: false });
    expect(keyMove(key('ArrowRight'), undefined, true)).toMatchObject({ move: 'right', backward: false, collapses: true });
    expect(keyMove(key('ArrowUp'), undefined, true)).toMatchObject({ move: 'up', backward: true, collapses: false, across: true });
    expect(keyMove(key('ArrowDown'), undefined, false)).toMatchObject({ move: 'down', backward: false, across: true });
  });

  it('reads Option and Command on a Mac, Ctrl elsewhere', () => {
    expect(keyMove(key('ArrowRight', { altKey: true }), undefined, true)).toMatchObject({ move: 'wordRight', wordStop: 'end' });
    expect(keyMove(key('ArrowRight', { ctrlKey: true }), undefined, false)).toMatchObject({ move: 'wordRight', wordStop: 'start' });
    expect(keyMove(key('ArrowUp', { altKey: true }), undefined, true)).toMatchObject({ move: 'wordUp', backward: true });
    expect(keyMove(key('ArrowLeft', { metaKey: true }), undefined, true)).toMatchObject({ move: 'lineStart' });
    expect(keyMove(key('ArrowRight', { metaKey: true }), undefined, true)).toMatchObject({ move: 'lineEnd' });
    expect(keyMove(key('ArrowUp', { metaKey: true }), undefined, true)).toMatchObject({ move: 'textStart' });
    expect(keyMove(key('ArrowDown', { metaKey: true }), undefined, true)).toMatchObject({ move: 'textEnd' });
    expect(keyMove(key('Home'), undefined, true)).toMatchObject({ move: 'lineStart' });
    expect(keyMove(key('End'), undefined, false)).toMatchObject({ move: 'lineEnd' });
    expect(keyMove(key('Home', { ctrlKey: true }), undefined, false)).toMatchObject({ move: 'textStart' });
    expect(keyMove(key('End', { metaKey: true }), undefined, true)).toMatchObject({ move: 'textEnd' });
    expect(keyMove(key('a', { metaKey: true }), undefined, true)).toMatchObject({ kind: 'all' });
    expect(keyMove(key('a', { ctrlKey: true }), undefined, false)).toMatchObject({ kind: 'all' });
    expect(keyMove(key('PageDown'), undefined, false)).toMatchObject({ kind: 'view', backward: false });
    expect(keyMove(key('Escape'), undefined, false)).toMatchObject({ kind: 'collapse' });
  });

  it('leaves the browser and the system their keys', () => {
    expect(keyMove(key('a'), undefined, true)).toBeNull();
    expect(keyMove(key('ArrowLeft', { altKey: true }), undefined, false)).toBeNull();
    expect(keyMove(key('ArrowLeft', { ctrlKey: true }), undefined, true)).toBeNull();
    expect(keyMove(key('ArrowLeft', { metaKey: true }), undefined, false)).toBeNull();
    expect(keyMove(key('c', { metaKey: true }), undefined, true)).toBeNull();
    expect(keyMove(key('=', { ctrlKey: true }), undefined, false)).toBeNull();
  });

  it('knows which way the text runs', () => {
    // On a right-to-left page Left goes on in the text and Command + Left
    // ends the line.
    expect(keyMove(key('ArrowLeft'), rtl, true)).toMatchObject({ move: 'left', backward: false });
    expect(keyMove(key('ArrowLeft', { metaKey: true }), rtl, true)).toMatchObject({ move: 'lineEnd' });
    // On a vertical page the line runs down: Up and Down walk it, Left and
    // Right change line.
    expect(keyMove(key('ArrowDown'), vertical, true)).toMatchObject({ move: 'down', collapses: true, across: false, backward: false });
    expect(keyMove(key('ArrowLeft'), vertical, true)).toMatchObject({ move: 'left', collapses: false, across: true, backward: false });
    expect(keyMove(key('ArrowUp', { metaKey: true }), vertical, true)).toMatchObject({ move: 'lineStart' });
    expect(keyMove(key('ArrowRight', { metaKey: true }), vertical, true)).toMatchObject({ move: 'textStart' });
  });
});

describe('the scroll that follows the caret', () => {
  it('moves by the least that shows the line, with a margin', () => {
    expect(leastScroll(100, 400, 200, 220)).toBe(100);
    expect(leastScroll(100, 400, 490, 510)).toBe(510 + 24 - 400);
    expect(leastScroll(100, 400, 90, 110)).toBe(66);
    expect(leastScroll(10, 400, 5, 25)).toBe(0);
  });

  it('puts a caret on the track', () => {
    const boxes = [{ top: 16, left: 100, width: 300, height: 400 }, { top: 432, left: 100, width: 300, height: 400 }];
    const line = { pageIndex: 1, blockId: 'b', from: { x: 50, y: 60 }, to: { x: 50, y: 80 } };
    expect(caretBox(boxes, 0.5, 10, line)).toEqual({ left: 120, right: 120, top: 457, bottom: 467 });
    expect(caretBox(boxes, 0.5, 10, { ...line, pageIndex: 5 })).toBeNull();
  });

  it('finds the page point under a track point, or the nearest', () => {
    const boxes = [{ top: 16, left: 100, width: 300, height: 400 }, { top: 432, left: 100, width: 300, height: 400 }];
    expect(nearestPagePoint(boxes, 0.5, 0, 150, 116, false)).toEqual({ pageIndex: 0, x: 100, y: 200 });
    expect(nearestPagePoint(boxes, 0.5, 0, 50, 116, false)).toBeNull();
    // Left of the first page: its edge at that height.
    expect(nearestPagePoint(boxes, 0.5, 0, 50, 116, true)).toEqual({ pageIndex: 0, x: 0, y: 200 });
    // In the gap, nearer the second page: its top.
    expect(nearestPagePoint(boxes, 0.5, 0, 150, 428, true)).toEqual({ pageIndex: 1, x: 100, y: 0 });
    // Under the last page.
    expect(nearestPagePoint(boxes, 0.5, 0, 150, 2000, true)).toEqual({ pageIndex: 1, x: 100, y: 800 });
  });
});
