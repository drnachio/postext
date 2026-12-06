// Key to paint on a chapter being written (#1792), in Chrome: `keys.html`
// on a long chapter and on a short one, typed into at 15 characters a
// second.
//   node e2e/keys.mjs [--chars 200] [--per-second 15] [--throttle 1]
// CHROME names the browser; else the installed Google Chrome. STILLS
// names a folder for a page painted by area and the same page painted
// whole. `--throttle
// 4` slows the page's thread four times (the worker's is not slowed). Exits 1 when a
// key was lost, when a forecast was not the build, or when a page painted
// by area is not, pixel by pixel, the page painted whole.
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { writeFileSync } from 'node:fs';
import { createServer } from 'vite';
import puppeteer from 'puppeteer-core';

const here = path.dirname(fileURLToPath(import.meta.url));
const CHROME = process.env.CHROME
  ?? (process.platform === 'darwin' ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
    : process.platform === 'win32' ? 'C:/Program Files/Google/Chrome/Application/chrome.exe' : '/usr/bin/google-chrome');
const arg = (name, fallback) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? fallback : Number(process.argv[i + 1]);
};
const chars = arg('--chars', 200);
const perSecond = arg('--per-second', 15);
const throttle = arg('--throttle', 1);

const CHAPTERS = [
  { book: 'hongloumeng', chapter: 'chapters/en/028-chapter.md', locale: 'en' },
  { book: 'senales', chapter: 'chapters/es/07-quien-contamina-paga.md', locale: 'es' },
];

const repo = path.resolve(here, '../../..');
const server = await createServer({
  root: here,
  logLevel: 'error',
  define: { __PRESETS__: JSON.stringify(path.join(repo, 'apps/web/public/presets')) },
  server: { port: 0, fs: { allow: [repo] } },
});
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--force-device-scale-factor=2', ...(process.env.CI ? ['--no-sandbox'] : [])] });

const sorted = (xs) => [...xs].sort((a, b) => a - b);
const pct = (xs, p) => (xs.length === 0 ? 0 : sorted(xs)[Math.min(xs.length - 1, Math.floor(xs.length * p))]);
const ms = (x) => x.toFixed(1);
const line = (xs) => `median ${ms(pct(xs, 0.5))}, p95 ${ms(pct(xs, 0.95))}, most ${ms(pct(xs, 1))} ms`;

let failed = false;
try {
  for (const { book, chapter, locale } of CHAPTERS) {
    const open = async (compare) => {
      const page = await browser.newPage();
      page.on('pageerror', (e) => { failed = true; console.log('page error:', e.message); });
      await page.setViewport({ width: 900, height: 760, deviceScaleFactor: 2 });
      await page.goto(`${url}keys.html?book=${book}&chapter=${encodeURIComponent(chapter)}&locale=${locale}${compare ? '&compare=1' : ''}`, { waitUntil: 'networkidle0' });
      await page.waitForFunction(() => window.ready === true, { timeout: 120_000 });
      return page;
    };
    const compared = await open(true);
    const checked = await compared.evaluate(() => window.keys.verify(42));
    await compared.close();
    const page = await open(false);
    if (throttle > 1) {
      const client = await page.createCDPSession();
      await client.send('Emulation.setCPUThrottlingRate', { rate: throttle });
    }
    const pages = await page.evaluate(() => window.keys.pages);
    console.log(`${book}, ${chapter}: ${pages} pages${throttle > 1 ? `, the page's thread slowed ${throttle} times` : ''}`);

    console.log(`  one key at a time: ${checked.ahead} of ${checked.keys} laid out ahead, ${checked.wrongAhead} of them not the build; ${checked.pagesCompared} pages painted by area compared with the page painted whole, ${checked.pixelsDiffering} pixels differing`);
    if (checked.box) console.log(`    first on page ${checked.box.pageIndex + 1}, key ${checked.box.key + 1}: pixels ${checked.box.x0},${checked.box.y0} to ${checked.box.x1},${checked.box.y1}`);
    if (process.env.STILLS && checked.stills) {
      for (const [name, data] of Object.entries(checked.stills)) writeFileSync(path.join(process.env.STILLS, `${book}-${name}.png`), Buffer.from(data.split(',')[1], 'base64'));
    }
    if (checked.wrongAhead > 0 || checked.pixelsDiffering > 0) failed = true;

    const paints = await page.evaluate(() => window.keys.paintTimes());
    console.log(`  painting a paragraph's area: ${line(paints.area)}; the whole page: ${line(paints.whole)}`);

    const run = await page.evaluate((n, rate) => window.keys.type(n, rate), chars, perSecond);
    const ahead = run.keys.filter((k) => !k.refused);
    const waited = run.keys.filter((k) => k.refused);
    const why = new Map();
    for (const k of waited) why.set(k.refused, (why.get(k.refused) ?? 0) + 1);
    console.log(`  ${run.keys.length} characters at ${perSecond} a second: ${ahead.length} laid out ahead (${(100 * ahead.length / run.keys.length).toFixed(1)} %), ${waited.length} waited for the build (${[...why].map(([r, n]) => `${n} ${r}`).join(', ') || 'none'}); ${run.lost ? 'KEYS LOST' : 'none lost'}`);
    console.log(`    laid out ahead, key to painted: ${line(ahead.map((k) => k.toPaintMs))} (the forecast ${line(ahead.map((k) => k.aheadMs))}; its painting ${line(ahead.map((k) => k.paintMs))})`);
    console.log(`    laid out ahead, key to the frame after: ${line(ahead.map((k) => k.toFrameMs))}`);
    if (waited.length > 0) console.log(`    waited for the build, key to painted: ${line(waited.map((k) => k.toPaintMs))}; to the frame after: ${line(waited.map((k) => k.toFrameMs))}`);
    console.log(`    every key, key to painted: ${line(run.keys.map((k) => k.toPaintMs))}`);
    const sent = run.builds.filter((b) => b.pagesSent !== undefined);
    console.log(`    ${run.builds.length} builds on the worker: in the worker ${line(run.builds.map((b) => b.workerMs))}, asked to answered ${line(run.builds.map((b) => b.ms))}; passes ${line(run.builds.map((b) => b.passes)).replace(/ ms$/, '')}; pages that crossed ${sent.length ? `${(sent.reduce((a, b) => a + b.pagesSent, 0) / sent.length).toFixed(1)} of ${run.pages} a build` : 'all'}`);
    if (run.lost) failed = true;
    await page.close();
  }
} finally {
  await browser.close();
  await server.close();
}
process.exit(failed ? 1 : 0);
