// Check the native labels against the installed 1.x language catalogue.
// Run from a checkout with the compatibility package built. This generator
// is never run by Cargo and refuses to replace an existing reference.
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { readFileSync, writeFileSync } from 'node:fs';
import { strict as assert } from 'node:assert';

const resolve = createRequire(new URL('../../../packages/postext-cli/package.json', import.meta.url)).resolve;
const { defaultTableContinuationStrings: strings } = await import(pathToFileURL(resolve('postext')).href);
const data = new URL('../../crates/engine/data/', import.meta.url);
const tags = new Set(['en', 'zh-hans', 'zh-hant', 'sr-latn', 'grc']);
for (const file of ['resources/tableStyle', 'text/latinLanguageStrings', 'text/indicLanguageStrings', 'text/seaLanguageStrings']) {
  const text = readFileSync(new URL('../../../packages/postext/src/defaults/'+file+'.ts', import.meta.url), 'utf8');
  for (const [, language] of text.matchAll(/\b([a-z]{2,3}):\s*[\[{'"]/g)) tags.add(language);
}
const rows = [...tags].sort().map(key => {
  const { continuesMarker, continuedSuffix } = strings(key);
  if (key !== 'en' && continuesMarker === strings('en').continuesMarker && continuedSuffix === strings('en').continuedSuffix) return '';
  assert(!/[\t\n]/.test(continuesMarker + continuedSuffix));
  return [key, continuesMarker, continuedSuffix].join('\t') + '\n';
}).filter(Boolean);
const target = new URL('continuations.tsv', data);
assert(rows.length >= 35);
if (process.argv.includes('--write')) writeFileSync(target, rows.join(''), { flag: 'wx' });
else assert.equal(readFileSync(target,'utf8'), rows.join(''));
console.log(rows.length, 'continuation labels and suffixes');
