/**
 * Compact Flat-Buffer VDT Codec (`PVDT` v1) for zero-copy Worker / cross-thread
 * transfer (#2408).
 *
 * Encodes any {@link VDTDocument} losslessly into a single transferable
 * `Uint8Array` (`bytes.buffer`) with:
 * - 20-byte `PVDT` frame header + 64-bit FNV-1a integrity checksum verified via
 *   `rust/crates/layout/src/vdt.rs` (`postext-wasm`), with pure-TS fallback.
 * - Deduplicated UTF-8 string table (property keys, font strings, colors, text).
 * - Packed IEEE-754 little-endian `Float64Array` numeric pool (`bbox` fast-path
 *   encodes `{ x, y, width, height }` in 1 opcode byte + 4 sequential f64s).
 * - Delta + zigzag + LEB128 varint pool via Rust `layout_vdt_delta_encode` /
 *   `layout_vdt_delta_decode` for `sourceMap` and dense `i32` integer arrays.
 */

import type { VDTDocument } from './document.js';
import {
  vdtDeltaDecodeI32Wasm,
  vdtDeltaEncodeI32Wasm,
  vdtHash64Wasm,
  vdtVerifyFrameWasm,
} from '../pipeline/build/wasmLayout.js';

const MAGIC0 = 0x50; // 'P'
const MAGIC1 = 0x56; // 'V'
const MAGIC2 = 0x44; // 'D'
const MAGIC3 = 0x54; // 'T'
const VERSION = 1;
const FLAG_CHECKSUM = 1;
const HEADER_LEN = 20;

const TAG_NULL = 0x00;
const TAG_UNDEFINED = 0x01;
const TAG_FALSE = 0x02;
const TAG_TRUE = 0x03;
const TAG_SMALL_INT = 0x04;
const TAG_F64 = 0x05;
const TAG_STRING = 0x06;
const TAG_ARRAY = 0x07;
const TAG_INT_ARRAY = 0x08;
const TAG_OBJECT = 0x09;
const TAG_BBOX = 0x0a;
const TAG_UINT8ARRAY = 0x0b;

const textEncoder = new TextEncoder();
// Each string is a field, not a document with an optional encoding marker.
const textDecoder = new TextDecoder('utf-8', { ignoreBOM: true });

/** Pure-TS 64-bit FNV-1a (16-bit limbs, ES2017-safe, no BigInt literals) matching `rust/crates/layout/src/vdt.rs::vdt_fnv1a64`. */
function fnv1a64Ts(bytes: Uint8Array, offset: number, len: number): [number, number] {
  // 0xcbf29ce484222325 split into 4 × 16-bit limbs (little-endian).
  let h0 = 0x2325;
  let h1 = 0x8422;
  let h2 = 0x9ce4;
  let h3 = 0xcbf2;
  const end = offset + len;
  for (let i = offset; i < end; i++) {
    h0 ^= bytes[i]!;
    // Multiply by 0x00000100_000001b3 = 0x1b3 + (1 << 40).
    const n0 = h0 * 0x1b3;
    const n1 = h1 * 0x1b3 + (n0 >>> 16);
    const n2 = h2 * 0x1b3 + (n1 >>> 16) + ((h0 & 0xff) << 8);
    const n3 = h3 * 0x1b3 + (n2 >>> 16) + (h0 >>> 8) + ((h1 & 0xff) << 8);
    h0 = n0 & 0xffff;
    h1 = n1 & 0xffff;
    h2 = n2 & 0xffff;
    h3 = n3 & 0xffff;
  }
  return [((h1 << 16) | h0) >>> 0, ((h3 << 16) | h2) >>> 0];
}

function hash64(bytes: Uint8Array, offset: number, len: number): [number, number] {
  return vdtHash64Wasm(bytes, offset, len) ?? fnv1a64Ts(bytes, offset, len);
}

/** Pure-TS delta + zigzag + LEB128 fallback matching `vdt_delta_encode_i32`. */
function deltaEncodeTs(values: readonly number[]): Uint8Array {
  const out = new Uint8Array(values.length * 5 + 8);
  let pos = 0;
  let prev = 0;
  for (let i = 0; i < values.length; i++) {
    const v = values[i]! | 0;
    const delta = (v - prev) | 0;
    prev = v;
    let z = ((delta << 1) ^ (delta >> 31)) >>> 0;
    while (z >= 0x80) {
      out[pos++] = (z & 0x7f) | 0x80;
      z >>>= 7;
    }
    out[pos++] = z;
  }
  return out.subarray(0, pos);
}

/** Pure-TS delta + zigzag + LEB128 decoder matching `vdt_delta_decode_i32`. */
function deltaDecodeTs(bytes: Uint8Array, count: number): number[] {
  const out = new Array<number>(count);
  let pos = 0;
  let prev = 0;
  for (let i = 0; i < count; i++) {
    let z = 0;
    let shift = 0;
    for (;;) {
      if (pos >= bytes.length || shift >= 35) throw new Error('compact VDT: truncated delta int stream');
      const b = bytes[pos++]!;
      z |= (b & 0x7f) << shift;
      if ((b & 0x80) === 0) break;
      shift += 7;
    }
    const delta = (z >>> 1) ^ -(z & 1);
    prev = (prev + delta) | 0;
    out[i] = prev;
  }
  return out;
}

class ByteWriter {
  buf: Uint8Array;
  pos = 0;
  constructor(initial = 4096) {
    this.buf = new Uint8Array(initial);
  }
  private ensure(extra: number): void {
    const need = this.pos + extra;
    if (need <= this.buf.length) return;
    let cap = this.buf.length;
    while (cap < need) cap *= 2;
    const next = new Uint8Array(cap);
    next.set(this.buf.subarray(0, this.pos));
    this.buf = next;
  }
  u8(v: number): void {
    this.ensure(1);
    this.buf[this.pos++] = v;
  }
  varuint(v: number): void {
    this.ensure(5);
    let x = v >>> 0;
    while (x >= 0x80) {
      this.buf[this.pos++] = (x & 0x7f) | 0x80;
      x >>>= 7;
    }
    this.buf[this.pos++] = x;
  }
  varsint(v: number): void {
    this.varuint(((v << 1) ^ (v >> 31)) >>> 0);
  }
  bytes(src: Uint8Array): void {
    this.ensure(src.length);
    this.buf.set(src, this.pos);
    this.pos += src.length;
  }
  view(): Uint8Array {
    return this.buf.subarray(0, this.pos);
  }
}

function isBBoxObject(v: Record<string, unknown>, keys: string[]): boolean {
  if (keys.length !== 4) return false;
  return (
    keys[0] === 'x' && keys[1] === 'y' && keys[2] === 'width' && keys[3] === 'height'
    && typeof v.x === 'number' && typeof v.y === 'number'
    && typeof v.width === 'number' && typeof v.height === 'number'
  );
}

function isDenseI32Array(arr: readonly unknown[]): boolean {
  const n = arr.length;
  if (n < 4) return false;
  for (let i = 0; i < n; i++) {
    const x = arr[i];
    if (typeof x !== 'number' || (x | 0) !== x || Object.is(x, -0)) return false;
  }
  return true;
}

/** Header metadata returned by {@link inspectCompactVdt}. */
export interface CompactVdtInfo {
  version: number;
  byteLength: number;
  stringCount: number;
  f64Count: number;
  deltaIntCount: number;
  valid: boolean;
}

/**
 * Encodes a {@link VDTDocument} into a compact, self-contained `PVDT` v1 binary
 * buffer backed by its own transferable `ArrayBuffer`.
 */
export function encodeCompactVdt(doc: VDTDocument): Uint8Array<ArrayBuffer> {
  const strings: string[] = [];
  const stringMap = new Map<string, number>();
  const f64s: number[] = [];
  const deltaInts: number[] = [];
  const tree = new ByteWriter(8192);

  const intern = (s: string): number => {
    let id = stringMap.get(s);
    if (id === undefined) {
      id = strings.length;
      strings.push(s);
      stringMap.set(s, id);
    }
    return id;
  };

  const writeValue = (val: unknown): void => {
    if (val === null) { tree.u8(TAG_NULL); return; }
    if (val === undefined) { tree.u8(TAG_UNDEFINED); return; }
    const t = typeof val;
    if (t === 'boolean') { tree.u8(val ? TAG_TRUE : TAG_FALSE); return; }
    if (t === 'number') {
      const n = val as number;
      if ((n | 0) === n && n >= -1073741824 && n <= 1073741823 && !Object.is(n, -0)) {
        tree.u8(TAG_SMALL_INT);
        tree.varsint(n);
      } else {
        tree.u8(TAG_F64);
        f64s.push(n);
      }
      return;
    }
    if (t === 'string') {
      tree.u8(TAG_STRING);
      tree.varuint(intern(val as string));
      return;
    }
    if (val instanceof Uint8Array) {
      tree.u8(TAG_UINT8ARRAY);
      tree.varuint(val.byteLength);
      tree.bytes(val);
      return;
    }
    if (Array.isArray(val)) {
      if (isDenseI32Array(val)) {
        tree.u8(TAG_INT_ARRAY);
        tree.varuint(val.length);
        for (let i = 0; i < val.length; i++) deltaInts.push(val[i] as number);
      } else {
        tree.u8(TAG_ARRAY);
        tree.varuint(val.length);
        for (let i = 0; i < val.length; i++) writeValue(val[i]);
      }
      return;
    }
    if (t === 'object') {
      const obj = val as Record<string, unknown>;
      const keys = Object.keys(obj);
      if (isBBoxObject(obj, keys)) {
        tree.u8(TAG_BBOX);
        f64s.push(obj.x as number, obj.y as number, obj.width as number, obj.height as number);
        return;
      }
      tree.u8(TAG_OBJECT);
      tree.varuint(keys.length);
      for (let i = 0; i < keys.length; i++) {
        const k = keys[i]!;
        tree.varuint(intern(k));
        writeValue(obj[k]);
      }
      return;
    }
    tree.u8(TAG_UNDEFINED);
  };

  writeValue(doc);

  // Encode deduplicated string table.
  const strWriter = new ByteWriter(Math.max(1024, strings.length * 16));
  for (let i = 0; i < strings.length; i++) {
    const encoded = textEncoder.encode(strings[i]!);
    strWriter.varuint(encoded.byteLength);
    strWriter.bytes(encoded);
  }
  const strBytes = strWriter.view();

  // Encode dense i32 pool (sourceMaps, etc.) via Rust delta+zigzag+LEB128.
  const deltaBytes = deltaInts.length > 0
    ? (vdtDeltaEncodeI32Wasm(deltaInts) ?? deltaEncodeTs(deltaInts))
    : new Uint8Array(0);

  const treeBytes = tree.view();
  const f64ByteLen = f64s.length * 8;
  // Section directory: 5 × u32 (stringCount, strByteLen, f64Count, deltaIntCount, deltaByteLen).
  const dirLen = 20;
  const payloadLen = dirLen + strBytes.byteLength + f64ByteLen + deltaBytes.byteLength + treeBytes.byteLength;
  const totalLen = HEADER_LEN + payloadLen;

  const outBuf = new ArrayBuffer(totalLen);
  const out = new Uint8Array(outBuf);
  const view = new DataView(outBuf);

  // Header
  out[0] = MAGIC0;
  out[1] = MAGIC1;
  out[2] = MAGIC2;
  out[3] = MAGIC3;
  view.setUint16(4, VERSION, true);
  view.setUint16(6, FLAG_CHECKSUM, true);
  // Checksum filled after body is written.
  view.setUint32(16, payloadLen, true);

  // Section directory
  let off = HEADER_LEN;
  view.setUint32(off, strings.length, true); off += 4;
  view.setUint32(off, strBytes.byteLength, true); off += 4;
  view.setUint32(off, f64s.length, true); off += 4;
  view.setUint32(off, deltaInts.length, true); off += 4;
  view.setUint32(off, deltaBytes.byteLength, true); off += 4;

  // Section 1: strings
  out.set(strBytes, off);
  off += strBytes.byteLength;

  // Section 2: f64 pool (little-endian IEEE-754)
  for (let i = 0; i < f64s.length; i++) {
    view.setFloat64(off, f64s[i]!, true);
    off += 8;
  }

  // Section 3: delta-encoded i32 pool
  if (deltaBytes.byteLength > 0) {
    out.set(deltaBytes, off);
    off += deltaBytes.byteLength;
  }

  // Section 4: binary tree stream
  out.set(treeBytes, off);

  // Compute 64-bit FNV-1a checksum over [16..] in Rust WASM (or TS fallback).
  const [lo, hi] = hash64(out, 16, totalLen - 16);
  view.setUint32(8, lo, true);
  view.setUint32(12, hi, true);
  return out;
}

/** Validates a `PVDT` frame header and checksum without decoding the document. */
export function verifyCompactVdt(bytes: Uint8Array): boolean {
  const wasmResult = vdtVerifyFrameWasm(bytes);
  if (wasmResult !== null) return wasmResult;
  if (bytes.byteLength < HEADER_LEN) return false;
  if (bytes[0] !== MAGIC0 || bytes[1] !== MAGIC1 || bytes[2] !== MAGIC2 || bytes[3] !== MAGIC3) return false;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (view.getUint16(4, true) !== VERSION) return false;
  const flags = view.getUint16(6, true);
  const payloadLen = view.getUint32(16, true);
  if (HEADER_LEN + payloadLen !== bytes.byteLength) return false;
  if ((flags & FLAG_CHECKSUM) !== 0) {
    const [lo, hi] = fnv1a64Ts(bytes, 16, bytes.byteLength - 16);
    if (view.getUint32(8, true) !== lo || view.getUint32(12, true) !== hi) return false;
  }
  return true;
}

/** Reads header & section statistics from an encoded `PVDT` buffer. */
export function inspectCompactVdt(bytes: Uint8Array): CompactVdtInfo {
  const valid = verifyCompactVdt(bytes);
  if (bytes.byteLength < HEADER_LEN + 20) {
    return { version: 0, byteLength: bytes.byteLength, stringCount: 0, f64Count: 0, deltaIntCount: 0, valid: false };
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return {
    version: view.getUint16(4, true),
    byteLength: bytes.byteLength,
    stringCount: view.getUint32(HEADER_LEN, true),
    f64Count: view.getUint32(HEADER_LEN + 8, true),
    deltaIntCount: view.getUint32(HEADER_LEN + 12, true),
    valid,
  };
}

/**
 * Decodes a `PVDT` v1 binary buffer back into a 100% lossless {@link VDTDocument}.
 * Throws if the header, version, length, or FNV-1a64 integrity checksum is invalid.
 */
export function decodeCompactVdt(bytes: Uint8Array): VDTDocument {
  return decodeCompactValue(bytes) as VDTDocument;
}

/** Decode the PVDT v1 value of a session page, block or extension.
 * A value can be any wire type. Check its shape before using it. */
export function decodeCompactValue(bytes: Uint8Array): unknown {
  return projectValue(bytes);
}

/** Restore host file IDs while reading a staged project, without walking
 *  the entire decoded tree again or replacing matching prose. */
export function projectValue(bytes: Uint8Array, originals?: ReadonlyMap<string, string>): unknown {
  if (!verifyCompactVdt(bytes)) {
    throw new Error('compact VDT: invalid PVDT frame or checksum mismatch');
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let off = HEADER_LEN;
  const stringCount = view.getUint32(off, true); off += 4;
  const strByteLen = view.getUint32(off, true); off += 4;
  const f64Count = view.getUint32(off, true); off += 4;
  const deltaIntCount = view.getUint32(off, true); off += 4;
  const deltaByteLen = view.getUint32(off, true); off += 4;

  // Section 1: decode string table
  const strings = new Array<string>(stringCount);
  const strEnd = off + strByteLen;
  let sp = off;
  for (let i = 0; i < stringCount; i++) {
    let len = 0;
    let shift = 0;
    for (;;) {
      const b = bytes[sp++]!;
      len |= (b & 0x7f) << shift;
      if ((b & 0x80) === 0) break;
      shift += 7;
    }
    strings[i] = textDecoder.decode(bytes.subarray(sp, sp + len));
    sp += len;
  }
  off = strEnd;

  // Section 2: f64 pool
  const f64Start = off;
  off += f64Count * 8;
  let f64Cursor = 0;
  const nextF64 = (): number => {
    const v = view.getFloat64(f64Start + f64Cursor * 8, true);
    f64Cursor++;
    return v;
  };

  // Section 3: delta-decoded i32 pool (via Rust WASM or TS fallback)
  let deltaPool: number[] = [];
  if (deltaIntCount > 0) {
    const slice = bytes.subarray(off, off + deltaByteLen);
    const decoded = vdtDeltaDecodeI32Wasm(slice, deltaIntCount) ?? deltaDecodeTs(slice, deltaIntCount);
    deltaPool = decoded;
  }
  off += deltaByteLen;
  let deltaCursor = 0;

  // Section 4: decode tree stream
  let tp = off;
  const readVaruint = (): number => {
    let x = 0;
    let shift = 0;
    for (;;) {
      const b = bytes[tp++]!;
      x |= (b & 0x7f) << shift;
      if ((b & 0x80) === 0) break;
      shift += 7;
    }
    return x >>> 0;
  };
  const readVarsint = (): number => {
    const z = readVaruint();
    return (z >>> 1) ^ -(z & 1);
  };

  const readValue = (): unknown => {
    const tag = bytes[tp++]!;
    switch (tag) {
      case TAG_NULL: return null;
      case TAG_UNDEFINED: return undefined;
      case TAG_FALSE: return false;
      case TAG_TRUE: return true;
      case TAG_SMALL_INT: return readVarsint();
      case TAG_F64: return nextF64();
      case TAG_STRING: return strings[readVaruint()]!;
      case TAG_ARRAY: {
        const n = readVaruint();
        const arr = new Array<unknown>(n);
        for (let i = 0; i < n; i++) arr[i] = readValue();
        return arr;
      }
      case TAG_INT_ARRAY: {
        const n = readVaruint();
        const arr = new Array<number>(n);
        for (let i = 0; i < n; i++) arr[i] = deltaPool[deltaCursor++]!;
        return arr;
      }
      case TAG_BBOX: {
        return { x: nextF64(), y: nextF64(), width: nextF64(), height: nextF64() };
      }
      case TAG_OBJECT: {
        const n = readVaruint();
        const obj: Record<string, unknown> = {};
        for (let i = 0; i < n; i++) {
          const k = strings[readVaruint()]!;
          const value = readValue();
          if (k === '__proto__') {
            Object.defineProperty(obj, k, { value, enumerable: true, writable: true, configurable: true });
          } else if (originals && (k === 'fileId' || k === 'printFileId' || k === 'pdfFileId') && typeof value === 'string') {
            obj[k] = originals.get(value) ?? value;
          } else {
            obj[k] = value;
          }
        }
        return obj;
      }
      case TAG_UINT8ARRAY: {
        const n = readVaruint();
        // Node Buffer.slice aliases the input. Always return a plain, owned field.
        const copy = new Uint8Array(bytes.subarray(tp, tp + n));
        tp += n;
        return copy;
      }
      default:
        throw new Error(`compact VDT: unknown tag 0x${tag.toString(16)}`);
    }
  };

  return readValue();
}
