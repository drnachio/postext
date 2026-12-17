// Put HarfBuzz's subsetter binary in dist, beside dist/shaping/fontInstance.js
// (#2015). OpenType text shaping itself lives inside the unified Rust
// `postext-wasm` module (`rust/crates/shaping`, #2405), so `harfbuzz.wasm` is
// no longer shipped.
import { copyFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
mkdirSync(new URL('../dist/shaping/', import.meta.url), { recursive: true });
copyFileSync(
  require.resolve('harfbuzzjs/dist/harfbuzz-subset.wasm'),
  new URL('../dist/shaping/harfbuzz-subset.wasm', import.meta.url),
);
