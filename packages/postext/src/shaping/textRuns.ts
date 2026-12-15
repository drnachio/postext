// A measured string cut into the runs a canvas shapes apart (#1943), for
// the HarfBuzz measurer: the words of `canvasWords` (postext-pdf, which
// paints by the same cuts: nothing kerns or joins across a space or into
// a CJK character), then inside a word one run per script and per face,
// each in its script's direction.
//
// Each character is set in the direction the bidi algorithm gives it
// (UAX #9, reduced to what shaping needs): a letter in its script's, a
// mark in its base's, a run of characters of no script in that of the
// letters on both sides when they agree and the context's when not
// (`الليلة!` in a left-to-right context: the `!` is a run of its own, set
// left to right, as on Skia and in Chrome). A direction change ends a run.
//
// Characters of no script (punctuation, digits, spaces) and marks join
// the run before them; those that open a word join the first script after
// them; a word with no letter has no script (a space between two Arabic
// words is set in Aref Ruqaa as a space of no script is, 0.333 em, not
// the 0.146 em of an Arabic one). A soft hyphen, a zero-width space, a
// BOM or a bidi control ends a run too. The face of a character is the
// first of the font list that has it.

import { canvasWords } from './canvasWords.js';

/** Default-ignorable: no glyph, no letter spacing. */
export const INVISIBLE = /\p{Default_Ignorable_Code_Point}/u;

/** Characters a canvas cuts a run at: no kerning and no ligature across
 *  them (soft hyphen, zero-width space, BOM, bidi marks and controls).
 *  ZWJ, ZWNJ, WJ and variation selectors stay inside a run. */
const RUN_BREAK = /[­​‎‏‪-‮⁦-⁩﻿]/;

/** ISO 15924 codes looked for, in order; a letter of none of them is
 *  shaped with the script HarfBuzz finds for it. */
const SCRIPTS = [
  'Latn', 'Grek', 'Cyrl', 'Armn', 'Hebr', 'Arab', 'Syrc', 'Thaa', 'Nkoo', 'Deva', 'Beng', 'Guru', 'Gujr', 'Orya',
  'Taml', 'Telu', 'Knda', 'Mlym', 'Sinh', 'Thai', 'Laoo', 'Tibt', 'Mymr', 'Geor', 'Hang', 'Ethi', 'Cher', 'Khmr',
  'Mong', 'Hira', 'Kana', 'Bopo', 'Hani', 'Copt', 'Glag', 'Goth', 'Runr', 'Ogam', 'Tfng', 'Yiii', 'Vaii', 'Samr',
  'Mand', 'Adlm', 'Rohg', 'Yezi', 'Cans', 'Bali', 'Java', 'Sund', 'Tglg',
] as const;
const SCRIPT_RES = SCRIPTS.map((s) => new RegExp(`\\p{Script=${s}}`, 'u'));
/** Right-to-left scripts. */
const RTL = new Set(['Hebr', 'Arab', 'Syrc', 'Thaa', 'Nkoo', 'Samr', 'Mand', 'Adlm', 'Rohg', 'Yezi']);
const NO_SCRIPT = /[\p{Script=Zyyy}\p{Script=Zinh}]/u;

/** Script code by code point: '' for none, '?' for a script not listed. */
const scriptCache = new Map<number, string>();
/** Code-to-string table for BMP script lookup: 1 = '', 2 = '?', 3+i = SCRIPTS[i]. */
const SCRIPT_BY_CODE: readonly string[] = ['', '', '?', ...SCRIPTS];
const SCRIPT_IS_RTL = new Uint8Array(SCRIPT_BY_CODE.length);
for (let i = 0; i < SCRIPTS.length; i++) {
  if (RTL.has(SCRIPTS[i]!)) SCRIPT_IS_RTL[i + 3] = 1;
}
const bmpScript = new Uint8Array(0x10000);

function scriptCodeOfBmp(cp: number): number {
  let code = bmpScript[cp]!;
  if (code === 0) {
    const ch = String.fromCharCode(cp);
    if (NO_SCRIPT.test(ch)) code = 1;
    else {
      const at = SCRIPT_RES.findIndex((re) => re.test(ch));
      code = at >= 0 ? at + 3 : 2;
    }
    bmpScript[cp] = code;
  }
  return code;
}

export function scriptOf(cp: number): string {
  if (cp <= 0xffff) return SCRIPT_BY_CODE[scriptCodeOfBmp(cp)]!;
  let s = scriptCache.get(cp);
  if (s === undefined) {
    const ch = String.fromCodePoint(cp);
    if (NO_SCRIPT.test(ch)) s = '';
    else {
      const at = SCRIPT_RES.findIndex((re) => re.test(ch));
      s = at >= 0 ? SCRIPTS[at]! : '?';
    }
    scriptCache.set(cp, s);
  }
  return s;
}

/** Lazy BMP character-property flags (exact match to the Unicode regexes below). */
const F_CACHED = 1;
const F_INVISIBLE = 2;
const F_RUN_BREAK = 4;
const F_ARABIC_NUMBER = 8;
const F_DIGIT = 16;
const F_RTL_NEUTRAL = 32;
const F_MARK = 64;
const F_RTL_PUNCT = 128;
const bmpFlags = new Uint8Array(0x10000);
const astralFlags = new Map<number, number>();

function flagsOf(cp: number): number {
  if (cp <= 0xffff) {
    let f = bmpFlags[cp]!;
    if (f === 0) {
      const ch = String.fromCharCode(cp);
      f = F_CACHED
        | (INVISIBLE.test(ch) ? F_INVISIBLE : 0)
        | (RUN_BREAK.test(ch) ? F_RUN_BREAK : 0)
        | (ARABIC_NUMBER.test(ch) ? F_ARABIC_NUMBER : 0)
        | (DIGIT.test(ch) ? F_DIGIT : 0)
        | (RTL_NEUTRAL.test(ch) ? F_RTL_NEUTRAL : 0)
        | (MARK.test(ch) ? F_MARK : 0)
        | (RTL_PUNCTUATION.test(ch) ? F_RTL_PUNCT : 0);
      bmpFlags[cp] = f;
    }
    return f;
  }
  let f = astralFlags.get(cp);
  if (f === undefined) {
    const ch = String.fromCodePoint(cp);
    f = F_CACHED
      | (INVISIBLE.test(ch) ? F_INVISIBLE : 0)
      | (RUN_BREAK.test(ch) ? F_RUN_BREAK : 0)
      | (ARABIC_NUMBER.test(ch) ? F_ARABIC_NUMBER : 0)
      | (DIGIT.test(ch) ? F_DIGIT : 0)
      | (RTL_NEUTRAL.test(ch) ? F_RTL_NEUTRAL : 0)
      | (MARK.test(ch) ? F_MARK : 0)
      | (RTL_PUNCTUATION.test(ch) ? F_RTL_PUNCT : 0);
    astralFlags.set(cp, f);
  }
  return f;
}

function isNumberSeparator(cp: number): boolean {
  return cp === 0x2e || cp === 0x2c || cp === 0x3a || cp === 0x2f || cp === 0x2b || cp === 0x2d || cp === 0x060c;
}

/** One run: `face` is an index into the font list. */
export interface TextRun {
  from: number;
  to: number;
  /** ISO 15924; undefined for no script ('?' runs too: HarfBuzz finds it). */
  script?: string;
  rtl: boolean;
  /** Bidi level: 0 or 2 left to right, 1 right to left. */
  level: number;
  face: number;
}

export interface TextRuns {
  /** In the text's order. */
  runs: TextRun[];
  /** Per UTF-16 unit: 1 invisible, 2 a space (word spacing). */
  classes: Uint8Array;
}

const CLASS_INVISIBLE = 1;
const CLASS_SPACE = 2;

/** Reusable scratch buffers for `levelsInto` (swapped out during execution for reentrancy safety). */
let typesScratch: Uint8Array | null = new Uint8Array(256);
let dirsScratch: Uint8Array | null = new Uint8Array(256);

function singleScriptRuns(text: string, faceFor: (cp: number) => number, script: string, isRtl: boolean, level: number): TextRuns | string {
  const n = text.length;
  const c0 = text.charCodeAt(0);
  let face = faceFor(c0);
  if (face < 0) return `missing U+${c0.toString(16).toUpperCase().padStart(4, '0')}`;
  let from = 0;
  const runs: TextRun[] = [];
  for (let i = 1; i < n; i++) {
    const cp = text.charCodeAt(i);
    const f = faceFor(cp);
    if (f < 0) return `missing U+${cp.toString(16).toUpperCase().padStart(4, '0')}`;
    if (f !== face) {
      runs.push({ from, to: i, script, rtl: isRtl, level, face });
      from = i;
      face = f;
    }
  }
  runs.push({ from, to: n, script, rtl: isRtl, level, face });
  return { runs, classes: new Uint8Array(n) };
}

/**
 * `text` in runs, or why it is left to Skia: `faceFor(cp)` gives the index
 * of the first face of the list that has `cp`, or -1. `rtl`: the
 * context's direction, for a run of no script.
 */
export function textRuns(text: string, faceFor: (cp: number) => number, rtl: boolean): TextRuns | string {
  const n = text.length;
  if (n > 0) {
    const c0 = text.charCodeAt(0);
    if (n === 1 && c0 === 0x20) {
      const f = faceFor(0x20);
      if (f < 0) return 'missing U+0020';
      const classes = new Uint8Array(1);
      classes[0] = CLASS_SPACE;
      return { runs: [{ from: 0, to: 1, script: undefined, rtl, level: rtl ? 1 : 0, face: f }], classes };
    }
    if ((c0 >= 0x41 && c0 <= 0x5a) || (c0 >= 0x61 && c0 <= 0x7a)) {
      let pureAsciiLatin = true;
      for (let i = 1; i < n; i++) {
        const c = text.charCodeAt(i);
        if (!((c >= 0x41 && c <= 0x5a) || (c >= 0x61 && c <= 0x7a))) {
          pureAsciiLatin = false;
          break;
        }
      }
      if (pureAsciiLatin) return singleScriptRuns(text, faceFor, 'Latn', false, rtl ? 2 : 0);
    } else if ((c0 >= 0x0621 && c0 <= 0x063a) || (c0 >= 0x0641 && c0 <= 0x064a)) {
      let pureArabic = true;
      for (let i = 1; i < n; i++) {
        const c = text.charCodeAt(i);
        if (!((c >= 0x0621 && c <= 0x063a) || (c >= 0x0640 && c <= 0x065f) || c === 0x0670)) {
          pureArabic = false;
          break;
        }
      }
      if (pureArabic) return singleScriptRuns(text, faceFor, 'Arab', true, 1);
    }
  }

  const classes = new Uint8Array(n);
  const runs: TextRun[] = [];
  let types = typesScratch;
  let dirs = dirsScratch;
  typesScratch = null;
  dirsScratch = null;
  if (!types || types.length < n) types = new Uint8Array(Math.max(256, n));
  if (!dirs || dirs.length < n) dirs = new Uint8Array(Math.max(256, n));
  try {
    const mayCut = levelsInto(text, rtl, types, dirs);
    if (n < 2 || !mayCut) {
      const why = wordRuns(text, 0, n, faceFor, dirs, classes, runs);
      if (why) return why;
    } else {
      let at = 0;
      for (const word of canvasWords(text)) {
        const end = at + word.length;
        const why = wordRuns(text, at, end, faceFor, dirs, classes, runs);
        if (why) return why;
        at = end;
      }
    }
    return { runs, classes };
  } finally {
    typesScratch = types;
    dirsScratch = dirs;
  }
}

/** Per UTF-16 unit, its bidi level (UAX #9, reduced to what shaping
 *  needs): 0 or 2 left to right, 1 right to left. Returns whether `text`
 *  contains any character that `canvasWords` may cut at. */
function levelsInto(text: string, rtl: boolean, types: Uint8Array, out: Uint8Array): boolean {
  const n = text.length;
  const base = rtl ? 1 : 0;
  // Types: 0 L, 1 R, 3 a number, 4 neutral.
  let strong = base;
  let mayCut = false;
  for (let i = 0; i < n; i++) {
    let cp = text.charCodeAt(i);
    if (cp === 0x20 || cp === 0x09 || cp >= 0x2020) mayCut = true;
    if (cp >= 0xd800 && cp < 0xdc00 && i + 1 < n) {
      const low = text.charCodeAt(i + 1);
      if (low >= 0xdc00 && low < 0xe000) {
        cp = 0x10000 + ((cp - 0xd800) << 10) + (low - 0xdc00);
      }
    }
    const f = flagsOf(cp);
    let t: number;
    if ((f & F_ARABIC_NUMBER) !== 0) t = 3;
    else if ((f & F_DIGIT) !== 0) t = strong === 0 ? 0 : 3; // W7: after L, a European number is L.
    else if ((f & F_RTL_NEUTRAL) !== 0) t = 4;
    else {
      let sc = 0;
      let isUnknown = false;
      let hasScript = false;
      let isRtlScript = false;
      if (cp <= 0xffff) {
        sc = scriptCodeOfBmp(cp);
        isUnknown = sc === 2;
        hasScript = sc > 2;
        isRtlScript = SCRIPT_IS_RTL[sc] === 1;
      } else {
        const s = scriptOf(cp);
        isUnknown = s === '?';
        hasScript = s !== '' && !isUnknown;
        isRtlScript = hasScript && RTL.has(s);
      }
      if (isUnknown) t = (cp >= 0x10800 && cp < 0x11000) || (cp >= 0x1e800 && cp < 0x1f000) ? 1 : 0;
      else if (hasScript) t = isRtlScript ? 1 : 0;
      else if ((f & F_MARK) !== 0) t = i > 0 ? types[i - 1]! : 4; // W1
      else if ((f & F_RTL_PUNCT) !== 0) t = 1;
      else if (isNumberSeparator(cp) && i > 0 && types[i - 1] === 3 && i + 1 < n && isNumber(text.codePointAt(i + 1)!)) t = 3; // W4
      else t = 4;
    }
    types[i] = t;
    if (cp > 0xffff) types[++i] = t;
    if (t === 0 || t === 1) strong = t;
  }
  // A number counts as right to left beside a neutral (N1).
  for (let i = 0; i < n;) {
    const t = types[i]!;
    if (t !== 4) {
      out[i] = t === 1 ? 1 : t === 3 ? 2 : base === 0 ? 0 : 2;
      i++;
      continue;
    }
    let j = i;
    while (j < n && types[j] === 4) j++;
    const tb = i > 0 ? types[i - 1]! : base;
    const ta = j < n ? types[j]! : base;
    const before = tb === 3 ? 1 : tb;
    const after = ta === 3 ? 1 : ta;
    const d = before === after ? before : base;
    const fill = d === 1 ? 1 : base === 0 ? 0 : 2;
    for (let k = i; k < j; k++) out[k] = fill;
    i = j;
  }
  return mayCut;
}

const DIGIT = /\p{Nd}/u;
/** Bidi class AN: Arabic-Indic digits, separators and number signs. */
const ARABIC_NUMBER = /[\u0600-\u0605\u0660-\u0669\u066B\u066C\u06DD\u0890\u0891\u08E2\u{10D30}-\u{10D39}\u{10D40}-\u{10D49}\u{10E60}-\u{10E7E}]/u;
/** Characters of right-to-left scripts that are neutral to the bidi
 *  algorithm (classes ON, ET, ES: `۞`, `؎`, `٪`, ornaments). */
const RTL_NEUTRAL = /[\u0606\u0607\u0609\u060A\u060E\u060F\u066A\u06DE\u06E9\u07F6-\u07F9\uFB29\uFD40-\uFD4F\uFDCF\uFDFD-\uFDFF\u{1EEF0}\u{1EEF1}]/u;

function isNumber(cp: number): boolean {
  return (flagsOf(cp) & (F_ARABIC_NUMBER | F_DIGIT)) !== 0;
}
const MARK = /\p{M}/u;
/** The characters of no script whose bidi class is AL, a right-to-left
 *  letter: `؛`, `؟` and the tatweel `ـ`. Other Arabic punctuation (`،`,
 *  `﴾`) is neutral. These tables were drawn from Unicode 16 (a regular
 *  expression cannot ask for a bidi class). */
const RTL_PUNCTUATION = /[\u061B\u061F\u0640]/;

function wordRuns(text: string, start: number, end: number, faceFor: (cp: number) => number, dirs: Uint8Array, classes: Uint8Array, runs: TextRun[]): string | undefined {
  const first = runs.length;
  let script = '';
  let face = -1;
  let dir = -1;
  let from = start;
  const close = (to: number): void => {
    if (to > from) runs.push({ from, to, script: script || undefined, rtl: dir === 1, level: dir < 0 ? 0 : dir, face: face < 0 ? 0 : face });
  };
  for (let i = start; i < end; i++) {
    const here = i;
    let cp = text.charCodeAt(i);
    if (cp >= 0xd800 && cp < 0xdc00 && i + 1 < end) {
      const low = text.charCodeAt(i + 1);
      if (low >= 0xdc00 && low < 0xe000) {
        cp = 0x10000 + ((cp - 0xd800) << 10) + (low - 0xdc00);
        i++;
      }
    }
    if (cp < 0x20) {
      // Shaped as a space; a tab takes word spacing as a space does.
      if (cp === 0x09) classes[here] = CLASS_SPACE;
      continue;
    }
    const fl = flagsOf(cp);
    if ((fl & F_INVISIBLE) !== 0) {
      classes[here] = CLASS_INVISIBLE;
      if ((fl & F_RUN_BREAK) !== 0) {
        close(here);
        from = i + 1;
      }
      continue;
    }
    if (cp === 0x20) classes[here] = CLASS_SPACE;
    const f = faceFor(cp);
    if (f < 0) return `missing U+${cp.toString(16).toUpperCase().padStart(4, '0')}`;
    const s = scriptOf(cp);
    const d = dirs[here]!;
    const newScript = s !== '' && s !== script;
    const newFace = f !== face && face >= 0;
    const newDir = d !== dir && dir >= 0;
    if (newScript && script === '' && !newFace && !newDir) {
      // The characters so far had no script: they take this one.
      for (let r = first; r < runs.length; r++) if (runs[r]!.script === undefined && runs[r]!.level === d) runs[r] = { ...runs[r]!, script: s };
      script = s;
    } else if (newScript || newFace || newDir) {
      close(here);
      from = here;
      if (newScript) script = s;
    }
    face = f;
    dir = d;
  }
  close(end);
  for (let r = first; r < runs.length; r++) if (runs[r]!.script === '?') runs[r]!.script = undefined;
  return undefined;
}

/** The runs in the order they are drawn from left to right (UAX #9 rule
 *  L2 on runs). */
export function visualOrder(runs: readonly TextRun[]): TextRun[] {
  const levels = runs.map((r) => r.level);
  const order = runs.map((_, i) => i);
  const top = Math.max(0, ...levels);
  for (let level = top; level >= 1; level--) {
    for (let i = 0; i < order.length;) {
      if (levels[order[i]!]! < level) {
        i++;
        continue;
      }
      let j = i;
      while (j < order.length && levels[order[j]!]! >= level) j++;
      order.splice(i, j - i, ...order.slice(i, j).reverse());
      i = j;
    }
  }
  return order.map((i) => runs[i]!);
}
