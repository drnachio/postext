/**
 * TypeScript bridge to the Rust `postext-layout` kernels inside `postext-wasm`
 * (`rust/crates/layout`, #2408).
 *
 * Uses cached whole-memory TypedArray views so steady-state calls allocate zero
 * bridge views and fall back gracefully to pure TypeScript when WebAssembly is
 * not yet ready.
 */

import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import type { VDTLine } from '../../vdt.js';
import type { OrphanWidowConfig } from '../blocks/orphanWidow.js';

interface LayoutWasmExports {
  memory: WebAssembly.Memory;
  layout_note_rows?(available: number, keep: number, before: number, leading: number, remaining: number): number;
  layout_choose_split(
    totalLines: number,
    spaceRemaining: number,
    flags: number,
    orphanMin: number,
    orphanPenalty: number,
    widowMin: number,
    widowPenalty: number,
    slackWeight: number,
  ): number;
  layout_flow_blocks_u32_buf(blockCount: number): number;
  layout_flow_blocks_f64_buf(blockCount: number): number;
  layout_paginate_flow(
    blockCount: number,
    colHeight: number,
    baselineGrid: number,
    bodyLineHeight: number,
    colsPerPage: number,
    pageIndex: number,
    colIndex: number,
    usedHeight: number,
    pendingSpacing: number,
    blocksInCol: number,
    trailingHeadings: number,
    regainsUnder: number,
  ): number;
  layout_flow_blocks_consumed(): number;
  layout_flow_slices_u32_ptr(): number;
  layout_flow_slices_f64_ptr(): number;
  layout_flow_cursor_u32_ptr(): number;
  layout_flow_cursor_f64_ptr(): number;
  layout_balance_buf(count: number): number;
  layout_balance_height(count: number, numCols: number, baselineGrid: number, maxHeight: number): number;
  layout_orient_counts_buf(lineCount: number): number;
  layout_orient_in_offsets_buf(lineCount: number): number;
  layout_orient_in_lens_buf(lineCount: number): number;
  layout_orient_in_data_buf(totalIn: number): number;
  layout_orient_mirrored(lineCount: number): number;
  layout_orient_out_status_ptr(): number;
  layout_orient_out_offsets_ptr(): number;
  layout_orient_out_lens_ptr(): number;
  layout_orient_out_data_ptr(): number;
  layout_vdt_bytes_buf(byteLen: number): number;
  layout_vdt_hash64(offset: number, len: number): number;
  layout_vdt_hash64_hi(): number;
  layout_vdt_verify_frame(byteLen: number): number;
  layout_vdt_i32_buf(count: number): number;
  layout_vdt_delta_encode(count: number): number;
  layout_vdt_delta_decode(byteLen: number, count: number): number;
  layout_vdt_out_bytes_ptr(): number;
  layout_vdt_out_i32_ptr(): number;
}

export const BLK_FLAG_CAN_SPLIT = 1 << 0;
export const BLK_FLAG_AVOID_WIDOWS = 1 << 1;
export const BLK_FLAG_AVOID_ORPHANS = 1 << 2;
export const BLK_FLAG_IS_HEADING = 1 << 3;
export const BLK_FLAG_KEEP_WITH_NEXT = 1 << 4;
export const BLK_FLAG_SNAP_TO_GRID = 1 << 5;
export const BLK_FLAG_SNAP_TOP_TO_GRID = 1 << 6;
export const BLK_FLAG_REGAIN_GRID = 1 << 7;
export const BLK_FLAG_NEXT_IS_HEADING = 1 << 8;
export const BLK_FLAG_HAS_NEXT = 1 << 9;
export const BLK_FLAG_NEXT_SNAPS_TOP = 1 << 10;
export const BLK_FLAG_KEEP_WITH_NEXT_RULES = 1 << 11;
export const BLK_FLAG_COLLAPSE_TOP_MARGIN = 1 << 12;
export const BLK_FLAG_HOST_FALLBACK = 1 << 13;

export const BLOCK_U32_STRIDE = 6;
export const BLOCK_F64_STRIDE = 6;
export const SLICE_U32_STRIDE = 7;
export const SLICE_F64_STRIDE = 4;

export const SLICE_FLAG_WHOLE = 1 << 0;
export const SLICE_FLAG_SNAPPED = 1 << 1;
export const SLICE_FLAG_FIRST_IN_COL = 1 << 2;
export const SLICE_FLAG_FORCE_EMPTY_COL = 1 << 3;

let heapBuf: ArrayBuffer | null = null;
let heapU8!: Uint8Array;
let heapI32!: Int32Array;
let heapU32!: Uint32Array;
let heapF64!: Float64Array;

function syncViews(exp: LayoutWasmExports): void {
  const buf = exp.memory.buffer;
  if (buf === heapBuf) return;
  heapBuf = buf;
  heapU8 = new Uint8Array(buf);
  heapI32 = new Int32Array(buf);
  heapU32 = new Uint32Array(buf);
  heapF64 = new Float64Array(buf);
}

/** Whole definition lines in a frame. Older add-ons and hosts which have
 * not loaded the layout kernel can still build documents synchronously. */
export function noteRowsWasm(available: number, keep: number, before: number, leading: number, remaining: number): number | undefined {
  return getLayoutExports()?.layout_note_rows?.(available, keep, before, leading, remaining);
}

function getLayoutExports(): LayoutWasmExports | null {
  const inst = readyWasmInstance();
  if (!inst) return null;
  const exp = inst.exports as Partial<LayoutWasmExports>;
  return typeof exp.layout_paginate_flow === 'function' ? (exp as LayoutWasmExports) : null;
}

/** Single-block orphan/widow split decision in Rust, or `-1` when WASM is not ready. */
export function chooseParagraphSplitWasm(
  totalLines: number,
  spaceRemaining: number,
  cfg: OrphanWidowConfig,
): number {
  const exp = getLayoutExports();
  if (!exp) return -1;
  const flags = (cfg.avoidOrphans ? 1 : 0) | (cfg.avoidWidows ? 2 : 0);
  return exp.layout_choose_split(
    totalLines,
    spaceRemaining,
    flags,
    cfg.orphanMinLines,
    cfg.orphanPenalty,
    cfg.widowMinLines,
    cfg.widowPenalty,
    cfg.slackWeight,
  );
}

export interface WasmFlowRunInput {
  blockCount: number;
  blocksU32: Uint32Array;
  blocksF64: Float64Array;
  colHeight: number;
  baselineGrid: number;
  bodyLineHeight: number;
  colsPerPage: number;
  pageIndex: number;
  colIndex: number;
  usedHeight: number;
  pendingSpacing: number;
  blocksInCol: number;
  trailingHeadings: number;
  regainsUnder: boolean;
}

export interface WasmFlowRunResult {
  sliceCount: number;
  blocksConsumed: number;
  slicesU32: Uint32Array;
  slicesF64: Float64Array;
  cursor: {
    pageIndex: number;
    colIndex: number;
    usedHeight: number;
    pendingSpacing: number;
    blocksInCol: number;
    trailingHeadings: number;
    regainsUnder: boolean;
  };
}

/** Runs `postext-layout`'s batch flow pagination kernel over a contiguous run
 *  of standard flow blocks. Returns `null` when WASM is unavailable. */
export function paginateFlowRunWasm(input: WasmFlowRunInput): WasmFlowRunResult | null {
  const exp = getLayoutExports();
  if (!exp) return null;
  const n = input.blockCount;
  const u32Ptr = exp.layout_flow_blocks_u32_buf(n);
  const f64Ptr = exp.layout_flow_blocks_f64_buf(n);
  syncViews(exp);
  heapU32.set(input.blocksU32.subarray(0, n * BLOCK_U32_STRIDE), u32Ptr >>> 2);
  heapF64.set(input.blocksF64.subarray(0, n * BLOCK_F64_STRIDE), f64Ptr >>> 3);

  const sliceCount = exp.layout_paginate_flow(
    n,
    input.colHeight,
    input.baselineGrid,
    input.bodyLineHeight,
    input.colsPerPage,
    input.pageIndex,
    input.colIndex,
    input.usedHeight,
    input.pendingSpacing,
    input.blocksInCol,
    input.trailingHeadings,
    input.regainsUnder ? 1 : 0,
  );
  syncViews(exp);

  const su = exp.layout_flow_slices_u32_ptr() >>> 2;
  const sf = exp.layout_flow_slices_f64_ptr() >>> 3;
  const cu = exp.layout_flow_cursor_u32_ptr() >>> 2;
  const cf = exp.layout_flow_cursor_f64_ptr() >>> 3;

  return {
    sliceCount,
    blocksConsumed: exp.layout_flow_blocks_consumed(),
    slicesU32: heapU32.subarray(su, su + sliceCount * SLICE_U32_STRIDE),
    slicesF64: heapF64.subarray(sf, sf + sliceCount * SLICE_F64_STRIDE),
    cursor: {
      pageIndex: heapU32[cu]!,
      colIndex: heapU32[cu + 1]!,
      blocksInCol: heapU32[cu + 2]!,
      trailingHeadings: heapU32[cu + 3]!,
      regainsUnder: heapU32[cu + 4]! !== 0,
      usedHeight: heapF64[cf]!,
      pendingSpacing: heapF64[cf + 1]!,
    },
  };
}

/** Multi-column balancing height search in Rust, or `-1` when WASM is unavailable. */
export function balanceColumnHeightWasm(
  itemHeights: readonly number[],
  numCols: number,
  baselineGrid: number,
  maxHeight: number,
): number {
  const exp = getLayoutExports();
  if (!exp) return -1;
  const n = itemHeights.length;
  const ptr = exp.layout_balance_buf(n);
  syncViews(exp);
  const base = ptr >>> 3;
  for (let i = 0; i < n; i++) heapF64[base + i] = itemHeights[i]!;
  return exp.layout_balance_height(n, numCols, baselineGrid, maxHeight);
}

/** Batch-orients `line.order` in place for a flat list of multi-segment lines
 *  on mirrored (RTL) pages via Rust `orient_mirrored_orders`.
 *  Returns `true` if handled in WASM, `false` if WASM is not ready. */
export function orientMirroredLinesBatchWasm(lines: readonly VDTLine[]): boolean {
  const count = lines.length;
  if (count === 0) return true;
  const exp = getLayoutExports();
  if (!exp) return false;

  let totalIn = 0;
  for (let i = 0; i < count; i++) {
    const ord = lines[i]!.order;
    if (ord) totalIn += ord.length;
  }

  const cPtr = exp.layout_orient_counts_buf(count);
  const offPtr = exp.layout_orient_in_offsets_buf(count);
  const lenPtr = exp.layout_orient_in_lens_buf(count);
  const dataPtr = exp.layout_orient_in_data_buf(totalIn);
  syncViews(exp);

  const cBase = cPtr >>> 2;
  const oBase = offPtr >>> 2;
  const lBase = lenPtr >>> 2;
  const dBase = dataPtr >>> 2;

  let cursor = 0;
  for (let i = 0; i < count; i++) {
    const line = lines[i]!;
    heapU32[cBase + i] = line.segments ? line.segments.length : 0;
    const ord = line.order;
    if (ord && ord.length > 0) {
      heapU32[oBase + i] = cursor;
      heapU32[lBase + i] = ord.length;
      for (let k = 0; k < ord.length; k++) heapU32[dBase + cursor++] = ord[k]!;
    } else {
      heapU32[oBase + i] = 0;
      heapU32[lBase + i] = 0;
    }
  }

  exp.layout_orient_mirrored(count);
  syncViews(exp);

  const stBase = exp.layout_orient_out_status_ptr() >>> 2;
  const outOffBase = exp.layout_orient_out_offsets_ptr() >>> 2;
  const outLenBase = exp.layout_orient_out_lens_ptr() >>> 2;
  const outDataBase = exp.layout_orient_out_data_ptr() >>> 2;

  for (let i = 0; i < count; i++) {
    const st = heapU32[stBase + i]!;
    if (st === 1) {
      lines[i]!.order = undefined;
    } else if (st === 2) {
      const off = heapU32[outOffBase + i]!;
      const len = heapU32[outLenBase + i]!;
      const arr = new Array<number>(len);
      for (let k = 0; k < len; k++) arr[k] = heapU32[outDataBase + off + k]!;
      lines[i]!.order = arr;
    }
  }
  return true;
}

/** Computes 64-bit FNV-1a checksum `(lo, hi)` over `bytes[offset..offset+len]`
 *  via Rust WASM, or `null` when WASM is unavailable. */
export function vdtHash64Wasm(bytes: Uint8Array, offset = 0, len = bytes.length - offset): [number, number] | null {
  const exp = getLayoutExports();
  if (!exp) return null;
  const ptr = exp.layout_vdt_bytes_buf(len);
  syncViews(exp);
  heapU8.set(offset === 0 && len === bytes.length ? bytes : bytes.subarray(offset, offset + len), ptr);
  const lo = exp.layout_vdt_hash64(0, len) >>> 0;
  const hi = exp.layout_vdt_hash64_hi() >>> 0;
  return [lo, hi];
}

/** Validates a `PVDT` binary frame header and FNV-1a64 checksum in Rust WASM.
 *  Returns `null` if WASM is unavailable. */
export function vdtVerifyFrameWasm(frame: Uint8Array): boolean | null {
  const exp = getLayoutExports();
  if (!exp) return null;
  const ptr = exp.layout_vdt_bytes_buf(frame.length);
  syncViews(exp);
  heapU8.set(frame, ptr);
  return exp.layout_vdt_verify_frame(frame.length) !== 0;
}

/** Delta + zigzag + LEB128 encodes an integer array in Rust WASM, returning a
 *  fresh `Uint8Array` copy (or `null` when WASM is unavailable). */
export function vdtDeltaEncodeI32Wasm(values: readonly number[]): Uint8Array | null {
  const exp = getLayoutExports();
  if (!exp) return null;
  const n = values.length;
  const ptr = exp.layout_vdt_i32_buf(n);
  syncViews(exp);
  const base = ptr >>> 2;
  for (let i = 0; i < n; i++) heapI32[base + i] = values[i]! | 0;
  const outLen = exp.layout_vdt_delta_encode(n);
  syncViews(exp);
  const outPtr = exp.layout_vdt_out_bytes_ptr();
  return heapU8.slice(outPtr, outPtr + outLen);
}

/** Delta + zigzag + LEB128 decodes `count` integers from `encoded` in Rust WASM,
 *  or returns `null` if WASM is unavailable or decoding fails. */
export function vdtDeltaDecodeI32Wasm(encoded: Uint8Array, count: number): number[] | null {
  const exp = getLayoutExports();
  if (!exp) return null;
  const ptr = exp.layout_vdt_bytes_buf(encoded.length);
  syncViews(exp);
  heapU8.set(encoded, ptr);
  if (exp.layout_vdt_delta_decode(encoded.length, count) === 0) return null;
  syncViews(exp);
  const outBase = exp.layout_vdt_out_i32_ptr() >>> 2;
  const out = new Array<number>(count);
  for (let i = 0; i < count; i++) out[i] = heapI32[outBase + i]!;
  return out;
}
