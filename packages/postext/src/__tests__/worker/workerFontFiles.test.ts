// The layout worker's font files (#1944): with `measure: 'harfbuzz'` the
// worker measures from the files it was sent, WOFF2 decoded, and leaves to
// its canvas what it has no file for.

import { describe, it, expect, beforeAll } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { forgetFontFiles, keepFontFiles, measureMode, measuredByCanvas, setMeasureMode } from '../../worker/fontFiles.js';
import { hasMeasuredFaces, noteMeasuredFace } from '../../shaping/index.js';

const readFileSync = readFile as (path: URL) => Uint8Array;
const fontFile = (name: string) => new Uint8Array(readFileSync(new URL(`../../../../postext-cli/fonts/${name}`, import.meta.url)));
const REGULAR = fontFile('EBGaramond-400.ttf');
const OPEN_SANS = fontFile('OpenSans-400.ttf');
const WASM = new Uint8Array(readFileSync(new URL('../../../node_modules/harfbuzzjs/dist/harfbuzz.wasm', import.meta.url)));
const HOST_WIDTH = -1;

/** A worker's 2D context, as far as the measurer reads it: the host
 *  answers every measure with -1. */
class FakeContext {
  #font = '10px sans-serif';
  get font(): string {
    return this.#font;
  }
  set font(value: string) {
    this.#font = value;
  }
  measureText(_text: string): { width: number } {
    return { width: HOST_WIDTH };
  }
}

const widthOf = (font: string, text: string): number => {
  const ctx = new FakeContext();
  ctx.font = font;
  return ctx.measureText(text).width;
};

const copy = (bytes: Uint8Array): ArrayBuffer => bytes.slice().buffer;

let woff2: Uint8Array;

beforeAll(async () => {
  (globalThis as { OffscreenCanvasRenderingContext2D?: unknown }).OffscreenCanvasRenderingContext2D = FakeContext;
  // @ts-expect-error -- wawoff2 ships no types: compress(bytes) → bytes.
  const { compress } = (await import('wawoff2')) as { compress: (bytes: Uint8Array) => Promise<Uint8Array> };
  woff2 = new Uint8Array(await compress(REGULAR));
}, 30_000);

describe('the worker\'s font files', () => {
  it('measures with the canvas until HarfBuzz is asked for', async () => {
    await keepFontFiles([{ key: 'garamond-woff2', face: { family: 'Garamond Packed', weight: '400', style: 'normal', buffer: copy(woff2) } }]);
    expect(measureMode()).toBe('canvas');
    expect(measuredByCanvas(['Garamond Packed'])).toBeUndefined();
    expect(hasMeasuredFaces('Garamond Packed')).toBe(false);
  });

  it('measures from the files once HarfBuzz is in, a WOFF2 file decoded', async () => {
    const set = await setMeasureMode('harfbuzz', WASM.slice().buffer);
    expect(set).toEqual({ measure: 'harfbuzz' });
    await keepFontFiles([{ key: 'garamond-ttf', face: { family: 'Garamond Plain', weight: '400', style: 'normal', buffer: copy(REGULAR) } }]);
    const packed = widthOf('20px "Garamond Packed"', 'Hamlet, Prince of Denmark');
    const plain = widthOf('20px "Garamond Plain"', 'Hamlet, Prince of Denmark');
    expect(packed).toBeGreaterThan(100);
    // The decoded file is the same font: the same advances to the last bit.
    expect(packed).toBe(plain);
  }, 30_000);

  it('says which families the canvas measured, generic ones aside', () => {
    expect(measuredByCanvas(['Garamond Packed', 'Garamond Plain', 'serif', 'Some System Face'])).toEqual(['Some System Face']);
    expect(widthOf('20px "Some System Face"', 'Hamlet')).toBe(HOST_WIDTH);
  });

  it('leaves a WOFF 1.0 file to the canvas', async () => {
    const woff1 = new Uint8Array(64);
    woff1.set([0x77, 0x4f, 0x46, 0x46]); // 'wOFF'
    await keepFontFiles([{ key: 'old-woff', face: { family: 'Old Woff', weight: '400', style: 'normal', buffer: copy(woff1) } }]);
    expect(hasMeasuredFaces('Old Woff')).toBe(false);
    expect(widthOf('20px "Old Woff"', 'Hamlet')).toBe(HOST_WIDTH);
  });

  it('forgets the files of the families taken away', async () => {
    await keepFontFiles([{ key: 'open-sans', face: { family: 'Open Sans', weight: '400', style: 'normal', buffer: copy(OPEN_SANS) } }]);
    expect(widthOf('20px "Open Sans"', 'Hamlet')).toBeGreaterThan(0);
    forgetFontFiles(['Open Sans']);
    expect(hasMeasuredFaces('Open Sans')).toBe(false);
    expect(widthOf('20px "Open Sans"', 'Hamlet')).toBe(HOST_WIDTH);
  });

  it('goes back to the canvas when asked', async () => {
    expect(await setMeasureMode('canvas')).toEqual({ measure: 'canvas' });
    expect(widthOf('20px "Garamond Plain"', 'Hamlet')).toBe(HOST_WIDTH);
    expect(measuredByCanvas(['Some System Face'])).toBeUndefined();
    expect(await setMeasureMode('harfbuzz')).toEqual({ measure: 'harfbuzz' });
    expect(widthOf('20px "Garamond Plain"', 'Hamlet')).toBeGreaterThan(0);
  }, 30_000);
});

describe('noteMeasuredFace', () => {
  it('takes no WOFF or WOFF2 file, which HarfBuzz would read as an empty face', () => {
    expect(noteMeasuredFace('Packed Directly', 400, 'normal', woff2)).toBe(false);
    expect(hasMeasuredFaces('Packed Directly')).toBe(false);
    expect(noteMeasuredFace('Plain Directly', 400, 'normal', REGULAR)).toBe(true);
    expect(hasMeasuredFaces('Plain Directly')).toBe(true);
  });
});
