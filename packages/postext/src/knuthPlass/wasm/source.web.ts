// Keep the URL beside the distributed asset so bundlers can copy it.
// The synchronous API can read an installed file without importing node:fs
// in the browser. Workers and pages load the same module asynchronously.
import { inflateRaw } from '../../util/inflateRaw.js';

function locationOfEngine(): URL {
  return new URL('./postext.wasm', import.meta.url);
}

// The JSR staging step compresses this one asset. npm and the normal web
// build keep it streamable as application/wasm.
function unpack(url: URL, bytes: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer> {
  return url.pathname.endsWith('.deflate') ? inflateRaw(bytes, 32 * 1024 * 1024) : bytes;
}

function localBytes(url: URL): Uint8Array<ArrayBuffer> | undefined {
  if (url.protocol !== 'file:') return undefined;
  const host = globalThis as {
    process?: { getBuiltinModule?: (id: string) => unknown };
    Deno?: { readFileSync(path: URL): Uint8Array<ArrayBuffer> };
  };
  if (host.Deno?.readFileSync) return host.Deno.readFileSync(url);
  const fs = host.process?.getBuiltinModule?.('node:fs') as { readFileSync(file: URL): Uint8Array<ArrayBuffer> } | undefined;
  return fs?.readFileSync(url);
}

export async function compile(): Promise<WebAssembly.Module> {
  return compileAsset(locationOfEngine());
}

// Keep the URL beside the asset. The session caches the link per instance.
export function compileWriters(): Promise<WebAssembly.Module> {
  return compileAsset(new URL('./postext-writers.wasm', import.meta.url));
}

async function compileAsset(url: URL): Promise<WebAssembly.Module> {
  const bytes = localBytes(url);
  if (bytes) return WebAssembly.compile(unpack(url, bytes));
  return compileRemote(url);
}

async function download(url: URL): Promise<Response> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`postext: HTTP ${response.status} loading ${url}`);
  return response;
}

export async function compileRemote(url: URL): Promise<WebAssembly.Module> {
  let response = await download(url);
  if (!url.pathname.endsWith('.deflate') && WebAssembly.compileStreaming && response.headers.get('content-type')?.split(';')[0]?.trim() === 'application/wasm') {
    try {
      return await WebAssembly.compileStreaming(response);
    } catch (error) {
      // Some browser workers lose the body of a streaming response. It
      // has been consumed, so get a fresh one and buffer it once. Invalid
      // modules are deterministic failures, never worth a second download.
      if (!(error instanceof TypeError)) throw error;
      response = await download(url);
    }
  }
  return WebAssembly.compile(unpack(url, new Uint8Array(await response.arrayBuffer())));
}

export function compileSync(): WebAssembly.Module | undefined {
  const bytes = localBytes(locationOfEngine());
  return bytes ? new WebAssembly.Module(unpack(locationOfEngine(), bytes)) : undefined;
}
