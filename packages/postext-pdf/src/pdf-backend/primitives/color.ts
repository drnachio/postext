// Colours from hex in the page's colour mode, alpha graphics states and
// the pixel scale (#1276: split out of primitives.ts).
import { type Color, cmyk, grayscale, rgb, type PDFPage, PDFName, PDFOperator, setGraphicsState } from 'pdf-lib';
import { hexToRgb, colorAlpha, rgbToCmyk, rgbToGrayscale } from '../../colors.js';
import { plateOfSpot, type PlateTarget, type ResolvedSpotColor } from 'postext';
import { type ColorMode, type PrintColorMode, isPrintMode, modeKey, overPaper } from '../../print/colorMode.js';
import type { PageCtx } from '../primitives.js';
import { mixColor, planMix } from '../../print/plates.js';
import { droppedOffPlates, isScreenVarnish } from '../../print/finishes.js';
import { flatScope, overScopePaper } from '../../archive/flatten.js';

export function makeScale(dpi: number): number {
  return 72 / dpi;
}

export function whiteColor(colorSpace: ColorMode): Color {
  if (colorSpace === 'cmyk' || isPrintMode(colorSpace)) return cmyk(0, 0, 0, 0);
  if (colorSpace === 'grayscale') return grayscale(1);
  return rgb(1, 1, 1);
}

// Memoized: called per text segment during rendering, while a document only
// uses a handful of colors. pdf-lib Color objects are plain immutable
// descriptors, so sharing instances is safe.
const colorCache = new Map<string, Color>();

/** Opacity riding on a {@link colorFromHex} colour (absent: opaque). pdf-lib
 *  reads only a colour's channels, so the extra field travels with it to
 *  the painters, which set it as an ExtGState constant alpha. */
interface AlphaColor {
  alpha?: number;
}

/**
 * The pdf-lib colour of a document colour string — `#rgb`, `#rrggbb`, with
 * an alpha channel (`#rgba`, `#rrggbbaa`), `rgb()` / `rgba()` or
 * `transparent` — in the output colour space. A translucent colour carries
 * its opacity along (see {@link alphaOf}); malformed input paints black.
 */
export function colorFromHex(hex: string, colorSpace: ColorMode): Color {
  // A screen render puts no colour where a varnish goes (#1563).
  if (!isPrintMode(colorSpace) && isScreenVarnish(hex)) return unpainted(colorSpace);
  // A job on a few plates sets every colour on them.
  if (isPrintMode(colorSpace) && colorSpace.plates) return plateColor(hex, colorSpace);
  // A spot colour's stand-in belongs to the render (its ink registry),
  // never to the shared cache.
  if (isPrintMode(colorSpace) && (colorSpace.spots.size > 0 || colorSpace.overprints.size > 0)) {
    const hex6 = hex.slice(0, 7).toLowerCase();
    // A colour that overprints (`ColorValue.overprint`): its ink, or its
    // process values, overprint whatever its paint is set on.
    const overprints = colorSpace.overprints.has(hex6);
    const found = colorSpace.spots.get(hex6);
    if (found) return spotColor(hex, overprints && !found.overprint ? { ...found, overprint: true } : found, colorSpace);
    if (overprints) return overprintColor(hex, colorSpace);
  }
  // PDF/A-1 without a print mode (#1994): a translucent colour is set as
  // it shows over the page's paper, with no alpha.
  const flat = isPrintMode(colorSpace) ? undefined : flatScope();
  if (flat && !isPrintMode(colorSpace) && colorAlpha(hex) < 1) return flatColor(hex, colorSpace, flat);
  const key = `${modeKey(colorSpace)}|${hex}`;
  const cached = colorCache.get(key);
  if (cached) return cached;
  const c = hexToRgb(hex);
  let color: Color;
  if (isPrintMode(colorSpace)) {
    // Through the output profile; PDF/X-1a has no transparency, so a
    // translucent colour is set as it would print over the paper.
    let alpha = colorAlpha(hex);
    let [r, g, b] = [c.r, c.g, c.b];
    if (alpha < 1 && colorSpace.flattenTransparency) {
      [r, g, b] = overPaper(r, g, b, alpha);
      alpha = 1;
    }
    const exact = colorSpace.authored.get(hex.slice(0, 7).toLowerCase());
    if (exact && alpha < 1 && colorSpace.flattenTransparency) {
      // A tint of the authored ink mix stands in for it over the paper.
      const t = colorAlpha(hex);
      color = cmyk(round4((exact.c / 100) * t), round4((exact.m / 100) * t), round4((exact.y / 100) * t), round4((exact.k / 100) * t));
    } else if (exact) {
      color = cmyk(round4(exact.c / 100), round4(exact.m / 100), round4(exact.y / 100), round4(exact.k / 100));
    } else {
      const k = colorSpace.transform.fromRgb(r, g, b);
      color = cmyk(round4(k.c), round4(k.m), round4(k.y), round4(k.k));
    }
    if (alpha < 1) (color as AlphaColor).alpha = alpha;
    colorCache.set(key, color);
    return color;
  }
  if (colorSpace === 'cmyk') {
    const k = rgbToCmyk(c);
    color = cmyk(k.c, k.m, k.y, k.k);
  } else if (colorSpace === 'grayscale') {
    color = grayscale(rgbToGrayscale(c));
  } else {
    color = rgb(c.r, c.g, c.b);
  }
  const alpha = colorAlpha(hex);
  if (alpha < 1) (color as AlphaColor).alpha = alpha;
  colorCache.set(key, color);
  return color;
}

/** A translucent colour over the paper of a flattening scope, opaque. Not
 *  cached: the paper belongs to the page. */
function flatColor(hex: string, colorSpace: Exclude<ColorMode, PrintColorMode>, flat: NonNullable<ReturnType<typeof flatScope>>): Color {
  flat.flattened.add(hex);
  const c = hexToRgb(hex);
  const [r, g, b] = overScopePaper(flat, c.r, c.g, c.b, colorAlpha(hex));
  if (colorSpace === 'cmyk') {
    const k = rgbToCmyk({ r, g, b });
    return cmyk(k.c, k.m, k.y, k.k);
  }
  if (colorSpace === 'grayscale') return grayscale(rgbToGrayscale({ r, g, b }));
  return rgb(r, g, b);
}

/** A spot colour on its ink's own plate; flattened over the paper, a
 *  translucent one is a lighter tint of the same ink. */
function spotColor(hex: string, spot: ResolvedSpotColor, mode: PrintColorMode): Color {
  let cache = spotColorCache.get(mode.inkRegistry);
  if (!cache) spotColorCache.set(mode.inkRegistry, (cache = new Map()));
  const cached = cache.get(hex);
  if (cached) return cached;
  const alpha = colorAlpha(hex);
  const t = (spot.tint / 100) * (mode.flattenTransparency ? alpha : 1);
  const color: Color = { ...mode.inkRegistry.standIn(spot, t) };
  if (alpha < 1 && !mode.flattenTransparency) (color as AlphaColor).alpha = alpha;
  cache.set(hex, color);
  return color;
}

/** A process colour that overprints: its values under an overprinting
 *  state (the print pass writes them back), coded per render. */
function overprintColor(hex: string, mode: PrintColorMode): Color {
  let cache = spotColorCache.get(mode.inkRegistry);
  if (!cache) spotColorCache.set(mode.inkRegistry, (cache = new Map()));
  const cached = cache.get(hex);
  if (cached) return cached;
  const plain = colorFromHex(hex, { ...mode, overprints: new Set() });
  const [c4, m4, y4, k4] = plain.type === 'CMYK' ? [plain.cyan, plain.magenta, plain.yellow, plain.key] : [0, 0, 0, 0];
  const color: Color = { ...mode.inkRegistry.overprintStandIn(c4, m4, y4, k4) };
  const alpha = alphaOf(plain);
  if (alpha < 1) (color as AlphaColor).alpha = alpha;
  cache.set(hex, color);
  return color;
}

/** A colour of a job on a few plates (`print.plates`): its spot ink, its
 *  CMYK or its screen colour set on the job's plates. Flattened over the
 *  paper, a translucent colour is a lighter tint of the same mix. */
function plateColor(hex: string, mode: PrintColorMode): Color {
  let cache = spotColorCache.get(mode.inkRegistry);
  if (!cache) spotColorCache.set(mode.inkRegistry, (cache = new Map()));
  const cached = cache.get(hex);
  if (cached) return cached;
  const hex6 = hex.slice(0, 7).toLowerCase();
  let alpha = colorAlpha(hex);
  const over = mode.flattenTransparency ? alpha : 1;
  if (mode.flattenTransparency) alpha = 1;
  const spot = mode.spots.get(hex6);
  const exact = mode.authored.get(hex6);
  let target: PlateTarget;
  if (spot) target = { kind: 'spot', spot, tint: (spot.tint / 100) * over };
  else if (exact) target = { kind: 'cmyk', cmyk: { c: exact.c * over, m: exact.m * over, y: exact.y * over, k: exact.k * over } };
  else {
    const c = hexToRgb(hex);
    const [r, g, b] = over < 1 ? overPaper(c.r, c.g, c.b, over) : [c.r, c.g, c.b];
    target = { kind: 'rgb', r, g, b };
  }
  // A white ink or a varnish the job does not print is left out: on the
  // colour plates it would be a pale tint where no ink was meant (#1566).
  if (spot && droppedOffPlates(spot.finish) && !plateOfSpot(spot, mode.plates!.plates)) {
    const dropped: Color = { ...mode.inkRegistry.dropStandIn(spot.name) };
    cache.set(hex, dropped);
    return dropped;
  }
  const overprints = mode.overprints.has(hex6) || !!spot?.overprint;
  const color: Color = { ...mixColor(planMix(mode.plates!, target, mode), mode.inkRegistry, overprints) };
  if (alpha < 1) (color as AlphaColor).alpha = alpha;
  cache.set(hex, color);
  return color;
}

/** A colour that paints nothing in a screen render: fully transparent,
 *  never cached (whether a hex is a varnish belongs to the render). */
function unpainted(colorSpace: ColorMode): Color {
  const color = whiteColor(colorSpace);
  return { ...color, alpha: 0 } as Color & AlphaColor;
}

/** Spot colours by document colour string, per render (ink registry). */
const spotColorCache = new WeakMap<object, Map<string, Color>>();

/** Four decimals: enough for a separation, and exact K 1 stays exact. */
function round4(n: number): number {
  return Math.round(n * 10000) / 10000;
}

/** Opacity of a colour made by {@link colorFromHex}, 0 … 1. */
export function alphaOf(color: Color | undefined): number {
  return (color as AlphaColor | undefined)?.alpha ?? 1;
}

/** ExtGState per distinct (fill alpha, stroke alpha, blend mode) tuple, per page. */
const alphaStates = new WeakMap<PDFPage, Map<string, PDFName>>();

const roundAlpha = (n: number): number => Math.round(Math.max(0, Math.min(1, n)) * 1000) / 1000;

/** CSS/Postext blend mode -> PDF ISO 32000 `/BM` name (#2288). */
export const PDF_BLEND_MODES: Record<string, string> = {
  normal: 'Normal',
  multiply: 'Multiply',
  screen: 'Screen',
  overlay: 'Overlay',
  darken: 'Darken',
  lighten: 'Lighten',
  'color-dodge': 'ColorDodge',
  'color-burn': 'ColorBurn',
  'hard-light': 'HardLight',
  'soft-light': 'SoftLight',
  difference: 'Difference',
  exclusion: 'Exclusion',
  hue: 'Hue',
  saturation: 'Saturation',
  color: 'Color',
  luminosity: 'Luminosity',
};

/** Ensure the page dictionary declares a PDF Transparency `/Group` so non-Normal
 *  blend modes and soft masks composite cleanly in Acrobat, Preview and MuPDF (#2288). */
export function ensurePageTransparencyGroup(ctx: PageCtx): void {
  const dict = ctx.page.node;
  if (dict.has(PDFName.of('Group'))) return;
  const cs = ctx.colorSpace === 'cmyk' ? 'DeviceCMYK' : ctx.colorSpace === 'grayscale' ? 'DeviceGray' : 'DeviceRGB';
  dict.set(
    PDFName.of('Group'),
    ctx.page.doc.context.obj({
      Type: PDFName.of('Group'),
      S: PDFName.of('Transparency'),
      CS: PDFName.of(cs),
      I: false,
      K: false,
    }),
  );
}

/** The `gs` operator setting fill alpha (`ca`), stroke alpha (`CA`) and/or
 *  blend mode (`bm`), deduplicated per page (#2288). Null when default. */
export function graphicsStateOp(
  ctx: PageCtx,
  spec: { ca?: number; CA?: number; bm?: string },
): PDFOperator | null {
  const ca = spec.ca !== undefined ? roundAlpha(spec.ca) : 1;
  const CA = spec.CA !== undefined ? roundAlpha(spec.CA) : 1;
  const bm = spec.bm && spec.bm !== 'normal' ? PDF_BLEND_MODES[spec.bm] : undefined;
  if (ca >= 1 && CA >= 1 && !bm) return null;
  if (bm) ensurePageTransparencyGroup(ctx);
  let states = alphaStates.get(ctx.page);
  if (!states) {
    states = new Map();
    alphaStates.set(ctx.page, states);
  }
  const key = `${ca}|${CA}|${bm ?? ''}`;
  let name = states.get(key);
  if (!name) {
    const entries: { Type: 'ExtGState'; ca: number; CA: number; BM?: PDFName } = { Type: 'ExtGState', ca, CA };
    if (bm) entries.BM = PDFName.of(bm);
    const dict = ctx.page.doc.context.obj(entries);
    name = ctx.page.node.newExtGState('GSa', dict);
    states.set(key, name);
  }
  return setGraphicsState(name);
}

/** The `gs` operator setting constant fill (`ca`) and stroke (`CA`) alpha,
 *  one shared ExtGState per pair and page; null when both are opaque. */
export function alphaStateOp(ctx: PageCtx, fillAlpha: number, strokeAlpha = 1): PDFOperator | null {
  return graphicsStateOp(ctx, { ca: fillAlpha, CA: strokeAlpha });
}

/** `op` as a one-element list when set, for spreading into operator runs. */
export function opt(op: PDFOperator | null): PDFOperator[] {
  return op ? [op] : [];
}

/** Back-compat alias — defaults to RGB. */
export function rgbFromHex(hex: string): Color {
  return colorFromHex(hex, 'rgb');
}
