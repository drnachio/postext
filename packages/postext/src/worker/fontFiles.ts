// The font files the layout worker measures from (#1944).
//
// With `measure: 'harfbuzz'` the worker measures text from the files of
// the faces it was sent (`registerFonts`), with HarfBuzz, as the CLI does:
// the advances are the font's own, so a book breaks into the same lines in
// every browser and in the CLI on every OS. The worker's canvas still
// measures what it has no file for (a system font, a face the host could
// not send), and the build says which families those were
// (`BuildStats.measuredByCanvas`).
//
// A WOFF2 file is decoded once, when it is first needed (the decoder,
// ~320 KB, loads then); a WOFF 1.0 file is left to the canvas.

import { decompressWoff2, forgetMeasuredFaces, hasMeasuredFaces, installFontFileMeasure, loadHarfBuzz, noteMeasuredFace, setFontFileMeasureEnabled, type HarfBuzzWasmSource } from '../shaping/index.js';
import { isGenericFamily } from '../fonts/faces.js';
import type { FontPayload } from './protocol.js';

export type MeasureMode = 'harfbuzz' | 'canvas';

interface KeptFile {
  face: Omit<FontPayload, 'buffer'>;
  bytes: Uint8Array;
  /** Noted with the measurer (or left to the canvas). */
  noted: boolean;
}

const kept = new Map<string, KeptFile>();
let mode: MeasureMode = 'canvas';

/** The measure in effect. */
export function measureMode(): MeasureMode {
  return mode;
}

function tag(bytes: Uint8Array): string {
  return bytes.byteLength < 4 ? '' : String.fromCharCode(bytes[0]!, bytes[1]!, bytes[2]!, bytes[3]!);
}

async function note(file: KeptFile): Promise<void> {
  if (file.noted) return;
  file.noted = true;
  const kind = tag(file.bytes);
  if (kind === 'wOFF') return;
  let bytes = file.bytes;
  if (kind === 'wOF2') {
    try {
      bytes = await decompressWoff2(bytes);
    } catch (err) {
      console.warn('[postext/worker] could not decode a WOFF2 font to measure it', file.face.family, err);
      return;
    }
  }
  const { family, weight, style, unicodeRange, featureSettings, variationSettings } = file.face;
  noteMeasuredFace(family, weight, style, bytes, { unicodeRange, featureSettings, variationSettings });
}

/**
 * Keep the files of `faces` (registered with the worker's font set), and
 * measure from them when the measure is HarfBuzz's. `key` names a face
 * as the worker's registry does.
 */
export async function keepFontFiles(faces: readonly { key: string; face: FontPayload }[]): Promise<void> {
  const added: KeptFile[] = [];
  for (const { key, face } of faces) {
    const { buffer, ...rest } = face;
    const file: KeptFile = { face: rest, bytes: new Uint8Array(buffer), noted: false };
    kept.set(key, file);
    added.push(file);
  }
  if (mode === 'harfbuzz') await Promise.all(added.map(note));
}

/** Forget the files of `families`. */
export function forgetFontFiles(families: readonly string[]): void {
  const targets = new Set(families);
  for (const [key, file] of kept) if (targets.has(file.face.family)) kept.delete(key);
  forgetMeasuredFaces(families);
}

/**
 * Measure with `next`. HarfBuzz is loaded from `wasm` (else beside the
 * engine's shaping module, then a CDN) the first time; when it cannot be
 * loaded the canvas goes on measuring and the reason is returned.
 */
export async function setMeasureMode(next: MeasureMode, wasm?: HarfBuzzWasmSource): Promise<{ measure: MeasureMode; reason?: string }> {
  if (next === 'canvas') {
    setFontFileMeasureEnabled(false);
    mode = 'canvas';
    return { measure: mode };
  }
  const Context = (globalThis as { OffscreenCanvasRenderingContext2D?: { prototype: object } }).OffscreenCanvasRenderingContext2D;
  if (!Context) return { measure: mode, reason: 'no OffscreenCanvasRenderingContext2D' };
  try {
    installFontFileMeasure(Context.prototype, await loadHarfBuzz(wasm));
  } catch (err) {
    return { measure: mode, reason: `HarfBuzz did not load: ${err instanceof Error ? err.message : String(err)}` };
  }
  setFontFileMeasureEnabled(true);
  mode = 'harfbuzz';
  await Promise.all([...kept.values()].map(note));
  return { measure: mode };
}

/** The families of a document the canvas measured while the measure is
 *  HarfBuzz's: no file of them was sent. Generic families are left out. */
export function measuredByCanvas(families: readonly string[]): string[] | undefined {
  if (mode !== 'harfbuzz') return undefined;
  const out = families.filter((f) => !isGenericFamily(f) && !hasMeasuredFaces(f));
  return out.length > 0 ? out : undefined;
}

/** The faces whose files the worker keeps, in the order they came. */
export function keptFaces(): { face: Omit<FontPayload, 'buffer'>; bytes: Uint8Array }[] {
  return [...kept.values()];
}

/** The families whose files the worker keeps. */
export function keptFamilies(): string[] {
  return [...new Set([...kept.values()].map((file) => file.face.family))];
}
