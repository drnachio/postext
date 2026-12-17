// UAX #14 line-break classifier and scanner for non-Latin-1 text, matching
// Blink's Chromium `line_normal` rules.

const LB_BK = 0;
const LB_CR = 1;
const LB_LF = 2;
const LB_NL = 3;
const LB_CM = 4;
const LB_ZWJ = 5;
const LB_WJ = 6;
const LB_ZW = 7;
const LB_GL = 8;
const LB_SP = 9;
const LB_B2 = 10;
const LB_BA = 11;
const LB_BB = 12;
const LB_HY = 13;
const LB_CB = 14;
const LB_CL = 15;
const LB_CP = 16;
const LB_EX = 17;
const LB_IN = 18;
const LB_NS = 19;
const LB_OP = 20;
const LB_OP_EA = 21; // East Asian Wide/Fullwidth OP (excluded from LB30)
const LB_QU = 22;
const LB_IS = 23;
const LB_NU = 24;
const LB_PO = 25;
const LB_PR = 26;
const LB_SY = 27;
const LB_AL = 28;
const LB_HL = 29;
const LB_ID = 30;
const LB_EB = 31;
const LB_EM = 32;
const LB_RI = 33;

const DIGIT_RE = /^\p{Nd}$/u;
const EXTENDED_PICTOGRAPHIC_RE = /^\p{Extended_Pictographic}$/u;
const MARK_RE = /^\p{M}$/u;
const FORMAT_RE = /^\p{Cf}$/u;

let lbCacheBmp: Int8Array | null = null;

function classifyCodePointUncached(cp: number): number {
  if (cp <= 0x7F) {
    if (cp === 0x20) return LB_SP;
    if (cp === 0x0A) return LB_LF;
    if (cp === 0x0D) return LB_CR;
    if (cp === 0x0B || cp === 0x0C) return LB_BK;
    if (cp === 0x09) return LB_BA;
    if (cp === 0x2D) return LB_HY;
    if (cp === 0x2F) return LB_SY;
    if (cp === 0x21 || cp === 0x3F) return LB_EX;
    if (cp === 0x22 || cp === 0x27) return LB_QU;
    if (cp === 0x28 || cp === 0x5B || cp === 0x7B) return LB_OP;
    if (cp === 0x29 || cp === 0x5D) return LB_CP;
    if (cp === 0x7D) return LB_CL;
    if (cp === 0x2C || cp === 0x2E || cp === 0x3A || cp === 0x3B) return LB_IS;
    if (cp >= 0x30 && cp <= 0x39) return LB_NU;
    if (cp === 0x25) return LB_PO;
    if (cp === 0x24 || cp === 0x2B || cp === 0x5C) return LB_PR;
    if (cp === 0x7C) return LB_BA;
    return LB_AL;
  }
  if (cp <= 0xFF) {
    if (cp === 0x85) return LB_NL;
    if (cp === 0xA0) return LB_GL;
    if (cp === 0xAD) return LB_BA;
    if (cp === 0xA1 || cp === 0xBF) return LB_OP;
    if (cp === 0xAB || cp === 0xBB) return LB_QU;
    if (cp === 0xB4) return LB_BB;
    if (cp === 0xA2 || cp === 0xB0 || cp === 0xB1) return LB_PO;
    if (cp === 0xA3 || cp === 0xA4 || cp === 0xA5) return LB_PR;
    return LB_AL;
  }
  if (cp >= 0x2000 && cp <= 0x206F) {
    if (cp <= 0x200A) return cp === 0x2007 ? LB_GL : LB_BA;
    if (cp === 0x200B) return LB_ZW;
    if (cp === 0x200C) return LB_CM;
    if (cp === 0x200D) return LB_ZWJ;
    if (cp === 0x2010 || cp === 0x2012 || cp === 0x2013 || cp === 0x2027 || cp === 0x2056 || (cp >= 0x2058 && cp <= 0x205B) || (cp >= 0x205D && cp <= 0x205F)) return LB_BA;
    if (cp === 0x2011 || cp === 0x202F) return LB_GL;
    if (cp === 0x2014) return LB_B2;
    if (cp === 0x2018 || cp === 0x2019 || cp === 0x201B || cp === 0x201C || cp === 0x201D || cp === 0x201F || cp === 0x2039 || cp === 0x203A) return LB_QU;
    if (cp === 0x201A || cp === 0x201E || cp === 0x2045) return LB_OP;
    if (cp === 0x2024 || cp === 0x2025 || cp === 0x2026) return LB_IN;
    if (cp === 0x2028 || cp === 0x2029) return LB_BK;
    if (cp === 0x2030 || cp === 0x2031 || (cp >= 0x2032 && cp <= 0x2037)) return LB_PO;
    if (cp === 0x203C || cp === 0x203D || (cp >= 0x2047 && cp <= 0x2049)) return LB_EX;
    if (cp === 0x2044) return LB_IS;
    if (cp === 0x2046) return LB_CL;
    if (cp === 0x2060) return LB_WJ;
    if (cp >= 0x2061 && cp <= 0x206F) return LB_CM;
    return LB_AL;
  }
  if (cp === 0xFEFF) return LB_WJ;
  if (cp === 0xFFFC) return LB_CB;
  if (cp === 0x3000) return LB_BA;
  if (cp === 0x2212 || (cp >= 0x20A0 && cp <= 0x20CF)) return LB_PR;
  if (cp === 0x2103 || cp === 0x2109) return LB_PO;
  if (cp === 0x034F || (cp >= 0x035C && cp <= 0x0362)) return LB_GL;
  if (cp === 0x02C8 || cp === 0x02CC || cp === 0x02DF || cp === 0x1FFD) return LB_BB;
  if (cp === 0x058A || cp === 0x05BE || cp === 0x1400 || cp === 0x1806) return LB_BA;
  if (cp === 0x037E || cp === 0x0589 || cp === 0x060C || cp === 0x060D || cp === 0x07F8) return LB_IS;
  if (cp === 0x05C6 || cp === 0x061E || cp === 0x061F || cp === 0x06D4 || cp === 0xFF01 || cp === 0xFF1F) return LB_EX;
  if (cp >= 0x05D0 && cp <= 0x05F4) return LB_HL;
  if (cp === 0x207D || cp === 0x208D || cp === 0x2308 || cp === 0x230A || cp === 0x27E6 || cp === 0x27E8 || cp === 0x27EA || cp === 0x27EC || cp === 0x27EE) return LB_OP;
  if (cp === 0x207E || cp === 0x208E || cp === 0x2309 || cp === 0x230B || cp === 0x27E7 || cp === 0x27E9 || cp === 0x27EB || cp === 0x27ED || cp === 0x27EF) return LB_CL;
  if (cp >= 0x2E80 && cp <= 0xA4CF) {
    if (cp >= 0x3000 && cp <= 0x303F) {
      if (cp === 0x3001 || cp === 0x3002 || cp === 0x3009 || cp === 0x300B || cp === 0x300D || cp === 0x300F || cp === 0x3011 || cp === 0x3015 || cp === 0x3017 || cp === 0x3019 || cp === 0x301B || cp === 0x301E || cp === 0x301F) return LB_CL;
      if (cp === 0x3008 || cp === 0x300A || cp === 0x300C || cp === 0x300E || cp === 0x3010 || cp === 0x3014 || cp === 0x3016 || cp === 0x3018 || cp === 0x301A || cp === 0x301D) return LB_OP_EA;
      if (cp === 0x3005 || cp === 0x301C || cp === 0x303B || cp === 0x303C) return LB_NS;
    }
    if (cp === 0x309B || cp === 0x309C || cp === 0x309D || cp === 0x309E || cp === 0x30A0 || cp === 0x30FB || cp === 0x30FC || cp === 0x30FD || cp === 0x30FE) return LB_NS;
    return LB_ID;
  }
  if ((cp >= 0xAC00 && cp <= 0xD7AF) || (cp >= 0xF900 && cp <= 0xFAFF)) return LB_ID;
  if (cp >= 0xFF00 && cp <= 0xFF65) {
    if (cp === 0xFF08 || cp === 0xFF3B || cp === 0xFF5B || cp === 0xFF5F || cp === 0xFF62) return LB_OP_EA;
    if (cp === 0xFF09 || cp === 0xFF0C || cp === 0xFF0E || cp === 0xFF3D || cp === 0xFF5D || cp === 0xFF61 || cp === 0xFF63 || cp === 0xFF64) return LB_CL;
    if (cp === 0xFF1A || cp === 0xFF1B || cp === 0xFF65) return LB_NS;
    if (cp === 0xFF05) return LB_PO;
    if (cp === 0xFF04) return LB_PR;
    return LB_ID;
  }
  if (cp >= 0x1F1E6 && cp <= 0x1F1FF) return LB_RI;
  if (cp >= 0x1F3FB && cp <= 0x1F3FF) return LB_EM;
  if ((cp >= 0x20000 && cp <= 0x3FFFF) || (cp >= 0x1F000 && cp <= 0x1FAFF)) {
    const s = String.fromCodePoint(cp);
    return EXTENDED_PICTOGRAPHIC_RE.test(s) ? LB_EB : LB_ID;
  }
  const s = String.fromCodePoint(cp);
  if (MARK_RE.test(s) || FORMAT_RE.test(s)) return LB_CM;
  if (DIGIT_RE.test(s)) return LB_NU;
  if (EXTENDED_PICTOGRAPHIC_RE.test(s)) return LB_ID;
  return LB_AL;
}

function classifyCodePoint(cp: number): number {
  if (cp < 0x10000) {
    const cache = (lbCacheBmp ??= new Int8Array(0x10000).fill(-1));
    let cls = cache[cp]!;
    if (cls < 0) cache[cp] = cls = classifyCodePointUncached(cp);
    return cls;
  }
  return classifyCodePointUncached(cp);
}

function isOp(c: number): boolean {
  return c === LB_OP || c === LB_OP_EA;
}

function isMandatoryOrSpace(c: number): boolean {
  return c === LB_BK || c === LB_CR || c === LB_LF || c === LB_NL || c === LB_SP || c === LB_ZW;
}

/** Marks UAX #14 line-break opportunities (`flagBit`) into `flags` at each
 *  UTF-16 index `0 < i < text.length` where a break is allowed. */
export function markUax14Breaks(text: string, flags: Uint8Array, flagBit: number): void {
  const len = text.length;
  if (len === 0) return;

  let pos = 0;
  const firstCp = text.codePointAt(0)!;
  pos += firstCp > 0xFFFF ? 2 : 1;
  const firstCls = classifyCodePoint(firstCp);
  // LB10: Treat any remaining CM or ZWJ as AL at start of text.
  let prev = firstCls === LB_CM || firstCls === LB_ZWJ ? LB_AL : firstCls;
  let prevRaw = firstCls;
  let prevBefore = -1;
  let hadSpace = prev === LB_SP;
  let hadZw = prev === LB_ZW;
  let riCount = prev === LB_RI ? 1 : 0;

  while (pos < len) {
    const cp = text.codePointAt(pos)!;
    const step = cp > 0xFFFF ? 2 : 1;
    const raw = classifyCodePoint(cp);

    // LB9 / LB8a: CM and ZWJ attach to preceding non-mandatory/non-space base.
    if (raw === LB_CM || raw === LB_ZWJ) {
      if (!isMandatoryOrSpace(prevRaw)) {
        prevRaw = raw;
        pos += step;
        continue;
      }
    }
    const curr = raw === LB_CM || raw === LB_ZWJ ? LB_AL : raw;

    let canBreak = true;
    if (prevRaw === LB_BK || prevRaw === LB_LF || prevRaw === LB_NL) {
      canBreak = true;
    } else if (prevRaw === LB_CR) {
      canBreak = curr !== LB_LF;
    } else if (curr === LB_BK || curr === LB_CR || curr === LB_LF || curr === LB_NL) {
      canBreak = false;
    } else if (curr === LB_SP || curr === LB_ZW) {
      canBreak = false;
    } else if (hadZw) {
      canBreak = true;
    } else if (prevRaw === LB_ZWJ) {
      canBreak = false;
    } else if (curr === LB_WJ || (!hadSpace && prev === LB_WJ)) {
      canBreak = false;
    } else if (!hadSpace && prev === LB_GL) {
      canBreak = false;
    } else if (!hadSpace && curr === LB_GL && prev !== LB_SP && prev !== LB_BA && prev !== LB_HY) {
      canBreak = false;
    } else if (curr === LB_CL || curr === LB_CP || curr === LB_EX || curr === LB_IS || curr === LB_SY) {
      canBreak = false;
    } else if (isOp(prev)) {
      canBreak = false;
    } else if (prev === LB_QU && isOp(curr)) {
      canBreak = false;
    } else if ((prev === LB_CL || prev === LB_CP) && curr === LB_NS) {
      canBreak = false;
    } else if (prev === LB_B2 && curr === LB_B2) {
      canBreak = false;
    } else if (hadSpace) {
      canBreak = true;
    } else if (curr === LB_QU || prev === LB_QU) {
      canBreak = false;
    } else if (curr === LB_CB || prev === LB_CB) {
      canBreak = true;
    } else if (
      prev === LB_HY
      && (curr === LB_AL || curr === LB_HL)
      && (prevBefore < 0 || isMandatoryOrSpace(prevBefore) || prevBefore === LB_CB || prevBefore === LB_GL)
    ) {
      canBreak = false;
    } else if (curr === LB_BA || curr === LB_HY || curr === LB_NS || prev === LB_BB) {
      canBreak = false;
    } else if (prevBefore === LB_HL && (prev === LB_HY || prev === LB_BA) && curr !== LB_HL) {
      canBreak = false;
    } else if (prev === LB_SY && curr === LB_HL) {
      canBreak = false;
    } else if (curr === LB_IN) {
      canBreak = false;
    } else if (((prev === LB_AL || prev === LB_HL) && curr === LB_NU) || (prev === LB_NU && (curr === LB_AL || curr === LB_HL))) {
      canBreak = false;
    } else if (
      (prev === LB_PR && (curr === LB_ID || curr === LB_EB || curr === LB_EM))
      || ((prev === LB_ID || prev === LB_EB || prev === LB_EM) && curr === LB_PO)
    ) {
      canBreak = false;
    } else if (
      ((prev === LB_PR || prev === LB_PO) && (curr === LB_AL || curr === LB_HL))
      || ((prev === LB_AL || prev === LB_HL) && (curr === LB_PR || curr === LB_PO))
    ) {
      canBreak = false;
    } else if (
      ((prev === LB_CL || prev === LB_CP || prev === LB_NU) && (curr === LB_PO || curr === LB_PR))
      || ((prev === LB_PO || prev === LB_PR) && isOp(curr))
      || ((prev === LB_PO || prev === LB_PR || prev === LB_HY || prev === LB_IS || prev === LB_NU || prev === LB_SY) && curr === LB_NU)
      || (prev === LB_NU && (curr === LB_SY || curr === LB_IS))
    ) {
      canBreak = false;
    } else if ((prev === LB_AL || prev === LB_HL) && (curr === LB_AL || curr === LB_HL)) {
      canBreak = false;
    } else if (prev === LB_IS && (curr === LB_AL || curr === LB_HL)) {
      canBreak = false;
    } else if (
      ((prev === LB_AL || prev === LB_HL || prev === LB_NU) && curr === LB_OP)
      || (prev === LB_CP && (curr === LB_AL || curr === LB_HL || curr === LB_NU))
    ) {
      canBreak = false;
    } else if (prev === LB_RI && curr === LB_RI && (riCount & 1) === 1) {
      canBreak = false;
    } else if (prev === LB_EB && curr === LB_EM) {
      canBreak = false;
    }

    if (canBreak) flags[pos] = flagBit;

    if (curr === LB_SP) {
      hadSpace = true;
      riCount = 0;
    } else if (curr === LB_ZW) {
      hadZw = true;
      hadSpace = false;
      prevBefore = prev;
      prev = curr;
      riCount = 0;
    } else {
      hadSpace = false;
      hadZw = false;
      prevBefore = prevRaw === LB_SP ? LB_SP : prev;
      prev = curr;
      riCount = curr === LB_RI ? riCount + 1 : 0;
    }
    prevRaw = raw;
    pos += step;
  }
}
