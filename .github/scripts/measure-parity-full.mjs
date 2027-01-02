// Compare the complete offline check reports and raw position dumps saved by
// measure-parity.yml. The optional argument is another local native command.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { PLATFORMS } from '../../packages/postext-cli/scripts/targets.mjs';

const [dir, command] = process.argv.slice(2);
assert.ok(dir, 'node .github/scripts/measure-parity-full.mjs DIR [COMMAND]');
const books = ['don-quijote', 'paradise-lost', 'openstax-fisica', 'alf-layla', 'kokoro'];
const targets = PLATFORMS.map(p => p.name).sort();
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const results = {};

function inspect(book, who, output, positions) {
  const { timings, ...report } = JSON.parse(output);
  const label = `${book} on ${who}`;
  assert.ok(timings && report.command === 'check' && report.engine === 'native', label);
  assert.equal(report.layout.measure, 'harfbuzz', label);
  assert.ok(report.layout.pages > 0 && positions.length > 0, label);
  assert.equal(report.layout.pageDigests.length, report.layout.pages, label);
  return { label, report, positions };
}

function local(book) {
  const work = mkdtempSync(join(tmpdir(), 'postext-places-'));
  try {
    const file = join(work, 'positions');
    const run = spawnSync(command, ['check', `apps/web/public/presets/${book}`, '--json', '--offline'], {
      env: { ...process.env, POSTEXT_LAYOUT_DUMP: file },
      maxBuffer: 16 * 1024 * 1024,
    });
    if (run.error) throw run.error;
    assert.ok(run.status === 0 || run.status === 3, `${book} exited ${run.status}: ${run.stderr}`);
    return inspect(book, 'local command', run.stdout, readFileSync(file));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

function compare(first, other) {
  const label = `${other.label} compared with ${first.label}`;
  assert.deepEqual(other.report, first.report, label);
  if (!other.positions.equals(first.positions)) {
    const a = first.positions.toString().split('\n');
    const b = other.positions.toString().split('\n');
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    assert.fail(`${label}, position row ${i + 1}: ${a[i]} / ${b[i]}`);
  }
}

for (const book of books) {
  let first;
  for (const target of targets) {
    const current = inspect(book, target, readFileSync(join(dir, `${target}.harfbuzz.${book}.json`)),
      readFileSync(join(dir, `${target}.${book}.places.txt`)));
    if (first) compare(first, current);
    else first = current;
  }
  if (command) compare(first, local(book));
  const { pages, lines, places } = first.report.layout;
  results[book] = {
    pages, lines, places,
    reportSha256: sha(JSON.stringify(first.report)),
    positionsSha256: sha(first.positions),
  };
}
console.log(JSON.stringify({ targets, results }, null, 2));
