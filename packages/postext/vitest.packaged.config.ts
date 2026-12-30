// Run the same assertions against the built public entry, including
// the real WASM module. The private page-id predicate and input fixtures
// stay in the checkout. The tests in the default project run on source.
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: {
    alias: [{
      find: /^(?:\.\.\/)+hyphenation\/hyphenate\.js$/,
      replacement: fileURLToPath(new URL('./src/hyphenation/hyphenate.native.ts', import.meta.url)),
    }, {
      find: '../session/language.js',
      replacement: fileURLToPath(new URL('./scripts/packaged-language.mjs', import.meta.url)),
    }, {
      find: /^(?:\.\.\/){2,3}(?:pipeline\/build|bundle\/index|index|measure\/index|composed\/sourceMap)\.js$/,
      replacement: fileURLToPath(new URL('./dist/index.js', import.meta.url)),
    }],
  },
  test: {
    environment: 'node',
    include: [
      'src/__tests__/composed/reflow/crossChapter*.test.ts',
      'src/__tests__/bundle/parallelBundle.test.ts',
      'scripts/packaged-*.test.ts',
      'src/__tests__/hyphenation/*.test.ts',
    ],
    setupFiles: ['scripts/packaged-cells.mjs'],
    testTimeout: 30_000,
  },
});
