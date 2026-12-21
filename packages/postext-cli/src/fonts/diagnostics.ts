// What the faces the pages were set in fell back to (#2415), for
// `postext check --json` (`fonts.fallbacks`) and for the warnings that fail
// `--strict`. A build in a container or a CI runner reads no system fonts:
// a family missing from the book, the font folders and the catalogues, a
// face of it the set could not load, or a character none of its faces
// draws changes the measures, so lines and pages break otherwise than on
// the author's machine.
//
// Each face is reported where it is first set (chapter file and line, page).
// What the book means to happen is listed too, marked `expected`, and fails
// nothing: a weight or slant the family does not ship set in the face that
// answers for it (#688), a family the book names a `fallback` for (#978).

import { documentFontFacePlaces, documentFontFaces, documentFontTexts, parseFontString, type FontFacePlace, type VDTDocument } from 'postext';
import { variationAxisRanges } from 'postext/shaping';
import type { Warning } from '../log';
import type { Face, FaceSource, FontSet } from '../fonts';

/** How a face fell back. */
export type FontFallbackKind =
  /** No file of the family anywhere: the fallback face set it under the
   *  family's name (`missingFont`). */
  | 'missingFamily'
  /** The family ships the face, but the set could not load it: offline
   *  with no cached file, a failed download, a font folder without it
   *  (`fontFallback`). */
  | 'faceNotLoaded'
  /** The family ships no such weight or slant: the face that answers for
   *  it stands in, as a browser picks it. Expected. */
  | 'faceSubstituted'
  /** The book names an open `fallback` for a family it does not carry.
   *  Expected. */
  | 'bookFallback'
  /** Characters the face has no glyph for, drawn by another face
   *  (`glyphFallback`). */
  | 'glyph';

export interface FaceRef {
  family: string;
  weight: number;
  style: 'normal' | 'italic';
}

/** One face that fell back, for `--json`. */
export interface FontFallbackRecord {
  kind: FontFallbackKind;
  /** Whether the book means it to happen: `--strict` fails on the others. */
  expected: boolean;
  /** The face the text asks for. */
  requested: FaceRef;
  /** The face that set it (its file's family, weight and slant, and where
   *  the file came from); for a glyph, the family that draws the
   *  characters, when known. */
  resolved?: { family: string; weight?: number; style?: 'normal' | 'italic'; source?: FaceSource };
  /** A glyph fallback's characters, and how many there are in all. */
  characters?: string[];
  count?: number;
  /** Where it is first set: `chapters/02.md:14`, and the page label. */
  at?: string;
  page?: string;
}

/** Where a place of a chapter's document is, as the reporter prints it. */
export type PlaceOf = (doc: number, place: FontFacePlace) => { at?: string; page?: string };

const faceKey = (f: FaceRef) => `${f.family.toLowerCase()}|${f.weight}|${f.style}`;
const faceName = (weight: number, style: string) => `${weight}${style === 'italic' ? ' italic' : ''}`;
const ref = (f: FaceRef): FaceRef => ({ family: f.family, weight: f.weight, style: f.style });

function resolvedOf(face: Face): NonNullable<FontFallbackRecord['resolved']> {
  return { family: face.standsInFor ?? face.family, weight: face.weight, style: face.style, source: face.source };
}

/** Whether a variable face's weight axis covers the weight asked for. */
function axisCovers(face: Face, weight: number): boolean {
  const wght = variationAxisRanges(face.bytes).find((a) => a.tag === 'wght');
  return !!wght && weight >= wght.min && weight <= wght.max;
}

/**
 * The faces the pages were set in that fell back, each once for the book,
 * where it is first set, and the warnings for those the book does not
 * mean: a `fontFallback` per face the family ships and the set did not
 * load (the message of #741), and, filled in on the `missingFont` warning
 * the font lookup gave, where the missing family is first set.
 */
export function fontFaceDiagnostics(docs: readonly VDTDocument[], fonts: FontSet, placeOf: PlaceOf): { records: FontFallbackRecord[]; warnings: Warning[] } {
  const records: FontFallbackRecord[] = [];
  const warnings: Warning[] = [];
  const seen = new Set<string>();
  docs.forEach((doc, i) => {
    const places = documentFontFacePlaces(doc);
    for (const face of documentFontFaces(doc)) {
      const key = faceKey(face);
      if (seen.has(key)) continue;
      seen.add(key);
      const place = places.get(key);
      const where = place ? placeOf(i, place) : {};
      const used = fonts.pick(face.family, face.weight, face.style);
      // A family the lookup never asked for (no face at all) is the
      // lookup's to report; nothing here would say what set it.
      if (!used) continue;
      const loc = { ...(where.at ? { at: where.at } : {}), ...(where.page ? { page: where.page } : {}) };
      if (used.source === 'fallback') {
        records.push({ kind: 'missingFamily', expected: false, requested: ref(face), resolved: resolvedOf(used), ...loc });
        const w = fonts.missing.get(face.family.toLowerCase());
        if (w) {
          if (!w.at && loc.at) w.at = loc.at;
          if (!w.page && loc.page) w.page = loc.page;
          const data = (w.data ??= {});
          const requested = (data.requested ??= []) as FaceRef[];
          requested.push(ref(face));
        }
        continue;
      }
      if (used.standsInFor) {
        records.push({ kind: 'bookFallback', expected: true, requested: ref(face), resolved: resolvedOf(used), ...loc });
        continue;
      }
      if (used.weight === face.weight && used.style === face.style) continue;
      if (used.style === face.style && axisCovers(used, face.weight)) continue;
      const ships = fonts.shipped.get(face.family.toLowerCase());
      if (!ships?.some((v) => v.weight === face.weight && v.style === face.style)) {
        records.push({ kind: 'faceSubstituted', expected: true, requested: ref(face), resolved: resolvedOf(used), ...loc });
        continue;
      }
      const record: FontFallbackRecord = { kind: 'faceNotLoaded', expected: false, requested: ref(face), resolved: resolvedOf(used), ...loc };
      records.push(record);
      warnings.push({
        kind: 'fontFallback',
        severity: 'warning',
        message: `${face.family} ${faceName(face.weight, face.style)}: the family ships this face but it is not loaded (offline with no cached file, a failed download or a font folder without it); the text is set in its ${faceName(used.weight, used.style)} instead, and lines may break otherwise than where the face is there`,
        ...loc,
        data: { requested: record.requested, resolved: record.resolved },
      });
    }
  });
  return { records, warnings };
}

/** Where each block of a chapter's document is: its page and source, by
 *  the block's id (a `glyphFallbackAt` names the block). */
export function blockPlaces(doc: VDTDocument): Map<string, FontFacePlace> {
  const out = new Map<string, FontFacePlace>();
  const offset = doc.pageIndexOffset ?? 0;
  for (const page of doc.pages) {
    for (const block of [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? []), ...(page.marginNotes ?? [])]) {
      if (out.has(block.id)) continue;
      out.set(block.id, {
        pageIndex: page.index + offset,
        ...(block.sourceStart !== undefined ? { sourceStart: block.sourceStart, ...(block.sourceEnd !== undefined ? { sourceEnd: block.sourceEnd } : {}) } : {}),
      });
    }
  }
  return out;
}

/** First use of a face's missing characters. Running elements can have a
 *  page without a corresponding paragraph in the chapter source. */
export function glyphFirstPlaces(docs: readonly VDTDocument[], placeOf: PlaceOf): Map<string, { at?: string; page?: string }> {
  const out = new Map<string, { at?: string; page?: string }>();
  docs.forEach((doc, i) => {
    let blocks: Map<string, FontFacePlace> | undefined;
    for (const w of doc.contentWarnings ?? []) {
      if (w.kind !== 'glyphFallbackAt') continue;
      const key = faceKey(w);
      if (out.has(key)) continue;
      blocks ??= blockPlaces(doc);
      const place = blocks.get(w.blockId);
      if (place) out.set(key, placeOf(i, place));
    }
    const unplaced = new Map<string, string[]>();
    for (const w of doc.contentWarnings ?? []) {
      if (w.kind !== 'glyphFallback') continue;
      const key = faceKey(w);
      if (!out.has(key)) unplaced.set(key, w.characters);
    }
    for (const page of doc.pages) {
      if (!unplaced.size) break;
      const texts = documentFontTexts({ ...doc, pages: [page], blocks: [] });
      for (const [font, chars] of texts) {
        const face = parseFontString(font);
        if (!face) continue;
        const key = faceKey(face);
        if (!unplaced.get(key)?.some(ch => chars.has(ch))) continue;
        out.set(key, placeOf(i, { pageIndex: page.index + (doc.pageIndexOffset ?? 0) }));
        unplaced.delete(key);
      }
    }
  });
  return out;
}

export { faceKey as fontFaceKey };
