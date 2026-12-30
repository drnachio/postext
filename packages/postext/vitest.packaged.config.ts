// Run the same assertions against the built public entry, including
// the real WASM module. The private page-id predicate and input fixtures
// stay in the checkout. The tests in the default project run on source.
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [{
    name: 'packaged-jats', enforce: 'pre',
    resolveId(source, importer) {
      if (importer?.replaceAll('\\', '/').includes('/src/jats/__tests__/') &&
          ['../document.js', '../bits/document.js', '../index.js'].includes(source))
        return fileURLToPath(new URL('./dist/jats/index.js', import.meta.url));
    },
  }],
  resolve: {
    alias: [{
      find: /^\.\.\/\.\.\/citations\/registry\.js$/,
      replacement: fileURLToPath(new URL('./dist/index.js', import.meta.url)),
    }, {
      find: /^(?:\.\.\/)+braille\/index\.js$/,
      replacement: fileURLToPath(new URL('./dist/braille/index.js', import.meta.url)),
    }, {
      find: /^(?:\.\.\/)+hyphenation\/hyphenate\.js$/,
      replacement: fileURLToPath(new URL('./src/hyphenation/hyphenate.native.ts', import.meta.url)),
    }, {
      // These tests call the private rule getters and the public build
      // together. Load both adapters in the same JS module graph.
      find: /^\.\.\/\.\.\/pipeline\/(?:build|index)\.js$/,
      replacement: fileURLToPath(new URL('./src/pipeline/build.native.ts', import.meta.url)),
    }, {
      find: /^(?:(?:\.\.\/){3}(?:pipeline\/build|bundle\/index|index|measure\/index|composed\/sourceMap)|(?:\.\.\/){2}bundle\/index)\.js$/,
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
      'src/__tests__/braille/*.test.ts',
      'src/jats/__tests__/*.test.ts',
    ],
    setupFiles: ['scripts/packaged-cells.mjs'],
    testTimeout: 30_000,
  },
});
