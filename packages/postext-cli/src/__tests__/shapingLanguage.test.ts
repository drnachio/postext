import { describe, expect, it } from 'bun:test';
import { fileURLToPath } from 'node:url';
import { createCanvas, GlobalFonts } from '@napi-rs/canvas';
import { shapingLanguageOf } from 'postext';
import { DEFAULT_STATE, instantiateHarfBuzzSync, measureFromFontFile, noteMeasuredFace, useHarfBuzz } from 'postext/shaping';
import { readFileSync } from 'node:fs';
import { harfbuzzWasm } from '../assets';
import { shapedAsMeasured } from '../layout';

// #764: a browser shapes a document in its own language (`ctx.lang`), the
// default of `bodyText.shapingLanguage` from postext 1.30 (#770). Measured
// from the font files with HarfBuzz, the command line does too (#1945), and
// so it does measured with Skia (POSTEXT_MEASURE=skia): since
// @napi-rs/canvas 1.1 Skia's canvas shapes by `ctx.lang` (#2135).

function withMeasure<T>(measure: string | undefined, run: () => T): T {
  const before = process.env.POSTEXT_MEASURE;
  if (measure === undefined) delete process.env.POSTEXT_MEASURE;
  else process.env.POSTEXT_MEASURE = measure;
  try {
    return run();
  } finally {
    if (before === undefined) delete process.env.POSTEXT_MEASURE;
    else process.env.POSTEXT_MEASURE = before;
  }
}

const SONG = fileURLToPath(new URL('../../../postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-vertical.ttf', import.meta.url));

describe('the language of the text on the command line (#764)', () => {
  it('measured from the font files, a book is laid out in the language it asks for (#1945)', () => {
    const catalan: { locale: string; bodyText?: object } = { locale: 'ca' };
    withMeasure(undefined, () => {
      expect(shapedAsMeasured(catalan)).toBe(catalan);
      expect(shapingLanguageOf(shapedAsMeasured(catalan))).toBe('ca');
    });
  });

  it('measured with Skia, a book is laid out in the language it asks for too (#2135)', () => withMeasure('skia', () => {
    const catalan: { locale: string; bodyText?: object } = { locale: 'ca' };
    expect(shapedAsMeasured(catalan)).toBe(catalan);
    expect(shapingLanguageOf(shapedAsMeasured(catalan))).toBe('ca');
    const named = { bodyText: { fontFamily: 'Serif', shapingLanguage: 'document' as const } };
    expect(shapedAsMeasured(named)).toBe(named);
  }));

  it('Skia shapes by the language it is given, as a browser does (#2135)', () => {
    expect(GlobalFonts.registerFromPath(SONG, 'Song Shaping Test')).toBeTruthy();
    const ctx = createCanvas(10, 10).getContext('2d');
    expect('lang' in ctx).toBe(true);
    ctx.font = '100px "Song Shaping Test"';
    const widths = (lang: string): number[] => {
      ctx.lang = lang;
      return ['1', '2026', '……'].map((text) => Math.round(ctx.measureText(text).width * 10) / 10);
    };
    // The forms a browser gives this face in Chinese: a digit 0.471 em
    // wide. In any other language a browser sets it 0.55 em wide, and so
    // does Skia from @napi-rs/canvas 1.1 (up to 1.0 it gave every language
    // the Chinese forms).
    for (const lang of ['zh-Hans', 'zh']) expect(widths(lang)).toEqual([47.1, 223.1, 200]);
    for (const lang of ['en', 'ja', 'ca', 'inherit', '']) expect(widths(lang)).toEqual([55, 220, 200]);
  });

  it('measured from the font files, the language picks the forms: no fi ligature in Turkish (#1945)', () => {
    // The measurer the command line installs (env.ts), called directly: it
    // patches one prototype per process, and another test may have taken it.
    useHarfBuzz(instantiateHarfBuzzSync(harfbuzzWasm() as Uint8Array<ArrayBuffer>));
    noteMeasuredFace('Garamond Language Test', 400, 'normal', new Uint8Array(readFileSync(new URL('../../fonts/EBGaramond-400.ttf', import.meta.url))));
    const width = (lang: string): number => measureFromFontFile({ ...DEFAULT_STATE, font: '100px "Garamond Language Test"', lang }, 'fifi ffi')!.width;
    expect(width('tr')).toBeGreaterThan(width('en') + 20);
    expect(width('ca')).toBe(width('en'));
  });
});
