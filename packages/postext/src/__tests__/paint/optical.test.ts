import { describe, expect, it, vi } from 'vitest';
import { beginOpticalPage, opticalFont, opticalPage } from '../../paint/optical.js';
import { contextTextWidth, fillContextText, measureContextText, strokeContextText } from '../../canvas-backend/contextText.js';
import { letterSpacingOf, setLetterSpacing } from '../../canvas-backend/contextState.js';

const page = { dpi: 300, opticalFonts: ['Roboto Flex'] };
const font = 'italic 600 166.6667px "Roboto Flex", serif';

type State = { font: string; scale: number; lineWidth: number; letterSpacing: string };

function painter() {
  const stack: State[] = [];
  const shown: [string, number, number, number, number][] = [];
  let scale = 1;
  const ctx = {
    font, lineWidth: 3, letterSpacing: '0px',
    save() { stack.push({ font: this.font, lineWidth: this.lineWidth, letterSpacing: this.letterSpacing, scale }); },
    restore() {
      const prior = stack.pop()!;
      this.font = prior.font;
      scale = prior.scale;
      this.letterSpacing = prior.letterSpacing;
      this.lineWidth = prior.lineWidth;
    },
    scale(x: number, y: number) { expect(x).toBe(y); scale *= x; },
    fillText(_text: string, x: number, y: number) {
      shown.push([this.font, x * scale, y * scale, 0, parseFloat(this.letterSpacing) * scale]);
    },
    strokeText(text: string, x: number, y: number) {
      this.fillText(text, x, y);
      shown.at(-1)![3] = this.lineWidth * scale;
    },
    measureText(text: string) {
      if (text === 'throw') throw new Error('font failed');
      const em = parseFloat(this.font.split(' ')[2]!);
      return { width: em * 5, actualBoundingBoxLeft: -em / 10, fontBoundingBoxDescent: em / 4 } as TextMetrics;
    },
  };
  return { ctx, shown, stack };
}

describe('optical size in a Canvas painting (#2763)', () => {
  it('keeps the family, weight, tracking, stroke and page coordinates', () => {
    const { ctx, shown, stack } = painter();
    setLetterSpacing(ctx, 1.75);
    const end = beginOpticalPage(ctx, page.dpi, page.opticalFonts);
    fillContextText(ctx, 'Hamburgefonts', 17, 26);
    strokeContextText(ctx, 'Hamburgefonts', 17, 26);
    for (const [family, x, y, , tracking] of shown) {
      expect(family).toBe('italic 600 53.3px "Roboto Flex", serif');
      expect(x).toBeCloseTo(17);
      expect(y).toBeCloseTo(26);
      expect(tracking).toBeCloseTo(1.75);
    }
    expect(shown[1]![3]).toBeCloseTo(3);
    const m = measureContextText(ctx, 'a');
    expect(m.width).toBeCloseTo(166.6667 * 5);
    expect(m.width).toEqual(contextTextWidth(ctx, 'a'));
    expect(m.actualBoundingBoxLeft).toBeCloseTo(-16.66667);
    expect(m.fontBoundingBoxDescent).toBeCloseTo(166.6667 / 4);
    expect(() => measureContextText(ctx, 'throw')).toThrow('font failed');
    expect(stack).toHaveLength(0);
    expect(letterSpacingOf(ctx)).toBe(1.75);
    expect(ctx.font).toBe(font);
    expect(ctx.lineWidth).toBe(3);
    end!();
    expect(opticalPage(ctx)).toBeUndefined();
  });

  it('respects explicit sizes and scopes a second painting to its own context', () => {
    const { ctx, shown } = painter();
    expect(beginOpticalPage(ctx, 96, page.opticalFonts)).toBeUndefined();
    expect(opticalFont('40px "Roboto Flex@opsz=11"', page)).toBeNull();
    expect(opticalFont('40px "Static"', page)).toBeNull();
    expect(opticalFont('40px "Roboto Flex@onum"', page)?.font).toBe('12.8px "Roboto Flex@onum"');
    const end = beginOpticalPage(ctx, 300, page.opticalFonts)!;
    const finish = beginOpticalPage(ctx, 96, page.opticalFonts)!;
    fillContextText(ctx, 'a', 1, 1);
    finish();
    fillContextText(ctx, 'a', 1, 1);
    end();
    fillContextText(ctx, 'a', 1, 1);
    expect(shown.map(([f]) => f)).toEqual([font, font.replace('166.6667', '53.3'), font]);
  });

  it('releases the shared dotted text raster before painting a 96 dpi document', async () => {
    const { ctx, shown } = painter();
    vi.stubGlobal('OffscreenCanvas', class {
      getContext() {
        return Object.assign(ctx, {
          setTransform() {},
          getImageData() { return { data: new Uint8ClampedArray(0) }; },
        });
      }
    });
    try {
      const { textDots } = await import('../../paint/textDots.js');
      const req = { text: 'Hamburgefonts', font, spacingPx: 20 };
      textDots({ ...req, optical: page });
      textDots({ ...req, font: font.replace('166.6667', '53.3333') });
      expect(shown.map(([f]) => f)).toEqual([font.replace('166.6667', '53.3'), font.replace('166.6667', '53.3333')]);
      expect(opticalPage(ctx)).toBeUndefined();
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
