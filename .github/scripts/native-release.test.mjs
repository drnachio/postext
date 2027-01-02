// Run the release scripts in an isolated tree. No compiler, registry or
// network is needed and the publish command is only ever run with --verify.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fileName, PLATFORMS } from '../../packages/postext-cli/scripts/targets.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));
const dir = mkdtempSync(join(tmpdir(), 'postext-release-'));
const cli = join(dir, 'postext-cli');
const sdk = join(dir, 'postext-rust');
const bin = join(cli, 'bin');
const scripts = join(cli, 'scripts');
const version = '2.0.0';

function run(file, args, failure) {
  const result = spawnSync(process.execPath, [file, ...args], { cwd: dir, encoding: 'utf8' });
  assert.equal(result.error, undefined);
  assert.equal(result.signal, null);
  const output = result.stdout + result.stderr;
  if (failure) {
    assert.equal(result.status, 1, output);
    assert.match(output, failure);
  } else assert.equal(result.status, 0, output);
}

try {
  for (const path of [scripts, join(bin, 'build'), sdk]) mkdirSync(path, { recursive: true });
  for (const name of ['build-bin', 'targets', 'set-version', 'npm-publish']) {
    copyFileSync(join(root, 'packages/postext-cli/scripts', name + '.mjs'), join(scripts, name + '.mjs'));
  }
  writeFileSync(join(cli, 'package.json'), '{"name":"postext-cli","version":"1.0.0"}\n');
  writeFileSync(join(sdk, 'Cargo.toml'), '[package]\nname = "postext"\nversion = "1.0.0"\n');
  const dependency = '[[package]]\nname = "other"\nversion = "1.0.0"\n';
  const lock = join(sdk, 'Cargo.lock');
  writeFileSync(lock, dependency + '[[package]]\nname = "postext"\nversion = "1.0.0"\n');
  const set = join(scripts, 'set-version.mjs');
  run(set, ['not-a-release'], /expected a release version/);
  run(set, [version]);
  assert.equal(JSON.parse(readFileSync(join(cli, 'package.json'))).version, version);
  assert.equal(readFileSync(lock, 'utf8'), dependency + '[[package]]\nname = "postext"\nversion = "2.0.0"\n');

  const assemble = failure => run(join(scripts, 'build-bin.mjs'), ['--assemble'], failure);
  const verify = failure => run(join(scripts, 'npm-publish.mjs'), ['--verify'], failure);
  const writeTarget = (target, changes = {}) => {
    const bytes = Buffer.from('stand-in for ' + target.name);
    writeFileSync(join(bin, fileName(target)), bytes);
    const sha256 = createHash('sha256').update(bytes).digest('hex');
    writeFileSync(join(bin, 'build', target.name + '.json'), JSON.stringify({ version, triple: target.triple, sha256, ...changes }));
  };
  const last = PLATFORMS.at(-1);
  for (const target of PLATFORMS.slice(0, -1)) writeTarget(target);
  assemble(/ENOENT/);
  for (const key of ['version', 'triple', 'sha256']) {
    writeTarget(last, { [key]: 'stale' });
    assemble(new RegExp('different ' + key));
  }
  writeTarget(last);
  assemble();
  verify();
  writeFileSync(join(bin, fileName(last)), 'changed after assembly');
  verify(/SHA256SUMS/);
  writeTarget(last);
  run(set, ['2.0.1']);
  verify(/different version/);

  const parity = failure => run(join(root, '.github/scripts/measure-parity.mjs'), [dir], failure);
  const full = failure => run(join(root, '.github/scripts/measure-parity-full.mjs'), [dir], failure);
  const report = {
    command: 'check', engine: 'native', timings: { totalMs: 1 }, warnings: [],
    layout: { measure: 'harfbuzz', pages: 1, lines: '1234567890abcdef', places: 'deadc0de00000000', pageDigests: ['a'] },
  };
  let file;
  let places;
  for (const target of PLATFORMS) {
    for (const book of ['don-quijote', 'paradise-lost', 'openstax-fisica', 'alf-layla', 'kokoro']) {
      file = join(dir, target.name + '.harfbuzz.' + book + '.json');
      writeFileSync(file, JSON.stringify(report));
      places = join(dir, target.name + '.' + book + '.places.txt');
      writeFileSync(places, 'first\nsecond\n');
    }
  }
  parity();
  writeFileSync(file, JSON.stringify({ ...report, timings: { totalMs: 200 } }));
  full();
  // The totals and declared digests still agree in each of these cases.
  writeFileSync(places, 'first\nshifted\n');
  full(/position row 2/);
  rmSync(places);
  full(/ENOENT/);
  writeFileSync(places, 'first\nsecond\n');
  writeFileSync(file, JSON.stringify({ ...report, warnings: ['unexpected'] }));
  full(/compared with/);
  writeFileSync(file, JSON.stringify({ ...report, layout: { ...report.layout, pageDigests: [] } }));
  full(/kokoro on/);
  for (const changes of [{ pages: 2 }, { lines: '0000000000000000' }, { places: '0000000000000000' }]) {
    writeFileSync(file, JSON.stringify({ ...report, layout: { ...report.layout, ...changes } }));
    parity(/incomplete or failed/);
  }
  for (const invalid of ['{', '{}', JSON.stringify({ ...report, engine: 'typescript' })]) {
    writeFileSync(file, invalid);
    parity(/Missing or invalid/);
  }
  rmSync(file);
  parity(/Missing or invalid/);
  console.log('Native release checks passed');
} finally {
  rmSync(dir, { recursive: true, force: true });
}
