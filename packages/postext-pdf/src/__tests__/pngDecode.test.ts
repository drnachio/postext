import { describe, expect, it } from 'vitest';
import { decodePngRgba } from '../print/pngDecode.js';
import { buildPng, concatBytes, encodeRgbaPng } from './pngTestHelper.js';

function paeth(a: number, b: number, c: number): number {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

/** Apply PNG filter `filterType` (0..4) to every row of `rawRows`. */
function applyFilter(rawRows: Uint8Array, height: number, stride: number, bpp: number, filterType: number): Uint8Array {
  const out = new Uint8Array(height * (stride + 1));
  for (let y = 0; y < height; y++) {
    const dstBase = y * (stride + 1);
    const srcBase = y * stride;
    const prevBase = (y - 1) * stride;
    out[dstBase] = filterType;
    for (let i = 0; i < stride; i++) {
      const x = rawRows[srcBase + i]!;
      const a = i >= bpp ? rawRows[srcBase + i - bpp]! : 0;
      const b = y > 0 ? rawRows[prevBase + i]! : 0;
      const c = y > 0 && i >= bpp ? rawRows[prevBase + i - bpp]! : 0;
      let pred = 0;
      if (filterType === 1) pred = a;
      else if (filterType === 2) pred = b;
      else if (filterType === 3) pred = (a + b) >>> 1;
      else if (filterType === 4) pred = paeth(a, b, c);
      out[dstBase + 1 + i] = (x - pred) & 0xff;
    }
  }
  return out;
}

/** Encode an Adam7-interlaced scanline stream from a pixel callback `packPass(passCols, passRows, getCoord)`. */
function buildAdam7Scanlines(
  width: number,
  height: number,
  bitsPerPixel: number,
  encodePassRow: (passX0: number, passDx: number, y: number, passWidth: number) => Uint8Array,
  filterType = 0,
): Uint8Array {
  const X0 = [0, 4, 0, 2, 0, 1, 0];
  const Y0 = [0, 0, 4, 0, 2, 0, 1];
  const DX = [8, 8, 4, 4, 2, 2, 1];
  const DY = [8, 8, 8, 4, 4, 2, 2];
  const bpp = Math.max(1, bitsPerPixel >> 3);
  const parts: Uint8Array[] = [];

  for (let pass = 0; pass < 7; pass++) {
    const x0 = X0[pass]!;
    const y0 = Y0[pass]!;
    const dx = DX[pass]!;
    const dy = DY[pass]!;
    const pw = width <= x0 ? 0 : Math.floor((width - 1 - x0) / dx) + 1;
    const ph = height <= y0 ? 0 : Math.floor((height - 1 - y0) / dy) + 1;
    if (pw === 0 || ph === 0) continue;
    const stride = Math.ceil((pw * bitsPerPixel) / 8);
    const rawPass = new Uint8Array(ph * stride);
    for (let py = 0; py < ph; py++) {
      const row = encodePassRow(x0, dx, y0 + py * dy, pw);
      rawPass.set(row, py * stride);
    }
    parts.push(applyFilter(rawPass, ph, stride, bpp, filterType));
  }
  return concatBytes(parts);
}

describe('decodePngRgba', () => {
  it('decodes 8-bit RGBA and multi-chunk IDAT streams', () => {
    const rgba = new Uint8Array([
      255, 0, 0, 255, 0, 255, 0, 128,
      0, 0, 255, 255, 10, 20, 30, 0,
    ]);
    const stride = 2 * 4;
    const scanlines = applyFilter(rgba, 2, stride, 4, 0);
    const png = buildPng({ width: 2, height: 2, depth: 8, colorType: 6, scanlines, idatSplits: 5 });
    const decoded = decodePngRgba(png);
    expect(decoded.width).toBe(2);
    expect(decoded.height).toBe(2);
    expect(Array.from(decoded.data)).toEqual(Array.from(rgba));
  });

  it('decodes 16-bit RGBA by extracting the high byte of each channel', () => {
    const raw = new Uint8Array([
      0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0,
      0xff, 0xff, 0x00, 0x00, 0x80, 0x80, 0x40, 0x01,
    ]);
    const scanlines = applyFilter(raw, 1, 16, 8, 0);
    const png = buildPng({ width: 2, height: 1, depth: 16, colorType: 6, scanlines });
    const decoded = decodePngRgba(png);
    expect(Array.from(decoded.data)).toEqual([0x12, 0x56, 0x9a, 0xde, 0xff, 0x00, 0x80, 0x40]);
  });

  it('decodes 8-bit and 16-bit RGB with and without tRNS', () => {
    const rgb8 = new Uint8Array([10, 20, 30, 40, 50, 60, 70, 80, 90]);
    const png8 = buildPng({
      width: 3,
      height: 1,
      depth: 8,
      colorType: 2,
      trns: new Uint8Array([0, 40, 0, 50, 0, 60]),
      scanlines: applyFilter(rgb8, 1, 9, 3, 0),
    });
    expect(Array.from(decodePngRgba(png8).data)).toEqual([
      10, 20, 30, 255,
      40, 50, 60, 0,
      70, 80, 90, 255,
    ]);

    const rgb16 = new Uint8Array([
      0x01, 0x02, 0x03, 0x04, 0x05, 0x06, // matches tRNS
      0x01, 0x99, 0x03, 0x04, 0x05, 0x06, // high byte matches, low byte differs -> opaque!
    ]);
    const png16 = buildPng({
      width: 2,
      height: 1,
      depth: 16,
      colorType: 2,
      trns: new Uint8Array([0x01, 0x02, 0x03, 0x04, 0x05, 0x06]),
      scanlines: applyFilter(rgb16, 1, 12, 6, 0),
    });
    expect(Array.from(decodePngRgba(png16).data)).toEqual([
      0x01, 0x03, 0x05, 0,
      0x01, 0x03, 0x05, 255,
    ]);
  });

  it('decodes 8-bit and 16-bit grayscale + alpha (color type 4)', () => {
    const ga8 = new Uint8Array([0, 255, 128, 64, 255, 0]);
    const png8 = buildPng({ width: 3, height: 1, depth: 8, colorType: 4, scanlines: applyFilter(ga8, 1, 6, 2, 0) });
    expect(Array.from(decodePngRgba(png8).data)).toEqual([
      0, 0, 0, 255,
      128, 128, 128, 64,
      255, 255, 255, 0,
    ]);

    const ga16 = new Uint8Array([0x22, 0x11, 0xcc, 0xdd, 0xee, 0xff, 0x00, 0x01]);
    const png16 = buildPng({ width: 2, height: 1, depth: 16, colorType: 4, scanlines: applyFilter(ga16, 1, 8, 4, 0) });
    expect(Array.from(decodePngRgba(png16).data)).toEqual([
      0x22, 0x22, 0x22, 0xcc,
      0xee, 0xee, 0xee, 0x00,
    ]);
  });

  it('decodes grayscale (color type 0) at 1, 2, 4, 8, and 16-bit depths with tRNS', () => {
    // 1-bit: 5 pixels [1, 0, 1, 0, 1] -> 0b10101_000 = 0xa8, tRNS = 0
    const png1 = buildPng({
      width: 5,
      height: 1,
      depth: 1,
      colorType: 0,
      trns: new Uint8Array([0, 0]),
      scanlines: new Uint8Array([0, 0b10101000]),
    });
    expect(Array.from(decodePngRgba(png1).data)).toEqual([
      255, 255, 255, 255,
      0, 0, 0, 0,
      255, 255, 255, 255,
      0, 0, 0, 0,
      255, 255, 255, 255,
    ]);

    // 2-bit: 4 pixels [0, 1, 2, 3] -> 0b00_01_10_11 = 0x1b, tRNS = 2
    const png2 = buildPng({
      width: 4,
      height: 1,
      depth: 2,
      colorType: 0,
      trns: new Uint8Array([0, 2]),
      scanlines: new Uint8Array([0, 0x1b]),
    });
    expect(Array.from(decodePngRgba(png2).data)).toEqual([
      0, 0, 0, 255,
      85, 85, 85, 255,
      170, 170, 170, 0,
      255, 255, 255, 255,
    ]);

    // 4-bit: 3 pixels [0, 7, 15] -> [0x07, 0xf0], tRNS = 7
    const png4 = buildPng({
      width: 3,
      height: 1,
      depth: 4,
      colorType: 0,
      trns: new Uint8Array([0, 7]),
      scanlines: new Uint8Array([0, 0x07, 0xf0]),
    });
    expect(Array.from(decodePngRgba(png4).data)).toEqual([
      0, 0, 0, 255,
      119, 119, 119, 0,
      255, 255, 255, 255,
    ]);

    // 8-bit: [10, 200] with tRNS = 200
    const png8 = buildPng({
      width: 2,
      height: 1,
      depth: 8,
      colorType: 0,
      trns: new Uint8Array([0, 200]),
      scanlines: new Uint8Array([0, 10, 200]),
    });
    expect(Array.from(decodePngRgba(png8).data)).toEqual([
      10, 10, 10, 255,
      200, 200, 200, 0,
    ]);

    // 16-bit: [0x1234, 0x1299] with tRNS = 0x1234
    const png16 = buildPng({
      width: 2,
      height: 1,
      depth: 16,
      colorType: 0,
      trns: new Uint8Array([0x12, 0x34]),
      scanlines: new Uint8Array([0, 0x12, 0x34, 0x12, 0x99]),
    });
    expect(Array.from(decodePngRgba(png16).data)).toEqual([
      0x12, 0x12, 0x12, 0,
      0x12, 0x12, 0x12, 255,
    ]);
  });

  it('decodes indexed palette (color type 3) at 1, 2, 4, and 8-bit depths with partial tRNS', () => {
    const plte = new Uint8Array([
      255, 0, 0,   // 0: red
      0, 255, 0,   // 1: green
      0, 0, 255,   // 2: blue
      255, 255, 0, // 3: yellow
    ]);
    // Only indices 0 and 1 have explicit alpha; 2 and 3 default to 255.
    const trns = new Uint8Array([0, 128]);

    // 1-bit: [0, 1, 0] -> 0b010_00000 = 0x40
    const png1 = buildPng({ width: 3, height: 1, depth: 1, colorType: 3, plte, trns, scanlines: new Uint8Array([0, 0x40]) });
    expect(Array.from(decodePngRgba(png1).data)).toEqual([
      255, 0, 0, 0,
      0, 255, 0, 128,
      255, 0, 0, 0,
    ]);

    // 2-bit: [0, 1, 2, 3] -> 0x1b
    const png2 = buildPng({ width: 4, height: 1, depth: 2, colorType: 3, plte, trns, scanlines: new Uint8Array([0, 0x1b]) });
    const expected4 = [
      255, 0, 0, 0,
      0, 255, 0, 128,
      0, 0, 255, 255,
      255, 255, 0, 255,
    ];
    expect(Array.from(decodePngRgba(png2).data)).toEqual(expected4);

    // 4-bit: [0, 1, 2, 3] -> [0x01, 0x23]
    const png4 = buildPng({ width: 4, height: 1, depth: 4, colorType: 3, plte, trns, scanlines: new Uint8Array([0, 0x01, 0x23]) });
    expect(Array.from(decodePngRgba(png4).data)).toEqual(expected4);

    // 8-bit: [0, 1, 2, 3]
    const png8 = buildPng({ width: 4, height: 1, depth: 8, colorType: 3, plte, trns, scanlines: new Uint8Array([0, 0, 1, 2, 3]) });
    expect(Array.from(decodePngRgba(png8).data)).toEqual(expected4);
  });

  it('decodes all five PNG scanline filter types (None, Sub, Up, Average, Paeth)', () => {
    const width = 5;
    const height = 4;
    const rgba = new Uint8Array(width * height * 4);
    for (let i = 0; i < rgba.length; i++) {
      rgba[i] = (i * 37 + 19) & 0xff;
    }

    for (const filterType of [0, 1, 2, 3, 4]) {
      const scanlines = applyFilter(rgba, height, width * 4, 4, filterType);
      const png = buildPng({ width, height, depth: 8, colorType: 6, scanlines });
      const decoded = decodePngRgba(png);
      expect(Array.from(decoded.data), `filter ${filterType}`).toEqual(Array.from(rgba));
    }
  });

  it('decodes Adam7 interlaced images (full 9x9 RGBA with Paeth, small 3x2 RGBA, and 1-bit grayscale)', () => {
    // 9x9 RGBA exercises every Adam7 pass including non-multiple-of-8 edges.
    const w = 9;
    const h = 9;
    const rgba = new Uint8Array(w * h * 4);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = (y * w + x) * 4;
        rgba[i] = (x * 29) & 0xff;
        rgba[i + 1] = (y * 31) & 0xff;
        rgba[i + 2] = ((x + y) * 17) & 0xff;
        rgba[i + 3] = (x + y) % 2 === 0 ? 255 : 180;
      }
    }
    const scanlines = buildAdam7Scanlines(
      w,
      h,
      32,
      (x0, dx, y, pw) => {
        const row = new Uint8Array(pw * 4);
        for (let px = 0; px < pw; px++) {
          const src = (y * w + x0 + px * dx) * 4;
          row.set(rgba.subarray(src, src + 4), px * 4);
        }
        return row;
      },
      4,
    );
    const png = buildPng({ width: w, height: h, depth: 8, colorType: 6, interlace: 1, scanlines });
    expect(Array.from(decodePngRgba(png).data)).toEqual(Array.from(rgba));

    // Small 3x2 image where passes 1 and 2 have 0 pixels (must be skipped with no filter byte).
    const sw = 3;
    const sh = 2;
    const smallRgba = new Uint8Array([
      10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255,
      100, 110, 120, 200, 130, 140, 150, 100, 160, 170, 180, 0,
    ]);
    const smallScanlines = buildAdam7Scanlines(
      sw,
      sh,
      32,
      (x0, dx, y, pw) => {
        const row = new Uint8Array(pw * 4);
        for (let px = 0; px < pw; px++) {
          const src = (y * sw + x0 + px * dx) * 4;
          row.set(smallRgba.subarray(src, src + 4), px * 4);
        }
        return row;
      },
      1,
    );
    const smallPng = buildPng({ width: sw, height: sh, depth: 8, colorType: 6, interlace: 1, scanlines: smallScanlines });
    expect(Array.from(decodePngRgba(smallPng).data)).toEqual(Array.from(smallRgba));

    // 7x5 1-bit interlaced grayscale
    const gw = 7;
    const gh = 5;
    const bits: number[] = [];
    for (let y = 0; y < gh; y++) {
      for (let x = 0; x < gw; x++) bits.push((x + y * 2) & 1);
    }
    const grayScanlines = buildAdam7Scanlines(gw, gh, 1, (x0, dx, y, pw) => {
      const row = new Uint8Array(Math.ceil(pw / 8));
      for (let px = 0; px < pw; px++) {
        const bit = bits[y * gw + x0 + px * dx]!;
        row[px >>> 3] = row[px >>> 3]! | (bit << (7 - (px & 7)));
      }
      return row;
    });
    const grayPng = buildPng({ width: gw, height: gh, depth: 1, colorType: 0, interlace: 1, scanlines: grayScanlines });
    const decodedGray = decodePngRgba(grayPng);
    const expectedGray = new Uint8Array(gw * gh * 4);
    for (let i = 0; i < bits.length; i++) {
      const v = bits[i]! * 255;
      expectedGray.set([v, v, v, 255], i * 4);
    }
    expect(Array.from(decodedGray.data)).toEqual(Array.from(expectedGray));
  });

  it('rejects malformed PNG inputs cleanly', () => {
    expect(() => decodePngRgba(new Uint8Array([1, 2, 3]))).toThrow();
    expect(() => decodePngRgba(new Uint8Array([0, 0, 0, 0, 0, 0, 0, 0]))).toThrow();

    // Indexed PNG without PLTE
    const noPlte = buildPng({ width: 1, height: 1, depth: 8, colorType: 3, scanlines: new Uint8Array([0, 0]) });
    expect(() => decodePngRgba(noPlte)).toThrow(/PLTE/);

    // Invalid filter byte (9)
    const badFilter = buildPng({ width: 1, height: 1, depth: 8, colorType: 6, scanlines: new Uint8Array([9, 0, 0, 0, 255]) });
    expect(() => decodePngRgba(badFilter)).toThrow(/filter/i);

    // Truncated PNG (missing IEND and truncated IDAT)
    const valid = encodeRgbaPng(new Uint8Array([1, 2, 3, 4]), 1, 1);
    expect(() => decodePngRgba(valid.subarray(0, valid.length - 10))).toThrow();
    expect(() => decodePngRgba(valid.subarray(0, valid.length - 20))).toThrow();
  });
});
