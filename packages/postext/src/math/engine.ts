import type { MathRender, MathPath, MathViewBox } from './types.js';
import type { MathJaxConverter } from './mathjax.js';
import {
  findSvgElement,
  isFullWidthSvg,
  parseSvgElement,
  serializeLiteChildren,
  type LiteElementNode,
} from './svgAst.js';

// ---------------------------------------------------------------------------
// MathJax singleton — lazy init, liteAdaptor so it runs in any environment
// ---------------------------------------------------------------------------

let handle: MathJaxConverter | null = null;
let initPromise: Promise<void> | null = null;
const initListeners = new Set<() => void>();
let warnedWithoutEngine = false;

/** The running converter, or null before {@link initMathEngine} (#1959). */
export const mathJaxConverter = (): MathJaxConverter | null => handle;

/** Whether the maths engine has finished loading. */
export function isMathReady(): boolean {
  return handle !== null;
}

/** Call `fn` when the maths engine is ready. Returns the function that
 *  cancels it. */
export function onMathReady(fn: () => void): () => void {
  if (handle !== null) {
    fn();
    return () => {};
  }
  initListeners.add(fn);
  return () => { initListeners.delete(fn); };
}

/**
 * Load MathJax and start the TeX → SVG converter. Await it before laying
 * out a document with `$…$` / `$$…$$` on the main thread (the layout worker
 * calls it itself): until it resolves, every formula is set as a grey
 * placeholder box. Idempotent; a failed start can be retried.
 */
export async function initMathEngine(): Promise<void> {
  if (handle !== null) return;
  if (initPromise) return initPromise;
  initPromise = (async () => {
    // Dynamically import so the ~1.8 MB MathJax bundle is only paid for on
    // documents that actually contain math. The module holds every MathJax
    // piece the engine uses and ships pre-bundled (see ./mathjax.ts).
    try {
      const { createMathJaxConverter } = await import('./mathjax.js');
      handle = createMathJaxConverter();
    } catch (err) {
      initPromise = null;
      const reason = err instanceof Error ? err.message : String(err);
      throw new Error(`[postext] the math engine failed to start: ${reason}`, { cause: err });
    }
    for (const fn of initListeners) fn();
    initListeners.clear();
  })();
  return initPromise;
}

let unsetFormulas = 0;
/** How many times a layout on this thread has set formulas as placeholder
 *  boxes for want of the engine: a build that moved it set some (#1846). */
export const formulasUnset = (): number => unsetFormulas;

/**
 * Called when the layout sets a formula with no engine running, so it gets a
 * grey placeholder box. Warns once, and only when nobody asked for the
 * engine: a host that lays out now and again from `onMathReady` has
 * `initMathEngine` in flight and expects the placeholders.
 */
export function noteMathWithoutEngine(): void {
  if (handle === null) unsetFormulas++;
  if (handle !== null || initPromise !== null || warnedWithoutEngine) return;
  warnedWithoutEngine = true;
  console.warn(
    '[postext] This document contains math, but the math engine is not running, so every formula is laid out as a grey placeholder box. '
    + 'Call `await initMathEngine()` before `buildDocument` (the layout worker does it for you).',
  );
}

// --- LRU cache -------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

export interface RenderOptions {
  /** Body line-box in px. Inline math is scaled down to fit. Display math
   *  is not clamped. */
  lineBoxPx?: number;
  /** Override the default colour (MathJax emits "currentColor" which is a
   *  CSS construct; we substitute here so the SVG is self-contained). */
  color?: string;
  /** Display math: the width of the measure the formula is set in, in px.
   *  A numbered equation (`\tag{…}`) takes this width, the equation
   *  centred and its number flush right; without it, it takes the least
   *  width that holds both. Other formulas keep their own width. */
  containerWidthPx?: number;
}

function errorRender(tex: string, displayMode: boolean, fontSizePx: number, message: string): MathRender {
  // Tiny red box so the error is still spatially present on the page.
  const widthPx = Math.max(8, fontSizePx * 0.8);
  const heightPx = fontSizePx;
  return {
    tex,
    displayMode,
    svg: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="${widthPx}" height="${heightPx}"><rect x="0" y="0" width="10" height="10" fill="#c62828" opacity="0.15"/><rect x="0" y="0" width="10" height="10" fill="none" stroke="#c62828" stroke-width="0.5"/></svg>`,
    paths: [
      { d: 'M0 0L10 0L10 10L0 10Z', fill: '#c6282826' },
    ],
    viewBox: { minX: 0, minY: 0, width: 10, height: 10 },
    widthPx,
    heightPx,
    ascentPx: heightPx * 0.75,
    depthPx: heightPx * 0.25,
    scale: 1,
    error: message,
  };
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

// The last requested paint can share the intrinsic result's paths and
// metrics. A second edition cannot mutate the first, and colour choices
// do not create additional entries in the geometry cache.
const painted = new WeakMap<MathRender, MathRender>();

/**
 * Typeset TeX as SVG at `fontSizePx`: one em of the formula is
 * `fontSizePx` (MathJax sizes in `ex`, the TeX font's x-height, 0.442 em).
 * Cached; before {@link initMathEngine} resolves it returns a placeholder
 * box instead (not cached).
 */
export function renderMath(
  tex: string,
  displayMode: boolean,
  fontSizePx: number,
  options: RenderOptions = {},
): MathRender {
  const render = geometry(tex, displayMode, fontSizePx, options);
  const color = options.color?.trim();
  // Only accept colour literals here. This string also goes into standalone XML.
  if (!color || !/^(?:#[a-f0-9]{3,8}|[a-z]+|(?:rgb|hsl)a?\([0-9.%+ ,/-]+\))$/i.test(color)) return render;
  const previous = painted.get(render);
  if (previous?.color === color) return previous;
  const result = { ...render, color, svg: render.svg.replace(/^<svg /, `<svg color="${color}" `) };
  painted.set(render, result);
  return result;
}

function geometry(tex: string, displayMode: boolean, fontSizePx: number, options: RenderOptions): MathRender {
  const lineBoxPx = options.lineBoxPx ?? Number.POSITIVE_INFINITY;
  const lineBoxKey = lineBoxPx === Number.POSITIVE_INFINITY ? 0 : lineBoxPx;
  const key = cacheKey(tex, displayMode, fontSizePx, lineBoxKey);
  const cached = cacheGet(key);
  if (cached) {
    return 'kind' in cached
      ? fullWidthRender(cached, tex, displayMode, fontSizePx, lineBoxKey, options.containerWidthPx)
      : cached;
  }

  if (!handle) {
    noteMathWithoutEngine();
    return placeholderRender(tex, displayMode, fontSizePx);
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

/** Provisional render used before MathJax finishes loading. Width heuristic
 *  is deliberately rough — it exists only so layout doesn't shift by too much
 *  once the real render arrives. */
export function placeholderRender(tex: string, displayMode: boolean, fontSizePx: number): MathRender {
  const widthPx = Math.max(fontSizePx, tex.length * fontSizePx * 0.55);
  const heightPx = displayMode ? fontSizePx * 1.6 : fontSizePx;
  return {
    tex,
    displayMode,
    svg: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${widthPx} ${heightPx}" width="${widthPx}" height="${heightPx}"><rect x="0" y="0" width="${widthPx}" height="${heightPx}" fill="#cccccc" opacity="0.2"/></svg>`,
    paths: [],
    viewBox: { minX: 0, minY: 0, width: widthPx, height: heightPx },
    widthPx,
    heightPx,
    ascentPx: heightPx * 0.75,
    depthPx: heightPx * 0.25,
    scale: 1,
  };
}

/** Forget every formula rendered so far. */
export function clearMathCache(): void {
  cache.clear();
}
