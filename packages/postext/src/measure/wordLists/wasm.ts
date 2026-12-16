/**
 * Rust/WASM bridge for SEA word segmentation (#2201): shares the single
 * `postext-wasm` instance with the line breaker and hyphenator, keeping
 * compiled CSR word tries in linear memory instead of V8 `Set<string>`s.
 */

import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';

export interface WordSegWasmExports {
  memory: WebAssembly.Memory;
  ws_alpha_buf(len: number): number;
  ws_words_buf(len: number): number;
  ws_load(alphaLen: number, prefix: number, wordsLen: number, longest: number): number;
  ws_free(dict: number): void;
  ws_text_buf(len: number): number;
  ws_segment(dict: number, len: number): number;
  ws_breaks_ptr(): number;
}

let wasmEnabled = true;
let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: WordSegWasmExports | null = null;
let cachedMemBuf: ArrayBuffer | null = null;
let cachedU8: Uint8Array | null = null;
let cachedU16: Uint16Array | null = null;
let cachedU32: Uint32Array | null = null;

/** Toggle the WebAssembly SEA word segmenter (for parity tests and benchmarks). */
export function useWasmWordSeg(on: boolean): void {
  wasmEnabled = on;
}

export function getWordSegExports(): WordSegWasmExports | null {
  if (!wasmEnabled) return null;
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInstance) {
    const exp = inst.exports as unknown as Partial<WordSegWasmExports>;
    if (typeof exp.ws_load !== 'function' || typeof exp.ws_segment !== 'function') return null;
    cachedInstance = inst;
    cachedExports = exp as WordSegWasmExports;
    cachedMemBuf = null;
    cachedU8 = null;
    cachedU16 = null;
    cachedU32 = null;
  }
  return cachedExports;
}

function refreshViews(x: WordSegWasmExports): void {
  const buf = x.memory.buffer;
  if (buf !== cachedMemBuf) {
    cachedMemBuf = buf;
    cachedU8 = new Uint8Array(buf);
    cachedU16 = new Uint16Array(buf);
    cachedU32 = new Uint32Array(buf);
  }
}

export function compileWasmWordList(
  x: WordSegWasmExports,
  alphabet: string,
  prefix: number,
  wordsBytes: Uint8Array,
  longest: number,
): number {
  const alphaPtr = x.ws_alpha_buf(alphabet.length);
  refreshViews(x);
  const alphaBase = alphaPtr >>> 1;
  for (let i = 0; i < alphabet.length; i++) cachedU16![alphaBase + i] = alphabet.charCodeAt(i);

  const wordsPtr = x.ws_words_buf(wordsBytes.length);
  refreshViews(x);
  cachedU8!.set(wordsBytes, wordsPtr);

  return x.ws_load(alphabet.length, prefix, wordsBytes.length, longest);
}

export function segmentWasm(
  x: WordSegWasmExports,
  dictPtr: number,
  text: string,
  from: number,
  to: number,
): number[] {
  const len = to - from;
  if (len <= 1) return [];
  const ptr = x.ws_text_buf(len);
  refreshViews(x);
  const u16 = cachedU16!;
  const base = ptr >>> 1;
  for (let i = 0; i < len; i++) u16[base + i] = text.charCodeAt(from + i);

  const count = x.ws_segment(dictPtr, len);
  if (count === 0) return [];
  const bptr = x.ws_breaks_ptr();
  refreshViews(x);
  const u32 = cachedU32!;
  const bbase = bptr >>> 2;
  const out: number[] = new Array(count);
  for (let i = 0; i < count; i++) out[i] = from + u32[bbase + i]!;
  return out;
}
