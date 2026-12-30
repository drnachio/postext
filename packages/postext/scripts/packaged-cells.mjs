// Match StubCtx at the 10.5pt, 300dpi measure of the article frames.
// The suites compose books at module load, before any beforeAll hook.
import { readFileSync } from 'node:fs';
import { afterAll, expect, vi } from 'vitest';
// The public entry and the private measurement tests both use the same
// release WASM file. Only replace the checkout's embedded byte loader.
vi.mock('../src/knuthPlass/wasm/source.js', async () => {
  const { readFileSync } = await import('node:fs');
  const wasm = new URL('../dist/knuthPlass/wasm/postext.wasm', import.meta.url);
  const compiled = await WebAssembly.compile(readFileSync(wasm));
  return { compile: async () => compiled, compileSync: () => compiled };
});

// Register the advances of the same stub for the other suites. A body
// at 8pt has a different pixel size at 72, 96 and 300 dpi.
const path = expect.getState().testPath ?? '';
const { noteMeasuredFace, forgetMeasuredFaces } = path.includes('/hyphenation/')
  ? await import('../src/shaping/fontFileMeasure.js')
  : await import('../dist/shaping/index.js');
const story = path.includes('crossChapter');
const wide = /(?:compoundBreaks|hardHyphenBreaks)\.test/.test(path);
const printer = /(?:hyphenationLimits|hyphenationLocale|hyphenRules|raggedHyphenation)\.test/.test(path);
const browser = /(?:compoundBreaks|exceptionsByLanguageBook|hyphenAcrossColumns|hyphenationRules|passageLanguage|softHyphenEdges)\.test/.test(path);
const regular = story ? 160 : printer ? 875 : browser ? 672 : 210;
const bold = wide ? (browser ? 768 : 240) : regular;
for (const [weight, advance] of [[400, regular], [700, bold]]) {
  const file = new URL(`../src/__tests__/fixtures/measurement/Unit${advance}.ttf`, import.meta.url);
  const bytes = readFileSync(file);
  for (const style of ['normal', 'italic']) {
    if (!noteMeasuredFace('EB Garamond', weight, style, bytes)) throw new Error(`Invalid face ${advance}`);
  }
}
afterAll(() => forgetMeasuredFaces(['EB Garamond']));
