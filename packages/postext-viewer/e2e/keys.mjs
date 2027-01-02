// Key to paint on a chapter being written (#1792), in Chrome, on a long
// chapter and on a short one typed into at 15 characters a second:
// `keys.html` (the engine's pieces alone, a key is a call) and
// `keysEditor.html` (the page editor, real key events).
//   node e2e/keys.mjs [--chars 200] [--per-second 15] [--throttle 1] [--breaks 12] [--rest 0]
// Then Enter and the key that joins two paragraphs again (#1803), in
// `keysBreaks.html`, `--breaks` of each at five places of each chapter and
// of a short one whose links print as codes; `--breaks-only` runs nothing
// else and `--letters-only` runs the letters alone, `--chapter
// book:file:locale` names one chapter for both, `--lever` has the page
// editor type into a paragraph column balancing set a line longer or
// shorter and tells those keys apart (#1824), `--start` has it type into
// the chapter's first paragraph and `--at 0.2` into one of the page a fifth
// of the way in, `--composed` runs the documents of
// composed pages in place of the chapters (a `book` that ends in
// `.postext` is a bundle under the site's `public`, its `file` the
// chapter's number from 0), `--writes change` has the page of the breaks
// write a count into its own DOM when the text changes and `--writes
// layout` when its layout comes, `--profile file.cpuprofile` writes a CPU
// profile of the page while the page editor takes its letters, `--rows`
// prints each key, and `--rest 800` has each key wait that many ms after
// the one before (past half a second the caret blinks when the key comes).
// Each Enter and join tells how long `setDocument` took; `--paint areas`
// has the pages paint the moves the layout ahead names as any other area,
// `--paint pages` one area a page round all it names, as before the moves
// (#1848); `--compare` compares the pages in view, once each key is
// painted and its layout back, with the same pages painted whole;
// `--view 1400x1000` sizes the page of the breaks.
// --require-native verifies that every measured build used Rust.
// CHROME names the browser; else the installed Google Chrome. STILLS
// names a folder for a page painted by area and the same page painted
// whole. `--throttle
// 4` slows the page's thread four times (the worker's is not slowed). Exits 1 when a
// key was lost, when a forecast was not the build, when a page painted by
// area is not, pixel by pixel, the page painted whole, or when the
// editor's caret is seen away from the last letter typed, or when an Enter
// and its join leave another text than the one before them.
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
const breaks = arg('--breaks', 12);
const breaksOnly = process.argv.includes('--breaks-only');
const lettersOnly = process.argv.includes('--letters-only');
const lever = process.argv.includes('--lever');
const atStart = process.argv.includes('--start');
/** `--at 0.2`: the letters go into a paragraph of the page that far into the chapter. */
const lettersAt = process.argv.includes('--at') ? process.argv[process.argv.indexOf('--at') + 1] : '';
const lettersWhere = atStart ? '&where=start' : lettersAt ? `&where=${lettersAt}` : '';
const composed = process.argv.includes('--composed');
const rest = arg('--rest', 0);
const profileTo = process.argv.includes('--profile') ? process.argv[process.argv.indexOf('--profile') + 1] : '';
const writes = process.argv.includes('--writes') ? process.argv[process.argv.indexOf('--writes') + 1] : '';
const paintMode = process.argv.includes('--paint') ? process.argv[process.argv.indexOf('--paint') + 1] : '';
const compare = process.argv.includes('--compare');
/** `--view 1400x1000`: the size of the breaks' page, in CSS px. */
const [viewWidth, viewHeight] = (process.argv.includes('--view') ? process.argv[process.argv.indexOf('--view') + 1] : '900x760').split('x').map(Number);
const named = process.argv.indexOf('--chapter');

const SENTENCE = 'the keeper of the light went down to the quay before the tide and counted the boats that had come in during the night, one by one, ';

/** The chapter `--chapter` names, for the letters and for the breaks. */
const NAMED = named >= 0
  ? [Object.fromEntries(process.argv[named + 1].split(':').map((v, i) => [['book', 'chapter', 'locale'][i], v]))]
  : undefined;
/** `--composed`: documents of composed pages (#1824). A Cookbook feature
 *  of five pages threaded through frames, which opens with one (the
 *  bundle names its faces and carries none: page and worker set it in the
 *  same fallback), and the guide's last chapter, three pages of flowing
 *  text and then a page of frames. */
const COMPOSED = [
  { book: 'cookbook/magazine-threaded-frames/en/magazine-threaded-frames.postext', chapter: '0', locale: 'en' },
  { book: 'bundles/postext-guide.postext', chapter: '19', locale: 'en' },
];
const CHAPTERS = NAMED ?? (composed ? COMPOSED : undefined) ?? [
  { book: 'hongloumeng', chapter: 'chapters/en/028-chapter.md', locale: 'en' },
  { book: 'senales', chapter: 'chapters/es/07-quien-contamina-paga.md', locale: 'es' },
];
/** Where Enter and the join are pressed: the chapters above, and six pages
 *  whose links print as codes beside their notes, with a box across the
 *  columns (four or five passes a build). */
const BREAK_CHAPTERS = NAMED ?? (composed ? COMPOSED : [...CHAPTERS, { book: 'senales', chapter: 'chapters/es/03-aire.md', locale: 'es' }]);

const repo = path.resolve(here, '../../..');
const server = await createServer({
  root: here,
  logLevel: 'error',
  define: { __PRESETS__: JSON.stringify(path.join(repo, 'apps/web/public/presets')) },
  // Keep the measured page alive through the last key, without live reload.
  server: { port: 0, hmr: false, watch: null, fs: { allow: [repo] } },
});
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--force-device-scale-factor=2', ...(process.env.CI ? ['--no-sandbox'] : [])] });

const sorted = (xs) => [...xs].sort((a, b) => a - b);
const pct = (xs, p) => (xs.length === 0 ? 0 : sorted(xs)[Math.min(xs.length - 1, Math.floor(xs.length * p))]);
const ms = (x) => x.toFixed(1);
const line = (xs) => xs.length === 0 ? 'no samples' : `median ${ms(pct(xs, 0.5))}, p95 ${ms(pct(xs, 0.95))}, p99 ${ms(pct(xs, 0.99))}, most ${ms(pct(xs, 1))} ms`;

let failed = false;

function workerDetails(builds, pages) {
  // Native replies carry a binary tree or patch. The pass and page
  // counters in the old host describe neither of those transfers.
  if (!builds.length) return 'no worker samples';
  if (builds.every((b) => b.engine === 'native')) return 'Rust worker';
  if (process.argv.includes('--require-native')) throw new Error('expected the Rust worker on every build');
  const sent = builds.map((b) => b.pagesSent ?? b.pages);
  return `passes ${line(builds.map((b) => b.passes)).replace(/ ms$/, '')}, ${(sent.reduce((a, n) => a + n, 0) / sent.length).toFixed(1)} of ${pages} pages crossing`;
}

/** Enter and the key that joins the two paragraphs again (#1803), in the
 *  page editor: before a word of a paragraph, at a paragraph's end and at
 *  the end of the chapter's last paragraph. Each key is held as a finger
 *  holds it, and the next comes at no fixed place of a frame. `everyTick`:
 *  on a page that asks for a frame on every tick, as one with an animation
 *  of its own does. */
async function breaksOn({ book, chapter, locale }, everyTick) {
  const page = await browser.newPage();
  page.on('pageerror', (e) => { failed = true; console.log('page error:', e.message); });
  await page.setViewport({ width: viewWidth, height: viewHeight, deviceScaleFactor: 2 });
  await page.goto(`${url}keysBreaks.html?book=${book}&chapter=${encodeURIComponent(chapter)}&locale=${locale}${everyTick ? '&frames=1' : ''}${writes ? `&writes=${writes}` : ''}${paintMode ? `&paint=${paintMode}` : ''}`, { waitUntil: 'networkidle0' });
  await page.waitForFunction(() => window.ready === true, { timeout: 120_000 });
  const compared = { keys: 0, pages: 0, pixels: 0, most: 0 };
  const { interval, pages } = await page.evaluate(() => ({ interval: window.keysBreaks.interval, pages: window.keysBreaks.pages }));
  const settle = () => page.waitForFunction(() => window.keysBreaks.idle(), { timeout: 30_000 });
  const wait = (from, to) => new Promise((r) => setTimeout(r, from + Math.random() * (to - from)));
  const press = async (key) => {
    if (rest > 0) await wait(rest, rest + 60);
    await page.keyboard.down(key);
    await wait(45, 75);
    await page.keyboard.up(key);
    await settle();
    if (compare) {
      // Once what a move left a fraction of a pixel off is painted again.
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 50)))));
      const c = await page.evaluate(() => window.keysBreaks.compare());
      compared.keys++;
      compared.pages += c.pages;
      compared.pixels += c.pixels;
      compared.most = Math.max(compared.most, c.most);
      if (c.pixels > 0) console.log(`      after ${key}: ${c.pixels} pixels of ${c.pages} pages differ from the pages painted whole, by ${c.most} at most`);
    }
    await wait(40, 90);
  };
  /** A text as a join leaves it: the blank lines between blocks counted as one. */
  const lines = (text) => text.replace(/\n+/g, '\n');
  const taken = [];
  for (const [where, share, joins] of [['middle', 0.2, 'Backspace'], ['middle', 0.5, 'Backspace'], ['middle', 0.8, 'Delete'], ['end', 0.5, 'Backspace'], ['last', 1, 'Backspace']]) {
    await page.evaluate((w, s) => window.keysBreaks.target(w, s), where, share);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    const at = await page.evaluate((w, s) => window.keysBreaks.target(w, s), where, share);
    await page.mouse.click(at.x, at.y);
    // The frame the press asked for (the caret) is run before the first
    // key: Chrome holds a worker's answer back while a frame asked for
    // before the key waits, and nobody types 2 ms after a press.
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    await wait(120, 160);
    const caret = await page.evaluate(() => [window.keysBreaks.caret, window.keysBreaks.place]);
    if (caret[0] !== caret[1]) { failed = true; console.log(`    ${where} at ${share}: the caret is at ${caret[0]}, not at ${caret[1]}`); continue; }
    const from = (await page.evaluate(() => window.keysBreaks.keys)).length;
    const before = await page.evaluate(() => window.keysBreaks.text);
    for (let n = 0; n < breaks; n++) {
      await press('Enter');
      // Delete joins from the end of the paragraph before the break.
      if (joins === 'Delete') { await page.keyboard.press('ArrowLeft'); await wait(40, 90); }
      await press(joins);
    }
    const all = await page.evaluate(() => window.keysBreaks.keys);
    taken.push({ where, share, joins, keys: all.slice(from) });
    const after = await page.evaluate(() => window.keysBreaks.text);
    if (lines(after) !== lines(before)) {
      failed = true;
      let i = 0;
      while (i < after.length && after[i] === before[i]) i++;
      console.log(`    ${where} at ${share}: after the last join ${JSON.stringify(before.slice(Math.max(0, i - 20), i + 20))} is ${JSON.stringify(after.slice(Math.max(0, i - 20), i + 20))}`);
    }
    if (all.length - from !== 2 * breaks) { failed = true; console.log(`    ${where} at ${share}: ${all.length - from} keys painted of ${2 * breaks}`); }
  }
  await page.close();
  if (compare) {
    console.log(`    compared after ${compared.keys} keys: ${compared.pixels} pixels of ${compared.pages} pages in view differ from the pages painted whole${compared.pixels ? `, by ${compared.most} at most` : ''}`);
    if (compared.pixels > 0) failed = true;
  }
  const told = (label, ks) => {
    if (ks.length === 0) return;
    const built = ks.filter((k) => k.workerMs !== undefined);
    const within = ks.filter((k) => k.screen <= 2 * interval + 0.5).length;
    const early = ks.filter((k) => k.early);
    if (early.length) console.log(`    ${label}: setDocument ${line(early.map((k) => k.set))}; ${early.reduce((a, k) => a + k.moves, 0)} moves (${early.reduce((a, k) => a + k.approximate, 0)} a fraction of a pixel off) and ${early.reduce((a, k) => a + k.areas - k.moves, 0)} areas painted`);
    console.log(`    ${label}: ${ks.filter((k) => k.early).length} of ${ks.length} shown ahead of their layout; key to the pages painted ${line(ks.map((k) => k.painted))}; on the screen ${line(ks.map((k) => k.screen))}, ${within} of ${ks.length} within two frames; the build ${line(built.map((k) => k.workerMs))} (${workerDetails(built, pages)}), with the page ${line(built.map((k) => k.back))} after the key`);
  };
  console.log(`  ${book}, ${chapter}, ${pages} pages: Enter and the key that joins again, ${breaks} of each at a place${everyTick ? ', on a page that asks for a frame every tick' : ''}${writes ? `, on a page that writes to its DOM on \`${writes}\`` : ''} (a frame is ${ms(interval)} ms):`);
  for (const t of taken) {
    const name = t.where === 'middle' ? `before a word, ${Math.round(t.share * 100)} % of the way` : t.where === 'end' ? 'at a paragraph\'s end, mid-chapter' : 'at the end of the last paragraph';
    told(`${name}, Enter`, t.keys.filter((k) => k.key === 'Enter'));
    told(`${name}, ${t.joins}`, t.keys.filter((k) => k.key === t.joins));
  }
  if (process.argv.includes('--rows')) {
    for (const t of taken) for (const k of t.keys) console.log(`      ${t.where} ${t.share} ${k.key}: painted ${ms(k.painted)}, on the screen ${ms(k.screen)}, the build ${ms(k.workerMs ?? 0)} (${k.engine === 'native' ? 'Rust worker' : `${k.passes} passes`}), asked ${ms(k.toPost ?? 0)}, with the page ${ms(k.back ?? 0)}, the page free ${ms(k.free ?? 0)}, given ${ms(k.given)}${k.tapes ? `; passes ${k.tapes}` : ''}`);
  }
  const every = taken.flatMap((t) => t.keys);
  told('every Enter', every.filter((k) => k.key === 'Enter'));
  told('every join', every.filter((k) => k.key !== 'Enter'));
  return pages;
}

try {
  for (const { book, chapter, locale } of breaksOnly ? [] : CHAPTERS) {
    const open = async (compare) => {
      const page = await browser.newPage();
      page.on('pageerror', (e) => { failed = true; console.log('page error:', e.message); });
      if (process.env.KEYS_DEBUG) { page.on('console', (m) => console.log('console:', m.text().slice(0, 400))); page.on('requestfailed', (r) => console.log('request failed:', r.url())); page.on('response', (r) => { if (r.status() >= 400) console.log('response', r.status(), r.url()); }); }
      await page.setViewport({ width: 900, height: 760, deviceScaleFactor: 2 });
      await page.goto(`${url}keys.html?book=${book}&chapter=${encodeURIComponent(chapter)}&locale=${locale}${compare ? '&compare=1' : ''}${lettersWhere}`, { waitUntil: 'networkidle0' });
      await page.waitForFunction(() => window.ready === true, { timeout: Number(process.env.KEYS_READY_MS ?? 120_000) });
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
    for (const at of checked.wrongAt) console.log(`    not the build (the build / laid out ahead): ${at}`);
    if (checked.wrongAhead > 0 || checked.pixelsDiffering > 0) failed = true;

    const run = await page.evaluate((n, rate) => window.keys.type(n, rate), chars, perSecond);
    const ahead = run.keys.filter((k) => !k.refused);
    const waited = run.keys.filter((k) => k.refused);
    const paints = await page.evaluate(() => window.keys.paintTimes());
    if (paints) console.log(`  painting ${paints.regions} areas of a key: ${line(paints.area)}; the whole page: ${line(paints.whole)}`);
    else console.log('  no forecast painted on the edited page during typing');
    // Both default chapters exercise forecasting. Named chapters and
    // composed frames may legitimately require the worker on every key.
    if (!NAMED && !composed && (!checked.pagesCompared || !paints)) {
      console.error(`  incomplete forecast coverage for ${book}`);
      failed = true;
    }
    const why = new Map();
    for (const k of waited) why.set(k.refused, (why.get(k.refused) ?? 0) + 1);
    console.log(`  ${run.keys.length} characters at ${perSecond} a second: ${ahead.length} laid out ahead (${(100 * ahead.length / run.keys.length).toFixed(1)} %), ${waited.length} waited for the build (${[...why].map(([r, n]) => `${n} ${r}`).join(', ') || 'none'}); ${run.lost ? 'KEYS LOST' : 'none lost'}`);
    console.log(`    laid out ahead, key to painted: ${line(ahead.map((k) => k.toPaintMs))} (the forecast ${line(ahead.map((k) => k.aheadMs))}; its painting ${line(ahead.map((k) => k.paintMs))})`);
    console.log(`    laid out ahead, key to the frame after: ${line(ahead.map((k) => k.toFrameMs))}`);
    if (waited.length > 0) console.log(`    waited for the build, key to painted: ${line(waited.map((k) => k.toPaintMs))}; to the frame after: ${line(waited.map((k) => k.toFrameMs))}`);
    console.log(`    every key, key to painted: ${line(run.keys.map((k) => k.toPaintMs))}`);
    console.log(`    ${run.builds.length} builds on the worker: in the worker ${line(run.builds.map((b) => b.workerMs))}, asked to answered ${line(run.builds.map((b) => b.ms))}; ${workerDetails(run.builds, run.pages)}`);
    const incomplete = run.keys.filter((k) => !(k.toPaintMs > 0 && k.toFrameMs > 0)).length;
    if (run.lost || run.keys.length !== chars || incomplete || !run.builds.length) {
      console.error(`  expected ${chars} keys with worker builds, got ${run.keys.length} keys, ${incomplete} missing times and ${run.builds.length} builds`);
      failed = true;
    }
    await page.close();

    // The page editor, with real key events: with the paragraph laid out
    // ahead, and with every key waiting for its layout.
    for (const aheadOn of [true, false]) {
      const edited = await browser.newPage();
      edited.on('pageerror', (e) => { failed = true; console.log('page error:', e.message); });
      await edited.setViewport({ width: 900, height: 760, deviceScaleFactor: 2 });
      await edited.goto(`${url}keysEditor.html?book=${book}&chapter=${encodeURIComponent(chapter)}&locale=${locale}${aheadOn ? '' : '&ahead=0'}${lever ? '&lever=1' : ''}${lettersWhere}`, { waitUntil: 'networkidle0' });
      await edited.waitForFunction(() => window.ready === true, { timeout: 120_000 });
      const at = await edited.evaluate(() => window.keysEditor.target());
      await edited.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
      const pressed = await edited.evaluate(() => window.keysEditor.target());
      await edited.mouse.click(pressed.x ?? at.x, pressed.y ?? at.y);
      const caret = await edited.evaluate(() => [window.keysEditor.caret, window.keysEditor.place]);
      if (caret[0] !== caret[1]) { failed = true; console.log(`  page editor: the caret is at ${caret[0]}, not at ${caret[1]}`); }
      // The hand goes from the mouse to the keys: the editor readies the
      // caret's paragraph meanwhile (#1824).
      await new Promise((r) => setTimeout(r, 300));
      const typed = SENTENCE.repeat(Math.ceil(chars / SENTENCE.length)).slice(0, chars);
      // Where the page's thread spends the keys (`--profile`): samples 0.1 ms apart.
      const cdp = profileTo && aheadOn ? await edited.createCDPSession() : null;
      if (cdp) {
        await cdp.send('Profiler.enable');
        await cdp.send('Profiler.setSamplingInterval', { interval: 100 });
        await cdp.send('Profiler.start');
      }
      await edited.keyboard.type(typed, { delay: 1000 / perSecond });
      if (cdp) writeFileSync(profileTo, JSON.stringify((await cdp.send('Profiler.stop')).profile));
      const told = await edited.evaluate((t) => window.keysEditor.report(t), typed);
      const within = told.frames.filter((f) => f <= 1000 / 60 + 0.5).length;
      console.log(`  page editor, ${aheadOn ? 'paragraphs laid out ahead' : 'every key waits for its layout'}: ${told.keys} keys at ${perSecond} a second, key to the pages painted: median ${ms(pct(told.frames, 0.5))}, p95 ${ms(pct(told.frames, 0.95))}, p99 ${ms(pct(told.frames, 0.99))}, most ${ms(pct(told.frames, 1))} ms; ${within} of ${told.frames.length} within a frame (16.7 ms); ${told.layouts} layouts; ${told.lost || told.frames.length !== told.keys ? 'KEYS LOST' : 'none lost'}; the caret away from the last letter in ${told.caretAway} frames`);
      if (aheadOn) {
        const early = told.frames.filter((_, i) => told.early[i]);
        const late = told.frames.filter((_, i) => !told.early[i]);
        const of = (xs) => (xs.length === 0 ? 'none' : `${xs.length} keys, median ${ms(pct(xs, 0.5))}, p95 ${ms(pct(xs, 0.95))}, most ${ms(pct(xs, 1))} ms`);
        console.log(`    shown ahead of their layout: ${of(early)}; shown by their layout: ${of(late)}; the first key ${ms(told.frames[0])} ms`);
        // A key is painted by the first frame that starts once the pages
        // have its letter: the slowest of those shown ahead, by what they
        // waited for.
        const ahead = told.frames.map((painted, i) => ({ painted, given: told.given[i], reached: told.reached[i], began: told.began[i] })).filter((_, i) => told.early[i]).sort((a, b) => b.painted - a.painted);
        const slow = ahead.slice(0, Math.max(1, Math.ceil(ahead.length * 0.05)));
        if (ahead.length > 0) {
          console.log(`    shown ahead: the key's event reached the page median ${ms(pct(ahead.map((k) => k.reached), 0.5))}, p95 ${ms(pct(ahead.map((k) => k.reached), 0.95))} ms after the key; the pages were given the letter median ${ms(pct(ahead.map((k) => k.given - k.reached), 0.5))}, p95 ${ms(pct(ahead.map((k) => k.given - k.reached), 0.95))} ms after that; the frame that painted it began median ${ms(pct(ahead.map((k) => k.began - k.given), 0.5))}, p95 ${ms(pct(ahead.map((k) => k.began - k.given), 0.95))} ms later and ran median ${ms(pct(ahead.map((k) => k.painted - k.began), 0.5))}, p95 ${ms(pct(ahead.map((k) => k.painted - k.began), 0.95))} ms after it began`);
          console.log(`    the slowest ${slow.length} to be painted (the event reached the page + the letter given + the wait for a frame + the frame's start to its painting): ${slow.map((k) => `${ms(k.painted)} = ${ms(k.reached)} + ${ms(k.given - k.reached)} + ${ms(k.began - k.given)} + ${ms(k.painted - k.began)}`).join('; ')} ms`);
        }
        const waited = told.frames.map((painted, i) => ({ painted, given: told.given[i], began: told.began[i] })).filter((_, i) => !told.early[i]);
        if (waited.length > 0) console.log(`    shown by their layout: the pages were given the letter median ${ms(pct(waited.map((k) => k.given), 0.5))}, p95 ${ms(pct(waited.map((k) => k.given), 0.95))} ms after the key; the frame that painted it began median ${ms(pct(waited.map((k) => k.began - k.given), 0.5))}, p95 ${ms(pct(waited.map((k) => k.began - k.given), 0.95))} ms later and ran median ${ms(pct(waited.map((k) => k.painted - k.began), 0.5))} ms after it began: ${waited.map((k) => `${ms(k.painted)} = ${ms(k.given)} + ${ms(k.began - k.given)} + ${ms(k.painted - k.began)}`).join('; ')}`);
        console.log(`    the page written on, painted over by area key after key, against the same page painted whole: ${told.pixelsApart} pixels differing`);
        if (told.pixelsApart > 0) failed = true;
        if (lever) {
          const set = (ahead) => told.frames.filter((_, i) => told.levers[i] && told.early[i] === ahead);
          console.log(`    of them, in a paragraph a balancing lever had set: shown ahead of their layout: ${of(set(true))}; shown by their layout: ${of(set(false))}`);
        }
      }
      if (told.lost || told.keys !== chars || told.frames.length !== told.keys || told.caretAway > 0) failed = true;
      await edited.close();
    }
  }
  if (!lettersOnly) console.log('Enter and the key that joins two paragraphs again, in the page editor:');
  for (const where of lettersOnly ? [] : BREAK_CHAPTERS) {
    const pages = await breaksOn(where, false);
    // The same keys where the page's own frames hold the worker's answer
    // back: on the short chapters, whose builds are a few ms.
    if (pages < 12) await breaksOn(where, true);
  }
} finally {
  await browser.close();
  await server.close();
}
process.exit(failed ? 1 : 0);
