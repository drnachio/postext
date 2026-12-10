// Text measured from the font files with HarfBuzz (#1942).
//
// The engine measures every word with `measureText` on a 2D context, and
// here that context is Skia's, which takes glyph advances from the OS font
// backend: CoreText on macOS, FreeType on Linux, DirectWrite on Windows.
// Their advances differ by fractions of a pixel, and a line that fits by
// less than that breaks one way on one OS and another on the next (#1937:
// 0.064 px in a 461 px measure). HarfBuzz shapes with the font's own
// numbers, the same on every host, so the CLI sets a book the same
// wherever it runs.
//
// Skia's context stays: it paints, and it still measures settings this
// module does not read (letter spacing not in px). A character no face of
// the font list has is measured as the first face's `.notdef`, the glyph
// the PDF draws for it (`missingGlyph`), not in the OS's fallback fonts
// Skia would take, which differ from one OS to the next. Everything else is answered here, with the numbers
// Skia gives on macOS, where its widths are the font's design advances:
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

import { legacyPairKerning } from './legacyKern';
import { fontStringFamilies, parseFontString } from 'postext';
import { instantiateHarfBuzzSync, type HarfBuzz, type HbFeatureSet, type HbFontHandle, type HbRunMeasure } from 'postext/shaping';
import { matchedFace } from './skia';
import { textRuns, visualOrder, type TextRun, type TextRuns } from './textRuns';

/** A face measured with HarfBuzz, as Skia holds it: under the family, the
 *  weight and the slant it was registered with. */
interface MeasuredFace {
  weight: number;
  style: 'normal' | 'italic';
  bytes: Uint8Array;
  /** Opened on first use. */
  handle?: HbFontHandle;
  /** `hhea` ascender and descender, font units (descender positive). */
  ascender: number;
  descender: number;
  /** Per BMP code point: 0 not looked up, 1 the face has it, 2 it lacks it. */
  coverage?: Uint8Array;
  /** Past the BMP. */
  astral?: Map<number, boolean>;
  /** The legacy `kern` table's pairs, read on first use (null: none). */
  pairKern?: ((left: number, right: number) => number) | null;
}

const faces = new Map<string, MeasuredFace[]>();
/** Settings resolved to a face, by the settings (see `resolve`). */
const resolvedCache = new Map<string, Resolved | null>();

let wasmSource: (() => Uint8Array) | undefined;
let harfBuzz: HarfBuzz | undefined;

function hb(): HarfBuzz {
  if (!harfBuzz) harfBuzz = instantiateHarfBuzzSync(wasmSource!() as Uint8Array<ArrayBuffer>);
  return harfBuzz;
}

/** `hhea` ascender and descender of a font file, in font units. */
export function hheaMetrics(bytes: Uint8Array): { ascender: number; descender: number } | undefined {
  if (bytes.byteLength < 12) return undefined;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const count = view.getUint16(4);
  for (let i = 0; i < count && 12 + i * 16 + 16 <= bytes.byteLength; i++) {
    const record = 12 + i * 16;
    const tag = String.fromCharCode(bytes[record]!, bytes[record + 1]!, bytes[record + 2]!, bytes[record + 3]!);
    if (tag !== 'hhea') continue;
    const at = view.getUint32(record + 8);
    if (at + 8 > bytes.byteLength) return undefined;
    return { ascender: view.getInt16(at + 4), descender: -view.getInt16(at + 6) };
  }
  return undefined;
}

/** Note a face Skia was given, under the family, weight and slant it was
 *  registered with, so this measurer answers for the same faces. */
export function noteMeasuredFace(family: string, weight: number, style: 'normal' | 'italic', bytes: Uint8Array): void {
  const key = family.toLowerCase();
  const list = faces.get(key) ?? [];
  const at = list.findIndex((f) => f.weight === weight && f.style === style);
  const metrics = hheaMetrics(bytes) ?? { ascender: 0, descender: 0 };
  const face: MeasuredFace = { weight, style, bytes, ...metrics };
  // Skia answers with the face registered last under a name.
  if (at >= 0) list[at] = face;
  else list.push(face);
  faces.set(key, list);
  resolvedCache.clear();
}

function pairKerning(face: MeasuredFace): ((left: number, right: number) => number) | null {
  if (face.pairKern === undefined) {
    const pairs = legacyPairKerning(face.bytes);
    face.pairKern = pairs ? (left, right) => pairs.get(left * 65536 + right) ?? 0 : null;
  }
  return face.pairKern;
}

function opened(face: MeasuredFace): HbFontHandle {
  if (!face.handle) face.handle = hb().openFont(face.bytes, face);
  return face.handle;
}

/** Whether the face maps `cp` to a glyph of its own. */
function covers(face: MeasuredFace, cp: number): boolean {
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

function stateOf(ctx: object): ContextState {
  let state = states.get(ctx);
  if (!state) states.set(ctx, (state = { ...DEFAULT_STATE }));
  return state;
}

/** A face, a size and how to shape, resolved once per set of settings. */
interface Resolved {
  /** The face of every family of the font list Skia holds, in its order:
   *  a character takes the first that has it. */
  stack: MeasuredFace[];
  face: MeasuredFace;
  px: number;
  features: HbFeatureSet | null;
  kerning: boolean;
  language: number;
  letterSpacingPx: number;
  wordSpacingPx: number;
}

const featureSets = new Map<string, HbFeatureSet>();

function features(kerning: boolean, ligatures: boolean): HbFeatureSet | null {
  if (kerning && ligatures) return null;
  const key = `${kerning}|${ligatures}`;
  let set = featureSets.get(key);
  if (!set) {
    const list: [string, number][] = [];
    if (!kerning) list.push(['kern', 0]);
    if (!ligatures) list.push(['liga', 0], ['clig', 0], ['dlig', 0], ['hlig', 0]);
    featureSets.set(key, (set = hb().featureSet(list)));
  }
  return set;
}

const PX = /^(-?\d*\.?\d+(?:e[-+]?\d+)?)px$/i;
const SIZE = /(?:^|\s)(\d*\.?\d+(?:e[-+]?\d+)?)px(?:\s*\/\s*\S+)?\s/i;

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
    const stack: MeasuredFace[] = [];
    for (const family of fontStringFamilies(state.font)) {
      const list = faces.get(family.toLowerCase());
      const face = list ? matchedFace(list, request.weight, request.style) : undefined;
      if (face && !stack.includes(face)) stack.push(face);
    }
    if (stack.length > 0) {
      const lang = state.lang === 'inherit' || state.lang === '' ? '' : state.lang;
      out = {
        stack,
        face: stack[0]!,
        px: Number(size[1]),
        features: features(state.fontKerning !== 'none', letterSpacingPx === 0),
        kerning: state.fontKerning !== 'none',
        language: lang ? hb().language(lang) : 0,
        letterSpacingPx,
        wordSpacingPx,
      };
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
  const face = r.face;
  const upem = opened(face).upem;
  const ascent = Math.round((face.ascender * r.px) / upem);
  const descent = Math.round((face.descender * r.px) / upem);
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

/** TextMetrics of a text measured here; the ink box is shaped again only
 *  when someone reads it. */
class FontFileMetrics {
  private ink?: { left: number; right: number; ascent: number; descent: number };

  constructor(
    readonly width: number,
    private readonly text: string,
    private readonly runs: TextRuns,
    private readonly resolved: Resolved,
    private readonly align: number,
    private readonly shift: number,
  ) {}

  private inkBox(): { left: number; right: number; ascent: number; descent: number } {
    if (!this.ink) {
      const r = this.resolved;
      let x = 0;
      let left = Infinity;
      let right = -Infinity;
      let top = -Infinity;
      let bottom = Infinity;
      for (const run of visualOrder(this.runs.runs)) {
        const m = shapeRun(r, this.text, this.runs, run, true);
        const k = r.px / opened(r.stack[run.face]!).upem;
        if (!Number.isNaN(m.inkLeft)) {
          left = Math.min(left, x + m.inkLeft * k);
          right = Math.max(right, x + m.inkRight * k);
          top = Math.max(top, m.inkTop * k);
          bottom = Math.min(bottom, m.inkBottom * k);
        }
        x += m.advance * k;
      }
      const origin = this.align * this.width;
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
  get fontBoundingBoxAscent(): number {
    const r = this.resolved;
    return Math.round((r.face.ascender * r.px) / opened(r.face).upem) - this.shift;
  }
  get fontBoundingBoxDescent(): number {
    const r = this.resolved;
    return Math.round((r.face.descender * r.px) / opened(r.face).upem) + this.shift;
  }
}

function shapeRun(r: Resolved, text: string, p: TextRuns, run: TextRun, ink: boolean): HbRunMeasure {
  const face = r.stack[run.face]!;
  const font = opened(face);
  const units = font.upem / r.px;
  return hb().measure(font, text, {
    from: run.from,
    to: run.to,
    script: run.script ? hb().script(run.script) : undefined,
    rtl: run.rtl,
    pairKern: r.kerning ? (pairKerning(face) ?? undefined) : undefined,
    language: r.language,
    features: r.features,
    letterSpacing: r.letterSpacingPx * units,
    wordSpacing: r.wordSpacingPx * units,
    classes: p.classes,
    ink,
  });
}

const SEPARATORS = /[\u2028\u2029]/;
const SEPARATORS_ALL = /[\u2028\u2029]/g;

/** The metrics of `text`, or why Skia measures it (see the top). */
function tryMeasure(state: ContextState, given: string): FontFileMetrics | string {
  // Skia sets a line or paragraph separator as a space, not with the
  // face's glyph for it (Amiri's is empty).
  const text = SEPARATORS.test(given) ? given.replace(SEPARATORS_ALL, ' ') : given;
  const resolved = resolve(state);
  if (!resolved) return 'font';
  const rtl = state.direction === 'rtl';
  const align = alignShare(state.textAlign, rtl);
  if (align === undefined) return `align ${state.textAlign}`;
  const shift = baselineShift(state.textBaseline, resolved);
  if (shift === undefined) return `baseline ${state.textBaseline}`;
  const { stack } = resolved;
  const runs = textRuns(text, (cp) => Math.max(0, stack.findIndex((face) => covers(face, cp))), rtl);
  if (typeof runs === 'string') return runs;
  let width = 0;
  for (const run of runs.runs) width += (shapeRun(resolved, text, runs, run, false).advance * resolved.px) / opened(stack[run.face]!).upem;
  return new FontFileMetrics(width, text, runs, resolved, align, shift);
}

/**
 * The metrics of `text` set as `state` says, measured from the font file;
 * undefined when the run is one Skia still measures (see the top).
 */
export function measureFromFontFile(state: ContextState, text: string): FontFileMetrics | undefined {
  const m = tryMeasure(state, text);
  return typeof m === 'string' ? undefined : m;
}

/** Why Skia measures `text` set as `state` says; undefined when this
 *  measurer answers. For diagnostics. */
export function whyNotMeasured(state: ContextState, text: string): string | undefined {
  const m = tryMeasure(state, text);
  return typeof m === 'string' ? m : undefined;
}

/** Where the HarfBuzz binary is read from, on the first measure. */
export function useHarfBuzzBinary(wasm: () => Uint8Array): void {
  wasmSource = wasm;
}

let installed = false;

/** How this process measures text: `harfbuzz` once the font-file
 *  measurer is installed, else `skia`. */
export function measuringWith(): 'harfbuzz' | 'skia' {
  return installed ? 'harfbuzz' : 'skia';
}

/**
 * Measure on every 2D context of this process from the font files: wrap
 * the setters of the settings a measure reads, so this module knows them
 * without asking Skia, and `measureText`, which answers from HarfBuzz
 * where it can and from Skia where it cannot. `wasm`: the HarfBuzz binary,
 * read on the first measure. Once.
 */
export function installFontFileMeasure(prototype: object, wasm: () => Uint8Array): void {
  if (installed) return;
  installed = true;
  useHarfBuzzBinary(wasm);
  for (const name of TRACKED) {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
    const set = descriptor?.set;
    if (!descriptor || !set || descriptor.configurable === false) continue;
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

/** Forget every face (tests). */
export function forgetMeasuredFaces(): void {
  faces.clear();
  resolvedCache.clear();
}
