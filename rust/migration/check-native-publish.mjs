// Exercise the replacement and failure paths without modifying the
// development addon. Pass a built addon to check a real live mapping.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {
  closeSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from 'node:fs';
import {createRequire} from 'node:module';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {publishNative} from '../scripts/publish-native.mjs';

const root = mkdtempSync(join(tmpdir(), 'postext-publish-'));
try {
  const file = join(root, 'current.node');
  const next = join(root, 'next.node');
  writeFileSync(file, 'previous');
  writeFileSync(next, 'replacement');
  const handle = openSync(file, 'r');
  try {
    publishNative(next, file);
    assert.equal(readFileSync(handle, 'utf8'), 'previous');
    assert.equal(readFileSync(file, 'utf8'), 'replacement');
  } finally {
    closeSync(handle);
  }
  assert.throws(() => publishNative(join(root, 'missing'), file));
  assert.equal(readFileSync(file, 'utf8'), 'replacement');
  assert.deepEqual(readdirSync(root).sort(), ['current.node', 'next.node']);
  if (process.argv[2]) {
    const src = resolve(process.argv[2]);
    publishNative(src, file);
    const instance = createRequire(import.meta.url)(file);
    const version = instance.native_version();
    publishNative(process.argv[3] ? resolve(process.argv[3]) : src, file);
    assert.equal(instance.native_version(), version);
    const current = execFileSync(process.execPath, [
      '-e', 'console.log(require(process.argv[1]).native_version())', file,
    ], {encoding: 'utf8'});
    assert.equal(Number(current), version);
    assert.deepEqual(readFileSync(file), readFileSync(process.argv[3] ?? src));
  }
} finally {
  rmSync(root, {recursive: true, force: true});
}
