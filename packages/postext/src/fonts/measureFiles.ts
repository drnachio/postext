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
import { hasMeasuredFaces, noteMeasuredFace } from '../shaping/fontFileMeasure.js';
import type { HarfBuzzWasmSource } from '../shaping/harfbuzz.js';
import { decompressWoff2 } from '../shaping/woff2.js';
import { featureFamilyParts, fontFeatureSettings } from './figureStyle.js';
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
 * families that gained files dropped. Resolves with the faces left to the
 * canvas (generic families aside; every face when HarfBuzz could not be
 * loaded) and whether a family gained files, whose text a build already
 * made measured with the canvas.
 */
export async function measureFacesFromFiles(
  faces: readonly FontFaceRequest[],
  sample: string,
  harfbuzzWasm?: HarfBuzzWasmSource,
): Promise<{ byCanvas: FontFaceRequest[]; gained: boolean }> {
  const own = faces.filter((f) => !isGenericFamily(featureFamilyParts(f.family).family));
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
  const gained = new Set<string>();
  const byCanvas: FontFaceRequest[] = [];
  await Promise.all(own.map(async (f) => {
    const parts = featureFamilyParts(f.family);
    const featureSettings = parts.features.length > 0 ? fontFeatureSettings(parts.features) : undefined;
    const files = await registeredFontFiles(parts.family, f.weight, f.style, { codePoints, styleSheets: true });
    let any = false;
    for (const file of files) {
      const key = `${f.family}|${file.weight}|${file.style}|${file.unicodeRange ?? ''}|${file.bytes.byteLength}`;
      if (noted.has(key)) {
        any = true;
        continue;
      }
      let bytes: Uint8Array | null;
      try {
        bytes = await sfnt(file.bytes);
      } catch {
        bytes = null;
      }
      if (!bytes) continue;
      if (noteMeasuredFace(f.family, file.weight, file.style, bytes, { ...(file.unicodeRange ? { unicodeRange: file.unicodeRange } : {}), ...(featureSettings ? { featureSettings } : {}) })) {
        noted.add(key);
        gained.add(f.family.toLowerCase());
        any = true;
      }
    }
    if (!any && !hasMeasuredFaces(f.family)) byCanvas.push(f);
  }));
  if (gained.size > 0) evictFontFamilies(gained);
  return { byCanvas, gained: gained.size > 0 };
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
