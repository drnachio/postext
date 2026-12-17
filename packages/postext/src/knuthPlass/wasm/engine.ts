/**
 * The Rust line breaker and unified engine, compiled to WebAssembly (#779)
 * with optional native N-API acceleration (#2409). It chooses the exact same
 * breaks as TypeScript, the same arithmetic in the same order, so which
 * backend answers a paragraph never changes a layout: on Node.js and Bun, if
 * the optional `postext_native` addon is present (and `POSTEXT_ENGINE !== 'wasm'`),
 * it loads synchronously with native SIMD and Rayon parallelism; otherwise the
 * embedded `postext_wasm` module compiles on the first call (synchronously in
 * workers/Node/Bun, asynchronously on a browser main thread).
 */

import { inflateRaw } from '../../util/inflateRaw.js';
import { wasmBreaker, type Breaker } from './abi.js';
import { LINEBREAK_WASM_BASE64 } from './bytes.generated.js';
import {
  asNativeBatchExports,
  envEnginePreference,
  tryLoadNativeEngine,
  type EnginePreference,
  type NativeBatchExports,
} from './nativeLoader.js';

export type { EnginePreference, NativeBatchExports, NativeParsedChapter } from './nativeLoader.js';
export type EngineKind = 'native' | 'wasm' | 'none';

let preference: EnginePreference = envEnginePreference();

let nativeChecked = false;
let nativeInstance: WebAssembly.Instance | null = null;
let nativeBreaker: Breaker | null = null;

let wasmInstance: WebAssembly.Instance | null = null;
let wasmBreakerInst: Breaker | null = null;
let wasmPending: Promise<boolean> | null = null;
let cachedBytes: Uint8Array<ArrayBuffer> | null = null;
/** The WASM module could not be compiled here: never tried again. */
let wasmUnavailable = false;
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

function resolveNative(): WebAssembly.Instance | null {
  if (preference === 'wasm') return null;
  if (!nativeChecked) {
    nativeChecked = true;
    nativeInstance = tryLoadNativeEngine();
    if (nativeInstance) nativeBreaker = wasmBreaker(nativeInstance);
  }
  return nativeInstance;
}

/**
 * Compiles the Rust engine module (or loads the native addon when available).
 * Resolves true when ready, false where neither native nor WebAssembly is available.
 */
export function initLineBreaker(): Promise<boolean> {
  if (resolveNative()) return Promise.resolve(true);
  if (wasmInstance) return Promise.resolve(true);
  if (wasmUnavailable || typeof WebAssembly === 'undefined') return Promise.resolve(false);
  wasmPending ??= WebAssembly.instantiate(moduleBytes(), {}).then(
    ({ instance: inst }) => {
      wasmInstance = inst;
      wasmBreakerInst = wasmBreaker(inst);
      cachedBytes = null;
      return true;
    },
    () => {
      wasmUnavailable = true;
      cachedBytes = null;
      return false;
    },
  );
  return wasmPending;
}

/**
 * Returns the shared Rust engine instance (`postext-native` when available and
 * enabled, else `postext-wasm`), compiling asynchronously if needed.
 */
export async function ensureWasmInstance(): Promise<WebAssembly.Instance> {
  const nat = resolveNative();
  if (nat) return nat;
  if (wasmInstance) return wasmInstance;
  const ok = await initLineBreaker();
  if (!ok || !wasmInstance) throw new Error('postext-wasm: WebAssembly module unavailable');
  return wasmInstance;
}

/**
 * The shared Rust engine instance when it can answer synchronously, else null
 * (starting asynchronous WASM compilation in the background when needed).
 */
export function readyWasmInstance(): WebAssembly.Instance | null {
  const nat = resolveNative();
  if (nat) return nat;
  if (wasmInstance || wasmUnavailable) return wasmInstance;
  if (wasmPending) return null;
  if (typeof WebAssembly === 'undefined') {
    wasmUnavailable = true;
    return null;
  }
  try {
    wasmInstance = new WebAssembly.Instance(new WebAssembly.Module(moduleBytes()), {});
    wasmBreakerInst = wasmBreaker(wasmInstance);
    cachedBytes = null;
  } catch {
    // A page's main thread compiles a module this size only
    // asynchronously; a policy (CSP) may refuse it altogether.
    void initLineBreaker();
  }
  return wasmInstance;
}

/** The Rust line breaker when it can answer now, else null. */
export function readyWasmBreaker(): Breaker | null {
  if (!enabled) return null;
  const nat = resolveNative();
  if (nat) return nativeBreaker;
  if (wasmBreakerInst) return wasmBreakerInst;
  return readyWasmInstance() ? wasmBreakerInst : null;
}

/** Reports which Rust engine backend is currently active (`'native'`, `'wasm'`, or `'none'`). */
export function activeEngineKind(): EngineKind {
  const inst = readyWasmInstance();
  if (!inst) return 'none';
  return inst === nativeInstance ? 'native' : 'wasm';
}

/** Returns the Rayon multi-threaded batch exports when the native addon is active, else `null`. */
export function getNativeBatchExports(): NativeBatchExports | null {
  return asNativeBatchExports(readyWasmInstance());
}

/** Overrides the runtime engine selection (`'auto'`, `'native'`, or `'wasm'`), primarily for tests. */
export function setEnginePreference(pref: EnginePreference): void {
  preference = pref;
}

/** Configures the Rayon worker thread count when the native engine is active (`0` resets to default). */
export function setNativeThreads(threads: number): number {
  const batch = getNativeBatchExports();
  return batch ? batch.native_set_threads(threads) : 1;
}

/**
 * Whether paragraphs are broken by the Rust line breaker when it is
 * available (the default) or always by the TypeScript one. The two choose
 * the same breaks: this is for measuring and testing them.
 */
export function useWasmLineBreaker(on: boolean): void {
  enabled = on;
}
