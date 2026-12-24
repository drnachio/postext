// Words of the index of a book in each language, read from the 1.x tables.
//   node --experimental-transform-types migration/index-words.mjs packages/postext/src > crates/engine/data/index-words.tsv
// Columns: language, see, see also, symbols, numbers and what follows the
// targets of a "see also".
import { existsSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
// The sources name each other by their compiled names.
registerHooks({
  resolve(name, context, next) {
    const url = name.startsWith('.') ? new URL(name.replace(/\.js$/, '.ts'), context.parentURL) : undefined;
    return url && existsSync(fileURLToPath(url)) ? { url: url.href, shortCircuit: true } : next(name, context);
  },
});
const { labelsFor } = await import(join(resolve(process.argv[2]), 'pipeline/contents/indexDirective/tree.ts'));
const letters = [...'abcdefghijklmnopqrstuvwxyz'];
const row = (w) => [w.see, w.seeAlso, w.symbols, w.numbers ?? '0–9', w.seeAlsoAfter ?? ''].join('\t');
const seen = new Set(['zh', 'no']);
const print = (key, tag) => { if (key === 'en' || row(labelsFor(tag)) !== row(labelsFor('en'))) console.log(`${key}\t${row(labelsFor(tag))}`); };
for (const a of letters) for (const b of letters) for (const c of ['', ...letters]) if (!seen.has(a + b + c)) print(a + b + c, a + b + c);
print('zh-hans', 'zh-Hans');
print('zh-hant', 'zh-Hant');
print('sr-latn', 'sr-Latn');
