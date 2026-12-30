// Pack the built libraries, then consume the actual files outside the
// monorepo. The installed engine must work with no network or other code.
//   node rust/migration/package-check.mjs [--all]
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../..', import.meta.url));
const packages = ['postext'];
if (process.argv.includes('--all')) packages.push(
  'postext-pdf', 'postext-epub', 'postext-scorm', 'postext-idml',
  'postext-folio', 'postext-citeproc', 'postext-viewer', 'postext-sandbox',
);
const read = file => JSON.parse(readFileSync(file, 'utf8'));
const receipt = read(join(root, 'packages/postext/.postext-build/distribution.json'));
const digest = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const pnpm = process.env.npm_execpath;
const entry = pnpm && /pnpm[.cmjs]*$/.test(pnpm) ? [process.execPath, pnpm] : ['pnpm'];
const work = mkdtempSync(join(tmpdir(), 'postext-consumer-'));
try {
  for (const name of packages) {
    const cwd = join(root, 'packages', name);
    const target = join(work, 'node_modules', name);
    const args = [...entry.slice(1), 'pack', '--pack-destination', work, '--json'];
    const pack = JSON.parse(execFileSync(entry[0], args, { cwd, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }));
    const archive = resolve(cwd, pack.filename);
    const shipped = execFileSync('tar', ['-tzf', archive], { encoding: 'utf8' }).trim().split('\n').map(path => {
      assert.ok(path.startsWith('package/') && !path.includes('..') && !path.includes('\\'), path);
      return path.slice('package/'.length);
    });
    assert.equal(new Set(shipped).size, shipped.length, 'duplicate archive entry');
    mkdirSync(target, { recursive: true });
    execFileSync('tar', ['-xzf', archive, '-C', target, '--strip-components=1']);
    const pkg = read(join(target, 'package.json'));
    assert.equal(pkg.name, name);
    assert.equal(pkg.version, receipt.version);
    if (name !== 'postext') assert.equal(pkg.peerDependencies?.postext, '~' + receipt.version);
    const expected = new Map(name === 'postext' ? receipt.files : []);
    for (const file of shipped) {
      const installed = join(target, file);
      assert.ok(lstatSync(installed).isFile(), file);
      if (file.startsWith('dist/') && name === 'postext') {
        const key = file.slice(5);
        assert.equal(digest(installed), expected.get(key), file);
        expected.delete(key);
      } else {
        assert.ok(!/\.(?:wasm|node|exe|so|dll|dylib|map)$/.test(file), file);
        assert.ok(!/\.[cm]?js$/.test(file) || file.startsWith('dist/'), file);
        if (file.endsWith('.js')) assert.doesNotMatch(readFileSync(installed, 'utf8'), /LINEBREAK_WASM_BASE64|(?:^|["'`])[^"'`]*pipeline\/build\/(?:drivers|pass|balanced)\.js/m);
      }
    }
    assert.deepEqual([...expected.keys()], [], 'missing files in tarball');
    console.log(name, pkg.version, statSync(archive).size, 'bytes packed,', shipped.length, 'files');
  }
  const consumer = join(work, 'package-consumer.mjs');
  copyFileSync(fileURLToPath(new URL('./package-consumer.mjs', import.meta.url)), consumer);
  execFileSync(process.execPath, [consumer, join(root, 'packages/postext-cli/fonts/OpenSans-400.ttf')], {
    cwd: work, stdio: 'inherit', env: { ...process.env, NODE_PATH: '', NODE_OPTIONS: '', POSTEXT_NATIVE_PATH: '' },
  });
} finally {
  rmSync(work, { recursive: true, force: true });
}
