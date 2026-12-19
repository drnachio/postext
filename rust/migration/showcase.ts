// Run with the CLI workspace's Bun. Check which backend actually answered.
import { strict as assert } from 'node:assert';
import { join } from 'node:path';
import { createRequire } from 'node:module';
import { Options } from '../../packages/postext-cli/src/args';
import { Reporter } from '../../packages/postext-cli/src/log';
import { openBook } from '../../packages/postext-cli/src/session';
import { layOut } from '../../packages/postext-cli/src/layout';
import { vdtHash } from '../../packages/postext-cli/scripts/vdtHash';

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const p = await import(require.resolve('postext'));
const start = performance.now();
await import('../../packages/postext-cli/src/env');
const backend = p.activeEngineKind();
assert.equal(backend, process.env.POSTEXT_ENGINE);
const init = performance.now() - start;
const preset = process.argv[2]!;
const path = join(import.meta.dir, '../../apps/web/public/presets', preset);
const opts = new Options({offline: true});
const reporter = new Reporter('quiet', true);
const opening = performance.now();
const {book, fonts} = await openBook({command: 'check', inputs: [path], opts, reporter});
const open = performance.now() - opening;
const cache = p.createMeasurementCache();
const timings = [];
let hash, pages;
for (let i = 0; i < Number(process.argv[3] ?? 4); ++i) {
  const t = performance.now();
  const result = await layOut(book, opts, reporter, cache, fonts);
  timings.push(+(performance.now() - t).toFixed(3));
  const next = vdtHash(result.docs);
  if (hash) assert.equal(hash, next, 'warm layout changed');
  hash = next;
  pages = result.pageCount;
}
console.log(JSON.stringify({version:p.POSTEXT_VERSION, runtime:Bun.version, backend, preset, init, open,
  chapters:book.chapters.length, pages, timings, hash, rss:process.memoryUsage().rss}));
