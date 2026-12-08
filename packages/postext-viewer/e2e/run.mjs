// End-to-end run of postext-viewer in Chrome: the pages in this folder
// are served by Vite and driven with Puppeteer.
//   node e2e/run.mjs [screenshot.png]
// CHROME names the browser; else the installed Google Chrome. FRAMES
// names a folder for the frames seen across a relayout (#1789), STILLS
// one for stills of the caret (#1790). ONLY=caret runs one set of checks
// (reader, relayout, caret, select, live, place, facing, edit, moves, host).
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { createServer } from 'vite';
import puppeteer from 'puppeteer-core';
import { readerChecks } from './reader.mjs';
import { relayoutChecks } from './relayout.mjs';
import { caretChecks } from './caret.mjs';
import { selectChecks } from './select.mjs';
import { liveChecks } from './live.mjs';
import { placeChecks } from './place.mjs';
import { facingChecks } from './facing.mjs';
import { editChecks } from './edit.mjs';
import { movesChecks } from './moves/moves.mjs';
import { hostChecks } from './moves/host.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const CHROME = process.env.CHROME
  ?? (process.platform === 'darwin' ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
    : process.platform === 'win32' ? 'C:/Program Files/Google/Chrome/Application/chrome.exe' : '/usr/bin/google-chrome');

const repo = path.resolve(here, '../../..');
const server = await createServer({
  root: here,
  logLevel: 'error',
  define: { __PRESETS__: JSON.stringify(path.join(repo, 'apps/web/public/presets')) },
  server: { port: 0, fs: { allow: [repo] } },
});
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--force-device-scale-factor=2'] });
let failed = false;
const harness = {
  browser,
  shot: process.argv[2],
  frames: process.env.FRAMES,
  stills: process.env.STILLS,
  /** Open a page of this folder and wait for its first painting; at a
   *  device pixel ratio of 2 unless `dpr` names another. */
  async open(file, { dpr = 2 } = {}) {
    const page = await browser.newPage();
    page.on('pageerror', (e) => console.log('page error:', e.message));
    await page.setViewport({ width: 900, height: 760, deviceScaleFactor: dpr });
    await page.goto(url + file, { waitUntil: 'networkidle0' });
    await page.waitForFunction(() => window.e2e?.log.some((l) => l.type === 'render'), { timeout: 120_000 });
    return page;
  },
  async step(name, fn) {
    try {
      await fn();
      console.log(`ok   ${name}`);
    } catch (e) {
      failed = true;
      console.log(`FAIL ${name}\n     ${e.message.split('\n').join('\n     ')}`);
    }
  },
};
try {
  const only = process.env.ONLY;
  if (!only || only === 'reader') await readerChecks(harness);
  if (!only || only === 'relayout') await relayoutChecks(harness);
  if (!only || only === 'caret') await caretChecks(harness);
  if (!only || only === 'select') await selectChecks(harness);
  if (!only || only === 'live') await liveChecks(harness);
  if (!only || only === 'place') await placeChecks(harness);
  if (!only || only === 'facing') await facingChecks(harness);
  if (!only || only === 'edit') await editChecks(harness);
  if (!only || only === 'moves') await movesChecks(harness);
  if (!only || only === 'host') await hostChecks(harness);
} finally {
  await browser.close();
  await server.close();
}
process.exit(failed ? 1 : 0);
