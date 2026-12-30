// The reference build uses the small kernel module. The package builder
// replaces this entry with source.web, which has no embedded second module.
import { inflateRaw } from '../../util/inflateRaw.js';
import { LINEBREAK_WASM_BASE64 } from './bytes.generated.js';

let cached: Uint8Array<ArrayBuffer> | undefined;

function bytes(): Uint8Array<ArrayBuffer> {
  if (cached) return cached;
  const text = atob(LINEBREAK_WASM_BASE64);
  const compressed = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) compressed[i] = text.charCodeAt(i);
  return cached = inflateRaw(compressed);
}

export async function compile(): Promise<WebAssembly.Module> {
  try {
    return await WebAssembly.compile(bytes());
  } finally {
    cached = undefined;
  }
}

export function compileSync(): WebAssembly.Module | undefined {
  const module = new WebAssembly.Module(bytes());
  cached = undefined;
  return module;
}

/** Source-only kernel builds have no packaged writer module. */
export async function compileWriters(): Promise<WebAssembly.Module> {
  throw new Error('this checkout does not contain packaged writers');
}
