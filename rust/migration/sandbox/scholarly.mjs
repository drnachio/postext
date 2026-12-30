// Compare every field of the public record. Read the actual figure files
// in the Sandbox, including unused pictures in the resource catalog.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { root, work, writeModules } from './modules.mjs';
import { select } from './coverage.mjs';

const { values, positionals } = parseArgs({
  allowPositionals: true, options: { installed: { type: 'string' }, report: { type: 'boolean' } },
});
writeModules();
const { open, editions } = await import('./books.mjs');
const names = select(editions(), positionals);
assert.ok(names.length, 'no editions');

async function load(directory, native) {
  const local = createRequire(join(directory, 'package.json'));
  const entry = name => import(pathToFileURL(local.resolve(name)));
  const core = await entry('postext');
  if (native) {
    const { packagedLayoutModule } = await entry('postext/worker');
    assert.ok(await packagedLayoutModule() instanceof WebAssembly.Module, 'expected a native build');
  }
  // The citation engine is a sibling, not a dependency of the core package.
  const citeproc = createRequire(join(directory, '../postext-citeproc/package.json'));
  const styles = await import(pathToFileURL(citeproc.resolve('postext-citeproc')));
  core.registerCitationEngine(styles.createCiteprocEngine({ styles: styles.STYLES, locales: styles.LOCALES }));
  await core.initMathEngine();
  return entry('postext/jats');
}
const reference = await load(join(work, 'js/node_modules/postext'), false);
const trial = await load(resolve(values.installed ?? join(root, 'packages/postext')), true);

function fields(result) {
  const assets = result.assets.map(({ bytes, ...info }) => ({
    ...info, length: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex'),
  }));
  return { ...result, assets };
}
const totals = { records: 0, assets: 0, equal: 0, different: {} };
for (const name of names) {
  const book = await open(name);
  const bytes = new Map(book.blobs.map(({ fileId, bytes }) => [fileId, new Uint8Array(bytes)]));
  const options = {
    chapters: book.chapters.map(({ id, markdown }) => ({ id, markdown })),
    config: book.config.locale ? book.config : { ...book.config, locale: book.locale },
    resources: book.resources, resourceBytes: id => bytes.get(id),
  };
  for (const kind of ['jats', 'bits']) {
    const write = writer => kind === 'jats' ? writer.jatsDocument(options)
      : writer.bitsDocument({ ...options, title: book.summary.name });
    const before = fields(await write(reference));
    const after = fields(await write(trial));
    assert.ok(after.xml.startsWith('<?xml'), `${name}: missing ${kind} XML`);
    totals.records++;
    totals.assets += after.assets.length;
    const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
    const diff = [...keys].filter(key => !isDeepStrictEqual(before[key], after[key]));
    if (!diff.length) totals.equal++;
    else {
      console.log(`${name} ${kind}: ${diff.join(', ')}`);
      for (const key of diff) totals.different[key] = (totals.different[key] ?? 0) + 1;
    }
  }
}
console.log(JSON.stringify(totals));
if (!values.report && totals.records !== totals.equal) process.exitCode = 1;
