// Compare the recorded logical books with the installed embosser. The
// collector never writes fixtures. --report prints all differences without
// accepting a missing edition or a different result from the direct writer.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { gunzipSync } from 'node:zlib';
import { root, stampOf, work, writeModules } from './modules.mjs';
import { exported } from './installed.mjs';
import { select } from './coverage.mjs';
import { verifyRecording } from './replay.mjs';

const { values, positionals } = parseArgs({
  allowPositionals: true, options: {
    installed: { type: 'string' }, reference: { type: 'string' },
    replay: { type: 'boolean' }, report: { type: 'boolean' },
    details: { type: 'boolean' },
    history: { type: 'boolean' }, against: { type: 'string' },
  },
});
if (values.history) {
  assert.ok(values.replay && values.reference,
    '--history needs --replay and --reference DIR with the Sandbox citation provider');
}
if (values.against) assert.ok(values.history, '--against needs --history');
writeModules();
const { editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const names = select(editions(), positionals);
assert.ok(names.length, 'no editions');
// Use the original chapters and resources even after a release changes
// the source stamp. Check the complete recording before calling either writer.
if (values.replay) await verifyRecording(work, names);
const stamp = values.replay ? undefined : stampOf();
const dir = resolve(values.installed ?? join(root, 'packages/postext'));
const read = file => JSON.parse(readFileSync(file, 'utf8'));
async function referenceWriter() {
  if (!values.reference) return load('postext', 'braille/index');
  const folder = realpathSync(values.reference);
  assert.notEqual(folder, realpathSync(dir), 'choose two separate installations');
  const version = read(join(folder, 'package.json')).version;
  console.log(`Reference package: postext ${version}`);
  if (version.startsWith('1.')) {
    // The Sandbox registered this optional provider in the 1.x worker.
    // Register the same styles and locales on the installed copy too.
    const host = await import(exported(folder, '.'));
    const { createCiteprocEngine, STYLES, LOCALES } = await load('postext-citeproc', 'index');
    host.setCitationEngineLoader(async () => {
      host.registerCitationEngine(createCiteprocEngine({ styles: STYLES, locales: LOCALES }));
    });
  }
  return import(exported(folder, './braille'));
}
const trace = values.history
  ? await (await import('./braille-history.mjs')).history(values.reference, await load('postext', 'braille/index'))
  : null;
const reference = await referenceWriter();
const trial = await import(exported(dir, './braille'));
const { packagedLayoutModule } = await import(exported(dir, './worker'));
assert.ok(await packagedLayoutModule() instanceof WebAssembly.Module, 'expected a native build');
const same = { pages: 0, brf: 0, pef: 0, settings: 0, title: 0, lang: 0, warnings: 0, count: 0 };
let different = 0;
const meta = { duplex: true, identifier: 'Book & edition', date: '2026-12-30' };

for (const name of names) {
  const folder = join(work, 'cases', name);
  if (!values.replay) {
    const info = read(join(folder, 'info.json'));
    assert.equal(info.stamp, stamp, `${name}: stale recording, run run.mjs --only-record`);
  }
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
  if (trace) await trace.check(name, options, meta, expected, actual);
  const diff = [];
  for (const key of Object.keys(same)) {
    if (isDeepStrictEqual(expected[key], actual[key])) same[key]++;
    else diff.push(key);
  }
  if (diff.length) {
    different++;
    if (values.details) {
      let changed = 0;
      const examples = [];
      for (let p = 0; p < Math.max(old.pages.length, now.pages.length); p++) {
        const a = old.pages[p] ?? [], b = now.pages[p] ?? [];
        for (let r = 0; r < Math.max(a.length, b.length); r++) {
          if (a[r] === b[r]) continue;
          changed++;
          if (examples.length < 3) examples.push({ page: p + 1, row: r + 1, before: a[r], after: b[r] });
        }
      }
      const warnings = diff.includes('warnings') ? { before: old.warnings, after: now.warnings } : undefined;
      console.log(JSON.stringify({ name, changed, examples, warnings }));
    }
    const first = (old.pages.length >= now.pages.length ? old.pages : now.pages)
      .findIndex((_, i) => !isDeepStrictEqual(old.pages[i], now.pages[i]));
    console.log(`${name}: ${diff.join(', ')}${first < 0 ? '' : ', first different page ' + (first + 1)}`);
  }
}
console.log(`${names.length} editions, ${different} with differences. Equal fields: ${JSON.stringify(same)}`);
if (process.env.PEF) console.log(`${names.length} PEF files validated with RELAX NG`);
if (trace) {
  const report = trace.finish(names.length);
  if (values.against) assert.deepEqual(report, read(values.against), 'the archived or current results changed');
  else console.log(JSON.stringify(report));
}
if (different && !values.report) process.exitCode = 1;
