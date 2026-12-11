import { describe, it, expect, beforeAll } from 'vitest';
import { readFileSync } from 'node:fs';
import fontkit from '@pdf-lib/fontkit';
import { HB_CLASS_INVISIBLE, HB_CLASS_SPACE, instantiateHarfBuzzSync, loadHarfBuzz, type HarfBuzz } from 'postext/shaping';

// #1942: the binding measures a run (its advance, spacing and ink) for a
// host that sets text from the font files, the same on every platform.

// The command line's own body face: a full Latin face with GPOS kerning.
const GARAMOND = new Uint8Array(readFileSync(new URL('../../../postext-cli/fonts/EBGaramond-400.ttf', import.meta.url)));
const WASM = readFileSync(new URL('../../node_modules/harfbuzzjs/dist/harfbuzz.wasm', import.meta.url));

let hb: HarfBuzz;
beforeAll(async () => {
  hb = await loadHarfBuzz(WASM);
});

/** The run's advance as fontkit lays it out: design advances and GPOS. */
function fontkitAdvance(text: string): number {
  const font = fontkit.create(GARAMOND as unknown as Buffer) as unknown as { layout(t: string): { positions: { xAdvance: number }[] } };
  return font.layout(text).positions.reduce((sum, p) => sum + p.xAdvance, 0);
}

describe('HarfBuzz measure (#1942)', () => {
  it('starts at once as well as from a promise', () => {
    const sync = instantiateHarfBuzzSync(WASM);
    const font = sync.openFont(GARAMOND, {});
    expect(sync.measure(font, 'officers').advance).toBe(hb.measure(hb.openFont(GARAMOND, {}), 'officers').advance);
  });

  it('gives the design advances with kerning, as fontkit lays them out', () => {
    const font = hb.openFont(GARAMOND, {});
    for (const word of ['officers', 'responsibility', 'AVATAR', 'Tower, yes.']) {
      expect(hb.measure(font, word).advance).toBe(fontkitAdvance(word));
    }
  });

  it('turns kerning off with a feature set', () => {
    const font = hb.openFont(GARAMOND, {});
    const kerned = hb.measure(font, 'AVATAR').advance;
    const plain = hb.measure(font, 'AVATAR', { features: hb.featureSet([['kern', 0]]) }).advance;
    expect(plain).toBeGreaterThan(kerned);
  });

  it('measures one run of a longer text, the rest as context', () => {
    const font = hb.openFont(GARAMOND, {});
    const text = 'one two';
    expect(hb.measure(font, text, { from: 4, to: 7 }).advance).toBe(hb.measure(font, 'two').advance);
  });

  it('adds letter spacing after every cluster but an invisible one, word spacing after every space', () => {
    const font = hb.openFont(GARAMOND, {});
    const text = 'a b­c';
    const classes = new Uint8Array([0, HB_CLASS_SPACE, 0, HB_CLASS_INVISIBLE, 0]);
    const base = hb.measure(font, text, { classes }).advance;
    expect(hb.measure(font, text, { classes, letterSpacing: 10 }).advance).toBe(base + 40);
    expect(hb.measure(font, text, { classes, wordSpacing: 7 }).advance).toBe(base + 7);
  });

  it('shapes a tab as a space', () => {
    const font = hb.openFont(GARAMOND, {});
    expect(hb.measure(font, 'a\tb').advance).toBe(hb.measure(font, 'a b').advance);
  });

  it('gives the ink box of the outlines, moved by the spacing', () => {
    const font = hb.openFont(GARAMOND, {});
    const plain = hb.measure(font, 'Hg', { ink: true });
    expect(plain.inkTop).toBeGreaterThan(0);
    expect(plain.inkBottom).toBeLessThan(0);
    expect(plain.inkRight).toBeLessThanOrEqual(plain.advance + 100);
    const spaced = hb.measure(font, 'Hg', { ink: true, letterSpacing: 50 });
    expect(spaced.inkRight).toBe(plain.inkRight + 50);
    expect(spaced.inkLeft).toBe(plain.inkLeft);
    expect(Number.isNaN(hb.measure(font, '   ', { ink: true }).inkLeft)).toBe(true);
  });

  it('adds pair kerning between glyphs that advance, skipping marks', () => {
    const font = hb.openFont(GARAMOND, {});
    const plain = hb.measure(font, 'x\u0301yz').advance;
    const pairs: string[] = [];
    const kerned = hb.measure(font, 'x\u0301yz', { pairKern: (l, r) => (pairs.push(`${l}:${r}`), -10) }).advance;
    // x–y across the mark, then y–z.
    expect(pairs).toHaveLength(2);
    expect(kerned).toBe(plain - 20);
  });

  it('shapes right to left on request: the same advance, glyphs in drawing order', () => {
    const font = hb.openFont(GARAMOND, {});
    const ltr = hb.measure(font, 'Hg', { ink: true });
    const rtl = hb.measure(font, 'Hg', { ink: true, rtl: true });
    expect(rtl.advance).toBe(ltr.advance);
    // `g` is drawn first: the box starts at its left bearing, not `H`'s.
    expect(rtl.inkLeft).not.toBe(ltr.inkLeft);
  });

  it('knows which characters a face maps', () => {
    const font = hb.openFont(GARAMOND, {});
    expect(hb.hasGlyph(font, 'a'.codePointAt(0)!)).toBe(true);
    expect(hb.hasGlyph(font, '中'.codePointAt(0)!)).toBe(false);
  });
});
