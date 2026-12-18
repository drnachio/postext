// Pixels as PNG and TIFF files, for figures PMC asks to receive as such
// (#1964). Both written with no dependency but fflate's deflate: a PNG of
// RGBA rows, a baseline TIFF of RGB strips (alpha flattened on white).

import { zlibSync } from '../../util/compress.js';
import type { JatsRaster } from '../types.js';

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, data.length);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(data, 8);
  view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

function concat(parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}

/** An RGBA picture as a PNG file. */
export function encodePng(r: JatsRaster): Uint8Array {
  const ihdr = new Uint8Array(13);
  const v = new DataView(ihdr.buffer);
  v.setUint32(0, r.width);
  v.setUint32(4, r.height);
  ihdr.set([8, 6, 0, 0, 0], 8);
  const stride = r.width * 4;
  const raw = new Uint8Array((stride + 1) * r.height);
  for (let y = 0; y < r.height; y++) raw.set(r.rgba.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
  return concat([
    new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlibSync(raw, { level: 9 })),
    chunk('IEND', new Uint8Array(0)),
  ]);
}

/** An RGBA picture as an uncompressed RGB TIFF at `dpi`. */
export function encodeTiff(r: JatsRaster, dpi = 300): Uint8Array {
  const pixels = new Uint8Array(r.width * r.height * 3);
  for (let i = 0, j = 0; i < r.rgba.length; i += 4, j += 3) {
    const a = r.rgba[i + 3]! / 255;
    for (let c = 0; c < 3; c++) pixels[j + c] = Math.round(r.rgba[i + c]! * a + 255 * (1 - a));
  }
  const entries: [number, number, number, number][] = []; // tag, type, count, value
  const SHORT = 3;
  const LONG = 4;
  const RATIONAL = 5;
  const headerSize = 8;
  const count = 12;
  const ifdSize = 2 + count * 12 + 4;
  const bitsAt = headerSize + ifdSize;
  const xResAt = bitsAt + 6;
  const yResAt = xResAt + 8;
  const dataAt = yResAt + 8;
  entries.push(
    [256, LONG, 1, r.width], [257, LONG, 1, r.height], [258, SHORT, 3, bitsAt], [259, SHORT, 1, 1],
    [262, SHORT, 1, 2], [273, LONG, 1, dataAt], [277, SHORT, 1, 3], [278, LONG, 1, r.height],
    [279, LONG, 1, pixels.length], [282, RATIONAL, 1, xResAt], [283, RATIONAL, 1, yResAt], [296, SHORT, 1, 2],
  );
  const out = new Uint8Array(dataAt + pixels.length);
  const v = new DataView(out.buffer);
  out.set([0x49, 0x49, 42, 0]);
  v.setUint32(4, headerSize, true);
  v.setUint16(headerSize, count, true);
  entries.forEach(([tag, type, n, value], i) => {
    const at = headerSize + 2 + i * 12;
    v.setUint16(at, tag, true);
    v.setUint16(at + 2, type, true);
    v.setUint32(at + 4, n, true);
    if (type === SHORT && n === 1) v.setUint16(at + 8, value, true);
    else v.setUint32(at + 8, value, true);
  });
  v.setUint32(headerSize + 2 + count * 12, 0, true);
  for (let i = 0; i < 3; i++) v.setUint16(bitsAt + i * 2, 8, true);
  for (const at of [xResAt, yResAt]) { v.setUint32(at, dpi, true); v.setUint32(at + 4, 1, true); }
  out.set(pixels, dataAt);
  return out;
}
