/**
 * TeX/Liang hyphenation engine (#2190): replaces `hypher` with our Rust/WASM
 * flat sorted-edge CSR trie (`rust/crates/hyphen`) over the shared
 * `postext-wasm` instance, with a bit-for-bit identical pure-TypeScript trie
 * fallback when WebAssembly is not yet ready or unavailable.
 */

import { inflateSync } from '../util/compress.js';
import { readyWasmInstance } from '../knuthPlass/wasm/engine.js';

/** Pattern definition for a hyphenation dictionary. */
export interface HyphenationLanguage {
  readonly leftmin: number;
  readonly rightmin: number;
  /** Raw deflate (level 9) + base64 of front-coded (or newline-separated)
   *  UTF-8 TeX patterns, inflated synchronously on first use. */
  readonly compressed?: string;
  /** Legacy length-grouped pattern map (kept for tests and ad-hoc callers). */
  readonly patterns?: Readonly<Record<string, string>>;
  /** Lazy generator producing newline-separated TeX patterns on first use. */
  readonly build?: () => string;
  /** Comma-separated exception words with U+2027 marking valid breaks. */
  readonly exceptions?: string;
}

/** A compiled TeX/Liang hyphenator for one language and limit pair. */
export interface Hyphenator {
  hyphenate(word: string): string[];
  hyphenateText(text: string, minLength?: number): string;
}

/** What `rust/crates/wasm/src/hyphen.rs` exports on the shared WASM instance. */
interface HyphenWasmExports {
  memory: WebAssembly.Memory;
  hy_buf(len: number): number;
  hy_load(ptr: number, len: number): number;
  hy_free(dict: number): void;
  hy_word_buf(len: number): number;
  hy_hyphenate(dict: number, wordLen: number, leftMin: number, rightMin: number): number;
  hy_breaks_ptr(): number;
}

type HyphenTap = (ms: number) => void;

const SOFT_HYPHEN = '\u00AD';
const ZWSP = '\u200B';
const UNDERSCORE = 0x5f;
const SLASH_SPACE_RE = /\s+\/|\/\s+/;

/** Legacy BMP letter-run splitter matching `hypher`'s `hyphenateText`. */
const LEGACY_WORD_RE = /([a-zA-Z0-9_\u0027\u00AD\u00DF-\u00EA\u00EB\u00EC-\u00EF\u00F1-\u00F6\u00F8-\u00FD\u0101\u0103\u0105\u0107\u0109\u010D\u010F\u0111\u0113\u0117\u0119\u011B\u011D\u011F\u0123\u0125\u012B\u012F\u0131\u0135\u0137\u013C\u013E\u0142\u0144\u0146\u0148\u0151\u0153\u0155\u0159\u015B\u015D\u015F\u0161\u0165\u016B\u016D\u016F\u0171\u0173\u017A\u017C\u017E\u017F\u0219\u021B\u02BC\u0390\u03AC-\u03CE\u03F2\u0401\u0410-\u044F\u0451\u0454\u0456\u0457\u045E\u0491\u0531-\u0556\u0561-\u0587\u0902\u0903\u0905-\u090B\u090E-\u0910\u0912\u0914-\u0928\u092A-\u0939\u093E-\u0943\u0946-\u0948\u094A-\u094D\u0982\u0983\u0985-\u098B\u098F\u0990\u0994-\u09A8\u09AA-\u09B0\u09B2\u09B6-\u09B9\u09BE-\u09C3\u09C7\u09C8\u09CB-\u09CD\u09D7\u0A02\u0A03\u0A05-\u0A0A\u0A0F\u0A10\u0A14-\u0A28\u0A2A-\u0A30\u0A32\u0A33\u0A35\u0A36\u0A38\u0A39\u0A3E-\u0A42\u0A47\u0A48\u0A4B-\u0A4D\u0A82\u0A83\u0A85-\u0A8B\u0A8F\u0A90\u0A94-\u0AA8\u0AAA-\u0AB0\u0AB2\u0AB3\u0AB5-\u0AB9\u0ABE-\u0AC3\u0AC7\u0AC8\u0ACB-\u0ACD\u0B02\u0B03\u0B05-\u0B0B\u0B0F\u0B10\u0B14-\u0B28\u0B2A-\u0B30\u0B32\u0B33\u0B35-\u0B39\u0B3E-\u0B43\u0B47\u0B48\u0B4B-\u0B4D\u0B57\u0B82\u0B83\u0B85-\u0B8A\u0B8E-\u0B90\u0B92-\u0B95\u0B99\u0B9A\u0B9C\u0B9E\u0B9F\u0BA3\u0BA4\u0BA8-\u0BAA\u0BAE-\u0BB5\u0BB7-\u0BB9\u0BBE-\u0BC2\u0BC6-\u0BC8\u0BCA-\u0BCD\u0BD7\u0C02\u0C03\u0C05-\u0C0B\u0C0E-\u0C10\u0C12\u0C14-\u0C28\u0C2A-\u0C33\u0C35-\u0C39\u0C3E-\u0C43\u0C46-\u0C48\u0C4A-\u0C4D\u0C82\u0C83\u0C85-\u0C8B\u0C8E-\u0C90\u0C92\u0C94-\u0CA8\u0CAA-\u0CB3\u0CB5-\u0CB9\u0CBE-\u0CC3\u0CC6-\u0CC8\u0CCA-\u0CCD\u0D02\u0D03\u0D05-\u0D0C\u0D0E-\u0D10\u0D12-\u0D28\u0D2A-\u0D39\u0D3E-\u0D43\u0D46-\u0D48\u0D4A-\u0D4D\u0D57\u0D60\u0D61\u0D7A-\u0D7F\u1F00-\u1F07\u1F10-\u1F15\u1F20-\u1F27\u1F30-\u1F37\u1F40-\u1F45\u1F50-\u1F57\u1F60-\u1F67\u1F70-\u1F7D\u1F80-\u1F87\u1F90-\u1F97\u1FA0-\u1FA7\u1FB2-\u1FB4\u1FB6\u1FB7\u1FBD\u1FBF\u1FC2-\u1FC4\u1FC6\u1FC7\u1FD2\u1FD3\u1FD6\u1FD7\u1FE2-\u1FE7\u1FF2-\u1FF4\u1FF6\u1FF7\u200D\u2019]+)/gi;

let wasmEnabled = true;
let cachedInstance: WebAssembly.Instance | null = null;
let cachedExports: HyphenWasmExports | null = null;
let cachedMemBuf: ArrayBuffer | null = null;
let cachedU16: Uint16Array | null = null;

/** Toggle the WebAssembly hyphenator (for parity tests and benchmarks). */
export function useWasmHyphenator(on: boolean): void {
  wasmEnabled = on;
}

function getWasmExports(): HyphenWasmExports | null {
  if (!wasmEnabled) return null;
  const inst = readyWasmInstance();
  if (!inst) return null;
  if (inst !== cachedInstance) {
    cachedInstance = inst;
    cachedExports = inst.exports as unknown as HyphenWasmExports;
    cachedMemBuf = null;
    cachedU16 = null;
  }
  return cachedExports;
}

function u16Memory(x: HyphenWasmExports): Uint16Array {
  const buf = x.memory.buffer;
  if (buf !== cachedMemBuf || !cachedU16) {
    cachedMemBuf = buf;
    cachedU16 = new Uint16Array(buf);
  }
  return cachedU16;
}

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** Flattens a legacy length-grouped pattern object into newline-separated TeX patterns. */
export function flattenPatternMap(patterns: Readonly<Record<string, string>>): string {
  const lines: string[] = [];
  for (const size of Object.keys(patterns)) {
    const chunk = Number(size);
    const s = patterns[size];
    if (!s || !(chunk > 0)) continue;
    for (let i = 0; i < s.length; i += chunk) lines.push(s.slice(i, i + chunk));
  }
  return lines.join('\n');
}

// ---------------------------------------------------------------------------
// Pure-TypeScript Liang trie fallback (exact parity with rust/crates/hyphen)
// ---------------------------------------------------------------------------

interface TrieNode {
  children: Map<number, TrieNode> | null;
  /** Packed nonzero priorities `(pos << 4) | val`. */
  vals: number[] | null;
}

function insertTsPatternUnits(root: TrieNode, units: readonly number[], len: number): void {
  let cur = root;
  let letterLen = 0;
  let vals: number[] | null = null;
  for (let i = 0; i < len; i++) {
    const code = units[i]!;
    if (code >= 0x30 && code <= 0x39) {
      const d = code - 0x30;
      if (d > 0) (vals ??= []).push((letterLen << 4) | d);
    } else {
      let map = cur.children;
      if (!map) cur.children = map = new Map();
      let next = map.get(code);
      if (!next) {
        next = { children: null, vals: null };
        map.set(code, next);
      }
      cur = next;
      letterLen++;
    }
  }
  if (letterLen > 0) cur.vals = vals;
}

function buildTsTrie(text: string): TrieNode {
  const root: TrieNode = { children: null, vals: null };
  const n = text.length;
  if (n > 0 && text.charCodeAt(0) === 0) {
    const cur: number[] = [];
    let hasRecord = false;
    for (let i = 0; i < n; i++) {
      const code = text.charCodeAt(i);
      if (code < 0x20) {
        if (hasRecord) insertTsPatternUnits(root, cur, cur.length);
        cur.length = code < cur.length ? code : cur.length;
        hasRecord = true;
      } else {
        cur.push(code);
      }
    }
    if (hasRecord) insertTsPatternUnits(root, cur, cur.length);
    return root;
  }
  let start = 0;
  while (start < n) {
    let end = text.indexOf('\n', start);
    if (end === -1) end = n;
    const lineEnd = end > start && text.charCodeAt(end - 1) === 0x0d ? end - 1 : end;
    if (lineEnd > start) {
      let cur = root;
      let letterLen = 0;
      let vals: number[] | null = null;
      for (let i = start; i < lineEnd; i++) {
        const code = text.charCodeAt(i);
        if (code >= 0x30 && code <= 0x39) {
          const d = code - 0x30;
          if (d > 0) (vals ??= []).push((letterLen << 4) | d);
        } else {
          let map = cur.children;
          if (!map) cur.children = map = new Map();
          let next = map.get(code);
          if (!next) {
            next = { children: null, vals: null };
            map.set(code, next);
          }
          cur = next;
          letterLen++;
        }
      }
      if (letterLen > 0) cur.vals = vals;
    }
    start = end + 1;
  }
  return root;
}

function hyphenateTs(
  trie: TrieNode,
  word: string,
  lower: string,
  leftMin: number,
  rightMin: number,
): string[] {
  const len = lower.length;
  const wordLen = len + 2;
  const startI = Math.max(leftMin + 1, 1);
  const endI = Math.min(wordLen - rightMin, wordLen - 1);
  if (startI >= endI) return [word];

  const padded = new Uint16Array(wordLen);
  padded[0] = UNDERSCORE;
  for (let i = 0; i < len; i++) padded[i + 1] = lower.charCodeAt(i);
  padded[len + 1] = UNDERSCORE;

  const points = new Uint8Array(wordLen + 1);
  for (let i = 0; i < wordLen; i++) {
    let node: TrieNode | undefined = trie;
    for (let j = i; j < wordLen; j++) {
      node = node.children?.get(padded[j]!);
      if (!node) break;
      const vals = node.vals;
      if (vals) {
        for (let k = 0; k < vals.length; k++) {
          const packed = vals[k]!;
          const idx = i + (packed >> 4);
          const val = packed & 0x0f;
          if (val > points[idx]!) points[idx] = val;
        }
      }
    }
  }

  let result: string[] | null = null;
  let prev = 0;
  for (let i = startI; i < endI; i++) {
    if ((points[i]! & 1) !== 0) {
      const b = i - 1;
      (result ??= []).push(word.slice(prev, b));
      prev = b;
    }
  }
  if (!result) return [word];
  result.push(word.slice(prev));
  return result;
}

// ---------------------------------------------------------------------------
// Compiled dictionary cache (shared across limit sets and inheriting locales)
// ---------------------------------------------------------------------------

class CompiledDict {
  private wasmPtr = 0;
  private tsTrie: TrieNode | null = null;
  private readonly loadUtf8: () => Uint8Array;
  private readonly loadText: () => string;

  constructor(language: HyphenationLanguage) {
    if (language.compressed !== undefined) {
      const b64 = language.compressed;
      this.loadUtf8 = () => inflateSync(base64ToBytes(b64));
      this.loadText = () => textDecoder.decode(inflateSync(base64ToBytes(b64)));
    } else if (language.build) {
      const build = language.build;
      this.loadUtf8 = () => textEncoder.encode(build());
      this.loadText = build;
    } else if (language.patterns) {
      const patterns = language.patterns;
      this.loadUtf8 = () => textEncoder.encode(flattenPatternMap(patterns));
      this.loadText = () => flattenPatternMap(patterns);
    } else {
      this.loadUtf8 = () => new Uint8Array(0);
      this.loadText = () => '';
    }
  }

  ensureWasm(x: HyphenWasmExports): number {
    if (this.wasmPtr !== 0) return this.wasmPtr;
    const bytes = this.loadUtf8();
    const ptr = x.hy_buf(bytes.length);
    new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
    this.wasmPtr = x.hy_load(ptr, bytes.length);
    return this.wasmPtr;
  }

  ensureTs(): TrieNode {
    if (!this.tsTrie) this.tsTrie = buildTsTrie(this.loadText());
    return this.tsTrie;
  }
}

const compressedDictCache = new Map<string, CompiledDict>();
const objectDictCache = new WeakMap<object, CompiledDict>();

function compiledDictFor(language: HyphenationLanguage): CompiledDict {
  if (language.compressed !== undefined) {
    let d = compressedDictCache.get(language.compressed);
    if (!d) {
      d = new CompiledDict(language);
      compressedDictCache.set(language.compressed, d);
    }
    return d;
  }
  const key = language.build ?? language.patterns;
  if (key) {
    let d = objectDictCache.get(key);
    if (!d) {
      d = new CompiledDict(language);
      objectDictCache.set(key, d);
    }
    return d;
  }
  return new CompiledDict(language);
}

// ---------------------------------------------------------------------------
// Hyphenator class
// ---------------------------------------------------------------------------

function parseExceptions(raw: string | undefined): Map<string, readonly number[]> | null {
  if (!raw) return null;
  const map = new Map<string, readonly number[]>();
  for (const entry of raw.split(/,\s?/g)) {
    if (!entry) continue;
    const parts = entry.split('\u2027');
    map.set(parts.join('').toLowerCase(), parts.map((p) => p.length));
  }
  return map.size > 0 ? map : null;
}

/** Lowercases `word` preserving UTF-16 length (e.g. U+0130 outside Turkish). */
function safeLower(word: string): string {
  const lower = word.toLowerCase();
  if (lower.length === word.length) return lower;
  let out = '';
  for (let i = 0; i < word.length; i++) {
    const ch = word[i]!;
    const l = ch.toLowerCase();
    out += l.length === 1 ? l : ch;
  }
  return out;
}

export class LiangHyphenator implements Hyphenator {
  private readonly dict: CompiledDict;
  private readonly leftMin: number;
  private readonly rightMin: number;
  private readonly exceptions: Map<string, readonly number[]> | null;

  constructor(language: HyphenationLanguage) {
    this.dict = compiledDictFor(language);
    this.leftMin = language.leftmin;
    this.rightMin = language.rightmin;
    this.exceptions = parseExceptions(language.exceptions);
  }

  /** Returns the compiled WASM `HyphenDict*` pointer when this hyphenator has
   *  no per-language exceptions and WASM is ready, else `0`. */
  wasmDictPtr(): number {
    if (this.exceptions !== null) return 0;
    const x = getWasmExports();
    return x ? this.dict.ensureWasm(x) : 0;
  }

  hyphenate(word: string): string[] {
    const tap = (globalThis as { __postextHyphenTap?: HyphenTap }).__postextHyphenTap;
    if (!tap) return this.hyphenateWord(word);
    const t0 = performance.now();
    try {
      return this.hyphenateWord(word);
    } finally {
      tap(performance.now() - t0);
    }
  }

  hyphenateText(str: string, minLength?: number): string {
    const tap = (globalThis as { __postextHyphenTap?: HyphenTap }).__postextHyphenTap;
    if (!tap) return this.hyphenateTextInner(str, minLength);
    const t0 = performance.now();
    try {
      return this.hyphenateTextInner(str, minLength);
    } finally {
      tap(performance.now() - t0);
    }
  }

  private hyphenateTextInner(str: string, minLength?: number): string {
    const min = minLength || 4;
    const words = str.split(LEGACY_WORD_RE);
    for (let i = 0; i < words.length; i++) {
      const piece = words[i]!;
      if (piece.includes('/')) {
        if (i !== 0 && i !== words.length - 1 && !SLASH_SPACE_RE.test(piece)) {
          words[i] = piece + ZWSP;
        }
      } else if (piece.length > min) {
        words[i] = this.hyphenateWord(piece).join(SOFT_HYPHEN);
      }
    }
    return words.join('');
  }

  private hyphenateWord(word: string): string[] {
    const lower = safeLower(word);
    if (this.exceptions) {
      const parts = this.exceptions.get(lower);
      if (parts) {
        const out: string[] = new Array(parts.length);
        let at = 0;
        for (let i = 0; i < parts.length; i++) {
          const n = parts[i]!;
          out[i] = word.slice(at, at + n);
          at += n;
        }
        return out;
      }
    }

    if (word.includes(SOFT_HYPHEN)) return [word];

    const len = lower.length;
    if (len === 0 || len < this.leftMin + this.rightMin) return [word];

    const x = getWasmExports();
    if (x) {
      const dictPtr = this.dict.ensureWasm(x);
      if (dictPtr !== 0) {
        const wordPtr = x.hy_word_buf(len);
        const u16 = u16Memory(x);
        const base = wordPtr >>> 1;
        for (let i = 0; i < len; i++) u16[base + i] = lower.charCodeAt(i);
        const count = x.hy_hyphenate(dictPtr, len, this.leftMin, this.rightMin);
        if (count === 0) return [word];
        const bptr = x.hy_breaks_ptr();
        const bu16 = u16Memory(x);
        const bbase = bptr >>> 1;
        const out: string[] = new Array(count + 1);
        let prev = 0;
        for (let i = 0; i < count; i++) {
          const b = bu16[bbase + i]!;
          out[i] = word.slice(prev, b);
          prev = b;
        }
        out[count] = word.slice(prev);
        return out;
      }
    }

    return hyphenateTs(this.dict.ensureTs(), word, lower, this.leftMin, this.rightMin);
  }
}
