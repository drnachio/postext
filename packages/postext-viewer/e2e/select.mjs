// A selection the host controls (#1796): the order and the contents of
// what the viewer tells for a press, a drag each way, a click, a double
// click, Shift + press and Escape; what a host can refuse; whose a press
// inside a layer's mount is; and a host that keeps the selection in its
// own state and refuses every second one.
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const QUIET = ['hover', 'render'];

function driver(page) {
  const d = {
    events: (type) => page.evaluate((t) => window.e2e.log.filter((l) => l.type === t).map((l) => l.event), type),
    types: () => page.evaluate((quiet) => window.e2e.log.map((l) => l.type).filter((t) => !quiet.includes(t)), QUIET),
    clear: () => page.evaluate(() => { window.e2e.log.length = 0; window.e2e.dom.length = 0; }),
    pointOf: (word, side) => page.evaluate((w, sd) => window.e2e.pointOf(w, sd), word, side),
    at: (word) => page.evaluate((w) => window.e2e.at(w), word),
    state: () => page.evaluate(() => ({ caret: window.e2e.viewer.caret, selection: window.e2e.viewer.selection, host: { ...window.e2e.host } })),
    set: (path, value) => page.evaluate((p, v) => { const [a, b] = p.split('.'); window.e2e[a][b] = v; }, path, value),
    /** Leave the last press behind, so the next is the first of its run. */
    settle: () => sleep(520),
    async drag(from, to) {
      const a = await d.pointOf(...from);
      const b = await d.pointOf(...to);
      await d.settle();
      await page.mouse.move(a.x, a.y);
      await page.mouse.down();
      await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2, { steps: 4 });
      await page.mouse.move(b.x, b.y, { steps: 4 });
      await page.mouse.up();
    },
    async click(word, side = 'middle', { count = 1, shift = false } = {}) {
      const p = await d.pointOf(word, side);
      await d.settle();
      if (shift) await page.keyboard.down('Shift');
      await page.mouse.click(p.x, p.y, { count });
      if (shift) await page.keyboard.up('Shift');
      return p;
    },
  };
  return d;
}

export async function selectChecks({ open, step, stills }) {
  const page = await open('select.html');
  const d = driver(page);

  await step('a drag forwards: the press, each request before its change, the range with its direction, no click', async () => {
    await d.clear();
    await d.drag(['hives at dawn', 'start'], ['hives at dawn', 'end']);
    const range = await d.at('hives at dawn');
    const types = await d.types();
    assert.equal(types[0], 'pointerdown');
    assert.deepEqual(types.slice(-2), ['selectionrequest', 'select']);
    assert.ok(!types.includes('click'), types.join(' '));
    types.forEach((t, i) => {
      if (t === 'selectionchange') assert.equal(types[i - 1], 'selectionrequest');
    });
    const [down] = await d.events('pointerdown');
    assert.equal(down.clicks, 1);
    assert.equal(down.pageIndex, 0);
    assert.equal(down.offset, range.start);
    assert.equal(down.nearestOffset, range.start);
    assert.equal(down.defaultPrevented, false);
    const [sel] = await d.events('select');
    assert.deepEqual({ range: sel.range, anchor: sel.anchor, focus: sel.focus, text: sel.text, source: sel.source, pageIndex: sel.pageIndex },
      { range, anchor: range.start, focus: range.end, text: 'hives at dawn', source: 'pointer', pageIndex: 0 });
    const requests = await d.events('selectionrequest');
    assert.ok(requests.slice(0, -1).every((r) => r.final === false && r.source === 'pointer'));
    assert.equal(requests.at(-1).final, true);
    const { caret, selection } = await d.state();
    assert.deepEqual([caret.anchor, caret.focus], [range.start, range.end]);
    assert.deepEqual(selection, range);
  });

  await step('a drag backwards: the focus is the start of the range', async () => {
    await d.clear();
    await d.drag(['with care', 'end'], ['with care', 'start']);
    const range = await d.at('with care');
    const sel = (await d.events('select')).at(-1);
    assert.deepEqual({ range: sel.range, anchor: sel.anchor, focus: sel.focus }, { range, anchor: range.end, focus: range.start });
    const { caret, selection } = await d.state();
    assert.deepEqual([caret.anchor, caret.focus], [range.end, range.start]);
    assert.deepEqual(selection, range);
  });

  await step('a click: press, request, the selection cleared, then the click', async () => {
    await d.clear();
    await d.click('lifting');
    assert.deepEqual(await d.types(), ['pointerdown', 'selectionrequest', 'selectionchange', 'select', 'caretchange', 'click']);
    const [sel] = await d.events('select');
    const word = await d.at('lifting');
    assert.equal(sel.range, null);
    assert.equal(sel.source, 'pointer');
    assert.ok(sel.focus > word.start && sel.focus < word.end && sel.anchor === sel.focus);
    assert.equal((await d.events('selectionrequest'))[0].final, true);
    assert.equal((await d.events('click'))[0].offset, sel.focus);
    // The same place again: nothing to ask.
    await d.clear();
    await d.click('lifting');
    assert.deepEqual(await d.types(), ['pointerdown', 'click']);
  });

  await step('a double click tells the word before it is selected, and can be refused', async () => {
    await d.clear();
    await d.click('frames', 'middle', { count: 2 });
    const types = await d.types();
    const k = types.indexOf('dblclick');
    assert.ok(k > 0, types.join(' '));
    assert.deepEqual(types.slice(k), ['dblclick', 'selectionrequest', 'selectionchange', 'select', 'caretchange']);
    const [dbl] = await d.events('dblclick');
    assert.deepEqual(dbl.range, await d.at('frames'));
    assert.equal(dbl.clicks, 2);
    assert.equal((await d.events('select')).at(-1).text, 'frames');
    assert.deepEqual((await d.events('pointerdown')).map((e) => e.clicks), [1, 2]);
    await d.set('refuse.dblclick', true);
    await d.click('honey', 'middle', { count: 2 });
    await d.set('refuse.dblclick', false);
    const last = (await d.events('dblclick')).at(-1);
    assert.equal(last.defaultPrevented, true);
    assert.deepEqual(last.range, await d.at('honey'));
    assert.equal((await d.state()).selection, null);
  });

  await step('Shift + press extends from the anchor the host set, and Escape says it was a key', async () => {
    const walked = await d.at('walked');
    const hives = await d.at('hives');
    await page.evaluate((o) => window.e2e.viewer.setSelection({ anchor: o, focus: o }, { silent: true }), walked.start);
    await d.clear();
    await d.click('hives', 'end', { shift: true });
    const sel = (await d.events('select')).at(-1);
    assert.deepEqual({ text: sel.text, anchor: sel.anchor, focus: sel.focus, source: sel.source }, { text: 'walked the hives', anchor: walked.start, focus: hives.end, source: 'pointer' });
    assert.equal((await d.types()).at(-1), 'click');
    await d.clear();
    await page.keyboard.press('Escape');
    assert.deepEqual(await d.types(), ['selectionrequest', 'selectionchange', 'select', 'caretchange']);
    assert.equal((await d.events('select'))[0].source, 'keyboard');
    assert.equal((await d.events('selectionrequest'))[0].source, 'keyboard');
    assert.deepEqual((await d.state()).caret, { anchor: hives.end, focus: hives.end, affinity: 'upstream' });
  });

  await step('what the host sets says so; a silent one emits and announces nothing', async () => {
    await d.clear();
    await page.evaluate(() => window.e2e.viewer.setSelection(window.e2e.at('dawn')));
    assert.deepEqual(await d.types(), ['selectionchange', 'select', 'caretchange']);
    assert.ok((await d.events('select')).concat(await d.events('caretchange')).every((e) => e.source === 'api'));
    assert.match(await page.$eval('.pv-live', (e) => e.textContent), /4 characters selected/);
    await d.clear();
    await page.evaluate(() => window.e2e.viewer.setSelection(window.e2e.at('lid'), { silent: true, direction: 'backward' }));
    assert.deepEqual(await d.types(), []);
    assert.match(await page.$eval('.pv-live', (e) => e.textContent), /4 characters selected/);
    const lid = await d.at('lid');
    const { caret, selection } = await d.state();
    assert.deepEqual([caret.anchor, caret.focus], [lid.end, lid.start]);
    assert.deepEqual(selection, lid);
  });

  await step('a press the host refused starts nothing and its click clears nothing', async () => {
    const lid = await d.at('lid');
    await d.set('refuse.pointerdown', true);
    await d.clear();
    await d.click('care');
    assert.deepEqual(await d.types(), ['pointerdown', 'click']);
    assert.equal((await d.events('pointerdown'))[0].defaultPrevented, true);
    await d.clear();
    await d.drag(['brood', 'start'], ['brood', 'end']);
    assert.deepEqual((await d.types()).filter((t) => t !== 'click'), ['pointerdown']);
    await d.set('refuse.pointerdown', false);
    assert.deepEqual((await d.state()).selection, lid);
  });

  await step('a request a listener refused changes nothing', async () => {
    const lid = await d.at('lid');
    await d.set('refuse.request', true);
    await d.clear();
    await d.drag(['brood', 'start'], ['brood', 'end']);
    const requests = await d.events('selectionrequest');
    assert.ok(requests.length >= 2 && requests.every((r) => r.defaultPrevented === true));
    assert.equal((await d.events('selectionchange')).length, 0);
    assert.equal((await d.events('select')).length, 0);
    await d.set('refuse.request', false);
    assert.deepEqual((await d.state()).selection, lid);
  });

  await step('off the text the press tells the nearest place; released far from it, it is no click', async () => {
    // In the left margin, level with a line of the first paragraph.
    const line = await d.pointOf('lifting', 'middle');
    const edge = await page.evaluate(() => window.e2e.viewer.pageToClient(0, 12, 0));
    await d.settle();
    await d.clear();
    await page.mouse.move(edge.x, line.y);
    await page.mouse.down();
    await page.mouse.move(edge.x, line.y + 30, { steps: 3 });
    await page.mouse.up();
    assert.deepEqual(await d.types(), ['pointerdown']);
    const [down] = await d.events('pointerdown');
    assert.equal(down.offset, undefined);
    // The start of the line the point is level with.
    const lifting = await d.at('lifting');
    const first = await page.evaluate((o) => {
      const { viewer } = window.e2e;
      const y = viewer.rangeRects({ start: o, end: o + 1 })[0].rect.y;
      let k = o;
      while (k > 0 && viewer.rangeRects({ start: k - 1, end: k })[0]?.rect.y === y) k--;
      return k;
    }, lifting.start);
    assert.equal(down.nearestOffset, first);
    // Released two px away: a click.
    await d.settle();
    await d.clear();
    await page.mouse.move(edge.x, line.y);
    await page.mouse.down();
    await page.mouse.move(edge.x + 2, line.y + 1);
    await page.mouse.up();
    const types = await d.types();
    assert.equal(types[0], 'pointerdown');
    assert.equal(types.at(-1), 'click');
  });

  await step('a press inside a layer\'s mount is the layer\'s, unless the layer hands it on', async () => {
    const centre = (selector) => page.$eval(selector, (el) => {
      const r = el.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    });
    const tool = await centre('.e2e-tool');
    await page.evaluate(() => window.e2e.viewer.setSelection(window.e2e.at('lid'), { silent: true }));
    await d.settle();
    await d.clear();
    await page.mouse.move(tool.x, tool.y);
    await page.mouse.click(tool.x, tool.y);
    assert.deepEqual(await page.evaluate(() => window.e2e.dom), ['tool:0']);
    assert.deepEqual(await d.types(), []);
    assert.equal((await d.events('hover')).length, 0);
    assert.deepEqual((await d.state()).selection, await d.at('lid'));
    // A mark that hands its presses on: the viewer acts, and the mark
    // still gets the click of a press the viewer took.
    const tag = await centre('.e2e-tag');
    await d.settle();
    await d.clear();
    await page.mouse.click(tag.x, tag.y);
    assert.deepEqual(await page.evaluate(() => window.e2e.dom), ['tag:0']);
    const types = await d.types();
    assert.equal(types[0], 'pointerdown');
    assert.equal(types.at(-1), 'click');
    // The press was on the text under the mark, and the viewer's.
    assert.equal(typeof (await d.events('pointerdown'))[0].offset, 'number');
    assert.equal((await d.state()).selection, null);
  });
  await page.close();

  // --- a host that holds the selection ----------------------------------
  const held = await open('select.html?controlled=1');
  const h = driver(held);
  const shown = async () => {
    const st = await h.state();
    assert.deepEqual(st.caret && [st.caret.anchor, st.caret.focus], st.host.caret && [st.host.caret.anchor, st.host.caret.focus]);
    assert.equal(st.host.differed, 0, 'a frame showed a selection the host had not set');
    return st;
  };

  await step('a host that holds the selection: the viewer asks, and shows what the host sets', async () => {
    await h.clear();
    await h.drag(['hives at dawn', 'start'], ['hives at dawn', 'end']);
    const st = await shown();
    assert.deepEqual(st.selection, await h.at('hives at dawn'));
    const types = await h.types();
    assert.ok(types.includes('selectionrequest'));
    assert.ok(!types.includes('selectionchange') && !types.includes('select') && !types.includes('caretchange'), types.join(' '));
    assert.equal((await h.events('selectionrequest')).at(-1).final, true);
  });

  await step('a host that refuses every second selection: the viewer never shows one it did not set', async () => {
    await held.evaluate(() => { window.e2e.host.alternate = true; window.e2e.host.open = true; });
    const words = ['with care', 'brood', 'honey', 'the queen'];
    const expected = [];
    for (const [i, w] of words.entries()) {
      await h.drag([w, 'start'], [w, 'end']);
      if (i % 2 === 0) expected.push(await h.at(w));
      const st = await shown();
      assert.deepEqual(st.selection, expected.at(-1), `after ${w}`);
      if (stills && i < 2) {
        mkdirSync(stills, { recursive: true });
        await held.screenshot({ path: path.join(stills, `select-${i === 0 ? 'taken' : 'refused'}.png`) });
      }
    }
    assert.equal(expected.length, 2);
    // Escape too is a request: this one is taken, the next refused.
    await held.keyboard.press('Escape');
    assert.equal((await shown()).selection, null);
    await held.evaluate(() => { window.e2e.host.alternate = false; window.e2e.host.open = true; });
  });

  await step('Shift + press extends from the anchor the host holds', async () => {
    const walked = await h.at('walked');
    const hives = await h.at('hives');
    await held.evaluate((o) => {
      window.e2e.host.caret = { anchor: o, focus: o, affinity: 'downstream' };
      window.e2e.viewer.setSelection(window.e2e.host.caret, { silent: true });
    }, walked.start);
    await h.clear();
    await h.click('hives', 'end', { shift: true });
    const requests = await h.events('selectionrequest');
    assert.ok(requests.every((r) => r.anchor === walked.start));
    assert.deepEqual((await shown()).selection, { start: walked.start, end: hives.end });
  });
  await held.close();

  // --- with a caret drawn ------------------------------------------------
  const typed = await open('select.html?controlled=1&caret=1');
  const t = driver(typed);
  await step('with a caret, the keys ask too, and the host\'s answer keeps the goal of a run of lines', async () => {
    await t.click('dawn', 'end');
    let st = await t.state();
    assert.deepEqual(st.caret, st.host.caret);
    assert.equal(st.caret.focus, (await t.at('dawn')).end);
    const box = () => typed.$eval('.pv-caret', (el) => { const r = el.getBoundingClientRect(); return { x: r.x, y: r.y }; });
    await t.clear();
    await typed.keyboard.press('End');
    const right = (await box()).x;
    // Down the ends of the lines to the paragraph's short last line, then
    // one more: the end of the next line, as far right as the first.
    let before = await box();
    let short = false;
    for (let i = 0; i < 12; i++) {
      await typed.keyboard.press('ArrowDown');
      const now = await box();
      assert.ok(now.y > before.y, 'a line down');
      if (short) {
        assert.ok(Math.abs(now.x - right) < 3, `the line's end after a short line: ${now.x} for ${right}`);
        break;
      }
      short = now.x < right - 40;
      before = now;
    }
    assert.ok(short, 'came to a short line');
    const requests = await t.events('selectionrequest');
    assert.ok(requests.length >= 3 && requests.every((r) => r.source === 'keyboard' && r.final === true));
    assert.equal((await t.events('caretchange')).length, 0);
    st = await t.state();
    assert.deepEqual(st.caret, st.host.caret);
    assert.equal(st.host.differed, 0);
    // A double click asks for the word at the second press.
    await t.clear();
    await t.click('frames', 'middle', { count: 2 });
    assert.ok((await t.types()).includes('dblclick'));
    assert.deepEqual((await t.state()).selection, await t.at('frames'));
  });
  await typed.close();
}
