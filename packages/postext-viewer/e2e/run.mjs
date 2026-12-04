// End-to-end run of postext-viewer in Chrome (#1764): the page in this
// folder is served by Vite and driven with Puppeteer.
//   node e2e/run.mjs [screenshot.png]
// CHROME names the browser; else the installed Google Chrome.
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { createServer } from 'vite';
import puppeteer from 'puppeteer-core';

const here = path.dirname(fileURLToPath(import.meta.url));
const CHROME = process.env.CHROME
  ?? (process.platform === 'darwin' ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
    : process.platform === 'win32' ? 'C:/Program Files/Google/Chrome/Application/chrome.exe' : '/usr/bin/google-chrome');

const server = await createServer({ root: here, logLevel: 'error', server: { port: 0, fs: { allow: [path.resolve(here, '../../..')] } } });
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--force-device-scale-factor=2'] });
let failed = false;
const step = async (name, fn) => {
  try {
    await fn();
    console.log(`ok   ${name}`);
  } catch (e) {
    failed = true;
    console.log(`FAIL ${name}\n     ${e.message.split('\n').join('\n     ')}`);
  }
};
try {
  const page = await browser.newPage();
  page.on('pageerror', (e) => console.log('page error:', e.message));
  await page.setViewport({ width: 900, height: 760, deviceScaleFactor: 2 });
  await page.goto(url, { waitUntil: 'networkidle0' });
  await page.waitForFunction(() => window.e2e?.log.some((l) => l.type === 'render'), { timeout: 60_000 });
  const events = (type) => page.evaluate((t) => window.e2e.log.filter((l) => l.type === t).map((l) => l.event), type);
  const clear = () => page.evaluate(() => { window.e2e.log.length = 0; });
  /** The viewport point of a Markdown offset's caret, a little inside the line. */
  const pointOf = (word, side) => page.evaluate((w, sd) => {
    const { viewer, at } = window.e2e;
    const r = viewer.rangeRects(at(w))[0];
    const x = sd === 'start' ? r.rect.x + 0.5 : r.rect.x + r.rect.width - 0.5;
    return viewer.pageToClient(r.pageIndex, x, r.rect.y + r.rect.height / 2);
  }, word, side);

  await step('makes a box per page and paints those in view', async () => {
    const n = await page.evaluate(() => ({ boxes: document.querySelectorAll('.pv-page').length, pages: window.e2e.pages, painted: document.querySelectorAll('.pv-page canvas').length }));
    assert.equal(n.boxes, n.pages);
    assert.ok(n.pages > 2, `pages ${n.pages}`);
    assert.ok(n.painted >= 2);
    const label = await page.$eval('.pv-page', (el) => el.getAttribute('aria-label'));
    assert.equal(label, `Page 1 of ${n.pages}`);
  });

  await step('listeners hear the opening page and zoom', async () => {
    assert.equal((await events('pagechange'))[0]?.pageIndex, 0);
    const zoom = await page.evaluate(() => window.e2e.viewer.zoom);
    assert.equal((await events('zoomchange'))[0]?.zoom, zoom);
  });

  await step('puts a labelled keyboard stop over each mark', async () => {
    const labels = await page.$$eval('.pv-mark', (els) => els.map((e) => e.getAttribute('aria-label')));
    assert.ok(labels.includes('Replacement: young bees'), labels.join(' | '));
    assert.ok(labels.includes('Note: Which queen?'));
    assert.ok(labels.includes('Highlight: walked the hives'));
  });

  await step('mounts and paints the host layer', async () => {
    assert.ok(await page.$('.pv-host[data-layer="pins"] .e2e-pin'));
  });

  await step('a drag selects a Markdown range', async () => {
    await clear();
    const a = await pointOf('hives at dawn', 'start');
    const b = await pointOf('hives at dawn', 'end');
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move((a.x + b.x) / 2, a.y, { steps: 4 });
    await page.mouse.move(b.x, b.y, { steps: 4 });
    await page.mouse.up();
    const [sel] = await events('select');
    assert.equal(sel?.text, 'hives at dawn');
    assert.ok((await events('selectionchange')).length >= 2);
    assert.match(await page.$eval('.pv-live', (e) => e.textContent), /13 characters selected/);
  });

  await step('copy puts the selected Markdown on the clipboard', async () => {
    const copied = await page.evaluate(() => {
      const data = new DataTransfer();
      const e = new ClipboardEvent('copy', { clipboardData: data, bubbles: true, cancelable: true });
      document.querySelector('.postext-viewer').dispatchEvent(e);
      return data.getData('text/plain');
    });
    assert.equal(copied, 'hives at dawn');
  });

  await step('Escape clears the selection', async () => {
    await page.focus('.postext-viewer');
    await page.keyboard.press('Escape');
    assert.equal(await page.evaluate(() => window.e2e.viewer.selection), null);
  });

  await step('a double click selects a word', async () => {
    await clear();
    const a = await pointOf('lifting', 'start');
    await page.mouse.click(a.x + 6, a.y, { count: 2 });
    const sel = await events('select');
    assert.equal(sel.at(-1)?.text, 'lifting');
  });

  await step('Shift + arrow moves the end of the selection', async () => {
    await page.focus('.postext-viewer');
    await page.keyboard.down('Shift');
    await page.keyboard.press('ArrowRight');
    await page.keyboard.up('Shift');
    assert.equal((await events('select')).at(-1)?.text, 'lifting ');
  });

  await step('a click reports the offset and the marks under it', async () => {
    await clear();
    const a = await pointOf('brood', 'start');
    await page.mouse.click(a.x + 4, a.y);
    const [click] = await events('click');
    const brood = await page.evaluate(() => window.e2e.at('brood'));
    assert.ok(click.offset >= brood.start && click.offset <= brood.end, `offset ${click.offset}`);
    assert.deepEqual(click.annotations, ['r1']);
    assert.equal((await events('annotationclick'))[0]?.id, 'r1');
  });

  await step('pageToClient and clientToPage agree', async () => {
    const back = await page.evaluate(() => {
      const v = window.e2e.viewer;
      const p = v.pageToClient(0, 120, 200);
      return v.clientToPage(p.x, p.y);
    });
    assert.equal(back.pageIndex, 0);
    assert.ok(Math.abs(back.x - 120) < 1e-6 && Math.abs(back.y - 200) < 1e-6);
  });

  await step('Page Down goes to the next page and reports it', async () => {
    await clear();
    await page.focus('.postext-viewer');
    await page.keyboard.press('PageDown');
    await page.waitForFunction(() => window.e2e.viewer.pageIndex === 1, { timeout: 5000 });
    assert.equal((await events('pagechange')).at(-1)?.pageIndex, 1);
  });

  await step('revealAnnotation scrolls a mark into view', async () => {
    await page.evaluate(() => window.e2e.viewer.goToPage(window.e2e.pages - 1));
    await page.waitForFunction(() => window.e2e.viewer.pageIndex > 1);
    assert.equal(await page.evaluate(() => window.e2e.viewer.revealAnnotation('r1')), true);
    await page.waitForFunction(() => window.e2e.viewer.pageIndex === 0, { timeout: 5000 });
  });

  await step('setZoom repaints at the new size', async () => {
    await clear();
    await page.evaluate(() => window.e2e.viewer.setZoom(1.5));
    assert.equal((await events('zoomchange'))[0]?.zoom, 1.5);
    await page.waitForFunction(() => window.e2e.log.some((l) => l.type === 'render'));
    const w = await page.$eval('.pv-page canvas', (c) => c.width);
    const pageW = await page.evaluate(() => window.e2e.viewer.document.pages[0].width);
    assert.equal(w, Math.round(pageW * 1.5 * 2));
  });

  await step('setAnnotations replaces the marks', async () => {
    await page.evaluate(() => window.e2e.viewer.setAnnotations([{ id: 'u1', kind: 'underline', range: window.e2e.at('keeper') }]));
    const ids = await page.$$eval('.pv-mark', (els) => els.map((e) => e.dataset.annotation));
    assert.deepEqual(ids, ['u1']);
  });

  const shot = process.argv[2];
  if (shot) {
    await page.evaluate(() => {
      const { viewer, at } = window.e2e;
      viewer.setZoom('fit-width');
      viewer.setAnnotations([
        { id: 'h1', kind: 'highlight', range: at('walked the hives') },
        { id: 'r1', kind: 'replace', range: at('brood'), text: 'young bees' },
        { id: 'n1', kind: 'note', range: at('queen'), label: 'Which queen?' },
        { id: 's1', kind: 'strike', range: at('low in the cold ') },
        { id: 'u1', kind: 'underline', range: at('cluster tight') },
      ]);
      viewer.setSelection(at('lifting each lid'));
      viewer.goToPage(0);
    });
    await new Promise((r) => setTimeout(r, 400));
    await page.screenshot({ path: shot });
    console.log(`screenshot ${shot}`);
  }
} finally {
  await browser.close();
  await server.close();
}
process.exit(failed ? 1 : 0);
