/**
 * Rust/WASM bridge for the built-in Arabic kashida pattern sets (`naskh`,
 * `simple`, `nastaliq`) (#2350): shares the single `postext-wasm` instance
 * with the line breaker, hyphenator, SEA word segmenter, BiDi engine, and
 * 3D color LUT engine.
 */

import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import type { KashidaPoint } from './kashidaPatterns.js';

interface KashidaWasmExports {
  memory: WebAssembly.Memory;
  ka_text_buf(len: number): number;
  ka_find_points(textLen: number, presetId: number): number;
  ka_out_ptr(): number;
}

let wasmEnabled = true;
let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: KashidaWasmExports | null = null;
let cachedMemBuf: ArrayBuffer | null = null;
let cachedU16: Uint16Array | null = null;
let cachedU32: Uint32Array | null = null;

/** Toggle the WebAssembly kashida engine (for parity tests and benchmarks). */
export function useWasmKashida(on: boolean): void {
  wasmEnabled = on;
}

function getExports(): KashidaWasmExports | null {
  if (!wasmEnabled) return null;
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInstance) {
    const exp = inst.exports as unknown as Partial<KashidaWasmExports>;
    if (
      typeof exp.ka_text_buf !== 'function'
      || typeof exp.ka_find_points !== 'function'
      || typeof exp.ka_out_ptr !== 'function'
    ) {
      return null;
    }
    cachedInstance = inst;
    cachedExports = exp as KashidaWasmExports;
    cachedMemBuf = null;
    cachedU16 = null;
    cachedU32 = null;
  }
  return cachedExports;
}

function refreshViews(x: KashidaWasmExports): void {
  const buf = x.memory.buffer;
  if (buf !== cachedMemBuf) {
    cachedMemBuf = buf;
    cachedU16 = new Uint16Array(buf);
    cachedU32 = new Uint32Array(buf);
  }
}

/**
 * Evaluate a built-in kashida pattern preset (`0` = naskh, `1` = simple,
 * `2` = nastaliq) in WASM. Returns `null` when WASM is unavailable or disabled.
 */
export function findKashidaPointsWasm(word: string, presetId: 0 | 1 | 2): KashidaPoint[] | null {
  const x = getExports();
  if (!x) return null;
  const len = word.length;
  const tptr = x.ka_text_buf(len);
  refreshViews(x);
  const u16 = cachedU16!;
  const tbase = tptr >>> 1;
  for (let i = 0; i < len; i++) u16[tbase + i] = word.charCodeAt(i);
  const count = x.ka_find_points(len, presetId);
  if (count === 0) return [];
  const optr = x.ka_out_ptr();
  refreshViews(x);
  const u32 = cachedU32!;
  let base = optr >>> 2;
  const out: KashidaPoint[] = new Array(count);
  for (let i = 0; i < count; i++) {
    out[i] = { offset: u32[base++]!, index: u32[base++]!, priority: u32[base++]! };
  }
  return out;
}
