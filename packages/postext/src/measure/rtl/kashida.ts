/**
 * Kashida justification (#375, arabic-typography §3). A justified line of
 * Arabic text is not letter-spaced (its letters join); it is stretched in
 * its word spaces and by elongating joins inside words, with tatweels
 * (U+0640, ـ) inserted between two connected letters. Fonts draw a run of
 * them as one stroke (Amiri's `rlig` turns one to seven into a curved
 * kashida of that length), so a kashida comes in whole tatweels.
 *
 * Two stages:
 * - Breaking: each Arabic word box carries its kashida capacity as stretch
 *   (`kashidaCapacity`: points × the longest elongation a point may take),
 *   so Knuth–Plass knows a line of Arabic words can widen there and picks
 *   its breaks accordingly.
 * - Setting (`justifyLinesWithKashida`): once the breaks are made, every
 *   justified line but the last fills its slack with tatweels first — one
 *   whole tatweel at a time, best points first, round after round, each
 *   word measured again whole with its tatweels — and leaves the remainder,
 *   less than one tatweel, to its word spaces, which renderers widen as on
 *   any justified line. So the word spaces keep close to their natural
 *   width, the Naskh norm.
 *
 * Where the points are and how good they are: `kashidaPatterns.ts` (the
 * raqim-kashida rules). One point per word by default (`perWord`), the
 * best-ranked one, the later of two that rank alike ("towards the end of
 * the word", the Microsoft rule). A word holding a tatweel the author typed
 * is elongated there and nowhere else.
 *
 * The inserted tatweels are in the segment's text, so every renderer paints
 * them as text, shaped with the word; `VDTLineSegment.kashida` lists where
 * they are, so plain text, source maps, links and extraction leave them out
 * (`writtenText`), and `VDTLine.kashida` counts them.
 */

import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import { findKashidaPoints, kashidaPatternSet, type KashidaPatternSetName } from './kashidaPatterns.js';
import { joiningScriptIn } from './joining.js';
import { justifiedSpaceRatios } from '../spaceRatios.js';
import { joiningTypeOf } from '../../writing/bidi.js';
import { RAGGED_SPACE_RATIO } from '../../knuthPlass/constants.js';
import type { ResolvedBodyTextConfig } from '../../types.js';
import { resolvedKashida } from '../../defaults/text/bodyText.js';

export const TATWEEL = 'ـ';

/** Kashida justification as the measurer applies it
 *  (`MeasureBlockOptions.kashida`). */
export interface KashidaOptions {
  patterns: KashidaPatternSetName;
  /** Most points elongated in one word. */
  perWord: number;
  /** Longest elongation at one point, px (whole tatweels within it). */
  maxLengthPx: number;
}

/** The pattern set a body font takes when `kashidaPatterns` is `'auto'`:
 *  none for a Ruqʿa or Dīwānī face, whose letters do not elongate (Aref
 *  Ruqaa); the Nastaʿlīq rules for a Nastaʿlīq face; Naskh otherwise. */
export function patternsForFont(fontFamily: string): KashidaPatternSetName | undefined {
  if (/ruq[ʿ']?a|diwani|dīwānī/i.test(fontFamily)) return undefined;
  if (/nasta[ʿ']?l[iī]q/i.test(fontFamily)) return 'nastaliq';
  return 'naskh';
}

/** The measurer's kashida options for text set in `fontString` at
 *  `fontSizePx` under `bodyText`, or `undefined` when it takes none
 *  (kashida off, or a face whose letters do not elongate). */
export function kashidaMeasureOptions(
  bodyText: Pick<ResolvedBodyTextConfig, 'kashida' | 'kashidaPatterns' | 'kashidaPerWord' | 'kashidaMaxLength'>,
  fontString: string,
  fontSizePx: number,
): KashidaOptions | undefined {
  const k = resolvedKashida(bodyText);
  if (!k) return undefined;
  const patterns = k.patterns === 'auto' ? patternsForFont(fontString) : k.patterns;
  if (!patterns || k.maxLength <= 0) return undefined;
  return { patterns, perWord: k.perWord, maxLengthPx: k.maxLength * fontSizePx };
}

/** A point chosen in a word: where the tatweels go (UTF-16 offset in the
 *  word as written) and its rank. */
export interface ChosenPoint {
  offset: number;
  priority: number;
}

const chosenCaches = new Map<string, Map<string, readonly ChosenPoint[]>>();
let chosenEntries = 0;
let lastChosenScope: { patterns: KashidaPatternSetName; perWord: number; map: Map<string, readonly ChosenPoint[]> } | null = null;
const CHOSEN_CACHE_LIMIT = 400_000;

export function chosenCacheFor(patterns: KashidaPatternSetName, perWord: number): Map<string, readonly ChosenPoint[]> {
  if (lastChosenScope !== null && lastChosenScope.patterns === patterns && lastChosenScope.perWord === perWord) {
    return lastChosenScope.map;
  }
  const key = `${patterns}:${perWord}`;
  let map = chosenCaches.get(key);
  if (map === undefined) {
    map = new Map();
    chosenCaches.set(key, map);
  }
  lastChosenScope = { patterns, perWord, map };
  return map;
}

/** Whether `text[i]` is a tatweel the author typed as an elongation: one
 *  that carries no mark (a tatweel under a mark seats it). */
function bareTatweelAt(text: string, i: number): boolean {
  if (text[i] !== TATWEEL) return false;
  const next = text.codePointAt(i + 1);
  return next === undefined || joiningTypeOf(next) !== 'T';
}

/** The points of `word` that take its kashidas, best first: at most
 *  `perWord`, ranked by priority and, between equals, the later one. A word
 *  with a tatweel the author typed takes it alone (after the run it
 *  starts). */
export function chosenKashidaPoints(word: string, patterns: KashidaPatternSetName, perWord: number): readonly ChosenPoint[] {
  let byWord = chosenCacheFor(patterns, perWord);
  const hit = byWord.get(word);
  if (hit !== undefined) return hit;
  let out: ChosenPoint[];
  const typed = word.indexOf(TATWEEL);
  let bare = -1;
  for (let i = typed; i >= 0 && i < word.length; i = word.indexOf(TATWEEL, i + 1)) {
    if (bareTatweelAt(word, i)) {
      bare = i;
      break;
    }
  }
  if (bare >= 0) {
    let end = bare;
    while (word[end] === TATWEEL) end++;
    out = [{ offset: end, priority: 9 }];
  } else {
    const all = findKashidaPoints(word, kashidaPatternSet(patterns));
    if (perWord === 1) {
      let bestOffset = -1;
      let bestPriority = -1;
      for (let i = 0; i < all.length; i++) {
        const p = all[i]!;
        if (p.priority > bestPriority || (p.priority === bestPriority && p.offset > bestOffset)) {
          bestPriority = p.priority;
          bestOffset = p.offset;
        }
      }
      out = bestOffset >= 0 ? [{ offset: bestOffset, priority: bestPriority }] : [];
    } else {
      all.sort((a, b) => b.priority - a.priority || b.offset - a.offset);
      out = [];
      for (let i = 0; i < all.length; i++) {
        if (out.length >= perWord) break;
        const p = all[i]!;
        let dup = false;
        for (let j = 0; j < out.length; j++) if (out[j]!.offset === p.offset) { dup = true; break; }
        if (!dup) out.push({ offset: p.offset, priority: p.priority });
      }
    }
  }
  if (chosenEntries >= CHOSEN_CACHE_LIMIT) {
    chosenCaches.clear();
    chosenEntries = 0;
    lastChosenScope = null;
    byWord = chosenCacheFor(patterns, perWord);
  }
  byWord.set(word, out);
  chosenEntries++;
  return out;
}

/** Whether a segment's structural flags allow kashida elongation (caller
 *  checks joining script / cached points). */
function elongatableShape(seg: VDTLineSegment): boolean {
  return seg.kind === 'text' && !seg.inserted && seg.refResourceId === undefined && seg.footnoteId === undefined
    && !seg.chip && !seg.mathRender;
}

/** How far kashidas can widen a word (px): its points times the whole
 *  tatweels one point may take, `tatweelPx` each. 0 for a word with no
 *  point (Latin, digits, a lone letter). The breaker's stretch of the
 *  word's box. */
export function kashidaCapacity(word: string, options: KashidaOptions, tatweelPx: number): number {
  if (tatweelPx <= 0 || !joiningScriptIn(word)) return 0;
  const units = Math.floor(options.maxLengthPx / tatweelPx + 1e-6);
  if (units <= 0) return 0;
  return chosenKashidaPoints(word, options.patterns, options.perWord).length * units * tatweelPx;
}

/** A segment's text as written: its text without the tatweels kashida
 *  justification inserted (see `VDTLineSegment.kashida`). */
export function writtenText(seg: Pick<VDTLineSegment, 'text' | 'kashida'>): string {
  const at = seg.kashida;
  if (!at || at.length === 0) return seg.text;
  // The text between the tatweels, slice by slice (#1631). The places are
  // read in order, and one that does not follow the last (or lies past the
  // text) ends the reading, as a walk character by character did.
  const text = seg.text;
  let out = '';
  let from = 0;
  for (let k = 0; k < at.length; k++) {
    const i = at[k]!;
    if (i < from || i >= text.length) break;
    out += text.slice(from, i);
    from = i + 1;
  }
  return out + text.slice(from);
}

/** Apply recorded tatweel insertion offsets (in insertion order) to a
 *  segment's styled runs, once the winning tatweel count is final. */
function applyRunsTatweels(runs: NonNullable<VDTLineSegment['runs']>, offsets: readonly number[]): NonNullable<VDTLineSegment['runs']> {
  let out = runs;
  for (let oi = 0; oi < offsets.length; oi++) {
    const offset = offsets[oi]!;
    // The tatweel joins the run of the letter before it.
    let pos = 0;
    let placed = false;
    out = out.map((r) => {
      const start = pos;
      pos += r.text.length;
      if (placed || offset <= start || offset > pos) return r;
      placed = true;
      return { ...r, text: r.text.slice(0, offset - start) + TATWEEL + r.text.slice(offset - start) };
    });
  }
  return out;
}

interface SegTrial {
  segIdx: number;
  orig: VDTLineSegment;
  text: string;
  width: number;
  kashida: number[];
  runInserts: number[] | undefined;
  changed: boolean;
}

interface Candidate {
  seg: number;
  trial: SegTrial;
  /** Offset in the segment's text as written. */
  offset: number;
  priority: number;
  /** Width of one tatweel in this segment's font. */
  unit: number;
  /** Tatweels inserted so far, and the most it may take. */
  count: number;
  max: number;
  done: boolean;
}

/**
 * Fill `width` px of slack on a line's segments with kashidas: whole
 * tatweels, one at a time, the best points first and round after round (a
 * second tatweel on a point only once every point that could take one has
 * one), each word measured again whole (`widthOf`) after each, and none
 * that would overfill the slack. Returns the segments (copies where
 * elongated) and how many tatweels went in, or null when none did.
 */
export function distributeKashida(
  segments: readonly VDTLineSegment[],
  width: number,
  options: KashidaOptions,
  widthOf: (seg: VDTLineSegment, text: string) => number,
): { segments: VDTLineSegment[]; added: number; count: number } | null {
  if (width <= 0) return null;
  const EPS = 1e-6;
  const cands: Candidate[] = [];
  const trials: SegTrial[] = [];
  let cachedFontStr: string | undefined;
  let cachedBold = false;
  let cachedItalic = false;
  let hasCachedFont = false;
  let cachedUnit = 0;
  let cachedMax = 0;
  let byWord = chosenCacheFor(options.patterns, options.perWord);
  for (let i = 0; i < segments.length; i++) {
    const seg = segments[i]!;
    if (!elongatableShape(seg)) continue;
    const word = seg.kashida && seg.kashida.length > 0 ? writtenText(seg) : seg.text;
    let pts = byWord.get(word);
    if (pts === undefined) {
      if (!joiningScriptIn(seg.text)) continue;
      pts = chosenKashidaPoints(word, options.patterns, options.perWord);
      byWord = chosenCacheFor(options.patterns, options.perWord);
    } else if (pts.length > 0 && pts[0]!.priority === 9 && !joiningScriptIn(seg.text)) {
      // Priority 9 is a bare typed tatweel, which can match a non-joining word.
      continue;
    }
    if (pts.length === 0) continue;
    const fs = seg.fontString;
    const bold = !!seg.bold;
    const italic = !!seg.italic;
    let unit: number;
    let max: number;
    if (hasCachedFont && fs === cachedFontStr && bold === cachedBold && italic === cachedItalic) {
      unit = cachedUnit;
      max = cachedMax;
    } else {
      unit = widthOf(seg, TATWEEL);
      max = unit > 0 ? Math.floor(options.maxLengthPx / unit + EPS) : 0;
      cachedFontStr = fs;
      cachedBold = bold;
      cachedItalic = italic;
      hasCachedFont = true;
      cachedUnit = unit;
      cachedMax = max;
    }
    if (max <= 0 || unit > width + EPS) continue;
    const trial: SegTrial = {
      segIdx: i,
      orig: seg,
      text: seg.text,
      width: seg.width,
      kashida: seg.kashida ? seg.kashida.slice().sort((a, b) => a - b) : [],
      runInserts: seg.runs ? [] : undefined,
      changed: false,
    };
    trials.push(trial);
    for (let j = 0; j < pts.length; j++) {
      const p = pts[j]!;
      cands.push({ seg: i, trial, offset: p.offset, priority: p.priority, unit, count: 0, max, done: false });
    }
  }
  if (cands.length === 0) return null;
  // Best first; between equals, the one nearer the line's end.
  cands.sort((a, b) => b.priority - a.priority || b.seg - a.seg || b.offset - a.offset);

  let remaining = width;
  let count = 0;
  for (let progressed = true; progressed;) {
    progressed = false;
    for (let ci = 0; ci < cands.length; ci++) {
      const c = cands[ci]!;
      if (c.done || c.count >= c.max) continue;
      if (c.unit > remaining + EPS) continue;
      const st = c.trial;
      // Where the point stands in the text now: past the tatweels already
      // inserted before it, and after this point's own.
      let at = c.offset;
      const ks = st.kashida;
      for (let ki = 0; ki < ks.length; ki++) if (ks[ki]! < at) at++;
      const nextText = st.text.slice(0, at) + TATWEEL + st.text.slice(at);
      const w = widthOf(st.orig, nextText);
      const delta = w - st.width;
      if (delta <= 0 || delta > remaining + EPS) {
        c.done = true;
        continue;
      }
      st.text = nextText;
      st.width = w;
      st.changed = true;
      // Shift existing offsets >= at by +1 and insert `at`, keeping `ks` sorted.
      let ins = ks.length;
      for (let ki = ks.length - 1; ki >= 0; ki--) {
        if (ks[ki]! >= at) {
          ks[ki + 1] = ks[ki]! + 1;
          ins = ki;
        } else {
          break;
        }
      }
      ks[ins] = at;
      if (st.runInserts !== undefined) st.runInserts.push(at);
      remaining -= delta;
      c.count++;
      count++;
      progressed = true;
    }
  }
  if (count === 0) return null;
  const out = segments.slice();
  for (let ti = 0; ti < trials.length; ti++) {
    const st = trials[ti]!;
    if (!st.changed) continue;
    const runs = st.orig.runs && st.runInserts ? applyRunsTatweels(st.orig.runs, st.runInserts) : undefined;
    out[st.segIdx] = { ...st.orig, text: st.text, width: st.width, kashida: st.kashida, ...(runs ? { runs } : {}) };
  }
  return { segments: out, added: width - remaining, count };
}

/** How far a line's word spaces widen before its kashidas take the rest
 *  of its slack: a quarter of their width, alreq's and Nemeth's advice to
 *  combine both levers (spaces alone open rivers, kashidas alone crowd the
 *  line with elongations). Whatever the kashidas leave, under one tatweel,
 *  goes to the spaces too. */
const SPACE_SHARE = 1.25;

/**
 * Kashida justification of a paragraph's lines (see the module comment):
 * every justified line but the last one, with its slack against
 * `lineWidth(i)` (the measure less its indent), takes its kashidas, then
 * its word spaces are measured again (`justifiedSpaceRatio`). A line whose
 * spaces would still stretch past the point where the pipeline sets it
 * ragged (`raggedLooseLines`) is left as it is, ragged lines take none.
 * Lines are replaced, never mutated.
 */
export function justifyLinesWithKashida(
  lines: VDTLine[],
  lineWidth: (index: number) => number,
  normalSpaceWidth: number,
  options: KashidaOptions,
  widthOf: (seg: VDTLineSegment, text: string) => number,
): void {
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    if (line.isLastLine || line.ragged || !line.segments || line.wordOverflow) continue;
    const target = lineWidth(i);
    const segs = line.segments;
    let natural = 0;
    let spaceCount = 0;
    for (let s = 0; s < segs.length; s++) {
      const seg = segs[s]!;
      natural += seg.width;
      if (seg.kind === 'space') spaceCount++;
    }
    // The word spaces open up a little first (to `SPACE_SHARE` of their
    // width); the kashidas take what is beyond.
    const spaceShare = spaceCount * normalSpaceWidth * (SPACE_SHARE - 1);
    const done = distributeKashida(segs, target - natural - spaceShare, options, widthOf);
    if (!done) continue;
    const ratios = justifiedSpaceRatios(done.segments, target, normalSpaceWidth);
    const ratio = ratios.justifiedSpaceRatio;
    // Without the kashidas the pipeline would set this line ragged; it
    // still would with them: leave it to that.
    if (ratio !== undefined && ratio > RAGGED_SPACE_RATIO) continue;
    // The ratios of the line as it stood give way to the stretched one's.
    const { justifiedSpaceLimitRatio: _before, ...unstretched } = line;
    void _before;
    lines[i] = {
      ...unstretched,
      segments: done.segments,
      bbox: { ...line.bbox, width: natural + done.added },
      ...ratios,
      kashida: done.count,
    };
  }
}
