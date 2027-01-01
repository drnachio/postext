// Run the same assertions against the built public entry, including
// the real WASM module. The private page-id predicate and input fixtures
// stay in the checkout. The tests in the default project run on source.
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [{
    name: 'packaged-publishing', enforce: 'pre',
    resolveId(source, importer) {
      const from = importer?.replaceAll('\\', '/');
      if (from?.includes('/src/__tests__/math/')) {
        if ([
          '../../math/index.js', '../../math/engine.js', '../../math/mathml.js', '../../math/macros.js',
          '../../math/mathmlInput/index.js', '../../math/access.js', '../../measure/index.js', '../../pipeline/index.js',
          '../../paint/displayList/index.js', '../../math/speech.js',
          '../../pipeline/build.js', '../../html-backend/render.js', '../../html-backend/html-backend.js',
          '../../parse/index.js', '../../defaults/index.js',
        ].includes(source)) return fileURLToPath(new URL('./dist/index.js', import.meta.url));
        if (source === '../../jats/document.js') return fileURLToPath(new URL('./dist/jats/index.js', import.meta.url));
        if (source === '../../braille/document.js') return fileURLToPath(new URL('./dist/braille/index.js', import.meta.url));
        if (source === '../../word/semantic/index.js' || source === '../../word/roundtrip/index.js')
          return fileURLToPath(new URL('./dist/word/index.js', import.meta.url));
      }
      if (from?.endsWith('/src/word/omml.test.ts') && source === './ommlWrite/index.js')
        return fileURLToPath(new URL('./dist/word/index.js', import.meta.url));
      if (from?.includes('/src/__tests__/diagrams/') && [
        '../../diagrams/parse.js', '../../diagrams/mermaid/index.js',
        '../../diagrams/render.js', '../../pipeline/resources/diagramStandalone.js', '../../pipeline/index.js',
      ].includes(source))
        return fileURLToPath(new URL('./dist/index.js', import.meta.url));
      if (from?.includes('/src/__tests__/music/') && [
        '../../music/index.js', '../../parse/index.js', '../../pipeline/index.js', '../../html-backend/html-backend.js',
      ].includes(source))
        return fileURLToPath(new URL('./dist/index.js', import.meta.url));
      // These cases use a stub in which a letter is exactly seven pixels
      // wide to prepare a particular VDT for the formatted writer.
      if (from?.endsWith('/word/formatted/formatted.test-helper.ts') && source === '../../pipeline/index.js')
        return fileURLToPath(new URL('./src/pipeline/index.ts', import.meta.url));
      // Resolve the public import and export sides. The checkout still
      // supplies private test helpers and the original fixture data.
      if (from?.endsWith('/src/word/roundtrip/index.ts')
        && (source === './apply.js' || source === './reading/rebuild.js'
          || source === './reading/detect.js' || source === '../docxRead/parts.js'))
        return fileURLToPath(new URL('./dist/word/index.js', import.meta.url));
      if (from?.includes('/src/word/') && (/^(?:\.\.\/)+semantic\/index\.js$/.test(source)
          || (from.endsWith('/word/semantic/fixtures/harness.ts') && source === '../index.js')))
        return fileURLToPath(new URL('./dist/word/index.js', import.meta.url));
      if (/^\.\.\/\.\.\/pipeline\/(?:build|index)\.js$/.test(source))
        return fileURLToPath(new URL('./src/pipeline/build.native.ts', import.meta.url));
      if (from?.includes('/src/jats/__tests__/') &&
          ['../document.js', '../bits/document.js', '../index.js'].includes(source))
        return fileURLToPath(new URL('./dist/jats/index.js', import.meta.url));
    },
  }],
  resolve: {
    alias: [{
      find: /^(?:\.\.\/){2,3}citations\/registry\.js$/,
      replacement: fileURLToPath(new URL('./dist/index.js', import.meta.url)),
    }, {
      find: /^(?:\.\.\/)+braille\/index\.js$/,
      replacement: fileURLToPath(new URL('./dist/braille/index.js', import.meta.url)),
    }, {
      find: /^(?:\.\.\/)+hyphenation\/hyphenate\.js$/,
      replacement: fileURLToPath(new URL('./src/hyphenation/hyphenate.native.ts', import.meta.url)),
    }, {
      find: /^(?:\.\.\/){2,3}bundle\/index\.js$/,
      replacement: fileURLToPath(new URL('./dist/bundle/index.js', import.meta.url)),
    }, {
      find: /^(?:\.\.\/){3}(?:pipeline\/build|index|measure\/index|composed\/sourceMap)\.js$/,
      replacement: fileURLToPath(new URL('./dist/index.js', import.meta.url)),
    }],
  },
  test: {
    environment: 'node',
    env: { POSTEXT_TEST_PACKAGE: '1' },
    include: [
      'src/__tests__/composed/reflow/crossChapter*.test.ts',
      'src/__tests__/bundle/parallelBundle.test.ts',
      'scripts/packaged-*.test.ts',
      'src/__tests__/math/{cyrillicGlyphs,displayMathFlow,mathAccess,mathRules,mathSize,mathEncloseStrokes,mathmlOutputs,snippetMath,math,mathSizeMigration,mathmlInput,formulaCanvas}.test.ts',
      'src/word/omml.test.ts',
      'src/__tests__/hyphenation/*.test.ts',
      'src/__tests__/music/*.test.ts',
      'src/__tests__/diagrams/*.test.ts',
      'src/__tests__/braille/*.test.ts',
      'src/jats/__tests__/*.test.ts',
      'src/word/{integration,roundtrip,anchors,semantic}/**/*.test.ts',
    ],
    setupFiles: ['scripts/packaged-cells.mjs'],
    testTimeout: 30_000,
  },
});
