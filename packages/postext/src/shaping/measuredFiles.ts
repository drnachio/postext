import type { HbFontHandle } from './harfbuzz.js';

export type Feature = readonly [tag: string, value: number];

/** A font file given for a face of a family. */
export interface MeasuredFace {
  family: string;
  unicodeRange?: string;
  /** The weights it answers for: one, or a variable face's range. */
  weight: readonly [number, number];
  style: 'normal' | 'italic';
  bytes: Uint8Array;
  /** Its `unicode-range`, or null for every code point. */
  ranges: [number, number][] | null;
  /** The features its `featureSettings` turn on or off. */
  features: readonly Feature[];
  /** The variation axes of its `fvar` table. */
  axes: ReadonlySet<string>;
  /** The axes its `variationSettings` set (a variation family, #2015):
   *  over the weight and the optical size, as Chrome sets them. */
  variations: readonly Feature[];
  /** `hhea` ascender and descender, font units (descender positive). */
  ascender: number;
  descender: number;
  /** Opened on first use. */
  handle?: HbFontHandle;
  /** A variable face's instances, by `wght|opsz`. */
  instances?: Map<string, HbFontHandle>;
  /** Per BMP code point: 0 not looked up, 1 the face has it, 2 it lacks it. */
  coverage?: Uint8Array;
  /** Past the BMP. */
  astral?: Map<number, boolean>;
}

/** Contexts painting at a CSS optical size already account for page DPI. */
export const opticalContexts = new WeakSet<object>();

export const faces = new Map<string, MeasuredFace[]>();
let revision = 0;

export function changedMeasuredFiles(): void { revision++; }
export function measuredFaceRevision(): number { return revision; }

/** Read the same files as the measurement API without copying font buffers
 *  or dropping unicode-range slices of a family. */
export function* measuredFiles(): Iterable<Readonly<MeasuredFace>> {
  for (const list of faces.values()) yield* list;
}
