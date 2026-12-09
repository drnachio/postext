// Enter and the join laid out ahead as a host types (#1880), in headless
// Chrome or Firefox (`BROWSER=firefox`, `FIREFOX=path`):
//   node e2e/bench/typing.mjs '<query>'
// The query names the chapter as `keysBook.ts` reads it (`book`, `chapter`,
// `locale`), `rounds` (5) and `rest`, the idle milliseconds before each key
// (200). `builds=N` times N whole builds of the chapter instead.
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import puppeteer from 'puppeteer-core';
const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../../..');
const q = process.argv[2] || 'book=bundles/postext-guide.postext&chapter=4&locale=en';
const server = await createServer({ root: here, logLevel: 'error', define: { __PRESETS__: JSON.stringify(path.join(root, 'apps/web/public/presets')) }, server: { port: 0, fs: { allow: [root] } } });
await server.listen();
const firefox = process.env.BROWSER === 'firefox';
const browser = await puppeteer.launch(firefox
  ? { browser: 'firefox', executablePath: process.env.FIREFOX ?? '/Applications/Firefox.app/Contents/MacOS/firefox', headless: true }
  : { executablePath: process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true });
const page = await browser.newPage();
page.on('pageerror', (e) => console.log('page error', e.message));
await page.goto(`${server.resolvedUrls.local[0]}typing.html?${q}`);
await page.waitForFunction(() => window.result, { timeout: 600_000, polling: 500 });
const r = await page.evaluate(() => window.result);
if (r.times) {
  console.log(`${firefox ? 'Firefox' : 'Chrome'} ${await browser.version()}: whole builds ${r.times.map((t) => t.toFixed(1)).join(', ')} ms`);
  await browser.close(); await server.close(); process.exit(0);
}
console.log(`${firefox ? 'Firefox' : 'Chrome'} ${await browser.version()}: ${r.pages} pages, ${r.places} places, ${r.keys} keys, ${r.whole} laid out whole, ${JSON.stringify(r.reasons)}, edit median ${r.median.toFixed(2)} ms, p95 ${r.p95.toFixed(2)} ms`);
await browser.close(); await server.close();
