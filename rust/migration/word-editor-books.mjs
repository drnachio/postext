// Replay the original 1.x facsimiles through the public entry of the
// unpacked package. Test the edit records and every chapter, not just
// whether the package opens. CLI tests create a private temporary copy.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const { positionals, values: { all, cli } } = parseArgs({
  allowPositionals: true, options: { all: { type: 'boolean' }, cli: { type: 'string' } },
});
if (positionals.length !== 2) throw Error('Expected PACKAGE WORD_CORPUS_RECORD [--all] [--cli BINARY]');
const [pkg, folder] = positionals;
const word = await import(pathToFileURL(resolve(pkg, 'dist/word/index.js')));
const cases = new Map([
  ['alf-layla/chapters/ar', 45],
  ['hongloumeng/chapters/en', 57],
  ['paradise-lost/chapters', 12],
]);
const seen = new Set();
for (const name of readdirSync(folder).filter(n => /^formatted-\d{6}\.json$/.test(n)).sort()) {
  const book = JSON.parse(readFileSync(join(folder, name), 'utf8'));
  const key = book.name.replace(/^apps\/web\/public\/presets\//, '');
  if (!cases.has(key)) continue;
  assert.ok(!seen.has(key), key);
  seen.add(key);
  const { chapters, changes } = book;
  assert.equal(changes.length, cases.get(key), key);
  const input = resolve(folder, name.slice(0, -5));
  const file = index => input + (index ? '-' + index : '') + '.docx';
  const order = all ? Array.from({ length: changes.length + 1 }, (_, i) => i) : [0, 1, changes.length];
  for (const index of order) {
    const bytes = readFileSync(file(index));
    const label = key + '/' + index;
    if (!index) {
      assert.equal(word.isExportedDocx(bytes), true, label);
      assert.equal(word.exportMapLost(bytes), false, label);
    }
    const change = changes[index - 1];
    const original = chapters.map(c => c.markdown);
    const start = performance.now();
    const result = word.applyDocxEdits(bytes, { chapters });
    const elapsedMs = performance.now() - start;
    assert.deepEqual(result.edits, change?.edits ?? [], label);
    assert.equal(result.chapters.length, chapters.length, label);
    for (const [i, source] of original.entries()) {
      assert.ok(chapters[i].markdown === source, label + ' mutated chapter ' + i);
      assert.equal(result.chapters[i].id, chapters[i].id, label);
      assert.ok(result.chapters[i].markdown === expected(source, change, i), label + ' changed chapter ' + i);
    }
    console.log(JSON.stringify({ label, chapters: chapters.length, bytes: bytes.length,
      edits: result.edits.length, elapsedMs, rss: process.memoryUsage().rss }));
  }
  if (cli) checkCommand(file, chapters, changes, key);
}
assert.deepEqual(seen, new Set(cases.keys()));

function expected(source, change, index) {
  if (change?.chapter !== index) return source;
  const { at, word, by } = change;
  assert.ok(source.startsWith(word, at), 'invalid recorded edit');
  return source.slice(0, at) + by + source.slice(at + word.length);
}

function checkCommand(file, chapters, changes, key) {
  const dir = mkdtempSync(join(tmpdir(), 'postext-word-'));
  const run = (...args) => {
    const child = spawnSync(resolve(cli), ['import-docx', ...args, '--json'], {
      cwd: dir, encoding: 'utf8', env: { ...process.env, PATH: '' }, maxBuffer: 8 << 20,
    });
    if (child.error) throw child.error;
    assert.equal(child.status, 0, key);
    return JSON.parse(child.stdout);
  };
  try {
    const files = chapters.map(({ id, title, markdown }) => {
      assert.ok(id === basename(id) && id.endsWith('.md'));
      writeFileSync(join(dir, id), markdown, { flag: 'wx' });
      return { file: id, title: title ?? '' };
    });
    writeFileSync(join(dir, 'preset.json'), JSON.stringify({
      id: 'review', name: 'Review', version: 2, locale: 'en', configVersion: 29,
      config: {}, resources: [], chapters: files,
    }), { flag: 'wx' });
    for (const index of [0, changes.length, 1]) {
      const live = index === 1;
      const result = run(file(index), dir, ...(live ? [] : ['--dry-run']));
      assert.equal(result.edits.length, index ? 1 : 0, key);
      assert.equal(result.files.length, index ? 1 : 0, key);
      for (const [i, { id, markdown }] of chapters.entries()) {
        const text = readFileSync(join(dir, id), 'utf8');
        assert.ok(text === expected(markdown, live ? changes[0] : undefined, i), key + ' file ' + i);
      }
    }
    console.error('CLI dry runs and applied copy passed for ' + key);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
