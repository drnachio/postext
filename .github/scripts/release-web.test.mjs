// Exercise the two jobs with an isolated checkout and an artifact directory.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('./release-web.mjs', import.meta.url));
const root = mkdtempSync(join(tmpdir(), 'postext-web-release-'));
const version = '2.1.0';
const env = { ...process.env, RELEASE_VERSION: version, RELEASE_SHA: 'a'.repeat(40), POSTEXT_WEB_SHA256: 'b'.repeat(64) };
const put = (file, data) => {
  mkdirSync(dirname(join(root, file)), { recursive: true });
  writeFileSync(join(root, file), typeof data === 'string' ? data : JSON.stringify(data));
};
function run(command, failure, overrides) {
  const result = spawnSync(process.execPath, [script, command, 'files'], {
    cwd: root, encoding: 'utf8', env: { ...env, ...overrides },
  });
  assert.ifError(result.error);
  if (failure) {
    assert.equal(result.status, 1, result.stdout);
    assert.match(result.stderr, failure);
  } else {
    assert.equal(result.status, 0, result.stderr);
  }
  return result.stdout.trim();
}

try {
  const packages = ['postext', 'postext-citeproc', 'postext-epub', 'postext-folio', 'postext-idml',
    'postext-pdf', 'postext-sandbox', 'postext-scorm', 'postext-viewer'];
  for (const name of packages) {
    put(`packages/${name}/package.json`, { name, version });
    put(`files/${name}-${version}.tgz`, name);
  }
  const base = 'apps/web/public/presets';
  const book = base + '/book';
  const layout = book + '/layouts.en.json';
  const fingerprint = book + '/fingerprint.json';
  const records = { engine: `${version}/4/native-${env.POSTEXT_WEB_SHA256.slice(0, 16)}`, chapters: { '01.md': {} } };
  put(base + '/index.json', { presets: [{ id: 'book', dir: 'book' }] });
  put(book + '/preset.json', { id: 'book', chapters: { en: [{ file: '01.md' }], 'zh-Hant': [{ file: '01.md' }] } });
  put(fingerprint, 'new');
  put(layout, records);
  run('prepare', /ENOENT/);
  put(book + '/layouts.zh-Hant.json', records);
  run('prepare', /Stale pagination/, { POSTEXT_WEB_SHA256: 'f'.repeat(64) });
  put(layout, { ...records, chapters: {} });
  run('prepare', /layouts.en.json/);
  put(layout, records);
  const output = run('prepare');
  assert.match(output, /^sha256=[a-f0-9]{64}$/);
  env.RELEASE_CHECKSUM = output.split('=')[1];

  put(fingerprint, 'old');
  put(layout, 'old');
  run('verify', /checksum mismatch/, { RELEASE_SHA: 'c'.repeat(40) });
  run('verify', /checksum mismatch/, { RELEASE_CHECKSUM: '' });
  run('verify', /Different release version/, { RELEASE_VERSION: '2.2.0' });
  const pkg = `files/postext-${version}.tgz`;
  put(pkg, 'changed');
  run('verify', /checksum mismatch/);
  rmSync(join(root, pkg));
  run('verify', /missing release files/);
  symlinkSync(join(root, layout), join(root, pkg));
  run('verify', /Unexpected link/);
  rmSync(join(root, pkg));
  put(pkg, 'postext');
  put('files/extra', 'extra');
  run('verify', /Unexpected or missing/);
  rmSync(join(root, 'files/extra'));
  put('files/' + layout, 'different');
  run('verify', /checksum mismatch/);
  assert.equal(readFileSync(join(root, layout), 'utf8'), 'old');
  assert.equal(readFileSync(join(root, fingerprint), 'utf8'), 'old');
  put('files/' + layout, records);
  run('verify');
  assert.equal(readFileSync(join(root, layout), 'utf8'), JSON.stringify(records));
  assert.equal(readFileSync(join(root, fingerprint), 'utf8'), 'new');
  console.log('Web release checks passed');
} finally {
  rmSync(root, { recursive: true, force: true });
}
