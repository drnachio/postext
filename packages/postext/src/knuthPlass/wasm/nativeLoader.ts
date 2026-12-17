/**
 * Optional, zero-dependency loader for the native Rust N-API addon
 * (`postext_native.<platform>-<arch>.node`, #2409).
 *
 * - Runs only in Node.js (>= 22.3) and Bun via `process.getBuiltinModule` and
 *   `process.dlopen` — zero top-level `node:` imports so browser, Worker,
 *   Next.js/Turbopack, Vite, Rolldown, and JSR/Deno bundles stay 100% clean.
 * - Falls back silently to `null` (embedded `postext_wasm`) whenever the
 *   native binary is absent, unsupported, or disabled via `POSTEXT_ENGINE=wasm`.
 */

export type EnginePreference = 'auto' | 'native' | 'wasm';

export interface NativeParsedChapter {
  blocks: Uint32Array;
  spans: Uint32Array;
  attrs: Uint32Array;
  smap: Uint32Array;
  issues: Uint32Array;
  strings: Uint8Array;
  contentsFlags: number;
  rustInline: number;
  tsInline: number;
}

export interface NativeBatchExports {
  native_version(): number;
  native_get_threads(): number;
  native_set_threads(threads: number): number;
  prs_parse_chapters_batch(
    chapters: readonly string[],
    optionsFlags: number | Uint32Array,
    threads?: number,
  ): (NativeParsedChapter | null)[];
  cl_separate_rgba_parallel(
    lut: Float32Array,
    size: number,
    rgba: Uint8Array | Uint8ClampedArray,
    flattenAlpha: boolean,
    threads?: number,
  ): { cmyk: Uint8Array; alpha?: Uint8Array };
  cl_proof_rgba_parallel(
    lut: Float32Array,
    size: number,
    rgba: Uint8Array | Uint8ClampedArray,
    threads?: number,
  ): Uint8Array;
  meas_gf_scan_batch(
    coverages: readonly Uint32Array[],
    texts: readonly Uint16Array[],
    slotCovIds: Uint32Array,
    threads?: number,
  ): Uint32Array[];
  shp_measure_words_parallel(
    fontId: number,
    textU16: Uint16Array,
    rangesU32: Uint32Array,
    dir: number,
    scriptTag: number,
    langId: number,
    featId: number,
    threads?: number,
  ): Int32Array;
}

interface HostProcess {
  platform?: string;
  arch?: string;
  execPath?: string;
  cwd?: () => string;
  env?: Record<string, string | undefined>;
  dlopen?: (mod: { exports: Record<string, unknown> }, filename: string) => void;
  getBuiltinModule?: (id: string) => unknown;
}

interface FsBuiltin {
  existsSync(path: string): boolean;
}

interface PathBuiltin {
  dirname(p: string): string;
  join(...parts: string[]): string;
  resolve(...parts: string[]): string;
}

interface UrlBuiltin {
  fileURLToPath(url: string): string;
}

function hostProcess(): HostProcess | null {
  const g = globalThis as { Deno?: unknown; process?: HostProcess };
  if (g.Deno !== undefined) return null;
  const p = g.process;
  if (!p || typeof p.getBuiltinModule !== 'function' || typeof p.dlopen !== 'function') return null;
  return p;
}

/** Reads `POSTEXT_ENGINE` from the host environment (`'wasm'`, `'native'`, or `'auto'`). */
export function envEnginePreference(): EnginePreference {
  const g = globalThis as { process?: { env?: Record<string, string | undefined> } };
  const raw = g.process?.env?.POSTEXT_ENGINE?.trim().toLowerCase();
  if (raw === 'wasm') return 'wasm';
  if (raw === 'native') return 'native';
  return 'auto';
}

/** Reads `POSTEXT_THREADS` from the host environment, or `0` when unset/invalid. */
export function envThreadCount(): number {
  const g = globalThis as { process?: { env?: Record<string, string | undefined> } };
  const raw = g.process?.env?.POSTEXT_THREADS?.trim();
  if (!raw) return 0;
  const n = Number(raw);
  return Number.isInteger(n) && n >= 1 ? Math.min(n, 64) : 0;
}

function candidatePaths(proc: HostProcess, path: PathBuiltin, url: UrlBuiltin): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  const add = (p: string | undefined): void => {
    if (!p) return;
    const resolved = path.resolve(p);
    if (!seen.has(resolved)) {
      seen.add(resolved);
      out.push(resolved);
    }
  };

  const explicit = proc.env?.POSTEXT_NATIVE_PATH?.trim();
  if (explicit) add(explicit);

  const platform = proc.platform;
  const arch = proc.arch;
  if (!platform || !arch) return out;
  const fileName = `postext_native.${platform}-${arch}.node`;

  if (proc.execPath) {
    add(path.join(path.dirname(proc.execPath), fileName));
  }

  try {
    const metaUrl = import.meta.url;
    if (typeof metaUrl === 'string' && metaUrl.startsWith('file:')) {
      let dir = path.dirname(url.fileURLToPath(metaUrl));
      for (let i = 0; i < 7; i++) {
        add(path.join(dir, 'rust', 'native', fileName));
        const parent = path.dirname(dir);
        if (parent === dir) break;
        dir = parent;
      }
    }
  } catch {
    // Ignore non-file URLs (bundled / virtual modules).
  }

  try {
    if (typeof proc.cwd === 'function') {
      let dir = proc.cwd();
      for (let i = 0; i < 5; i++) {
        add(path.join(dir, 'rust', 'native', fileName));
        const parent = path.dirname(dir);
        if (parent === dir) break;
        dir = parent;
      }
    }
  } catch {
    // Ignore restricted cwd access.
  }

  return out;
}

function isValidAddon(exp: Record<string, unknown>): boolean {
  const mem = exp.memory as { buffer?: unknown } | undefined;
  return (
    typeof exp.native_version === 'function'
    && typeof exp.lb_new === 'function'
    && typeof exp.meas_rp_measure === 'function'
    && typeof exp.prs_parse_chapter === 'function'
    && typeof exp.layout_paginate_flow === 'function'
    && mem !== undefined
    && mem.buffer instanceof ArrayBuffer
  );
}

/**
 * Attempts to synchronously load the native N-API engine addon as a
 * `WebAssembly.Instance`-compatible `{ exports }` object.
 * Returns `null` silently whenever unavailable.
 */
export function tryLoadNativeEngine(): WebAssembly.Instance | null {
  const proc = hostProcess();
  if (!proc) return null;
  try {
    const fs = proc.getBuiltinModule!('fs') as FsBuiltin | undefined;
    const path = proc.getBuiltinModule!('path') as PathBuiltin | undefined;
    const url = proc.getBuiltinModule!('url') as UrlBuiltin | undefined;
    if (!fs || !path || !url) return null;

    for (const candidate of candidatePaths(proc, path, url)) {
      if (!fs.existsSync(candidate)) continue;
      try {
        const mod: { exports: Record<string, unknown> } = { exports: {} };
        proc.dlopen!(mod, candidate);
        if (!isValidAddon(mod.exports)) continue;
        const threads = envThreadCount();
        if (threads > 0 && typeof mod.exports.native_set_threads === 'function') {
          (mod.exports.native_set_threads as (n: number) => number)(threads);
        }
        return { exports: mod.exports as WebAssembly.Exports };
      } catch {
        // Corrupt or ABI-mismatched binary: continue probing / fall back to WASM.
      }
    }
  } catch {
    // Never fail startup when probing for the optional native accelerator.
  }
  return null;
}

/** Extracts the Rayon batch exports from an active native engine instance, or `null` for WASM. */
export function asNativeBatchExports(inst: WebAssembly.Instance | null): NativeBatchExports | null {
  if (!inst) return null;
  const exp = inst.exports as unknown as Partial<NativeBatchExports>;
  return typeof exp.prs_parse_chapters_batch === 'function' ? (exp as NativeBatchExports) : null;
}
