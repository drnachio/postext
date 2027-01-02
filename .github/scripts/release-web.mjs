// Both jobs start from the same commit. The publishing job needs only Node,
// pnpm and the verified archives. It never installs or builds the workspace.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { editions } from '../../scripts/presets/editions.mjs';

const packages = [
  'postext', 'postext-pdf', 'postext-folio', 'postext-citeproc', 'postext-epub',
  'postext-scorm', 'postext-idml', 'postext-viewer', 'postext-sandbox',
];
const { RELEASE_VERSION: version, RELEASE_SHA: sha } = process.env;
assert.match(version, /^\d+\.\d+\.\d+$/);
assert.match(sha, /^[a-f0-9]{40}$/);
const digest = data => createHash('sha256').update(data).digest('hex');
const read = file => JSON.parse(readFileSync(file, 'utf8'));

function stamp() {
  for (const name of packages) {
    execFileSync('npm', ['version', version, '--allow-same-version', '--no-git-tag-version'], {
      cwd: join('packages', name), stdio: 'inherit',
    });
  }
  for (const name of ['postext', 'postext-sandbox']) {
    execFileSync(process.execPath, [`packages/${name}/scripts/version.mjs`]);
  }
  execFileSync(process.execPath, ['packages/postext-cli/scripts/set-version.mjs', version]);
  const file = 'packages/postext-python/src/postext/_version.py';
  const source = readFileSync(file, 'utf8');
  const pattern = /^__version__ = .*$/m;
  assert.match(source, pattern);
  writeFileSync(file, source.replace(pattern, `__version__ = "${version}"`));
}

function inventory(dir) {
  const files = [];
  for (const entry of readdirSync(dir, { recursive: true, withFileTypes: true })) {
    if (entry.isDirectory()) continue;
    assert.ok(entry.isFile(), `Unexpected link or special file: ${entry.name}`);
    files.push(relative(dir, join(entry.parentPath, entry.name)));
  }
  return files.sort();
}

function transfer(dir, preparing) {
  const presets = 'apps/web/public/presets';
  const layouts = new Set();
  const archives = packages.map(name => `${name}-${version}.tgz`);
  for (const name of packages) {
    assert.equal(read(`packages/${name}/package.json`).version, version, `Different release version for ${name}`);
  }
  if (preparing) assert.match(process.env.POSTEXT_WEB_SHA256, /^[a-f0-9]{64}$/);
  for (const edition of editions(presets)) {
    const file = join(edition.dir, `layouts.${edition.lang}.json`);
    layouts.add(file);
    layouts.add(join(edition.dir, 'fingerprint.json'));
    if (preparing) {
      const { engine, chapters } = read(file);
      assert.ok(engine.startsWith(version + '/') && engine.endsWith('/native-' + process.env.POSTEXT_WEB_SHA256.slice(0, 16)),
        `Stale pagination in ${file}`);
      assert.deepEqual(Object.keys(chapters).sort(), [...edition.files].sort(), file);
    }
  }
  assert.ok(layouts.size, 'Missing showcase editions');
  if (preparing) {
    for (const file of layouts) {
      mkdirSync(dirname(join(dir, file)), { recursive: true });
      copyFileSync(file, join(dir, file));
    }
  }
  // The trusted checkout supplies the complete file list. Bind the bytes,
  // their destinations and the release identity to a separate job output.
  const files = [...archives, ...layouts].sort();
  assert.deepEqual(inventory(dir), files, 'Unexpected or missing release files');
  const entries = files.map(file => [file, digest(readFileSync(join(dir, file)))]);
  const checksum = digest(JSON.stringify([sha, version, entries]));
  if (preparing) {
    console.log(`sha256=${checksum}`);
  } else {
    assert.equal(checksum, process.env.RELEASE_CHECKSUM, 'Web release checksum mismatch');
    for (const file of layouts) copyFileSync(join(dir, file), file);
    console.log(`Verified ${archives.length} npm archives and ${layouts.size} showcase files for ${version} at ${sha}`);
  }
}

const [command, dir] = process.argv.slice(2);
if (command === 'stamp') stamp();
else if (command === 'prepare' || command === 'verify') transfer(dir, command === 'prepare');
else throw new Error('Expected stamp, prepare DIR or verify DIR');
