/**
 * Arabic vowel-mark detection, ink-box caching and pixel-column ink-profile
 * comparison (`arabicMarks.ts`, #376, #445).
 */

import { measureInkBox, measureInkProfile, measureLanguageKey, measurementGeneration, type InkProfile } from '../measure/canvas.js';
import { fontEm } from '../measure/vertical.js';

/** The combining marks of Arabic vocalisation and Qurʾānic annotation:
 *  the honorific and Qurʾānic signs U+0610–U+061A, the ḥarakāt and their
 *  extensions U+064B–U+065F, the superscript (dagger) alef U+0670, the
 *  small high and low Qurʾānic marks U+06D6–U+06ED (the symbols and
 *  letters among them left out: U+06DD end of āya, U+06DE rubʿ el-ḥizb,
 *  U+06E5–U+06E6 small wāw and yāʾ, U+06E9 place of sajda), and the
 *  extended Arabic marks U+08CA–U+08FF (U+08E2, a format character, left
 *  out). */
export const ARABIC_MARK_RE = /[ؐ-ًؚ-ٰٟۖ-ۜ۟-۪ۤۧۨ-ۭ࣊-ࣣ࣡-ࣿ]/;

/** The marks among {@link ARABIC_MARK_RE} set under the letter: kasra,
 *  kasratan, hamza below, subscript alef, the dots and small letters below
 *  of other orthographies, the low Qurʾānic signs. */
const ARABIC_MARK_BELOW_RE = /[ٍِٕٖٜٟۣ۪ۭ࣏࣍-࣒ࣣࣦࣩ࣭-࣯ࣶࣹࣺ]/;

/** Arabic-script letters (and marks): what is estimated as Arabic. */
const ARABIC_SCRIPT_RE = /[؀-ۿݐ-ݿࡰ-ࣿﭐ-﷿ﹰ-﻿]/;

/** Fast bounding range for {@link ARABIC_MARK_RE}: native JIT regex scan
 *  that rejects non-Arabic lines in one pass (#2228). */
export const ARABIC_MARK_RANGE_RE = /[\u0610-\u08FF]/;

/** Whether `text` holds an Arabic vowel or Qurʾānic mark. Fast BMP
 *  code-point scan matching {@link ARABIC_MARK_RE} bit-for-bit (#2160). */
export function hasArabicMarks(text: string): boolean {
  const n = text.length;
  for (let i = 0; i < n; i++) {
    const c = text.charCodeAt(i);
    if (c >= 0x064b) {
      if (c <= 0x065f || c === 0x0670) return true;
      if (c >= 0x06d6 && c <= 0x08ff) {
        if (
          (c <= 0x06ed && c !== 0x06dd && c !== 0x06de && c !== 0x06e5 && c !== 0x06e6 && c !== 0x06e9) ||
          (c >= 0x08ca && c !== 0x08e2)
        ) return true;
      }
    } else if (((c - 0x0610) >>> 0) <= 0x0a) {
      return true;
    }
  }
  return false;
}

const ESTIMATE = {
  arabicAscent: 0.8,
  arabicDescent: 0.45,
  markAbove: 0.3,
  markBelow: 0.2,
  latinAscent: 0.75,
  latinDescent: 0.25,
} as const;

/** How far a word's ink reaches above and below the baseline, px. */
export interface Ink {
  ascent: number;
  descent: number;
}

/** A word of a line: where it is painted along the line, its ink, and
 *  whether it holds a vowel mark. */
export interface WordInk {
  x0: number;
  x1: number;
  ascent: number;
  descent: number;
  marked: boolean;
  /** What is painted and in which font, and how far it is moved off the
   *  baseline (up: positive), for its ink profile. */
  text: string;
  font: string;
  shift: number;
}

/** Ink boxes measured, per measuring language, font and text (#785). */
let inkCache = new Map<string, Map<string, Ink>>();
let inkEntries = 0;
const MAX_INK_ENTRIES = 500_000;
let inkScope: { language: string; font: string; words: Map<string, Ink> } | null = null;
let inkGeneration = -1;

/** Ink profiles painted, per measuring language, font and text (#2160). */
let profileCache = new Map<string, Map<string, InkProfile | null>>();
let profileEntries = 0;
let profileScope: { language: string; font: string; words: Map<string, InkProfile | null> } | null = null;
const MAX_PROFILE_ENTRIES = 50_000;

/** Drops the ink caches when the fonts changed since they were filled. */
export function currentInkCaches(): void {
  const generation = measurementGeneration();
  if (generation === inkGeneration) return;
  inkGeneration = generation;
  dropInkBoxes();
  dropProfiles();
}

function dropInkBoxes(): void {
  inkCache = new Map();
  inkEntries = 0;
  inkScope = null;
}

function dropProfiles(): void {
  profileCache = new Map();
  profileEntries = 0;
  profileScope = null;
}

function evictProfileQuarter(): void {
  let drop = MAX_PROFILE_ENTRIES >> 2;
  for (const [scopeKey, words] of profileCache) {
    if (drop <= 0) break;
    if (words.size <= drop) {
      drop -= words.size;
      profileEntries -= words.size;
      profileCache.delete(scopeKey);
      if (profileScope?.words === words) profileScope = null;
      continue;
    }
    for (const k of words.keys()) {
      words.delete(k);
      profileEntries--;
      if (--drop <= 0) break;
    }
  }
}

/** Whether `text` holds a mark set over its letter. */
function aboveMark(text: string): boolean {
  for (const ch of text) if (ARABIC_MARK_RE.test(ch) && !ARABIC_MARK_BELOW_RE.test(ch)) return true;
  return false;
}

/** The ink box of `text` set in `font`, px above and below the baseline:
 *  measured, else estimated (see `ESTIMATE`). */
export function inkBoxOf(text: string, font: string): Ink {
  return inkBoxOfIn(text, font, measureLanguageKey());
}

/** Returns the word->Ink map for `(font, language)`, reusing the active MRU scope. */
export function inkWordsFor(font: string, language: string): Map<string, Ink> {
  if (!inkScope || inkScope.font !== font || inkScope.language !== language) {
    const key = `${language}\u0000${font}`;
    let words = inkCache.get(key);
    if (!words) inkCache.set(key, (words = new Map()));
    inkScope = { language, font, words };
  }
  return inkScope.words;
}

export function inkBoxOfIn(text: string, font: string, language: string): Ink {
  const words = inkWordsFor(font, language);
  const cached = words.get(text);
  if (cached) return cached;
  if (inkEntries >= MAX_INK_ENTRIES) {
    dropInkBoxes();
    return inkBoxOfIn(text, font, language);
  }
  let ink: Ink | null = measureInkBox(text, font);
  if (!ink) {
    const em = fontEm(font);
    const marks = hasArabicMarks(text);
    if (ARABIC_SCRIPT_RE.test(text)) {
      ink = {
        ascent: em * (ESTIMATE.arabicAscent + (marks && aboveMark(text) ? ESTIMATE.markAbove : 0)),
        descent: em * (ESTIMATE.arabicDescent + (marks && ARABIC_MARK_BELOW_RE.test(text) ? ESTIMATE.markBelow : 0)),
      };
    } else {
      ink = { ascent: em * ESTIMATE.latinAscent, descent: em * ESTIMATE.latinDescent };
    }
  }
  words.set(text, ink);
  inkEntries++;
  return ink;
}

function profileOf(text: string, font: string, language: string): InkProfile | null {
  if (!profileScope || profileScope.font !== font || profileScope.language !== language) {
    const key = `${language}\u0000${font}`;
    let words = profileCache.get(key);
    if (!words) profileCache.set(key, (words = new Map()));
    profileScope = { language, font, words };
  }
  let profile = profileScope.words.get(text);
  if (profile === undefined) {
    if (profileEntries >= MAX_PROFILE_ENTRIES) {
      evictProfileQuarter();
      return profileOf(text, font, language);
    }
    profile = measureInkProfile(text, font);
    profileScope.words.set(text, profile);
    profileEntries++;
  }
  return profile;
}

/**
 * How much room the ink of `lower` and `upper` (the word over it on the line
 * above) take together where they stand over each other, px, column by column
 * (#445). Null when the words cannot be painted (no canvas): their boxes decide.
 */
export function profileNeedCoords(
  lx0: number,
  lx1: number,
  lText: string,
  lFont: string,
  lShift: number,
  ux0: number,
  ux1: number,
  uText: string,
  uFont: string,
  uShift: number,
  language: string,
): number | null {
  const lp = profileOf(lText, lFont, language);
  const up = profileOf(uText, uFont, language);
  if (!lp || !up) return null;
  const ls = lp.advance > 0 ? (lx1 - lx0) / lp.advance : 1;
  const us = up.advance > 0 ? (ux1 - ux0) / up.advance : 1;
  let need = -Infinity;
  for (let c = 0; c < lp.above.length; c++) {
    const a = lp.above[c]!;
    if (a === -Infinity) continue;
    const xa = lx0 + (lp.start + c) * ls;
    const xb = xa + ls;
    const from = Math.max(0, Math.floor((xa - ux0) / us - up.start));
    const to = Math.min(up.below.length - 1, Math.ceil((xb - ux0) / us - up.start));
    for (let k = from; k <= to; k++) {
      const b = up.below[k]!;
      if (b === -Infinity) continue;
      need = Math.max(need, a - lShift + b + uShift);
    }
  }
  return need === -Infinity ? 0 : need;
}
