// Compare a real installation, a checkout control and the published package
// in separate Node processes. Keep source order so shared label state shows up.
// node rust/migration/public-formulas.mjs PACKAGE INPUT.ndjson [OUTPUT.ndjson]
import assert from 'node:assert/strict';
import { closeSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [pkg, input, output] = process.argv.slice(2);
if (!input) throw new Error('Expected the package directory, an input file and optionally an output path');
const rows = readFileSync(input, 'utf8').trimEnd().split('\n').map(line => JSON.parse(line));
const entry = path => import(pathToFileURL(resolve(pkg, 'dist', path)));
const begin = performance.now();
const api = await entry('index.js');
const word = await entry('word/index.js');
const start = performance.now();
await api.initMathEngine();
const math = performance.now();
await word.initTexToOmml();
const loaded = performance.now();
const file = output && openSync(output, 'wx');
const samples = { mathml: [], omml: [], drawing: [], cached: [] };
let paths = 0;
for (const { tex, display = false, em = 16, lineBoxPx = 20, containerWidthPx = 480 } of rows) {
  const options = { lineBoxPx, containerWidthPx };
  const t = performance.now();
  const xml = api.texToMathML(tex, display);
  const a = performance.now();
  const omml = word.texToOmml(tex, display, { size: 22 });
  const b = performance.now();
  const drawing = api.renderMath(tex, display, em, options);
  const c = performance.now();
  const cached = api.renderMath(tex, display, em, options);
  const end = performance.now();
  samples.mathml.push(a - t);
  samples.omml.push(b - a);
  samples.drawing.push(c - b);
  samples.cached.push(end - c);
  assert.ok(xml);
  assert.equal(cached, drawing);
  paths += drawing.paths.length;
  if (file !== undefined) {
    const inherited = word.texToOmml(tex, display);
    const styled = word.texToOmml(tex, display, { font: 'Sample & A "X"', size: 28 });
    writeFileSync(file, JSON.stringify({
      tex, display, em, lineBoxPx, containerWidthPx, xml, omml, inherited, styled, drawing,
    }) + '\n');
  }
}
if (file !== undefined) closeSync(file);
function percentiles(values) {
  values.sort((a, b) => a - b);
  return [0.50, 0.95, 0.99].map(q => Number((values[Math.ceil(q * values.length) - 1] * 1000).toFixed(2)));
}
console.log(JSON.stringify({
  version: api.POSTEXT_VERSION, node: process.version, rows: rows.length, paths, capture: !!output,
  importsMs: start - begin, readyMs: loaded - begin,
  mathInitMs: math - start, wordInitMs: loaded - math, peakKiB: process.resourceUsage().maxRSS,
  microseconds: Object.fromEntries(Object.entries(samples).map(([k, v]) => [k, percentiles(v)])),
}));
