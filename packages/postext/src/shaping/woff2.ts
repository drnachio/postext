import { ensureWasmInstance } from '../knuthPlass/wasm/engine.js';

interface Woff2Exports {
  memory: WebAssembly.Memory;
  woff2_in_buf(len: number): number;
  woff2_decompress(len: number): number;
  woff2_out_ptr(): number;
  woff2_clear(): void;
}

function isWoff2Exports(exports: WebAssembly.Exports): exports is WebAssembly.Exports & Woff2Exports {
  return typeof (exports as Partial<Woff2Exports>).woff2_decompress === 'function';
}

let queue: Promise<unknown> = Promise.resolve();

/**
 * Decompress a WOFF2 (RFC 8844) binary to raw TTF/OTF bytes using the pure-Rust
 * decoder (`wuff` + `brotli-decompressor`) embedded in `postext-wasm` (#2406).
 *
 * Calls are serialized and the output is copied out of WASM linear memory so
 * concurrent invocations never clobber the shared staging buffers.
 */
export async function decompressWoff2(input: Uint8Array): Promise<Uint8Array> {
  const run = async (): Promise<Uint8Array> => {
    const inst = await ensureWasmInstance();
    if (!isWoff2Exports(inst.exports)) {
      throw new Error('WOFF2 decoder: postext-wasm is missing woff2 exports');
    }
    const exp = inst.exports;
    const len = input.byteLength;
    const inPtr = exp.woff2_in_buf(len);
    new Uint8Array(exp.memory.buffer, inPtr, len).set(input);
    const outLen = exp.woff2_decompress(len);
    if (outLen === 0) {
      exp.woff2_clear();
      throw new Error('WOFF2 decoder: decompression failed');
    }
    const outPtr = exp.woff2_out_ptr();
    const copy = new Uint8Array(outLen);
    copy.set(new Uint8Array(exp.memory.buffer, outPtr, outLen));
    exp.woff2_clear();
    return copy;
  };
  const next = queue.then(run, run);
  queue = next.catch(() => undefined);
  return next;
}
