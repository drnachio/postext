/**
 * Rust/WASM bridge for Unicode 18 UAX #9 BiDi (#2201): shares the single
 * `postext-wasm` instance with the line breaker, hyphenator, and SEA word
 * segmenter, eliminating per-paragraph TypedArray churn and BMP LUT allocation.
 */

import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import type { BidiIsolate, BidiParagraph } from './paragraph.js';

export interface BidiWasmExports {
  memory: WebAssembly.Memory;
  bidi_text_buf(len: number): number;
  bidi_isolates_buf(count: number): number;
  bidi_resolve(textLen: number, baseLevel: number, isolatesCount: number, arabicLead: number): number;
  bidi_classes_in_buf(len: number): number;
  bidi_levels_in_buf(len: number): number;
  bidi_resolve_classes(len: number, baseLevel: number, arabicLead: number): number;
  bidi_levels_ptr(): number;
  bidi_classes_ptr(): number;
  bidi_line_levels(parLevel: number, start: number, end: number): number;
  bidi_line_levels_ptr(): number;
  bidi_visual_order(len: number, start: number, end: number): number;
  bidi_order_ptr(): number;
}

let wasmEnabled = true;
let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: BidiWasmExports | null = null;
let cachedMemBuf: ArrayBuffer | null = null;
let cachedU8: Uint8Array | null = null;
let cachedU16: Uint16Array | null = null;
let cachedU32: Uint32Array | null = null;

/** Toggle the WebAssembly UAX #9 BiDi engine (for parity tests and benchmarks). */
export function useWasmBidi(on: boolean): void {
  wasmEnabled = on;
}

export function getBidiExports(): BidiWasmExports | null {
  if (!wasmEnabled) return null;
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInstance) {
    const exp = inst.exports as unknown as Partial<BidiWasmExports>;
    if (typeof exp.bidi_resolve !== 'function' || typeof exp.bidi_resolve_classes !== 'function') return null;
    cachedInstance = inst;
    cachedExports = exp as BidiWasmExports;
    cachedMemBuf = null;
    cachedU8 = null;
    cachedU16 = null;
    cachedU32 = null;
  }
  return cachedExports;
}

function refreshViews(x: BidiWasmExports): void {
  const buf = x.memory.buffer;
  if (buf !== cachedMemBuf) {
    cachedMemBuf = buf;
    cachedU8 = new Uint8Array(buf);
    cachedU16 = new Uint16Array(buf);
    cachedU32 = new Uint32Array(buf);
  }
}

export function resolveParagraphWasm(
  x: BidiWasmExports,
  text: string,
  baseLevel: number,
  isolates: readonly BidiIsolate[] | undefined,
  arabicLead: boolean,
): BidiParagraph {
  const n = text.length;
  const tptr = x.bidi_text_buf(n);
  refreshViews(x);
  const u16 = cachedU16!;
  const tbase = tptr >>> 1;
  for (let i = 0; i < n; i++) u16[tbase + i] = text.charCodeAt(i);

  const isoCount = isolates?.length ?? 0;
  if (isoCount > 0) {
    const iptr = x.bidi_isolates_buf(isoCount);
    refreshViews(x);
    const u32 = cachedU32!;
    let ibase = iptr >>> 2;
    for (let k = 0; k < isoCount; k++) {
      const iso = isolates![k]!;
      u32[ibase++] = iso.start;
      u32[ibase++] = iso.end;
      u32[ibase++] = iso.direction === 'rtl' ? 1 : 0;
    }
  }

  const paragraphLevel = x.bidi_resolve(n, baseLevel, isoCount, arabicLead ? 1 : 0);
  const lptr = x.bidi_levels_ptr();
  const cptr = x.bidi_classes_ptr();
  refreshViews(x);
  const levels = cachedU8!.slice(lptr, lptr + n);
  const classes = cachedU8!.slice(cptr, cptr + n);
  return { text, paragraphLevel, levels, classes };
}

export function resolveClassesWasm(
  x: BidiWasmExports,
  cls: Uint8Array,
  baseLevel: number,
  arabicLead: boolean,
): { levels: Uint8Array; paragraphLevel: number } {
  const n = cls.length;
  const cptr = x.bidi_classes_in_buf(n);
  refreshViews(x);
  cachedU8!.set(cls, cptr);

  const paragraphLevel = x.bidi_resolve_classes(n, baseLevel, arabicLead ? 1 : 0);
  const lptr = x.bidi_levels_ptr();
  refreshViews(x);
  const levels = cachedU8!.slice(lptr, lptr + n);
  return { levels, paragraphLevel };
}

export function lineLevelsWasm(
  x: BidiWasmExports,
  par: BidiParagraph,
  start: number,
  end: number,
): Uint8Array {
  const len = end - start;
  if (len <= 0) return new Uint8Array(0);
  const lptr = x.bidi_levels_in_buf(len);
  const cptr = x.bidi_classes_in_buf(len);
  refreshViews(x);
  cachedU8!.set(par.levels.subarray(start, end), lptr);
  cachedU8!.set(par.classes.subarray(start, end), cptr);
  const outLen = x.bidi_line_levels(par.paragraphLevel, 0, len);
  const optr = x.bidi_line_levels_ptr();
  refreshViews(x);
  return cachedU8!.slice(optr, optr + outLen);
}

export function visualOrderWasm(
  x: BidiWasmExports,
  levels: ArrayLike<number>,
  start: number,
  end: number,
): number[] {
  const len = end - start;
  if (len <= 0) return [];
  const lptr = x.bidi_levels_in_buf(len);
  refreshViews(x);
  const u8 = cachedU8!;
  for (let i = 0; i < len; i++) u8[lptr + i] = levels[start + i]!;
  const count = x.bidi_visual_order(len, 0, len);
  const optr = x.bidi_order_ptr();
  refreshViews(x);
  const u32 = cachedU32!;
  const base = optr >>> 2;
  const out: number[] = new Array(count);
  for (let i = 0; i < count; i++) out[i] = start + u32[base + i]!;
  return out;
}
