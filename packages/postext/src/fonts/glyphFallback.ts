// Characters a face has no glyph for (#1105). When a character the text
// sets in a face is missing from it, the browser (or Skia) quietly takes it
// from the next family of the font list, or from a face the system picks:
// an arrow drawn in a fallback serif beside a sans text face. The build
// reports it as a `glyphFallback` warning per face, naming the characters
// and, when one family of the list has them all, the family that drew
// them.
//
// Whether a face has a character is asked of one of two sources:
//
// - the glyph probe, in a browser or a worker: a face (`Postext Glyph
//   Probe`) whose `cmap` maps all of Unicode to one glyph of an advance no
//   text face has, declared in the font set the engine measures with. A
//   character measured in `"Face", "Postext Glyph Probe"` comes out at the
//   probe's advance exactly when the face lacks it, so the face's `cmap` is
//   read by the browser itself, with the slices (`unicode-range`) it
//   loaded. `installGlyphProbe` declares it (`prepareFonts` and the layout
//   worker do);
// - the `cmap` of the face's files, registered with
//   `registerFontCoverage` (the command line registers every face it
//   loads), where there is no font set to probe.
//
// A face neither source knows of is not checked.

import type { VDTBlock, VDTDocument, VDTLine } from '../vdt.js';
import { quoteFamily } from '../measure/font.js';
import { measureTextWidth } from '../measure/canvas.js';
import { fontStringFamilies, parseFontString, type FontFaceRequest } from '../measure/fontString.js';
import { parseUnicodeRange } from '../svg/fontRegistry.js';
import { defaultFontSet, isGenericFamily, faceRequestKey, GLYPH_PROBE_FAMILY, type FontFaceLike, type FontFaceSetLike } from './faces.js';
import { intersectRanges, rangesHave, sfntCodePointRanges, unionRanges, type CodePointRanges } from './cmap.js';
import { minimalFont } from './minimalFont.js';
import { baseFontFamily, isFeatureFamily } from './figureStyle.js';
import { forgetStrikeout, registerStrikeout } from './strikeout.js';
import { scanGlyphFallbacksWasm, walkDocumentTexts, type WasmGlyphFallbackScan } from './glyphFallbackWasm.js';

/** Characters of one face that another face drew. */
export interface GlyphFallback extends FontFaceRequest {
  /** The characters, each once, in the order the text first sets them;
   *  at most {@link GLYPH_FALLBACK_LISTED} of them. */
  characters: string[];
  /** How many characters in all. */
  count: number;
  /** The family of the font list that has every one of them (the next
   *  family after the face, or a generic family such as `serif`), or
   *  undefined when none has them all: a face the system picks draws them. */
  supplier?: string;
}

/** How many characters a warning lists. */
export const GLYPH_FALLBACK_LISTED = 24;

// --- The glyph probe -------------------------------------------------------

/** The family of the glyph probe face. */
export { GLYPH_PROBE_FAMILY };
/** The probe's advance, in em: no text face has a glyph this wide. */
const PROBE_ADVANCE_EM = 7.31;
const PROBE_SIZE_PX = 100;

/** The font sets the probe was declared in. */
const probed = new WeakSet<object>();
let probeBytes: Uint8Array | undefined;

type FontFaceConstructor = new (family: string, source: ArrayBuffer | ArrayBufferView, descriptors?: FontFaceDescriptors) => FontFaceLike;

/**
 * Declare the glyph probe in `fontSet` (by default the one the engine
 * measures with: `document.fonts`, a worker's `self.fonts`), once. Resolves
 * true when it is there. Where there is no `FontFace` (Node) it does
 * nothing and resolves false.
 */
export async function installGlyphProbe(fontSet?: FontFaceSetLike | null, FontFaceCtor?: FontFaceConstructor): Promise<boolean> {
  const set = fontSet === undefined ? defaultFontSet() : fontSet;
  if (!set) return false;
  if (probed.has(set)) return true;
  const Ctor = FontFaceCtor ?? (globalThis as { FontFace?: FontFaceConstructor }).FontFace;
  if (!Ctor) return false;
  probeBytes ??= minimalFont({ family: GLYPH_PROBE_FAMILY, ranges: [[0, 0x10ffff]], advanceEm: PROBE_ADVANCE_EM });
  try {
    const face = new Ctor(GLYPH_PROBE_FAMILY, probeBytes.slice(), { weight: '1 1000', style: 'normal' });
    if (face.load) await face.load();
    if (face.status !== undefined && face.status !== 'loaded') return false;
    set.add(face);
    probed.add(set);
    return true;
  } catch {
    return false;
  }
}

/** Whether the probe is declared in the font set the engine measures with. */
function probeReady(): boolean {
  const set = defaultFontSet();
  return !!set && probed.has(set);
}

function probeFont(family: string, weight: number, style: 'normal' | 'italic'): string {
  return `${style === 'italic' ? 'italic ' : ''}${weight} ${PROBE_SIZE_PX}px ${quoteFamily(family)}, ${quoteFamily(GLYPH_PROBE_FAMILY)}`;
}

/** Whether `family` (a generic one too) draws `ch` itself, by the probe. */
function probeHas(family: string, weight: number, style: 'normal' | 'italic', ch: string): boolean {
  const font = isGenericFamily(family)
    ? `${style === 'italic' ? 'italic ' : ''}${weight} ${PROBE_SIZE_PX}px ${family}, ${quoteFamily(GLYPH_PROBE_FAMILY)}`
    : probeFont(family, weight, style);
  return Math.abs(measureTextWidth(ch, font) - PROBE_ADVANCE_EM * PROBE_SIZE_PX) > 0.5;
}

// --- Registered coverage ---------------------------------------------------

interface CoverageEntry {
  family: string;
  weight: [number, number];
  style: 'normal' | 'italic';
  ranges: CodePointRanges;
}

const coverage: CoverageEntry[] = [];
export const coverageFamilies = (): Set<string> | undefined => coverage.length ? new Set(coverage.map(e => e.family)) : undefined;
/** What the registered files cover for each face asked (`family|weight|
 *  style`, null: no file of the family), kept until the files change
 *  (#1635): the slices of a face were merged again for every document
 *  checked, twice, and a Chinese face has a hundred of them. */
const coverageOf = new Map<string, CodePointRanges | null>();
let coverageEpoch = 0;

/** Monotonic version bumped whenever registered font coverage changes. */
export function fontCoverageEpoch(): number {
  return coverageEpoch;
}

function weightRange(weight: number | string): [number, number] {
  if (typeof weight === 'number') return [weight, weight];
  const parts = weight.trim().split(/\s+/).map((w) => (w === 'bold' ? 700 : w === 'normal' ? 400 : Number(w)));
  const lo = Number.isFinite(parts[0]) ? parts[0]! : 400;
  const hi = Number.isFinite(parts[1]) ? parts[1]! : lo;
  return [Math.min(lo, hi), Math.max(lo, hi)];
}

/**
 * Register what a file of a face covers: its bytes (TrueType or OpenType,
 * whose `cmap` is read) or the code points as intervals, and, for a slice
 * of a family, its `unicode-range`. A face's files add up. The bytes'
 * strikeout is read too (`fonts/strikeout.ts`). Returns false
 * when the bytes could not be read (a WOFF or WOFF2 file: pass the
 * decompressed bytes).
 */
export function registerFontCoverage(
  family: string,
  weight: number | string,
  style: 'normal' | 'italic' | string,
  file: Uint8Array | ArrayBuffer | CodePointRanges,
  unicodeRange?: string,
): boolean {
  const read = Array.isArray(file)
    ? file as CodePointRanges
    : sfntCodePointRanges(file instanceof Uint8Array ? file : new Uint8Array(file as ArrayBuffer));
  if (!read) return false;
  if (!Array.isArray(file)) registerStrikeout(family, weight, style, file instanceof Uint8Array ? file : new Uint8Array(file as ArrayBuffer));
  const slice = parseUnicodeRange(unicodeRange);
  const ranges = slice ? intersectRanges(read, slice) : read;
  // A feature family (#1237) covers what its base family's files cover.
  coverage.push({ family: baseFontFamily(family).toLowerCase(), weight: weightRange(weight), style: /italic|oblique/i.test(style) ? 'italic' : 'normal', ranges });
  coverageOf.clear();
  coverageEpoch++;
  return true;
}

/** Forget the coverage registered for `families` (all of it without). */
export function forgetFontCoverage(families?: Iterable<string>): void {
  forgetStrikeout(families);
  coverageOf.clear();
  coverageEpoch++;
  if (!families) {
    coverage.length = 0;
    return;
  }
  // A feature family's files are its base family's, forgotten with it.
  const drop = new Set([...families].filter((f) => !isFeatureFamily(f)).map((f) => f.toLowerCase()));
  for (let i = coverage.length - 1; i >= 0; i--) if (drop.has(coverage[i]!.family)) coverage.splice(i, 1);
}

/** What the registered files of the cut CSS matching settles on for a
 *  face cover: its slant first, the nearest weight. Undefined when no file
 *  of the family is registered. */
function registeredCoverage(family: string, weight: number, style: 'normal' | 'italic'): CodePointRanges | undefined {
  const lower = baseFontFamily(family).toLowerCase();
  const own = coverage.filter((e) => e.family === lower);
  if (own.length === 0) return undefined;
  const sameStyle = own.filter((e) => e.style === style);
  const pool = sameStyle.length > 0 ? sameStyle : own;
  const distance = (e: CoverageEntry) => (weight < e.weight[0] ? e.weight[0] - weight : weight > e.weight[1] ? weight - e.weight[1] : 0);
  const best = Math.min(...pool.map(distance));
  const cut = pool.filter((e) => distance(e) === best);
  // The files of the one cut (its slices), by its weight range.
  const w = cut[0]!.weight;
  return unionRanges(cut.filter((e) => e.weight[0] === w[0] && e.weight[1] === w[1]).map((e) => e.ranges));
}

// --- What the text sets in each face ---------------------------------------

/** A character no face is asked for: spaces, controls, format characters
 *  (joiners, soft hyphens, bidi marks), combining marks and variation
 *  selectors, which go with the letter before them. */
export const SKIPPED = /^[\p{Z}\p{Cc}\p{Cf}\p{M}\p{Cs}]$/u;

/** BMP ranges verified to contain zero characters matching {@link SKIPPED}
 *  (`/^[\p{Z}\p{Cc}\p{Cf}\p{M}\p{Cs}]$/u`), bypassing the Unicode regex for
 *  CJK, Hangul, Kana, Latin Extended, Arabic letters, Greek and Cyrillic. */
function isFastNonSkippedBmp(c: number): boolean {
  return (c >= 0x4e00 && c <= 0x9fff)
    || (c >= 0x00c0 && c <= 0x02ff)
    || (c >= 0x0620 && c <= 0x064a)
    || (c >= 0x3400 && c <= 0x4dbf)
    || (c >= 0xac00 && c <= 0xd7a3)
    || (c >= 0x3041 && c <= 0x3096)
    || (c >= 0x30a1 && c <= 0x30fa)
    || (c >= 0x3001 && c <= 0x3029)
    || (c >= 0xff01 && c <= 0xff60)
    || (c >= 0x0370 && c <= 0x0482)
    || (c >= 0xf900 && c <= 0xfaff);
}

/** {@link SKIPPED} for one character, the ASCII and common BMP letter ranges
 *  answered without the regex: every character of a document is asked (#1606). */
export function skippedChar(ch: string): boolean {
  const code = ch.charCodeAt(0);
  if (code < 0x80) return code <= 0x20 || code === 0x7f;
  if (isFastNonSkippedBmp(code)) return false;
  return SKIPPED.test(ch);
}

export type Add = (font: string | undefined, text: string | undefined) => void;

export function addLines(lines: readonly VDTLine[] | undefined, normal: string | undefined, bold: string | undefined, italic: string | undefined, boldItalic: string | undefined, add: Add): void {
  if (!lines) return;
  for (const line of lines) {
    const segments = line.segments;
    if (!segments || segments.length === 0) {
      add(normal, line.text);
      continue;
    }
    for (const seg of segments) {
      if (seg.kind !== 'text' || seg.leader === 'rule') continue;
      add(seg.fontString ?? (seg.bold ? (seg.italic ? boldItalic ?? bold ?? italic ?? normal : bold ?? normal) : seg.italic ? italic ?? normal : normal), seg.text);
      if (seg.ruby !== undefined) walkTexts(seg.ruby, add);
      if (seg.chip !== undefined) walkTexts(seg.chip, add);
    }
  }
}

const SKIP_KEYS = new Set(['sourceMap', 'attrSources', 'bbox', 'rect', 'resource', 'config', 'svg', 'mathRender', 'math', 'path', 'paths', 'columns', 'floats', 'marginNotes', 'palette']);

/** Every object under `node` with a `fontString` and a `text` (a running
 *  head's, a folio's, a marker's, a chip's). */
function walkTexts(node: unknown, add: Add, depth = 0): void {
  if (!node || typeof node !== 'object' || depth > 12) return;
  if (Array.isArray(node)) {
    if (node.length > 0 && (node[0] === null || typeof node[0] !== 'object')) return;
    for (const item of node) walkTexts(item, add, depth + 1);
    return;
  }
  const rec = node as Record<string, unknown>;
  if (typeof rec.fontString === 'string' && typeof rec.text === 'string') add(rec.fontString, rec.text);
  for (const key in rec) {
    const value = rec[key];
    if (!value || typeof value !== 'object' || SKIP_KEYS.has(key)) continue;
    if (key === 'lines' && rec.kind === 'text' && typeof rec.fontString === 'string' && Array.isArray(value)) {
      // A plain design line inherits the containing block's face. A line
      // with positioned runs paints those runs in their own faces (#2534).
      for (const line of value) {
        if (typeof line?.text === 'string' && !line.runs?.length) add(rec.fontString, line.text);
        walkTexts(line, add, depth + 2);
      }
    } else {
      walkTexts(value, add, depth + 1);
    }
  }
}

/** The characters a laid-out document sets in each font shorthand: its
 *  lines (paragraphs, headings, list items, captions, notes, table cells,
 *  figure labels) and the texts the pages set beside them. */
export function documentFontTexts(doc: VDTDocument): Map<string, Set<string>> {
  return readDocumentTexts(doc).chars;
}

/** What one reading of a document found, by font shorthand: the characters
 *  set in it and the texts they were read from. The check of the faces
 *  and the search for the places read the same document one after the
 *  other (#1635): a text the first read in a shorthand whose characters
 *  its face all has needs no second look. */
export interface DocumentTexts {
  chars: Map<string, Set<string>>;
  texts: Map<string, Set<string>>;
  /** Set by {@link readDocumentTexts}: the reading holds every shorthand
   *  the document sets, so one it does not name sets nothing (#1637). */
  complete?: true;
  /** Per-font missing characters recorded by {@link glyphFallbacks} under
   *  default sources, reused by `glyphFallbackPlaces` to avoid re-checking
   *  every unique character twice. */
  missingByFont?: Map<string, readonly string[]>;
  missingEpoch?: number;
}

const ASCII_CHARS: readonly string[] = Array.from({ length: 128 }, (_, i) => String.fromCharCode(i));
const BMP_POOL: Uint32Array[] = [];
const BMP_POOL_MAX = 32;

function cachedCoverageRanges(family: string, weight: number, style: 'normal' | 'italic'): CodePointRanges | null {
  const key = `${family.toLowerCase()}|${weight}|${style}`;
  let ranges = coverageOf.get(key);
  if (ranges === undefined) {
    ranges = registeredCoverage(family, weight, style) ?? null;
    coverageOf.set(key, ranges);
  }
  return ranges;
}

/** Fast Rust/WASM batch scan for registered font coverage (null when probe or
 *  WASM is unavailable). Used by `drivers.ts` to skip JS `Set<string>` scans. */
export function scanDocumentGlyphFallbacks(
  doc: VDTDocument,
  options: { skip?: ReadonlySet<string>; symbolFont?: string } = {},
): WasmGlyphFallbackScan | null {
  if (probeReady() || coverage.length === 0) return null;
  const sources = defaultSources();
  if (!sources) return null;
  return scanGlyphFallbacksWasm(
    doc,
    coverageEpoch,
    (d, add) => walkDocumentTexts(d, readBlockTexts, walkTexts, add),
    cachedCoverageRanges,
    sources.hasGlyph,
    options.skip,
    options.symbolFont,
  );
}

export function readDocumentTexts(doc: VDTDocument): DocumentTexts {
  // Per-font BMP bitset (Uint32Array(2048) = 8 KB) + astral set (#2160):
  // checks each code point at most once in exact first-appearance order
  // without per-segment Set<string> hashing or JS string iterators.
  interface FontScan {
    chars: Set<string>;
    bmp: Uint32Array;
    astral?: Set<number>;
  }
  const scans = new Map<string, FontScan>();
  let font0: string | undefined;
  let scan0!: FontScan;
  const add: Add = (font, text) => {
    if (!font || !text) return;
    if (font !== font0) {
      let scan = scans.get(font);
      if (!scan) scans.set(font, (scan = { chars: new Set(), bmp: BMP_POOL.pop() ?? new Uint32Array(2048) }));
      font0 = font;
      scan0 = scan;
    }
    const bmp = scan0.bmp;
    const set = scan0.chars;
    const len = text.length;
    for (let i = 0; i < len; i++) {
      const c = text.charCodeAt(i);
      if (c >= 0xd800 && c <= 0xdbff) {
        if (i + 1 < len) {
          const lo = text.charCodeAt(i + 1);
          if (lo >= 0xdc00 && lo <= 0xdfff) {
            i++;
            const cp = ((c - 0xd800) << 10) + (lo - 0xdc00) + 0x10000;
            let astral = scan0.astral;
            if (!astral) scan0.astral = astral = new Set();
            if (!astral.has(cp)) {
              astral.add(cp);
              const ch = String.fromCodePoint(cp);
              if (!SKIPPED.test(ch)) set.add(ch);
            }
          }
        }
        continue;
      }
      const wordIdx = c >>> 5;
      const bit = 1 << (c & 31);
      if ((bmp[wordIdx]! & bit) !== 0) continue;
      bmp[wordIdx] = bmp[wordIdx]! | bit;
      if (c < 0x80) {
        if (c > 0x20 && c !== 0x7f) set.add(ASCII_CHARS[c]!);
      } else if (isFastNonSkippedBmp(c)) {
        set.add(String.fromCharCode(c));
      } else if (c < 0xdc00 || c > 0xdfff) {
        const ch = String.fromCharCode(c);
        if (!SKIPPED.test(ch)) set.add(ch);
      }
    }
  };
  try {
    walkDocumentTexts(doc, readBlockTexts, walkTexts, add);
    const out = new Map<string, Set<string>>();
    for (const [font, scan] of scans) out.set(font, scan.chars);
    return { chars: out, texts: new Map(), complete: true };
  } finally {
    for (const scan of scans.values()) {
      if (BMP_POOL.length >= BMP_POOL_MAX) break;
      scan.bmp.fill(0);
      BMP_POOL.push(scan.bmp);
    }
  }
}

export function readBlockTexts(block: VDTBlock, add: Add): void {
  if (block.hidden) return;
  if (block.designOverlay) {
    walkTexts(block.designOverlay, add);
    return;
  }
  addLines(block.lines, block.fontString, block.boldFontString, block.italicFontString, block.boldItalicFontString, add);
  // List and TOC markers (#2306), drop caps, and code-callout chips set beside the block's lines.
  if (block.lines.length > 0) {
    if (block.bulletChip) {
      walkTexts(block.bulletChip, add);
    } else if (!block.bulletBox && block.bulletText && block.bulletFontString) {
      add(block.bulletFontString, block.bulletText);
      const sepFont = block.separatorFontString ?? block.bulletFontString;
      if (block.separatorText) add(sepFont, block.separatorText);
      if (block.prefixText) add(sepFont, block.prefixText);
    }
  }
  if (block.dropCap) {
    add(block.dropCap.fontString, block.dropCap.text);
    if (block.dropCap.hang) add(block.dropCap.hang.fontString, block.dropCap.hang.text);
  }
  const rb = block.resourceBlock;
  if (rb) {
    addLines(rb.captionLines, rb.captionFontString, rb.captionBoldFontString, rb.captionItalicFontString, rb.captionBoldItalicFontString, add);
    addLines(rb.noteLines, rb.noteFontString, rb.noteBoldFontString, rb.noteItalicFontString, rb.noteBoldItalicFontString, add);
    for (const label of rb.labels ?? []) {
      const l = label.layout;
      if (l) addLines(l.lines, l.fontString, l.boldFontString, l.italicFontString, l.boldItalicFontString, add);
    }
    const t = rb.table;
    if (t) {
      for (const cell of t.cells) {
        if (cell.isHeader) addLines(cell.lines, t.headerFontString, t.headerBoldFontString, t.headerItalicFontString, t.headerBoldItalicFontString, add);
        else addLines(cell.lines, t.fontString, t.boldFontString, t.italicFontString, t.boldItalicFontString, add);
      }
    }
  }
}

// --- The check -------------------------------------------------------------

export type HasGlyph = (family: string, weight: number, style: 'normal' | 'italic', ch: string) => boolean | undefined;
type SupplierOf = (face: FontFaceRequest, ch: string) => string | undefined;

export interface GlyphFallbackOptions {
  /** Whether a family (a generic one too) draws a character itself:
   *  true, false, or undefined when it is not known. Default: the glyph
   *  probe where it is declared, else the registered coverage. */
  hasGlyph?: HasGlyph;
  /** The family that drew a character `face` lacks, when the font list
   *  names none that has it. Default, with the probe: the generic family
   *  (`serif`, `sans-serif`, `monospace`) that has the character and
   *  draws it at the width the face's text got. */
  supplierOf?: SupplierOf;
  /** Faces left out (a face the font set could not give at all is
   *  reported as a `fontFallback`, not character by character). */
  skip?: ReadonlySet<string>;
  /** The document's `symbolFont` (#1460): the characters it draws are
   *  drawn where the document asked, so no family is advised for them
   *  (`glyphFallbackAt` still says where they are). */
  symbolFont?: string;
  /** What {@link readDocumentTexts} found in the document checked, when
   *  the caller already read it (one document, as it is now). */
  reading?: DocumentTexts;
}

/** Whether `symbolFont` draws `ch` for a face of `weight` and `style`: in
 *  that cut, or in its regular face, the one every output loads (#1460). */
export function symbolFontHas(hasGlyph: HasGlyph, symbolFont: string | undefined, weight: number, style: 'normal' | 'italic', ch: string): boolean {
  if (!symbolFont) return false;
  return hasGlyph(symbolFont, weight, style, ch) === true || hasGlyph(symbolFont, 400, 'normal', ch) === true;
}

const GENERIC_SUPPLIERS = ['serif', 'sans-serif', 'monospace'] as const;

const faceFont = (face: FontFaceRequest, family: string): string =>
  `${face.style === 'italic' ? 'italic ' : ''}${face.weight} ${PROBE_SIZE_PX}px ${family}`;

/** Whether {@link defaultSources} has something to answer with. */
export function glyphSourcesReady(): boolean {
  return probeReady() || coverage.length > 0;
}

/** The default sources (see the module comment): the probe where it is
 *  declared, else the registered files; undefined when there is neither. */
export function defaultSources(): { hasGlyph: HasGlyph; supplierOf?: SupplierOf } | undefined {
  if (probeReady()) {
    return {
      hasGlyph: probeHas,
      supplierOf: (face, ch) => {
        const own = measureTextWidth(ch, faceFont(face, quoteFamily(face.family)));
        return GENERIC_SUPPLIERS.find((g) => probeHas(g, face.weight, face.style, ch)
          && Math.abs(measureTextWidth(ch, faceFont(face, g)) - own) < 0.01);
      },
    };
  }
  if (coverage.length === 0) return undefined;
  const known = coverageOf;
  // The face asked last: a run of characters asks the same one, and its
  // key is not built again for each (#1606).
  let lastFamily: string | undefined;
  let lastWeight = 0;
  let lastStyle = '';
  let last: CodePointRanges | null = null;
  return {
    hasGlyph: (family, weight, style, ch) => {
      if (family !== lastFamily || weight !== lastWeight || style !== lastStyle) {
        const key = `${family.toLowerCase()}|${weight}|${style}`;
        let ranges = known.get(key);
        if (ranges === undefined) {
          ranges = registeredCoverage(family, weight, style) ?? null;
          known.set(key, ranges);
        }
        lastFamily = family;
        lastWeight = weight;
        lastStyle = style;
        last = ranges;
      }
      return last ? rangesHave(last, ch.codePointAt(0)!) : undefined;
    },
  };
}

/**
 * The faces of `docs` some of whose characters another face drew (see the
 * module comment), one entry per face whatever document or font list set
 * them. Generic families and the faces in `options.skip` are not checked.
 */
export function glyphFallbacks(docs: VDTDocument | readonly VDTDocument[], options: GlyphFallbackOptions = {}): GlyphFallback[] {
  if (!options.hasGlyph && !options.supplierOf && !options.reading && !Array.isArray(docs)) {
    const fast = scanDocumentGlyphFallbacks(docs as VDTDocument, options);
    if (fast) return fast.fallbacks;
  }
  const sources = options.hasGlyph ? { hasGlyph: options.hasGlyph } : defaultSources();
  if (!sources) return [];
  const { hasGlyph } = sources;
  const supplierOf = options.supplierOf ?? ('supplierOf' in sources ? sources.supplierOf : undefined);
  const list = Array.isArray(docs) ? docs as readonly VDTDocument[] : [docs as VDTDocument];
  interface Found { face: FontFaceRequest; chars: string[]; seen: Set<string>; suppliers: Set<string> }
  const found = new Map<string, Found>();
  const order: string[] = [];
  const EMPTY_MISSING: readonly string[] = [];
  const trackReading = !options.hasGlyph && list.length === 1 && options.reading !== undefined;
  const missingByFont = trackReading ? (options.reading!.missingByFont = new Map<string, readonly string[]>()) : undefined;
  if (trackReading) options.reading!.missingEpoch = coverageEpoch;
  for (const doc of list) {
    for (const [font, chars] of (list.length === 1 && options.reading ? options.reading : readDocumentTexts(doc)).chars) {
      const face = parseFontString(font);
      if (!face || isGenericFamily(face.family) || face.family === GLYPH_PROBE_FAMILY) continue;
      const key = faceRequestKey(face);
      if (options.skip?.has(key)) continue;
      // A shorthand that lists families after its own (a host's): the
      // first of them that has the character drew it.
      const rest = fontStringFamilies(font).slice(1).filter((f) => f.toLowerCase() !== face.family.toLowerCase());
      let e = found.get(key);
      let fontMissing: string[] | undefined;
      for (const ch of chars) {
        if (e?.seen.has(ch)) {
          if (trackReading) (fontMissing ??= []).push(ch);
          continue;
        }
        if (hasGlyph(face.family, face.weight, face.style, ch) !== false) continue;
        if (trackReading) (fontMissing ??= []).push(ch);
        // Set in the symbol font, as the document asked: nothing to advise.
        if (symbolFontHas(hasGlyph, options.symbolFont, face.weight, face.style, ch)) continue;
        if (!e) {
          found.set(key, (e = { face, chars: [], seen: new Set(), suppliers: new Set() }));
          order.push(key);
        }
        e.seen.add(ch);
        e.chars.push(ch);
        e.suppliers.add(rest.find((f) => hasGlyph(f, face.weight, face.style, ch) === true) ?? supplierOf?.(face, ch) ?? '');
      }
      if (missingByFont) missingByFont.set(font, fontMissing ?? EMPTY_MISSING);
    }
  }
  return order.map((key) => {
    const e = found.get(key)!;
    const only = e.suppliers.size === 1 ? [...e.suppliers][0] : '';
    return {
      family: e.face.family,
      weight: e.face.weight,
      style: e.face.style,
      characters: e.chars.slice(0, GLYPH_FALLBACK_LISTED),
      count: e.chars.length,
      ...(only ? { supplier: only } : {}),
    };
  });
}
