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

export function scriptOf(cp: number): string {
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

/**
 * `text` in runs, or why it is left to Skia: `faceFor(cp)` gives the index
 * of the first face of the list that has `cp`, or -1. `rtl`: the
 * context's direction, for a run of no script.
 */
export function textRuns(text: string, faceFor: (cp: number) => number, rtl: boolean): TextRuns | string {
  const classes = new Uint8Array(text.length);
  const runs: TextRun[] = [];
  const dirs = levels(text, rtl);
  let at = 0;
  for (const word of canvasWords(text)) {
    const end = at + word.length;
    const why = wordRuns(text, at, end, faceFor, dirs, classes, runs);
    if (why) return why;
    at = end;
  }
  return { runs, classes };
}

/** Per UTF-16 unit, its bidi level (UAX #9, reduced to what shaping
 *  needs): 0 or 2 left to right, 1 right to left. */
function levels(text: string, rtl: boolean): Uint8Array {
  const base = rtl ? 1 : 0;
  // Types: 0 L, 1 R, 3 a number, 4 neutral.
  const types = new Uint8Array(text.length);
  let strong = base;
  for (let i = 0; i < text.length; i++) {
    const cp = text.codePointAt(i)!;
    const ch = String.fromCodePoint(cp);
    const s = scriptOf(cp);
    let t: number;
    if (ARABIC_NUMBER.test(ch)) t = 3;
    else if (DIGIT.test(ch)) t = strong === 0 ? 0 : 3; // W7: after L, a European number is L.
    else if (RTL_NEUTRAL.test(ch)) t = 4;
    else if (s === '?') t = (cp >= 0x10800 && cp < 0x11000) || (cp >= 0x1e800 && cp < 0x1f000) ? 1 : 0;
    else if (s !== '') t = RTL.has(s) ? 1 : 0;
    else if (MARK.test(ch)) t = i > 0 ? types[i - 1]! : 4; // W1
    else if (RTL_PUNCTUATION.test(ch)) t = 1;
    else if (NUMBER_SEPARATOR.test(ch) && i > 0 && types[i - 1] === 3 && i + 1 < text.length && isNumber(text.codePointAt(i + 1)!)) t = 3; // W4
    else t = 4;
    types[i] = t;
    if (cp > 0xffff) types[++i] = t;
    if (t === 0 || t === 1) strong = t;
  }
  const out = new Uint8Array(text.length);
  // A number counts as right to left beside a neutral (N1).
  const side = (t: number): number => (t === 3 ? 1 : t);
  for (let i = 0; i < text.length;) {
    const t = types[i]!;
    if (t !== 4) {
      out[i] = t === 1 ? 1 : t === 3 ? 2 : base === 0 ? 0 : 2;
      i++;
      continue;
    }
    let j = i;
    while (j < text.length && types[j] === 4) j++;
    const before = i > 0 ? side(types[i - 1]!) : base;
    const after = j < text.length ? side(types[j]!) : base;
    const d = before === after ? before : base;
    out.fill(d === 1 ? 1 : base === 0 ? 0 : 2, i, j);
    i = j;
  }
  return out;
}

const DIGIT = /\p{Nd}/u;
/** Bidi class AN: Arabic-Indic digits, separators and number signs. */
const ARABIC_NUMBER = /[\u0600-\u0605\u0660-\u0669\u066B\u066C\u06DD\u0890\u0891\u08E2\u{10D30}-\u{10D39}\u{10D40}-\u{10D49}\u{10E60}-\u{10E7E}]/u;
/** Characters of right-to-left scripts that are neutral to the bidi
 *  algorithm (classes ON, ET, ES: `۞`, `؎`, `٪`, ornaments). */
const RTL_NEUTRAL = /[\u0606\u0607\u0609\u060A\u060E\u060F\u066A\u06DE\u06E9\u07F6-\u07F9\uFB29\uFD40-\uFD4F\uFDCF\uFDFD-\uFDFF\u{1EEF0}\u{1EEF1}]/u;
/** A separator that joins the numbers on both sides of it (W4). */
const NUMBER_SEPARATOR = /[.,:/+\-\u060C]/;

function isNumber(cp: number): boolean {
  const ch = String.fromCodePoint(cp);
  return ARABIC_NUMBER.test(ch) || DIGIT.test(ch);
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
    const ch = String.fromCodePoint(cp);
    if (INVISIBLE.test(ch)) {
      classes[here] = CLASS_INVISIBLE;
      if (RUN_BREAK.test(ch)) {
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
