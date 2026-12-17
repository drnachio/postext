import { zlibSync } from 'fflate';

const PNG_SIG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

export function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

export function pngChunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, data.length);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(data, 8);
  view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

export function concatBytes(parts: readonly Uint8Array[]): Uint8Array {
  let total = 0;
  for (const p of parts) total += p.length;
  const out = new Uint8Array(total);
  let off = 0;
  for (const p of parts) {
    out.set(p, off);
    off += p.length;
  }
  return out;
}

export interface BuildPngOptions {
  width: number;
  height: number;
  depth: number;
  colorType: number;
  interlace?: 0 | 1;
  plte?: Uint8Array;
  trns?: Uint8Array;
  scanlines: Uint8Array;
  idatSplits?: number;
}

/** Assemble a spec-compliant PNG from raw filtered scanlines and optional chunks. */
export function buildPng(opts: BuildPngOptions): Uint8Array {
  const ihdr = new Uint8Array(13);
  const view = new DataView(ihdr.buffer);
  view.setUint32(0, opts.width);
  view.setUint32(4, opts.height);
  ihdr[8] = opts.depth;
  ihdr[9] = opts.colorType;
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = opts.interlace ?? 0;

  const chunks: Uint8Array[] = [PNG_SIG, pngChunk('IHDR', ihdr)];
  if (opts.plte) chunks.push(pngChunk('PLTE', opts.plte));
  if (opts.trns) chunks.push(pngChunk('tRNS', opts.trns));

  const compressed = zlibSync(opts.scanlines);
  const splits = Math.max(1, opts.idatSplits ?? 1);
  if (splits === 1) {
    chunks.push(pngChunk('IDAT', compressed));
  } else {
    const step = Math.max(1, Math.ceil(compressed.length / splits));
    for (let i = 0; i < compressed.length; i += step) {
      chunks.push(pngChunk('IDAT', compressed.subarray(i, Math.min(compressed.length, i + step))));
    }
  }
  chunks.push(pngChunk('IEND', new Uint8Array(0)));
  return concatBytes(chunks);
}

/** Encode an 8-bit RGBA buffer (`width * height * 4` bytes) into a PNG. */
export function encodeRgbaPng(rgba: Uint8Array, width: number, height: number): Uint8Array {
  const stride = width * 4;
  const scanlines = new Uint8Array((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    scanlines[y * (stride + 1)] = 0;
    scanlines.set(rgba.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
  }
  return buildPng({ width, height, depth: 8, colorType: 6, scanlines });
}
