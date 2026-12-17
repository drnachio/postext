// The variable file of a family a variation family is set from (#2015):
// Fontsource's `@fontsource-variable` package, every axis in `full.css`
// (the weight axis alone in `wght.css` for a family with no other). A
// variation family (`Roboto Flex@wdth=75`) declared from the static cuts
// would set every axis at the cut's default and synthesise its bold.

import type { FontVariantUse } from 'postext';
import { FONTSOURCE_PACKAGE_VERSION, fontsourceId, parseFontsourceCss, type FontSlice } from '../../../viewport/pdf/fontsourceSlices.js';
import { isSystemFontFamily } from '../systemFonts.js';
import { fetchFontMetadata } from './catalogue.js';
import { getCustomFontFamily } from './customFonts.js';
import { isSlanted } from './faces.js';
import { fetchWithin } from './requests.js';

/** The stylesheets of a family's variable font in `style`, most axes first.
 *  When `axes` is known from Fontsource's variable metadata, picks the exact
 *  stylesheet so single-axis families (such as `opsz`-only Hedvig Letters Serif)
 *  never trigger 404 probes on `full.css` / `wght.css`. */
export function fontsourceVariableCssUrls(family: string, style: 'normal' | 'italic', axes?: readonly string[]): string[] {
  const pkg = `https://cdn.jsdelivr.net/npm/@fontsource-variable/${fontsourceId(family)}@${FONTSOURCE_PACKAGE_VERSION}`;
  const it = style === 'italic' ? '-italic' : '';
  if (axes && axes.length === 1) {
    const axis = axes[0]!.toLowerCase();
    return style === 'normal' ? [`${pkg}/${axis}.css`, `${pkg}/index.css`] : [`${pkg}/${axis}${it}.css`];
  }
  return style === 'normal' ? [`${pkg}/full.css`, `${pkg}/wght.css`, `${pkg}/index.css`] : [`${pkg}/full${it}.css`, `${pkg}/wght${it}.css`];
}

const axesCache = new Map<string, Promise<string[] | undefined>>();

function variableAxesOf(family: string): Promise<string[] | undefined> {
  const id = fontsourceId(family);
  const known = axesCache.get(id);
  if (known) return known;
  const url = `https://api.fontsource.org/v1/variable/${id}`;
  const promise = fetchWithin(url, async (res) => {
    if (!res.ok) return undefined;
    const data = (await res.json()) as { axes?: Record<string, unknown> };
    return data.axes ? Object.keys(data.axes) : undefined;
  }).catch(() => undefined);
  axesCache.set(id, promise);
  return promise;
}

const slicesCache = new Map<string, Promise<FontSlice[] | null>>();

/** The files of a family's variable font in `style`, or null when
 *  Fontsource has none. */
export function variableFontSlices(family: string, style: 'normal' | 'italic'): Promise<FontSlice[] | null> {
  const key = `${family.toLowerCase()}|${style}`;
  const known = slicesCache.get(key);
  if (known) return known;
  const promise = (async (): Promise<FontSlice[] | null> => {
    const axes = await variableAxesOf(family);
    for (const url of fontsourceVariableCssUrls(family, style, axes)) {
      const css = await fetchWithin(url, async (res) => (res.ok ? await res.text() : null)).catch(() => null);
      const slices = css ? parseFontsourceCss(css, url) : [];
      if (slices.length > 0) return slices;
    }
    return null;
  })();
  slicesCache.set(key, promise);
  promise.then((v) => { if (!v) slicesCache.delete(key); }, () => slicesCache.delete(key));
  return promise;
}

/**
 * The files of `base`'s variable font a face in `style` is set from, or
 * null when the family is a custom or system one, or Fontsource has no
 * variable file for it: the previews declare a variation family's faces
 * from these files, and the PDF embeds the same ones (#2032). An italic
 * Fontsource has no file of comes from the upright file.
 */
export async function variableFaceSlices(base: string, style: 'normal' | 'italic'): Promise<FontSlice[] | null> {
  if (getCustomFontFamily(base) || isSystemFontFamily(base)) return null;
  // Fontsource's record says whether there is a variable font, and an
  // italic one: no stylesheet is asked for that is not there.
  const meta = await fetchFontMetadata(base);
  if (!meta?.variable) return null;
  return variableFontSlices(base, style === 'italic' && meta.hasItalic ? 'italic' : 'normal');
}

/** A face to declare: a file, the weight and style it answers for, its
 *  characters. */
export interface VariableFace {
  source: string;
  weight: string;
  style: 'normal' | 'italic';
  unicodeRange?: string;
}

/**
 * The faces of `base`'s variable file for each cut `uses` asks, each
 * declared at the cut's weight (the browser sets `wght` from it), or null
 * when the family is a custom or system one, or Fontsource has no variable
 * file for it. An italic Fontsource has no file of comes from the upright
 * file, whose slant axis the variation family sets.
 */
export async function variableFacesOf(base: string, uses: readonly FontVariantUse[]): Promise<VariableFace[] | null> {
  const out: VariableFace[] = [];
  for (const use of uses) {
    const style = isSlanted(use.style) ? 'italic' : 'normal';
    const slices = await variableFaceSlices(base, style);
    if (!slices) return null;
    for (const s of slices) out.push({ source: s.url, weight: String(use.weight), style, ...(s.unicodeRange ? { unicodeRange: s.unicodeRange } : {}) });
  }
  return out;
}
