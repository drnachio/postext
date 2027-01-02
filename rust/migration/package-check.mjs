// Pack the built libraries, then consume the actual files outside the
// monorepo. The installed engine must work with no network or other code.
//   node rust/migration/package-check.mjs [--all [--keep-tarballs DIR]] [--edits [--replay]] [--braille-report] [--scholarly-report] [--books ...sandbox comparison options]
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, cpSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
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
const keep = process.argv.indexOf('--keep-tarballs');
const archives = [];
if (keep >= 0) {
  assert.ok(process.argv.includes('--all') && process.argv[keep + 1] && !process.argv[keep + 1].startsWith('-'),
    'use --all --keep-tarballs DIR to retain the tested release');
}
// The engine's receipt cannot detect a missing companion build. Test the
// manifest as shipped, including declaration files and browser assets.
function checkExports(pkg, files) {
  const paths = new Set(files.map(file => './' + file));
  function visit(target) {
    if (typeof target === 'string') {
      const found = target.endsWith('/*')
        ? [...paths].some(path => path.startsWith(target.slice(0, -1)) && path.length >= target.length)
        : paths.has(target);
      assert.ok(found, `${pkg.name} is missing the exported file ${target}`);
    } else {
      for (const value of Object.values(target)) visit(value);
    }
  }
  assert.ok(pkg.exports?.['.'], `${pkg.name} has no root export`);
  visit(pkg.exports);
}

const sample = { name: 'probe', exports: { '.': { types: './dist/index.d.ts', default: './dist/index.js' }, './icc/*': './icc/*' } };
const complete = ['dist/index.d.ts', 'dist/index.js', 'icc/print.icc'];
checkExports(sample, complete);
for (const missing of complete) {
  assert.throws(() => checkExports(sample, complete.filter(path => path !== missing)), /probe is missing the exported file/);
}

const work = mkdtempSync(join(tmpdir(), 'postext-consumer-'));
try {
  // Exercise the guard on forged graphs. A later receipt mismatch or
  // missing WASM must not be what rejects the legacy implementation.
  const fake = join(work, 'tampered');
  const cache = join(fake, '.postext-build');
  mkdirSync(join(fake, 'dist'), { recursive: true });
  mkdirSync(cache);
  copyFileSync(join(root, 'packages/postext/package.json'), join(fake, 'package.json'));
  writeFileSync(join(cache, 'distribution.json'), '{}');
  const check = join(root, 'packages/postext/scripts/engine-package.mjs');
  for (const [file, reason] of [
    ['pipeline/build/pass.js', 'reference engine'],
    ...['mathjax', 'cyrillicGlyphs', 'svgAst', 'markup'].map(part => [`math/${part}.js`, 'reference engine']),
    ['measure/wordLists/lists.js', 'reference engine'],
    ['measure/wordLists/segment.js', 'reference engine'],
    ['hyphenation/liang.js', 'reference engine'],
    ['hyphenation/patterns/core/ca.js', 'reference engine'],
    ['diagrams/paint/sequence.js', 'reference diagram code'],
    ['diagrams/layout/layered.js', 'reference diagram code'],
    ...['mermaid', 'd2', 'dot', 'plantuml'].map(folder => [`diagrams/${folder}/index.js`, 'reference diagram code']),
    ['braille/walk.js', 'reference Braille writer'],
    ['braille/translate.js', 'reference Braille writer'],
    ['braille/pager.js', 'reference Braille writer'],
    ['jats/prepare.js', 'reference scholarly writer'],
    ['jats/body/encode.js', 'reference scholarly writer'],
    ['jats/bits/structure.js', 'reference scholarly writer'],
    ['word/semantic/styles.js', 'reference editable Word writer'],
    ['word/roundtrip/blocks.js', 'reference Word review'],
    ['word/roundtrip/diff.js', 'reference Word review'],
    ['word/roundtrip/merge.js', 'reference Word review'],
    ['word/roundtrip/reading/align.js', 'reference Word review'],
    ['word/roundtrip/reading/read.js', 'reference Word review'],
    ['word/semantic/media/pages.js', 'reference editable Word writer'],
    ['measure/plain/layout.js', 'reference paragraph composer'],
    ['measure/plain/prepare.js', 'reference paragraph composer'],
    ['measure/rich/measureWasm.js', 'reference paragraph composer'],
    ['measure/rich/tokenize.js', 'reference paragraph composer'],
    ['measure/cjk/cjkCompose/paragraph.js', 'reference paragraph composer'],
    ['pipeline/blocks/placement.js', 'reference layout state'],
    ['pipeline/columns/bandCaps.js', 'reference layout state'],
    ['pipeline/contents/toc.js', 'reference layout state'],
    ['measure/rtl/kashidaPatterns.js', 'reference layout state'],
    ['pipeline/build/passTape.js', 'reference layout helper'],
    ['pipeline/resources/resourceLayout/tableLayout.js', 'reference layout helper'],
    ['pipeline/blocks/measureContentBlock/kept.js', 'reference layout helper'],
  ]) {
    writeFileSync(join(cache, 'modules.json'), JSON.stringify({ chunks: { 'index.js': [file] }, rendered: [file] }));
    const attempt = spawnSync(process.execPath, [check, '--verify', '--dir', join(fake, 'dist')], { encoding: 'utf8' });
    assert.equal(attempt.status, 1);
    assert.ok(attempt.stderr.includes(`${reason} in distribution: ${file}`), attempt.stderr);
  }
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
    checkExports(pkg, shipped);
    if (name !== 'postext') assert.equal(pkg.peerDependencies?.postext, '~' + receipt.version);
    for (const field of ['dependencies', 'optionalDependencies', 'peerDependencies']) {
      assert.equal(pkg[field]?.['mathjax-full'], undefined, 'reference TeX engine in ' + name);
    }
    if (name === 'postext') {
      assert.ok(shipped.includes('dist/math/THIRD_PARTY_LICENSES.txt'));
      assert.ok(!shipped.includes('dist/math/mathjax.js'));
    }
    if (name === 'postext-citeproc') {
      for (const field of ['dependencies', 'optionalDependencies', 'peerDependencies']) {
        assert.equal(pkg[field]?.citeproc, undefined, 'reference citation engine in package');
      }
      const codec = realpathSync(join(cwd, 'node_modules/fflate'));
      assert.ok(pkg.dependencies.fflate);
      assert.equal(read(join(codec, 'package.json')).name, 'fflate');
      cpSync(codec, join(work, 'node_modules/fflate'), { recursive: true, errorOnExist: true, force: false });
    }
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
    archives.push([archive, `${name}-${pkg.version}.tgz`]);
    console.log(name, pkg.version, statSync(archive).size, 'bytes packed,', shipped.length, 'files');
  }
  for (const name of ['package-braille.mjs', 'package-formulas.mjs']) {
    const entry = join(work, name);
    copyFileSync(fileURLToPath(new URL(`./${name}`, import.meta.url)), entry);
    for (const flags of [[entry], ['--conditions=browser', entry, '--browser']]) {
      execFileSync(process.execPath, flags, {
        cwd: work, stdio: 'inherit', env: { ...process.env, NODE_PATH: '', NODE_OPTIONS: '', POSTEXT_NATIVE_PATH: '' },
      });
    }
  }
  const consumer = join(work, 'package-consumer.mjs');
  copyFileSync(fileURLToPath(new URL('./package-consumer.mjs', import.meta.url)), consumer);
  copyFileSync(fileURLToPath(new URL('./package-print.mjs', import.meta.url)), join(work, 'package-print.mjs'));
  execFileSync(process.execPath, [consumer, join(root, 'packages/postext-cli/fonts/OpenSans-400.ttf'), ...(packages.includes('postext-citeproc') ? ['--all'] : [])], {
    cwd: work, stdio: 'inherit', env: { ...process.env, NODE_PATH: '', NODE_OPTIONS: '', POSTEXT_NATIVE_PATH: '' },
  });
  const books = process.argv.indexOf('--books');
  const edits = process.argv.includes('--edits');
  const replay = (script, args = []) => execFileSync(process.execPath, [join(root, 'rust/migration/sandbox', script),
    ...args, '--installed', join(work, 'node_modules/postext')], {
    cwd: root, stdio: 'inherit', env: { ...process.env, NODE_PATH: '', NODE_OPTIONS: '', POSTEXT_NATIVE_PATH: '' },
  });
  if (process.argv.includes('--braille-report')) replay('braille.mjs', ['--report']);
  if (process.argv.includes('--scholarly-report')) {
    assert.ok(packages.includes('postext-citeproc'), 'use --all for the native citation provider');
    replay('scholarly.mjs', ['--report']);
  }
  if (edits || books >= 0) {
    // The basic consumer above is deliberately peer-free. The score
    // fixture also requires the optional engraver. Stage its installed
    // files as a real peer, with no symlink back into the workspace.
    const pkg = read(join(work, 'node_modules/postext/package.json'));
    assert.equal(pkg.peerDependenciesMeta?.verovio?.optional, true);
    const peer = realpathSync(join(root, 'packages/postext/node_modules/verovio'));
    assert.equal(read(join(peer, 'package.json')).name, 'verovio');
    cpSync(peer, join(work, 'node_modules/verovio'), { recursive: true, errorOnExist: true, force: false });
    if (edits) replay('edits.mjs', process.argv.includes('--replay') ? ['--replay'] : []);
    if (books >= 0) replay('run.mjs', process.argv.slice(books + 1));
  }
  // Only release the exact archives installed above, after all checks passed.
  if (keep >= 0) {
    const dir = resolve(process.argv[keep + 1]);
    mkdirSync(dir);
    for (const [file, name] of archives) copyFileSync(file, join(dir, name));
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
