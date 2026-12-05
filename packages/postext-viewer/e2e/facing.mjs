// Facing pages by the book's binding (#1793): the openings on the track,
// a drag across the gutter, the keys by opening, and a book bound on the
// right.
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const near = (x, y, by = 0.6) => Math.abs(x - y) <= by;

export async function facingChecks({ open, step, stills }) {
  const helpers = (page) => {
    const inPage = (fn, ...args) => page.evaluate(`(${fn})(window.e2e, ...${JSON.stringify(args)})`);
    return {
      inPage,
      events: (type) => inPage((e, t) => e.log.filter((l) => l.type === t).map((l) => l.event), type),
      clear: () => inPage((e) => { e.log.length = 0; }),
      frames: () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(null))))),
      async drag(from, to) {
        await sleep(520);
        await page.mouse.move(from.x, from.y);
        await page.mouse.down();
        await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
        await page.mouse.move(to.x, to.y, { steps: 4 });
        await page.mouse.up();
      },
      async still(name) {
        if (!stills) return;
        mkdirSync(stills, { recursive: true });
        await page.screenshot({ path: path.join(stills, name) });
      },
    };
  };

  const page = await open('facing.html');
  const h = helpers(page);
  const n = await h.inPage((e) => e.pages);

  await step('facing pages stand side by side at the spine, the first alone on the right of a left-bound book', async () => {
    assert.equal(await h.inPage((e) => e.viewer.spread), 'facing');
    const boxes = await h.inPage((e) => e.boxes());
    const view = await page.$eval('.pv-scroll', (el) => ({ width: el.clientWidth, scrollWidth: el.scrollWidth }));
    const spine = view.width / 2;
    assert.equal(view.scrollWidth, view.width);
    assert.ok(near(boxes[0].x, spine) && boxes[0].side === 'right', JSON.stringify(boxes[0]));
    for (let i = 1; i + 1 < n; i += 2) {
      const [l, r] = [boxes[i], boxes[i + 1]];
      assert.deepEqual([l.side, r.side], ['left', 'right']);
      assert.ok(near(l.y, r.y) && near(l.x + l.width, spine) && near(r.x, spine), `opening of pages ${i + 1} and ${i + 2}`);
      assert.ok(l.y > boxes[i - 1].y + boxes[i - 1].height);
    }
    // The last page without a partner stands alone on its side.
    assert.equal(n % 2, 0, `the test document has ${n} pages`);
    assert.ok(boxes[n - 1].side === 'left' && near(boxes[n - 1].x + boxes[n - 1].width, spine) && boxes[n - 1].y > boxes[n - 2].y);
    // Fitted to the width: an opening and the space round it.
    assert.ok(near(boxes[1].width + boxes[2].width + 32, view.width));
    // A fitted page: the whole opening in view.
    await h.inPage((e) => e.viewer.setZoom('fit-page'));
    await h.frames();
    const fitted = await h.inPage((e) => e.boxes());
    const height = await page.$eval('.pv-scroll', (el) => el.clientHeight);
    assert.ok(near(fitted[1].height + 32, height) || near(fitted[1].width * 2 + 32, view.width));
    await h.inPage((e) => e.viewer.setZoom('fit-width'));
    await h.frames();
  });

  await step('a drag from the left page to the right one selects across the gutter', async () => {
    await h.inPage((e) => e.viewer.goToPage(1));
    await h.frames();
    await h.frames();
    const from = await h.inPage((e) => e.point(1, 0.3, 0.3));
    const to = await h.inPage((e) => e.point(2, 0.7, 0.35));
    assert.ok(from.offset !== null && to.offset !== null && from.offset < to.offset && from.x < to.x);
    await h.clear();
    await h.drag(from, to);
    const got = await h.inPage((e) => ({ selection: e.viewer.selection, caret: e.viewer.caret, pages: [...new Set(e.viewer.rangeRects(e.viewer.selection).map((r) => r.pageIndex))] }));
    assert.deepEqual(got.selection, { start: from.offset, end: to.offset });
    assert.deepEqual([got.caret.anchor, got.caret.focus], [from.offset, to.offset]);
    assert.deepEqual(got.pages, [1, 2]);
    const made = (await h.events('select')).at(-1);
    assert.equal(made.text, (await h.inPage((e) => e.md)).slice(from.offset, to.offset));
    assert.equal(made.pageIndex, 2);
    // Both pages carry the selection's paint.
    const ink = (i) => page.$eval(`.pv-page[data-page="${i}"] canvas:nth-of-type(2)`, (c) => {
      const data = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
      let count = 0;
      for (let k = 3; k < data.length; k += 4) if (data[k]) count++;
      return count;
    });
    assert.ok((await ink(1)) > 1000 && (await ink(2)) > 1000);
    await h.still('facing-drag.png');
    // A press on the right page is that page's.
    await h.clear();
    await sleep(520);
    await page.mouse.click(to.x, to.y);
    const click = (await h.events('click')).at(-1);
    assert.equal(click.pageIndex, 2);
    assert.equal(click.offset, to.offset);
    const back = await h.inPage((e, p) => e.viewer.clientToPage(p.x, p.y), to);
    assert.equal(back.pageIndex, 2);
  });

  await step('Page Down and Page Up go by openings; goToPage and reveal go to a page', async () => {
    await h.inPage((e) => e.viewer.goToPage(0));
    await h.frames();
    await page.$eval('.postext-viewer', (el) => el.focus());
    const index = () => h.inPage((e) => e.viewer.pageIndex);
    const tops = await h.inPage((e) => e.boxes().map((b) => b.y));
    const top = () => page.$eval('.pv-scroll', (el) => el.scrollTop);
    await page.keyboard.press('PageDown');
    await h.frames();
    assert.ok(near(await top(), tops[1] - 16));
    assert.equal(await index(), 1);
    await page.keyboard.press('PageDown');
    await h.frames();
    assert.ok(near(await top(), tops[3] - 16));
    assert.equal(await index(), 3);
    await page.keyboard.press('PageUp');
    await h.frames();
    assert.equal(await index(), 1);
    // The right page of an opening: its opening comes to the top.
    await h.inPage((e) => e.viewer.goToPage(4));
    await h.frames();
    assert.ok(near(await top(), tops[3] - 16));
    assert.equal(await index(), 3);
    // A place on a right page, with the pages wider than the view.
    await h.inPage((e) => e.viewer.setZoom(0.6));
    await h.frames();
    const at = await h.inPage((e) => e.point(2, 0.8, 0.5).offset);
    assert.equal(await h.inPage((e, o) => e.viewer.revealOffset(o, { block: 'center', inline: 'nearest' }), at), true);
    await h.frames();
    const seen = await h.inPage((e, o) => {
      const p = e.point(2, 0.8, 0.5);
      const box = e.viewer.scrollElement.getBoundingClientRect();
      return { x: p.x - box.left, y: p.y - box.top, width: box.width, height: box.height, page: e.pageOf(o) };
    }, at);
    assert.equal(seen.page, 2);
    assert.ok(seen.x > 0 && seen.x < seen.width && seen.y > 0 && seen.y < seen.height, JSON.stringify(seen));
    await h.inPage((e) => e.viewer.setZoom('fit-width'));
    await h.frames();
  });

  await step('the spread changes on the live viewer and the place stays', async () => {
    await h.inPage((e) => { e.viewer.scrollPosition = { pageIndex: 3, fraction: 0.25 }; });
    await h.frames();
    await h.inPage((e) => e.viewer.setOptions({ spread: 'none' }));
    await h.frames();
    let got = await h.inPage((e) => ({ spread: e.viewer.spread, position: e.viewer.scrollPosition, boxes: e.boxes() }));
    assert.equal(got.spread, 'none');
    assert.equal(got.position.pageIndex, 3);
    assert.ok(Math.abs(got.position.fraction - 0.25) < 0.01, JSON.stringify(got.position));
    assert.ok(got.boxes.every((b) => b.side === null));
    assert.ok(got.boxes.every((b, i) => i === 0 || b.y > got.boxes[i - 1].y + got.boxes[i - 1].height));
    await h.inPage((e) => e.viewer.setOptions({ spread: 'facing' }));
    await h.frames();
    got = await h.inPage((e) => ({ position: e.viewer.scrollPosition, boxes: e.boxes() }));
    assert.equal(got.position.pageIndex, 3);
    assert.ok(Math.abs(got.position.fraction - 0.25) < 0.01, JSON.stringify(got.position));
    assert.deepEqual(got.boxes.slice(0, 3).map((b) => b.side), ['right', 'left', 'right']);
  });
  await page.close();

  const starts = await open('facing.html?offset=1');
  await step('a document that starts on a verso of its book opens with a pair', async () => {
    const boxes = await starts.evaluate(() => window.e2e.boxes());
    assert.deepEqual(boxes.slice(0, 4).map((b) => b.side), ['left', 'right', 'left', 'right']);
    assert.ok(near(boxes[0].y, boxes[1].y) && near(boxes[0].x + boxes[0].width, boxes[1].x));
    assert.ok(boxes[2].y > boxes[0].y + boxes[0].height);
  });
  await starts.close();

  const caret = await open('facing.html?caret=1');
  const hc = helpers(caret);
  await step('the caret crosses the gutter with the keys', async () => {
    await hc.inPage((e) => e.viewer.goToPage(1));
    await hc.frames();
    await hc.frames();
    // The last line of the left page's last column.
    const foot = await hc.inPage((e) => e.point(1, 0.75, 0.88));
    await sleep(520);
    await caret.mouse.click(foot.x, foot.y);
    assert.equal(await hc.inPage((e) => e.pageOf(e.viewer.caret.focus)), 1);
    let pages = [];
    for (let k = 0; k < 4; k++) {
      await caret.keyboard.press('ArrowDown');
      pages.push(await hc.inPage((e) => e.pageOf(e.viewer.caret.focus)));
    }
    assert.ok(pages.includes(2), pages.join(' '));
    assert.deepEqual(pages, [...pages].sort((a, b) => a - b));
    // It is drawn on the right page, past the spine.
    const drawn = await caret.evaluate(() => {
      const c = document.querySelector('.pv-caret').getBoundingClientRect();
      const right = document.querySelector('.pv-page[data-page="2"]').getBoundingClientRect();
      return { x: c.x, y: c.y, left: right.left, right: right.right, top: right.top, bottom: right.bottom };
    });
    assert.ok(drawn.x > drawn.left && drawn.x < drawn.right && drawn.y >= drawn.top && drawn.y < drawn.bottom, JSON.stringify(drawn));
    // And back with Shift held: a selection over both pages.
    await caret.keyboard.down('Shift');
    for (let k = 0; k < 6; k++) await caret.keyboard.press('ArrowUp');
    await caret.keyboard.up('Shift');
    const got = await hc.inPage((e) => ({ caret: e.viewer.caret, pages: [...new Set(e.viewer.rangeRects(e.viewer.selection).map((r) => r.pageIndex))] }));
    assert.deepEqual(got.pages, [1, 2]);
    assert.ok(got.caret.focus < got.caret.anchor);
  });
  await caret.close();

  const vertical = await open('facing.html?doc=vertical');
  const hv = helpers(vertical);
  await step('a book bound on the right opens the other way, and a drag from the left page to the right selects in reading order', async () => {
    assert.equal(await hv.inPage((e) => e.binding), 'right');
    const boxes = await hv.inPage((e) => e.boxes());
    const spine = (await vertical.$eval('.pv-scroll', (el) => el.clientWidth)) / 2;
    // The first page alone on the left; then the earlier page of each pair on the right.
    assert.ok(boxes[0].side === 'left' && near(boxes[0].x + boxes[0].width, spine), JSON.stringify(boxes[0]));
    assert.deepEqual([boxes[1].side, boxes[2].side], ['right', 'left']);
    assert.ok(near(boxes[1].y, boxes[2].y) && near(boxes[1].x, spine) && near(boxes[2].x + boxes[2].width, spine));
    await hv.inPage((e) => e.viewer.goToPage(1));
    await hv.frames();
    await hv.frames();
    // From the left page (the later one) to the right page (the earlier one).
    const from = await hv.inPage((e) => e.point(2, 0.4, 0.4));
    const to = await hv.inPage((e) => e.point(1, 0.6, 0.5));
    assert.ok(from.x < to.x && from.offset > to.offset, JSON.stringify([from, to]));
    await hv.clear();
    await hv.drag(from, to);
    const got = await hv.inPage((e) => ({ selection: e.viewer.selection, caret: e.viewer.caret, pages: [...new Set(e.viewer.rangeRects(e.viewer.selection).map((r) => r.pageIndex))] }));
    // The text between the two places as it is read: from the right page on to the left one.
    assert.deepEqual(got.selection, { start: to.offset, end: from.offset });
    assert.deepEqual([got.caret.anchor, got.caret.focus], [from.offset, to.offset]);
    assert.deepEqual(got.pages, [1, 2]);
    const made = (await hv.events('select')).at(-1);
    assert.equal(made.text, (await hv.inPage((e) => e.md)).slice(to.offset, from.offset));
    await hv.still('facing-right-bound.png');
  });
  await vertical.close();
}
