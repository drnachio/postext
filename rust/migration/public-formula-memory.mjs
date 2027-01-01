// Run with --expose-gc. Keep only the public caches alive between sizes.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const [pkg, ...inputs] = process.argv.slice(2);
if (!inputs.length || !globalThis.gc) throw Error('Expected --expose-gc and PACKAGE CORPUS [SCALES]');
const api = await import(pathToFileURL(resolve(pkg, 'dist/index.js')));
await api.initMathEngine();
const batches = inputs.map(f => readFileSync(f, 'utf8').trimEnd().split('\n').map(s => JSON.parse(s)));

function bytes() {
  globalThis.gc();
  globalThis.gc();
  const { heapUsed, rss } = process.memoryUsage();
  return { heapUsed, rss };
}
function inspect(rows) {
  let paths = 0, svg = 0, markup = 0;
  for (const { tex, display = false, em = 16, lineBoxPx = 20, containerWidthPx = 480 } of rows) {
    const xml = api.mathMLOf(tex, display);
    const drawing = api.renderMath(tex, display, em, { lineBoxPx, containerWidthPx });
    assert.ok(xml);
    paths += drawing.paths.length;
    markup += xml.mathml.length;
    svg += drawing.svg.length;
  }
  return { rows: rows.length, paths, svg, markup };
}
const before = bytes();
const each = batches.map(rows => ({ ...inspect(rows), ...bytes() }));
api.clearMathCache();
api.clearMathMLCache();
const cleared = bytes();
console.log(JSON.stringify({ node: process.version, version: api.POSTEXT_VERSION, before, each, cleared,
  retainedHeap: each.at(-1).heapUsed - cleared.heapUsed, peakKiB: process.resourceUsage().maxRSS }));
