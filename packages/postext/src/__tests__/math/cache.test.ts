import { describe, expect, it } from 'vitest';
import { FormulaCache } from '../../math/cache.js';

describe('formula cache budgets', () => {
  it('counts source and markup and keeps a recently used entry through eviction', () => {
    const cache = new FormulaCache<number>(9);
    cache.put('aa', 1, '12');
    cache.put('b', 2, '3456');
    expect(cache.get('aa')).toBe(1);
    cache.put('c', 3, '789');
    expect(cache.get('b')).toBeUndefined();
    expect(cache.get('c')).toBe(3);
    expect(cache.get('aa')).toBe(1);
    cache.put('wide', 4, 'abcdef');
    expect(cache.get('wide')).toBeUndefined();
    expect(cache.get('c')).toBe(3);
    expect(cache.get('aa')).toBe(1);
  });

  it('can release a replaced or cleared drawing without charging its successor', () => {
    const cache = new FormulaCache<number>(8);
    cache.put('x', 1, '1234567');
    cache.put('x', 2, '123');
    cache.put('y', 3, '456');
    expect(cache.get('x')).toBe(2);
    expect(cache.get('y')).toBe(3);
    cache.clear();
    expect(cache.get('x')).toBeUndefined();
    expect(cache.get('y')).toBeUndefined();
    cache.put('z', 4, '1234567');
    expect(cache.get('z')).toBe(4);
  });

  it('keeps at most 4096 entries even for short input', () => {
    const cache = new FormulaCache<number>(100_000);
    for (let i = 0; i <= 4096; i++) cache.put(String(i), i, 'x');
    expect(cache.get('0')).toBeUndefined();
    expect(cache.get('1')).toBe(1);
    expect(cache.get('4096')).toBe(4096);
  });
});
