import { cjkBreakAllowed, cjkClassOf, getCjkLineBreak, isCjkGrapheme, isLabelEndProhibited, type CjkLineBreakLevel } from './cjkClasses.js';
import { lastGrapheme } from '../graphemes.js';

/**
 * Chinese, Japanese and Korean: scripts set without spaces between words.
 * The Han, kana and hangul ranges, the CJK punctuation and symbol blocks,
 * and the halfwidth and fullwidth forms — never the marks Latin text shares
 * with Chinese (— … · “ ”), nor the unit squares (㎡ ㎏ ㏄, see
 * `isUnitSquare`), which alone say nothing about the language.
 */
const CJK_RE = /[\u1100-\u11FF\u2E80-\u2FDF\u2FF0-\u2FFF\u3000-\u3370\u337B-\u337F\u33E0-\u33FE\u3400-\u4DBF\u4E00-\u9FFF\uA960-\uA97F\uAC00-\uD7FF\uF900-\uFAFF\uFE10-\uFE1F\uFE30-\uFE6F\uFF00-\uFFEF\u{16FE0}-\u{16FFF}\u{1B000}-\u{1B16F}\u{1F200}-\u{1F2FF}\u{20000}-\u{3FFFF}]/u;

/** Whether the text holds any CJK character. Fast BMP code-unit scan
 *  matching {@link CJK_RE} bit-for-bit (#2176). */
export function hasCJK(text: string): boolean {
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (c < 0x1100) continue;
    if (c >= 0x4E00 && c <= 0x9FFF) return true;
    if (c <= 0x11FF) return true;
    if (c < 0x2E80) continue;
    if (c <= 0x4DBF) {
      if (c <= 0x2FDF || (c >= 0x2FF0 && c <= 0x3370) || (c >= 0x337B && c <= 0x337F) || (c >= 0x33E0 && c <= 0x33FE) || c >= 0x3400) return true;
      continue;
    }
    if (c < 0xA960) continue;
    if (c <= 0xA97F || (c >= 0xAC00 && c <= 0xD7FF) || (c >= 0xF900 && c <= 0xFAFF) || (c >= 0xFE10 && c <= 0xFE1F) || (c >= 0xFE30 && c <= 0xFE6F) || (c >= 0xFF00 && c <= 0xFFEF)) return true;
    if (c >= 0xD800 && c <= 0xDBFF) return CJK_RE.test(text);
  }
  return false;
}

/**
 * Words set without spaces: two ideographs, kana, bopomofo or hangul
 * syllables in a row (the iteration marks 々 〆 〇 count as ideographs). CJK
 * punctuation, brackets (〈 「), the middle dot ・ alone and fullwidth signs
 * (％ ＋) do not: quoted in Latin text they need no break between
 * characters.
 */
const CJK_RUN_RE = /[\u3005-\u3007\u3040-\u309F\u30A1-\u30FA\u30FC-\u30FF\u3100-\u312F\u31A0-\u31BF\u3400-\u4DBF\u4E00-\u9FFF\uAC00-\uD7AF\uF900-\uFAFF\uFF66-\uFF9F\u{20000}-\u{3FFFF}]{2}/u;

/** Whether the text holds words set without spaces between them (see
 *  {@link CJK_RUN_RE}): such a paragraph breaks between characters. */
export function hasCJKRun(text: string): boolean {
  return CJK_RUN_RE.test(text);
}

/** Whether a line may break where two runs meet with no space between them
 *  (`**日本**語`), in a paragraph set word by word: next to a CJK character
 *  only — the marks Latin text shares with Chinese (— … “ ”) count as
 *  Latin here — under the prohibitions of `level` (the document's
 *  `cjk.lineBreak` by default), so no line starts with closing punctuation
 *  (。、」…) and none ends with an opening bracket (「（…). A Japanese level
 *  reads the JLReq classes from the two graphemes (`**ちょ**っと` keeps っ
 *  off the line start at `ja-very-strict`) and keeps ‥‥ and 〳〵 whole. */
export function cjkJoinBreaks(left: string, right: string, level: CjkLineBreakLevel = getCjkLineBreak()): boolean {
  const a = lastGrapheme(left);
  const cp = right.codePointAt(0);
  if (a === '' || cp === undefined) return false;
  const b = String.fromCodePoint(cp);
  const aCjk = CJK_RE.test(a);
  const bCjk = CJK_RE.test(b);
  if (!aCjk && !bCjk) return false;
  // A circled number labels the text after it (#637).
  if (isLabelEndProhibited(a, level)) return false;
  return cjkBreakAllowed(cjkClassOf(a), isCjkGrapheme(a), cjkClassOf(b), isCjkGrapheme(b), level, a, b);
}
