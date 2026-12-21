/**
 * The JavaScript side of the WebAssembly line breaker (rust/crates/wasm):
 * the call `computeBreakpoints(items, options)` makes, answered by the Rust
 * engine. A paragraph is written straight into buffers the module owns,
 * nine f64 per item, and the breaks are read back the same way; nothing is
 * serialised and nothing is allocated per paragraph once the buffers have
 * grown.
 */

import type { KPItem, KPOptions } from '../types.js';
import { DEFAULT_CONSECUTIVE_HYPHEN_DEMERIT, DEFAULT_FITNESS_CLASS_DEMERIT } from '../constants.js';
import { LineEdges, isMonosyllable } from '../breakpoints/edges.js';
import { hyphenRulesFor } from '../breakpoints/rules.js';

/** What the module exports (`rust/crates/wasm/src/linebreak.rs`). */
interface LineBreakExports {
  memory: WebAssembly.Memory;
  lb_new(): number;
  lb_items(ctx: number, count: number): number;
  lb_widths(ctx: number, count: number): number;
  lb_avoid(ctx: number, count: number): number;
  lb_fixed(ctx: number, count: number): number;
  lb_set_options(
    ctx: number,
    uniformFrom: number,
    normalSpaceWidth: number,
    maxStretchRatio: number,
    consecutiveHyphenDemerit: number,
    fitnessClassDemerit: number,
    runtPenalty: number,
    runtMinWidth: number,
    looseness: number,
    trackingPerChar: number,
    raggedStretch: number,
    hyphenationZone: number,
    flags: number,
  ): void;
  lb_set_stacks(ctx: number, on: number, demerits: number): void;
  lb_set_hyphen_rules(ctx: number, ladderRun: number, ladderDemerits: number, lastWordDemerits: number, extraHyphenPenalty: number): void;
  lb_edges(ctx: number, count: number): number;
  lb_break(ctx: number): number;
  lb_breaks(ctx: number): number;
}

/** f64 per staged item: kind, width, stretch, shrink, penalty, flags,
 *  chars, post width, post chars. */
const STRIDE = 9;
const FLAGGED = 1;
const ZONED = 2;
const NO_TRACKING = 4;
const WORD_SPACE = 8;

export type Breaker = (items: KPItem[], options: KPOptions) => number[];

/** The line edges of a paragraph as the module compares them (#1463):
 *  each text an id (0 for none), equal texts equal ids, and a word's id
 *  carries in its low bit whether it is a monosyllable. Nine rows of
 *  `n + 1`: by break `k`, the end word, end characters and their reaches;
 *  by `k + 1` (0: the paragraph's first line), the start word, start
 *  characters and their reaches; and where item `k` starts in the
 *  paragraph's text (`LineEdges.lineLength`). */
export function writeEdges(
  rows: Uint32Array,
  base: number,
  n: number,
  edges: LineEdges,
  words: Map<string, number>,
  chars: Map<string, number>,
): void {
  const row = n + 1;
  const r0 = base;
  const r1 = r0 + row;
  const r2 = r1 + row;
  const r3 = r2 + row;
  const r4 = r3 + row;
  const r5 = r4 + row;
  const r6 = r5 + row;
  const r7 = r6 + row;
  const r8 = r7 + row;
  words.clear();
  chars.clear();
  try {
    // Trailing column n of rows 0..3 is never written in the k < n loop.
    rows[r0 + n] = 0;
    rows[r1 + n] = 0;
    rows[r2 + n] = 0;
    rows[r3 + n] = 0;
    for (let k = 0; k < n; k++) {
      const e = edges.end(k);
      const w = e.word;
      let wid = 0;
      if (w !== '') {
        let id = words.get(w);
        if (id === undefined) {
          id = ((words.size + 1) << 1) | (isMonosyllable(w) ? 1 : 0);
          words.set(w, id);
        }
        wid = id;
      }
      const c = e.chars;
      let cid = 0;
      if (c !== '') {
        let id = chars.get(c);
        if (id === undefined) {
          id = chars.size + 1;
          chars.set(c, id);
        }
        cid = id;
      }
      rows[r0 + k] = wid;
      rows[r1 + k] = cid;
      rows[r2 + k] = e.wordReach;
      rows[r3 + k] = e.charsReach;
    }
    for (let k = -1; k < n; k++) {
      const e = edges.start(k);
      const w = e.word;
      let wid = 0;
      if (w !== '') {
        let id = words.get(w);
        if (id === undefined) {
          id = ((words.size + 1) << 1) | (isMonosyllable(w) ? 1 : 0);
          words.set(w, id);
        }
        wid = id;
      }
      const c = e.chars;
      let cid = 0;
      if (c !== '') {
        let id = chars.get(c);
        if (id === undefined) {
          id = chars.size + 1;
          chars.set(c, id);
        }
        cid = id;
      }
      const col = k + 1;
      rows[r4 + col] = wid;
      rows[r5 + col] = cid;
      rows[r6 + col] = e.wordReach;
      rows[r7 + col] = e.charsReach;
    }
    for (let k = 0; k <= n; k++) rows[r8 + k] = edges.offset(k);
  } finally {
    words.clear();
    chars.clear();
  }
}

/** A line breaker over an instance of the module. The single-pass
 *  variant is only used for the line-break research corpus. */
export function wasmBreaker(instance: WebAssembly.Instance, single = false): Breaker {
  const x = instance.exports as unknown as LineBreakExports;
  const ctx = x.lb_new();
  // Cached whole-memory views, refreshed only when linear memory grows
  // (which detaches the previous ArrayBuffer). Steady-state calls allocate
  // zero TypedArray views.
  let memBuf: ArrayBuffer | null = null;
  let f64View!: Float64Array;
  let u32View!: Uint32Array;
  const refreshViews = (): void => {
    const buf = x.memory.buffer;
    if (buf !== memBuf) {
      memBuf = buf;
      f64View = new Float64Array(buf);
      u32View = new Uint32Array(buf);
    }
  };
  const edgeWords = new Map<string, number>();
  const edgeChars = new Map<string, number>();

  return (items, options) => {
    const n = items.length;
    const itemsPtr = x.lb_items(ctx, n);
    refreshViews();
    const rows = f64View;
    for (let i = 0, o = itemsPtr >>> 3; i < n; i++, o += STRIDE) {
      const it = items[i]!;
      rows[o + 1] = it.width;
      if (it.type === 'glue') {
        rows[o] = 1;
        rows[o + 2] = it.stretch;
        rows[o + 3] = it.shrink;
        rows[o + 4] = it.breakDemerits ?? 0;
        rows[o + 5] = it.sourceIndex >= 0 ? WORD_SPACE : 0;
        rows[o + 6] = 0;
        rows[o + 7] = 0;
        rows[o + 8] = 0;
      } else if (it.type === 'box') {
        rows[o] = 0;
        rows[o + 2] = it.stretch ?? 0;
        rows[o + 3] = 0;
        rows[o + 4] = 0;
        rows[o + 5] = it.noTracking ? NO_TRACKING : 0;
        rows[o + 6] = it.chars ?? 0;
        rows[o + 7] = 0;
        rows[o + 8] = 0;
      } else {
        rows[o] = 2;
        rows[o + 2] = 0;
        rows[o + 3] = 0;
        rows[o + 4] = it.penalty;
        rows[o + 5] = (it.flagged ? FLAGGED : 0) | (it.zoned ? ZONED : 0);
        rows[o + 6] = it.chars ?? 0;
        rows[o + 7] = (it.postWidth ?? 0) + (it.postShift ?? 0);
        rows[o + 8] = it.postChars ?? 0;
      }
    }
    // The measure, line by line until it is uniform (every line a
    // paragraph of these items could have, when it never is).
    const uniform = options.lineWidthUniformFrom;
    const lines = (uniform ?? n) + 1;
    const widthsPtr = x.lb_widths(ctx, lines);
    refreshViews();
    const widths = f64View;
    const wbase = widthsPtr >>> 3;
    for (let l = 0; l < lines; l++) widths[wbase + l] = options.lineWidth(l);
    const avoid = options.avoidHyphenAtLines;
    const avoidLen = avoid ? avoid.length : 0;
    const avoidPtr = x.lb_avoid(ctx, avoidLen);
    if (avoidLen > 0) {
      refreshViews();
      const abase = avoidPtr >>> 2;
      const u32 = u32View;
      for (let i = 0; i < avoidLen; i++) u32[abase + i] = avoid![i]!;
    }
    const fixed = options.fixedBreaks;
    const fixedLen = fixed ? fixed.length : 0;
    const fixedPtr = x.lb_fixed(ctx, fixedLen);
    if (fixedLen > 0) {
      refreshViews();
      const fbase = fixedPtr >>> 2;
      const u32 = u32View;
      for (let i = 0; i < fixedLen; i++) u32[fbase + i] = fixed![i]!;
    }
    x.lb_set_options(
      ctx,
      uniform ?? -1,
      options.normalSpaceWidth,
      options.maxStretchRatio,
      options.consecutiveHyphenDemerit ?? DEFAULT_CONSECUTIVE_HYPHEN_DEMERIT,
      options.fitnessClassDemerit ?? DEFAULT_FITNESS_CLASS_DEMERIT,
      options.runtPenalty ?? 0,
      options.runtMinWidth ?? 0,
      options.looseness ?? 0,
      options.trackingPerChar ?? 0,
      options.raggedStretch ?? 0,
      options.hyphenationZone ?? -1,
      (options.runtGraded ? 1 : 0) | (single ? 2 : 0),
    );
    // A stack that costs nothing is not looked for (`lineEdgesFor`).
    const stacks = options.stacks && options.stacks.demerits > 0 ? options.stacks : undefined;
    x.lb_set_stacks(ctx, stacks ? 1 : 0, stacks?.demerits ?? 0);
    // The hyphen rules (#1466), as the TypeScript search reads them.
    const hyphens = hyphenRulesFor(items, options, false);
    x.lb_set_hyphen_rules(ctx, hyphens.ladderRun, hyphens.ladderCost, hyphens.lastWordCost, hyphens.extraHyphen);
    if (stacks) {
      const edgesPtr = x.lb_edges(ctx, n);
      refreshViews();
      writeEdges(u32View, edgesPtr >>> 2, n, new LineEdges(items, stacks.minChars), edgeWords, edgeChars);
    }
    const count = x.lb_break(ctx);
    if (count === 0) return [];
    const bptr = x.lb_breaks(ctx);
    refreshViews();
    const bbase = bptr >>> 2;
    const u32 = u32View;
    const res = new Array<number>(count);
    for (let i = 0; i < count; i++) res[i] = u32[bbase + i]!;
    return res;
  };
}
