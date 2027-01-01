// Compare the published npm package, a source checkout and the candidate.
// Run each in a fresh process. Write the measurements and per-column medians
// to stdout, keeping SVG and XML capture out of the timings.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { arch, cpus, platform, release, totalmem } from 'node:os';
import { fileURLToPath } from 'node:url';

const [published, checkout, candidate, input, count = '7'] = process.argv.slice(2);
const rounds = Number(count);
if (!input || !Number.isSafeInteger(rounds) || rounds < 1) {
  throw Error('Expected PUBLISHED CHECKOUT CANDIDATE CORPUS [ROUNDS]');
}
const script = fileURLToPath(new URL('./public-formulas.mjs', import.meta.url));
const names = { published, checkout, candidate };
const results = { published: [], checkout: [], candidate: [] };
const rows = readFileSync(input, 'utf8').trimEnd().split('\n').length;
const orders = [];
for (let i = 0; i < rounds; i++) {
  const keys = Object.keys(names);
  const rotate = Math.floor(i / 2) % keys.length;
  keys.push(...keys.splice(0, rotate));
  if (i % 2) keys.reverse();
  orders.push(keys);
  for (const name of keys) {
    const run = spawnSync(process.execPath, [script, names[name], input], {
      env: { ...process.env, POSTEXT_ENGINE: 'wasm', POSTEXT_THREADS: '1' },
      encoding: 'utf8',
    });
    if (run.error) throw run.error;
    assert.equal(run.status, 0, run.stderr);
    const result = JSON.parse(run.stdout);
    assert.equal(result.rows, rows);
    assert.equal(result.capture, false);
    assert.equal(result.node, process.version);
    results[name].push(result);
  }
  assert.equal(results.checkout[i].paths, results.candidate[i].paths);
}

function median(values) {
  const xs = values.sort((a, b) => a - b);
  const mid = Math.floor(xs.length / 2);
  return xs.length % 2 ? xs[mid] : (xs[mid - 1] + xs[mid]) / 2;
}
const summary = {};
for (const [name, runs] of Object.entries(results)) {
  const fields = ['importsMs', 'mathInitMs', 'wordInitMs', 'readyMs', 'peakKiB'];
  const times = Object.fromEntries(fields.map(k => [k, median(runs.map(r => r[k]))]));
  const microseconds = Object.fromEntries(Object.keys(runs[0].microseconds)
    .map(k => [k, [0, 1, 2].map(j => median(runs.map(r => r.microseconds[k][j])))]));
  summary[name] = { ...times, microseconds };
}
console.log(JSON.stringify({
  system: { platform: platform(), release: release(), arch: arch(), cpu: cpus()[0]?.model, memory: totalmem() },
  inputSha256: createHash('sha256').update(readFileSync(input)).digest('hex'),
  orders, percentiles: [50, 95, 99], summary, results,
}, null, 2));
