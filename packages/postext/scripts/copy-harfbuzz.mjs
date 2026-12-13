// Put HarfBuzz's WebAssembly binaries in dist, beside dist/shaping/harfbuzz.js,
// which loads it from `new URL('./harfbuzz.wasm', import.meta.url)`: Node
// reads it there, a bundler emits it as an asset, and a CDN that serves
// the package's files (jsDelivr, unpkg) serves it from there.
import { copyFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const source = require.resolve('harfbuzzjs/dist/harfbuzz.wasm');
const target = new URL('../dist/shaping/harfbuzz.wasm', import.meta.url);
mkdirSync(new URL('../dist/shaping/', import.meta.url), { recursive: true });
copyFileSync(source, target);
// The subsetter writes a variable font's static instances (#2015,
// `shaping/fontInstance.js`).
copyFileSync(require.resolve('harfbuzzjs/dist/harfbuzz-subset.wasm'), new URL('../dist/shaping/harfbuzz-subset.wasm', import.meta.url));
