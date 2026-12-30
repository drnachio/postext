// Compare the packaged JS entry's three public ways of rebuilding.
// Run after the release build. Each row has a fresh Node process, one
// warmed WASM instance, the bundled fonts and exactly the same edits.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const [mode, size = 8, rounds = 51] = process.argv.slice(2);
if (!mode) {
  console.log('paragraphs pages interface calls median_ms p95_ms p99_ms rss_MiB peak_MiB');
  for (const n of [1, 8, 60]) {
    for (const name of ['fresh', 'cache', 'tapes']) {
      execFileSync(process.execPath, ['--expose-gc', fileURLToPath(import.meta.url), name, String(n), rounds.toString()], { stdio: 'inherit' });
    }
  }
} else {
  assert.ok(['fresh', 'cache', 'tapes'].includes(mode));
  assert.ok(Number.isInteger(+rounds) && +rounds > 0);
  assert.ok(Number.isInteger(+size) && +size > 0);
  const { buildDocument, createLayoutTapes, createMeasurementCache } = await import('../../packages/postext/dist/index.js');
  const { packagedLayoutId } = await import('../../packages/postext/dist/worker/client.js');
  assert.ok(packagedLayoutId, 'build the Rust distribution first');
  const mm = value => ({ value, unit: 'mm' });
  const margins = { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) };
  const config = { page: { width: mm(148), height: mm(210), margins }, layout: { layoutType: 'single' } };
  const cache = mode === 'cache' ? createMeasurementCache() : undefined;
  const options = mode === 'tapes' ? { tapes: createLayoutTapes() } : undefined;
  const original = Array.from({ length: +size }, (_, i) =>
    `At dawn we inspected hive ${i + 1}, lifting each frame to look for brood and stores of honey. The bees had capped most of the new comb.`).join('\n\n');
  const inputs = [original, original.replace('dawn', 'dusk')].map(markdown => ({ markdown, editing: true }));
  const reference = inputs.map(content => buildDocument(content, config));
  const run = i => buildDocument(inputs[i % 2], config, cache, options);
  for (let i = 0; i < 10; ++i) assert.deepEqual(run(i), reference[i % 2]);
  globalThis.gc?.();
  const ms = [];
  let doc;
  for (let i = 0; i < +rounds; ++i) {
    const start = performance.now();
    doc = run(i);
    ms.push(performance.now() - start);
    assert.equal(doc.pages.length, reference[i % 2].pages.length);
  }
  assert.deepEqual(doc, reference[(+rounds - 1) % 2]);
  globalThis.gc?.();
  ms.sort((a, b) => a - b);
  const at = p => ms[Math.ceil(p * ms.length) - 1].toFixed(3);
  console.log(size, doc.pages.length, mode, rounds, at(.5), at(.95), at(.99),
    (process.memoryUsage().rss / 1048576).toFixed(1), (process.resourceUsage().maxRSS / 1024).toFixed(1));
}
