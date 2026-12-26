// Writes the module of the crate postext-verovio from the `verovio` package
// that the JavaScript engine uses, with its Humdrum reader (#2765):
//
//   node rust/scripts/build-verovio.mjs
//
// The module is taken as the package hands it to WebAssembly. wasm-opt
// (binaryen, on PATH) removes its C++ exceptions, which the interpreter
// lacks, so a throw stops the call. Then Brotli compresses it.

import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { brotliCompressSync, constants } from 'node:zlib';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const dist = join(realpathSync(join(root, 'packages/postext/node_modules/verovio')), 'dist');
const out = join(root, 'packages/postext-verovio/src');

// The names that `host.rs` calls. Emscripten gives them again in each build.
const glue = readFileSync(join(dist, 'verovio-module-hum.mjs'), 'utf8');
const host = readFileSync(join(root, 'packages/postext-rust/src/music/host.rs'), 'utf8');
const names = {
  TOOLKIT: '_vrvToolkit_constructor', OPTIONS: '_vrvToolkit_setOptions', LOAD: '_vrvToolkit_loadData',
  PAGES: '_vrvToolkit_getPageCount', SVG: '_vrvToolkit_renderToSVG', MEI: '_vrvToolkit_getMEI',
  LOG: '_vrvToolkit_getLog', ALLOCATE: '_malloc', FREE: '_free',
};
for (const [own, theirs] of Object.entries(names)) {
  const name = glue.match(new RegExp(`Module\\["${theirs}"\\]=wasmExports\\["(\\w+)"\\]`))?.[1];
  if (!host.includes(`const ${own}: &str = "${name}";`)) throw new Error(`host.rs: ${own} is "${name}" in this build. Check the imports too.`);
}

let bytes;
const instantiate = WebAssembly.instantiate;
WebAssembly.instantiate = (source, imports) => {
  bytes = Buffer.from(new Uint8Array(source.buffer ?? source, source.byteOffset ?? 0, source.byteLength));
  return instantiate.call(WebAssembly, source, imports);
};
await (await import(pathToFileURL(join(dist, 'verovio-module-hum.mjs')).href)).default();
WebAssembly.instantiate = instantiate;

const folder = mkdtempSync(join(tmpdir(), 'verovio-'));
try {
  const [raw, plain] = ['raw.wasm', 'plain.wasm'].map((name) => join(folder, name));
  writeFileSync(raw, bytes);
  const features = [
    'exception-handling', 'bulk-memory', 'bulk-memory-opt', 'sign-ext', 'mutable-globals',
    'nontrapping-float-to-int', 'reference-types', 'multivalue',
  ];
  execFileSync('wasm-opt', [raw, ...features.map((f) => `--enable-${f}`), '--strip-eh', '-o', plain], { stdio: 'inherit' });
  const wasm = readFileSync(plain);
  const { BROTLI_PARAM_QUALITY, BROTLI_PARAM_LGWIN, BROTLI_PARAM_SIZE_HINT } = constants;
  const params = { [BROTLI_PARAM_QUALITY]: 11, [BROTLI_PARAM_LGWIN]: 24, [BROTLI_PARAM_SIZE_HINT]: wasm.length };
  const small = brotliCompressSync(wasm, { params });
  writeFileSync(join(out, 'verovio.wasm.br'), small);
  console.log(`verovio.wasm.br: ${wasm.length} bytes -> ${small.length}`);
} finally {
  rmSync(folder, { recursive: true });
}
