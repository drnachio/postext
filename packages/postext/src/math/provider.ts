import type { MathRender, MathPath, MathViewBox } from './types.js';
import type { MathJaxConverter } from './mathjax.js';
import {
  findSvgElement,
  isFullWidthSvg,
  parseSvgElement,
  serializeLiteChildren,
  type LiteElementNode,
} from './svgAst.js';

import type { MathProvider, RenderOptions } from './engine.js';
import { errorRender } from './failure.js';
import { markup } from './markup.js';

/** The checkout keeps the 1.x converter available for comparison. */
export async function startMath(): Promise<MathProvider> {
  const { createMathJaxConverter } = await import('./mathjax.js');
  const converter = createMathJaxConverter();
  return {
    draw: (tex, display, em, options) => geometry(converter, tex, display, em, options),
    markup: (tex, display) => markup(converter, tex, display),
    clear: () => cache.clear(),
  };
}

/** A formula whose box follows its measure (an equation number, `\tag`):
 *  MathJax's tree is converted once and sized per measure. */
interface FullWidthEntry {
  kind: 'fullWidth';
  svgEl: LiteElementNode;
  error?: string;
  exPx: number;
  byWidth: Map<number, MathRender>;
}

/** Renders kept (#786): a textbook has hundreds of different ones, asked for
 *  again in every chapter and round of its layout. */
const MAX_CACHE = 4096;
/** Measures kept per full-width formula (a book sets them in a handful). */
const MAX_WIDTHS = 8;
const cache = new Map<string, MathRender | FullWidthEntry>();

function cacheKey(tex: string, displayMode: boolean, fontSizePx: number, lineBoxPx: number): string {
  return `${displayMode ? 'D' : 'I'}|${fontSizePx}|${lineBoxPx}|${tex}`;
}

function cacheGet(key: string): MathRender | FullWidthEntry | undefined {
  const v = cache.get(key);
  if (v) {
    cache.delete(key);
    cache.set(key, v);
  }
  return v;
}

function cacheSet(key: string, v: MathRender | FullWidthEntry): void {
  if (cache.has(key)) cache.delete(key);
  cache.set(key, v);
  if (cache.size > MAX_CACHE) {
    const first = cache.keys().next().value;
    if (first !== undefined) cache.delete(first);
  }
}

/** Size MathJax's `<svg>` tree at `exPx` per ex (in `measurePx` for a
 *  full-width box) into a render. */
function sizeRender(
  tex: string,
  displayMode: boolean,
  fontSizePx: number,
  svgEl: LiteElementNode,
  errorOverride: string | undefined,
  exPx: number,
  lineBoxPx: number,
  measurePx: number | undefined,
): MathRender {
  const parsed = parseSvgElement(svgEl, exPx, measurePx);
  if (!parsed) return errorRender(tex, displayMode, fontSizePx, 'Could not parse MathJax SVG output');
  const error = errorOverride ?? parsed.error;

  let widthPx = parsed.widthPx;
  let heightPx = parsed.heightPx;
  // vertical-align is negative when the depth extends below baseline.
  let ascentPx = heightPx - parsed.depthPx;
  let scale = 1;

  // Inline scale-down: keep the grid intact even if the formula is tall.
  if (!displayMode && heightPx > lineBoxPx && lineBoxPx > 0) {
    scale = lineBoxPx / heightPx;
    widthPx *= scale;
    heightPx *= scale;
    ascentPx *= scale;
  }

  const resolvedPaths = parsed.paths;
  const svgSerialized = isFullWidthSvg(svgEl)
    ? serializePaths(parsed.viewBox, resolvedPaths, parsed.texts, widthPx, heightPx)
    : serializeForHtmlElement(parsed.viewBox, svgEl, widthPx, heightPx);

  return {
    tex,
    displayMode,
    svg: svgSerialized,
    paths: resolvedPaths,
    ...(parsed.fallbackText ? { fallbackText: parsed.fallbackText } : {}),
    viewBox: parsed.viewBox,
    widthPx,
    heightPx,
    ascentPx,
    depthPx: heightPx - ascentPx,
    scale,
    ...(error ? { error } : {}),
  };
}

/** A full-width render at `measurePx`, from its cache entry. */
function fullWidthRender(
  entry: FullWidthEntry,
  tex: string,
  displayMode: boolean,
  fontSizePx: number,
  lineBoxPx: number,
  measurePx: number | undefined,
): MathRender {
  const w = measurePx !== undefined && measurePx > 0 ? measurePx : 0;
  const hit = entry.byWidth.get(w);
  if (hit) return hit;
  const r = sizeRender(tex, displayMode, fontSizePx, entry.svgEl, entry.error, entry.exPx, lineBoxPx, w > 0 ? w : undefined);
  if (r.error && !entry.error) entry.error = r.error;
  entry.byWidth.set(w, r);
  if (entry.byWidth.size > MAX_WIDTHS) {
    const first = entry.byWidth.keys().next().value;
    if (first !== undefined) entry.byWidth.delete(first);
  }
  return r;
}

function geometry(handle: MathJaxConverter, tex: string, displayMode: boolean, fontSizePx: number, options: RenderOptions): MathRender {
  const lineBoxPx = options.lineBoxPx ?? Number.POSITIVE_INFINITY;
  const lineBoxKey = lineBoxPx === Number.POSITIVE_INFINITY ? 0 : lineBoxPx;
  const key = cacheKey(tex, displayMode, fontSizePx, lineBoxKey);
  const cached = cacheGet(key);
  if (cached) {
    return 'kind' in cached
      ? fullWidthRender(cached, tex, displayMode, fontSizePx, lineBoxKey, options.containerWidthPx)
      : cached;
  }
  // One ex of MathJax's sizes is the TeX font's x-height. Handing MathJax
  // that ex (not a guessed half em) keeps its scale at 1 and makes 1000
  // font units exactly `fontSizePx`.
  const em = fontSizePx;
  const exPx = fontSizePx * handle.xHeight;
  let rootNode: unknown;
  try {
    rootNode = handle.document.convert(tex, {
      display: displayMode,
      em,
      ex: exPx,
      containerWidth: 80 * em,
    });
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    const r = errorRender(tex, displayMode, fontSizePx, msg);
    cacheSet(key, r);
    return r;
  }

  // MathJax wraps the <svg> in <mjx-container>. Locate the <svg> AST node directly.
  const svgEl = findSvgElement(rootNode);
  if (!svgEl) {
    const r = errorRender(tex, displayMode, fontSizePx, 'MathJax did not return an <svg> element');
    cacheSet(key, r);
    return r;
  }

  if (isFullWidthSvg(svgEl)) {
    const entry: FullWidthEntry = { kind: 'fullWidth', svgEl, exPx, byWidth: new Map() };
    cacheSet(key, entry);
    return fullWidthRender(entry, tex, displayMode, fontSizePx, lineBoxKey, options.containerWidthPx);
  }

  const render = sizeRender(tex, displayMode, fontSizePx, svgEl, undefined, exPx, lineBoxKey, undefined);
  cacheSet(key, render);
  return render;
}

// Re-serialise the MathJax SVG with our computed widthPx/heightPx so the
// HTML backend can embed it directly and get correct layout without having
// to know about ex units.
function serializeForHtmlElement(viewBox: MathViewBox, svgEl: LiteElementNode, widthPx: number, heightPx: number): string {
  // Sizing replaces the MathJax root. Retain the namespace needed by
  // local glyph references when the result is parsed as standalone XML.
  const body = serializeLiteChildren(svgEl);
  const xlink = body.includes('xlink:href=') ? ' xmlns:xlink="http://www.w3.org/1999/xlink"' : '';
  return `<svg xmlns="http://www.w3.org/2000/svg"${xlink} viewBox="${viewBox.minX} ${viewBox.minY} ${viewBox.width} ${viewBox.height}" width="${widthPx}" height="${heightPx}">${body}</svg>`;
}

// A full-width formula as the flattened paths: MathJax's markup places the
// equation and its number in nested viewports that need its stylesheet
// (`overflow: visible`) to show, so the HTML gets the paths as they were
// laid out instead — and its `<text>` characters, as the markup of an
// unnumbered formula keeps them.
function serializePaths(viewBox: MathViewBox, paths: MathPath[], texts: string[], widthPx: number, heightPx: number): string {
  const body = paths.map((p) => `<path d="${p.d}" fill="${p.fill}"/>`).join('') + texts.join('');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox.minX} ${viewBox.minY} ${viewBox.width} ${viewBox.height}" width="${widthPx}" height="${heightPx}">${body}</svg>`;
}
