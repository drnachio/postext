// Measure a scalar call, a glyph-vector round trip and a real project open.
// Pass a path to measure another public archive.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const shaping = await load('postext/shaping');
const {openBundle} = await load('postext/bundle');
const bytes = readFileSync(new URL('../../packages/postext-cli/fonts/EBGaramond-400.ttf', import.meta.url));
const bundle = readFileSync(process.argv[2] ?? new URL('../../docs/examples/open-bundle/lantern.postext', import.meta.url));
const backend = p.activeEngineKind();
assert.equal(backend, process.env.POSTEXT_ENGINE);
const shaper = shaping.instantiateHarfBuzzSync();
const font = shaper.openFont(bytes, bytes);
const calls = 10000;
const shapes = 100;
const text = 'Office, AV, fiction.';
const samples = {coverage: [], shape: [], open: []};
let check = 0;
const start = () => performance.now();
const elapsed = (t, count = 1) => +((performance.now() - t) / count).toFixed(9);
const glyphs = shaper.shape(font, text, {direction: 'ltr'});
for (let r = 0; r < 101; ++r) {
  let t = start();
  for (let i = 0; i < calls; i++) check += +shaper.hasGlyph(font, 65 + i % 26);
  samples.coverage.push(elapsed(t, calls));
  t = start();
  for (let i = 0; i < shapes; i++) check += shaper.shape(font, text, {direction: 'ltr'}).length;
  samples.shape.push(elapsed(t, shapes));
  t = start();
  const project = await openBundle(bundle);
  samples.open.push(elapsed(t));
  assert(project.chapters.length > 0);
}
assert.equal(check, 101 * (calls + shapes * glyphs.length));
console.log(JSON.stringify({version:p.POSTEXT_VERSION, runtime:process.version, backend, calls, shapes,
  text, glyphs, bundleBytes:bundle.length, samples}));
