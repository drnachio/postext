// Knuth–Plass is part of the same Rust module as the document session.
import type { KPItem, KPOptions } from './types.js';
import { readyWasmBreaker } from './wasm/engine.js';
export { foldEdge, isMonosyllable, edgesStack, textEdges, LineEdges } from './breakpoints/edges.js';
export type { Edge } from './breakpoints/edges.js';
export { adjustLine } from './breakpoints/adjust.js';
export type { LineAdjustment } from './breakpoints/adjust.js';

export function computeBreakpoints(items: KPItem[], options: KPOptions): number[] {
  const breaker = readyWasmBreaker();
  if (!breaker) throw new Error('postext: await initLineBreaker() before computing breakpoints');
  return breaker(items, options);
}

// Kept for API compatibility. The reference implementation is checkout-only.
export { computeBreakpoints as computeBreakpointsTs };
