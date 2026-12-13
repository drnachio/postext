// Variable fonts embedded as static instances (#2015). A face whose file
// has an `fvar` table is embedded at the point of its design space the
// page sets it at, as the browser and the font-file measurer set it: the
// weight of the text (`wght`), its size in CSS px (`opsz`, CSS's automatic
// optical sizing: the layout's px at 96 per inch, whatever the page's dpi) and a variation family's axes (`fontVariations`), which
// win over both. HarfBuzz's subsetter writes the instance (postext
// `loadFontInstancer`), so the PDF holds plain TrueType outlines a viewer
// with no variable-font support draws as they are.

import { familyAxes, featureFamilyParts, noteFontInstances } from 'postext';
import { loadFontInstancer, variationAxisRanges, type FontInstancer, type HarfBuzzWasmSource } from 'postext/shaping';
import type { FaceSpec } from './fontFiles.js';

/** A file as the cache embeds it: the instance written, and whether the
 *  face sets its optical size by the size of the text (one instance per
 *  size then). */
export interface VariedFile {
  bytes: Uint8Array;
  /** The file is variable and its `opsz` follows the size. */
  sized: boolean;
  /** The file is variable but no instance could be written (the
   *  subsetter did not load, or refused the file): embedded as it is. */
  failed?: string;
}

/** The axis values `spec` sets a file with `ranges` at, at `px`. */
export function instanceAxes(bytes: Uint8Array, spec: FaceSpec, px: number | undefined, opticalScale = 1): { axes: Record<string, number>; sized: boolean } {
  const ranges = variationAxisRanges(bytes);
  // A named instance is read from the file itself.
  if (featureFamilyParts(spec.family).instance) noteFontInstances(featureFamilyParts(spec.family).family, bytes);
  const explicit = new Map(familyAxes(spec.family));
  const axes: Record<string, number> = {};
  let sized = false;
  for (const axis of ranges) {
    if (explicit.has(axis.tag)) axes[axis.tag] = explicit.get(axis.tag)!;
    else if (axis.tag === 'wght') axes.wght = spec.weight;
    else if (axis.tag === 'opsz') {
      sized = true;
      if (px !== undefined && px > 0) axes.opsz = Math.round(px * opticalScale * 100) / 100;
    }
  }
  return { axes, sized };
}

/** The instances a document's variable faces are embedded as, written once
 *  per file and point of its design space. */
export class VariableFiles {
  private instancer?: Promise<FontInstancer>;
  private readonly memo = new WeakMap<Uint8Array, Map<string, Promise<VariedFile>>>();

  /** `opticalScale`: CSS px per layout px (96 / the page's dpi), what a
   *  size is turned into an optical size with. */
  constructor(private readonly source?: HarfBuzzWasmSource, private readonly opticalScale = 1) {}

  /** `bytes` as `spec` sets it at `px`: the file itself when it is not
   *  variable. */
  file(bytes: Uint8Array, spec: FaceSpec, px: number | undefined): Promise<VariedFile> {
    if (variationAxisRanges(bytes).length === 0) return Promise.resolve({ bytes, sized: false });
    const { axes, sized } = instanceAxes(bytes, spec, px, this.opticalScale);
    const key = Object.keys(axes).sort().map((tag) => `${tag}=${Math.round(axes[tag]! * 1000) / 1000}`).join(',');
    let byKey = this.memo.get(bytes);
    if (!byKey) this.memo.set(bytes, (byKey = new Map()));
    const known = byKey.get(key);
    if (known) return known;
    const made = (async (): Promise<VariedFile> => {
      try {
        this.instancer ??= loadFontInstancer(this.source);
        const instance = (await this.instancer).instance(bytes, axes);
        if (!instance) return { bytes, sized, failed: 'the subsetter refused the file' };
        return { bytes: instance, sized };
      } catch (err) {
        return { bytes, sized, failed: err instanceof Error ? err.message : String(err) };
      }
    })();
    byKey.set(key, made);
    return made;
  }
}
