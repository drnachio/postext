import { describe, expect, it } from 'vitest';
import {
  InflateLimitError,
  deflateSync,
  inflateSync,
  strFromU8,
  strToU8,
  unzipSync,
  unzlibBounded,
  unzlibSync,
  zipSync,
  zlibSync,
} from '../../util/compress.js';
import { inflateRaw } from '../../util/inflateRaw.js';

interface NodeZlib {
  deflateRawSync(buf: Uint8Array, opts?: { level?: number }): Uint8Array;
  deflateSync(buf: Uint8Array, opts?: { level?: number }): Uint8Array;
  inflateRawSync(buf: Uint8Array): Uint8Array;
  inflateSync(buf: Uint8Array): Uint8Array;
}

const nodeZlib = (await import(/* @vite-ignore */ 'node:zlib' as string)) as NodeZlib;

describe('pure-Rust WASM compression & JS bootstrap inflater (#2404)', () => {
  const sample = strToU8(
    'Postext typesetter: Knuth-Plass line breaking, TeX/Liang hyphenation, Unicode BiDi — 日本語 & العربية. '.repeat(250),
  );

  it('inflateRaw matches Node zlib across stored, fixed, and dynamic streams', () => {
    for (const level of [0, 1, 6, 9]) {
      const nodeRaw = new Uint8Array(nodeZlib.deflateRawSync(sample, { level }));
      expect(inflateRaw(nodeRaw)).toEqual(sample);
      expect(inflateSync(nodeRaw)).toEqual(sample);
    }
    expect(inflateRaw(new Uint8Array(nodeZlib.deflateRawSync(new Uint8Array(0))))).toEqual(new Uint8Array(0));
  });

  it('deflateSync and zlibSync interoperate cleanly with Node zlib at all levels', () => {
    for (const level of [0, 1, 6, 9]) {
      const raw = deflateSync(sample, { level });
      expect(new Uint8Array(nodeZlib.inflateRawSync(raw))).toEqual(sample);
      expect(inflateSync(raw)).toEqual(sample);
      expect(inflateRaw(raw)).toEqual(sample);

      const z = zlibSync(sample, { level });
      expect(new Uint8Array(nodeZlib.inflateSync(z))).toEqual(sample);
      expect(unzlibSync(z)).toEqual(sample);
    }

    // Node zlib -> Rust unzlibSync
    const nodeZ = new Uint8Array(nodeZlib.deflateSync(sample, { level: 9 }));
    expect(unzlibSync(nodeZ)).toEqual(sample);
  });

  it('unzlibBounded aborts decompression bombs immediately without exceeding cap', () => {
    const bomb = zlibSync(new Uint8Array(8 * 1024 * 1024), { level: 9 });
    expect(bomb.length).toBeLessThan(20_000);
    expect(() => unzlibBounded(bomb, 4096)).toThrow(InflateLimitError);
    expect(() => unzlibBounded(zlibSync(new Uint8Array([1])), 0)).toThrow(InflateLimitError);
    expect(unzlibBounded(zlibSync(new Uint8Array(0)), 0)).toEqual(new Uint8Array(0));
  });

  it('zipSync and unzipSync support nested Zippable, STORE vs DEFLATE, UTF-8 names, and mtime', () => {
    const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1, 2, 3, 4]);
    const archive = zipSync(
      {
        'preset.json': strToU8('{"version":2}'),
        chapters: {
          '01-niño.md': [strToU8('# Capítulo 1\n\nTexto repetido. '.repeat(50)), { level: 9 }],
        },
        'media/img.png': [png, { level: 0 }],
        'empty.txt': new Uint8Array(0),
      },
      { level: 6, mtime: new Date(1980, 0, 1, 0, 0, 0) },
    );

    const files = unzipSync(archive);
    expect(Object.keys(files)).toEqual([
      'preset.json',
      'chapters/01-niño.md',
      'media/img.png',
      'empty.txt',
    ]);
    expect(strFromU8(files['preset.json']!)).toBe('{"version":2}');
    expect(strFromU8(files['chapters/01-niño.md']!)).toBe('# Capítulo 1\n\nTexto repetido. '.repeat(50));
    expect(files['media/img.png']).toEqual(png);
    expect(files['empty.txt']).toEqual(new Uint8Array(0));
  });

  it('strToU8 and strFromU8 handle UTF-8 and latin1 modes identically to fflate', () => {
    const utf8 = 'Hola 世界 🌍';
    expect(strFromU8(strToU8(utf8))).toBe(utf8);
    const bytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0xff, 0x00, 0x49, 0x44, 0x41, 0x54]);
    const latin = strFromU8(bytes, true);
    expect(latin.indexOf('IDAT')).toBe(6);
    expect(strToU8(latin, true)).toEqual(bytes);
  });
});
