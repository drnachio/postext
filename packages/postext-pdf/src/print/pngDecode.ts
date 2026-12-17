/**
 * Pure-JS PNG → 8-bit RGBA decoder backed by `fflate.unzlibSync`.
 *
 * Supports all PNG colour types (0 grayscale, 2 RGB, 3 indexed palette,
 * 4 grayscale+alpha, 6 RGBA), all valid bit depths (1, 2, 4, 8, 16),
 * all five scanline filters (None, Sub, Up, Average, Paeth), `tRNS`
 * transparency (colour types 0, 2, 3), and Adam7 interlacing.
 */

import { unzlibSync } from 'fflate';

export interface DecodedPng {
  width: number;
  height: number;
  data: Uint8Array;
}

const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a] as const;

const CHANNELS_BY_TYPE: Readonly<Record<number, number>> = {
  0: 1, // Grayscale
  2: 3, // Truecolour (RGB)
  3: 1, // Indexed-colour (PLTE)
  4: 2, // Grayscale + Alpha
  6: 4, // Truecolour + Alpha (RGBA)
};

const VALID_DEPTHS: Readonly<Record<number, readonly number[]>> = {
  0: [1, 2, 4, 8, 16],
  2: [8, 16],
  3: [1, 2, 4, 8],
  4: [8, 16],
  6: [8, 16],
};

// Adam7 pass geometry: starting col/row and col/row step per pass (0..6).
const ADAM7_X0 = [0, 4, 0, 2, 0, 1, 0] as const;
const ADAM7_Y0 = [0, 0, 4, 0, 2, 0, 1] as const;
const ADAM7_DX = [8, 8, 4, 4, 2, 2, 1] as const;
const ADAM7_DY = [8, 8, 8, 4, 4, 2, 2] as const;

function paeth(a: number, b: number, c: number): number {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

function unfilterPass(
  raw: Uint8Array,
  offset: number,
  passWidth: number,
  passHeight: number,
  bitsPerPixel: number,
): { rows: Uint8Array; stride: number; nextOffset: number } {
  const stride = Math.ceil((passWidth * bitsPerPixel) / 8);
  const bpp = Math.max(1, bitsPerPixel >> 3);
  const needed = offset + passHeight * (stride + 1);
  if (needed > raw.length) {
    throw new Error('PNG data truncated in scanlines');
  }
  const rows = new Uint8Array(passHeight * stride);
  for (let y = 0; y < passHeight; y++) {
    const srcBase = offset + y * (stride + 1);
    const filter = raw[srcBase]!;
    const dstBase = y * stride;
    const prevBase = (y - 1) * stride;
    for (let i = 0; i < stride; i++) {
      const x = raw[srcBase + 1 + i]!;
      const a = i >= bpp ? rows[dstBase + i - bpp]! : 0;
      const b = y > 0 ? rows[prevBase + i]! : 0;
      const c = y > 0 && i >= bpp ? rows[prevBase + i - bpp]! : 0;
      let v: number;
      switch (filter) {
        case 0:
          v = x;
          break;
        case 1:
          v = x + a;
          break;
        case 2:
          v = x + b;
          break;
        case 3:
          v = x + ((a + b) >>> 1);
          break;
        case 4:
          v = x + paeth(a, b, c);
          break;
        default:
          throw new Error(`Unsupported PNG scanline filter: ${filter}`);
      }
      rows[dstBase + i] = v & 0xff;
    }
  }
  return { rows, stride, nextOffset: needed };
}

interface PassSpec {
  colorType: number;
  depth: number;
  width: number;
  plte: Uint8Array | undefined;
  trns: Uint8Array | undefined;
  trnsGray: number;
  trnsRgb: readonly [number, number, number] | undefined;
}

function readSubByte(rows: Uint8Array, rowBase: number, index: number, depth: number): number {
  const bit = index * depth;
  const shift = 8 - depth - (bit & 7);
  return (rows[rowBase + (bit >>> 3)]! >>> shift) & ((1 << depth) - 1);
}

function writePassRgba(
  rgba: Uint8Array,
  rows: Uint8Array,
  stride: number,
  passWidth: number,
  passHeight: number,
  x0: number,
  y0: number,
  dx: number,
  dy: number,
  spec: PassSpec,
): void {
  const { colorType, depth, width, plte, trns, trnsGray, trnsRgb } = spec;
  const grayScale = depth === 1 ? 255 : depth === 2 ? 85 : depth === 4 ? 17 : 1;

  for (let py = 0; py < passHeight; py++) {
    const rowBase = py * stride;
    const destRow = (y0 + py * dy) * width;

    for (let px = 0; px < passWidth; px++) {
      const dst = (destRow + x0 + px * dx) * 4;

      if (colorType === 6) {
        if (depth === 8) {
          const s = rowBase + px * 4;
          rgba[dst] = rows[s]!;
          rgba[dst + 1] = rows[s + 1]!;
          rgba[dst + 2] = rows[s + 2]!;
          rgba[dst + 3] = rows[s + 3]!;
        } else {
          const s = rowBase + px * 8;
          rgba[dst] = rows[s]!;
          rgba[dst + 1] = rows[s + 2]!;
          rgba[dst + 2] = rows[s + 4]!;
          rgba[dst + 3] = rows[s + 6]!;
        }
      } else if (colorType === 2) {
        if (depth === 8) {
          const s = rowBase + px * 3;
          const r = rows[s]!;
          const g = rows[s + 1]!;
          const b = rows[s + 2]!;
          rgba[dst] = r;
          rgba[dst + 1] = g;
          rgba[dst + 2] = b;
          rgba[dst + 3] = trnsRgb && r === trnsRgb[0] && g === trnsRgb[1] && b === trnsRgb[2] ? 0 : 255;
        } else {
          const s = rowBase + px * 6;
          const r16 = (rows[s]! << 8) | rows[s + 1]!;
          const g16 = (rows[s + 2]! << 8) | rows[s + 3]!;
          const b16 = (rows[s + 4]! << 8) | rows[s + 5]!;
          rgba[dst] = rows[s]!;
          rgba[dst + 1] = rows[s + 2]!;
          rgba[dst + 2] = rows[s + 4]!;
          rgba[dst + 3] = trnsRgb && r16 === trnsRgb[0] && g16 === trnsRgb[1] && b16 === trnsRgb[2] ? 0 : 255;
        }
      } else if (colorType === 3) {
        const idx = depth === 8 ? rows[rowBase + px]! : readSubByte(rows, rowBase, px, depth);
        const p = idx * 3;
        rgba[dst] = plte![p] ?? 0;
        rgba[dst + 1] = plte![p + 1] ?? 0;
        rgba[dst + 2] = plte![p + 2] ?? 0;
        rgba[dst + 3] = trns && idx < trns.length ? trns[idx]! : 255;
      } else if (colorType === 4) {
        if (depth === 8) {
          const s = rowBase + px * 2;
          const g = rows[s]!;
          rgba[dst] = g;
          rgba[dst + 1] = g;
          rgba[dst + 2] = g;
          rgba[dst + 3] = rows[s + 1]!;
        } else {
          const s = rowBase + px * 4;
          const g = rows[s]!;
          rgba[dst] = g;
          rgba[dst + 1] = g;
          rgba[dst + 2] = g;
          rgba[dst + 3] = rows[s + 2]!;
        }
      } else {
        // Colour type 0: grayscale
        let rawSample: number;
        let g: number;
        if (depth === 8) {
          rawSample = rows[rowBase + px]!;
          g = rawSample;
        } else if (depth === 16) {
          const s = rowBase + px * 2;
          rawSample = (rows[s]! << 8) | rows[s + 1]!;
          g = rows[s]!;
        } else {
          rawSample = readSubByte(rows, rowBase, px, depth);
          g = rawSample * grayScale;
        }
        rgba[dst] = g;
        rgba[dst + 1] = g;
        rgba[dst + 2] = g;
        rgba[dst + 3] = rawSample === trnsGray ? 0 : 255;
      }
    }
  }
}

/** Decode a PNG byte buffer into 8-bit top-down RGBA pixels. */
export function decodePngRgba(bytes: Uint8Array): DecodedPng {
  if (bytes.length < 8) {
    throw new Error('Input is too short to be a PNG file');
  }
  for (let i = 0; i < 8; i++) {
    if (bytes[i] !== PNG_SIGNATURE[i]) {
      throw new Error('Input is not a PNG file');
    }
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let width = 0;
  let height = 0;
  let depth = 0;
  let colorType = -1;
  let compression = 0;
  let filterMethod = 0;
  let interlace = 0;
  let hasIhdr = false;
  let hasIend = false;
  let plte: Uint8Array | undefined;
  let trns: Uint8Array | undefined;
  const idat: Uint8Array[] = [];

  let at = 8;
  while (at + 8 <= bytes.length) {
    const len = view.getUint32(at);
    const type = String.fromCharCode(bytes[at + 4]!, bytes[at + 5]!, bytes[at + 6]!, bytes[at + 7]!);
    if (at + 8 + len > bytes.length) {
      throw new Error(`Truncated PNG chunk: ${type}`);
    }
    const chunkData = bytes.subarray(at + 8, at + 8 + len);
    if (type === 'IHDR') {
      if (len < 13) throw new Error('Invalid PNG IHDR chunk');
      width = view.getUint32(at + 8);
      height = view.getUint32(at + 12);
      depth = bytes[at + 16]!;
      colorType = bytes[at + 17]!;
      compression = bytes[at + 18]!;
      filterMethod = bytes[at + 19]!;
      interlace = bytes[at + 20]!;
      hasIhdr = true;
    } else if (type === 'PLTE') {
      plte = chunkData;
    } else if (type === 'tRNS') {
      trns = chunkData;
    } else if (type === 'IDAT') {
      idat.push(chunkData);
    } else if (type === 'IEND') {
      hasIend = true;
      break;
    }
    at += 12 + len;
  }

  const channels = CHANNELS_BY_TYPE[colorType];
  const allowedDepths = VALID_DEPTHS[colorType];
  if (!hasIhdr || !channels || !allowedDepths || !allowedDepths.includes(depth)) {
    throw new Error(`Invalid PNG header (colorType=${colorType}, depth=${depth})`);
  }
  if (width <= 0 || height <= 0 || compression !== 0 || filterMethod !== 0 || (interlace !== 0 && interlace !== 1)) {
    throw new Error(`Unsupported PNG parameters (${width}x${height}, interlace=${interlace})`);
  }
  if (colorType === 3 && !plte) {
    throw new Error('Indexed PNG is missing a PLTE chunk');
  }
  if (idat.length === 0 || !hasIend) {
    throw new Error('PNG is missing IDAT or IEND chunk');
  }

  let packed: Uint8Array;
  if (idat.length === 1) {
    packed = idat[0]!;
  } else {
    let total = 0;
    for (const chunk of idat) total += chunk.length;
    packed = new Uint8Array(total);
    let off = 0;
    for (const chunk of idat) {
      packed.set(chunk, off);
      off += chunk.length;
    }
  }

  const raw = unzlibSync(packed);
  const bitsPerPixel = channels * depth;
  const rgba = new Uint8Array(width * height * 4);

  const trnsGray = colorType === 0 && trns && trns.length >= 2 ? (trns[0]! << 8) | trns[1]! : -1;
  const trnsRgb: readonly [number, number, number] | undefined =
    colorType === 2 && trns && trns.length >= 6
      ? [(trns[0]! << 8) | trns[1]!, (trns[2]! << 8) | trns[3]!, (trns[4]! << 8) | trns[5]!]
      : undefined;

  const spec: PassSpec = { colorType, depth, width, plte, trns, trnsGray, trnsRgb };

  if (interlace === 0) {
    const { rows, stride } = unfilterPass(raw, 0, width, height, bitsPerPixel);
    writePassRgba(rgba, rows, stride, width, height, 0, 0, 1, 1, spec);
  } else {
    let offset = 0;
    for (let pass = 0; pass < 7; pass++) {
      const x0 = ADAM7_X0[pass]!;
      const y0 = ADAM7_Y0[pass]!;
      const dx = ADAM7_DX[pass]!;
      const dy = ADAM7_DY[pass]!;
      const pw = width <= x0 ? 0 : Math.floor((width - 1 - x0) / dx) + 1;
      const ph = height <= y0 ? 0 : Math.floor((height - 1 - y0) / dy) + 1;
      if (pw === 0 || ph === 0) continue;
      const { rows, stride, nextOffset } = unfilterPass(raw, offset, pw, ph, bitsPerPixel);
      writePassRgba(rgba, rows, stride, pw, ph, x0, y0, dx, dy, spec);
      offset = nextOffset;
    }
  }

  return { width, height, data: rgba };
}
