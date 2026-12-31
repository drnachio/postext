// From the root: node rust/migration/measure-tree.mjs ENGINE.wasm BOOK.postext [repeats]
// Measure PVDT encoding and crossing the WASM boundary, without the cost of
// the renderer, worker or fixture comparison. Run each book in a new process.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [wasm, project, count = '7'] = process.argv.slice(2);
const runs = Number(count);
assert(Number.isSafeInteger(runs) && runs > 0);
const require = createRequire(resolve('packages/postext-cli/package.json'));
const { SessionLibrary } = await import(pathToFileURL(require.resolve('postext/session')).href);
const { instance } = await WebAssembly.instantiate(readFileSync(wasm));
const bytes = () => instance.exports.memory.buffer.byteLength;
const session = new SessionLibrary(instance.exports).session();
const digest = data => createHash('sha256').update(data).digest('hex');
try {
  session.bundledFonts();
  session.open(readFileSync(project), { kind: 'bundle', name: basename(project) });
  const { pages } = session.compose();
  const before = bytes();
  const begin = performance.now();
  const first = session.documentTree();
  const firstMs = performance.now() - begin;
  const after = bytes();
  const sha256 = digest(first);
  const samples = [];
  for (let i = 0; i < runs; i++) {
    const start = performance.now();
    const frame = session.documentTree();
    samples.push(performance.now() - start);
    assert.equal(digest(frame), sha256);
  }
  console.log(JSON.stringify({ wasm: basename(wasm), book: basename(project), pages, size: first.byteLength, sha256,
    before, after, end: bytes(), firstMs, samples, peakKiB: process.resourceUsage().maxRSS }));
} finally {
  session.close();
}
