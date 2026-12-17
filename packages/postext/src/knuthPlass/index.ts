/**
 * Knuth-Plass optimal paragraph line-breaking algorithm.
 *
 * Replaces the greedy first-fit line breaker with a dynamic-programming
 * approach that minimizes total demerits across all lines of a paragraph,
 * producing more even word-spacing and fewer "loose" lines.
 */

export type {
  KPBox,
  KPGlue,
  KPPenalty,
  KPItem,
  KPOptions,
  RichTokenMeta,
} from './types.js';

export { computeBreakpoints, computeBreakpointsTs } from './breakpoints.js';
export { activeEngineKind, initLineBreaker, setEnginePreference, setNativeThreads, useWasmLineBreaker, type EngineKind, type EnginePreference } from './wasm/engine.js';
export { pretextSegmentsToItems, reconstructPretextLines, hasExtraPretextPenalty } from './pretextAdapter.js';
export { richTokensToItems, reconstructRichLines } from './richAdapter.js';
