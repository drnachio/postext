// Compare the recorded logical books with the installed embosser. The
// collector never writes fixtures. --report prints all differences without
// accepting a missing edition or a different result from the direct writer.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { gunzipSync } from 'node:zlib';
import { root, stampOf, work, writeModules } from './modules.mjs';
import { select } from './coverage.mjs';

const { values, positionals } = parseArgs({
  allowPositionals: true, options: { installed: { type: 'string' }, report: { type: 'boolean' } },
});
writeModules();
const { editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const names = select(editions(), positionals);
assert.ok(names.length, 'no editions');
const stamp = stampOf();
const reference = await load('postext', 'braille/index');
const dir = resolve(values.installed ?? join(root, 'packages/postext'));
const read = file => JSON.parse(readFileSync(file, 'utf8'));
const pkg = read(join(dir, 'package.json'));
assert.equal(pkg.name, 'postext');
const from = name => import(pathToFileURL(join(dir, pkg.exports[name].default)));
const trial = await from('./braille');
const { packagedLayoutModule } = await from('./worker');
assert.ok(await packagedLayoutModule() instanceof WebAssembly.Module, 'expected a native build');
const same = { pages: 0, brf: 0, pef: 0, settings: 0, title: 0, lang: 0, warnings: 0, count: 0 };
let different = 0;
const meta = { duplex: true, identifier: 'Book & edition', date: '2026-12-30' };

for (const name of names) {
  const folder = join(work, 'cases', name);
  const info = read(join(folder, 'info.json'));
  assert.equal(info.stamp, stamp, `${name}: stale recording, run run.mjs --only-record`);
  const c = JSON.parse(gunzipSync(readFileSync(join(folder, 'cases.json.gz'))));
  const book = c.builds.find(x => x.key.endsWith('/book/book')) ?? c.builds[0];
  const options = {
    chapters: c.chapters.map(({ id, markdown }) => ({ id, markdown })),
    config: c.rawConfig, resources: c.resources[book.resources], lang: c.rawConfig.locale ?? name.split('.').at(-1),
  };
  const old = await reference.renderToBrf(options);
  const now = await trial.renderToBrf(options);
  const direct = await trial.renderToPef(options, meta);
  assert.deepEqual(direct, {
    pef: trial.brailleToPef(now, meta), pageCount: now.pages.length,
    title: now.title, lang: now.lang, settings: now.settings, warnings: now.warnings,
  }, `${name}: direct PEF disagrees with the editable cells`);
  if (process.env.PEF) {
    const rng = resolve(process.env.PEF, 'pef-2008-1.rng');
    try {
      execFileSync('xmllint', ['--noout', '--nonet', '--relaxng', rng, '-'], {
        input: direct.pef, stdio: 'pipe',
      });
    } catch (cause) {
      throw new Error(`${name}: invalid PEF or unavailable schema: ${cause.stderr || cause.message}`, { cause });
    }
  }
  const expected = { ...old, pef: reference.brailleToPef(old, meta), count: old.pages.length };
  const actual = { ...now, pef: direct.pef, count: direct.pageCount };
  const diff = [];
  for (const key of Object.keys(same)) {
    if (isDeepStrictEqual(expected[key], actual[key])) same[key]++;
    else diff.push(key);
  }
  if (diff.length) {
    different++;
    const first = old.pages.findIndex((rows, i) => !isDeepStrictEqual(rows, now.pages[i]));
    console.log(`${name}: ${diff.join(', ')}${first < 0 ? '' : ', first different page ' + (first + 1)}`);
  }
}
console.log(`${names.length} editions, ${different} with differences. Equal fields: ${JSON.stringify(same)}`);
if (process.env.PEF) console.log(`${names.length} PEF files validated with RELAX NG`);
if (different && !values.report) process.exitCode = 1;
