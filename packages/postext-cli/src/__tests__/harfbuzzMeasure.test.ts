import { afterEach, beforeEach, describe, expect, it } from 'bun:test';
import { readFileSync } from 'node:fs';
import fontkit from '@pdf-lib/fontkit';
import { harfbuzzWasm } from '../assets';
import {
  DEFAULT_STATE,
  forgetMeasuredFaces,
  hheaMetrics,
  installFontFileMeasure,
  measureFromFontFile,
  noteMeasuredFace,
  useHarfBuzzBinary,
  type ContextState,
} from '../fonts/harfbuzzMeasure';

// #1942 (from #1937): the command line measures text from the font files
// with HarfBuzz, so a book breaks the same on Linux, macOS and Windows.
// Every expectation here comes from the font file itself, never from
// Skia, whose widths depend on the OS this test runs on.

const fontFile = (name: string) => new Uint8Array(readFileSync(new URL(`../../fonts/${name}`, import.meta.url)));
const REGULAR = fontFile('EBGaramond-400.ttf');
const BOLD = fontFile('EBGaramond-700.ttf');
const PX = 14;

interface FontkitFont {
  unitsPerEm: number;
  layout(text: string, features?: Record<string, boolean>): { positions: { xAdvance: number }[] };
}
const regular = fontkit.create(REGULAR as unknown as Buffer) as unknown as FontkitFont;

/** The width of `text` at {@link PX}: its design advances with GPOS. */
function designWidth(text: string, features?: Record<string, boolean>): number {
  return (regular.layout(text, features).positions.reduce((sum, p) => sum + p.xAdvance, 0) * PX) / regular.unitsPerEm;
}

function state(changes: Partial<ContextState> = {}): ContextState {
  return { ...DEFAULT_STATE, font: `${PX}px "EB Garamond", serif`, ...changes };
}

beforeEach(() => {
  useHarfBuzzBinary(harfbuzzWasm);
  noteMeasuredFace('EB Garamond', 400, 'normal', REGULAR);
  noteMeasuredFace('EB Garamond', 700, 'normal', BOLD);
});
afterEach(() => forgetMeasuredFaces());

describe('text measured from the font files (#1942)', () => {
  it('a word is as wide as the font\'s advances and kerning make it', () => {
    for (const word of ['officers', 'responsibility', 'AVATAR', 'Tower, yes.', 'Съешь', 'ἐπιστήμης']) {
      expect(measureFromFontFile(state(), word)!.width).toBeCloseTo(designWidth(word), 9);
    }
  });

  it('chooses the face the font shorthand asks for', () => {
    const bold = measureFromFontFile(state({ font: `700 ${PX}px "EB Garamond"` }), 'officers')!.width;
    expect(bold).toBeGreaterThan(measureFromFontFile(state(), 'officers')!.width);
  });

  it('kerning off is the advances alone', () => {
    expect(measureFromFontFile(state({ fontKerning: 'none' }), 'AVATAR')!.width).toBeCloseTo(designWidth('AVATAR', { kern: false }), 9);
  });

  it('letter spacing follows every glyph but an invisible one and turns ligatures off', () => {
    const spaced = (text: string) => measureFromFontFile(state({ letterSpacing: '2px' }), text)!.width;
    const plain = (text: string) => measureFromFontFile(state(), text)!.width;
    // The pair still kerns; only the ligature goes.
    expect(spaced('fi')).toBeCloseTo(designWidth('fi', { liga: false }) + 4, 9);
    expect(plain('fi')).toBeLessThan(designWidth('fi', { liga: false }));
    // A soft hyphen takes none; a mark of its own takes some, as on a canvas.
    expect(spaced('co­op')).toBeCloseTo(plain('coop') - (plain('coop') - plain('co') - plain('op')) + 8, 9);
    expect(spaced('x́̂') - plain('x́̂')).toBeCloseTo(6, 9);
  });

  it('word spacing follows every space and tab', () => {
    const delta = (text: string) => measureFromFontFile(state({ wordSpacing: '3px' }), text)!.width - measureFromFontFile(state(), text)!.width;
    expect(delta('a b c')).toBeCloseTo(6, 9);
    expect(delta('a\tb')).toBeCloseTo(3, 9);
    expect(delta('a b')).toBeCloseTo(0, 9);
  });

  it('does not kern or join across a soft hyphen', () => {
    expect(measureFromFontFile(state(), 'f­i')!.width).toBeCloseTo(designWidth('f') + designWidth('i'), 9);
  });

  it('shapes each script on its own', () => {
    const mixed = measureFromFontFile(state(), 'a(συν)b')!.width;
    expect(mixed).toBeCloseTo(designWidth('a(') + designWidth('συν)') + designWidth('b'), 9);
  });

  it('the font box is the hhea ascender and descender in whole pixels', () => {
    const m = measureFromFontFile(state(), 'Hg')!;
    const { ascender, descender } = hheaMetrics(REGULAR)!;
    expect(m.fontBoundingBoxAscent).toBe(Math.round((ascender * PX) / 1000));
    expect(m.fontBoundingBoxDescent).toBe(Math.round((descender * PX) / 1000));
    expect(m.actualBoundingBoxAscent).toBeGreaterThan(0);
    expect(m.actualBoundingBoxDescent).toBeGreaterThan(0);
  });

  it('leaves to the canvas what it does not take yet', () => {
    expect(measureFromFontFile(state(), 'كتاب')).toBeUndefined();
    expect(measureFromFontFile(state(), '中文')).toBeUndefined();
    expect(measureFromFontFile(state({ direction: 'rtl' }), 'abc')).toBeUndefined();
    expect(measureFromFontFile(state({ textBaseline: 'middle' }), 'abc')).toBeUndefined();
    expect(measureFromFontFile(state({ font: '14px "Unknown Face"' }), 'abc')).toBeUndefined();
    expect(measureFromFontFile(state({ letterSpacing: '0.1em' }), 'abc')).toBeUndefined();
  });

  it('answers measureText on a context, the canvas for the rest', () => {
    class Context {
      private f = '10px sans-serif';
      get font(): string { return this.f; }
      set font(v: string) { this.f = v; }
      measureText(text: string): { width: number } { return { width: text.length * 1000 }; }
    }
    installFontFileMeasure(Context.prototype, harfbuzzWasm);
    const ctx = new Context();
    expect(ctx.measureText('abc').width).toBe(3000);
    ctx.font = `${PX}px "EB Garamond"`;
    expect(ctx.measureText('officers').width).toBeCloseTo(designWidth('officers'), 9);
    expect(ctx.measureText('中文').width).toBe(2000);
  });
});
