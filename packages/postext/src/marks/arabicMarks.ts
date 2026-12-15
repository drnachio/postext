/**
 * Arabic vowel marks (ḥarakāt, tashkīl) in a laid-out document (#376).
 *
 * The marks a vocalised text carries (fatḥa, ḍamma, kasra, tanwīn, sukūn,
 * shadda, the dagger alef, the Qurʾānic annotation signs) stack over and
 * under the letters, so the ink of a vocalised line reaches far past the
 * letters' own ascenders and descenders: a shadda with a fatḥa over a lām
 * stands about 1.3 em above the baseline in Amiri, a kasra under a final yāʾ
 * hangs about 0.7 em under it. The line pitch never changes for them, as
 * for the Chinese marks (`cjkMarks.ts`): they live in the leading. Two
 * things follow from that.
 *
 * - The renderers clip each column to its box (`columnClipRect`). The
 *   first line of a column may hold marks that rise above the column's top
 *   and the last one marks that hang under its foot; the clip takes them
 *   in. A line holding marks carries how far its ink reaches
 *   (`VDTLine.markInk`), measured once here, so every renderer reads the
 *   same extent without measuring (the PDF backend has no canvas).
 * - Where the marks of one line meet the ink of the line above or below,
 *   the paragraph is reported (`arabicMarksExceedLeading`). Two lines are
 *   compared word by word: a mark over a word of the lower line only
 *   collides with what hangs under the words of the upper line standing
 *   above it, which keeps tall marks on an alif from being reported against
 *   a descender at the other end of the line. Ink boxes are what the
 *   measurer gives (`TextMetrics.actualBoundingBox*`); without them (no
 *   canvas metrics) a word's box is estimated from its size and from the
 *   marks it holds. Two words whose boxes meet are painted and compared
 *   pixel column by pixel column (`profileNeed`, #445): a box only says
 *   how high a word's tallest mark rises and how low its deepest
 *   descender hangs, wherever they stand along it, and fully vocalised
 *   text set at its face's own line spacing has boxes that meet on
 *   nearly every line while its ink never does.
 *
 * A document without vowel marks is looked at once per line (one regular
 * expression test) and left as it was.
 */

import type { ContentWarning, VDTBlock, VDTDocument, VDTLine, VDTPage } from '../vdt.js';
import { measureInkBox, measureInkProfile, measureLanguageKey, measurementGeneration, type InkProfile } from '../measure/canvas.js';
import { fontEm } from '../measure/vertical.js';
import { segmentFont, segmentPositions } from './cjkMarks.js';
import { ridesWith, standsAsMade } from '../pipeline/build/passMade.js';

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
const ARABIC_MARK_RANGE_RE = /[\u0610-\u08FF]/;

/** Whether `text` holds an Arabic vowel or Qurʾānic mark. Fast BMP
 *  code-point scan matching {@link ARABIC_MARK_RE} bit-for-bit (#2160). */
export function hasArabicMarks(text: string): boolean {
  const n = text.length;
  for (let i = 0; i < n; i++) {
    const c = text.charCodeAt(i);
    if (((c - 0x0610) >>> 0) > 0x02ef) continue;
    if (
      (c >= 0x064b && c <= 0x065f) ||
      c === 0x0670 ||
      (c >= 0x0610 && c <= 0x061a) ||
      (c >= 0x06d6 && c <= 0x06ed && c !== 0x06dd && c !== 0x06de && c !== 0x06e5 && c !== 0x06e6 && c !== 0x06e9) ||
      (c >= 0x08ca && c <= 0x08ff && c !== 0x08e2)
    ) return true;
  }
  return false;
}

/**
 * Estimated ink of a word when the measurer gives no ink metrics, in em
 * of its font, above and below the baseline. Arabic letters: the Naskh
 * ascender of alif and lām and the descenders of rāʾ, nūn and yāʾ (about
 * the typographic ascender and descender of Noto Naskh Arabic, 1.07 and
 * 0.63 em, less the room those keep for marks); a mark over a letter adds
 * about a third of an em above it, one under it a fifth below. With the
 * marks of both sides the box is 1.75 em tall, Amiri's line spacing:
 * fully vocalised text set solid at that leading touches. Any other text:
 * a Latin face's ascender and descender.
 */
const ESTIMATE = {
  arabicAscent: 0.8,
  arabicDescent: 0.45,
  markAbove: 0.3,
  markBelow: 0.2,
  latinAscent: 0.75,
  latinDescent: 0.25,
} as const;

/** How far a word's ink reaches above and below the baseline, px. */
interface Ink {
  ascent: number;
  descent: number;
}

/** Ink boxes measured, per measuring language, font and text. They are
 *  kept from one document to the next (a book's chapters and rounds ask
 *  for the same words: clearing them each time was a third of Alf Layla's
 *  layout, #785) and dropped when a font is loaded or evicted
 *  (`measurementGeneration`, as the measurement cache does). */
let inkCache = new Map<string, Map<string, Ink>>();
let inkEntries = 0;
const MAX_INK_ENTRIES = 500_000;
/** The words of the language and font asked last: a line's words share
 *  them, and so the key of the two is built once per run of words (#1622). */
let inkScope: { language: string; font: string; words: Map<string, Ink> } | null = null;
/** The measurement generation the ink and profile caches hold. */
let inkGeneration = -1;

/** Drops the ink caches when the fonts changed since they were filled. */
function currentInkCaches(): void {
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

/** The ink box of `text` set in `font`, px above and below the baseline:
 *  measured, else estimated (see `ESTIMATE`). */
export function inkBoxOf(text: string, font: string): Ink {
  const language = measureLanguageKey();
  if (!inkScope || inkScope.font !== font || inkScope.language !== language) {
    const key = `${language}\u0000${font}`;
    let words = inkCache.get(key);
    if (!words) inkCache.set(key, (words = new Map()));
    inkScope = { language, font, words };
  }
  const cached = inkScope.words.get(text);
  if (cached) return cached;
  if (inkEntries >= MAX_INK_ENTRIES) {
    dropInkBoxes();
    return inkBoxOf(text, font);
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
  inkScope.words.set(text, ink);
  inkEntries++;
  return ink;
}

/** Whether `text` holds a mark set over its letter. */
function aboveMark(text: string): boolean {
  for (const ch of text) if (ARABIC_MARK_RE.test(ch) && !ARABIC_MARK_BELOW_RE.test(ch)) return true;
  return false;
}

/** A word of a line: where it is painted along the line, its ink, and
 *  whether it holds a vowel mark. */
interface WordInk {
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

type BlockLike = Parameters<typeof segmentPositions>[1];

/** A word of a line before its ink is asked for: measuring a word's ink
 *  is the dear part, and most words of a lightly vocalised text never
 *  stand over or under a mark (#1622). */
interface PlacedWord extends Omit<WordInk, 'ascent' | 'descent'> {
  ink?: Ink;
}

/** Fast check matching `text.trim() !== ''` without allocating a trimmed string. */
function hasNonSpace(text: string): boolean {
  const len = text.length;
  if (len === 0) return false;
  const c0 = text.charCodeAt(0);
  if (c0 > 0x20 && c0 !== 0xA0 && c0 < 0x1680) return true;
  return text.trim() !== '';
}

/** The words of a line where the renderers paint them, without their ink
 *  (see {@link lineWordInks}). `mayHaveMarks` may be false when the caller
 *  already knows the line holds no Arabic vowel marks. */
function linePlacedWords(line: VDTLine, block: BlockLike, mayHaveMarks = true): PlacedWord[] {
  const segments = line.segments;
  if (!segments || segments.length === 0) {
    if (!hasNonSpace(line.text)) return [];
    return [{ x0: line.bbox.x, x1: line.bbox.x + line.bbox.width, marked: mayHaveMarks && hasArabicMarks(line.text), text: line.text, font: block.fontString, shift: 0 }];
  }
  const { xs, widths } = segmentPositions(line, block);
  const len = segments.length;
  const order = line.order;
  if (order && order.length === len) {
    let x = xs[0] ?? line.bbox.x;
    for (let k = 0; k < len; k++) {
      const i = order[k]!;
      xs[i] = x;
      x += widths[i]!;
    }
  }
  const out: PlacedWord[] = [];
  for (let i = 0; i < len; i++) {
    const seg = segments[i]!;
    if (seg.kind !== 'text' || !hasNonSpace(seg.text)) continue;
    const x0 = xs[i]!;
    out.push({
      x0,
      x1: x0 + widths[i]!,
      marked: mayHaveMarks && hasArabicMarks(seg.text),
      text: seg.text,
      font: segmentFont(seg, block),
      shift: seg.baselineShift ?? 0,
    });
  }
  return out;
}

/** How far the word's ink rises above the line's baseline, px. */
function ascentOf(word: PlacedWord): number {
  return (word.ink ??= inkBoxOf(word.text, word.font)).ascent - word.shift;
}

/** How far the word's ink hangs under the line's baseline, px. */
function descentOf(word: PlacedWord): number {
  return (word.ink ??= inkBoxOf(word.text, word.font)).descent + word.shift;
}

/** The words of a line with their ink, at the x the renderers paint them
 *  (the flow order `VDTLine.order` followed when the line has one). Spaces,
 *  formulas, chips and swatches hold no Arabic and are left out. */
export function lineWordInks(line: VDTLine, block: BlockLike): WordInk[] {
  return linePlacedWords(line, block).map(({ ink: _ink, ...word }) => ({ ...word, ascent: ascentOf(word), descent: descentOf(word) }));
}

const round = (v: number): number => Math.round(v * 1000) / 1000;

/** Ink profiles painted, per measuring language, font and text (`null`:
 *  none could be), kept as the ink boxes are, with a scoped map and
 *  quarter-capacity FIFO eviction to avoid full-cache thrashing (#2160). */
let profileCache = new Map<string, Map<string, InkProfile | null>>();
let profileEntries = 0;
let profileScope: { language: string; font: string; words: Map<string, InkProfile | null> } | null = null;
const MAX_PROFILE_ENTRIES = 50_000;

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

function profileOf(word: PlacedWord): InkProfile | null {
  const language = measureLanguageKey();
  if (!profileScope || profileScope.font !== word.font || profileScope.language !== language) {
    const key = `${language}\u0000${word.font}`;
    let words = profileCache.get(key);
    if (!words) profileCache.set(key, (words = new Map()));
    profileScope = { language, font: word.font, words };
  }
  let profile = profileScope.words.get(word.text);
  if (profile === undefined) {
    if (profileEntries >= MAX_PROFILE_ENTRIES) {
      evictProfileQuarter();
      return profileOf(word);
    }
    profile = measureInkProfile(word.text, word.font);
    profileScope.words.set(word.text, profile);
    profileEntries++;
  }
  return profile;
}

/**
 * How much room the ink of `lower` and of `upper` (the word over it on the
 * line above) take together where they stand over each other, px: the
 * largest sum, column by column, of what rises above the lower word's
 * baseline and what hangs under the upper word's. A word's box only says
 * how high its tallest mark rises and how low its deepest descender
 * hangs, wherever they are along it: a shadda at one end of a word and a
 * yāʾ's tail at the other end of the word above are no collision. Null
 * when the words can't be painted (no canvas): their boxes decide.
 */
function profileNeed(lower: PlacedWord, upper: PlacedWord): number | null {
  const lp = profileOf(lower);
  const up = profileOf(upper);
  if (!lp || !up) return null;
  // A word painted wider or narrower than set (kashida, tracking) is
  // stretched to its box.
  const ls = lp.advance > 0 ? (lower.x1 - lower.x0) / lp.advance : 1;
  const us = up.advance > 0 ? (upper.x1 - upper.x0) / up.advance : 1;
  let need = -Infinity;
  for (let c = 0; c < lp.above.length; c++) {
    const a = lp.above[c]!;
    if (a === -Infinity) continue;
    const xa = lower.x0 + (lp.start + c) * ls;
    const xb = xa + ls;
    // The upper word's columns under this one.
    const from = Math.max(0, Math.floor((xa - upper.x0) / us - up.start));
    const to = Math.min(up.below.length - 1, Math.ceil((xb - upper.x0) / us - up.start));
    for (let k = from; k <= to; k++) {
      const b = up.below[k]!;
      if (b === -Infinity) continue;
      need = Math.max(need, a - lower.shift + b + upper.shift);
    }
  }
  return need === -Infinity ? 0 : need;
}

/** Two lines' ink may touch by this much (px) before they are reported:
 *  antialiasing, not a collision. */
const TOUCH_PX = 0.5;

/**
 * Set `VDTLine.markInk` on every line of the document that holds an
 * Arabic vowel mark, and report the paragraphs where those marks meet the
 * ink of a neighbouring line of their column (`arabicMarksExceedLeading`,
 * once per paragraph, on the lower line's paragraph). See the module
 * comment.
 */
/** What the check gave each column of a page that holds a mark, kept with
 *  the page (#1639): a page a build with tapes takes as the build before
 *  made it is not checked again. Its lines have their ink, and its
 *  warnings are these (they ride with the page: an edit before it moves
 *  the places they name). A column's lines meet only lines of the same
 *  column, so a page's answer is its own. */
const columnWarnings = new WeakMap<VDTPage, Map<number, ContentWarning[]>>();

/** The kept answer for the page of `block`, when both stand as made. */
function keptAnswer(doc: VDTDocument, block: VDTBlock): Map<number, ContentWarning[]> | undefined {
  if (block.pageIndex < 0 || !standsAsMade(block)) return undefined;
  const page = doc.pages[block.pageIndex];
  return page && standsAsMade(page) ? columnWarnings.get(page) : undefined;
}

interface SortedWords {
  sorted: PlacedWord[];
  maxX1: number[];
}

interface ColumnLine {
  line: VDTLine;
  block: VDTBlock;
  words: PlacedWord[] | undefined;
  em: number;
  hasMarked: boolean;
  allMarked: boolean;
  maxAbove: number;
  maxBelow: number;
  byX?: SortedWords;
}

/** `entry.words` sorted ascending by `x0` with prefix max `x1` for two-pointer
 *  x-overlap sweep (fast-paths already ascending LTR and descending RTL lines). */
function lineWordsByX(entry: ColumnLine): SortedWords {
  if (entry.byX) return entry.byX;
  const words = entry.words ?? (entry.words = linePlacedWords(entry.line, entry.block, entry.hasMarked));
  const n = words.length;
  let sorted: PlacedWord[];
  if (n <= 1) {
    sorted = words;
  } else {
    let asc = true;
    let desc = true;
    for (let i = 1; i < n; i++) {
      const prev = words[i - 1]!.x0;
      const cur = words[i]!.x0;
      if (cur < prev) asc = false;
      if (cur > prev) desc = false;
      if (!asc && !desc) break;
    }
    if (asc) sorted = words;
    else if (desc) {
      sorted = new Array<PlacedWord>(n);
      for (let i = 0; i < n; i++) sorted[i] = words[n - 1 - i]!;
    } else {
      sorted = words.slice().sort((x, y) => x.x0 - y.x0);
    }
  }
  const maxX1 = new Array<number>(n);
  let hi = -Infinity;
  for (let i = 0; i < n; i++) {
    const x1 = sorted[i]!.x1;
    if (x1 > hi) hi = x1;
    maxX1[i] = hi;
  }
  return (entry.byX = { sorted, maxX1 });
}

export function annotateArabicMarks(doc: VDTDocument): ContentWarning[] {
  // The document's vowel marks: none, and nothing is done.
  let any = false;
  for (let bi = 0; bi < doc.blocks.length && !any; bi++) {
    const block = doc.blocks[bi]!;
    if (block.type === 'resource' || !block.lines) continue;
    for (let li = 0; li < block.lines.length; li++) {
      const t = block.lines[li]!.text;
      if (ARABIC_MARK_RANGE_RE.test(t) && hasArabicMarks(t)) {
        any = true;
        break;
      }
    }
  }
  if (!any) return [];
  currentInkCaches();
  /** Lines of the columns that hold a marked line, with their words. */
  const columns = new Map<string, ColumnLine[] | { kept: ContentWarning[] }>();
  const marked = new Set<string>();
  /** The words and vertical mark envelope of lines holding a mark, placed once. */
  const placed = new Map<VDTLine, { words: PlacedWord[]; hasMarked: boolean; allMarked: boolean; maxAbove: number; maxBelow: number }>();
  for (const block of doc.blocks) {
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines) continue;
    if (keptAnswer(doc, block)) continue;
    for (const line of block.lines) {
      if (!hasArabicMarks(line.text)) continue;
      const words = linePlacedWords(line, block);
      let above = 0;
      let below = 0;
      let hasMarked = false;
      let allMarked = words.length > 0;
      for (const w of words) {
        if (!w.marked) {
          allMarked = false;
          continue;
        }
        hasMarked = true;
        above = Math.max(above, ascentOf(w));
        below = Math.max(below, descentOf(w));
      }
      placed.set(line, { words, hasMarked, allMarked, maxAbove: above, maxBelow: below });
      // A line of a page kept from the build before has its ink (#1639).
      if ((above > 0 || below > 0) && !standsAsMade(line)) line.markInk = { above: round(above), below: round(below) };
      if (block.pageIndex >= 0) marked.add(`${block.pageIndex}:${block.columnIndex}`);
    }
  }
  for (const block of doc.blocks) {
    if (block.type === 'resource' || block.designOverlay || block.hidden || !block.lines || block.pageIndex < 0) continue;
    const key = `${block.pageIndex}:${block.columnIndex}`;
    // A column of a page with a kept answer takes its place among the
    // columns where its first block stands, as it did when it was checked.
    const answer = keptAnswer(doc, block);
    if (answer) {
      const kept = answer.get(block.columnIndex);
      if (kept && !columns.has(key)) columns.set(key, { kept });
      continue;
    }
    if (!marked.has(key)) continue;
    let column = columns.get(key);
    if (!column) columns.set(key, (column = []));
    if (!Array.isArray(column)) continue;
    const em = fontEm(block.fontString);
    for (const line of block.lines) {
      const p = placed.get(line);
      if (p) {
        column.push({ line, block, words: p.words, em, hasMarked: p.hasMarked, allMarked: p.allMarked, maxAbove: p.maxAbove, maxBelow: p.maxBelow });
      } else {
        column.push({ line, block, words: undefined, em, hasMarked: false, allMarked: false, maxAbove: 0, maxBelow: 0 });
      }
    }
  }

  const warnings: ContentWarning[] = [];
  const reported = new Set<VDTBlock>();
  for (const [key, column] of columns) {
    if (!Array.isArray(column)) {
      warnings.push(...column.kept);
      continue;
    }
    // What this column gives is kept with its page.
    const from = warnings.length;
    const [pageIndex, columnIndex] = key.split(':').map(Number) as [number, number];
    const page = doc.pages[pageIndex];
    column.sort((a, b) => a.line.baseline - b.line.baseline);
    for (let i = 1; i < column.length; i++) {
      const a = column[i - 1]!;
      const b = column[i]!;
      if (reported.has(b.block)) continue;
      if (!a.hasMarked && !b.hasMarked) continue;
      const pitch = b.line.baseline - a.line.baseline;
      if (pitch <= 0) continue;
      const threshold = pitch + TOUCH_PX;
      // Line-level vertical envelope short-circuit when every word on both
      // lines already has its ink measured in pass 1 (#2160).
      if (a.allMarked && b.allMarked && b.maxAbove + a.maxBelow <= threshold) continue;
      const upperOrder = lineWordsByX(a);
      const lowerOrder = lineWordsByX(b);
      const uWords = upperOrder.sorted;
      const uMaxX1 = upperOrder.maxX1;
      const lWords = lowerOrder.sorted;
      let need = 0;
      let uStart = 0;
      for (let l = 0; l < lWords.length; l++) {
        const lower = lWords[l]!;
        if (lower.x1 <= lower.x0) continue;
        while (uStart < uWords.length && uMaxX1[uStart]! <= lower.x0) uStart++;
        if (!a.hasMarked && !lower.marked) continue;
        for (let u = uStart; u < uWords.length; u++) {
          const upper = uWords[u]!;
          if (upper.x0 >= lower.x1) break;
          if (upper.x1 <= lower.x0 || upper.x1 <= upper.x0) continue;
          if (!lower.marked && !upper.marked) continue;
          const boxes = ascentOf(lower) + descentOf(upper);
          if (boxes <= threshold) continue;
          need = Math.max(need, profileNeed(lower, upper) ?? boxes);
        }
      }
      if (need <= threshold) continue;
      reported.add(b.block);
      const block = b.block;
      const sourceStart = block.sourceStart ?? block.lines[0]?.sourceStart;
      warnings.push({
        kind: 'arabicMarksExceedLeading',
        text: b.line.text,
        lineHeightEm: round(pitch / b.em),
        neededEm: round(need / b.em),
        ...(sourceStart !== undefined ? { sourceStart } : {}),
        ...(block.sourceEnd !== undefined ? { sourceEnd: block.sourceEnd } : {}),
        pageIndex: block.pageIndex,
      });
    }
    if (page) {
      const given = warnings.slice(from);
      let answer = columnWarnings.get(page);
      if (!answer) columnWarnings.set(page, (answer = new Map()));
      answer.set(columnIndex, given);
      ridesWith(page, given);
    }
  }
  return warnings;
}

/** How far the vowel marks of a column's lines reach above `y0` (its top)
 *  and below `y1` (its foot), px (`VDTLine.markInk`; 0 when they stay
 *  inside). */
export function markInkOverhang(blocks: readonly VDTBlock[], y0: number, y1: number): [number, number] {
  let above = 0;
  let below = 0;
  for (const block of blocks) {
    if (block.hidden || !block.lines) continue;
    for (const line of block.lines) {
      const ink = line.markInk;
      if (!ink) continue;
      above = Math.max(above, y0 - (line.baseline - ink.above));
      below = Math.max(below, line.baseline + ink.below - y1);
    }
  }
  return [above, below];
}
