import { describe, it, expect, beforeEach, vi } from 'vitest';
import { fontsourceId } from '../../viewport/pdf/fontsourceSlices.js';

// #2015: a variation family (`Roboto Flex@wdth=50+GRAD=150`, what a
// `fontVariations` entry names) is its base family's variable file at its
// axes. The loader asked the catalogue for the variation family's name
// (Fontsource answered 404, Google 400) and sent the layout worker the
// static cut of the base family under the base family's name, so the bold
// of the style was synthesized.

vi.mock('../../storage/fontStorage.js', () => ({ getFontFile: async () => null }));
vi.mock('postext-pdf', () => ({ decompressWoff2: async (bytes: Uint8Array) => bytes }));

const LATIN = 'U+0000-00FF,U+0131';
const VARIABLE_CSS = `/* roboto-flex-latin-full-normal */
@font-face {
  font-family: 'Roboto Flex Variable';
  font-style: oblique 0deg 10deg;
  font-display: swap;
  font-weight: 100 1000;
  font-stretch: 25% 151%;
  src: url(./files/roboto-flex-latin-full-normal.woff2) format('woff2-variations');
  unicode-range: ${LATIN};
}`;
const asked: string[] = [];

beforeEach(() => {
  asked.length = 0;
  vi.stubGlobal('fetch', async (input: string) => {
    const url = String(input);
    asked.push(url);
    const ok = (body: { json?: object; text?: string; bytes?: ArrayBuffer }) => ({ ok: true, status: 200, headers: { get: () => null }, json: async () => body.json ?? {}, text: async () => body.text ?? '', arrayBuffer: async () => body.bytes ?? new ArrayBuffer(8) });
    if (url === 'https://api.fontsource.org/v1/fonts/roboto-flex') return ok({ json: { family: 'Roboto Flex', type: 'google', variable: true, weights: [400], styles: ['normal'] } });
    if (url === 'https://api.fontsource.org/v1/variable/roboto-flex') return ok({ json: { family: 'Roboto Flex', axes: { opsz: {}, wdth: {}, wght: {}, GRAD: {} } } });
    if (url === 'https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto-flex@5/full.css') return ok({ text: VARIABLE_CSS });
    if (url.endsWith('roboto-flex-latin-full-normal.woff2')) return ok({ bytes: new ArrayBuffer(16) });
    if (url === 'https://api.fontsource.org/v1/fonts/hedvig-letters-serif') return ok({ json: { family: 'Hedvig Letters Serif', type: 'google', variable: true, weights: [400], styles: ['normal'] } });
    if (url === 'https://api.fontsource.org/v1/variable/hedvig-letters-serif') return ok({ json: { family: 'Hedvig Letters Serif', axes: { opsz: { default: '24', min: '12', max: '24' } } } });
    if (url === 'https://cdn.jsdelivr.net/npm/@fontsource-variable/hedvig-letters-serif@5/opsz.css') {
      return ok({ text: `@font-face { font-family: 'Hedvig Letters Serif Variable'; font-style: normal; font-weight: 400; src: url(./files/hedvig-letters-serif-latin-opsz-normal.woff2) format('woff2-variations'); unicode-range: ${LATIN}; }` });
    }
    if (url.endsWith('hedvig-letters-serif-latin-opsz-normal.woff2')) return ok({ bytes: new ArrayBuffer(16) });
    return { ok: false, status: 404, headers: { get: () => null }, json: async () => ({}), text: async () => '', arrayBuffer: async () => new ArrayBuffer(0) };
  });
});

describe('variation families in the Sandbox (#2015)', () => {
  it('take the base family\'s Fontsource id', () => {
    expect(fontsourceId('Roboto Flex@GRAD=150+wdth=50')).toBe('roboto-flex');
    expect(fontsourceId('Roboto Flex@#Italic+wdth=112')).toBe('roboto-flex');
    expect(fontsourceId('Source Serif 4')).toBe('source-serif-4');
  });

  it('send the worker the variable file under their own name, at their axes, for each weight asked', async () => {
    const { collectFontPayloadsForFaces } = await import('./fontLoader.js');
    const family = 'Roboto Flex@GRAD=150+wdth=50';
    const payloads = await collectFontPayloadsForFaces([{ family, weight: 400, style: 'normal' }, { family, weight: 700, style: 'normal' }]);
    expect(payloads.map((p) => [p.family, p.weight, p.style])).toEqual([[family, '400', 'normal'], [family, '700', 'normal']]);
    expect(payloads.every((p) => /"GRAD" 150/.test(p.variationSettings ?? '') && /"wdth" 50/.test(p.variationSettings ?? ''))).toBe(true);
    expect(asked.some((u) => u.includes('@fontsource-variable/roboto-flex@5/full.css'))).toBe(true);
    // Nothing is asked under the variation family's name, and no italic
    // stylesheet the record says is not there.
    expect(asked.filter((u) => /roboto-flex@(?!5)|Roboto%20Flex%40|full-italic/.test(u))).toEqual([]);
  });

  it('answer the PDF with the variable file when it names the variation family (#2032)', async () => {
    const { createPdfFontProvider } = await import('../../viewport/pdf/pdfFontProvider.js');
    const provider = createPdfFontProvider();
    const family = 'Roboto Flex@GRAD=150+wdth=50';
    const answer = await provider('Roboto Flex', 700, 'normal', { codePoints: new Set([0x41]), family });
    const files = Array.isArray(answer) ? answer : [answer];
    expect(files).toHaveLength(1);
    expect(files[0]!.byteLength).toBe(16);
    expect(asked.some((u) => u.endsWith('roboto-flex-latin-full-normal.woff2'))).toBe(true);
    // The base family asked as itself keeps its static cuts.
    asked.length = 0;
    await provider('Roboto Flex', 700, 'normal', { codePoints: new Set([0x41]) }).catch(() => null);
    expect(asked.some((u) => u.includes('@fontsource-variable/'))).toBe(false);
  });

  it('sends the variable file for a variable-only base family (single static weight, #2393)', async () => {
    const { collectFontPayloadsForFaces } = await import('./fontLoader.js');
    const payloads = await collectFontPayloadsForFaces([
      { family: 'Roboto Flex', weight: 400, style: 'normal' },
      { family: 'Roboto Flex', weight: 700, style: 'normal' },
    ]);
    expect(payloads.map((p) => [p.family, p.weight, p.style])).toEqual([
      ['Roboto Flex', '400', 'normal'],
      ['Roboto Flex', '700', 'normal'],
    ]);
    expect(payloads.every((p) => p.buffer.byteLength === 16)).toBe(true);
  });

  it('loads single-non-wght-axis variable families (e.g. opsz-only Hedvig Letters Serif) without 404 probes', async () => {
    const { collectFontPayloadsForFaces } = await import('./fontLoader.js');
    const payloads = await collectFontPayloadsForFaces([{ family: 'Hedvig Letters Serif', weight: 400, style: 'normal' }]);
    expect(payloads.map((p) => [p.family, p.weight, p.style])).toEqual([['Hedvig Letters Serif', '400', 'normal']]);
    expect(asked.some((u) => u.endsWith('/hedvig-letters-serif@5/opsz.css'))).toBe(true);
    expect(asked.some((u) => /hedvig-letters-serif@5\/(full|wght)\.css/.test(u))).toBe(false);
  });
});
