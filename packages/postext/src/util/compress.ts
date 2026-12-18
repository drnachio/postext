/**
 * Compression and PKZIP codec backed by the Rust engine (`rust/crates/compress`
 * inside `postext-wasm`), with a zero-dependency pure-JS fallback when
 * WebAssembly is not yet compiled synchronously (e.g. a browser main thread
 * before `initLineBreaker()` resolves, or a strict CSP environment) (#2404).
 */

import { readyWasmInstance } from '../knuthPlass/wasm/engine.js';
import { InflateLimitError, inflateRaw, inflateRawWithConsumed } from './inflateRaw.js';

export { InflateLimitError } from './inflateRaw.js';

/** Options accepted by `deflateSync` and `zlibSync`. */
export interface DeflateOptions {
  level?: number;
}

/** Per-entry or archive-wide options accepted by `zipSync`. */
export interface ZipEntryOptions {
  level?: number;
  mtime?: Date | number | string;
}

/** A single file entry inside a {@link Zippable} tree. */
export type ZippableFile = Uint8Array | [Uint8Array, ZipEntryOptions];

/** Recursive directory/file map accepted by `zipSync`. */
export interface Zippable {
  [path: string]: ZippableFile | Zippable;
}

/** Flat map of archive paths to decompressed byte payloads returned by `unzipSync`. */
export type Unzipped = Record<string, Uint8Array>;

interface CompressWasmExports {
  memory: WebAssembly.Memory;
  cmp_in_buf(len: number): number;
  cmp_out_ptr(): number;
  cmp_out_len(): number;
  cmp_last_err(): number;
  cmp_inflate_raw(inLen: number, maxOut: number): number;
  cmp_deflate_raw(inLen: number, level: number): number;
  cmp_unzlib(inLen: number, maxOut: number): number;
  cmp_zlib(inLen: number, level: number): number;
  cmp_zip(inLen: number): number;
  cmp_unzip(inLen: number, maxOut: number): number;
}

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: CompressWasmExports | null = null;

function wasmCompress(): CompressWasmExports | null {
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInstance) {
    cachedInstance = inst;
    const exp = inst.exports as Partial<CompressWasmExports>;
    cachedExports = typeof exp.cmp_inflate_raw === 'function' ? (exp as CompressWasmExports) : null;
  }
  return cachedExports;
}

const ERR_MESSAGES: Record<number, string> = {
  1: 'Invalid zlib header',
  2: 'Corrupt deflate stream',
  3: 'Output limit exceeded',
  4: 'Checksum mismatch',
  5: 'Invalid zip archive',
  6: 'Unsupported zip compression method',
};

function throwWasmError(code: number): never {
  if (code === 3) throw new InflateLimitError();
  throw new Error(ERR_MESSAGES[code] ?? `Compression error (${code})`);
}

function stageInput(exp: CompressWasmExports, data: Uint8Array): void {
  const ptr = exp.cmp_in_buf(data.length);
  if (data.length > 0) {
    new Uint8Array(exp.memory.buffer, ptr, data.length).set(data);
  }
}

function readOutput(exp: CompressWasmExports): Uint8Array<ArrayBuffer> {
  const len = exp.cmp_out_len();
  if (len === 0) return new Uint8Array(0);
  const ptr = exp.cmp_out_ptr();
  return new Uint8Array(exp.memory.buffer, ptr, len).slice();
}

/** Encodes a JS string as UTF-8 bytes (or Latin-1 bytes when `latin1` is true). */
export function strToU8(str: string, latin1?: boolean): Uint8Array<ArrayBuffer> {
  if (!latin1) return textEncoder.encode(str) as Uint8Array<ArrayBuffer>;
  const out = new Uint8Array(str.length);
  for (let i = 0; i < str.length; i++) out[i] = str.charCodeAt(i) & 0xff;
  return out;
}

/** Decodes UTF-8 bytes (or Latin-1 bytes when `latin1` is true) into a JS string. */
export function strFromU8(dat: Uint8Array, latin1?: boolean): string {
  if (!latin1) return textDecoder.decode(dat);
  const chunks: string[] = [];
  for (let i = 0; i < dat.length; i += 8192) {
    chunks.push(String.fromCharCode(...dat.subarray(i, Math.min(i + 8192, dat.length))));
  }
  return chunks.join('');
}

function clampLevel(level: number | undefined): number {
  if (level === undefined) return 6;
  return Math.max(0, Math.min(9, level | 0));
}

function toDosDateTime(mtime: Date | number | string | undefined): [time: number, date: number] {
  const d = mtime === undefined ? new Date() : mtime instanceof Date ? mtime : new Date(mtime);
  const year = Math.max(1980, Math.min(2099, d.getFullYear()));
  const date = ((year - 1980) << 9) | ((d.getMonth() + 1) << 5) | d.getDate();
  const time = (d.getHours() << 11) | (d.getMinutes() << 5) | (d.getSeconds() >>> 1);
  return [time, date];
}

interface FlatZipEntry {
  name: Uint8Array;
  data: Uint8Array;
  level: number;
  dosTime: number;
  dosDate: number;
}

function flattenZippable(
  node: Zippable,
  prefix: string,
  defaultOpts: ZipEntryOptions,
  out: FlatZipEntry[],
): void {
  for (const [key, value] of Object.entries(node)) {
    const path = prefix ? `${prefix}/${key}` : key;
    if (value instanceof Uint8Array) {
      const [dosTime, dosDate] = toDosDateTime(defaultOpts.mtime);
      out.push({
        name: strToU8(path),
        data: value,
        level: clampLevel(defaultOpts.level),
        dosTime,
        dosDate,
      });
    } else if (Array.isArray(value)) {
      const [bytes, entryOpts] = value;
      const merged: ZipEntryOptions = { ...defaultOpts, ...entryOpts };
      const [dosTime, dosDate] = toDosDateTime(merged.mtime);
      out.push({
        name: strToU8(path),
        data: bytes,
        level: clampLevel(merged.level),
        dosTime,
        dosDate,
      });
    } else if (value && typeof value === 'object') {
      flattenZippable(value, path, defaultOpts, out);
    }
  }
}

// --- Pure-JS fallback helpers (used only if WASM is not yet synchronously available) ---

let crcTable: Uint32Array | null = null;
function crc32Js(data: Uint8Array): number {
  if (!crcTable) {
    crcTable = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      crcTable[n] = c >>> 0;
    }
  }
  let c = 0xffffffff;
  for (let i = 0; i < data.length; i++) c = crcTable[(c ^ data[i]!) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function adler32Js(data: Uint8Array): number {
  let s1 = 1;
  let s2 = 0;
  for (let i = 0; i < data.length; ) {
    const end = Math.min(i + 5552, data.length);
    for (; i < end; i++) {
      s1 += data[i]!;
      s2 += s1;
    }
    s1 %= 65521;
    s2 %= 65521;
  }
  return ((s2 << 16) | s1) >>> 0;
}

function deflateStoredJs(data: Uint8Array): Uint8Array<ArrayBuffer> {
  const blocks = Math.max(1, Math.ceil(data.length / 65535));
  const out = new Uint8Array(data.length + blocks * 5);
  let pos = 0;
  let at = 0;
  for (let b = 0; b < blocks; b++) {
    const len = Math.min(65535, data.length - at);
    const isFinal = b === blocks - 1 ? 1 : 0;
    out[pos++] = isFinal;
    out[pos++] = len & 0xff;
    out[pos++] = len >>> 8;
    const nlen = ~len & 0xffff;
    out[pos++] = nlen & 0xff;
    out[pos++] = nlen >>> 8;
    if (len > 0) {
      out.set(data.subarray(at, at + len), pos);
      pos += len;
      at += len;
    }
  }
  return out;
}

function unzlibJs(data: Uint8Array, maxBytes: number): Uint8Array<ArrayBuffer> {
  if (data.length < 6) throw new Error('Invalid zlib header');
  const cmf = data[0]!;
  const flg = data[1]!;
  if ((cmf & 0x0f) !== 8 || (cmf >>> 4) > 7 || ((cmf << 8) | flg) % 31 !== 0 || (flg & 0x20) !== 0) {
    throw new Error('Invalid zlib header');
  }
  const { out, consumed } = inflateRawWithConsumed(data.subarray(2, data.length - 4), maxBytes);
  const trailer = 2 + consumed;
  if (trailer + 4 > data.length) throw new Error('Corrupt deflate stream');
  const expected =
    ((data[trailer]! << 24) | (data[trailer + 1]! << 16) | (data[trailer + 2]! << 8) | data[trailer + 3]!) >>> 0;
  if (adler32Js(out) !== expected) throw new Error('Checksum mismatch');
  return out;
}

function unzipJs(data: Uint8Array): Unzipped {
  if (data.length < 22) throw new Error('Invalid zip archive');
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  let eocd = -1;
  const minScan = Math.max(0, data.length - 22 - 65535);
  for (let i = data.length - 22; i >= minScan; i--) {
    if (view.getUint32(i, true) === 0x06054b50 && i + 22 + view.getUint16(i + 20, true) === data.length) {
      eocd = i;
      break;
    }
  }
  if (eocd < 0) throw new Error('Invalid zip archive');
  const count = view.getUint16(eocd + 10, true);
  const cdSize = view.getUint32(eocd + 12, true);
  const cdOffset = view.getUint32(eocd + 16, true);
  const cdEnd = cdOffset + cdSize;
  if (cdEnd > eocd) throw new Error('Invalid zip archive');

  const result: Unzipped = {};
  let pos = cdOffset;
  for (let i = 0; i < count; i++) {
    if (pos + 46 > cdEnd || view.getUint32(pos, true) !== 0x02014b50) throw new Error('Invalid zip archive');
    const method = view.getUint16(pos + 10, true);
    const crc = view.getUint32(pos + 16, true);
    const compSize = view.getUint32(pos + 20, true);
    const uncompSize = view.getUint32(pos + 24, true);
    const nameLen = view.getUint16(pos + 28, true);
    const extraLen = view.getUint16(pos + 30, true);
    const commentLen = view.getUint16(pos + 32, true);
    const localOff = view.getUint32(pos + 42, true);
    const name = textDecoder.decode(data.subarray(pos + 46, pos + 46 + nameLen));
    pos += 46 + nameLen + extraLen + commentLen;
    if (localOff + 30 > data.length || view.getUint32(localOff, true) !== 0x04034b50) {
      throw new Error('Invalid zip archive');
    }
    const dataStart = localOff + 30 + view.getUint16(localOff + 26, true) + view.getUint16(localOff + 28, true);
    const comp = data.subarray(dataStart, dataStart + compSize);
    if (comp.length !== compSize) throw new Error('Invalid zip archive');
    const payload = method === 0 ? comp.slice() : method === 8 ? inflateRaw(comp) : (() => {
      throw new Error('Unsupported zip compression method');
    })();
    if (payload.length !== uncompSize || crc32Js(payload) !== crc) throw new Error('Checksum mismatch');
    result[name] = payload;
  }
  return result;
}

function zipJs(entries: FlatZipEntry[]): Uint8Array<ArrayBuffer> {
  let lfhTotal = 0;
  let cdTotal = 0;
  for (const e of entries) {
    lfhTotal += 30 + e.name.length + e.data.length;
    cdTotal += 46 + e.name.length;
  }
  const out = new Uint8Array(lfhTotal + cdTotal + 22);
  const view = new DataView(out.buffer);
  let pos = 0;
  let cdPos = lfhTotal;
  for (const e of entries) {
    const crc = crc32Js(e.data);
    const lfhOff = pos;
    view.setUint32(pos, 0x04034b50, true);
    view.setUint16(pos + 4, 20, true);
    view.setUint16(pos + 6, 0x0800, true);
    view.setUint16(pos + 8, 0, true);
    view.setUint16(pos + 10, e.dosTime, true);
    view.setUint16(pos + 12, e.dosDate, true);
    view.setUint32(pos + 14, crc, true);
    view.setUint32(pos + 18, e.data.length, true);
    view.setUint32(pos + 22, e.data.length, true);
    view.setUint16(pos + 26, e.name.length, true);
    out.set(e.name, pos + 30);
    out.set(e.data, pos + 30 + e.name.length);
    pos += 30 + e.name.length + e.data.length;

    view.setUint32(cdPos, 0x02014b50, true);
    view.setUint16(cdPos + 4, 20, true);
    view.setUint16(cdPos + 6, 20, true);
    view.setUint16(cdPos + 8, 0x0800, true);
    view.setUint16(cdPos + 10, 0, true);
    view.setUint16(cdPos + 12, e.dosTime, true);
    view.setUint16(cdPos + 14, e.dosDate, true);
    view.setUint32(cdPos + 16, crc, true);
    view.setUint32(cdPos + 20, e.data.length, true);
    view.setUint32(cdPos + 24, e.data.length, true);
    view.setUint16(cdPos + 28, e.name.length, true);
    view.setUint32(cdPos + 42, lfhOff, true);
    out.set(e.name, cdPos + 46);
    cdPos += 46 + e.name.length;
  }
  view.setUint32(cdPos, 0x06054b50, true);
  view.setUint16(cdPos + 8, entries.length, true);
  view.setUint16(cdPos + 10, entries.length, true);
  view.setUint32(cdPos + 12, cdTotal, true);
  view.setUint32(cdPos + 16, lfhTotal, true);
  return out;
}

// --- Public API ---

/** Inflates a raw RFC 1951 DEFLATE stream synchronously. */
export function inflateSync(data: Uint8Array): Uint8Array<ArrayBuffer> {
  const exp = wasmCompress();
  if (!exp) return inflateRaw(data);
  stageInput(exp, data);
  if (exp.cmp_inflate_raw(data.length, 0) === 0) throwWasmError(exp.cmp_last_err());
  return readOutput(exp);
}

/** Compresses bytes into a raw RFC 1951 DEFLATE stream synchronously. */
export function deflateSync(data: Uint8Array, opts?: DeflateOptions): Uint8Array<ArrayBuffer> {
  const level = clampLevel(opts?.level);
  const exp = wasmCompress();
  if (!exp) return deflateStoredJs(data);
  stageInput(exp, data);
  exp.cmp_deflate_raw(data.length, level);
  return readOutput(exp);
}

/** Inflates an RFC 1950 zlib stream, throwing {@link InflateLimitError} if output exceeds `maxBytes`. */
export function unzlibBounded(data: Uint8Array, maxBytes: number): Uint8Array<ArrayBuffer> {
  if (maxBytes <= 0) {
    const probe = unzlibBounded(data, 1);
    if (probe.length > 0) throw new InflateLimitError();
    return probe;
  }
  const cap = Math.min(Math.floor(maxBytes), 0x7fffffff);
  const exp = wasmCompress();
  if (!exp) return unzlibJs(data, cap);
  stageInput(exp, data);
  if (exp.cmp_unzlib(data.length, cap) === 0) throwWasmError(exp.cmp_last_err());
  return readOutput(exp);
}

/** Inflates an RFC 1950 zlib stream synchronously. */
export function unzlibSync(data: Uint8Array): Uint8Array<ArrayBuffer> {
  const exp = wasmCompress();
  if (!exp) return unzlibJs(data, 0);
  stageInput(exp, data);
  if (exp.cmp_unzlib(data.length, 0) === 0) throwWasmError(exp.cmp_last_err());
  return readOutput(exp);
}

/** Compresses bytes into an RFC 1950 zlib stream synchronously. */
export function zlibSync(data: Uint8Array, opts?: DeflateOptions): Uint8Array<ArrayBuffer> {
  const level = clampLevel(opts?.level);
  const exp = wasmCompress();
  if (!exp) {
    const raw = deflateStoredJs(data);
    const out = new Uint8Array(2 + raw.length + 4);
    out[0] = 0x78;
    out[1] = 0x01;
    out.set(raw, 2);
    new DataView(out.buffer).setUint32(2 + raw.length, adler32Js(data), false);
    return out;
  }
  stageInput(exp, data);
  exp.cmp_zlib(data.length, level);
  return readOutput(exp);
}

/** Writes a standard PKZIP archive synchronously. */
export function zipSync(data: Zippable, opts: ZipEntryOptions = {}): Uint8Array<ArrayBuffer> {
  const entries: FlatZipEntry[] = [];
  flattenZippable(data, '', opts, entries);

  const exp = wasmCompress();
  if (!exp) return zipJs(entries);

  let manifestLen = 4;
  for (const e of entries) manifestLen += 14 + e.name.length + e.data.length;

  const ptr = exp.cmp_in_buf(manifestLen);
  const mem = new Uint8Array(exp.memory.buffer, ptr, manifestLen);
  const view = new DataView(exp.memory.buffer, ptr, manifestLen);
  view.setUint32(0, entries.length, true);
  let pos = 4;
  for (const e of entries) {
    view.setUint32(pos, e.name.length, true);
    view.setUint32(pos + 4, e.data.length, true);
    mem[pos + 8] = e.level;
    mem[pos + 9] = 0;
    view.setUint16(pos + 10, e.dosTime, true);
    view.setUint16(pos + 12, e.dosDate, true);
    mem.set(e.name, pos + 14);
    mem.set(e.data, pos + 14 + e.name.length);
    pos += 14 + e.name.length + e.data.length;
  }

  if (exp.cmp_zip(manifestLen) === 0) throwWasmError(exp.cmp_last_err());
  return readOutput(exp);
}

/** Reads all entries from a PKZIP archive synchronously. */
export function unzipSync(data: Uint8Array): Unzipped {
  const exp = wasmCompress();
  if (!exp) return unzipJs(data);

  stageInput(exp, data);
  if (exp.cmp_unzip(data.length, 0) === 0) throwWasmError(exp.cmp_last_err());

  const outLen = exp.cmp_out_len();
  const outPtr = exp.cmp_out_ptr();
  const buf = new Uint8Array(exp.memory.buffer, outPtr, outLen);
  const view = new DataView(exp.memory.buffer, outPtr, outLen);
  const count = view.getUint32(0, true);
  const result: Unzipped = {};
  let pos = 4;
  for (let i = 0; i < count; i++) {
    const nameLen = view.getUint32(pos, true);
    const dataLen = view.getUint32(pos + 4, true);
    const nameStart = pos + 8;
    const dataStart = nameStart + nameLen;
    const name = textDecoder.decode(buf.subarray(nameStart, dataStart));
    result[name] = buf.slice(dataStart, dataStart + dataLen);
    pos = dataStart + dataLen;
  }
  return result;
}
