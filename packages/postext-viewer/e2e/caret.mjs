// A caret on the page (#1790): a viewer with `caret: true` is clicked and
// its keys pressed, and `viewer.caret` read after each. What is checked:
// where a press puts the caret and how it is drawn, every key of the
// platform, the units a double and a triple click select by, the scroll
// that follows the caret, and that a viewer without the option is the
// reader it was.
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function caretChecks({ open, step, stills }) {
  const page = await open('caret.html?doc=latin');
  const mac = await page.evaluate(() => /Mac|iP(hone|ad|od)/.test(navigator.platform));
  const WORD = mac ? 'Alt' : 'Control';
  const EDGE = mac ? 'Meta' : 'Control';
  const inPage = (fn, ...args) => page.evaluate(`(${fn})(window.e2e, document.querySelector('.pv-scroll'), ...${JSON.stringify(args)})`);
  const md = await inPage((e) => e.md);
  const at = (text, from = 0) => md.indexOf(text, from);
  const caret = () => inPage((e) => e.caret());
  const selection = () => inPage((e) => e.viewer.selection);
  const events = (type) => inPage((e, _sc, t) => e.log.filter((l) => l.type === t).map((l) => l.event), type);
  const clear = () => inPage((e) => { e.log.length = 0; });
  const press = async (key, ...mods) => {
    for (const m of mods) await page.keyboard.down(m);
    await page.keyboard.press(key);
    for (const m of mods.reverse()) await page.keyboard.up(m);
  };
  /** Click on the text just after `offset`, `count` times. */
  const click = async (offset, { count = 1, shift = false, dx = 1 } = {}) => {
    // Bring the place into view when a step before left it out of it.
    const out = await inPage((e, sc, o) => {
      const p = e.clientOf(o);
      const view = sc.getBoundingClientRect();
      if (p.y > view.top + 30 && p.y < view.bottom - 30) return false;
      e.viewer.revealRange({ start: o, end: o + 1 });
      return true;
    }, offset);
    // Leave the last press behind: another place or another time.
    await sleep(out ? 700 : 520);
    const p = await inPage((e, _sc, o) => e.clientOf(o), offset);
    if (shift) await page.keyboard.down('Shift');
    for (let i = 0; i < count; i++) await page.mouse.click(p.x + dx, p.y);
    if (shift) await page.keyboard.up('Shift');
    return p;
  };
  const still = async (name) => {
    if (!stills) return;
    mkdirSync(stills, { recursive: true });
    await sleep(80);
    await page.screenshot({ path: path.join(stills, `${name}.png`) });
  };
  const first = at('The keeper');

  await step('a click places the caret and draws it on the line', async () => {
    const o = at('hives');
    await clear();
    const p = await click(o);
    const c = await caret();
    assert.equal(c.anchor, o);
    assert.equal(c.focus, o);
    assert.equal(await selection(), null);
    assert.ok(c.box, 'the caret is drawn');
    assert.ok(c.box.width >= 1.5 && c.box.width <= 3, `width ${c.box.width}`);
    assert.ok(c.box.height > 10, `height ${c.box.height}`);
    assert.ok(Math.abs(c.box.x + c.box.width / 2 - p.x) < 1.5, `at ${c.box.x}, the text at ${p.x}`);
    assert.ok(Math.abs(c.box.y + c.box.height / 2 - p.y) < 1.5);
    assert.equal(await page.$eval('.pv-caret', (el) => getComputedStyle(el).display), 'block');
    const changes = await events('caretchange');
    assert.equal(changes.at(-1).caret.focus, o);
    assert.equal(changes.at(-1).rect.pageIndex, 0);
    assert.equal((await events('click')).length, 1);
  });

  await step('Shift + click extends the selection from the anchor', async () => {
    const o = at('hives');
    const to = at('dawn');
    await click(to, { shift: true });
    const c = await caret();
    assert.deepEqual([c.anchor, c.focus], [o, to]);
    assert.deepEqual(await selection(), { start: o, end: to });
    // A selection shows no caret.
    assert.equal(await page.$eval('.pv-caret', (el) => getComputedStyle(el).display), 'none');
    await click(at('lifting'), { shift: true });
    assert.deepEqual(await selection(), { start: o, end: at('lifting') });
  });

  await step('the arrows move by a character; with a selection they collapse it', async () => {
    const o = at('hives');
    await click(o);
    for (let i = 0; i < 3; i++) await press('ArrowRight');
    assert.equal((await caret()).focus, o + 3);
    await press('ArrowLeft');
    await press('ArrowLeft');
    assert.equal((await caret()).focus, o + 1);
    await press('ArrowRight', 'Shift');
    await press('ArrowRight', 'Shift');
    assert.deepEqual(await selection(), { start: o + 1, end: o + 3 });
    assert.equal((await caret()).anchor, o + 1);
    await press('ArrowLeft');
    assert.equal(await selection(), null);
    assert.equal((await caret()).focus, o + 1);
    await press('ArrowRight', 'Shift');
    await press('ArrowRight', 'Shift');
    await press('ArrowRight');
    assert.equal((await caret()).focus, o + 3);
    assert.equal((await caret()).anchor, o + 3);
    // Markdown that paints nothing is no stop: over the bold word's marks.
    const bold = at('**each lid**');
    await click(bold - 1);
    await press('ArrowRight');
    await press('ArrowRight');
    assert.equal((await caret()).focus, bold + 3);
  });

  await step(`${WORD} + arrow moves by a word, and with Shift extends by one`, async () => {
    const k = at('keeper');
    await click(k);
    await press('ArrowRight', WORD);
    const afterOne = mac ? k + 'keeper'.length : k + 'keeper '.length;
    assert.equal((await caret()).focus, afterOne);
    await press('ArrowRight', 'Shift', WORD);
    const afterTwo = mac ? k + 'keeper walked'.length : k + 'keeper walked '.length;
    assert.deepEqual(await selection(), { start: afterOne, end: afterTwo });
    await press('ArrowLeft', WORD);
    assert.equal(await selection(), null);
    await press('ArrowLeft', WORD);
    assert.ok((await caret()).focus <= k);
    // A paragraph up and down.
    await click(first + 40);
    await press('ArrowUp', WORD);
    assert.equal((await caret()).focus, first);
    await press('ArrowDown', WORD);
    assert.equal((await caret()).focus, (await inPage((e, _sc, o) => e.blockOf(o), first)).end);
  });

  await step('Down keeps the goal position, and from the foot of a column lands at the top of the next', async () => {
    const [one, two] = await inPage((e) => e.columns(0));
    assert.ok(two && two.x > one.x + one.width - 1, 'two columns');
    await click(first + 12);
    const start = await caret();
    const x0 = start.rect.from.x;
    let before = start;
    let crossed = null;
    let under = 0;
    for (let i = 0; i < 40 && !crossed; i++) {
      // Written over on each line: what stays is the caret at the column's foot.
      if (i > 8) await still('column-before');
      await press('ArrowDown');
      const now = await caret();
      if (now.rect.from.x > two.x - 1) crossed = now;
      else {
        assert.ok(now.rect.from.y > before.rect.from.y, 'a line down');
        assert.ok(now.rect.from.x - x0 < 14, `right of the goal: ${now.rect.from.x} for ${x0}`);
        if (x0 - now.rect.from.x < 14) under++;
      }
      before = crossed ? before : now;
    }
    assert.ok(crossed, 'reached the second column');
    await still('column-after');
    assert.ok(under > 8, `lines under the goal: ${under}`);
    assert.ok(crossed.rect.from.y < two.y + 30, `at the top of the column: ${crossed.rect.from.y}`);
    assert.ok(Math.abs((crossed.rect.from.x - two.x) - (x0 - one.x)) < 14, `as far into it: ${crossed.rect.from.x - two.x} for ${x0 - one.x}`);
    await press('ArrowUp');
    const back = await caret();
    assert.ok(back.rect.from.x < two.x, 'back in the first column');
    assert.equal(back.focus, before.focus);
  });

  await step('End then Down keeps to the ends of the lines', async () => {
    await click(first + 12);
    await press('End');
    const end = await caret();
    assert.equal(end.affinity, 'upstream');
    assert.ok(end.focus > first + 12);
    await press('ArrowDown');
    const down = await caret();
    assert.ok(down.focus > end.focus);
    assert.ok(down.rect.from.y > end.rect.from.y);
    await press('End');
    assert.equal((await caret()).focus, down.focus);
    await press('ArrowDown');
    const third = await caret();
    await press('End');
    assert.equal((await caret()).focus, third.focus);
    // Home, and a line's two ends.
    await press('Home');
    const home = await caret();
    assert.ok(home.focus < third.focus);
    assert.equal(home.rect.from.y, third.rect.from.y);
    assert.ok(home.rect.from.x < third.rect.from.x);
    if (mac) {
      await press('ArrowRight', 'Meta');
      assert.equal((await caret()).focus, third.focus);
      await press('ArrowLeft', 'Meta');
      assert.equal((await caret()).focus, home.focus);
    }
  });

  await step('a double click selects a word and its drag goes on by words; a triple click the paragraph', async () => {
    const k = at('keeper');
    await clear();
    await click(k + 2, { count: 2 });
    assert.deepEqual(await selection(), { start: k, end: k + 'keeper'.length });
    assert.equal((await events('select')).length, 1);
    // A second press held and dragged to another word.
    const from = await inPage((e, _sc, o) => e.clientOf(o), k + 2);
    const to = await inPage((e, _sc, o) => e.clientOf(o), at('hives') + 2);
    await sleep(520);
    await page.mouse.click(from.x, from.y);
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move((from.x + to.x) / 2, to.y, { steps: 3 });
    await page.mouse.move(to.x, to.y, { steps: 3 });
    assert.deepEqual(await selection(), { start: k, end: at('hives') + 'hives'.length });
    await page.mouse.up();
    // Three presses: the paragraph.
    const block = await inPage((e, _sc, o) => e.blockOf(o), k);
    await click(k + 2, { count: 3 });
    assert.deepEqual(await selection(), block);
    assert.equal(block.start, first);
    const c = await caret();
    assert.deepEqual([c.anchor, c.focus], [block.start, block.end]);
  });

  await step('a drag selects by characters, and off the page goes on selecting', async () => {
    const a = await inPage((e, _sc, o) => e.clientOf(o), at('hives'));
    const b = await inPage((e, _sc, o) => e.clientOf(o), at('dawn'));
    await sleep(520);
    await page.mouse.move(a.x + 1, a.y);
    await page.mouse.down();
    await page.mouse.move(b.x + 1, b.y, { steps: 4 });
    assert.deepEqual(await selection(), { start: at('hives'), end: at('dawn') });
    // Into the left margin of the viewer, beside the same line: its start.
    await page.mouse.move(2, b.y, { steps: 3 });
    const off = await selection();
    assert.equal(off.end, at('hives'));
    assert.ok(off.start < at('hives'));
    await page.mouse.up();
  });

  await step('Select all, and Escape collapses the selection to the caret', async () => {
    await click(first + 5);
    await press('a', EDGE);
    const all = await selection();
    assert.equal(all.start, at('The apiary'));
    assert.equal(all.end, md.trimEnd().length);
    await press('Escape');
    assert.equal(await selection(), null);
    assert.equal((await caret()).focus, all.end);
  });

  await step('the edges of the text, with the view following the caret', async () => {
    await click(first + 5);
    if (mac) await press('ArrowDown', 'Meta'); else await press('End', 'Control');
    const end = await caret();
    assert.equal(end.focus, md.trimEnd().length);
    const view = await inPage((_e, sc) => ({ top: sc.getBoundingClientRect().top, bottom: sc.getBoundingClientRect().bottom, scroll: sc.scrollTop }));
    assert.ok(view.scroll > 1000, 'the view went to the end');
    assert.ok(end.box.y >= view.top && end.box.y + end.box.height <= view.bottom, 'the caret is in view');
    await clear();
    if (mac) await press('ArrowUp', 'Meta'); else await press('Home', 'Control');
    assert.equal((await caret()).focus, at('The apiary'), JSON.stringify(await events('caretchange')));
    assert.ok((await inPage((_e, sc) => sc.scrollTop)) < 60);
  });

  await step('with the caret on the last line in view, Down scrolls by a line, not by a page', async () => {
    // A line of a paragraph well down the second page.
    const low = at('The keeper', await inPage((e) => e.blockOf(e.viewer.document.blocks.filter((b) => b.pageIndex === 1 && b.lines.length > 2)[2].sourceStart).start)) + 12;
    await inPage((e, sc) => { sc.scrollTop = e.viewer.pageElement(1).offsetTop; });
    await sleep(150);
    await click(low);
    const lineHeight = (await caret()).box.height;
    // Put the caret's line at the foot of the view, as low as it may be.
    const before = await inPage((e, sc) => {
      const box = e.caret().box;
      const view = sc.getBoundingClientRect();
      sc.scrollTop += box.y + box.height + 24 - view.bottom;
      return sc.scrollTop;
    });
    await sleep(120);
    await press('ArrowDown');
    await sleep(60);
    const after = await inPage((_e, sc) => ({ top: sc.scrollTop, height: sc.clientHeight }));
    const moved = after.top - before;
    assert.ok(moved > lineHeight * 0.5 && moved < lineHeight * 2.5, `scrolled ${moved} px for a line of ${lineHeight}`);
    assert.ok(moved < after.height / 4);
    // And a caret in the middle of the view moves without any scroll.
    await inPage((_e, sc) => { sc.scrollTop = 0; });
    await click(first + 12);
    await press('ArrowDown');
    assert.equal(await inPage((_e, sc) => sc.scrollTop), 0);
  });

  await step('Page Down moves the caret a view, and the view with it', async () => {
    await inPage((_e, sc) => { sc.scrollTop = 0; });
    await click(first + 12);
    const before = await caret();
    await press('PageDown');
    await sleep(60);
    const after = await caret();
    const view = await inPage((_e, sc) => ({ top: sc.scrollTop, height: sc.clientHeight }));
    assert.ok(view.top > view.height * 0.6, `scrolled ${view.top}`);
    assert.ok(after.focus > before.focus + 200);
    assert.ok(Math.abs(after.box.y - before.box.y) < 60, `on the screen at ${after.box.y}, was ${before.box.y}`);
    await press('PageUp', 'Shift');
    const sel = await selection();
    assert.equal(sel.end, after.focus);
    assert.ok(sel.start <= before.focus + 60);
    await still('page-before');
  });

  await step('a line down from the foot of a page lands on the next page', async () => {
    const [, two] = await inPage((e) => e.columns(0));
    // The last line of the first page: under its second column.
    const foot = await inPage((e, _sc, c) => {
      const p = e.viewer.pageToClient(0, c.x + 30, c.y + c.height - 4);
      return p;
    }, two);
    await inPage((e, sc) => { sc.scrollTop = e.viewer.pageElement(0).offsetHeight * 0.45; });
    await sleep(150);
    const p = await inPage((e, _sc, c) => e.viewer.pageToClient(0, c.x + 30, c.y + c.height - 4), two);
    await sleep(520);
    await page.mouse.click(p.x, p.y);
    const last = await caret();
    assert.equal(last.rect.pageIndex, 0, `${JSON.stringify(foot)}`);
    await still('page-foot');
    await press('ArrowDown');
    const next = await caret();
    assert.equal(next.rect.pageIndex, 1);
    assert.ok(next.box, 'drawn on the next page');
    await still('page-next');
    await press('ArrowUp');
    assert.equal((await caret()).rect.pageIndex, 0);
  });

  await step('the caret blinks when idle, stands still while it moves, and hides without the focus', async () => {
    await inPage((_e, sc) => { sc.scrollTop = 0; });
    await click(first + 12);
    await sleep(650);
    // A class a timer turns on and off, and no animation: nothing asks
    // the page for a frame between two blinks (#1803).
    const seen = async () => page.$eval('.pv-caret', (el) => ({ blink: el.classList.contains('pv-blink'), off: el.classList.contains('pv-off'), opacity: getComputedStyle(el).opacity, animation: getComputedStyle(el).animationName }));
    assert.deepEqual(await seen(), { blink: true, off: false, opacity: '1', animation: 'none' });
    await sleep(530);
    assert.deepEqual(await seen(), { blink: true, off: true, opacity: '0', animation: 'none' });
    await sleep(530);
    assert.equal((await seen()).opacity, '1');
    await sleep(530);
    assert.equal((await seen()).opacity, '0');
    await press('ArrowRight');
    assert.deepEqual(await seen(), { blink: false, off: false, opacity: '1', animation: 'none' });
    await page.emulateMediaFeatures([{ name: 'prefers-reduced-motion', value: 'reduce' }]);
    await sleep(1300);
    assert.equal((await seen()).opacity, '1');
    await sleep(530);
    assert.equal((await seen()).opacity, '1');
    await page.emulateMediaFeatures([]);
    await page.evaluate(() => document.querySelector('.postext-viewer').blur());
    assert.equal(await page.$eval('.pv-caret', (el) => getComputedStyle(el).display), 'none');
    await page.evaluate(() => document.querySelector('.postext-viewer').focus());
    assert.equal(await page.$eval('.pv-caret', (el) => getComputedStyle(el).display), 'block');
    // The caret's width holds at any zoom.
    await inPage((e) => e.viewer.setZoom(0.4));
    await sleep(120);
    const small = await caret();
    assert.ok(small.box.width >= 1.5, `width ${small.box.width} at 0.4`);
    const p = await inPage((e, _sc, o) => e.clientOf(o), small.focus);
    assert.ok(Math.abs(small.box.x + small.box.width / 2 - p.x) < 1.5, 'follows the zoom');
    await inPage((e) => e.viewer.setZoom('fit-width'));
    await sleep(120);
  });

  await step('tells the line the caret came to, and the selection', async () => {
    await click(first + 12);
    await press('ArrowDown');
    const told = await page.$eval('.pv-live', (el) => el.textContent);
    assert.ok(told.length > 20 && !told.includes('*'), told);
    assert.ok(md.replaceAll('*', '').includes(told), told);
    await press('ArrowRight', 'Shift');
    assert.equal(await page.$eval('.pv-live', (el) => el.textContent), '1 characters selected');
  });

  await step('setCaret, setSelection with a direction, and a caret given with a new document', async () => {
    await inPage((_e, sc) => { sc.scrollTop = 0; });
    await clear();
    const far = md.lastIndexOf('The keeper');
    await inPage((e, _sc, o) => e.viewer.setCaret(o), far);
    await sleep(60);
    let c = await caret();
    assert.deepEqual([c.anchor, c.focus], [far, far]);
    assert.ok((await inPage((_e, sc) => sc.scrollTop)) > 1000, 'shown');
    await inPage((e, _sc, o) => e.viewer.setSelection({ start: o, end: o + 10 }, { direction: 'backward' }), far);
    c = await caret();
    assert.deepEqual([c.anchor, c.focus], [far + 10, far]);
    await inPage((e) => e.viewer.setSelection(null));
    c = await caret();
    assert.deepEqual([c.anchor, c.focus], [far, far]);
    // With a new document: one call, the caret placed and shown.
    await inPage((_e, sc) => { sc.scrollTop = 0; });
    await sleep(60);
    await clear();
    await inPage((e, _sc, o) => e.viewer.setDocument(e.viewer.document, { caret: { focus: o + 4, affinity: 'upstream' }, reveal: 'caret' }), far);
    await sleep(60);
    c = await caret();
    assert.deepEqual([c.anchor, c.focus, c.affinity], [far + 4, far + 4, 'upstream']);
    assert.equal((await events('caretchange')).length, 1);
    assert.ok((await inPage((_e, sc) => sc.scrollTop)) > 1000, 'shown');
    await inPage((e) => e.viewer.setCaret(null));
    assert.equal(await inPage((e) => e.viewer.caret), null);
    assert.equal(await page.$('.pv-caret'), null);
    // The keyboard alone starts a caret: the first key puts it on the page.
    await press('ArrowRight');
    assert.ok(await caret(), 'a caret from the keyboard');
  });
  await page.close();

  // --- a vertical page ---------------------------------------------------
  const tate = await open('caret.html?doc=vertical');
  const tcaret = () => tate.evaluate(() => window.e2e.caret());
  await step('on a vertical page Down walks the line and Left goes to the next line', async () => {
    const p = await tate.evaluate(() => window.e2e.clientOf(2));
    await tate.mouse.click(p.x, p.y + 1);
    const start = await tcaret();
    assert.equal(start.focus, 2);
    // The caret lies across the line: wider than tall.
    assert.ok(start.box.width > start.box.height * 3, `${start.box.width} × ${start.box.height}`);
    if (stills) { mkdirSync(stills, { recursive: true }); await sleep(80); await tate.screenshot({ path: path.join(stills, 'vertical-start.png') }); }
    await tate.keyboard.press('ArrowDown');
    const down = await tcaret();
    assert.equal(down.focus, 3, JSON.stringify(await tate.evaluate(() => window.e2e.log.filter((l) => l.type === 'caretchange').map((l) => l.event.caret))));
    assert.ok(down.rect.from.y > start.rect.from.y);
    assert.ok(Math.abs(down.rect.from.x - start.rect.from.x) < 0.01);
    // Through the ruby base, letter by letter.
    await tate.keyboard.press('ArrowDown');
    const base = await tcaret();
    assert.equal(base.focus, (await tate.evaluate(() => window.e2e.md.indexOf('猫'))) + 1);
    await tate.keyboard.press('ArrowLeft');
    const left = await tcaret();
    assert.ok(left.rect.from.x < base.rect.from.x - 10, 'the next line is to the left');
    assert.ok(left.focus > base.focus);
    if (stills) { await sleep(80); await tate.screenshot({ path: path.join(stills, 'vertical-next-line.png') }); }
    await tate.keyboard.press('ArrowRight');
    assert.equal((await tcaret()).focus, base.focus);
    // Back over the base: before it, inside its brackets, where 3 is drawn.
    await tate.keyboard.press('ArrowUp');
    const back = await tcaret();
    assert.equal(back.focus, base.focus - 1);
    assert.ok(Math.abs(back.rect.from.y - down.rect.from.y) < 0.01);
  });
  await tate.close();

  // --- a right-to-left page ----------------------------------------------
  const arabic = await open('caret.html?doc=arabic');
  await step('on a right-to-left page Left goes on in the text', async () => {
    const p = await arabic.evaluate(() => window.e2e.clientOf(0));
    await arabic.mouse.click(p.x - 1, p.y);
    const start = await arabic.evaluate(() => window.e2e.caret());
    assert.equal(start.focus, 0);
    await arabic.keyboard.press('ArrowLeft');
    await arabic.keyboard.press('ArrowLeft');
    const on = await arabic.evaluate(() => window.e2e.caret());
    assert.equal(on.focus, 2);
    assert.ok(on.box.x < start.box.x, 'leftwards on the screen');
    await arabic.keyboard.press('ArrowRight');
    assert.equal((await arabic.evaluate(() => window.e2e.caret())).focus, 1);
  });
  await arabic.close();

  // --- a viewer without the option ---------------------------------------
  const reader = await open('index.html');
  await step('a viewer without `caret` is the reader it was: no caret, the keys page', async () => {
    const r = await reader.evaluate(() => {
      const { viewer, at } = window.e2e;
      const w = viewer.rangeRects(at('keeper'))[0];
      return viewer.pageToClient(w.pageIndex, w.rect.x + 2, w.rect.y + w.rect.height / 2);
    });
    await reader.mouse.click(r.x, r.y);
    // The place of the press is held (a Shift + press extends from it),
    // and nothing is drawn there.
    const held = await reader.evaluate(() => window.e2e.viewer.caret);
    assert.equal(held.anchor, held.focus);
    assert.equal(await reader.$('.pv-caret'), null);
    await reader.keyboard.press('End');
    await sleep(120);
    assert.equal(await reader.evaluate(() => window.e2e.viewer.pageIndex), (await reader.evaluate(() => window.e2e.pages)) - 1);
    await reader.evaluate(() => window.e2e.viewer.setCaret(5));
    assert.equal(await reader.$('.pv-caret'), null);
  });
  await reader.close();
}
