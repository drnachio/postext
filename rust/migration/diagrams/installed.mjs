// Compare the public, synchronous diagram API with a checkout build.
//   node installed.mjs REFERENCE_DIST [CASES [PACKAGE_DIST]]
// Use `cases.mjs OUT 3` to include the larger set. Never write fixtures.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { measure } from './metrics.mjs';

const relative = path => fileURLToPath(new URL(path, import.meta.url));
const [reference, folder = relative('../../crates/diagrams/tests/cases'), candidate = relative('../../../packages/postext/dist')] = process.argv.slice(2);
assert.ok(reference, 'give the reference dist directory');
const open = path => import(pathToFileURL(join(path, 'index.js')).href);
const [before, after] = await Promise.all([open(reference), open(candidate)]);
assert.notEqual(before, after, 'the two builds must be different');
await after.initLineBreaker();
const cases = name => JSON.parse(readFileSync(join(folder, `${name}.json`), 'utf8'));

// The same six exceptions as postext-diagrams/src/tests.rs. Five long
// journey labels wrap in 1.x only through roundoff. One damaged source
// reopens its own group. All other fields must still match.
const wraps = new Set([
  's195-mermaid-journey-0-look11', 's195-mermaid-journey-2-look7',
  's267-mermaid-journey-0-look3', 's267-mermaid-journey-2-look13',
  'f4692-mermaid-journey-look10',
]);

function draw(api, { source, format, options }) {
  const diagrams = api.resolveDiagramsConfig(options.diagrams, options.themes);
  return api.renderDiagram(source, format, { ...options, diagrams, measure });
}
const projected = value => JSON.parse(JSON.stringify(value));
let sources = 0;
const damaged = existsSync(join(folder, 'fuzzed.json')) ? cases('fuzzed') : [];
for (const { name, source, format } of [...cases('parsed'), ...damaged]) {
  const expected = projected(before.parseDiagram(source, format));
  assert.deepEqual(projected(after.parseDiagram(source, format)), expected, name);
  if (format === 'mermaid') {
    assert.deepEqual(projected(after.parseMermaid(source)), expected, name);
    assert.deepEqual(projected(after.parseDiagram(source)), expected, name);
  }
  sources++;
}
console.log(`${sources} sources, including ${damaged.length} damaged inputs`);

let drawings = 0, listed = 0;
for (const item of cases('rendered')) {
  const { name } = item;
  const old = projected(draw(before, item));
  const now = projected(draw(after, item));
  if (wraps.has(name) || name === 'f2712-mermaid-flowchart-look8') {
    assert.notEqual(now.drawing.svg, old.drawing.svg, name);
    if (wraps.has(name)) {
      assert.ok(now.drawing.heightPx < old.drawing.heightPx, name);
      assert.equal(now.drawing.widthPx, old.drawing.widthPx, name);
    } else {
      delete now.nodes;
      delete old.nodes;
      delete now.minStroke;
      delete old.minStroke;
    }
    delete now.drawing;
    delete old.drawing;
    listed++;
  }
  assert.deepEqual(now, old, name);
  drawings++;
}
console.log(`${drawings} drawings, ${listed} previously recorded differences`);
