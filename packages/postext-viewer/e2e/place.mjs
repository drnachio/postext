// Page names and attributes, reveal when out of view, the scroll as a
// place, zoom keys and the stylesheet (#1798).
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const near = (x, y, by = 0.75) => Math.abs(x - y) <= by;

export async function placeChecks({ open, step, stills }) {
  const page = await open('place.html');
  const inPage = (fn, ...args) => page.evaluate(`(${fn})(window.e2e, ...${JSON.stringify(args)})`);
  const events = (type, viewer) => inPage((e, t, v) => e.log.filter((l) => l.type === t && (!v || l.viewer === v)).map((l) => l.event), type, viewer);
  const clear = () => inPage((e) => { e.log.length = 0; e.asked.length = 0; e.keys.length = 0; });
  const frames = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(null)))));
  const attr = (id, i, name) => page.$eval(`#${id} .pv-page[data-page="${i}"]`, (el, n) => el.getAttribute(n), name);
  const still = async (name) => {
    if (!stills) return;
    mkdirSync(stills, { recursive: true });
    await page.screenshot({ path: path.join(stills, name) });
  };
  const n = await inPage((e) => e.pages);

  await step('a page is named by its printed label, or by a function of the page', async () => {
    assert.equal(await attr('a', 0, 'aria-label'), `Page i, 1 of ${n}`);
    assert.equal(await attr('a', 1, 'aria-label'), `Page ii, 2 of ${n}`);
    assert.equal(await attr('a', 2, 'aria-label'), `Page 3, 3 of ${n}`);
    assert.equal(await attr('b', 1, 'aria-label'), `Page 2 of ${n}`);
    await inPage((e) => e.b.setOptions({ labels: { page: (p, i, count) => `${p.pageLabel} (${i + 1}/${count})` } }));
    assert.equal(await attr('b', 1, 'aria-label'), `ii (2/${n})`);
    await inPage((e) => e.b.setOptions({ labels: undefined }));
    assert.equal(await attr('b', 1, 'aria-label'), `Page 2 of ${n}`);
  });

  await step('what pageAttributes says stays on a page across documents, and follows the function', async () => {
    const read = (i) => page.$eval(`#a .pv-page[data-page="${i}"]`, (el) => ({ side: el.dataset.side, label: el.dataset.label, current: el.getAttribute('aria-current'), classes: el.className, role: el.getAttribute('role') }));
    assert.deepEqual(await read(0), { side: 'right', label: 'i', current: '', classes: 'pv-page e2e-first', role: 'img' });
    assert.deepEqual(await read(1), { side: 'left', label: 'ii', current: null, classes: 'pv-page', role: 'img' });
    // The host's own attribute on the element, and the element itself.
    await page.evaluate(() => {
      const el = window.e2e.a.pageElement(1);
      el.setAttribute('data-mine', 'kept');
      window.second = el;
    });
    await clear();
    await inPage((e) => e.edit('Before sunrise the yard is still. '));
    await frames();
    const count = await inPage((e) => e.a.document.pages.length);
    assert.deepEqual((await inPage((e) => e.asked)).slice().sort((x, y) => x - y), Array.from({ length: count }, (_, i) => i));
    assert.deepEqual(await read(0), { side: 'right', label: 'i', current: '', classes: 'pv-page e2e-first', role: 'img' });
    assert.deepEqual(await read(1), { side: 'left', label: 'ii', current: null, classes: 'pv-page', role: 'img' });
    assert.equal(await page.evaluate(() => window.e2e.a.pageElement(1) === window.second && window.second.dataset.mine), 'kept');
    // Another function: what it no longer says goes, what the viewer owns stays.
    await inPage((e) => e.a.setOptions({ pageAttributes: (p, i) => ({ 'data-n': i + 1, class: i === 1 ? 'e2e-second' : '', role: 'button', 'data-page': 99 }) }));
    const now = await page.$eval('#a .pv-page[data-page="1"]', (el) => ({ n: el.dataset.n, side: el.dataset.side ?? null, classes: el.className, role: el.getAttribute('role'), mine: el.dataset.mine }));
    assert.deepEqual(now, { n: '2', side: null, classes: 'pv-page e2e-second', role: 'img', mine: 'kept' });
    assert.equal(await page.$eval('#a .pv-page[data-page="0"]', (el) => el.className), 'pv-page');
    await inPage((e) => e.a.setOptions({ pageAttributes: e.sides }));
    assert.deepEqual(await read(0), { side: 'right', label: 'i', current: '', classes: 'pv-page e2e-first', role: 'img' });
    // A function that throws is told, and the pages stand.
    await clear();
    await inPage((e) => e.b.setOptions({ pageAttributes: (p, i) => { if (i === 1) throw new Error('no dress'); return { 'data-ok': true }; } }));
    const errors = await events('error', 'b');
    assert.equal(errors.length, 1);
    assert.equal(errors[0].pageIndex, 1);
    assert.equal(await attr('b', 2, 'data-ok'), '');
    await inPage((e) => e.b.setOptions({ pageAttributes: undefined }));
    assert.equal(await attr('b', 2, 'data-ok'), null);
  });

  await step('a die-cut page carries data-cut and has no box of its own behind it', async () => {
    const look = (i) => page.$eval(`#a .pv-page[data-page="${i}"]`, (el) => {
      const cs = getComputedStyle(el);
      return { cut: el.getAttribute('data-cut'), background: cs.backgroundColor, shadow: cs.boxShadow === 'none' ? 'none' : 'some' };
    });
    assert.deepEqual(await look(0), { cut: null, background: 'rgb(255, 255, 255)', shadow: 'some' });
    assert.deepEqual(await look(1), { cut: 'holes', background: 'rgba(0, 0, 0, 0)', shadow: 'some' });
    await inPage((e) => e.a.goToPage(2));
    await frames();
    await frames();
    assert.deepEqual(await look(2), { cut: 'outline', background: 'rgba(0, 0, 0, 0)', shadow: 'none' });
    // The painting has nothing where the die went through: the viewer's
    // background shows there.
    const alpha = (i, fx, fy) => page.$eval(`#a .pv-page[data-page="${i}"] canvas`, (c, x, y) => c.getContext('2d').getImageData(Math.floor(c.width * x), Math.floor(c.height * y), 1, 1).data[3], fx, fy);
    assert.equal(await alpha(1, 0.5, 330 / 1750), 0);
    assert.equal(await alpha(1, 0.5, 0.8), 255);
    assert.equal(await alpha(2, 0.005, 0.004), 0);
    assert.equal(await alpha(2, 0.5, 0.5), 255);
    await inPage((e) => e.a.goToPage(1));
    await frames();
    await frames();
    await still('place-cut.png');
    await inPage((e) => e.a.goToPage(0));
    await frames();
  });

  await step('inside a named region of the host the viewers add no landmark, and every stop has a name', async () => {
    // The mark where its words are in the text as it is now.
    await inPage((e) => e.a.setAnnotations([{ id: 'h', kind: 'highlight', range: e.at('lifting each lid') }]));
    const roots = await page.$$eval('.postext-viewer', (els) => els.map((el) => ({ role: el.getAttribute('role'), label: el.getAttribute('aria-label'), tab: el.tabIndex })));
    assert.deepEqual(roots, [{ role: null, label: null, tab: 0 }, { role: null, label: null, tab: -1 }]);
    // The accessibility tree as Chrome builds it.
    const tree = await page.accessibility.snapshot({ interestingOnly: false });
    const all = [];
    const walk = (node, inside) => {
      const here = inside || (node.role === 'region' && node.name === 'Proof');
      all.push({ ...node, children: undefined, inside: here });
      for (const child of node.children ?? []) walk(child, here);
    };
    walk(tree, false);
    const landmarks = all.filter((x) => ['region', 'main', 'navigation', 'complementary', 'banner', 'contentinfo', 'form', 'search'].includes(x.role));
    assert.deepEqual(landmarks.map((x) => `${x.role}:${x.name}`), ['region:Proof']);
    const images = all.filter((x) => x.role === 'image' || x.role === 'img');
    const shown = await page.$$eval('.pv-page', (els) => els.length);
    assert.equal(images.length, shown);
    assert.ok(images.every((x) => x.inside && /^Page /.test(x.name)), JSON.stringify(images.slice(0, 3)));
    const buttons = all.filter((x) => x.role === 'button' && x.inside);
    assert.deepEqual(buttons.map((x) => x.name), ['Highlight: lifting each lid']);
    // No name on an element without a role, and no id twice.
    const stray = await page.evaluate(() => ({
      named: [...document.querySelectorAll('#panel [aria-label]:not([role]):not(button)')].length,
      ids: (() => { const ids = [...document.querySelectorAll('[id]')].map((el) => el.id); return ids.length - new Set(ids).size; })(),
      live: [...document.querySelectorAll('#panel [aria-live]')].map((el) => el.getAttribute('aria-live')),
    }));
    assert.deepEqual(stray, { named: 0, ids: 0, live: ['polite', 'polite'] });
    // Tab: the first viewer is a stop, then its mark; the second viewer is not one.
    await page.focus('#before');
    const stops = [];
    for (let k = 0; k < 3; k++) {
      await page.keyboard.press('Tab');
      stops.push(await page.evaluate(() => { const el = document.activeElement; return el.closest('#a') ? `a:${el.className}` : el.closest('#b') ? `b:${el.className}` : el.tagName; }));
    }
    assert.deepEqual(stops, ['a:postext-viewer', 'a:pv-mark', 'BODY']);
    // A press still gives the second one the focus, for its keys.
    const box = await page.$eval('#b .pv-page[data-page="0"]', (el) => { const r = el.getBoundingClientRect(); return { x: r.x + 30, y: r.y + 30 }; });
    await page.mouse.click(box.x, box.y);
    assert.equal(await page.evaluate(() => document.activeElement === window.e2e.b.element), true);
    // And back to a region with its name, live.
    await inPage((e) => e.b.setOptions({ landmark: true, focusable: true, labels: { viewer: 'Second proof' } }));
    assert.deepEqual(await page.$eval('#b .postext-viewer', (el) => ({ role: el.getAttribute('role'), label: el.getAttribute('aria-label'), tab: el.tabIndex })), { role: 'region', label: 'Second proof', tab: 0 });
    await inPage((e) => e.b.setOptions({ landmark: false, focusable: false, labels: undefined }));
  });

  await step('reveal with `nearest` leaves a place in view alone, and scrolls by the least for one out of view', async () => {
    const view = () => page.$eval('#a .pv-scroll', (el) => ({ top: el.scrollTop, left: el.scrollLeft, height: el.clientHeight, width: el.clientWidth }));
    /** The first line of a range, in px of the view. */
    const lineOf = (word) => inPage((e, w) => {
      const r = e.a.rangeRects(e.at(w))[0];
      const box = e.a.scrollElement.getBoundingClientRect();
      const p = e.a.pageToClient(r.pageIndex, r.rect.x, r.rect.y);
      return { top: p.y - box.top, bottom: p.y - box.top + r.rect.height * e.a.zoom, left: p.x - box.left, right: p.x - box.left + r.rect.width * e.a.zoom, pageIndex: r.pageIndex };
    }, word);
    await inPage((e) => e.a.goToPage(0));
    await frames();
    let before = await view();
    assert.equal(await inPage((e) => e.a.revealRange(e.at('lifting each lid'), { block: 'nearest' })), true);
    assert.equal((await view()).top, before.top);
    // As before 0.3 without `block`: a third of the way down, in view or not.
    await inPage((e) => e.a.revealRange(e.at('lifting each lid')));
    let line = await lineOf('lifting each lid');
    const v = await view();
    assert.ok(near(line.top, v.height / 3) || v.top === 0, `${line.top} of ${v.height}`);
    // Below the view: its foot comes to the foot, a margin apart.
    await inPage((e) => e.a.goToPage(0));
    assert.equal(await inPage((e) => e.a.revealRange(e.at('Part 14.'), { block: 'nearest' })), true);
    line = await lineOf('Part 14.');
    assert.ok(near(line.bottom, v.height - 24), `${line.bottom} of ${v.height}`);
    // Above it: its head to the head.
    await inPage((e) => e.a.goToPage(e.a.document.pages.length - 1));
    await inPage((e) => e.a.revealRange(e.at('Part 14.'), { block: 'nearest' }));
    line = await lineOf('Part 14.');
    assert.ok(near(line.top, 24), String(line.top));
    before = await view();
    await inPage((e) => e.a.revealRange(e.at('Part 14.'), { block: 'nearest' }));
    assert.equal((await view()).top, before.top);
    await inPage((e) => e.a.revealRange(e.at('Part 14.'), { block: 'center' }));
    line = await lineOf('Part 14.');
    assert.ok(near((line.top + line.bottom) / 2, v.height / 2), String(line.top));
    await inPage((e) => e.a.revealRange(e.at('Part 14.'), { block: 'start' }));
    line = await lineOf('Part 14.');
    assert.ok(near(line.top, 24), String(line.top));
    assert.equal(await inPage((e) => e.a.revealRange({ start: 10 ** 7, end: 10 ** 7 + 3 }, { block: 'nearest' })), false);

    // Pages wider than the view: across too, when asked.
    await inPage((e) => e.a.setZoom(0.8));
    await frames();
    await page.$eval('#a .pv-scroll', (el) => { el.scrollLeft = 0; });
    await inPage((e) => e.a.revealRange(e.at('wants more room'), { block: 'nearest' }));
    assert.equal((await view()).left, 0);
    const word = 'keeps its cluster';
    await inPage((e, w) => e.a.revealRange(e.at(w), { block: 'nearest', inline: 'nearest' }), word);
    line = await lineOf(word);
    const wide = await view();
    assert.ok(line.left >= 0 && line.right <= wide.width && line.top >= 0 && line.bottom <= wide.height, JSON.stringify(line));

    // A place with no text in it: the line a caret there stands on.
    await inPage((e) => e.a.goToPage(0));
    const offset = await inPage((e) => e.at('Part 17.').start);
    assert.equal(await inPage((e, o) => e.a.revealOffset(o, { block: 'nearest', inline: 'nearest' }), offset), true);
    line = await lineOf('Part 17.');
    assert.ok(line.top >= 0 && line.bottom <= wide.height && line.left >= 0 && line.left <= wide.width, JSON.stringify(line));
    before = await view();
    await inPage((e, o) => e.a.revealOffset(o, { block: 'nearest', inline: 'nearest' }), offset);
    assert.deepEqual(await view(), before);
    await inPage((e) => e.a.setZoom('fit-width'));
    await inPage((e) => e.a.goToPage(0));
    await frames();
  });

  await step('two viewers stay at the same place through scrollPosition while one is scrolled and zoomed', async () => {
    assert.equal(await page.evaluate(() => window.e2e.a.scrollElement === document.querySelector('#a .pv-scroll')), true);
    await inPage((e) => e.b.setZoom(0.22));
    await inPage((e) => e.link(true));
    await frames();
    await clear();
    const places = () => inPage((e) => ({ a: e.a.scrollPosition, b: e.b.scrollPosition, za: e.a.zoom, zb: e.b.zoom }));
    const same = async (what) => {
      const p = await places();
      assert.equal(p.a.pageIndex, p.b.pageIndex, `${what}: ${JSON.stringify(p)}`);
      assert.ok(Math.abs(p.a.fraction - p.b.fraction) < 0.004, `${what}: ${JSON.stringify(p)}`);
      return p;
    };
    const overA = await page.$eval('#a', (el) => { const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; });
    const overB = await page.$eval('#b', (el) => { const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; });
    await page.mouse.move(overA.x, overA.y);
    for (let k = 0; k < 6; k++) {
      await page.mouse.wheel({ deltaY: 310 });
      await frames();
    }
    await sleep(120);
    let p = await same('the first scrolled');
    assert.ok(p.a.pageIndex >= 2, JSON.stringify(p));
    // What the second did was an answer, and it passed nothing back.
    const fromB = await events('scroll', 'b');
    assert.ok(fromB.length > 0 && fromB.every((x) => x.set), JSON.stringify(fromB.slice(0, 3)));
    assert.ok((await events('scroll', 'a')).every((x) => !x.set));
    const last = fromB.at(-1);
    assert.equal(last.scrollTop, await page.$eval('#b .pv-scroll', (el) => el.scrollTop));
    assert.deepEqual(last.position, p.b);
    // The second one zoomed: both stay, the first does not move.
    const topA = await page.$eval('#a .pv-scroll', (el) => el.scrollTop);
    await inPage((e) => e.b.setZoom(0.4));
    await frames();
    await sleep(120);
    p = await same('the second zoomed');
    assert.ok(near(await page.$eval('#a .pv-scroll', (el) => el.scrollTop), topA, 1.5));
    await still('place-linked.png');
    // The second scrolled: the first follows.
    await page.mouse.move(overB.x, overB.y);
    for (let k = 0; k < 4; k++) {
      await page.mouse.wheel({ deltaY: -180 });
      await frames();
    }
    await sleep(120);
    p = await same('the second scrolled');
    // Nothing goes on between them once both are there.
    await clear();
    await sleep(200);
    assert.equal((await events('scroll')).length, 0);
    // A position set to where the view is does nothing.
    await inPage((e) => { e.a.scrollPosition = e.a.scrollPosition; });
    await sleep(60);
    assert.equal((await events('scroll')).length, 0);
    // A new layout: the place holds on both.
    await inPage((e) => e.edit('Before sunrise the yard is still and the grass is wet. '));
    await frames();
    await sleep(120);
    await same('a new layout');
    await inPage((e) => e.link(false));
    // Set by hand: half way down the fourth page.
    await inPage((e) => { e.a.scrollPosition = { pageIndex: 3, fraction: 0.5 }; });
    const half = await page.evaluate(() => {
      const box = window.e2e.a.scrollElement.getBoundingClientRect();
      const r = window.e2e.a.pageElement(3).getBoundingClientRect();
      return (box.top - r.top) / r.height;
    });
    assert.ok(Math.abs(half - 0.5) < 0.002, String(half));
    assert.deepEqual(await inPage((e) => e.a.scrollPosition.pageIndex), 3);
  });

  await step('zoomchange says what caused it; zoomKeys: false leaves the keys to the page; the wheel zooms about the pointer when asked', async () => {
    const mod = process.platform === 'darwin' ? 'Meta' : 'Control';
    await inPage((e) => { e.a.goToPage(0); e.b.goToPage(0); e.a.setZoom(0.3); });
    await frames();
    await clear();
    await inPage((e) => e.a.setZoom(0.32));
    assert.deepEqual((await events('zoomchange', 'a')).map((x) => x.source), ['api']);
    await page.$eval('#a .postext-viewer', (el) => el.focus());
    await page.keyboard.down(mod);
    await page.keyboard.press('=');
    await page.keyboard.up(mod);
    let changes = await events('zoomchange', 'a');
    assert.deepEqual(changes.map((x) => x.source), ['api', 'keyboard']);
    assert.ok(near(changes[1].zoom, 0.4, 1e-9));
    assert.deepEqual((await inPage((e) => e.keys)).filter((k) => k.key === '='), [{ key: '=', prevented: true }]);
    // Left to the page.
    await clear();
    await inPage((e) => e.a.setOptions({ zoomKeys: false }));
    const keydown = (key) => page.evaluate((k, m) => {
      const ev = new KeyboardEvent('keydown', { key: k, ctrlKey: m === 'Control', metaKey: m === 'Meta', bubbles: true, cancelable: true });
      window.e2e.a.element.dispatchEvent(ev);
      return ev.defaultPrevented;
    }, key, mod);
    assert.equal(await keydown('='), false);
    assert.equal(await keydown('-'), false);
    assert.equal((await events('zoomchange', 'a')).length, 0);
    await inPage((e) => e.a.setOptions({ zoomKeys: true }));
    assert.equal(await keydown('-'), true);
    assert.deepEqual((await events('zoomchange', 'a')).map((x) => x.source), ['keyboard']);
    // The viewer's box changes size under a fitted zoom.
    await inPage((e) => e.a.setZoom('fit-width'));
    await frames();
    await clear();
    await page.$eval('#a', (el) => { el.style.width = '380px'; });
    await page.waitForFunction(() => window.e2e.log.some((l) => l.type === 'zoomchange' && l.viewer === 'a'));
    assert.deepEqual((await events('zoomchange', 'a')).map((x) => x.source), ['resize']);
    await page.$eval('#a', (el) => { el.style.width = ''; });
    await frames();
    await frames();
    // The wheel with Ctrl: the first viewer asked for it.
    await clear();
    const at = await page.$eval('#a', (el) => { const r = el.getBoundingClientRect(); return { x: r.x + 140, y: r.y + 260 }; });
    const under = () => inPage((e, p) => e.a.clientToPage(p.x, p.y), at);
    const was = await under();
    const zoomWas = await inPage((e) => e.a.zoom);
    const wheel = (id, deltaY) => page.evaluate((i, p, d) => {
      const ev = new WheelEvent('wheel', { deltaY: d, ctrlKey: true, clientX: p.x, clientY: p.y, bubbles: true, cancelable: true });
      document.querySelector(`#${i} .pv-track`).dispatchEvent(ev);
      return ev.defaultPrevented;
    }, id, at, deltaY);
    assert.equal(await wheel('a', -40), true);
    await frames();
    const zoomed = await events('zoomchange', 'a');
    assert.deepEqual(zoomed.map((x) => x.source), ['wheel']);
    assert.ok(near(zoomed[0].zoom / zoomWas, Math.exp(0.4), 1e-6));
    const now = await under();
    assert.equal(now.pageIndex, was.pageIndex);
    assert.ok(near(now.x, was.x, 3) && near(now.y, was.y, 3), `${JSON.stringify(was)} → ${JSON.stringify(now)}`);
    // Without Ctrl it scrolls; in a viewer that did not ask, the gesture is the page's.
    assert.equal(await page.evaluate((p) => {
      const ev = new WheelEvent('wheel', { deltaY: 30, clientX: p.x, clientY: p.y, bubbles: true, cancelable: true });
      document.querySelector('#a .pv-track').dispatchEvent(ev);
      return ev.defaultPrevented;
    }, at), false);
    const zb = await inPage((e) => e.b.zoom);
    assert.equal(await wheel('b', -40), false);
    assert.equal(await inPage((e) => e.b.zoom), zb);
    await inPage((e) => e.b.setOptions({ zoomWheel: true }));
    assert.equal(await wheel('b', -40), true);
    assert.deepEqual((await events('zoomchange', 'b')).map((x) => x.source), ['wheel']);
  });

  await step('the style element carries the nonce', async () => {
    const style = await page.$eval('#postext-viewer-style', (el) => ({ nonce: el.nonce, tag: el.tagName, count: document.querySelectorAll('#postext-viewer-style').length }));
    assert.deepEqual(style, { nonce: 'e2e', tag: 'STYLE', count: 1 });
  });
  await page.close();

  const own = await open('place.html?styles=own');
  await step('with injectStyles: false the viewer adds no style element and the host\'s copy lays the pages out', async () => {
    const got = await own.evaluate(() => ({
      injected: !!document.getElementById('postext-viewer-style'),
      styles: document.querySelectorAll('style').length,
      position: getComputedStyle(document.querySelector('.pv-page')).position,
      scroll: getComputedStyle(document.querySelector('.pv-scroll')).overflowY,
      cut: getComputedStyle(document.querySelector('#a .pv-page[data-page="1"]')).backgroundColor,
    }));
    assert.deepEqual(got, { injected: false, styles: 2, position: 'absolute', scroll: 'auto', cut: 'rgba(0, 0, 0, 0)' });
  });
  await own.close();
}
