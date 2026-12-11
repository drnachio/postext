// Where HarfBuzz's binary is loaded from (split out of harfbuzz.ts):
// beside this module, where the build copies it and a bundler emits it,
// then the harfbuzzjs release on two CDNs.

import { HARFBUZZ_VERSION, instantiateHarfBuzz, type HarfBuzz, type HarfBuzzWasmSource } from './harfbuzz.js';

/** The literal, so a bundler emits the binary beside the chunk. */
function besideThisModule(): URL {
  return new URL('./harfbuzz.wasm', import.meta.url);
}

/** Whether `bytes` start as a WebAssembly module (`\0asm`): a server that
 *  answers a missing file with a page must not reach `instantiate`. */
function isWasm(bytes: Uint8Array): boolean {
  return bytes.length > 8 && bytes[0] === 0 && bytes[1] === 0x61 && bytes[2] === 0x73 && bytes[3] === 0x6d;
}

/** Read a `file:` URL. `node:fs` is named through a variable, so a
 *  bundler or a CDN leaves it alone, and only a host that runs from files
 *  (Node, Deno, Bun) ever imports it. */
async function readFileUrl(url: URL): Promise<Uint8Array> {
  const fsModule = 'node:fs/promises';
  const fs = (await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ fsModule)) as {
    readFile(path: URL): Promise<Uint8Array>;
  };
  return new Uint8Array(await fs.readFile(url));
}

async function fetchBytes(url: URL): Promise<Uint8Array> {
  if (url.protocol === 'file:') return readFileUrl(url);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

/** What a relative `source` resolves against: the page's (or worker's)
 *  location, as a `fetch` would; this module's URL where there is none. */
export function sourceBase(): string {
  return (globalThis as { location?: { href?: string } }).location?.href ?? import.meta.url;
}

/** The places the binary is looked for when the caller gave none. */
function defaultLocations(): URL[] {
  const beside = besideThisModule();
  if (beside.protocol === 'file:') {
    // From `src` (tests) or a `dist` built without the copy: the package
    // this binding is written against. Resolved against `beside`, not
    // `import.meta.url`, so no bundler takes it for an asset to emit.
    return [beside, new URL('../../node_modules/harfbuzzjs/dist/harfbuzz.wasm', beside)];
  }
  return [
    beside,
    new URL(`https://cdn.jsdelivr.net/npm/harfbuzzjs@${HARFBUZZ_VERSION}/dist/harfbuzz.wasm`),
    new URL(`https://esm.sh/harfbuzzjs@${HARFBUZZ_VERSION}/dist/harfbuzz.wasm`),
  ];
}

/**
 * Load HarfBuzz from `source`, or from the default locations in turn.
 * Rejects with every place tried and why it failed.
 */
export async function loadHarfBuzz(source?: HarfBuzzWasmSource): Promise<HarfBuzz> {
  if (source !== undefined && typeof source !== 'string' && !(source instanceof URL)) {
    const bytes = ArrayBuffer.isView(source)
      ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength)
      : new Uint8Array(source);
    return instantiateHarfBuzz(bytes as Uint8Array<ArrayBuffer>);
  }
  const locations = source !== undefined ? [new URL(source, sourceBase())] : defaultLocations();
  const failures: string[] = [];
  for (const url of locations) {
    let bytes: Uint8Array;
    try {
      bytes = await fetchBytes(url);
    } catch (err) {
      failures.push(`${url.href}: ${err instanceof Error ? err.message : String(err)}`);
      continue;
    }
    if (!isWasm(bytes)) {
      failures.push(`${url.href}: not a WebAssembly file`);
      continue;
    }
    return instantiateHarfBuzz(bytes as Uint8Array<ArrayBuffer>);
  }
  throw new Error(failures.join('; '));
}
