// Whole builds of Enter and the join on the page's thread (#1847), in
// headless Chrome, on one chapter: `aheadWhole.html` opens it as
// `keysBook.ts` does (`book`, `chapter`, `locale` in the query).
//   node e2e/bench/aheadWhole.mjs '<query>' [profile]
// Query modes: none, a whole build against one with tapes (`createLayoutTapes`)
// after Enter and the join at a place on each page; `ahead=1`,
// `createLayoutAhead().edit` timed for each and the keys within the 14 ms
// budget; `stages=1` and `aheadStages=1`, the build's stages; `ab=1`, a
// whole build with and without its content warnings (`warnings: false`);
// `profile=record|plain|resume|ahead` with a second argument, a CPU
// profile (`PROFILE_OUT=file` writes it). `rounds=N` repeats each.
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import puppeteer from 'puppeteer-core';
const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../../..');
const q = process.argv[2] || 'book=bundles/postext-guide.postext&chapter=4&locale=en';
const server = await createServer({ root: here, logLevel: 'error', define: { __PRESETS__: JSON.stringify(path.join(root, 'apps/web/public/presets')) }, server: { port: 0, fs: { allow: [root] } } });
await server.listen();
const browser = await puppeteer.launch({ executablePath: process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true });
const page = await browser.newPage();
page.on('pageerror', (e) => console.log('page error', e.message));
await page.goto(`${server.resolvedUrls.local[0]}aheadWhole.html?${q}`);
const prof = process.argv[3];
if (prof) {
  await page.waitForFunction(() => window.go, { timeout: 600_000, polling: 100 });
  const cdp = await page.target().createCDPSession();
  await cdp.send('Profiler.enable');
  await cdp.send('Profiler.setSamplingInterval', { interval: 100 });
  await cdp.send('Profiler.start');
  await page.evaluate(() => { window.started = true; });
  await page.waitForFunction(() => window.result, { timeout: 600_000, polling: 100 });
  const { profile } = await cdp.send('Profiler.stop');
  if (process.env.PROFILE_OUT) (await import('node:fs')).writeFileSync(process.env.PROFILE_OUT, JSON.stringify(profile));
  const self = new Map();
  const byId = new Map(profile.nodes.map((n) => [n.id, n]));
  const dt = profile.timeDeltas; let total = 0;
  profile.samples.forEach((id, i) => { const n = byId.get(id); const key = `${n.callFrame.functionName || '(anon)'} ${n.callFrame.url.split('/').slice(-2).join('/')}:${n.callFrame.lineNumber}`; self.set(key, (self.get(key) ?? 0) + dt[i]); total += dt[i]; });
  console.log('total ms', (total / 1000).toFixed(0));
  const parent = new Map(); for (const n of profile.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
  const incl = new Map();
  profile.samples.forEach((id, i) => { const seen = new Set(); for (let at = id; at !== undefined; at = parent.get(at)) { const n = byId.get(at); const key = `${n.callFrame.functionName || '(anon)'} ${n.callFrame.url.split('/').slice(-1)[0]}`; if (seen.has(key)) continue; seen.add(key); incl.set(key, (incl.get(key) ?? 0) + dt[i]); } });
  console.log('-- inclusive');
  for (const [k, v] of [...incl].sort((a, b) => b[1] - a[1]).filter(([k]) => /passTape|passReuse|passSetups|passRejoin|passMade|pass\.js|drivers|passTapes|passRenumber/.test(k)).slice(0, 40)) console.log((v / 1000).toFixed(1).padStart(8), k);
  for (const [k, v] of [...self].sort((a, b) => b[1] - a[1]).slice(0, 30)) console.log((v / 1000).toFixed(1).padStart(8), k);
  await browser.close(); await server.close(); process.exit(0);
}
await page.waitForFunction(() => window.result, { timeout: 600_000, polling: 500 });
const rows = await page.evaluate(() => window.result);
if (rows[0]?.lean !== undefined) { for (const r of rows) console.log(`page ${r.page + 1}/${r.of}: enter ${r.base.toFixed(2)} -> ${r.lean.toFixed(2)}   join ${r.joinBase.toFixed(2)} -> ${r.joinLean.toFixed(2)}`); const m = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)]; console.log(`MEDIAN enter ${m(rows.map((r) => r.base)).toFixed(2)} -> ${m(rows.map((r) => r.lean)).toFixed(2)}  join ${m(rows.map((r) => r.joinBase)).toFixed(2)} -> ${m(rows.map((r) => r.joinLean)).toFixed(2)}`); process.exit(0); }
if (rows[0]?.k) { for (const r of rows) console.log(r.k.padEnd(20), r.v.toFixed(2)); process.exit(0); }
if (rows[0]?.whole !== undefined) {
  for (const r of rows) console.log(`page ${r.page + 1}/${r.of}: enter ${r.enter.toFixed(1)} join ${r.join.toFixed(1)} plain build ${r.plain.toFixed(1)} whole ${r.whole}`);
  // Every Enter and join timed: their median, and how many fit the
  // budget of a whole build on the page's thread (14 ms).
  const keys = rows.flatMap((r) => r.keys).sort((a, b) => a - b);
  console.log(`KEYS ${keys.length}: median ${keys[Math.floor(keys.length / 2)].toFixed(2)} ms, within 14 ms ${keys.filter((t) => t <= 14).length}`);
  process.exit(0);
}
for (const r of rows) console.log(`page ${r.page + 1}/${r.of}: plain ${r.plain.toFixed(1)}  record ${r.record.toFixed(1)}  enter ${r.enter.toFixed(1)}  join ${r.join.toFixed(1)}  startedAt ${JSON.stringify(r.stats.startedAt)} kept ${JSON.stringify(r.stats.pagesKept)} taken ${JSON.stringify(r.stats.pagesTaken)} reasons ${JSON.stringify(r.stats.reasons)}`);
await browser.close(); await server.close();
