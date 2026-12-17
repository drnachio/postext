/**
 * The Rust line breaker, compiled to WebAssembly (#779). It chooses the
 * breaks the TypeScript one chooses, the same arithmetic in the same order,
 * two to three times faster, so which of the two answers a paragraph never
 * changes a layout: the module is compiled on the first paragraph where
 * that can be done at once (a worker, Node, Bun), and in the background
 * where it cannot (a page's main thread, where a browser compiles a module
 * this size only asynchronously); until it is ready, and wherever
 * WebAssembly is missing or refused, the TypeScript breaker answers.
 */

import { inflateRaw } from '../../util/inflateRaw.js';
import { wasmBreaker, type Breaker } from './abi.js';
import { LINEBREAK_WASM_BASE64 } from './bytes.generated.js';

let instance: WebAssembly.Instance | null = null;
let breaker: Breaker | null = null;
let pending: Promise<boolean> | null = null;
let cachedBytes: Uint8Array<ArrayBuffer> | null = null;
/** The module could not be compiled here: never tried again. */
let unavailable = false;
/** Off by {@link useWasmLineBreaker}. */
let enabled = true;

function moduleBytes(): Uint8Array<ArrayBuffer> {
  if (cachedBytes) return cachedBytes;
  const text = atob(LINEBREAK_WASM_BASE64);
  const compressed = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) compressed[i] = text.charCodeAt(i);
  cachedBytes = inflateRaw(compressed);
  return cachedBytes;
}

/**
 * Compiles the WebAssembly engine module, in the background. Resolves true
 * when it answers from then on, false where WebAssembly is unavailable.
 * The engine starts it on its own; a host may call it early so that the
 * first layout of a page already uses it.
 */
export function initLineBreaker(): Promise<boolean> {
  if (instance) return Promise.resolve(true);
  if (unavailable || typeof WebAssembly === 'undefined') return Promise.resolve(false);
  pending ??= WebAssembly.instantiate(moduleBytes(), {}).then(
    ({ instance: inst }) => {
      instance = inst;
      breaker = wasmBreaker(inst);
      cachedBytes = null;
      return true;
    },
    () => {
      unavailable = true;
      cachedBytes = null;
      return false;
    },
  );
  return pending;
}

/**
 * Returns the shared `postext-wasm` instance, compiling it asynchronously if
 * needed. Rejects when WebAssembly is unavailable or refused.
 */
export async function ensureWasmInstance(): Promise<WebAssembly.Instance> {
  if (instance) return instance;
  const ok = await initLineBreaker();
  if (!ok || !instance) throw new Error('postext-wasm: WebAssembly module unavailable');
  return instance;
}

/**
 * The shared `postext-wasm` instance when it can answer now, else null (and
 * the module compiles in the background when it cannot be compiled at once).
 * Shared by the line breaker, hyphenator, shaper and other Rust modules so
 * only one `WebAssembly.Module` / `WebAssembly.Instance` exists per runtime.
 */
export function readyWasmInstance(): WebAssembly.Instance | null {
  if (instance || unavailable) return instance;
  if (pending) return null;
  if (typeof WebAssembly === 'undefined') {
    unavailable = true;
    return null;
  }
  try {
    instance = new WebAssembly.Instance(new WebAssembly.Module(moduleBytes()), {});
    breaker = wasmBreaker(instance);
    cachedBytes = null;
  } catch {
    // A page's main thread compiles a module this size only
    // asynchronously; a policy (CSP) may refuse it altogether.
    void initLineBreaker();
  }
  return instance;
}

/** The WebAssembly breaker when it can answer now, else null (and the
 *  module compiles in the background when it cannot be compiled at once). */
export function readyWasmBreaker(): Breaker | null {
  if (!enabled) return null;
  if (breaker) return breaker;
  return readyWasmInstance() ? breaker : null;
}

/**
 * Whether paragraphs are broken by the WebAssembly line breaker when it is
 * available (the default) or always by the TypeScript one. The two choose
 * the same breaks: this is for measuring and testing them.
 */
export function useWasmLineBreaker(on: boolean): void {
  enabled = on;
}
