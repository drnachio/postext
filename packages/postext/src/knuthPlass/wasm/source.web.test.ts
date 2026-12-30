import { afterEach, expect, it, vi } from 'vitest';
import { compileRemote } from './source.web.js';

const url = new URL('https://example.invalid/postext.wasm');
const header = [0, 97, 115, 109, 1, 0, 0, 0];
const response = () => new Response(Uint8Array.from(header), { headers: { 'Content-Type': 'application/wasm' } });

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('buffers a fresh response once if the browser aborts a streaming body', async () => {
  const fetch = vi.fn(response);
  vi.stubGlobal('fetch', fetch);
  const stream = vi.spyOn(WebAssembly, 'compileStreaming').mockRejectedValue(new TypeError('Response body loading was aborted'));
  expect(await compileRemote(url)).toBeInstanceOf(WebAssembly.Module);
  expect(stream).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledTimes(2);
});

it('accepts a static host serving binary files without a WASM content type', async () => {
  const fetch = vi.fn(() => new Response(Uint8Array.from(header)));
  vi.stubGlobal('fetch', fetch);
  const stream = vi.spyOn(WebAssembly, 'compileStreaming');
  expect(await compileRemote(url)).toBeInstanceOf(WebAssembly.Module);
  expect(stream).not.toHaveBeenCalled();
  expect(fetch).toHaveBeenCalledTimes(1);
});

it('preserves compilation errors and HTTP failures without another download', async () => {
  const fetch = vi.fn(response).mockReturnValueOnce(new Response(null, { status: 404 }));
  vi.stubGlobal('fetch', fetch);
  const error = new WebAssembly.CompileError('invalid module');
  vi.spyOn(WebAssembly, 'compileStreaming').mockRejectedValue(error);
  await expect(compileRemote(url)).rejects.toThrow('HTTP 404');
  await expect(compileRemote(url)).rejects.toBe(error);
  expect(fetch).toHaveBeenCalledTimes(2);
});
