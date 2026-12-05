// Options on a live viewer, repaint, and layers that stay mounted (#1797):
// an input inside a mount keeps the focus and its text while the document
// is laid out again, the zoom changes and marks are set; a mount in
// screen px; what a layer of 0.2 still gets; `setOptions`, `repaint`, and
// a painter that throws.
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function liveChecks({ open, step, stills }) {
  const page = await open('live.html');
  const inPage = (fn, ...args) => page.evaluate(`(${fn})(window.e2e, ...${JSON.stringify(args)})`);
  const events = (type) => inPage((e, t) => e.log.filter((l) => l.type === t).map((l) => l.event), type);
  const clear = () => inPage((e) => { e.log.length = 0; e.calls.update.length = 0; e.calls.mount.length = 0; e.calls.off.length = 0; e.calls.painted.length = 0; });
  const calls = () => inPage((e) => e.calls);
  const frames = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(null)))));
  /** The input of page 0: which one it is, what it holds, whether it has the focus. */
  const input = () => page.evaluate(() => {
    const el = document.querySelector('.pv-page[data-page="0"] .e2e-input');
    return el ? { stamp: el.dataset.stamp, value: el.value, focused: document.activeElement === el, host: el.parentElement.dataset.layer } : null;
  });
  const stampOf = (selector) => page.$eval(`.pv-page[data-page="0"] ${selector}`, (el) => el.dataset.stamp);
  const rect = (selector) => page.$eval(selector, (el) => {
    const r = el.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  });

  await step('an input in a mount keeps the focus and its text across a new layout, a zoom and new marks', async () => {
    const box = await rect('.pv-page[data-page="0"] .e2e-input');
    await page.mouse.click(box.x + 20, box.y + box.height / 2);
    await page.keyboard.type('a note');
    const first = await input();
    assert.deepEqual({ value: first.value, focused: first.focused }, { value: 'a note', focused: true });
    // Typing in a mount is the mount's: the viewer asked for no selection.
    assert.equal((await events('selectionrequest')).length, 0);
    await clear();
    const still = async (what) => {
      await frames();
      const now = await input();
      assert.deepEqual(now, first, `after ${what}`);
    };
    // The first page's text changes: the page is painted again, the mount stands.
    await inPage((e) => e.edit('Before sunrise. '));
    await still('a new layout');
    assert.ok((await events('documentchange')).at(-1).repainted.includes(0));
    let c = await calls();
    assert.deepEqual(c.mount.filter((m) => m.startsWith('form')), []);
    assert.ok(c.update.some((u) => u.layer === 'form' && u.pageIndex === 0 && u.revision === 1), JSON.stringify(c.update));
    await page.keyboard.type(' more');
    first.value = 'a note more';
    await clear();
    const zoom = await inPage((e) => { e.viewer.setZoom(e.viewer.zoom * 1.3); return e.viewer.zoom; });
    await still('a zoom');
    c = await calls();
    assert.ok(c.update.some((u) => u.layer === 'form' && u.pageIndex === 0 && Math.abs(u.zoom - zoom) < 1e-9));
    await clear();
    await inPage((e) => e.viewer.setAnnotations([{ id: 'h', kind: 'highlight', range: e.at('walked the hives') }]));
    await still('new marks');
    await inPage((e) => e.viewer.setMarkdown(e.md()));
    await still('the Markdown set');
    await inPage((e) => e.viewer.refreshLayers());
    await still('refreshLayers');
    await inPage((e) => e.edit('Before sunrise. ', [{ id: 'h', kind: 'highlight', range: e.at('lifting each lid') }]));
    await still('a new layout with other marks');
    c = await calls();
    assert.deepEqual(c.mount.filter((m) => m.startsWith('form')), []);
    assert.deepEqual(c.off, []);
    assert.ok(c.update.filter((u) => u.layer === 'form' && u.pageIndex === 0).length >= 3);
    if (stills) {
      mkdirSync(stills, { recursive: true });
      await page.screenshot({ path: path.join(stills, 'live-input.png') });
    }
  });

  await step('a layer without `update` is mounted again where 0.2 did, and left alone by a zoom or another layer', async () => {
    const before = await stampOf('.e2e-plain');
    await clear();
    await inPage((e) => e.viewer.setAnnotations([]));
    const again = await stampOf('.e2e-plain');
    assert.notEqual(again, before);
    assert.ok((await calls()).mount.includes('plain:0'));
    await clear();
    await inPage((e) => e.viewer.setZoom(e.viewer.zoom / 1.3));
    await frames();
    assert.equal(await stampOf('.e2e-plain'), again);
    const form = await stampOf('.e2e-input');
    const off = await inPage((e) => {
      window.offLayer = e.viewer.addLayer({ id: 'extra', mount(el) { el.appendChild(Object.assign(document.createElement('u'), { className: 'e2e-extra' })); } });
      return true;
    });
    assert.ok(off);
    assert.ok(await page.$('.pv-page[data-page="0"] .pv-host[data-layer="extra"] .e2e-extra'));
    assert.equal(await stampOf('.e2e-plain'), again);
    assert.equal(await stampOf('.e2e-input'), form);
    await page.evaluate(() => window.offLayer());
    assert.equal(await page.$('.pv-host[data-layer="extra"]'), null);
    assert.equal(await stampOf('.e2e-plain'), again);
    assert.deepEqual((await calls()).mount.filter((m) => !m.startsWith('extra')), []);
    // The mounts stand in the layers' order.
    const order = await page.$$eval('.pv-page[data-page="0"] > .pv-host', (els) => els.map((el) => el.dataset.layer));
    assert.deepEqual(order, ['form', 'plain', 'screen']);
  });

  await step('a mount in screen px is the page\'s box, and nothing in it is scaled', async () => {
    const measure = async () => {
      const zoom = await inPage((e) => e.viewer.zoom);
      const pageBox = await rect('.pv-page[data-page="0"]');
      const host = await rect('.pv-page[data-page="0"] .pv-host[data-layer="screen"]');
      const dot = await rect('.pv-page[data-page="0"] .e2e-dot');
      const tag = await rect('.pv-page[data-page="0"] .e2e-plain');
      const at = await inPage((e) => e.viewer.pageToClient(0, 300, 300));
      const vars = await page.$$eval('.pv-page[data-page="0"] > .pv-host', (els) => els.map((el) => Number(el.style.getPropertyValue('--pv-zoom'))));
      return { zoom, pageBox, host, dot, tag, at, vars };
    };
    for (const z of [0.5, 0.9]) {
      await inPage((e, zz) => e.viewer.setZoom(zz), z);
      await frames();
      const m = await measure();
      assert.equal(m.zoom, z);
      for (const k of ['x', 'y', 'width', 'height']) assert.ok(Math.abs(m.host[k] - m.pageBox[k]) < 0.01, `${k} at ${z}`);
      // 20 px on screen at any zoom, over the same point of the sheet.
      assert.ok(Math.abs(m.dot.width - 20) < 0.01 && Math.abs(m.dot.height - 20) < 0.01);
      assert.ok(Math.abs(m.dot.x + 10 - m.at.x) < 0.01 && Math.abs(m.dot.y + 10 - m.at.y) < 0.01);
      // A page mount's px are the sheet's.
      assert.ok(Math.abs(m.tag.width - 40 * z) < 0.01);
      assert.deepEqual(m.vars, [z, z, z]);
    }
  });

  await step('the host\'s own pointer-events hold inside a mount, and a layer may draw past the page\'s edge', async () => {
    // A zoom with room beside the page.
    await inPage((e) => e.viewer.setZoom(0.5));
    await frames();
    const got = await page.evaluate(() => {
      const first = document.querySelector('.pv-page[data-page="0"]');
      const through = first.querySelector('.e2e-through');
      const dot = first.querySelector('.e2e-dot');
      const beside = first.querySelector('.e2e-beside');
      const centre = (el) => { const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; };
      const hit = (el) => document.elementFromPoint(...centre(el));
      return {
        through: getComputedStyle(through).pointerEvents,
        dot: getComputedStyle(dot).pointerEvents,
        host: getComputedStyle(through.parentElement).pointerEvents,
        underThrough: hit(through) === through,
        underDot: hit(dot) === dot,
        besideLeftOfPage: beside.getBoundingClientRect().right <= first.getBoundingClientRect().left,
        underBeside: hit(beside) === beside,
        scrollWidth: document.querySelector('.pv-scroll').scrollWidth,
        clientWidth: document.querySelector('.pv-scroll').clientWidth,
      };
    });
    assert.deepEqual({ through: got.through, dot: got.dot, host: got.host }, { through: 'none', dot: 'auto', host: 'none' });
    assert.equal(got.underThrough, false);
    assert.equal(got.underDot, true);
    assert.ok(got.besideLeftOfPage && got.underBeside, JSON.stringify(got));
    assert.equal(got.scrollWidth, got.clientWidth);
    if (stills) await page.screenshot({ path: path.join(stills, 'live-screen.png') });
  });

  await step('setOptions paints again only for what changed; repaint paints a page or the window', async () => {
    await inPage((e) => e.viewer.goToPage(0));
    await frames();
    await clear();
    await inPage((e) => e.viewer.setOptions({ gap: 16, selectable: true, render: {} }));
    await frames();
    assert.equal((await events('render')).length, 0);
    await inPage((e) => { window.paint = e.painter(); e.viewer.setOptions({ paintPage: window.paint }); });
    await frames();
    await frames();
    const open = await page.$$eval('.pv-page', (els) => els.filter((el) => el.querySelector('canvas')).map((el) => Number(el.dataset.page)));
    assert.deepEqual((await calls()).painted.slice().sort((a, b) => a - b), open);
    assert.deepEqual((await events('render')).map((r) => r.pageIndex).sort((a, b) => a - b), open);
    // The same function again: nothing to do.
    await clear();
    await inPage((e) => e.viewer.setOptions({ paintPage: window.paint }));
    await frames();
    assert.equal((await events('render')).length, 0);
    await inPage((e) => e.viewer.repaint(1));
    assert.deepEqual((await events('render')).map((r) => r.pageIndex), [1]);
    await clear();
    await inPage((e) => e.viewer.repaint());
    await frames();
    await frames();
    assert.deepEqual((await events('render')).map((r) => r.pageIndex).sort((a, b) => a - b), open);
  });

  await step('a page whose painting throws is left blank and told; the others are painted', async () => {
    await clear();
    await inPage((e) => e.viewer.setOptions({ paintPage: e.painter([1]) }));
    await frames();
    await frames();
    const errors = await events('error');
    assert.equal(errors.length, 1);
    assert.equal(errors[0].pageIndex, 1);
    assert.match(errors[0].error, /no painting for page 1/);
    assert.equal(errors[0].layer, undefined);
    const rendered = (await events('render')).map((r) => r.pageIndex);
    assert.ok(rendered.includes(0) && rendered.includes(2) && !rendered.includes(1), rendered.join(' '));
    const ink = (i) => page.$eval(`.pv-page[data-page="${i}"] canvas`, (c) => {
      if (!c.width) return 0;
      const data = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
      let n = 0;
      for (let k = 3; k < data.length; k += 4) if (data[k]) n++;
      return n;
    });
    assert.equal(await ink(1), 0);
    assert.ok((await ink(0)) > 0);
    // Not tried again on every frame; the default painter, set back, paints it.
    await sleep(100);
    assert.equal((await events('error')).length, 1);
    await clear();
    await inPage((e) => e.viewer.setOptions({ paintPage: undefined }));
    await frames();
    await frames();
    assert.ok((await ink(1)) > 0);
    assert.equal((await events('error')).length, 0);
  });

  await step('labels, selectable, caret, gap and overscan change on the live viewer', async () => {
    await inPage((e) => e.viewer.setOptions({ labels: { viewer: 'Páginas', page: 'Página {n} de {count}', kinds: { highlight: 'Resaltado' } } }));
    const n = await inPage((e) => e.viewer.document.pages.length);
    assert.equal(await page.$eval('.postext-viewer', (el) => el.getAttribute('aria-label')), 'Páginas');
    assert.equal(await page.$eval('.pv-page[data-page="1"]', (el) => el.getAttribute('aria-label')), `Página 2 de ${n}`);
    await inPage((e) => e.viewer.setAnnotations([{ id: 'h', kind: 'highlight', range: e.at('walked the hives') }]));
    assert.equal(await page.$eval('.pv-mark', (el) => el.getAttribute('aria-label')), 'Resaltado: walked the hives');
    await inPage((e) => e.viewer.setOptions({ labels: { kinds: { highlight: 'Marked' } } }));
    assert.equal(await page.$eval('.pv-mark', (el) => el.getAttribute('aria-label')), 'Marked: walked the hives');
    assert.equal(await page.$eval('.pv-page[data-page="1"]', (el) => el.getAttribute('aria-label')), `Page 2 of ${n}`);

    const drag = async () => {
      const [a, b] = await inPage((e) => {
        const r = e.viewer.rangeRects(e.at('reading the frames'))[0];
        const y = r.rect.y + r.rect.height / 2;
        return [e.viewer.pageToClient(r.pageIndex, r.rect.x + 1, y), e.viewer.pageToClient(r.pageIndex, r.rect.x + r.rect.width - 1, y)];
      });
      await sleep(520);
      await page.mouse.move(a.x, a.y);
      await page.mouse.down();
      await page.mouse.move(b.x, b.y, { steps: 5 });
      await page.mouse.up();
      return a;
    };
    await inPage((e) => e.viewer.setOptions({ selectable: false }));
    await clear();
    await drag();
    assert.equal((await events('selectionrequest')).length, 0);
    assert.equal(await inPage((e) => e.viewer.selection), null);
    await inPage((e) => e.viewer.setOptions({ selectable: true }));
    await drag();
    assert.equal((await events('select')).at(-1)?.text, 'reading the frames');

    // A caret from now on, and none again.
    await inPage((e) => e.viewer.setOptions({ caret: true }));
    const p = await drag();
    await sleep(520);
    await page.mouse.click(p.x + 3, p.y);
    assert.ok(await page.$('.pv-caret'));
    const c = await inPage((e) => e.viewer.caret);
    assert.equal(c.anchor, c.focus);
    await inPage((e) => e.viewer.setOptions({ caret: false }));
    assert.equal(await page.$('.pv-caret'), null);

    // The gap, with the place in view kept.
    await inPage((e) => e.viewer.setZoom(0.9));
    await inPage((e) => e.viewer.goToPage(2));
    await frames();
    const tops = () => page.$$eval('.pv-page', (els) => els.slice(0, 4).map((el) => el.getBoundingClientRect()).map((r) => ({ top: r.top, bottom: r.bottom })));
    const before = await tops();
    await inPage((e) => e.viewer.setOptions({ gap: 48 }));
    await frames();
    const after = await tops();
    assert.ok(Math.abs(before[1].top - before[0].bottom - 16) < 0.01);
    assert.ok(Math.abs(after[1].top - after[0].bottom - 48) < 0.01);
    assert.equal(await inPage((e) => e.viewer.pageIndex), 2);
    assert.ok(Math.abs(after[2].top - before[2].top) < 1.5, `page 3 moved from ${before[2].top} to ${after[2].top}`);

    // The painted window.
    const painted = () => page.$$eval('.pv-page', (els) => els.filter((el) => el.querySelector('canvas')).length);
    const wide = await painted();
    await inPage((e) => e.viewer.setOptions({ overscan: 0 }));
    await frames();
    const narrow = await painted();
    assert.ok(narrow < wide, `${narrow} of ${wide}`);
    await inPage((e) => e.viewer.setOptions({ overscan: 2 }));
    await frames();
    await frames();
    assert.equal(await painted(), wide);
  });

  await step('a layer that throws is told and stops neither the others nor the page', async () => {
    await clear();
    await inPage((e) => e.viewer.addLayer({ id: 'broken', paint() { throw new Error('paint broke'); }, mount() { throw new Error('mount broke'); } }));
    const errors = await events('error');
    assert.ok(errors.some((x) => x.layer === 'broken' && /mount broke/.test(x.error)));
    assert.ok(errors.some((x) => x.layer === 'broken' && /paint broke/.test(x.error)));
    assert.ok(await page.$('.pv-page[data-page="2"] .e2e-input'));
    await inPage((e) => e.viewer.removeLayer('broken'));
  });
  await page.close();
}
