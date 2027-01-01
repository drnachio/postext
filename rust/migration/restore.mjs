// Rehearse a 2.0 upgrade and a return to 1.x outside the checkout.
// Takes two local npm archives and two trusted executables for the current host.
// Every phase runs in a new process. No registry access, user projects or writes
// to the installation being tested.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const read = file => readFileSync(file, 'utf8');

async function consumer() {
  const { buildDocument, createMeasurementCache, registerFontBytes } = await import('postext');
  const { measureWithFontFiles, noteMeasuredFace } = await import('postext/shaping');
  await measureWithFontFiles();
  const family = 'EB Garamond';
  for (const weight of [400, 700]) for (const style of ['normal', 'italic']) {
    const bytes = readFileSync(`EBGaramond-${weight}${style === 'italic' ? 'i' : ''}.ttf`);
    assert.ok(noteMeasuredFace(family, weight, style, bytes));
    registerFontBytes(family, weight, style, bytes);
  }
  const { renderToBrf } = await import('postext/braille');
  const markdown = read('proof.md');
  const cache = createMeasurementCache();
  const settings = { bodyText: { fontFamily: family }, headings: { fontFamily: family } };
  const lines = source => buildDocument({ markdown: source }, settings, cache)
    .blocks.flatMap(b => b.lines.map(l => [l.text, l.bbox, l.baseline]));
  const first = lines(markdown);
  assert.ok(first.some(([text]) => text.includes('proofword')));
  assert.ok(lines(markdown.replace('proofword', 'revisedword')).some(([text]) => text.includes('revisedword')));
  assert.deepEqual(lines(markdown), first);
  const { brf, pages, warnings } = await renderToBrf({ chapters: [{ id: 'proof.md', markdown }], lang: 'en' });
  assert.ok(brf.length && pages.length);
  writeFileSync('consumer.json', JSON.stringify({ lines: first, brf, pages, warnings }), { flag: 'wx' });
}

function rehearse(folder, args) {
  const [oldPackage, oldBin, newPackage, newBin] = args.map(file => resolve(file));
  const source = read(new URL('./desktop/proof.md', import.meta.url));
  const project = readFileSync(new URL('../../docs/examples/open-bundle/lantern.postext', import.meta.url));
  const env = { ...process.env, POSTEXT_ENGINE: 'wasm', SOURCE_DATE_EPOCH: '0' };
  const exec = (command, argv, vars = env) => execFileSync(command, argv, {
    cwd: folder, env: vars, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8',
  });
  const cliEnv = { ...env, PATH: '' };
  writeFileSync(join(folder, 'package.json'), '{"name":"restore-postext","private":true}');
  copyFileSync(new URL(import.meta.url), join(folder, 'consume.mjs'));
  for (const face of ['400', '400i', '700', '700i']) {
    const name = `EBGaramond-${face}.ttf`;
    copyFileSync(new URL(`../../packages/postext-cli/fonts/${name}`, import.meta.url), join(folder, name));
  }
  const deploy = (archive, bin, major) => {
    // Drop the whole previous install, including any split WASM artifacts.
    rmSync(join(folder, 'node_modules'), { recursive: true, force: true });
    exec('npm', ['install', '--offline', '--no-fund', '--no-audit', '--ignore-scripts',
      '--no-save', '--package-lock=false', '--omit=peer', archive]);
    const pkg = JSON.parse(read(join(folder, 'node_modules', 'postext', 'package.json')));
    assert.equal(pkg.name, 'postext');
    assert.equal(Number(pkg.version.split('.')[0]), major);
    const command = exec(bin, ['--version'], cliEnv);
    assert.ok(command.includes('postext ' + pkg.version + ' '), command);
    writeFileSync(join(folder, 'proof.md'), source);
    writeFileSync(join(folder, 'lantern.postext'), project);
    const files = ['consumer.json', 'proof.pdf', 'lantern.brf'];
    for (const file of files) rmSync(join(folder, file), { force: true });
    exec(process.execPath, ['consume.mjs', '--consumer']);
    exec(bin, ['pdf', 'proof.md', '--offline', '-o', 'proof.pdf'], cliEnv);
    exec(bin, ['brf', 'lantern.postext', '--offline', '-o', 'lantern.brf'], cliEnv);
    assert.equal(read(join(folder, 'proof.md')), source);
    assert.deepEqual(readFileSync(join(folder, 'lantern.postext')), project);
    const sums = { version: pkg.version };
    for (const file of files) {
      const bytes = readFileSync(join(folder, file));
      assert.ok(bytes.length > 10, file);
      if (file.endsWith('.pdf')) assert.equal(bytes.subarray(0, 5).toString(), '%PDF-');
      sums[file] = sha(bytes);
    }
    console.log(JSON.stringify(sums));
    return sums;
  };
  const first = deploy(oldPackage, oldBin, 1);
  deploy(newPackage, newBin, 2);
  assert.deepEqual(deploy(oldPackage, oldBin, 1), first);
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === '--consumer') await consumer();
else {
  assert.equal(args.length, 4, 'restore.mjs OLD.tgz OLD_BIN NEW.tgz NEW_BIN');
  const folder = mkdtempSync(join(tmpdir(), 'postext-restore-'));
  try {
    rehearse(folder, args);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
