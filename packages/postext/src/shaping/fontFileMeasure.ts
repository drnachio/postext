// Text measured from the font files with HarfBuzz (#1942, #1944).
//
// The engine measures every word with `measureText` on a 2D context. That
// context takes glyph advances from the host's font stack: in the CLI,
// Skia over the OS backend (CoreText, FreeType, DirectWrite); in a
// browser, the browser's own. Their advances differ by fractions of a
// pixel, and a line that fits by less than that breaks one way on one
// host and another on the next (#1937: 0.064 px in a 461 px measure).
// HarfBuzz shapes with the font's own numbers, the same everywhere, so a
// book sets the same in the CLI on every OS and in every browser's layout
// worker.
//
// The host's context stays: it paints, and it still measures what this
// module has no file for (a system font, a face sent without its bytes)
// and settings it does not read (letter spacing not in px). A character
// no face of the font list has is measured as the first face's `.notdef`,
// the glyph the PDF draws for it (`missingGlyph`), not in the fallback
// fonts of the host, which differ from one to the next; unless the list
// names a family with no file here (the glyph probe, a face the page has
// without its bytes): the host draws it from that family, and measures it. Everything else is
// answered here, with the numbers Skia gives on macOS, where its widths
// are the font's design advances:
//
//   width                 the advances, GPOS and legacy `kern` kerning
//                         included, of the runs of `textRuns.ts`, plus
//                         letter spacing after every grapheme (the last
//                         too, none for an invisible character) and word
//                         spacing after every U+0020; letter spacing
//                         turns the optional ligatures off
//   actualBoundingBox*    the outlines' box (`glyf` / `CFF` bounds), from
//                         the alignment point and the baseline asked for
//   fontBoundingBox*      `hhea` ascender and descender of the first face,
//                         whole pixels, from the baseline asked for
//
// Faces are matched as CSS matches them: the family's faces of the slant
// asked (else the other), the weight in CSS order (a variable face's range
// holds every weight in it), and, of that weight, every `unicode-range`
// slice, the last given first. A variable face is shaped at the weight
// asked within its range and, with an `opsz` axis, at the size in px, as
// browsers set it; a face of a feature family (`featureSettings`) with its
// features on.

import { fontStringFamilies, parseFontString } from '../measure/fontString.js';
import { cssWeightOrderOf, isGenericFamily } from '../fonts/faces.js';
import { parseUnicodeRange } from '../svg/fontRegistry.js';
import type { HarfBuzz, HbFeatureSet, HbFontHandle, HbRunMeasure } from './harfbuzz.js';
import { textRuns, visualOrder, type TextRun, type TextRuns } from './textRuns.js';
import { fontTables, hheaMetrics, variationAxes } from './fontTables.js';
import { variationSettings } from './variationSettings.js';

export { hheaMetrics };

type Feature = readonly [tag: string, value: number];

/** A font file given for a face of a family. */
interface MeasuredFace {
  /** The weights it answers for: one, or a variable face's range. */
  weight: readonly [number, number];
  style: 'normal' | 'italic';
  bytes: Uint8Array;
  /** Its `unicode-range`, or null for every code point. */
  ranges: [number, number][] | null;
  /** The features its `featureSettings` turn on or off. */
  features: readonly Feature[];
  /** The variation axes of its `fvar` table. */
  axes: ReadonlySet<string>;
  /** The axes its `variationSettings` set (a variation family, #2015):
   *  over the weight and the optical size, as Chrome sets them. */
  variations: readonly Feature[];
  /** `hhea` ascender and descender, font units (descender positive). */
  ascender: number;
  descender: number;
  /** Opened on first use. */
  handle?: HbFontHandle;
  /** A variable face's instances, by `wght|opsz`. */
  instances?: Map<string, HbFontHandle>;
  /** Per BMP code point: 0 not looked up, 1 the face has it, 2 it lacks it. */
  coverage?: Uint8Array;
  /** Past the BMP. */
  astral?: Map<number, boolean>;
}

/** A face as one set of settings uses it. */
interface FaceUse {
  face: MeasuredFace;
  font: HbFontHandle;
  features: HbFeatureSet | null;
}

const faces = new Map<string, MeasuredFace[]>();
/** Settings resolved to faces, by the settings (see `resolve`). */
const resolvedCache = new Map<string, Resolved | null>();

let harfBuzzSource: HarfBuzz | (() => HarfBuzz) | undefined;
let harfBuzz: HarfBuzz | undefined;

function hb(): HarfBuzz {
  if (!harfBuzz) {
    if (!harfBuzzSource) throw new Error('fontFileMeasure: no HarfBuzz (installFontFileMeasure)');
    harfBuzz = typeof harfBuzzSource === 'function' ? harfBuzzSource() : harfBuzzSource;
  }
  return harfBuzz;
}

function weightRange(weight: number | string): [number, number] {
  if (typeof weight === 'number') return [weight, weight];
  const parts = weight.trim().split(/\s+/).map((w) => (w === 'bold' ? 700 : w === 'normal' ? 400 : Number(w)));
  const lo = Number.isFinite(parts[0]) ? parts[0]! : 400;
  const hi = Number.isFinite(parts[1]) ? parts[1]! : lo;
  return [Math.min(lo, hi), Math.max(lo, hi)];
}

const FEATURE = /(["'])([\x20-\x7e]{4})\1(?:\s+(on|off|\d+))?/g;

/** The features of a CSS `font-feature-settings` value. */
function featureSettings(value: string | undefined): Feature[] {
  if (!value || value === 'normal') return [];
  const out: Feature[] = [];
  for (const m of value.matchAll(FEATURE)) out.push([m[2]!, m[3] === undefined || m[3] === 'on' ? 1 : m[3] === 'off' ? 0 : Number(m[3])]);
  return out;
}

export interface MeasuredFaceOptions {
  /** The face's CSS `unicode-range`: a slice of the family. */
  unicodeRange?: string;
  /** The face's CSS `font-feature-settings` (a feature family, #1237). */
  featureSettings?: string;
  /** The face's CSS `font-variation-settings` (a variation family,
   *  #2015): axes the face is set at whatever the weight and size. */
  variationSettings?: string;
}

/**
 * Note a font file given for a face of `family`, so this measurer answers
 * for the same faces the host's context draws with. `weight`: a weight or
 * a variable face's range (`'100 900'`). A face given again with the same
 * weight, slant and slice takes the place of the one before. False, and
 * nothing noted, for a file that is not TrueType or OpenType (decode WOFF2
 * with `decompressWoff2` first).
 */
export function noteMeasuredFace(family: string, weight: number | string, style: string, bytes: Uint8Array, options: MeasuredFaceOptions = {}): boolean {
  const tables = fontTables(bytes);
  // Only TrueType or OpenType: HarfBuzz reads a WOFF or WOFF2 file as an
  // empty face, every glyph half an em wide, and the face would claim the
  // family from the canvas. Such a file is left to the canvas.
  if (!SFNT_VERSIONS.has(bytes.byteLength >= 4 ? new DataView(bytes.buffer, bytes.byteOffset, 4).getUint32(0) : 0) || !tables.has('cmap') || !tables.has('hmtx')) return false;
  const key = family.toLowerCase();
  const list = faces.get(key) ?? [];
  const axes = variationAxes(bytes, tables);
  const face: MeasuredFace = {
    weight: weightRange(weight),
    style: /italic|oblique/i.test(style) ? 'italic' : 'normal',
    bytes,
    ranges: parseUnicodeRange(options.unicodeRange),
    features: featureSettings(options.featureSettings),
    axes,
    variations: variationSettings(options.variationSettings).filter(([tag]) => axes.has(tag)),
    ...(hheaMetrics(bytes, tables) ?? { ascender: 0, descender: 0 }),
  };
  const same = list.findIndex((f) => f.weight[0] === face.weight[0] && f.weight[1] === face.weight[1] && f.style === face.style && String(f.ranges) === String(face.ranges) && String(f.features) === String(face.features) && String(f.variations) === String(face.variations));
  if (same >= 0) list.splice(same, 1);
  list.push(face);
  faces.set(key, list);
  resolvedCache.clear();
  return true;
}

// TrueType (1.0, 'true'), CFF ('OTTO') and collections ('ttcf').
const SFNT_VERSIONS = new Set([0x00010000, 0x74727565, 0x4f54544f, 0x74746366]);

/** Forget the faces of `families`, or every face. */
export function forgetMeasuredFaces(families?: Iterable<string>): void {
  if (families) for (const family of families) faces.delete(family.toLowerCase());
  else faces.clear();
  resolvedCache.clear();
}

/** Whether a face of `family` was given (any weight or slant). */
export function hasMeasuredFaces(family: string): boolean {
  return faces.has(family.toLowerCase());
}

function opened(face: MeasuredFace): HbFontHandle {
  if (!face.handle) face.handle = hb().openFont(face.bytes, face);
  return face.handle;
}

/** The face as it is set at `weight` and `px`: a variable face's instance.
 *  The axes its `variationSettings` name win over the weight and the size,
 *  as Chrome sets a face declared with them. */
function instance(face: MeasuredFace, weight: number, px: number): HbFontHandle {
  const variations: Feature[] = [];
  const pinned = new Set(face.variations.map(([tag]) => tag));
  if (face.axes.has('wght') && !pinned.has('wght')) variations.push(['wght', Math.min(face.weight[1], Math.max(face.weight[0], weight))]);
  if (face.axes.has('opsz') && !pinned.has('opsz')) variations.push(['opsz', Math.round(px * opticalScale * 100) / 100]);
  variations.push(...face.variations);
  if (variations.length === 0) return opened(face);
  const key = variations.map((v) => `${v[0]}${v[1]}`).join('|');
  face.instances ??= new Map();
  let font = face.instances.get(key);
  if (!font) face.instances.set(key, (font = hb().varied(opened(face), variations, face)));
  return font;
}

function inRanges(ranges: [number, number][], cp: number): boolean {
  for (const [lo, hi] of ranges) if (cp >= lo && cp <= hi) return true;
  return false;
}

/** Whether the face maps `cp` to a glyph of its own, within its slice. */
function covers(face: MeasuredFace, cp: number): boolean {
  if (face.ranges && !inRanges(face.ranges, cp)) return false;
  if (cp < 0x10000) {
    face.coverage ??= new Uint8Array(0x10000);
    const known = face.coverage[cp]!;
    if (known !== 0) return known === 1;
    const has = hb().hasGlyph(opened(face), cp);
    face.coverage[cp] = has ? 1 : 2;
    return has;
  }
  face.astral ??= new Map();
  let has = face.astral.get(cp);
  if (has === undefined) face.astral.set(cp, (has = hb().hasGlyph(opened(face), cp)));
  return has;
}

/** The faces of `family` CSS font matching sets `weight` and `style` in:
 *  every slice of the matched face, the last given first. */
function matchedFaces(list: readonly MeasuredFace[], weight: number, style: 'normal' | 'italic'): MeasuredFace[] {
  const sameStyle = list.filter((f) => f.style === style);
  const pool = sameStyle.length > 0 ? sameStyle : list;
  const first = cssWeightOrderOf(weight, pool, (f) => f.weight)[0];
  if (!first) return [];
  return pool.filter((f) => f.weight[0] === first.weight[0] && f.weight[1] === first.weight[1]).reverse();
}

// ---------------------------------------------------------------------------
// The state of a context, as the engine sets it
// ---------------------------------------------------------------------------

export interface ContextState {
  font: string;
  letterSpacing: string;
  wordSpacing: string;
  direction: string;
  lang: string;
  fontKerning: string;
  textBaseline: string;
  textAlign: string;
}

export const DEFAULT_STATE: Readonly<ContextState> = {
  font: '10px sans-serif',
  letterSpacing: '0px',
  wordSpacing: '0px',
  direction: 'inherit',
  lang: 'inherit',
  fontKerning: 'auto',
  textBaseline: 'alphabetic',
  textAlign: 'start',
};

const TRACKED = Object.keys(DEFAULT_STATE) as (keyof ContextState)[];
const states = new WeakMap<object, ContextState>();
/** The host's getters of the tracked settings, for a context that set
 *  them before the measurer was installed. */
const getters = new Map<keyof ContextState, (this: object) => unknown>();

function stateOf(ctx: object): ContextState {
  let state = states.get(ctx);
  if (!state) {
    state = { ...DEFAULT_STATE };
    for (const [name, get] of getters) {
      try {
        const value = get.call(ctx);
        if (typeof value === 'string' && value !== '') state[name] = value;
      } catch { /* keep the default */ }
    }
    states.set(ctx, state);
  }
  return state;
}

/** The faces, size and shaping of one set of settings. */
interface Resolved {
  /** The faces of every family of the font list with a file, in its
   *  order: a character takes the first that has it. */
  stack: FaceUse[];
  /** The list names a family with no file here, not a generic one: a
   *  character the stack lacks is the host's to measure. */
  elsewhere: boolean;
  px: number;
  kerning: boolean;
  language: number;
  letterSpacingPx: number;
  wordSpacingPx: number;
}

const featureSets = new Map<string, HbFeatureSet | null>();

function features(kerning: boolean, ligatures: boolean, own: readonly Feature[]): HbFeatureSet | null {
  const key = `${kerning}|${ligatures}|${own.join(';')}`;
  let set = featureSets.get(key);
  if (set === undefined) {
    const list: Feature[] = [...own];
    if (!kerning) list.push(['kern', 0]);
    if (!ligatures) list.push(['liga', 0], ['clig', 0], ['dlig', 0], ['hlig', 0]);
    featureSets.set(key, (set = list.length > 0 ? hb().featureSet(list) : null));
  }
  return set;
}

// One unambiguous, bounded number (CodeQL: `\d*\.?\d+` backtracks on long runs of digits).
const PX = /^(-?(?:\d{1,15}(?:\.\d{1,15})?|\.\d{1,15})(?:e[-+]?\d{1,3})?)px$/i;
const SIZE = /(?:^|\s)((?:\d{1,15}(?:\.\d{1,15})?|\.\d{1,15})(?:e[-+]?\d{1,3})?)px(?:\s*\/\s*\S+)?\s/i;

function pxOf(value: string): number | undefined {
  if (value === '0' || value === 'normal' || value === '') return 0;
  const m = PX.exec(value.trim());
  return m ? Number(m[1]) : undefined;
}

function resolve(state: ContextState): Resolved | null {
  const key = `${state.font}\u0000${state.letterSpacing}\u0000${state.wordSpacing}\u0000${state.lang}\u0000${state.fontKerning}`;
  const known = resolvedCache.get(key);
  if (known !== undefined) return known;
  let out: Resolved | null = null;
  const request = parseFontString(state.font);
  const size = SIZE.exec(state.font);
  const letterSpacingPx = pxOf(state.letterSpacing);
  const wordSpacingPx = pxOf(state.wordSpacing);
  if (request && size && letterSpacingPx !== undefined && wordSpacingPx !== undefined) {
    const px = Number(size[1]);
    const kerning = state.fontKerning !== 'none';
    const stack: FaceUse[] = [];
    let elsewhere = false;
    for (const family of fontStringFamilies(state.font)) {
      const list = faces.get(family.toLowerCase());
      if (!list) {
        if (!isGenericFamily(family)) elsewhere = true;
        continue;
      }
      for (const face of matchedFaces(list, request.weight, request.style)) {
        if (stack.some((use) => use.face === face)) continue;
        stack.push({ face, font: instance(face, request.weight, px), features: features(kerning, letterSpacingPx === 0, face.features) });
      }
    }
    if (stack.length > 0) {
      const lang = state.lang === 'inherit' || state.lang === '' ? '' : state.lang;
      out = { stack, elsewhere, px, kerning, language: lang ? hb().language(lang) : 0, letterSpacingPx, wordSpacingPx };
    }
  }
  resolvedCache.set(key, out);
  return out;
}

// ---------------------------------------------------------------------------
// measureText
// ---------------------------------------------------------------------------

/** The baselines a context measures from, as an offset below the
 *  alphabetic one, px (Skia's, read on macOS). */
function baselineShift(baseline: string, r: Resolved): number | undefined {
  const { face, font } = r.stack[0]!;
  const ascent = Math.round((face.ascender * r.px) / font.upem);
  const descent = Math.round((face.descender * r.px) / font.upem);
  // The em box, split as the ascender and descender split the font box.
  const emTop = (r.px * face.ascender) / (face.ascender + face.descender || 1);
  switch (baseline) {
    case 'alphabetic': return 0;
    case 'ideographic': return -descent;
    case 'hanging': return 0.8 * ascent;
    case 'top': return emTop;
    case 'middle': return emTop - r.px / 2;
    case 'bottom': return emTop - r.px;
    default: return undefined;
  }
}

/** Where the alignment point stands from the text's left end, as a
 *  share of its width. */
function alignShare(align: string, rtl: boolean): number | undefined {
  switch (align) {
    case 'left': return 0;
    case 'right': return 1;
    case 'center': return 0.5;
    case 'start': return rtl ? 1 : 0;
    case 'end': return rtl ? 0 : 1;
    default: return undefined;
  }
}

/** TextMetrics of a text measured here; width and ink are shaped lazily
 *  so reading ink first computes both in a single HarfBuzz pass (#2221). */
class FontFileMetrics {
  private w?: number;
  private ink?: { left: number; right: number; ascent: number; descent: number };

  constructor(private readonly text: string, private readonly runs: TextRuns, private readonly resolved: Resolved, private readonly align: number, private readonly shift: number) {}

  get width(): number {
    if (this.w === undefined) {
      let width = 0;
      const { resolved, runs, text } = this;
      for (const run of runs.runs) width += (shapeRun(resolved, text, runs, run, false).advance * resolved.px) / resolved.stack[run.face]!.font.upem;
      this.w = width;
    }
    return this.w;
  }

  private inkBox(): { left: number; right: number; ascent: number; descent: number } {
    if (!this.ink) {
      const r = this.resolved, list = this.runs.runs;
      let x = 0, left = Infinity, right = -Infinity, top = -Infinity, bottom = Infinity, width = 0;
      const shaped = list.length > 1 ? new Map<TextRun, HbRunMeasure>() : null;
      for (const run of list) {
        const m = shapeRun(r, this.text, this.runs, run, true);
        width += (m.advance * r.px) / r.stack[run.face]!.font.upem;
        if (shaped) shaped.set(run, m);
        else if (!Number.isNaN(m.inkLeft)) {
          const k = r.px / r.stack[run.face]!.font.upem;
          left = 0 + m.inkLeft * k; right = 0 + m.inkRight * k; top = m.inkTop * k; bottom = m.inkBottom * k;
        }
      }
      if (this.w === undefined) this.w = width;
      if (shaped) {
        for (const run of visualOrder(list)) {
          const m = shaped.get(run)!, k = r.px / r.stack[run.face]!.font.upem;
          if (!Number.isNaN(m.inkLeft)) {
            left = Math.min(left, x + m.inkLeft * k); right = Math.max(right, x + m.inkRight * k);
            top = Math.max(top, m.inkTop * k); bottom = Math.min(bottom, m.inkBottom * k);
          }
          x += m.advance * k;
        }
      }
      const origin = this.align === 0 ? 0 : this.align * this.width;
      this.ink = left === Infinity
        ? { left: origin, right: -origin, ascent: -this.shift, descent: this.shift }
        : { left: origin - left, right: right - origin, ascent: top - this.shift, descent: -bottom + this.shift };
    }
    return this.ink;
  }

  get actualBoundingBoxLeft(): number { return this.inkBox().left; }
  get actualBoundingBoxRight(): number { return this.inkBox().right; }
  get actualBoundingBoxAscent(): number { return this.inkBox().ascent; }
  get actualBoundingBoxDescent(): number { return this.inkBox().descent; }
  get fontBoundingBoxAscent(): number { const { face, font } = this.resolved.stack[0]!; return Math.round((face.ascender * this.resolved.px) / font.upem) - this.shift; }
  get fontBoundingBoxDescent(): number { const { face, font } = this.resolved.stack[0]!; return Math.round((face.descender * this.resolved.px) / font.upem) + this.shift; }
}

function shapeRun(r: Resolved, text: string, p: TextRuns, run: TextRun, ink: boolean): HbRunMeasure {
  const use = r.stack[run.face]!;
  const units = use.font.upem / r.px;
  return hb().measure(use.font, text, {
    from: run.from,
    to: run.to,
    script: run.script ? hb().script(run.script) : undefined,
    rtl: run.rtl,
    language: r.language,
    features: use.features,
    letterSpacing: r.letterSpacingPx * units,
    wordSpacing: r.wordSpacingPx * units,
    classes: p.classes,
    ink,
  });
}

const SEPARATORS = /[\u2028\u2029]/;
const SEPARATORS_ALL = /[\u2028\u2029]/g;

/** The metrics of `text`, or why the host measures it (see the top). */
function tryMeasure(state: ContextState, given: string): FontFileMetrics | string {
  // Skia sets a line or paragraph separator as a space, not with the
  // face's glyph for it (Amiri's is empty).
  const text = SEPARATORS.test(given) ? given.replace(SEPARATORS_ALL, ' ') : given;
  if (!harfBuzzSource) return 'harfbuzz';
  if (!enabled) return 'off';
  const resolved = resolve(state);
  if (!resolved) return 'font';
  const rtl = state.direction === 'rtl';
  const align = alignShare(state.textAlign, rtl);
  if (align === undefined) return `align ${state.textAlign}`;
  const shift = baselineShift(state.textBaseline, resolved);
  if (shift === undefined) return `baseline ${state.textBaseline}`;
  const { stack } = resolved;
  let missing = false;
  const runs = textRuns(text, (cp) => {
    const at = stack.findIndex((use) => covers(use.face, cp));
    if (at < 0) missing = true;
    return Math.max(0, at);
  }, rtl);
  if (typeof runs === 'string') return runs;
  if (missing && resolved.elsewhere) return 'fallback';
  return new FontFileMetrics(text, runs, resolved, align, shift);
}

/**
 * The metrics of `text` set as `state` says, measured from the font file;
 * undefined when the run is one the host still measures (see the top).
 */
export function measureFromFontFile(state: ContextState, text: string): FontFileMetrics | undefined {
  const m = tryMeasure(state, text);
  return typeof m === 'string' ? undefined : m;
}

/** Why the host measures `text` set as `state` says; undefined when this
 *  measurer answers. For diagnostics. */
export function whyNotMeasured(state: ContextState, text: string): string | undefined {
  const m = tryMeasure(state, text);
  return typeof m === 'string' ? m : undefined;
}

/** CSS px per layout px: a variable face's optical size (`opsz`) is the
 *  text's size in CSS px, as a browser sets it (#2015), whatever the
 *  page's dpi. */
let opticalScale = 1;

/** Set the optical size of the text measured from now on to its size in
 *  CSS px for a page of `dpi` (the engine sets it from `page.dpi`). */
export function setMeasureDpi(dpi: number): void {
  const scale = dpi > 0 ? 96 / dpi : 1;
  if (scale === opticalScale) return;
  opticalScale = scale;
  resolvedCache.clear();
}

/** The HarfBuzz to measure with, or how to start it on the first measure. */
export function useHarfBuzz(source: HarfBuzz | (() => HarfBuzz)): void {
  harfBuzzSource = source;
  harfBuzz = undefined;
  featureSets.clear();
  resolvedCache.clear();
  for (const list of faces.values()) for (const face of list) { face.handle = undefined; face.instances = undefined; face.coverage = undefined; face.astral = undefined; }
}

let installed = false;
let enabled = true;

/** Measure from the font files (the default once installed), or leave
 *  every measure to the host again. */
export function setFontFileMeasureEnabled(on: boolean): void {
  enabled = on;
}

/** Whether the font-file measurer is installed in this process. */
export function fontFileMeasureInstalled(): boolean {
  return installed;
}

/**
 * Measure on every 2D context of `prototype`'s class from the font files:
 * wrap the setters of the settings a measure reads, so this module knows
 * them without asking the host, and `measureText`, which answers from
 * HarfBuzz where it can and from the host where it cannot. `harfBuzz`: the
 * running HarfBuzz, or a function that starts it on the first measure.
 * Once per process.
 */
export function installFontFileMeasure(prototype: object, harfBuzz: HarfBuzz | (() => HarfBuzz)): void {
  useHarfBuzz(harfBuzz);
  if (installed) return;
  installed = true;
  for (const name of TRACKED) {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
    const set = descriptor?.set;
    if (!descriptor || !set || descriptor.configurable === false) continue;
    if (descriptor.get) getters.set(name, descriptor.get);
    Object.defineProperty(prototype, name, {
      configurable: true,
      enumerable: descriptor.enumerable,
      get: descriptor.get,
      set(this: object, value: unknown) {
        set.call(this, value);
        stateOf(this)[name] = String(value);
      },
    });
  }
  const measureText = (prototype as { measureText: (text: string) => TextMetrics }).measureText;
  Object.defineProperty(prototype, 'measureText', {
    configurable: true,
    writable: true,
    value(this: object, text: string): TextMetrics {
      return (measureFromFontFile(stateOf(this), String(text)) as unknown as TextMetrics | undefined) ?? measureText.call(this, text);
    },
  });
}
export interface WasmFontSpec { readonly faces: readonly { readonly fontId: number; readonly upem: number; readonly featId: number }[]; readonly px: number; readonly langId: number }
const wasmSpecCache = new WeakMap<Resolved, WasmFontSpec | null>();
export function resolveFontForWasm(font: string, lang?: string): WasmFontSpec | null {
  if (!installed || !enabled || !harfBuzzSource) return null;
  const r = resolve({ ...DEFAULT_STATE, font, lang: lang ?? 'inherit' });
  if (!r) return null;
  let spec = wasmSpecCache.get(r);
  if (spec === undefined) wasmSpecCache.set(r, (spec = r.elsewhere || r.stack.length === 0 || r.stack.length > 4 || r.stack.some((u) => u.face.ranges !== null)
    ? null : { faces: r.stack.map((u) => ({ fontId: u.font.font, upem: u.font.upem, featId: u.features?.ptr ?? 0 })), px: r.px, langId: r.language }));
  return spec;
}
