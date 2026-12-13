// PDF/A-1 has no transparency (#1994). In a render without a print mode
// (RGB, grey, CMYK with no profile) the page being painted sets every
// translucent colour as it shows over its paper, with no alpha state: a
// scope around the page's (synchronous) painting, the way the screen
// varnish is (`withScreenVarnish`). A print mode flattens on its own
// (`PrintColorMode.flattenTransparency`).

import { parseCssColor } from '../colors.js';

/** The flattening of a render: the paper the colours are set over (RGB,
 *  0 … 1) and the translucent colours met, for the warning. */
export interface FlatScope {
  paper: { r: number; g: number; b: number };
  /** Translucent colour strings set over the paper. */
  flattened: Set<string>;
}

let current: FlatScope | undefined;

/** Run `fn` with translucent colours flattened over `scope.paper`; as it
 *  is without a scope. */
export function withFlatTransparency<T>(scope: FlatScope | undefined, fn: () => T): T {
  if (!scope) return fn();
  const before = current;
  current = scope;
  try {
    return fn();
  } finally {
    current = before;
  }
}

/** The scope of the page being painted, when it flattens. */
export function flatScope(): FlatScope | undefined {
  return current;
}

/** `(r, g, b)` at `alpha` over the paper of the scope. */
export function overScopePaper(scope: FlatScope, r: number, g: number, b: number, alpha: number): [number, number, number] {
  const a = Math.max(0, Math.min(1, alpha));
  const p = scope.paper;
  return [r * a + p.r * (1 - a), g * a + p.g * (1 - a), b * a + p.b * (1 - a)];
}

/** The scope of one page: its paper (the page's own background, else the
 *  book's, else white; a translucent paper reads as white), recording
 *  into `flattened`. */
export function flatScopeOf(page: { background?: string }, doc: { config: { page: { backgroundColor: { hex: string } } } }, flattened: Set<string>): FlatScope {
  return { paper: paperOf(page.background ?? doc.config.page.backgroundColor.hex), flattened };
}

/** A paper colour string as RGB, 0 … 1: white unless it is opaque. */
export function paperOf(hex: string | undefined): FlatScope['paper'] {
  const c = hex && hex !== 'transparent' ? parseCssColor(hex) : undefined;
  return c && (c.a ?? 1) >= 1 ? { r: c.r, g: c.g, b: c.b } : { r: 1, g: 1, b: 1 };
}
