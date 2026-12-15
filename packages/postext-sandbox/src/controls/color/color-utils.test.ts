import { describe, it, expect } from 'vitest';
import {
  formatColor,
  hexAlpha,
  hexToRgb,
  hexWithAlpha,
  hexWithoutAlpha,
  hslToRgb,
  rgbToHex,
  rgbToHsl,
} from './color-utils.js';

// EF-30: colour values may carry alpha in any of the forms the engine
// paints (`#rrggbbaa`, `#rgba`, `rgba()`); the picker reads them all.
describe('colour alpha helpers', () => {
  it('read the alpha of every colour form', () => {
    expect(hexAlpha('#ff0000')).toBe(100);
    expect(hexAlpha('#ff000080')).toBe(50);
    expect(hexAlpha('transparent')).toBe(0);
    expect(hexAlpha('#f008')).toBe(53);
    expect(hexAlpha('rgba(0, 0, 255, 0.25)')).toBe(25);
    expect(hexAlpha('rgb(0 0 255 / 40%)')).toBe(40);
    expect(hexAlpha('hsla(120, 100%, 50%, 0.5)')).toBe(50);
    expect(hexAlpha('hsl(240 100% 50% / 20%)')).toBe(20);
  });

  it('strip the alpha to a six-digit hex', () => {
    expect(hexWithoutAlpha('#ff000080')).toBe('#ff0000');
    expect(hexWithoutAlpha('#f008')).toBe('#ff0000');
    expect(hexWithoutAlpha('#abc')).toBe('#aabbcc');
    expect(hexWithoutAlpha('rgba(0, 0, 255, 0.25)')).toBe('#0000ff');
    expect(hexWithoutAlpha('rgb(100% 0% 50% / 80%)')).toBe('#ff0080');
    expect(hexWithoutAlpha('hsl(120, 100%, 50%)')).toBe('#00ff00');
    expect(hexWithoutAlpha('rebeccapurple')).toBe('#663399');
    expect(hexWithoutAlpha('color(srgb 1 0 0 / 0.5)')).toBe('#ff0000');
    expect(hexWithoutAlpha('transparent')).toBe('#000000');
  });

  it('write hex with alpha back', () => {
    expect(hexWithAlpha('#0000ff', 25)).toBe('#0000ff40');
    expect(hexWithAlpha('#0000ff', 100)).toBe('#0000ff');
    expect(hexWithAlpha('#0000ff', 0)).toBe('transparent');
  });

  it('convert between hex, RGB, and HSL accurately', () => {
    expect(hexToRgb('#336699')).toEqual({ r: 51, g: 102, b: 153 });
    expect(hexToRgb('rgb(51, 102, 153)')).toEqual({ r: 51, g: 102, b: 153 });
    expect(rgbToHex({ r: 51, g: 102, b: 153 })).toBe('#336699');
    expect(rgbToHsl({ r: 255, g: 0, b: 0 })).toEqual({ h: 0, s: 100, l: 50 });
    expect(rgbToHsl({ r: 0, g: 255, b: 0 })).toEqual({ h: 120, s: 100, l: 50 });
    expect(rgbToHsl({ r: 0, g: 0, b: 255 })).toEqual({ h: 240, s: 100, l: 50 });
    expect(rgbToHsl({ r: 128, g: 128, b: 128 })).toEqual({ h: 0, s: 0, l: 50 });
    expect(hslToRgb({ h: 0, s: 100, l: 50 })).toEqual({ r: 255, g: 0, b: 0 });
    expect(hslToRgb({ h: 120, s: 100, l: 50 })).toEqual({ r: 0, g: 255, b: 0 });
    expect(hslToRgb({ h: 240, s: 100, l: 50 })).toEqual({ r: 0, g: 0, b: 255 });
    expect(hslToRgb({ h: 210, s: 50, l: 40 })).toEqual({ r: 51, g: 102, b: 153 });
    expect(formatColor('#ff000080', 'hsl')).toBe('0°, 100%, 50% 50%');
    expect(() => hexToRgb('not-a-color')).toThrow(TypeError);
  });
});
