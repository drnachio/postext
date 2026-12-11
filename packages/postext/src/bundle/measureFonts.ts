// A bundle's faces given to the font-file measurer (#1945): where a host
// measures from the font files (`measureWithFontFiles`), `loadBundleFonts`
// notes the faces it registers, WOFF2 decoded, and the feature families
// the configuration names (`EB Garamond@onum`, #1237) in their base
// family's files, so a server measures every face a browser would.

import type { PostextConfig } from '../types.js';
import { fontFileMeasureInstalled, noteMeasuredFace } from '../shaping/fontFileMeasure.js';
import { decompressWoff2 } from '../shaping/woff2.js';
import { configFontFaces } from '../fonts/prepare.js';
import { featureFamilyParts, fontFeatureSettings } from '../fonts/figureStyle.js';
import type { FontContentText } from '../fonts/usage.js';

interface FaceBytes {
  family: string;
  weight: number;
  style: 'normal' | 'italic';
  bytes: ArrayBuffer | Uint8Array;
}

const WOFF2 = 0x774f4632; // 'wOF2'

async function sfnt(bytes: ArrayBuffer | Uint8Array): Promise<Uint8Array> {
  const u8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  const tag = u8.byteLength >= 4 ? new DataView(u8.buffer, u8.byteOffset, 4).getUint32(0) : 0;
  return tag === WOFF2 ? decompressWoff2(u8) : u8;
}

/** Note `faces` with the font-file measurer when it is installed, with the
 *  feature families of `config` set in their base families' files. A file
 *  that is neither TrueType, OpenType nor WOFF2 is left to the canvas. */
export async function noteFacesForMeasure(faces: readonly FaceBytes[], config: PostextConfig | undefined, text?: FontContentText): Promise<void> {
  if (!fontFileMeasureInstalled() || faces.length === 0) return;
  const decoded = await Promise.all(faces.map(async (f) => ({ ...f, bytes: await sfnt(f.bytes) })));
  for (const f of decoded) noteMeasuredFace(f.family, f.weight, f.style, f.bytes);
  const featureFamilies = new Set(configFontFaces(config, text).map((r) => r.family));
  for (const family of featureFamilies) {
    const parts = featureFamilyParts(family);
    if (parts.features.length === 0) continue;
    const featureSettings = fontFeatureSettings(parts.features);
    for (const f of decoded) {
      if (f.family === parts.family) noteMeasuredFace(family, f.weight, f.style, f.bytes, { featureSettings });
    }
  }
}
