// The formula round the caret and the one a page selection picked (#1978).
import { describe, expect, it } from 'vitest';
import type { VDTDocument } from 'postext';
import type { PageSelection } from '../../../../selection/pageSelection.js';
import { formulaAtOffset, formulaOfSelection } from './formulaAt.js';

const at = (md: string, marker = '|') => {
  const i = md.indexOf(marker);
  return formulaAtOffset(md.slice(0, i) + md.slice(i + 1), i);
};

describe('formulaAtOffset', () => {
  it('finds the inline formula round the caret, delimiters included', () => {
    expect(at('Let $x^|2$ be.')).toEqual({ tex: 'x^2', display: false, start: 4, end: 9 });
    expect(at('Let |$x$ be.')?.tex).toBe('x');
    expect(at('Let $a$ and $b|$.')?.tex).toBe('b');
    expect(at('Let $a$ a|nd $b$.')).toBeNull();
  });

  it('reads escaped dollars and code spans as text', () => {
    expect(at('Costs \\$5 and \\$|6.')).toBeNull();
    expect(at('Code `$x|$` here.')).toBeNull();
    expect(at('`$y$` then $z|$')?.tex).toBe('z');
  });

  it('reads a display on a line of its own or between two $$ lines', () => {
    expect(at('Text\n\n$$ \\frac{a}{|b} $$\n\nMore')).toMatchObject({ tex: '\\frac{a}{b}', display: true });
    const md = 'Before\n\n$$\na + |b\n= c\n$$\n\nAfter $d$';
    expect(at(md)).toMatchObject({ tex: 'a + b\n= c', display: true });
    expect(at('Before\n\n$$\na + b\n$$\n\nAfter $|d$')?.tex).toBe('d');
  });

  it('finds none in a code block', () => {
    expect(at('```\n$x|$\n```\n')).toBeNull();
    expect(at('```\n$x$\n```\n$y|$')?.tex).toBe('y');
  });
});

const block = (over: Record<string, unknown>) => ({ id: 'b1', type: 'paragraph', bbox: { x: 0, y: 0, width: 300, height: 40 }, lines: [], ...over });
const math = (tex: string, width: number) => ({ kind: 'math', text: '￼', width, mathRender: { tex } });
const text = (width: number) => ({ kind: 'text', text: 'w', width });
const doc = (b: Record<string, unknown>) => ({ pages: [{ index: 0, columns: [], floats: [] }], blocks: [b] }) as unknown as VDTDocument;
const sel = (x: number, y: number, level: 'block' | 'text' = 'block'): PageSelection => ({
  pageIndex: 0,
  chain: [level === 'text' ? { level: 'text', id: 'b1@3', source: { kind: 'markdown', start: 0, end: 1 } } : { level: 'block', id: 'b1', source: { kind: 'markdown', start: 0, end: 9 } }],
  level: 0,
  point: { x, y },
  origin: 'page',
} as unknown as PageSelection);

describe('formulaOfSelection', () => {
  it('reads a display formula off its block', () => {
    const d = doc(block({ type: 'mathDisplay', mathRender: { tex: 'E=mc^2' } }));
    expect(formulaOfSelection(d, sel(10, 10))).toEqual({ tex: 'E=mc^2', display: true });
  });

  it('picks the inline formula nearest the click', () => {
    const lines = [
      { bbox: { x: 0, y: 0, width: 300, height: 20 }, segments: [text(50), math('a', 20), text(100), math('b', 20)] },
      { bbox: { x: 0, y: 20, width: 300, height: 20 }, segments: [math('c', 30), text(50)] },
    ];
    const d = doc(block({ lines }));
    expect(formulaOfSelection(d, sel(60, 5))?.tex).toBe('a');
    expect(formulaOfSelection(d, sel(175, 5, 'text'))?.tex).toBe('b');
    expect(formulaOfSelection(d, sel(10, 30))?.tex).toBe('c');
  });

  it('gives none for a block without formulas', () => {
    expect(formulaOfSelection(doc(block({ lines: [{ bbox: { x: 0, y: 0, width: 10, height: 10 }, segments: [text(10)] }] })), sel(1, 1))).toBeNull();
  });
});
