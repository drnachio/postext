/**
 * Minimal zero-dependency RFC 1951 raw-DEFLATE inflater (#2404).
 *
 * Used to bootstrap the compressed `postext-wasm` module, the self-contained
 * MathJax bundle (`dist/math/mathjax.js`), WOFF2 glue, and static lookup
 * tables without pulling in `fflate` or forcing synchronous WASM startup.
 */

const CLEN_ORDER = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
const LEN_BASE = [
  3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
  35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
];
const LEN_EXTRA = [
  0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2,
  3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE = [
  1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
  257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA = [
  0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6,
  7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];

const FAST_BITS = 9;
const FAST_SIZE = 1 << FAST_BITS;
const FAST_MASK = FAST_SIZE - 1;

interface HuffTable {
  fast: Int32Array;
  counts: Uint16Array;
  firstCode: Int32Array;
  firstSym: Uint16Array;
  symbols: Uint16Array;
  maxLen: number;
}

/** Thrown when decompression exceeds an explicit `maxOutputBytes` cap. */
export class InflateLimitError extends Error {
  constructor() {
    super('Output limit exceeded');
    this.name = 'InflateLimitError';
  }
}

function reverseBits(code: number, bits: number): number {
  let r = 0;
  let c = code;
  for (let i = 0; i < bits; i++) {
    r = (r << 1) | (c & 1);
    c >>>= 1;
  }
  return r;
}

function fail(): never {
  throw new Error('Corrupt deflate stream');
}

function buildHuff(lengths: Uint8Array, count: number): HuffTable {
  const counts = new Uint16Array(16);
  let maxLen = 0;
  for (let i = 0; i < count; i++) {
    const l = lengths[i]!;
    if (l > 15) fail();
    if (l > 0) {
      counts[l]!++;
      if (l > maxLen) maxLen = l;
    }
  }
  const fast = new Int32Array(FAST_SIZE);
  const firstCode = new Int32Array(16);
  const firstSym = new Uint16Array(16);
  const symbols = new Uint16Array(count);
  if (maxLen === 0) return { fast, counts, firstCode, firstSym, symbols, maxLen: 0 };

  let left = 1;
  for (let b = 1; b <= 15; b++) {
    left = (left << 1) - counts[b]!;
    if (left < 0) fail();
  }

  let code = 0;
  let symIdx = 0;
  for (let b = 1; b <= 15; b++) {
    code <<= 1;
    firstCode[b] = code;
    firstSym[b] = symIdx;
    code += counts[b]!;
    symIdx += counts[b]!;
  }

  const nextCode = firstCode.slice();
  const nextSym = firstSym.slice();
  for (let sym = 0; sym < count; sym++) {
    const b = lengths[sym]!;
    if (b === 0) continue;
    symbols[nextSym[b]!++] = sym;
    const c = nextCode[b]!++;
    if (b <= FAST_BITS) {
      const rev = reverseBits(c, b);
      const entry = (b << 16) | sym;
      const step = 1 << b;
      for (let slot = rev; slot < FAST_SIZE; slot += step) fast[slot] = entry;
    }
  }
  return { fast, counts, firstCode, firstSym, symbols, maxLen };
}

let fixedLitTable: HuffTable | null = null;
let fixedDistTable: HuffTable | null = null;

function fixedTables(): [HuffTable, HuffTable] {
  if (!fixedLitTable || !fixedDistTable) {
    const lit = new Uint8Array(288);
    lit.fill(8, 0, 144);
    lit.fill(9, 144, 256);
    lit.fill(7, 256, 280);
    lit.fill(8, 280, 288);
    fixedLitTable = buildHuff(lit, 288);
    const dist = new Uint8Array(32).fill(5);
    fixedDistTable = buildHuff(dist, 32);
  }
  return [fixedLitTable, fixedDistTable];
}

/**
 * Inflates a raw RFC 1951 DEFLATE stream, returning both the decompressed
 * bytes and the exact number of input bytes consumed.
 */
export function inflateRawWithConsumed(
  src: Uint8Array,
  maxOutputBytes = 0,
): { out: Uint8Array<ArrayBuffer>; consumed: number } {
  const srcLen = src.length;
  let pos = 0;
  let bitBuf = 0;
  let bitCnt = 0;

  const fill = (): void => {
    while (bitCnt <= 24 && pos < srcLen) {
      bitBuf |= src[pos++]! << bitCnt;
      bitCnt += 8;
    }
  };

  const readBits = (n: number): number => {
    if (n === 0) return 0;
    if (bitCnt < n) {
      fill();
      if (bitCnt < n) fail();
    }
    const v = bitBuf & ((1 << n) - 1);
    bitBuf >>>= n;
    bitCnt -= n;
    return v;
  };

  const alignByte = (): void => {
    const discard = bitCnt & 7;
    bitBuf >>>= discard;
    bitCnt -= discard;
    pos -= bitCnt >>> 3;
    bitBuf = 0;
    bitCnt = 0;
  };

  const decodeSym = (t: HuffTable): number => {
    if (t.maxLen === 0) fail();
    if (bitCnt < t.maxLen) fill();
    const entry = t.fast[bitBuf & FAST_MASK]!;
    if (entry !== 0) {
      const len = entry >>> 16;
      if (len > bitCnt) fail();
      bitBuf >>>= len;
      bitCnt -= len;
      return entry & 0xffff;
    }
    if (t.maxLen <= FAST_BITS) fail();
    let code = 0;
    let bitsIn = bitBuf;
    for (let len = 1; len <= t.maxLen; len++) {
      if (len > bitCnt) fail();
      code = (code << 1) | (bitsIn & 1);
      bitsIn >>>= 1;
      const cnt = t.counts[len]!;
      if (cnt > 0) {
        const first = t.firstCode[len]!;
        if (code >= first && code - first < cnt) {
          bitBuf >>>= len;
          bitCnt -= len;
          return t.symbols[t.firstSym[len]! + (code - first)]!;
        }
      }
    }
    fail();
  };

  const initCap = maxOutputBytes > 0
    ? Math.min(Math.max(srcLen * 2, 64), maxOutputBytes)
    : Math.min(Math.max(srcLen * 2, 64), 1024 * 1024);
  let out = new Uint8Array(initCap);
  let outLen = 0;

  const ensure = (extra: number): void => {
    const needed = outLen + extra;
    if (maxOutputBytes > 0 && needed > maxOutputBytes) throw new InflateLimitError();
    if (needed <= out.length) return;
    let nextCap = out.length * 2;
    while (nextCap < needed) nextCap *= 2;
    if (maxOutputBytes > 0 && nextCap > maxOutputBytes) nextCap = maxOutputBytes;
    const grown = new Uint8Array(nextCap);
    grown.set(out.subarray(0, outLen));
    out = grown;
  };

  const clenLens = new Uint8Array(19);
  const dynLens = new Uint8Array(316);

  for (;;) {
    const bfinal = readBits(1);
    const btype = readBits(2);
    if (btype === 0) {
      alignByte();
      if (pos + 4 > srcLen) fail();
      const len = src[pos]! | (src[pos + 1]! << 8);
      const nlen = src[pos + 2]! | (src[pos + 3]! << 8);
      pos += 4;
      if (len !== (~nlen & 0xffff) || pos + len > srcLen) fail();
      ensure(len);
      out.set(src.subarray(pos, pos + len), outLen);
      outLen += len;
      pos += len;
    } else if (btype === 1 || btype === 2) {
      let litTable: HuffTable;
      let distTable: HuffTable;
      if (btype === 1) {
        [litTable, distTable] = fixedTables();
      } else {
        const hlit = readBits(5) + 257;
        const hdist = readBits(5) + 1;
        const hclen = readBits(4) + 4;
        if (hlit > 286 || hdist > 30) fail();
        clenLens.fill(0);
        for (let i = 0; i < hclen; i++) clenLens[CLEN_ORDER[i]!] = readBits(3);
        const clenTable = buildHuff(clenLens, 19);
        const total = hlit + hdist;
        let i = 0;
        while (i < total) {
          const sym = decodeSym(clenTable);
          if (sym < 16) {
            dynLens[i++] = sym;
          } else if (sym === 16) {
            if (i === 0) fail();
            const rep = readBits(2) + 3;
            if (i + rep > total) fail();
            const prev = dynLens[i - 1]!;
            dynLens.fill(prev, i, i + rep);
            i += rep;
          } else {
            const rep = sym === 17 ? readBits(3) + 3 : readBits(7) + 11;
            if (i + rep > total) fail();
            dynLens.fill(0, i, i + rep);
            i += rep;
          }
        }
        if (dynLens[256] === 0) fail();
        litTable = buildHuff(dynLens, hlit);
        distTable = buildHuff(dynLens.subarray(hlit), hdist);
      }

      for (;;) {
        const sym = decodeSym(litTable);
        if (sym < 256) {
          ensure(1);
          out[outLen++] = sym;
        } else if (sym === 256) {
          break;
        } else {
          const li = sym - 257;
          if (li >= 29) fail();
          const length = LEN_BASE[li]! + readBits(LEN_EXTRA[li]!);
          const di = decodeSym(distTable);
          if (di >= 30) fail();
          const dist = DIST_BASE[di]! + readBits(DIST_EXTRA[di]!);
          if (dist === 0 || dist > outLen) fail();
          ensure(length);
          let srcAt = outLen - dist;
          if (dist >= length) {
            out.set(out.subarray(srcAt, srcAt + length), outLen);
            outLen += length;
          } else if (dist === 1) {
            out.fill(out[srcAt]!, outLen, outLen + length);
            outLen += length;
          } else {
            for (let k = 0; k < length; k++) out[outLen++] = out[srcAt++]!;
          }
        }
      }
    } else {
      fail();
    }

    if (bfinal !== 0) {
      alignByte();
      return { out: out.length === outLen ? out : out.slice(0, outLen), consumed: pos };
    }
  }
}

/** Inflates a raw RFC 1951 DEFLATE stream synchronously with zero dependencies. */
export function inflateRaw(src: Uint8Array, maxOutputBytes = 0): Uint8Array<ArrayBuffer> {
  return inflateRawWithConsumed(src, maxOutputBytes).out;
}
