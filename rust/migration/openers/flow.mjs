import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { cases, resources } from './flow-cases.mjs';

const require = createRequire(new URL('../../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext'), word = await load('postext/word');
assert.equal(p.activeEngineKind(), process.env.POSTEXT_ENGINE);
const out = process.argv[2];
mkdirSync(out);
const save = (path, data) => writeFileSync(join(out, path), data, {flag: 'wx'});
const requests = [], receipt = [];
for (const test of cases(process.argv.includes('--details'))) {
  const { config, files, id, ...source } = test;
  const { chapters } = source;
  for (const variant of ['formatted', 'semantic']) {
    const name = id + '-' + variant;
    const exportId = 'flow-' + name;
    const run = onWarning => word.semanticDocx({
      ...source, config, resourceBytes: resources, exportId,
      design: variant === 'semantic' ? 'plain' : 'book', onWarning,
    });
    const warnings = [];
    const bytes = await run(w => warnings.push(w.code));
    assert.deepEqual(bytes, await run(() => {}), name);
    const result = word.applyDocxEdits(bytes, { chapters });
    assert.equal(result.changed, false, name);
    assert.deepEqual(result.chapters.map(c => c.markdown), chapters.map(c => c.markdown), name);
    save(name + '.docx', bytes);
    requests.push({ ...test, variant, id: name, exportId });
    receipt.push({ id: name, warnings });
  }
}
save('requests', requests.map(row => JSON.stringify(row)).join('\n') + '\n');
save('reports.json', JSON.stringify(receipt) + '\n');
console.log(requests.length, 'deterministic flow controls, original source retained');
