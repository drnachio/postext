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

import { compile, compileSync } from './source.js';
import { packagedLayout } from './target.js';
import { wasmBreaker, type Breaker } from './abi.js';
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
let compiled: WebAssembly.Module | undefined;
// The active instance may have been supplied to a worker by its parent.
// Only a module loaded from our own asset can be shared as the package.
let localAsset: Promise<WebAssembly.Module> | undefined;
let startupError: unknown;
/** Permanent failures, such as a browser without WebAssembly. */
let wasmUnavailable = false;
/** Off by {@link useWasmLineBreaker}. */
let enabled = true;

function start(module: WebAssembly.Module, instance = new WebAssembly.Instance(module, {})): WebAssembly.Instance {
  const breaker = wasmBreaker(instance);
  compiled = module;
  wasmBreakerInst = breaker;
  wasmInstance = instance;
  return instance;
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

function compileLocalAsset(): Promise<WebAssembly.Module> {
  return localAsset ??= compile().catch((error: unknown) => {
    localAsset = undefined;
    throw error;
  });
}

/**
 * Compiles the Rust engine module (or loads the native addon when available).
 * Resolves true when ready, false where neither native nor WebAssembly is available.
 */
export function initLineBreaker(): Promise<boolean> {
  if (!packagedLayout && resolveNative()) return Promise.resolve(true);
  return startWasm();
}

function startWasm(precompiled?: WebAssembly.Module): Promise<boolean> {
  if (wasmInstance) return Promise.resolve(true);
  if (wasmUnavailable || typeof WebAssembly === 'undefined') return Promise.resolve(false);
  // Browsers can cap synchronous instantiation on the main thread even
  // for a module that was already compiled asynchronously.
  wasmPending ??= (precompiled ? Promise.resolve(precompiled) : compileLocalAsset()).then(async module => {
    start(module, await WebAssembly.instantiate(module, {}));
    return true;
  }).catch((err: unknown) => {
    startupError = err;
    // A worker can outlive a broken connection. The next explicit request
    // should try again in a distribution with a network asset.
    wasmUnavailable = !packagedLayout || err instanceof WebAssembly.CompileError;
    wasmPending = null;
    return false;
  });
  return wasmPending;
}

/** Load the shared WASM kernels even if a native addon is already active.
 *  Older addons may lack a kernel that the current WASM build supplies. */
export async function loadWasmEngine(precompiled?: WebAssembly.Module): Promise<{ module: WebAssembly.Module; instance: WebAssembly.Instance }> {
  if (!await startWasm(precompiled) || !compiled || !wasmInstance) {
    throw startupError ?? new Error('postext: layout module unavailable');
  }
  return { module: compiled, instance: wasmInstance };
}

/** Only the full module has the session ABI. A checkout can still use
 *  its smaller WASM module for individual kernels. */
export const loadLayoutEngine: typeof loadWasmEngine = packagedLayout
  ? loadWasmEngine
  : async () => { throw new Error('postext: layout module unavailable'); };

/** Also initialize the calling thread: the Sandbox uses synchronous
 * language queries as soon as the worker module becomes available. */
export async function layoutModuleForWorker(): Promise<WebAssembly.Module> {
  await loadLayoutEngine();
  return compileLocalAsset();
}

/** A trapped module can be instantiated anew without fetching it again. */
export function resetLayoutEngine(module: WebAssembly.Module): WebAssembly.Instance {
  if (module !== compiled) throw new Error('postext: unexpected layout module');
  return start(module);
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
  return readyLayoutEngine();
}

export function readyLayoutEngine(): WebAssembly.Instance | null {
  if (wasmInstance || wasmUnavailable) return wasmInstance;
  if (wasmPending) return null;
  if (typeof WebAssembly === 'undefined') {
    wasmUnavailable = true;
    return null;
  }
  try {
    const module = compileSync();
    if (module) {
      localAsset = Promise.resolve(module);
      return start(module);
    }
  } catch (error) {
    startupError = error;
  }
  void startWasm();
  return null;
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
  enabled = packagedLayout || on;
}
