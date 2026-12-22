// A book laid out in plain Node, no canvas at all: `measureWithFontFiles`
// stands in a measuring canvas answered by HarfBuzz from the font files
// (#1945).

import { describe, it, expect, beforeAll } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { buildDocument } from '../../index.js';
import { measureWithFontFiles, noteMeasuredFace, instantiateHarfBuzzSync, HarfBuzz, DEFAULT_STATE, measureFromFontFile } from '../index.js';

const readFileSync = readFile as (path: URL) => Uint8Array;
const fontFile = (name: string) => new Uint8Array(readFileSync(new URL(`../../../../postext-cli/fonts/${name}`, import.meta.url)));
const REGULAR = fontFile('EBGaramond-400.ttf');
const ITALIC = fontFile('EBGaramond-400i.ttf');

const unmeasured: string[] = [];
let canvas: string;

beforeAll(async () => {
  expect((globalThis as { OffscreenCanvas?: unknown }).OffscreenCanvas).toBeUndefined();
  canvas = await measureWithFontFiles({ onUnmeasuredFont: (font) => unmeasured.push(font) });
  noteMeasuredFace('EB Garamond', 400, 'normal', REGULAR);
  noteMeasuredFace('EB Garamond', 400, 'italic', ITALIC);
}, 30_000);

const context = () => new (globalThis as unknown as { OffscreenCanvas: new (w: number, h: number) => { getContext(kind: '2d'): CanvasRenderingContext2D } }).OffscreenCanvas(1, 1).getContext('2d');

describe('measureWithFontFiles in a host with no canvas', () => {
  it('stands in a measuring canvas', () => {
    expect(canvas).toBe('measuring');
  });

  it('measures from the font file, kerning included', () => {
    const hb: HarfBuzz = instantiateHarfBuzzSync();
    const font = hb.openFont(REGULAR, {});
    const direct = hb.measure(font, 'AVATAR Wayfarer').advance * 24 / font.upem;
    const ctx = context();
    ctx.font = '24px "EB Garamond"';
    expect(ctx.measureText('AVATAR Wayfarer').width).toBeCloseTo(direct, 6);
    ctx.font = 'italic 24px "EB Garamond"';
    expect(ctx.measureText('AVATAR Wayfarer').width).not.toBeCloseTo(direct, 1);
  });

  it('uses the whole fitted size even at sixteen or more fractional places (#2609)', () => {
    const hb = instantiateHarfBuzzSync();
    const face = hb.openFont(REGULAR, {});
    const advance = hb.measure(face, 'M').advance;
    const ctx = context();
    const before = unmeasured.length;
    for (const size of [6.0750223214285715, 6.3000231481481475, 6.8850252976190465, 0.0000012345678901234567, 1.2345678901234568e-7]) {
      ctx.font = `400 ${size}px / 1.5 "EB Garamond"`;
      expect(ctx.measureText('M').width).toBe(advance * size / face.upem);
      ctx.letterSpacing = '-0.12523456789012345px';
      ctx.wordSpacing = '1.2345678901234567e-7px';
      expect(Number.isFinite(ctx.measureText('M M').width)).toBe(true);
      ctx.letterSpacing = ctx.wordSpacing = '0px';
    }
    expect(unmeasured.slice(before)).toEqual([]);
  });

  it('uses the same fractional em for genuine fallback and never reads a numeric suffix', () => {
    const ctx = context();
    for (const size of [6.0750223214285715, 0.0000012345678901234567, 1.2345678901234568e-7]) {
      ctx.font = `italic 400 ${size}px/2 "Unknown Fallback"`;
      expect(ctx.measureText('ab').width).toBe(size);
    }
    for (const bad of ['1..2', '1e-', '1e+2.5', '12e999', '9'.repeat(200_000)]) {
      ctx.font = `${bad}px "Invalid"`;
      expect(ctx.measureText('ab').width).toBe(10);
    }
  });

  it('leaves a character no face has to the host when the list names a family with no file (#1945)', () => {
    // The glyph probe's case: the browser draws it from that family, and
    // only its own measure shows the face lacks it.
    const at = (font: string, text: string) => measureFromFontFile({ ...DEFAULT_STATE, font }, text);
    expect(at('24px "EB Garamond", "Postext Glyph Probe"', '中')).toBeUndefined();
    // A character the face has, and a list of generic families only, stay here.
    expect(at('24px "EB Garamond", "Postext Glyph Probe"', 'Wayfarer')).toBeDefined();
    expect(at('24px "EB Garamond", serif', '中')).toBeDefined();
  });

  it('lays a chapter out, every word measured from the files', () => {
    const doc = buildDocument(
      { markdown: 'The *Wayfarer* set out at dawn, and the road ran west through the hills for a long while before it turned. '.repeat(12) },
      { bodyText: { fontFamily: 'EB Garamond' }, headings: { fontFamily: 'EB Garamond' } },
    );
    expect(doc.pages.length).toBeGreaterThan(0);
    const lines = doc.blocks.flatMap((b) => b.lines);
    expect(lines.length).toBeGreaterThan(5);
    expect(lines.every((l) => l.bbox.width > 0)).toBe(true);
    expect(unmeasured.filter((f) => f.includes('EB Garamond'))).toEqual([]);
  });

  it('tells which fonts it has no file for', () => {
    const ctx = context();
    ctx.font = '20px "Nowhere Sans"';
    expect(ctx.measureText('abcd').width).toBe(40);
    expect(unmeasured).toContain('20px "Nowhere Sans"');
  });

  it('answers a second call without loading again', async () => {
    expect(await measureWithFontFiles()).toBe('measuring');
  });
});
