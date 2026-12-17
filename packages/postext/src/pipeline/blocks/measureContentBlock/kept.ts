// A block's measure kept from one placement pass to the next (#1824).
//
// A build places its document several times (band caps, column balancing,
// contents rounds), and every pass measured every block again: resolving
// its style and spans, building the key of the measurement cache, copying
// the cached lines, stamping their places in the source. In a pass after
// the first nearly all of those measures repeat one of the pass before,
// and they were more than half of the pass.
//
// A measure is kept by its block (the object: the passes of a build read
// the same parse; a block a pass makes again is told by what it holds),
// its index, its width, its options and the module state the measuring
// reads (`stateKey.ts`). It is taken again only while what
// the measure read besides those is the same:
//
// - the measuring context of the pass, member by member, by value
//   ({@link contextOf}): a pass makes its own, equal to the one before
//   when the content, the settings and the numbers the pass was given are;
// - the fonts and the maths engine;
// - the boxes that had left the flow when it asked about one
//   (`flowReads.ts`), which a pass fills as it places them.
//
// A measure that leaves a note with the pass (a drop cap that could not be
// set as asked) is not kept, nor one with options that hold objects (line
// insets, a table's slice), nor a figure or a table, which is placed by
// moving what was measured. What is handed out is a copy, as the
// measurement cache hands one out: the lines, their boxes, their lists of
// words and the places in the source are the caller's; the words are
// shared and never written (#1609).
//
// Measures are kept and taken only inside a placement pass, which sets
// the rest of what the measuring reads (line-break level, script context,
// symbol font) from the settings the context holds. A pass whose
// checkpoints outlive it counts the blocks it reads
// (`PassTape.counting`): a measure kept there keeps the highest block it
// read, and one taken from the kept ones counts it as read.

import type { ContentBlock } from '../../../parse/index.js';
import type { MeasurementCache } from '../../../measure/index.js';
import { measurementGeneration } from '../../../measure/canvas.js';
import { isMathReady } from '../../../math/index.js';
import { passTapeIfAny, type PassTape } from '../../build/passTape.js';
import { headingLevelSettings } from '../../sections/headingStyles.js';
import { joinNotes, notingMeasure, type MeasureNotes } from './flowReads.js';
import { measureStateKey } from './stateKey.js';
import type { BlockMeasureContext, MeasureContentBlockOptions, MeasuredContentBlock } from './types.js';

type Measure = (rawBlock: ContentBlock, blockIdx: number, columnWidth: number, ctx: BlockMeasureContext, opts?: MeasureContentBlockOptions) => MeasuredContentBlock | null;

interface Kept {
  result: MeasuredContentBlock | null;
  /** The block that was measured. */
  raw: ContentBlock;
  flow: MeasureNotes['flow'];
  /** The highest block the measure read, when it was made in a pass that
   *  counts them (-1 when it read none). */
  reads?: number;
}

/** A measuring context the kept measures were made in, and every context
 *  found equal to it since. */
interface Standing {
  id: number;
  ctx: BlockMeasureContext;
  environment: string;
}

interface CacheState {
  /** The contexts measures are kept for, the last used first. */
  standing: Standing[];
  byCtx: WeakMap<BlockMeasureContext, Standing>;
  /** Kept per-block measures scoped to this cache so clearing or releasing
   *  `cache` frees every `MeasuredContentBlock` even while `_parseMemos`
   *  still holds the chapter's `ContentBlock`s (#2342). */
  keptByBlock: WeakMap<ContentBlock, Map<string, Kept>>;
  /** Single-entry fast path for repeated lookups in the same pass, stored on
   *  `CacheState` (weakly keyed by `cache`) rather than a module global so a
   *  finished build never pins `cache` and its standing chapters (#2342). */
  lastCtx?: BlockMeasureContext;
  lastStanding?: Standing;
}

/** Contexts a cache keeps measures for: a document's own, its parts',
 *  its styled sections' and its boxes'. */
const MAX_STANDING = 48;
/** Measures kept for one block: its widths and options, a few contexts. */
const MAX_PER_BLOCK = 12;

const states = new WeakMap<MeasurementCache, CacheState>();
let nextId = 1;

/** The members of a context that are not compared member by member: the
 *  notes a measure writes, the boxes that left the flow (noted read by
 *  read), and the blocks, the settings and the heading levels (which are
 *  made from the document's settings), compared apart. */
const NOT_COMPARED = new Set(['leftFlow', 'joiningLetterSpacing', 'dropCapNotes', 'headingLevels', 'contentBlocks', 'resolved']);

/** Objects found equal, the later one to the earlier. */
const equalTo = new WeakMap<object, object>();

const isPlain = (value: object): boolean => {
  const proto = Object.getPrototypeOf(value) as unknown;
  return proto === Object.prototype || proto === null;
};

/** Whether `a` and `b` hold the same values: plain objects, arrays, maps
 *  and sets member by member, anything else (a function, an object of a
 *  class) only when it is the same object. */
function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return a !== a && b !== b;
  if (equalTo.get(a) === b) return true;
  let out = false;
  if (Array.isArray(a)) {
    if (Array.isArray(b) && a.length === b.length) {
      out = true;
      for (let i = 0; i < a.length && out; i++) out = same(a[i], b[i]);
    }
  } else if (a instanceof Map) {
    if (b instanceof Map && a.size === b.size) {
      out = true;
      for (const [key, value] of a) {
        if (!(b.has(key) && same(value, b.get(key)))) { out = false; break; }
      }
    }
  } else if (a instanceof Set) {
    if (b instanceof Set && a.size === b.size) {
      out = true;
      for (const item of a) if (!b.has(item)) { out = false; break; }
    }
  } else if (!Array.isArray(b) && isPlain(a) && isPlain(b)) {
    const keys = Object.keys(a);
    if (keys.length === Object.keys(b).length) {
      out = true;
      for (const key of keys) {
        if (!(key in b && same((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key]))) { out = false; break; }
      }
    }
  }
  if (out) equalTo.set(a, b);
  return out;
}

/** The settings found so far, each under a number: a box derives its own
 *  from the document's at every pass, and comparing two of them member by
 *  member is the dearest part of comparing two contexts. */
const settingsIds = new WeakMap<object, number>();
const settingsKnown: { id: number; value: object }[] = [];
const MAX_SETTINGS = 32;

/** The number of `settings`: that of the settings that read the same. */
function settingsId(settings: object): number {
  let id = settingsIds.get(settings);
  if (id === undefined) {
    const at = settingsKnown.findIndex((known) => same(settings, known.value));
    if (at >= 0) {
      const [known] = settingsKnown.splice(at, 1);
      settingsKnown.unshift(known!);
      id = known!.id;
    } else {
      id = nextId++;
      if (settingsKnown.length >= MAX_SETTINGS) settingsKnown.pop();
      settingsKnown.unshift({ id, value: settings });
    }
    settingsIds.set(settings, id);
  }
  return id;
}

/** A block a pass made again, as the block that reads the same in the
 *  context its measures are kept under: some steps of a pass's setup make
 *  their blocks at every pass (the notes of the links a chapter prints, in
 *  their box), and those read the same from pass to pass. */
const blockAs = new WeakMap<ContentBlock, ContentBlock>();

/** Whether the two lists hold the same blocks: the same objects, or for a
 *  block a pass made again, one that reads the same. */
function sameBlocks(now: readonly ContentBlock[], before: readonly ContentBlock[]): boolean {
  if (now === before || equalTo.get(now) === before) return true;
  if (now.length !== before.length) return false;
  for (let i = 0; i < now.length; i++) {
    const a = now[i]!;
    const b = before[i]!;
    if (a === b) continue;
    const as = blockAs.get(b) ?? b;
    if (blockAs.get(a) === as) continue;
    if (!same(a, b)) return false;
    blockAs.set(a, as);
  }
  equalTo.set(now, before);
  return true;
}

/** Whether a measure made in `before` reads the same in `now`. The blocks
 *  are the same ones: a measure looks at the blocks around its own. */
function sameContext(now: BlockMeasureContext, before: BlockMeasureContext): boolean {
  if (now.cache !== before.cache || now.source !== before.source || now.bodyOffset !== before.bodyOffset || !sameBlocks(now.contentBlocks, before.contentBlocks)) return false;
  if (now.resolved !== before.resolved && settingsId(now.resolved) !== settingsId(before.resolved)) return false;
  if (now.headingLevels !== before.headingLevels) {
    // Each pass makes its heading levels from the document's settings.
    const a = now.headingLevels && headingLevelSettings(now.headingLevels);
    const b = before.headingLevels && headingLevelSettings(before.headingLevels);
    if (!a || !b || (a !== b && settingsId(a) !== settingsId(b))) return false;
  }
  const a = now as unknown as Record<string, unknown>;
  const b = before as unknown as Record<string, unknown>;
  let members = 0;
  for (const key in a) {
    if (NOT_COMPARED.has(key)) continue;
    members++;
    if (!(key in b) || !same(a[key], b[key])) return false;
  }
  for (const key in b) if (!NOT_COMPARED.has(key)) members--;
  return members === 0;
}

const environment = (): string => `${measurementGeneration()}|${isMathReady() ? 1 : 0}`;

/** Drop kept per-block measures associated with `cache` (e.g. between
 *  distinct chapters of a bundle build so finished chapters' parsed blocks
 *  and kept measures can be reclaimed, #2342). */
export function clearKeptMeasures(cache: MeasurementCache): void {
  states.delete(cache);
}

/** The standing context `ctx` reads as: one found equal to it, or itself.
 *  Comparing two contexts reads every block: not reads of the layout. */
function contextOf(cache: MeasurementCache, ctx: BlockMeasureContext, tape: PassTape): { state: CacheState; standing: Standing } {
  let state = states.get(cache);
  if (!state) states.set(cache, (state = { standing: [], byCtx: new WeakMap(), keptByBlock: new WeakMap() }));
  if (state.lastCtx === ctx) return { state, standing: state.lastStanding! };
  let found = state.byCtx.get(ctx);
  if (!found) {
    const now = environment();
    const counted = tape.countsReads;
    tape.countsReads = false;
    const at = state.standing.findIndex((s) => s.environment === now && sameContext(ctx, s.ctx));
    tape.countsReads = counted;
    if (at >= 0) {
      found = state.standing[at]!;
      state.standing.splice(at, 1);
    } else {
      found = { id: nextId++, ctx, environment: now };
      if (state.standing.length >= MAX_STANDING) state.standing.pop();
    }
    state.standing.unshift(found);
    state.byCtx.set(ctx, found);
  }
  state.lastCtx = ctx;
  state.lastStanding = found;
  return { state, standing: found };
}

const styleKeys = new WeakMap<object, number>();
const styleIds = new Map<string, number>();

/** A number for a style forced on the block, the same for two styles that
 *  read the same (a container makes its own at every pass). */
function styleKey(style: object): number {
  let id = styleKeys.get(style);
  if (id === undefined) {
    const text = JSON.stringify(style);
    id = styleIds.get(text);
    if (id === undefined) {
      if (styleIds.size > 4096) styleIds.clear();
      styleIds.set(text, (id = nextId++));
    }
    styleKeys.set(style, id);
  }
  return id;
}

/** The options as a key, or nothing when one of them holds an object. */
function optionsKey(opts: MeasureContentBlockOptions | undefined): string | undefined {
  if (!opts) return '';
  let key = '';
  for (const name in opts) {
    const value = (opts as Record<string, unknown>)[name];
    if (value === undefined) continue;
    if (name === 'styleOverride') key += `|s${styleKey(value as object)}`;
    else if (typeof value === 'object' || typeof value === 'function') return undefined;
    else key += `|${name}:${String(value)}`;
  }
  return key;
}

/** A copy of `kept` for a caller to place: the lines, their boxes, their
 *  lists of words and the places in the source are its own (a placed
 *  block holds that list, and a build with tapes moves it in place when a
 *  later edit moves the block, `passMade.ts`). */
function handedOut(kept: MeasuredContentBlock, asked: ContentBlock, measured: ContentBlock): MeasuredContentBlock {
  const lines = kept.measured.lines.map((line) => {
    const copy = { ...line, bbox: { ...line.bbox } };
    if (line.segments) copy.segments = line.segments.slice();
    return copy;
  });
  const out = { ...kept, measured: { ...kept.measured, lines }, absoluteSourceMap: kept.absoluteSourceMap.slice() };
  // Measured as written: the block of this pass, when the pass made it again.
  if (asked !== measured && kept.contentBlock === measured) out.contentBlock = asked;
  return out;
}

/** On in tests (`src/__tests__/keptMeasures.ts`): what is kept is frozen,
 *  so a write to something a copy shares throws; with `again`, every
 *  measure taken from the kept ones is made again and must be the same. */
interface KeptMeasuresCheck {
  again?: boolean;
  differ(what: string, kept: string, fresh: string): never;
}
const check = (): KeptMeasuresCheck | undefined => (globalThis as { __postextKeptMeasuresCheck?: KeptMeasuresCheck }).__postextKeptMeasuresCheck;

function frozen(result: MeasuredContentBlock): void {
  Object.freeze(result);
  Object.freeze(result.absoluteSourceMap);
  if (result.code) Object.freeze(result.code);
  Object.freeze(result.measured);
  for (const member of Object.values(result.measured)) if (typeof member === 'object' && member !== null) Object.freeze(member);
  Object.freeze(result.measured.lines);
  for (const line of result.measured.lines) {
    Object.freeze(line);
    Object.freeze(line.bbox);
    if (line.segments) {
      Object.freeze(line.segments);
      for (const segment of line.segments) Object.freeze(segment);
    }
  }
}

const shown = (result: MeasuredContentBlock | null): string => JSON.stringify(result, (_key, value: unknown) => (value instanceof Map ? [...value] : value instanceof Set ? [...value] : value));

/** `measure()` with the blocks it reads counted apart: the highest one,
 *  or nothing when the pass is not counting. */
function counted<T>(tape: PassTape, measure: () => T): [T, number | undefined] {
  if (!(tape.recording && tape.countsReads)) return [measure(), undefined];
  const before = tape.readUpTo;
  tape.readUpTo = -1;
  try {
    const result = measure();
    return [result, tape.readUpTo];
  } finally {
    if (before > tape.readUpTo) tape.readUpTo = before;
  }
}

/** `measure(rawBlock, …)`, or the same measure kept from an earlier call. */
export function measureKept(
  measure: Measure,
  rawBlock: ContentBlock,
  blockIdx: number,
  columnWidth: number,
  ctx: BlockMeasureContext,
  opts: MeasureContentBlockOptions | undefined,
): MeasuredContentBlock | null {
  const cache = ctx.cache;
  const tape = passTapeIfAny();
  const options = tape && cache && !rawBlock.toc && !rawBlock.index && !(globalThis as { __postextNoKeptMeasures?: boolean }).__postextNoKeptMeasures ? optionsKey(opts) : undefined;
  if (options === undefined) return measure(rawBlock, blockIdx, columnWidth, ctx, opts);
  const { state, standing } = contextOf(cache!, ctx, tape!);
  const key = `${standing.id}|${blockIdx}|${columnWidth}${options}|${measureStateKey()}`;
  const keptFor = blockAs.get(rawBlock) ?? rawBlock;
  let entries = state.keptByBlock.get(keptFor);
  const known = entries?.get(key);
  const counting = tape!.recording && tape!.countsReads;
  if (known && !(counting && known.reads === undefined) && known.flow.every(([start, left]) => (ctx.leftFlow?.has(start) ?? false) === left)) {
    if (counting && known.reads! > tape!.readUpTo) tape!.readUpTo = known.reads!;
    const checking = check();
    if (checking?.again) {
      const fresh: MeasureNotes = { flow: [], wrote: false };
      const again = notingMeasure(fresh, () => measure(rawBlock, blockIdx, columnWidth, ctx, opts));
      if (fresh.wrote) checking.differ(`block ${blockIdx}`, 'no note left with the pass', 'a note left with the pass');
      if (shown(again) !== shown(known.result)) checking.differ(`block ${blockIdx} at ${columnWidth}${options}`, shown(known.result), shown(again));
    } else joinNotes({ flow: known.flow, wrote: false });
    return known.result ? handedOut(known.result, rawBlock, known.raw) : null;
  }
  const notes: MeasureNotes = { flow: [], wrote: false };
  const [result, reads] = counted(tape!, () => notingMeasure(notes, () => measure(rawBlock, blockIdx, columnWidth, ctx, opts)));
  if (notes.wrote || (result && (result.resourceBlock || result.dropCap || result.tableRows))) return result;
  if (!entries) state.keptByBlock.set(keptFor, (entries = new Map()));
  else if (entries.size >= MAX_PER_BLOCK && !entries.has(key)) entries.clear();
  entries.set(key, { result, raw: rawBlock, flow: notes.flow, ...(reads !== undefined ? { reads } : {}) });
  if (!result) return null;
  if (check()) frozen(result);
  return handedOut(result, rawBlock, rawBlock);
}
