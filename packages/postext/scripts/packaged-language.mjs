// Feed the original source-level tests the package's Rust module and
// session bindings. They also call private measurement and cache APIs.
import { readFileSync } from 'node:fs';
import { afterAll } from 'vitest';
import { SessionLibrary } from '../dist/session/index.js';

const wasm = new URL('../dist/knuthPlass/wasm/postext.wasm', import.meta.url);
const { instance } = await WebAssembly.instantiate(readFileSync(wasm));
const session = new SessionLibrary(instance.exports).session();
afterAll(() => session.close());

export function readyLanguageSession() {
  return session;
}
