// The faces `prepareFonts` loads, measured from their files with HarfBuzz
// on the page's own thread (#1945), as the layout worker, Node and the CLI
// measure them: a book breaks into the same lines everywhere.
//
// The files are the font registry's: the resolver's files `prepareFonts`
// registers, a bundle's (`loadBundleFonts`), a host's own
// (`registerFontBytes`, `registerFontUrl`), else the page's readable
// `@font-face` rules. A face none of them has (a system font, a style
// sheet another origin serves without CORS) is still measured by the
// canvas, and the report says so (`measuredByCanvas`).

import type { FontFaceRequest } from '../measure/fontString.js';
import { evictFontFamilies } from '../measure/font.js';
import { registeredFontFiles } from '../svg/fontRegistry.js';
import { measureWithFontFiles } from '../shaping/measuringCanvas.js';
import { forgetMeasuredFaces, hasMeasuredFaces, noteMeasuredFace } from '../shaping/fontFileMeasure.js';
import type { HarfBuzzWasmSource } from '../shaping/harfbuzz.js';
import { decompressWoff2 } from '../shaping/woff2.js';
import { featureFamilyParts, fontFeatureSettings } from './figureStyle.js';
import { familyFaceSettings, noteFontInstances } from './variationFamilies.js';
import { faceRequestKey, GLYPH_PROBE_FAMILY, isGenericFamily, type FontFaceLike } from './faces.js';

const WOFF2 = 0x774f4632; // 'wOF2'
const WOFF = 0x774f4646; // 'wOFF'

/** Files already noted, by family, cut, slice and features. */
const noted = new Set<string>();
let unavailable: string | undefined;

async function sfnt(bytes: Uint8Array): Promise<Uint8Array | null> {
  const tag = bytes.byteLength >= 4 ? new DataView(bytes.buffer, bytes.byteOffset, 4).getUint32(0) : 0;
  if (tag === WOFF) return null;
  return tag === WOFF2 ? decompressWoff2(bytes) : bytes;
}

/**
 * Measure `faces` from their files from now on: HarfBuzz loaded (once),
 * each face's files noted with the measurer, and what was measured in the
 * families that gained files dropped. `loaded`: the faces the page has
 * loaded (default `faces`); a family with one of them short of its own
 * file stays on the canvas. Resolves with the faces of `faces` left to the
 * canvas (generic families aside; every face when HarfBuzz could not be
 * loaded) and whether a family's measure changed, whose text a build
 * already made was measured otherwise.
 */
export async function measureFacesFromFiles(
  faces: readonly FontFaceRequest[],
  sample: string,
  harfbuzzWasm?: HarfBuzzWasmSource,
  loaded: readonly FontFaceRequest[] = faces,
): Promise<{ byCanvas: FontFaceRequest[]; gained: boolean }> {
  const own = [...new Map([...faces, ...loaded].filter((f) => !isGenericFamily(featureFamilyParts(f.family).family)).map((f) => [faceRequestKey(f), f])).values()];
  const onPage = new Set(loaded.map(faceRequestKey));
  const asked = new Set(faces.map(faceRequestKey));
  if (own.length === 0) return { byCanvas: [], gained: false };
  if (unavailable) return { byCanvas: own, gained: false };
  try {
    await measureWithFontFiles(harfbuzzWasm !== undefined ? { harfbuzzWasm } : {});
  } catch (err) {
    unavailable = err instanceof Error ? err.message : String(err);
    console.warn(`[postext] measuring with the canvas: HarfBuzz did not load (${unavailable})`);
    return { byCanvas: own, gained: false };
  }
  const codePoints = new Set<number>();
  for (const ch of sample) codePoints.add(ch.codePointAt(0)!);
  // Each face's own files, as sfnt: the cut asked for and no other. The
  // nearest cut the registry holds is not what the page paints with when
  // the page loaded that face itself (#1945): its text would be measured
  // bold and painted regular.
  const found = await Promise.all(own.map(async (f) => {
    const parts = featureFamilyParts(f.family);
    const files = await registeredFontFiles(parts.family, f.weight, f.style, { codePoints, styleSheets: true });
    const usable = await Promise.all(files.filter((file) => sameCut(file, f)).map(async (file) => {
      try {
        const bytes = await sfnt(file.bytes);
        return bytes ? { file, bytes } : null;
      } catch {
        return null;
      }
    }));
    const kept = usable.filter((u) => u !== null);
    // A variation family (#2015): its named instance read from its files.
    if (parts.instance) for (const { bytes } of kept) noteFontInstances(parts.family, bytes);
    return { f, featureSettings: parts.features.length > 0 ? fontFeatureSettings(parts.features) : undefined, files: kept };
  }));
  // A family is measured from its files only when every face of it the
  // page loaded has them: the measurer matches a weight among the faces
  // it was given, as CSS matches among the loaded ones, so a loaded face
  // it lacks would be answered by another cut. A face nothing loaded (a
  // bold the browser makes from the semibold) is matched the same way on
  // both sides.
  const partial = new Set(found.filter((x) => x.files.length === 0 && onPage.has(faceRequestKey(x.f))).map((x) => x.f.family.toLowerCase()));
  const changed = new Set<string>();
  const byCanvas: FontFaceRequest[] = [];
  for (const family of partial) {
    if (!hasMeasuredFaces(family)) continue;
    forgetMeasuredFaces([family]);
    for (const key of noted) if (key.startsWith(`${family}|`)) noted.delete(key);
    changed.add(family);
  }
  for (const { f, featureSettings, files } of found) {
    const family = f.family.toLowerCase();
    if (partial.has(family)) {
      if (asked.has(faceRequestKey(f))) byCanvas.push(f);
      continue;
    }
    for (const { file, bytes } of files) {
      const key = `${family}|${file.weight}|${file.style}|${file.unicodeRange ?? ''}|${file.bytes.byteLength}`;
      if (noted.has(key)) continue;
      if (noteMeasuredFace(f.family, file.weight, file.style, bytes, { ...(file.unicodeRange ? { unicodeRange: file.unicodeRange } : {}), ...familyFaceSettings(f.family, featureSettings) })) {
        noted.add(key);
        changed.add(family);
      }
    }
    if (!hasMeasuredFaces(f.family) && asked.has(faceRequestKey(f))) byCanvas.push(f);
  }
  if (changed.size > 0) evictFontFamilies(changed);
  return { byCanvas, gained: changed.size > 0 };
}

/** The file is the cut `f` asks for: its weight (a variable face's range
 *  holds it) and its slant. */
function sameCut(file: { weight: string; style: string }, f: FontFaceRequest): boolean {
  const [low, high = low] = file.weight.trim().split(/\s+/).map((w) => (w === 'bold' ? 700 : w === 'normal' ? 400 : Number(w)));
  const italic = /^(italic|oblique)/.test(file.style.trim());
  return f.weight >= low! && f.weight <= high! && italic === (f.style === 'italic');
}

/** The faces a font set has loaded, as requests (a variable face by the
 *  low end of its range): what a page made ready before it asked for a
 *  build. */
export function loadedFontFaces(fontSet: Iterable<FontFaceLike>): FontFaceRequest[] {
  const out = new Map<string, FontFaceRequest>();
  for (const face of fontSet) {
    if (face.status !== 'loaded') continue;
    const family = face.family.trim().replace(/^(["'])(.*)\1$/, '$2');
    if (!family || family === GLYPH_PROBE_FAMILY) continue;
    const w = face.weight.trim();
    const weight = w === 'bold' ? 700 : w === 'normal' || w === '' ? 400 : Number.parseInt(w, 10);
    if (!Number.isFinite(weight)) continue;
    const request: FontFaceRequest = { family, weight, style: /^(italic|oblique)/.test(face.style.trim()) ? 'italic' : 'normal' };
    out.set(faceRequestKey(request), request);
  }
  return [...out.values()];
}
