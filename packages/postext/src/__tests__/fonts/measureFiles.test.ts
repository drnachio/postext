// The page's thread measures from the files the font registry holds
// (#1945): a face registered by its bytes reaches the measurer, a feature
// family is set in its base family's files, a face with no file stays on
// the canvas and is reported.

import { describe, it, expect, beforeAll } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { loadedFontFaces, measureFacesFromFiles } from '../../fonts/measureFiles.js';
import { withLoadedFonts } from '../../fonts/prepare.js';
import type { VDTDocument } from '../../vdt.js';
import { registerFontBytes, registeredFontFiles } from '../../svg/fontRegistry.js';
import { hasMeasuredFaces, instantiateHarfBuzzSync } from '../../shaping/index.js';

const readFileSync = readFile as (path: URL) => Uint8Array;
const fontFile = (name: string) => new Uint8Array(readFileSync(new URL(`../../../../postext-cli/fonts/${name}`, import.meta.url)));
const REGULAR = fontFile('EBGaramond-400.ttf');
const BOLD = fontFile('EBGaramond-700.ttf');
const WASM = new Uint8Array(readFileSync(new URL('../../../node_modules/harfbuzzjs/dist/harfbuzz.wasm', import.meta.url)));

const context = () => new (globalThis as unknown as { OffscreenCanvas: new (w: number, h: number) => { getContext(kind: '2d'): CanvasRenderingContext2D } }).OffscreenCanvas(1, 1).getContext('2d');

beforeAll(() => {
  registerFontBytes('EB Garamond', 400, 'normal', REGULAR);
});

describe('measureFacesFromFiles', () => {
  it('notes a registered face and reports the one with no file', async () => {
    const result = await measureFacesFromFiles(
      [{ family: 'EB Garamond', weight: 400, style: 'normal' }, { family: 'Nowhere Sans', weight: 400, style: 'normal' }, { family: 'serif', weight: 400, style: 'normal' }],
      'Wayfarer',
      WASM.slice().buffer,
    );
    expect(result.gained).toBe(true);
    expect(result.byCanvas).toEqual([{ family: 'Nowhere Sans', weight: 400, style: 'normal' }]);
    expect(hasMeasuredFaces('EB Garamond')).toBe(true);
    const hb = instantiateHarfBuzzSync(WASM.slice());
    const font = hb.openFont(REGULAR, {});
    const ctx = context();
    ctx.font = '24px "EB Garamond"';
    expect(ctx.measureText('AVATAR Wayfarer').width).toBeCloseTo(hb.measure(font, 'AVATAR Wayfarer').advance * 24 / font.upem, 6);
  }, 30_000);

  it('gains nothing the second time', async () => {
    const again = await measureFacesFromFiles([{ family: 'EB Garamond', weight: 400, style: 'normal' }], 'Wayfarer');
    expect(again).toEqual({ byCanvas: [], gained: false });
  });

  it('leaves a family to the canvas while a face of it has no file of its own cut (#1945)', async () => {
    // A page that loaded its regular from bytes, the registry holding only
    // the bold a resolver fetched: the regular must not be measured bold.
    registerFontBytes('Half Garamond', 700, 'normal', BOLD);
    const regular = { family: 'Half Garamond', weight: 400, style: 'normal' as const };
    const bold = { family: 'Half Garamond', weight: 700, style: 'normal' as const };
    expect(await measureFacesFromFiles([bold], 'Wayfarer')).toEqual({ byCanvas: [], gained: true });
    expect(hasMeasuredFaces('Half Garamond')).toBe(true);
    // A regular nothing loaded is made from the bold on both sides: still measured from the file.
    expect(await measureFacesFromFiles([bold, regular], 'Wayfarer', undefined, [bold])).toEqual({ byCanvas: [], gained: false });
    expect(hasMeasuredFaces('Half Garamond')).toBe(true);
    // The page loads its own regular: the family goes back to the canvas, and was measured otherwise before.
    expect(await measureFacesFromFiles([bold, regular], 'Wayfarer')).toEqual({ byCanvas: [bold, regular], gained: true });
    expect(hasMeasuredFaces('Half Garamond')).toBe(false);
    // With the regular's own file, the whole family is measured from its files.
    registerFontBytes('Half Garamond', 400, 'normal', REGULAR);
    expect(await measureFacesFromFiles([bold, regular], 'Wayfarer')).toEqual({ byCanvas: [], gained: true });
    const ctx = context();
    ctx.font = '24px "Half Garamond"';
    const hb = instantiateHarfBuzzSync(WASM.slice());
    const font = hb.openFont(REGULAR, {});
    expect(ctx.measureText('Wayfarer').width).toBeCloseTo(hb.measure(font, 'Wayfarer').advance * 24 / font.upem, 6);
  });

  it('reads a cut the registry lacks from the page\'s @font-face rules, though the family has others (#1945)', async () => {
    // The kit's case: its regular declared by a rule that never applies,
    // a resolver's bold italic registered by URL.
    registerFontBytes('Sheet Garamond', 700, 'italic', BOLD);
    const rule = (props: Record<string, string>) => ({ type: 5, style: { getPropertyValue: (p: string) => props[p] ?? '' } });
    const g = globalThis as { document?: unknown };
    const saved = g.document;
    g.document = { baseURI: 'https://fonts.test/', styleSheets: [{ href: null, cssRules: [rule({ 'font-family': '"Sheet Garamond"', src: 'url(regular.ttf)', 'font-weight': '400', 'font-style': 'normal' })] }] };
    try {
      const fetchStub = (async (url: string) => ({ ok: url === 'https://fonts.test/regular.ttf', status: 200, arrayBuffer: async () => REGULAR.slice().buffer })) as unknown as typeof fetch;
      const files = await registeredFontFiles('Sheet Garamond', 400, 'normal', { styleSheets: true, fetch: fetchStub });
      expect(files.map((f) => `${f.weight} ${f.style} ${f.bytes.byteLength}`)).toEqual([`400 normal ${REGULAR.byteLength}`]);
      // The registry's own cut is still taken first, without reading the sheets.
      expect((await registeredFontFiles('Sheet Garamond', 700, 'italic', { styleSheets: true, fetch: fetchStub })).map((f) => f.bytes.byteLength)).toEqual([BOLD.byteLength]);
      // Without style sheets, as before: the nearest registered cut.
      expect((await registeredFontFiles('Sheet Garamond', 400, 'normal')).map((f) => `${f.weight} ${f.style}`)).toEqual(['700 italic']);
    } finally {
      g.document = saved;
    }
  });

  it('sets a feature family in its base family\'s file, with its features', async () => {
    const result = await measureFacesFromFiles([{ family: 'EB Garamond@pnum', weight: 400, style: 'normal' }], '1111');
    expect(result.gained).toBe(true);
    expect(hasMeasuredFaces('EB Garamond@pnum')).toBe(true);
    const ctx = context();
    ctx.font = '24px "EB Garamond@pnum"';
    const proportional = ctx.measureText('1111').width;
    ctx.font = '24px "EB Garamond"';
    expect(Math.abs(proportional - ctx.measureText('1111').width)).toBeGreaterThan(1);
  });
});

describe('faces a page loaded before it asked for a build', () => {
  const face = (family: string, weight: string, style: string, status = 'loaded') => ({ family, weight, style, status });

  it('lists the loaded faces once each, unquoted, a variable face by the low end of its range', () => {
    expect(loadedFontFaces([
      face('"Loaded Garamond"', '400', 'normal'), face('Loaded Garamond', 'normal', 'normal'),
      face('Loaded Garamond', 'bold', 'italic'), face('Wide Sans', '100 900', 'oblique 10deg'),
      face('Waiting Serif', '400', 'normal', 'unloaded'),
    ])).toEqual([
      { family: 'Loaded Garamond', weight: 400, style: 'normal' },
      { family: 'Loaded Garamond', weight: 700, style: 'italic' },
      { family: 'Wide Sans', weight: 100, style: 'italic' },
    ]);
  });

  it('withLoadedFonts measures them from their files before the first build when given the text', async () => {
    registerFontBytes('Loaded Garamond', 400, 'normal', REGULAR);
    const g = globalThis as { fonts?: unknown; FontFace?: unknown };
    const saved = { fonts: g.fonts, FontFace: g.FontFace };
    const set = Object.assign([face('"Loaded Garamond"', '400', 'normal')], { load: async () => [], add: () => undefined, check: () => true });
    g.fonts = set;
    g.FontFace ??= function FontFace() {};
    try {
      let measuredAtFirstBuild: boolean | undefined;
      const doc = { blocks: [], pages: [] } as unknown as VDTDocument;
      await withLoadedFonts(() => {
        measuredAtFirstBuild ??= hasMeasuredFaces('Loaded Garamond');
        return doc;
      }, { text: 'Wayfarer', maxRounds: 0, watch: false });
      expect(measuredAtFirstBuild).toBe(true);
    } finally {
      g.fonts = saved.fonts;
      g.FontFace = saved.FontFace;
    }
  });
});
