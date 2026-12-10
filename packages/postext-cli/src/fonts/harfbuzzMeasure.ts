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
// Skia's context stays: it paints, and it still measures what this module
// does not take yet (#1943): right-to-left runs, scripts other than Latin,
// Greek and Cyrillic, a character the face lacks (Skia falls back glyph by
// glyph), and a context set to another baseline or alignment. Everything
// else is answered here, with the numbers Skia gives on macOS, where its
// widths are the font's design advances:
//
//   width                 the advances, GPOS kerning included, plus
//                         letter spacing after every grapheme (the last
//                         too, none for an invisible character) and word
//                         spacing after every U+0020; letter spacing
//                         turns the optional ligatures off
//   actualBoundingBox*    the outlines' box (`glyf` / `CFF` bounds)
//   fontBoundingBox*      `hhea` ascender and descender, whole pixels

import { fontStringFamilies, parseFontString } from 'postext';
import { HB_CLASS_INVISIBLE, HB_CLASS_SPACE, instantiateHarfBuzzSync, type HarfBuzz, type HbFeatureSet, type HbFontHandle, type HbRunMeasure } from 'postext-pdf';
import { matchedFace } from './skia';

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
// What a run must be for this measurer to answer for it
// ---------------------------------------------------------------------------

/** Characters drawn with no glyph and no advance (soft hyphen, zero-width
 *  space and joiners, bidi marks, variation selectors…), which letter
 *  spacing skips. */
const INVISIBLE = /\p{Default_Ignorable_Code_Point}/u;

/** The scripts this measurer takes (#1942): Latin, Greek and Cyrillic,
 *  with the punctuation, symbols and marks they are set with. The others
 *  stay with Skia until #1943. */
function inScope(cp: number): boolean {
  return cp < 0x0590 // Latin, IPA, spacing modifiers, marks, Greek, Cyrillic, Armenian
    || (cp >= 0x1d00 && cp < 0x2c00) // phonetic extensions, Latin and Greek extended, punctuation, symbols
    || (cp >= 0x2c60 && cp < 0x2c80) // Latin extended-C
    || (cp >= 0x2de0 && cp < 0x2e80) // Cyrillic extended-A, supplemental punctuation
    || (cp >= 0xa640 && cp < 0xa6a0) // Cyrillic extended-B
    || (cp >= 0xa720 && cp < 0xa800) // Latin extended-D
    || (cp >= 0xab30 && cp < 0xab70) // Latin extended-E
    || (cp >= 0xfb00 && cp < 0xfb07) // Latin ligatures
    || (cp >= 0xfe00 && cp < 0xfe10) // variation selectors
    || (cp >= 0xfe20 && cp < 0xfe30); // combining half marks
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
  faces: MeasuredFace[];
  face: MeasuredFace;
  px: number;
  features: HbFeatureSet | null;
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
    // The first family listed that Skia holds faces of: the one it draws
    // the text in (a character it lacks sends the run back to Skia).
    const family = fontStringFamilies(state.font).find((f) => faces.has(f.toLowerCase()));
    const list = family ? faces.get(family.toLowerCase())! : undefined;
    const face = list ? matchedFace(list, request.weight, request.style) : undefined;
    if (list && face) {
      const lang = state.lang === 'inherit' || state.lang === '' ? '' : state.lang;
      out = {
        faces: list,
        face,
        px: Number(size[1]),
        features: features(state.fontKerning !== 'none', letterSpacingPx === 0),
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

const LATIN = /\p{sc=Latn}/u;
const GREEK = /\p{sc=Grek}/u;
const CYRILLIC = /\p{sc=Cyrl}/u;

/** A run of one script, shaped apart as a canvas shapes it. */
interface ScriptRun {
  from: number;
  to: number;
  script: string;
}

/** A measured text, its runs and character classes: what its width was
 *  made of, kept for its ink box. */
interface Prepared {
  text: string;
  runs: ScriptRun[];
  classes: Uint8Array;
}

/** TextMetrics of a run measured here; the ink box is shaped again only
 *  when someone reads it. */
class FontFileMetrics {
  private ink?: { left: number; right: number; ascent: number; descent: number };

  constructor(
    readonly width: number,
    private readonly prepared: Prepared,
    private readonly resolved: Resolved,
  ) {}

  private inkBox(): { left: number; right: number; ascent: number; descent: number } {
    if (!this.ink) {
      const r = this.resolved;
      const font = opened(r.face);
      const k = r.px / font.upem;
      let x = 0;
      let left = Infinity;
      let right = -Infinity;
      let top = -Infinity;
      let bottom = Infinity;
      for (const run of this.prepared.runs) {
        const m = shapeRun(r, this.prepared, run, true);
        if (!Number.isNaN(m.inkLeft)) {
          left = Math.min(left, x + m.inkLeft);
          right = Math.max(right, x + m.inkRight);
          top = Math.max(top, m.inkTop);
          bottom = Math.min(bottom, m.inkBottom);
        }
        x += m.advance;
      }
      this.ink = left === Infinity
        ? { left: 0, right: 0, ascent: 0, descent: 0 }
        : { left: -left * k, right: right * k, ascent: top * k, descent: -bottom * k };
    }
    return this.ink;
  }

  get actualBoundingBoxLeft(): number { return this.inkBox().left; }
  get actualBoundingBoxRight(): number { return this.inkBox().right; }
  get actualBoundingBoxAscent(): number { return this.inkBox().ascent; }
  get actualBoundingBoxDescent(): number { return this.inkBox().descent; }
  get fontBoundingBoxAscent(): number {
    const r = this.resolved;
    return Math.round((r.face.ascender * r.px) / opened(r.face).upem);
  }
  get fontBoundingBoxDescent(): number {
    const r = this.resolved;
    return Math.round((r.face.descender * r.px) / opened(r.face).upem);
  }
}

function shapeRun(r: Resolved, p: Prepared, run: ScriptRun, ink: boolean): HbRunMeasure {
  const font = opened(r.face);
  const units = font.upem / r.px;
  return hb().measure(font, p.text, {
    from: run.from,
    to: run.to,
    script: hb().script(run.script),
    language: r.language,
    features: r.features,
    letterSpacing: r.letterSpacingPx * units,
    wordSpacing: r.wordSpacingPx * units,
    classes: p.classes,
    ink,
  });
}

/** Characters a canvas cuts a run at: no kerning and no ligature across
 *  them (soft hyphen, zero-width space, BOM, bidi marks and controls).
 *  ZWJ, ZWNJ, WJ and variation selectors stay inside a run. */
const RUN_BREAK = /[\u00AD\u200B\u200E\u200F\u202A-\u202E\u2066-\u2069\uFEFF]/;

/**
 * `text` cut into runs of one script and classed for spacing, or
 * undefined when it holds a character this measurer leaves to Skia.
 * Characters of no script (punctuation, digits, spaces, marks) join the
 * run before them; those that open a run join the next script. A run
 * also ends at a {@link RUN_BREAK}, which belongs to no run.
 */
function prepare(face: MeasuredFace, text: string): Prepared | undefined {
  const classes = new Uint8Array(text.length);
  const runs: { from: number; to: number; script?: string }[] = [];
  let current: string | undefined;
  let runFrom = 0;
  const close = (to: number): void => {
    if (to > runFrom) runs.push({ from: runFrom, to, script: current });
  };
  for (let i = 0; i < text.length; i++) {
    const at = i;
    let cp = text.charCodeAt(i);
    if (cp >= 0xd800 && cp < 0xdc00 && i + 1 < text.length) {
      const low = text.charCodeAt(i + 1);
      if (low >= 0xdc00 && low < 0xe000) {
        cp = 0x10000 + ((cp - 0xd800) << 10) + (low - 0xdc00);
        i++;
      }
    }
    if (cp < 0x20) {
      // Shaped as a space; a tab takes word spacing as a space does.
      if (cp === 0x09) classes[at] = HB_CLASS_SPACE;
      continue;
    }
    if (!inScope(cp)) return undefined;
    const ch = String.fromCodePoint(cp);
    if (INVISIBLE.test(ch)) {
      classes[at] = HB_CLASS_INVISIBLE;
      if (RUN_BREAK.test(ch)) {
        close(at);
        runFrom = i + 1;
      }
      continue;
    }
    if (!covers(face, cp)) return undefined;
    if (cp === 0x20) classes[at] = HB_CLASS_SPACE;
    const script = LATIN.test(ch) ? 'Latn' : GREEK.test(ch) ? 'Grek' : CYRILLIC.test(ch) ? 'Cyrl' : undefined;
    if (!script || script === current) continue;
    if (current !== undefined) {
      close(at);
      runFrom = at;
    } else {
      // The runs so far held no script: they take this one.
      for (const run of runs) run.script ??= script;
    }
    current = script;
  }
  close(text.length);
  return { text, runs: runs.map((r) => ({ from: r.from, to: r.to, script: r.script ?? 'Latn' })), classes };
}

/**
 * The metrics of `text` set as `state` says, measured from the font file;
 * undefined when the run is one Skia still measures (see the top).
 */
export function measureFromFontFile(state: ContextState, text: string): FontFileMetrics | undefined {
  if (state.direction === 'rtl') return undefined;
  if (state.textBaseline !== 'alphabetic') return undefined;
  if (state.textAlign !== 'start' && state.textAlign !== 'left') return undefined;
  const resolved = resolve(state);
  if (!resolved) return undefined;
  const prepared = prepare(resolved.face, text);
  if (!prepared) return undefined;
  let advance = 0;
  for (const run of prepared.runs) advance += shapeRun(resolved, prepared, run, false).advance;
  return new FontFileMetrics((advance * resolved.px) / opened(resolved.face).upem, prepared, resolved);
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
