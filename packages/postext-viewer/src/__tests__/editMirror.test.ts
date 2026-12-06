import { describe, expect, it } from 'vitest';
import { parseMarkdown, type VDTDocument } from 'postext';
import { mirrorOf, mirrorRange, plainReading } from '../edit/mirror.js';

// #1791: the caret's block as the input surface holds it. The blocks are
// the parser's, dressed as laid-out ones: the mirror reads their source
// maps and nothing of their lines.

function laid(markdown: string, pieces = 1): VDTDocument {
  const blocks = parseMarkdown(markdown, { editing: true })
    .filter((b) => b.sourceMap)
    .flatMap((b, i) =>
      Array.from({ length: pieces }, (_, k) => ({
        id: `b${i}-${k}`,
        type: b.type,
        pageIndex: 0,
        lines: [{ plainStart: 0, plainEnd: b.text.length }],
        sourceStart: b.sourceStart,
        sourceEnd: b.sourceEnd,
        sourceMap: b.sourceMap,
        fontString: '400 12px Serif',
      })),
    );
  return { pages: [{ index: 0, columns: [] }], blocks } as unknown as VDTDocument;
}
const at = (focus: number, anchor = focus) => ({ anchor, focus, affinity: 'downstream' as const });

describe('mirrorOf', () => {
  const md = 'One **bold** word.\n\nSecond one\nover two lines.';

  it('holds the text of the block the caret is in, as it reads, and the caret in its characters', () => {
    const m = mirrorOf(laid(md), md, at(md.indexOf('word')));
    expect(m.text).toBe('One bold word.');
    expect([m.start, m.end]).toEqual([9, 9]);
    expect(m.font).toBe('400 12px Serif');
  });

  it('a selection, whichever way it was made', () => {
    const doc = laid(md);
    const from = md.indexOf('bold');
    expect(mirrorOf(doc, md, at(from + 4, from))).toMatchObject({ start: 4, end: 8 });
    expect(mirrorOf(doc, md, at(from, from + 4))).toMatchObject({ start: 4, end: 8 });
  });

  it('a line end of the file reads as a space', () => {
    const m = mirrorOf(laid(md), md, at(md.indexOf('over')));
    expect(m.text).toBe('Second one over two lines.');
    expect(m.start).toBe(11);
  });

  it('a selection that starts in another block is held from this block\'s edge', () => {
    const m = mirrorOf(laid(md), md, at(md.indexOf('Second') + 6, 2));
    expect([m.start, m.end]).toEqual([0, 6]);
  });

  it('nothing without a caret, without Markdown, or off the text', () => {
    expect(mirrorOf(laid(md), md, null).text).toBe('');
    expect(mirrorOf(laid(md), undefined, at(2)).text).toBe('');
    expect(mirrorOf(laid('One.'), 'One.\n\n\n\n', at(8)).text).toBe('');
  });

  it('a range of its characters is a range of the Markdown', () => {
    const m = mirrorOf(laid(md), md, at(0));
    expect(mirrorRange(m, { start: 4, end: 8 })).toEqual({ start: md.indexOf('bold'), end: md.indexOf('**', 8) });
    // To the end of the text: the end of the block.
    expect(mirrorRange(m, { start: 9, end: 14 })).toEqual({ start: md.indexOf('word'), end: md.indexOf('\n') });
  });
});

describe('plainReading', () => {
  const md = '# A *title*\n\nOne **bold** word.\n\n- item';

  it('reads a range without its marks, a blank line between blocks', () => {
    expect(plainReading(laid(md), md, { start: 0, end: md.length })).toBe('A title\n\nOne bold word.\n\nitem');
  });

  it('only what is inside the range', () => {
    const start = md.indexOf('title');
    expect(plainReading(laid(md), md, { start, end: md.indexOf('bold') + 2 })).toBe('title\n\nOne bo');
  });

  it('a block set in several pieces is read once', () => {
    expect(plainReading(laid(md, 3), md, { start: 0, end: md.length })).toBe('A title\n\nOne bold word.\n\nitem');
  });
});
