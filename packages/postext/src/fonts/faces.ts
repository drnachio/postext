// The faces a laid-out document set its text in, and which of them the
// font set could not give (#629): a family no face answers for, or a weight
// or slant the family has no face for, which the browser takes from
// another one (the nearest weight as it is, bold drawn heavier, italic
// slanted; #650). Shared by the main thread and the layout worker.

import type { VDTBlock, VDTDocument, VDTLine } from '../vdt.js';
import { standsAsMade } from '../pipeline/build/passMade.js';
import { quoteFamily } from '../measure/font.js';
import { measureTextWidth } from '../measure/canvas.js';
import { parseFontString, type FontFaceRequest } from '../measure/fontString.js';

export type { FontFaceRequest } from '../measure/fontString.js';

/** The part of a `FontFace` the engine reads. */
export interface FontFaceLike {
  family: string;
  /** `'400'`, `'bold'`, or a variable range `'100 900'`. */
  weight: string;
  /** `'normal'`, `'italic'` or `'oblique …'`. */
  style: string;
  status: 'unloaded' | 'loading' | 'loaded' | 'error' | string;
  unicodeRange?: string;
  load?(): Promise<FontFaceLike>;
}

/** The part of a `FontFaceSet` (`document.fonts`, a worker's `self.fonts`)
 *  the engine uses. Tests pass a fake. */
export interface FontFaceSetLike extends Iterable<FontFaceLike> {
  readonly size?: number;
  /** `'loading'` while faces of the set load, up to its `loadingdone`. */
  readonly status?: string;
  load(font: string, text?: string): Promise<FontFaceLike[]>;
  add(face: FontFaceLike): unknown;
  addEventListener?(type: 'loadingdone', listener: (event: { fontfaces?: readonly FontFaceLike[] }) => void): void;
  removeEventListener?(type: 'loadingdone', listener: (event: { fontfaces?: readonly FontFaceLike[] }) => void): void;
}

/** The page's font set (`document.fonts`), a worker's (`self.fonts`), or
 *  undefined where there is none (Node). */
export function defaultFontSet(): FontFaceSetLike | undefined {
  const g = globalThis as { document?: { fonts?: FontFaceSetLike }; fonts?: FontFaceSetLike };
  return g.document?.fonts ?? g.fonts;
}

/** The family of the glyph probe face (#1105, `fonts/glyphFallback.ts`):
 *  no text is set in it, and the font set's record leaves it out. */
export const GLYPH_PROBE_FAMILY = 'Postext Glyph Probe';

/** CSS generic families: always there, never reported. */
const GENERIC_FAMILIES = new Set([
  'serif', 'sans-serif', 'monospace', 'cursive', 'fantasy', 'system-ui', 'ui-serif', 'ui-sans-serif',
  'ui-monospace', 'ui-rounded', 'emoji', 'math', 'fangsong', '-apple-system',
]);

export function isGenericFamily(family: string): boolean {
  return GENERIC_FAMILIES.has(family.trim().toLowerCase());
}

/** A face of the font set, read once. */
export interface IndexedFace {
  weight: [number, number];
  style: 'normal' | 'italic';
  status: string;
}

function unquote(family: string): string {
  const f = family.trim();
  return /^(["']).*\1$/.test(f) ? f.slice(1, -1) : f;
}

function weightRange(weight: string | undefined): [number, number] {
  const parts = (weight ?? '400').trim().split(/\s+/).map((w) => (w === 'bold' ? 700 : w === 'normal' ? 400 : Number(w)));
  const lo = Number.isFinite(parts[0]) ? parts[0]! : 400;
  const hi = Number.isFinite(parts[1]) ? parts[1]! : lo;
  return [Math.min(lo, hi), Math.max(lo, hi)];
}

/** The faces of `fontSet`, by family (lower case); only the families in
 *  `families` when given. */
export function indexFontSet(fontSet: Iterable<FontFaceLike>, families?: ReadonlySet<string>): Map<string, IndexedFace[]> {
  const out = new Map<string, IndexedFace[]>();
  for (const face of fontSet) {
    const family = unquote(face.family).toLowerCase();
    if (families && !families.has(family)) continue;
    let list = out.get(family);
    if (!list) out.set(family, (list = []));
    list.push({ weight: weightRange(face.weight), style: /italic|oblique/i.test(face.style ?? '') ? 'italic' : 'normal', status: face.status });
  }
  return out;
}

function distance(range: [number, number], target: number): number {
  return target < range[0] ? range[0] - target : target > range[1] ? target - range[1] : 0;
}

/**
 * `items` in the order CSS font matching tries them for the weight
 * `desired` (CSS Fonts 4, §5.2), each answering for the weights of
 * `span(item)` (one weight, or the range of a variable face): first those
 * that hold `desired`; then, from 400 to 500, the heavier ones up to 500
 * ascending, the lighter ones descending, the rest of the heavier ones
 * ascending; below 400, the lighter ones descending and then the heavier
 * ones ascending; above 500, the heavier ones ascending and then the
 * lighter ones descending. The one rule the engine's fallback report, the
 * Sandbox's choice of a static cut, the command line and the PDF writer
 * all choose a weight by, so they choose the same face a browser does.
 */
export function cssWeightOrderOf<T>(desired: number, items: readonly T[], span: (item: T) => readonly [number, number]): T[] {
  const holds = items.filter((item) => span(item)[0] <= desired && desired <= span(item)[1]);
  const lighter = items.filter((item) => span(item)[1] < desired).sort((a, b) => span(b)[1] - span(a)[1]);
  const heavier = items.filter((item) => span(item)[0] > desired).sort((a, b) => span(a)[0] - span(b)[0]);
  if (desired >= 400 && desired <= 500) {
    return [...holds, ...heavier.filter((item) => span(item)[0] <= 500), ...lighter, ...heavier.filter((item) => span(item)[0] > 500)];
  }
  return desired < 400 ? [...holds, ...lighter, ...heavier] : [...holds, ...heavier, ...lighter];
}

/**
 * `weights` in the order CSS font matching tries them for `desired`
 * ({@link cssWeightOrderOf}), each once: the first is the weight a browser
 * sets `desired` in when a family has those cuts and no other. A 600 of a
 * family with a 400 and a 700 is its 700, and so is a 550, where the 400
 * is as near; a 450 between a 400 and a 500 is the 500; a 300 is the 400.
 */
export function cssWeightOrder(desired: number, weights: readonly number[]): number[] {
  return cssWeightOrderOf(desired, [...new Set(weights)].sort((a, b) => a - b), (w) => [w, w]);
}

/** The face CSS font matching settles on among `faces` for `target`. */
function matchWeight(faces: readonly IndexedFace[], target: number): IndexedFace | undefined {
  return cssWeightOrderOf(target, faces, (f) => f.weight)[0];
}

/** How `faces` answer for a weight and slant: the face CSS matching
 *  picks, whether it is a face of that weight and slant (`exact`: its
 *  weight, or its variable range, holds the one asked, in the slant
 *  asked), and whether the browser draws it bolder or slanted
 *  (`synthesized`: a bold of 600 or more set from a face of 500 or less;
 *  an italic set from an upright face). A face neither exact nor
 *  synthesized is drawn as it is: the 700 for a 600, the italic for an
 *  upright. Undefined when `faces` is empty. */
export function matchFace(faces: readonly IndexedFace[], weight: number, style: 'normal' | 'italic'): { face: IndexedFace; exact: boolean; synthesized: boolean } | undefined {
  if (faces.length === 0) return undefined;
  const sameStyle = faces.filter((f) => f.style === style);
  const pool = sameStyle.length > 0 ? sameStyle : faces;
  const face = matchWeight(pool, weight)!;
  const syntheticBold = weight >= 600 && face.weight[1] <= 500;
  const syntheticItalic = style === 'italic' && face.style !== 'italic';
  return { face, exact: face.style === style && distance(face.weight, weight) === 0, synthesized: syntheticBold || syntheticItalic };
}

/** A key per face request. */
export function faceRequestKey(f: FontFaceRequest): string {
  return `${f.family.toLowerCase()}|${f.weight}|${f.style}`;
}

/** The faces of a group of lines, as the renderers pick them: a segment's
 *  own font, else the variant of its bold and italic flags. */
function addLines(lines: readonly VDTLine[] | undefined, normal: string | undefined, bold: string | undefined, italic: string | undefined, boldItalic: string | undefined, add: (font: string | undefined) => void): void {
  if (!lines || lines.length === 0) return;
  for (const line of lines) {
    const segments = line.segments;
    if (!segments || segments.length === 0) {
      add(normal);
      continue;
    }
    for (const seg of segments) {
      add(seg.fontString ?? (seg.bold ? (seg.italic ? boldItalic ?? bold ?? italic ?? normal : bold ?? normal) : seg.italic ? italic ?? normal : normal));
      // Annotations set in faces of their own (ruby, warichu, kunten, chips).
      if (seg.ruby !== undefined) walkFonts(seg.ruby, add);
      if (seg.warichu !== undefined) walkFonts(seg.warichu, add);
      if (seg.kunten !== undefined) walkFonts(seg.kunten, add);
      if (seg.chip !== undefined) walkFonts(seg.chip, add);
    }
  }
}

/** Keys whose object holds no font of its own (geometry, raw data,
 *  pictures), skipped by the walk. */
const SKIP_KEYS = new Set(['sourceMap', 'attrSources', 'bbox', 'rect', 'resource', 'config', 'svg', 'mathRender', 'math', 'path', 'paths', 'columns', 'floats', 'palette']);

/** Every `fontString`, `bulletFontString`, `separatorFontString`… under
 *  `node` (the variant sets `boldFontString`, `italicFontString`… are
 *  what a renderer may pick, not what was set: lines say which). */
function walkFonts(node: unknown, add: (font: string | undefined) => void, depth = 0): void {
  if (!node || typeof node !== 'object' || depth > 12) return;
  if (Array.isArray(node)) {
    // Arrays of numbers (source maps, break lists) hold no font.
    if (node.length > 0 && (node[0] === null || typeof node[0] !== 'object')) return;
    for (const item of node) walkFonts(item, add, depth + 1);
    return;
  }
  const rec = node as Record<string, unknown>;
  for (const key in rec) {
    const value = rec[key];
    if (typeof value === 'string') {
      if (key === 'fontString' || ((key.endsWith('FontString')) && !/(?:bold|italic|Bold|Italic)FontString$/.test(key))) add(value);
    } else if (value && typeof value === 'object' && !SKIP_KEYS.has(key)) {
      walkFonts(value, add, depth + 1);
    }
  }
}

/** The fonts a block or a page sets, kept while it stands as the build
 *  before made it (#1637): the pages an edit takes from the build before
 *  are not read again. */
const keptFontLists = new WeakMap<object, string[]>();

function keptFonts<T extends object>(value: T, read: (value: T, add: (font: string | undefined) => void) => void): string[] {
  // Only what stands as made is kept: a page of this build may still be
  // written to by the steps after the reading.
  const made = standsAsMade(value);
  if (made) {
    const kept = keptFontLists.get(value);
    if (kept) return kept;
  }
  const fonts = new Set<string>();
  read(value, (font) => {
    if (font) fonts.add(font);
  });
  const list = [...fonts];
  if (made) keptFontLists.set(value, list);
  return list;
}

/** The fonts of a block: its lines, its resource's, and what it sets
 *  beside them. Hidden blocks paint nothing (e.g. a heading whose design
 *  sits in `page.openerBand`); a block with a `designOverlay` paints only
 *  that overlay, matching `blockItems` (#2229). */
function blockFonts(block: VDTBlock, add: (font: string | undefined) => void): void {
  if (block.hidden) return;
  if (block.designOverlay) {
    walkFonts(block.designOverlay, add);
    return;
  }
  addLines(block.lines, block.fontString, block.boldFontString, block.italicFontString, block.boldItalicFontString, add);
  const rb = block.resourceBlock;
  if (rb) {
    addLines(rb.captionLines, rb.captionFontString, rb.captionBoldFontString, rb.captionItalicFontString, rb.captionBoldItalicFontString, add);
    addLines(rb.noteLines, rb.noteFontString, rb.noteBoldFontString, rb.noteItalicFontString, rb.noteBoldItalicFontString, add);
    // A figure's labels drawn on its picture (#860).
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
    walkFonts(rb, add);
  }
  // Markers, drop caps, heading designs and whatever else the block
  // sets beside its lines (its own `fontString` only when it has lines).
  for (const key in block) {
    if (key === 'fontString' || key === 'lines' || key === 'resourceBlock' || SKIP_KEYS.has(key)) continue;
    const value = (block as unknown as Record<string, unknown>)[key];
    if (typeof value === 'string') {
      if (key.endsWith('FontString') && !/(?:bold|italic|Bold|Italic)FontString$/.test(key) && block.lines.length > 0) add(value);
    } else if (value && typeof value === 'object') {
      walkFonts(value, add);
    }
  }
}

/** The faces (family, weight, slant) the text of a laid-out document is
 *  set in: its blocks' lines and segments, list markers, drop caps,
 *  captions, notes and table cells, running heads, folios and design
 *  texts, line numbers and the lettering of comic pages. */
export function documentFontFaces(doc: VDTDocument): FontFaceRequest[] {
  const fonts = new Set<string>();
  let last: string | undefined;
  const add = (font: string | undefined): void => {
    if (font === last || !font) return;
    last = font;
    fonts.add(font);
  };
  // The blocks of the flow, and floats a page holds outside it.
  const blocks = new Set(doc.blocks);
  for (const page of doc.pages) for (const b of [...(page.floats ?? []), ...(page.marginNotes ?? [])]) blocks.add(b);
  for (const block of blocks) for (const font of keptFonts(block, blockFonts)) add(font);
  // Running heads, folios, opener bands, line numbers, comic lettering.
  for (const page of doc.pages) for (const font of keptFonts(page, (p, a) => walkFonts(p, a))) add(font);
  const out = new Map<string, FontFaceRequest>();
  for (const font of fonts) {
    const face = parseFontString(font);
    if (!face || isGenericFamily(face.family)) continue;
    const key = faceRequestKey(face);
    if (!out.has(key)) out.set(key, face);
  }
  // The family the text falls back to (`symbolFont`): its
  // regular face, which draws for every weight of the text.
  const symbols = doc.config?.symbolFont;
  if (symbols && !isGenericFamily(symbols)) {
    const face: FontFaceRequest = { family: symbols, weight: 400, style: 'normal' };
    const key = faceRequestKey(face);
    if (!out.has(key)) out.set(key, face);
  }
  return [...out.values()];
}

/** Where a face is first set in a laid-out document (#2415): the
 *  book-absolute page and the source of the block, when it has one. */
export interface FontFacePlace {
  pageIndex: number;
  sourceStart?: number;
  sourceEnd?: number;
}

/** The first place each face of {@link documentFontFaces} is set, by
 *  {@link faceRequestKey}: page by page, the blocks of the flow, floats
 *  and margin notes first, then what the page itself sets (running heads,
 *  folios, opener bands). A host reports a face that fell back there. */
export function documentFontFacePlaces(doc: VDTDocument): Map<string, FontFacePlace> {
  const out = new Map<string, FontFacePlace>();
  const offset = doc.pageIndexOffset ?? 0;
  const note = (fonts: readonly string[], place: FontFacePlace) => {
    for (const font of fonts) {
      const face = parseFontString(font);
      if (!face || isGenericFamily(face.family)) continue;
      const key = faceRequestKey(face);
      if (!out.has(key)) out.set(key, place);
    }
  };
  for (const page of doc.pages) {
    const pageIndex = page.index + offset;
    const blocks = [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? []), ...(page.marginNotes ?? [])];
    for (const block of blocks) {
      note(keptFonts(block, blockFonts), {
        pageIndex,
        ...(block.sourceStart !== undefined ? { sourceStart: block.sourceStart, ...(block.sourceEnd !== undefined ? { sourceEnd: block.sourceEnd } : {}) } : {}),
      });
    }
    note(keptFonts(page, (p, a) => walkFonts(p, a)), { pageIndex });
  }
  return out;
}

/** The font families the text of a laid-out document is set in. */
export function documentFontFamilies(doc: VDTDocument): string[] {
  return [...new Set(documentFontFaces(doc).map((f) => f.family))];
}

const PROBE = 'mmmmmmmmmmlliWWQq@#0123';
const GENERICS = ['monospace', 'serif', 'sans-serif'];

/**
 * The families no font answers for — neither registered nor installed — so
 * their text was measured with a generic fallback. A family is there when
 * naming it in front of a generic family changes the width of a probe
 * string for at least one of three generics.
 */
export function unavailableFontFamilies(
  families: string[],
  measureWidth: (font: string, text: string) => number,
): string[] {
  return families.filter((family) => GENERICS.every((generic) =>
    measureWidth(`72px ${quoteFamily(family)}, ${generic}`, PROBE) === measureWidth(`72px ${generic}`, PROBE)));
}

/** Why a face fell back: no loaded face answered, so the text was set in
 *  the fallback font (`missing`), or the family has no face of that
 *  weight or slant and the browser drew it from another one, as it is or
 *  made bolder or slanted (`synthesized`). */
export type FontFallbackReason = 'missing' | 'synthesized';

export interface FontFallback extends FontFaceRequest {
  reason: FontFallbackReason;
}

export interface FontFallbackOptions {
  /** Width of `text` in `font`, for the probe that tells an installed
   *  family from a missing one. Default: the engine's measuring canvas,
   *  when there is one. Null: no probe (a family with no face in the set
   *  is missing). */
  measureWidth?: ((font: string, text: string) => number) | null;
}

function canMeasure(): boolean {
  const g = globalThis as { OffscreenCanvas?: unknown; document?: { createElement?: unknown } };
  return typeof g.OffscreenCanvas !== 'undefined' || typeof g.document?.createElement === 'function';
}

/** Whether an installed family answered the probe, per family (lower
 *  case); reset when the font set changes (`fontSetChanged`). */
const installed = new Map<string, boolean>();

/** Forget the probe's answers (the faces changed). */
export function forgetInstalledFamilies(): void {
  installed.clear();
}

/**
 * The faces of `faces` that `fontSet` could not give. The weight and slant
 * are matched among the faces the family declares, as CSS does (#650).
 * `missing`: the family has no face (and is not installed, by the width
 * probe), or the one matching settles on has not loaded, so the browser
 * set the text in the fallback font. `synthesized`: that face is loaded
 * but is not one of the weight and slant asked — the 700 answering for a
 * 600, a regular made bold, an upright slanted — so the text was measured
 * with another cut than the file a PDF embeds for the face. Generic
 * families are never reported.
 */
export function fontFallbacks(faces: readonly FontFaceRequest[], fontSet: Iterable<FontFaceLike>, options?: FontFallbackOptions): FontFallback[] {
  const wanted = faces.filter((f) => !isGenericFamily(f.family));
  if (wanted.length === 0) return [];
  const index = indexFontSet(fontSet, new Set(wanted.map((f) => f.family.toLowerCase())));
  const measure = options?.measureWidth === undefined ? (canMeasure() ? (font: string, text: string) => measureTextWidth(text, font) : null) : options.measureWidth;
  const out: FontFallback[] = [];
  for (const f of wanted) {
    const lower = f.family.toLowerCase();
    const declared = index.get(lower) ?? [];
    const loaded = declared.filter((d) => d.status === 'loaded');
    if (loaded.length === 0) {
      // A family nobody declared may be installed on the system.
      if (declared.length === 0 && measure) {
        let there = installed.get(lower);
        if (there === undefined) {
          there = unavailableFontFamilies([f.family], measure).length === 0;
          installed.set(lower, there);
        }
        if (there) continue;
      }
      out.push({ ...f, reason: 'missing' });
      continue;
    }
    // The cut matching settles on, among loaded faces and others alike:
    // until one of its files (a cut may come as `unicode-range` slices)
    // has loaded, the browser sets the text in the fallback font, not in
    // a neighbour that is there.
    const cut = matchFace(declared, f.weight, f.style)!;
    const there = loaded.some((d) => d.style === cut.face.style && d.weight[0] === cut.face.weight[0] && d.weight[1] === cut.face.weight[1]);
    if (!there) out.push({ ...f, reason: 'missing' });
    else if (!cut.exact) out.push({ ...f, reason: 'synthesized' });
  }
  return out;
}
