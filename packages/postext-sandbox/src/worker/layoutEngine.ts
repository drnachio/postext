// Installed builds always lay out in Rust. Only a source checkout has
// two engines for comparison. The choice precedes any stored layout read.
import { packagedLayoutId, packagedLayoutModule, type MeasureMode } from 'postext/worker';
import { layoutMeasure } from './measureMode.js';

export type LayoutEngine = 'typescript' | 'native';

/** The longest the module may take to load. Past it the TypeScript engine
 *  lays the book out, and the Checks panel says so. */
export const ENGINE_LOAD_LIMIT_MS = 30_000;

export interface LayoutEngineOptions {
  /** Source comparisons only. Installed builds use their own Rust module. */
  engine?: LayoutEngine;
  /** Where the host serves the module of the native engine. */
  sessionWasmUrl?: string;
  /** What the layout worker measures text with ({@link layoutMeasure}). */
  measure?: MeasureMode;
}

/** The engine in effect. It can be sent to another worker. */
export interface LayoutEngineInEffect {
  engine: LayoutEngine;
  /** The compiled module of the native engine, and what tells it from
   *  another build. */
  module?: WebAssembly.Module;
  id?: string;
  /** Why the native engine, which was asked for, is not in effect. */
  reason?: string;
}

const TYPESCRIPT: LayoutEngineInEffect = { engine: 'typescript' };
// A layout saved by the reference
// engine or a previous WASM build cannot be reused under the new id.
const packaged: LayoutEngineInEffect | undefined = packagedLayoutId ? { engine: 'native', id: packagedLayoutId } : undefined;

let asked: LayoutEngineOptions = {};
let inEffect: LayoutEngineInEffect | null = packaged ?? TYPESCRIPT;
let settling: Promise<LayoutEngineInEffect> | undefined;

/** Say which engine the host wants. Nothing is fetched yet. The same wish
 *  again keeps what is settled, except a failure, which is tried again. */
export function configureLayoutEngine(options: LayoutEngineOptions = {}): void {
  if (packaged) return;
  const measure = options.measure ?? layoutMeasure();
  const same = asked.engine === options.engine && asked.sessionWasmUrl === options.sessionWasmUrl && asked.measure === measure;
  if (same && !inEffect?.reason) return;
  asked = { ...options, measure };
  settling = undefined;
  if (options.engine !== 'native') inEffect = TYPESCRIPT;
  else if (measure === 'canvas') inEffect = { engine: 'typescript', reason: 'the text is measured with the canvas (measure=canvas)' };
  else if (!options.sessionWasmUrl) inEffect = { engine: 'typescript', reason: 'the site gives no address for its module (sessionWasmUrl)' };
  else inEffect = null;
}

/** Whether the host wants the native engine, in effect or not. */
export const nativeEngineAsked = (): boolean => packaged !== undefined || asked.engine === 'native';

/** Take the engine that the page settled (in the compile worker). */
export function adoptLayoutEngine(engine: LayoutEngineInEffect = TYPESCRIPT): void {
  asked = {};
  settling = undefined;
  inEffect = packaged && engine.id !== packaged.id ? packaged : engine;
}

/** The engine in effect, or null while the native module has not loaded. */
export function layoutEngine(): LayoutEngineInEffect | null {
  return inEffect;
}

/** The installed editor asks synchronous language questions as soon as it
 *  reads a saved chapter. Knowing the build id is insufficient at that point.
 *  A reference checkout does not have this main-thread dependency. */
export function editorEngineReady(): boolean {
  return !packaged || !!inEffect?.module;
}

/** Start the packaged engine on this thread. Concurrent mounts and the
 *  worker setup share one request. A later mount can retry a network error. */
export async function prepareEditorEngine(): Promise<void> {
  if (!packaged || inEffect?.module) return;
  const target = packaged;
  settling ??= packagedLayoutModule().then(module => {
    if (!module) throw new Error('postext: the installed layout module is unavailable');
    return (inEffect = { ...target, module });
  }).catch((error: unknown) => {
    settling = undefined;
    throw error;
  });
  await settling;
}

/** The engine in effect, once it is known. The first call loads the
 *  module. Never rejects. */
export function settledLayoutEngine(): Promise<LayoutEngineInEffect> {
  if (packaged && !inEffect?.module) {
    // A worker can still fetch its own copy after a host network error.
    // The editor must await its own successful start.
    const target = packaged;
    return prepareEditorEngine().then(() => inEffect ?? target, () => target);
  }
  if (inEffect) return Promise.resolve(inEffect);
  if (!settling) {
    const own = loadModule(asked.sessionWasmUrl!).then((engine) => {
      // Configured again meanwhile: this one is nobody's.
      if (settling !== own) return settledLayoutEngine();
      inEffect = engine;
      return engine;
    });
    settling = own;
  }
  return settling;
}

async function loadModule(url: string): Promise<LayoutEngineInEffect> {
  const controller = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      reject(new Error(`its module did not load in ${ENGINE_LOAD_LIMIT_MS / 1000} s`));
      controller.abort();
    }, ENGINE_LOAD_LIMIT_MS);
  });
  try {
    return await Promise.race([openModule(url, controller.signal), late]);
  } catch (err) {
    return { engine: 'typescript', reason: err instanceof Error ? err.message : String(err) };
  } finally {
    clearTimeout(timer);
  }
}

async function openModule(url: string, signal: AbortSignal): Promise<LayoutEngineInEffect> {
  const response = await fetch(url, { signal });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = await response.arrayBuffer();
  const module = await WebAssembly.compile(bytes);
  // A session opened here tells whether the module speaks the protocol of
  // this package, before a stored layout is taken for one of its own.
  const [{ SessionLibrary }, { missingAbilities }] = await Promise.all([import('postext/session'), import('postext')]);
  const missing = missingAbilities(await SessionLibrary.fromWasm(module));
  if (missing.length > 0) throw new Error(`its module is older than this package (${missing.join(', ')})`);
  return { engine: 'native', module, id: moduleId(bytes) };
}

/** A fingerprint of a build of the module: it carries no version. */
export function moduleId(bytes: ArrayBuffer): string {
  let a = 0x811c9dc5;
  let b = bytes.byteLength;
  for (const word of new Uint32Array(bytes, 0, bytes.byteLength >> 2)) {
    a = Math.imul(a ^ word, 0x01000193);
    b = Math.imul((b << 5) | (b >>> 27), 0x9e3779b1) ^ word;
  }
  for (const byte of new Uint8Array(bytes, bytes.byteLength & ~3)) a = Math.imul(a ^ byte, 0x01000193);
  return [a, b].map((n) => (n >>> 0).toString(16).padStart(8, '0')).join('');
}
