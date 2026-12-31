/**
 * Rust/WASM bridge for tetrahedral 3D RGB LUT pixel separation (CMYK) and
 * soft-proofing (sRGB) (#2350): shares the single `postext-wasm` instance,
 * caches the last uploaded `RgbLut` by object reference to skip repeated
 * 575 KB uploads across consecutive images, and streams pixels in 65,536-pixel
 * chunks to bound WASM scratch memory (~1.2 MB even for 100 MP images).
 * Falls back seamlessly to the JS `sampleRgbLut` path when WASM is unavailable.
 */

import { getNativeBatchExports, loadLayoutEngine, readyWasmInstance } from '../knuthPlass/wasm/engine.js';
import { sampleRgbLut, type RgbLut } from './transform.js';

/** Map a grey ramp to DeviceGray (0 black, 255 paper) using the
 * engine's dot-gain curve. Values and solid black are relative
 * luminances in [0, 1]. Gain is in percentage points at 50% coverage.
 * The proof and print writers share the same Rust function. */
export async function grayDotValues(luminances: ArrayLike<number>, solid: number, gain: number): Promise<Uint8Array> {
  const local = readyWasmInstance()?.exports.cl_gray_dot_value;
  const sample = typeof local === 'function' ? local : (await loadLayoutEngine()).instance.exports.cl_gray_dot_value;
  if (typeof sample !== 'function') throw new Error('postext: the loaded engine lacks the gray dot gain function');
  return Uint8Array.from(luminances, y => sample(y, solid, gain));
}

const CHUNK_PIXELS = 65_536;

interface ColorLutWasmExports {
  memory: WebAssembly.Memory;
  cl_lut_buf(len: number): number;
  cl_set_lut(size: number, channels: number): number;
  cl_rgba_buf(lenBytes: number): number;
  cl_out_ptr(): number;
  cl_alpha_ptr(): number;
  cl_separate_rgba(pixels: number, flattenAlpha: number): number;
  cl_proof_rgba(pixels: number): number;
}

let wasmEnabled = true;
let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: ColorLutWasmExports | null = null;
let cachedMemBuf: ArrayBuffer | null = null;
let cachedU8: Uint8Array | null = null;
let cachedF32: Float32Array | null = null;

// Single-entry MRU cache of the active LUT in WASM memory (weakly held so
// disposed LUTs are never pinned).
let uploadedInstance: WebAssembly.Instance | null = null;
let uploadedLutWeak: WeakRef<RgbLut> | null = null;
let uploadedLutDirect: RgbLut | null = null;

/** Toggle the WebAssembly 3D LUT path (for parity tests and benchmarks). */
export function useWasmColorLut(on: boolean): void {
  wasmEnabled = on;
}

function getExports(): { inst: WebAssembly.Instance; x: ColorLutWasmExports } | null {
  if (!wasmEnabled) return null;
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInstance) {
    const exp = inst.exports as unknown as Partial<ColorLutWasmExports>;
    if (
      typeof exp.cl_lut_buf !== 'function'
      || typeof exp.cl_set_lut !== 'function'
      || typeof exp.cl_rgba_buf !== 'function'
      || typeof exp.cl_separate_rgba !== 'function'
      || typeof exp.cl_proof_rgba !== 'function'
    ) {
      return null;
    }
    cachedInstance = inst;
    cachedExports = exp as ColorLutWasmExports;
    cachedMemBuf = null;
    cachedU8 = null;
    cachedF32 = null;
    uploadedInstance = null;
    uploadedLutWeak = null;
    uploadedLutDirect = null;
  }
  return cachedExports ? { inst, x: cachedExports } : null;
}

function refreshViews(x: ColorLutWasmExports): void {
  const buf = x.memory.buffer;
  if (buf !== cachedMemBuf) {
    cachedMemBuf = buf;
    cachedU8 = new Uint8Array(buf);
    cachedF32 = new Float32Array(buf);
  }
}

function ensureLutUploaded(inst: WebAssembly.Instance, x: ColorLutWasmExports, lut: RgbLut): boolean {
  const current = uploadedLutWeak ? uploadedLutWeak.deref() : uploadedLutDirect;
  if (uploadedInstance === inst && current === lut) return true;
  const ptr = x.cl_lut_buf(lut.data.length);
  refreshViews(x);
  cachedF32!.set(lut.data, ptr >>> 2);
  if (x.cl_set_lut(lut.size, lut.channels) === 0) return false;
  uploadedInstance = inst;
  if (typeof WeakRef !== 'undefined') {
    uploadedLutWeak = new WeakRef(lut);
    uploadedLutDirect = null;
  } else {
    uploadedLutWeak = null;
    uploadedLutDirect = lut;
  }
  return true;
}

function separateRgbaJs(lut: RgbLut, rgba: Uint8Array | Uint8ClampedArray, flattenAlpha: boolean): { cmyk: Uint8Array; alpha?: Uint8Array } {
  const n = Math.floor(rgba.length / 4);
  const cmyk = new Uint8Array(n * 4);
  const keepAlpha = !flattenAlpha;
  let alpha: Uint8Array | undefined;
  const out = new Float32Array(4);
  const memo = new Map<number, number>();
  for (let i = 0; i < n; i++) {
    const o = i * 4;
    let r = rgba[o]!;
    let g = rgba[o + 1]!;
    let b = rgba[o + 2]!;
    const a = rgba[o + 3]!;
    if (a < 255) {
      if (keepAlpha) {
        alpha ??= new Uint8Array(n).fill(255);
        alpha[i] = a;
      } else {
        const f = a / 255;
        r = Math.round(r * f + 255 * (1 - f));
        g = Math.round(g * f + 255 * (1 - f));
        b = Math.round(b * f + 255 * (1 - f));
      }
    }
    const key = (r << 16) | (g << 8) | b;
    const hit = memo.get(key);
    if (hit !== undefined) {
      cmyk[o] = hit >>> 24;
      cmyk[o + 1] = (hit >>> 16) & 255;
      cmyk[o + 2] = (hit >>> 8) & 255;
      cmyk[o + 3] = hit & 255;
      continue;
    }
    sampleRgbLut(lut, r, g, b, out);
    const c = Math.round(out[0]! * 255);
    const m = Math.round(out[1]! * 255);
    const y = Math.round(out[2]! * 255);
    const k = Math.round(out[3]! * 255);
    cmyk[o] = c;
    cmyk[o + 1] = m;
    cmyk[o + 2] = y;
    cmyk[o + 3] = k;
    if (memo.size > 4096) memo.clear();
    memo.set(key, ((c << 24) | (m << 16) | (y << 8) | k) >>> 0);
  }
  return alpha ? { cmyk, alpha } : { cmyk };
}

/**
 * Separate 8-bit RGBA pixels into 8-bit CMYK bytes through a 4-channel
 * `RgbLut` (tetrahedral interpolation). When `flattenAlpha` is false and any
 * pixel has `a < 255`, also returns the 8-bit `alpha` plane.
 */
export function separateRgbaLut(
  lut: RgbLut,
  rgba: Uint8Array | Uint8ClampedArray,
  flattenAlpha: boolean,
): { cmyk: Uint8Array; alpha?: Uint8Array } {
  const pixels = Math.floor(rgba.length / 4);
  if (pixels === 0) return { cmyk: new Uint8Array(0) };
  if (wasmEnabled && lut.channels === 4 && pixels >= 32_768) {
    const native = getNativeBatchExports();
    if (native) return native.cl_separate_rgba_parallel(lut.data, lut.size, rgba, flattenAlpha);
  }
  const wasm = lut.channels === 4 ? getExports() : null;
  if (!wasm || !ensureLutUploaded(wasm.inst, wasm.x, lut)) {
    return separateRgbaJs(lut, rgba, flattenAlpha);
  }
  const { x } = wasm;
  const cmyk = new Uint8Array(pixels * 4);
  let alpha: Uint8Array | undefined;
  const flattenFlag = flattenAlpha ? 1 : 0;
  for (let offset = 0; offset < pixels; offset += CHUNK_PIXELS) {
    const count = Math.min(CHUNK_PIXELS, pixels - offset);
    const byteStart = offset * 4;
    const byteLen = count * 4;
    const rgbaPtr = x.cl_rgba_buf(byteLen);
    refreshViews(x);
    cachedU8!.set(rgba.subarray(byteStart, byteStart + byteLen), rgbaPtr);
    const hasAlpha = x.cl_separate_rgba(count, flattenFlag);
    const outPtr = x.cl_out_ptr();
    refreshViews(x);
    cmyk.set(cachedU8!.subarray(outPtr, outPtr + byteLen), byteStart);
    if (!flattenAlpha && (hasAlpha !== 0 || alpha !== undefined)) {
      if (alpha === undefined) {
        alpha = new Uint8Array(pixels);
        if (offset > 0) alpha.fill(255, 0, offset);
      }
      const alphaPtr = x.cl_alpha_ptr();
      alpha.set(cachedU8!.subarray(alphaPtr, alphaPtr + count), offset);
    }
  }
  return alpha ? { cmyk, alpha } : { cmyk };
}

function proofRgbaJs<T extends Uint8Array | Uint8ClampedArray>(
  lut: RgbLut,
  rgba: Uint8Array | Uint8ClampedArray,
  out: T,
): T {
  const n = Math.floor(rgba.length / 4);
  const memo = new Map<number, number>();
  const sample = new Float32Array(3);
  const inPlace = (out as Uint8Array | Uint8ClampedArray) === rgba;
  for (let p = 0; p < n; p++) {
    const i = p * 4;
    const r = rgba[i]!;
    const g = rgba[i + 1]!;
    const b = rgba[i + 2]!;
    const key = (r << 16) | (g << 8) | b;
    let v = memo.get(key);
    if (v === undefined) {
      sampleRgbLut(lut, r, g, b, sample);
      v = (Math.round(sample[0]! * 255) << 16) | (Math.round(sample[1]! * 255) << 8) | Math.round(sample[2]! * 255);
      if (memo.size > 65536) memo.clear();
      memo.set(key, v);
    }
    out[i] = (v >> 16) & 255;
    out[i + 1] = (v >> 8) & 255;
    out[i + 2] = v & 255;
    if (!inPlace) out[i + 3] = rgba[i + 3]!;
  }
  return out;
}

/**
 * Soft-proof 8-bit RGBA pixels through a 3-channel `RgbLut` into `out`
 * (which may alias `rgba` for in-place proofing), preserving the alpha channel.
 */
export function proofRgbaLut<T extends Uint8Array | Uint8ClampedArray = Uint8Array>(
  lut: RgbLut,
  rgba: Uint8Array | Uint8ClampedArray,
  out?: T,
): T {
  const dest = (out ?? new Uint8Array(rgba.length)) as T;
  const pixels = Math.floor(rgba.length / 4);
  if (pixels === 0) return dest;
  if (wasmEnabled && lut.channels === 3 && pixels >= 32_768) {
    const native = getNativeBatchExports();
    if (native) {
      const res = native.cl_proof_rgba_parallel(lut.data, lut.size, rgba);
      if (out) {
        dest.set(res);
        return dest;
      }
      return res as unknown as T;
    }
  }
  const wasm = lut.channels === 3 ? getExports() : null;
  if (!wasm || !ensureLutUploaded(wasm.inst, wasm.x, lut)) {
    return proofRgbaJs(lut, rgba, dest);
  }
  const { x } = wasm;
  for (let offset = 0; offset < pixels; offset += CHUNK_PIXELS) {
    const count = Math.min(CHUNK_PIXELS, pixels - offset);
    const byteStart = offset * 4;
    const byteLen = count * 4;
    const rgbaPtr = x.cl_rgba_buf(byteLen);
    refreshViews(x);
    cachedU8!.set(rgba.subarray(byteStart, byteStart + byteLen), rgbaPtr);
    if (x.cl_proof_rgba(count) === 0) return proofRgbaJs(lut, rgba, dest);
    const outPtr = x.cl_out_ptr();
    refreshViews(x);
    dest.set(cachedU8!.subarray(outPtr, outPtr + byteLen), byteStart);
  }
  return dest;
}
