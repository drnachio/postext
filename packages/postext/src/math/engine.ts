import type { MathRender } from './types.js';
import type { MathMLResult } from './mathml.js';
import { startMath } from './provider.js';

export interface MathProvider {
  draw(tex: string, display: boolean, em: number, options: RenderOptions): MathRender;
  markup(tex: string, display: boolean): MathMLResult;
  clear(): void;
}

let handle: MathProvider | null = null;
let initPromise: Promise<void> | null = null;
const initListeners = new Set<() => void>();
let warnedWithoutEngine = false;

export const mathProvider = (): MathProvider | null => handle;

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

/** Start standalone formula conversion. Await this before rendering.
 *  Concurrent calls share the start and a failed start can be retried. */
export async function initMathEngine(): Promise<void> {
  if (handle !== null) return;
  if (initPromise) return initPromise;
  initPromise = (async () => {
    try {
      handle = await startMath();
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

export interface RenderOptions {
  /** Body line-box in px. Inline math is scaled down to fit. Display math
   *  is not clamped. */
  lineBoxPx?: number;
  /** Override the default foreground colour in the standalone SVG. */
  color?: string;
  /** Width available to a displayed formula in pixels.
   *  A numbered equation (`\tag{…}`) takes this width, the equation
   *  centred and its number flush right. The default is the smallest
   *  width that holds both. Other formulas keep their own width. */
  containerWidthPx?: number;
}

// The last requested paint can share the intrinsic result's paths and
// metrics. A second edition cannot mutate the first, and colour choices
// do not create additional entries in the geometry cache.
const painted = new WeakMap<MathRender, MathRender>();

/**
 * Typeset TeX as SVG at `fontSizePx`: one em of the formula is
 * `fontSizePx`.
 * Cached; before {@link initMathEngine} resolves it returns a placeholder
 * box instead (not cached).
 */
export function renderMath(
  tex: string,
  displayMode: boolean,
  fontSizePx: number,
  options: RenderOptions = {},
): MathRender {
  if (!handle) noteMathWithoutEngine();
  const render = handle?.draw(tex, displayMode, fontSizePx, options)
    ?? placeholderRender(tex, displayMode, fontSizePx);
  const color = options.color?.trim();
  // Only accept colour literals here. This string also goes into standalone XML.
  if (!color || !/^(?:#[a-f0-9]{3,8}|[a-z]+|(?:rgb|hsl)a?\([0-9.%+ ,/-]+\))$/i.test(color)) return render;
  const previous = painted.get(render);
  if (previous?.color === color) return previous;
  const result = { ...render, color, svg: render.svg.replace(/^<svg /, `<svg color="${color}" `) };
  painted.set(render, result);
  return result;
}

/** Provisional render used while the formula engine loads. Width heuristic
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
  handle?.clear();
}
