import { describe, it, expect } from 'vitest';
import { fontParts, fontPx } from '../../geometry/fontPx.js';

describe('fontPx', () => {
  it('reads the px size of a font shorthand', () => {
    expect(fontPx('italic 600 11.5px Lora')).toBe(11.5);
    expect(fontPx('16px "Source Serif 4", serif')).toBe(16);
    expect(fontPx('bold Lora')).toBeUndefined();
    expect(fontPx(undefined)).toBeUndefined();
    expect(fontPx('px 0px 12px Lora')).toBe(12);
  });
  it('stays linear on long runs that never make a size', () => {
    const long = '0'.repeat(200_000) + ' ' + '.'.repeat(200_000) + ' ' + '\t\t'.repeat(100_000);
    const t = performance.now();
    expect(fontPx(long)).toBeUndefined();
    expect(fontParts('.px\t' + long)).toEqual({});
    expect(performance.now() - t).toBeLessThan(500);
  });
});

describe('fontParts', () => {
  it('splits size, family, weight and style', () => {
    expect(fontParts('italic 600 11.5px Lora, serif')).toEqual({ size: 11.5, family: 'Lora, serif', weight: '600', style: 'italic' });
    expect(fontParts('14px Inter')).toEqual({ size: 14, family: 'Inter' });
  });
});
