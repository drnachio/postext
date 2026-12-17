// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import {
  buildRgbLut,
  createPrintPreview,
  outputTransform,
  parseIccProfile,
  proofPixels,
  proofRgbaLut,
  sampleRgbLut,
  separateRgbaLut,
  useWasmColorLut,
} from '../../color/index.js';
import { resolvePrintConfig } from '../../defaults/index.js';
import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';

const readFileSync = readFile as (path: URL) => Uint8Array;
const ICC_DIR = new URL('../../../icc/', import.meta.url);
const fogra39 = parseIccProfile(readFileSync(new URL('fogra39.icc', ICC_DIR)));
const transform = outputTransform(fogra39, { preserveNeutrals: false });
const cmykLut = buildRgbLut(33, 4, (r, g, b) => {
  const k = transform.fromRgb(r, g, b);
  return [k.c, k.m, k.y, k.k];
});
const proofTransform = outputTransform(fogra39);
const printConfig = resolvePrintConfig({});
const preview = createPrintPreview(proofTransform, printConfig, { paper: true, dpi: 144 });

function bytesEqual(a: Uint8Array | Uint8ClampedArray, b: Uint8Array | Uint8ClampedArray): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

function makeMixedImage(pixels: number, alphaStartPixel = -1): Uint8Array {
  const rgba = new Uint8Array(pixels * 4);
  let seed = 0x12345678;
  const nextByte = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return (seed >>> 24) & 0xff;
  };
  for (let p = 0; p < pixels; p++) {
    const o = p * 4;
    if (p < 256) {
      // Corners, edges, greyscale ramp, and repeated runs (RLE fast path).
      const v = p & 0xff;
      rgba[o] = v;
      rgba[o + 1] = (v * 3) & 0xff;
      rgba[o + 2] = (255 - v) & 0xff;
    } else if (p >= 256 && p < 2048) {
      // Flat blocks repeating the same colour 32 times.
      const blk = (p - 256) >> 5;
      rgba[o] = (blk * 37) & 0xff;
      rgba[o + 1] = (blk * 73) & 0xff;
      rgba[o + 2] = (blk * 131) & 0xff;
    } else {
      // Photographic gradient + noise hitting all 6 tetrahedral simplices.
      rgba[o] = nextByte();
      rgba[o + 1] = nextByte();
      rgba[o + 2] = nextByte();
    }
    rgba[o + 3] = alphaStartPixel >= 0 && p >= alphaStartPixel && (p % 17 === 0) ? (p * 29) & 0xfe : 255;
  }
  return rgba;
}

describe('WASM 3D LUT parity (colorlut)', () => {
  afterEach(() => {
    useWasmColorLut(true);
  });

  it('compiles and exports colorlut symbols in the shared WASM instance', () => {
    const inst = readyWasmInstance();
    expect(inst).not.toBeNull();
    const exp = inst!.exports as Record<string, unknown>;
    expect(typeof exp.cl_separate_rgba).toBe('function');
    expect(typeof exp.cl_proof_rgba).toBe('function');
  });

  it('matches JS sampleRgbLut byte-for-byte for 4-channel CMYK separation across chunks and alpha modes', () => {
    // 140,000 pixels spans 3 chunks (65,536 + 65,536 + 8,928), with translucency
    // appearing only in chunk 2 to exercise lazy alpha backfill.
    const rgbaOpaque = makeMixedImage(140_000, -1);
    const rgbaLateAlpha = makeMixedImage(140_000, 70_000);
    const rgbaEarlyAlpha = makeMixedImage(4_096, 0);

    for (const [label, rgba, flatten] of [
      ['opaque keep-alpha', rgbaOpaque, false],
      ['opaque flatten', rgbaOpaque, true],
      ['late-alpha keep-alpha', rgbaLateAlpha, false],
      ['late-alpha flatten', rgbaLateAlpha, true],
      ['early-alpha keep-alpha', rgbaEarlyAlpha, false],
      ['early-alpha flatten', rgbaEarlyAlpha, true],
    ] as const) {
      useWasmColorLut(true);
      const wasmRes = separateRgbaLut(cmykLut, rgba, flatten);
      useWasmColorLut(false);
      const jsRes = separateRgbaLut(cmykLut, rgba, flatten);

      expect(bytesEqual(wasmRes.cmyk, jsRes.cmyk), `${label}: cmyk mismatch`).toBe(true);
      if (jsRes.alpha === undefined) {
        expect(wasmRes.alpha, `${label}: expected no alpha plane`).toBeUndefined();
      } else {
        expect(wasmRes.alpha, `${label}: expected alpha plane`).toBeDefined();
        expect(bytesEqual(wasmRes.alpha!, jsRes.alpha), `${label}: alpha mismatch`).toBe(true);
      }
    }
  });

  it('matches direct sampleRgbLut across all 6 tetrahedral simplices and alpha=0/128/255', () => {
    const samples: [number, number, number, number][] = [
      [0, 0, 0, 255],
      [255, 255, 255, 255],
      [255, 0, 0, 255],
      [0, 255, 0, 255],
      [0, 0, 255, 255],
      [44, 38, 33, 255],
      [44, 33, 38, 255],
      [38, 33, 44, 255],
      [33, 38, 44, 255],
      [33, 44, 38, 255],
      [38, 44, 33, 255],
      [120, 40, 210, 0],
      [120, 40, 210, 128],
      [120, 40, 210, 254],
      [120, 40, 210, 255],
    ];
    const rgba = new Uint8Array(samples.length * 4);
    samples.forEach(([r, g, b, a], p) => {
      rgba.set([r, g, b, a], p * 4);
    });
    const res = separateRgbaLut(cmykLut, rgba, false);
    const out = new Float32Array(4);
    samples.forEach(([r, g, b, a], p) => {
      sampleRgbLut(cmykLut, r, g, b, out);
      for (let c = 0; c < 4; c++) {
        expect(res.cmyk[p * 4 + c]).toBe(Math.round(out[c]! * 255));
      }
      expect(res.alpha![p]).toBe(a);
    });
  });

  it('matches JS proofRgbaLut and proofPixels (including rich black) byte-for-byte', () => {
    const w = 128;
    const h = 128;
    const src = new Uint8ClampedArray(makeMixedImage(w * h, 0));
    // Paint a 32x32 solid black square to exercise largeBlackAreas + richBlack.
    for (let y = 16; y < 48; y++) {
      for (let x = 16; x < 48; x++) {
        const o = (y * w + x) * 4;
        src[o] = 0;
        src[o + 1] = 0;
        src[o + 2] = 0;
        src[o + 3] = 255;
      }
    }

    const wasmBuf = src.slice();
    const jsBuf = src.slice();
    useWasmColorLut(true);
    proofPixels(wasmBuf, w, h, preview, 1);
    useWasmColorLut(false);
    proofPixels(jsBuf, w, h, preview, 1);
    expect(bytesEqual(wasmBuf, jsBuf)).toBe(true);

    // Out-of-place multi-chunk proofRgbaLut + switching back to CMYK LUT.
    const big = makeMixedImage(75_000, 100);
    useWasmColorLut(true);
    const wasmProof = proofRgbaLut(preview.lut, big);
    const wasmCmykAgain = separateRgbaLut(cmykLut, big.subarray(0, 4096), true);
    useWasmColorLut(false);
    const jsProof = proofRgbaLut(preview.lut, big);
    const jsCmykAgain = separateRgbaLut(cmykLut, big.subarray(0, 4096), true);
    expect(bytesEqual(wasmProof, jsProof)).toBe(true);
    expect(bytesEqual(wasmCmykAgain.cmyk, jsCmykAgain.cmyk)).toBe(true);
  });
});
