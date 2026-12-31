// Keep text on the optical instance Rust used for layout (#2763).
import { featureFamilyParts } from '../fonts/figureStyle.js';
import { canvasFont, withPxSize } from '../measure/fontString.js';

/** A document that paints automatic optical faces at a non-CSS resolution. */
export interface OpticalPage {
  dpi: number;
  opticalFonts: readonly string[];
}

export interface Sized {
  css: number;
  font: string;
  scale: number;
}

interface State extends OpticalPage {
  cache: Map<string, Sized | null>;
}

const pages = new WeakMap<object, State>();

/** One context may paint a second document while the caller still owns it. */
export function beginOpticalPage(ctx: object, dpi: number, opticalFonts?: readonly string[]): (() => void) | undefined {
  const previous = pages.get(ctx);
  if (opticalFonts?.length && dpi > 0 && dpi !== 96) pages.set(ctx, { dpi, opticalFonts, cache: new Map() });
  else if (previous) pages.delete(ctx);
  else return;
  return () => {
    if (previous) pages.set(ctx, previous);
    else pages.delete(ctx);
  };
}

export function opticalPage(ctx: object): OpticalPage | undefined {
  return pages.get(ctx);
}

/** Use the same tenth of a CSS pixel as the engine's optical instance.
 * Feature suffixes do not change the file. A fixed opsz wins over the page. */
export function opticalFont(font: string, page: OpticalPage): Sized | null {
  const parsed = canvasFont(font);
  if (!parsed || !(parsed.px > 0)) return null;
  const { family } = parsed.request;
  const parts = featureFamilyParts(family);
  if (parts.axes.some(([tag]) => tag === 'opsz')) return null;
  const own = family.toLowerCase(), base = parts.family.toLowerCase();
  if (!page.opticalFonts.some((f) => f.toLowerCase() === own || f.toLowerCase() === base)) return null;
  const size = Math.max(0.1, Math.min(204.7, Math.round(parsed.px * 960 / page.dpi) / 10));
  if (size === parsed.px) return null;
  return { css: size, font: withPxSize(font, () => size), scale: parsed.px / size };
}

export function sizedFont(ctx: object, shorthand?: string): Sized | null {
  const page = pages.get(ctx);
  if (!page) return null;
  const font = shorthand ?? (ctx as { font?: string }).font;
  if (!font) return null;
  const hit = page.cache.get(font);
  if (hit !== undefined) return hit;
  const result = opticalFont(font, page);
  page.cache.set(font, result);
  return result;
}
