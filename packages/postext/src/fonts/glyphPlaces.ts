// Where the characters a face lacks are (#1460): the block of each page
// that sets them, apart for each family that draws them. Split out of
// glyphFallback.ts, which says which faces lack what.

import type { VDTDocument } from '../vdt.js';
import { fontStringFamilies, parseFontString, type FontFaceRequest } from '../measure/fontString.js';
import { faceRequestKey, GLYPH_PROBE_FAMILY, isGenericFamily } from './faces.js';
import { defaultSources, fontCoverageEpoch, GLYPH_FALLBACK_LISTED, readBlockTexts, skippedChar, symbolFontHas, type Add, type GlyphFallbackOptions } from './glyphFallback.js';

/** Characters a face lacks, in one block of one page: where a
 *  `glyphFallback` names a face, this says which paragraph sets them. The
 *  characters one family draws come apart from those no family has. */
export interface GlyphFallbackPlace extends FontFaceRequest {
  /** The characters, each once, in the order the block sets them. */
  characters: string[];
  /** The family of the font list that draws them (the `symbolFont`,
   *  say); undefined for the characters no family of the list has. */
  supplier?: string;
  /** The block that sets them (`VDTBlock.id`): its lines, or the caption,
   *  the note and the cells of the resource it holds. */
  blockId: string;
  /** The source range of the block, when it has one. */
  sourceStart?: number;
  sourceEnd?: number;
  pageIndex: number;
}

/** How many places a document reports at most. */
export const GLYPH_FALLBACK_PLACES = 200;

/**
 * The blocks of `doc` that set characters their face lacks, one entry per
 * block, face, page and family that draws them, in page order, at most
 * {@link GLYPH_FALLBACK_PLACES}. Read from the same sources as
 * `glyphFallbacks`; empty when there is neither a probe nor registered
 * coverage. The `symbolFont` (`options.symbolFont`) draws a character in
 * its regular face too, the one every output loads.
 */
export function glyphFallbackPlaces(doc: VDTDocument, options: Pick<GlyphFallbackOptions, 'hasGlyph' | 'skip' | 'symbolFont' | 'reading'> = {}): GlyphFallbackPlace[] {
  const sources = options.hasGlyph ? { hasGlyph: options.hasGlyph } : defaultSources();
  if (!sources) return [];
  const { hasGlyph } = sources;
  const symbols = options.symbolFont?.trim().toLowerCase();
  // Every text of the document comes through here, most of them many
  // times (#1606): a font shorthand is parsed once, and the characters a
  // face lacks in a text are found once, whichever blocks set it.
  interface Checked {
    face: FontFaceRequest; key: string; rest: string[]; lacks: Map<string, boolean>; texts: Map<string, readonly string[]>;
    /** The texts the caller's reading found in this shorthand, when the
     *  face has every character of them: none lacks anything (#1635). */
    whole?: ReadonlySet<string>;
    /** True when a complete reading confirmed this shorthand lacks no glyphs
     *  anywhere in the document (#2160). */
    allWhole?: boolean;
    /** Exact missing characters when a complete reading found 1–4 missing
     *  glyphs for this shorthand: scanned via native `indexOf`. */
    smallMissing?: readonly string[];
    /** Exact missing BMP bitset / astral code-point set when a complete
     *  reading found >4 missing glyphs for this shorthand. */
    missingBmp?: Uint32Array;
    missingAstral?: Set<number>;
  }
  const NONE: readonly string[] = [];
  const fonts = new Map<string, Checked | null>();
  const faces = new Map<string, Pick<Checked, 'lacks' | 'texts'>>();
  const canReuseMissing = !options.hasGlyph && options.reading?.missingEpoch === fontCoverageEpoch() && options.reading.missingByFont !== undefined;
  // The shorthand asked last: a block's words ask the same one (#1635).
  let lastFont: string | undefined;
  let lastChecked: Checked | null = null;
  const checked = (font: string): Checked | null => {
    if (font === lastFont) return lastChecked;
    lastFont = font;
    return (lastChecked = checkedOf(font));
  };
  const checkedOf = (font: string): Checked | null => {
    let c = fonts.get(font);
    if (c !== undefined) return c;
    const face = parseFontString(font);
    c = null;
    if (face && !isGenericFamily(face.family) && face.family !== GLYPH_PROBE_FAMILY) {
      const key = faceRequestKey(face);
      if (!options.skip?.has(key)) {
        let shared = faces.get(key);
        if (!shared) faces.set(key, (shared = { lacks: new Map(), texts: new Map() }));
        c = { face, key, rest: fontStringFamilies(font).slice(1).filter((f) => f.toLowerCase() !== face.family.toLowerCase()), ...shared };
        const chars = options.reading?.chars.get(font);
        if (options.reading?.complete && chars !== undefined) {
          const cachedMissing = canReuseMissing ? options.reading.missingByFont!.get(font) : undefined;
          let missing: readonly string[];
          if (cachedMissing !== undefined) {
            missing = cachedMissing;
          } else {
            const list: string[] = [];
            for (const ch of chars) {
              let v = c.lacks.get(ch);
              if (v === undefined) c.lacks.set(ch, (v = !skippedChar(ch) && hasGlyph(c.face.family, c.face.weight, c.face.style, ch) === false));
              if (v) list.push(ch);
            }
            missing = list;
          }
          if (missing.length === 0) {
            c.allWhole = true;
          } else if (missing.length <= 4) {
            c.smallMissing = missing;
          } else {
            let bmp: Uint32Array | undefined;
            let astral: Set<number> | undefined;
            for (const ch of missing) {
              const cp = ch.codePointAt(0)!;
              if (cp <= 0xffff) {
                bmp ??= new Uint32Array(2048);
                bmp[cp >>> 5] = bmp[cp >>> 5]! | (1 << (cp & 31));
              } else {
                (astral ??= new Set()).add(cp);
              }
            }
            if (bmp) c.missingBmp = bmp;
            if (astral) c.missingAstral = astral;
          }
        } else if (chars && !lacksAny(c, chars)) {
          const texts = options.reading?.texts.get(font);
          if (texts) c.whole = texts;
        }
      }
    }
    fonts.set(font, c);
    return c;
  };
  /** Whether the face lacks one of `chars`. */
  const lacksAny = (c: Checked, chars: Iterable<string>): boolean => {
    for (const ch of chars) {
      let v = c.lacks.get(ch);
      if (v === undefined) c.lacks.set(ch, (v = !skippedChar(ch) && hasGlyph(c.face.family, c.face.weight, c.face.style, ch) === false));
      if (v) return true;
    }
    return false;
  };
  /** The characters of `text` its face lacks, each once, in its order. */
  const lackingIn = (c: Checked, text: string): readonly string[] => {
    const small = c.smallMissing;
    if (small !== undefined) {
      if (small.length === 1) {
        return text.includes(small[0]!) ? small : NONE;
      }
      let h0 = -1, h1 = -1, h2 = -1, h3 = -1;
      let count = 0;
      if ((h0 = text.indexOf(small[0]!)) >= 0) count++;
      if ((h1 = text.indexOf(small[1]!)) >= 0) count++;
      if (small.length > 2 && (h2 = text.indexOf(small[2]!)) >= 0) count++;
      if (small.length > 3 && (h3 = text.indexOf(small[3]!)) >= 0) count++;
      if (count === 0) return NONE;
      if (count === 1) {
        return [h0 >= 0 ? small[0]! : h1 >= 0 ? small[1]! : h2 >= 0 ? small[2]! : small[3]!];
      }
      const pairs: Array<[number, string]> = [];
      if (h0 >= 0) pairs.push([h0, small[0]!]);
      if (h1 >= 0) pairs.push([h1, small[1]!]);
      if (h2 >= 0) pairs.push([h2, small[2]!]);
      if (h3 >= 0) pairs.push([h3, small[3]!]);
      pairs.sort((a, b) => a[0] - b[0]);
      return pairs.map((p) => p[1]);
    }
    const bmp = c.missingBmp;
    const astral = c.missingAstral;
    if (bmp !== undefined || astral !== undefined) {
      let list: string[] | undefined;
      const len = text.length;
      for (let i = 0; i < len; i++) {
        const code = text.charCodeAt(i);
        if (code >= 0xd800 && code <= 0xdbff) {
          if (i + 1 < len) {
            const lo = text.charCodeAt(i + 1);
            if (lo >= 0xdc00 && lo <= 0xdfff) {
              i++;
              if (astral) {
                const cp = ((code - 0xd800) << 10) + (lo - 0xdc00) + 0x10000;
                if (astral.has(cp)) {
                  const ch = String.fromCodePoint(cp);
                  if (!list?.includes(ch)) (list ??= []).push(ch);
                }
              }
            }
          }
          continue;
        }
        if (bmp !== undefined && (bmp[code >>> 5]! & (1 << (code & 31))) !== 0) {
          const ch = String.fromCharCode(code);
          if (!list?.includes(ch)) (list ??= []).push(ch);
        }
      }
      return list ?? NONE;
    }
    let found = c.texts.get(text);
    if (found !== undefined) return found;
    let list: string[] | undefined;
    for (const ch of text) {
      let v = c.lacks.get(ch);
      if (v === undefined) c.lacks.set(ch, (v = !skippedChar(ch) && hasGlyph(c.face.family, c.face.weight, c.face.style, ch) === false));
      if (v && !list?.includes(ch)) (list ??= []).push(ch);
    }
    found = list ?? NONE;
    c.texts.set(text, found);
    return found;
  };
  const draws = (family: string, face: FontFaceRequest, ch: string): boolean =>
    family.toLowerCase() === symbols
      ? symbolFontHas(hasGlyph, family, face.weight, face.style, ch)
      : hasGlyph(family, face.weight, face.style, ch) === true;
  const out: GlyphFallbackPlace[] = [];
  // When the caller's whole reading found every face whole for every text
  // it set (most documents), no block can have a place: the document is
  // not read a second time (#1637).
  if (options.reading?.complete && [...options.reading.chars.keys()].every((font) => { const c = checked(font); return c === null || c.allWhole === true || c.whole !== undefined; })) return out;
  for (let pageIndex = 0; pageIndex < doc.pages.length && out.length < GLYPH_FALLBACK_PLACES; pageIndex++) {
    const page = doc.pages[pageIndex]!;
    const blocks = [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? []), ...(page.marginNotes ?? [])];
    for (const block of blocks) {
      interface Found { face: FontFaceRequest; chars: string[]; rest: string[] }
      const found = new Map<string, Found>();
      const add: Add = (font, text) => {
        if (!font || !text) return;
        const c = checked(font);
        if (!c || c.allWhole || c.whole?.has(text)) return;
        const lacking = lackingIn(c, text);
        if (lacking.length === 0) return;
        let e = found.get(c.key);
        if (!e) found.set(c.key, (e = { face: c.face, chars: [], rest: c.rest }));
        for (const ch of lacking) if (!e.chars.includes(ch)) e.chars.push(ch);
      };
      readBlockTexts(block, add);
      for (const e of found.values()) {
        // The characters by the family that draws them: those no family of
        // the list has (the PDF's empty boxes) apart from the others.
        const bySupplier = new Map<string, string[]>();
        for (const ch of e.chars) {
          const supplier = e.rest.find((f) => draws(f, e.face, ch)) ?? '';
          const list = bySupplier.get(supplier) ?? [];
          list.push(ch);
          bySupplier.set(supplier, list);
        }
        for (const [supplier, chars] of bySupplier) {
          out.push({
            family: e.face.family,
            weight: e.face.weight,
            style: e.face.style,
            characters: chars.slice(0, GLYPH_FALLBACK_LISTED),
            ...(supplier ? { supplier } : {}),
            blockId: block.id,
            ...(block.sourceStart !== undefined ? { sourceStart: block.sourceStart } : {}),
            ...(block.sourceEnd !== undefined ? { sourceEnd: block.sourceEnd } : {}),
            pageIndex,
          });
          if (out.length >= GLYPH_FALLBACK_PLACES) return out;
        }
      }
    }
  }
  return out;
}
