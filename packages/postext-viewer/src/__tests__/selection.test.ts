import { describe, expect, it } from 'vitest';
import { ordered, sameRange, selectedText, stepOffset } from '../selection.js';
import { fill, labelsOf } from '../labels.js';

describe('selection', () => {
  it('orders a drag either way', () => {
    expect(ordered(9, 3)).toEqual({ start: 3, end: 9 });
    expect(ordered(3, 9)).toEqual({ start: 3, end: 9 });
    expect(sameRange({ start: 1, end: 2 }, { start: 1, end: 2 })).toBe(true);
    expect(sameRange(null, { start: 1, end: 2 })).toBe(false);
  });

  it('reads the selected Markdown', () => {
    expect(selectedText('The **bees** hum', { start: 4, end: 12 })).toBe('**bees**');
    expect(selectedText(undefined, { start: 0, end: 3 })).toBe('');
  });

  it('steps a grapheme, emoji and combining marks whole', () => {
    const md = 'a👩‍👩‍👧b ét';
    expect(stepOffset(md, 1, 1)).toBe(1 + '👩‍👩‍👧'.length);
    expect(stepOffset(md, 1 + '👩‍👩‍👧'.length, -1)).toBe(1);
    const e = md.indexOf('e');
    expect(stepOffset(md, e, 1)).toBe(e + 2);
    expect(stepOffset(md, 0, -1)).toBe(0);
    expect(stepOffset(md, md.length, 1)).toBe(md.length);
  });
});

describe('labels', () => {
  it('fills slots and keeps the kinds the host did not give', () => {
    const l = labelsOf({ page: 'Página {n} de {count}', kinds: { note: 'Nota' } });
    expect(fill(l.page, { n: 2, count: 9 })).toBe('Página 2 de 9');
    expect(l.kinds.note).toBe('Nota');
    expect(l.kinds.strike).toBe('Deletion');
    expect(fill('{kind}: {text}', { kind: 'Nota' })).toBe('Nota: {text}');
  });
});
