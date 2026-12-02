import { describe, expect, it } from 'vitest';
import { resolvePageConfig, PAGE_SIZE_PRESETS } from '../../defaults/page.js';

describe('resolvePageConfig size presets', () => {
  it('derives width and height from a named preset', () => {
    const page = resolvePageConfig({ sizePreset: '21x28' });
    expect(page.width).toEqual(PAGE_SIZE_PRESETS['21x28'].width);
    expect(page.height).toEqual(PAGE_SIZE_PRESETS['21x28'].height);
  });

  it('keeps explicit dimensions over the preset, filling only the missing side', () => {
    const page = resolvePageConfig({ sizePreset: '12x19', width: { value: 30, unit: 'cm' } });
    expect(page.width).toEqual({ value: 30, unit: 'cm' });
    expect(page.height).toEqual(PAGE_SIZE_PRESETS['12x19'].height);
  });

  it('uses explicit dimensions for the custom preset', () => {
    const page = resolvePageConfig({
      sizePreset: 'custom',
      width: { value: 30, unit: 'cm' },
      height: { value: 40, unit: 'cm' },
    });
    expect(page.width).toEqual({ value: 30, unit: 'cm' });
    expect(page.height).toEqual({ value: 40, unit: 'cm' });
  });

  it.each([
    ['broadsheet', 375, 597],
    ['berliner', 315, 470],
    ['tabloid', 280, 430],
    ['compact', 297, 420],
    ['84x108/32', 130, 200],
    ['60x90/16', 145, 215],
  ] as const)('sizes the %s format in millimetres (#506, #1747)', (preset, w, h) => {
    const page = resolvePageConfig({ sizePreset: preset });
    expect(page.width).toEqual({ value: w, unit: 'mm' });
    expect(page.height).toEqual({ value: h, unit: 'mm' });
  });
});
