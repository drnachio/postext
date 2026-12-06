// Writing on the page (#1791), in a real book: the checks of the page
// editor on a chapter of The Postext Guide.
import assert from 'node:assert/strict';

const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

export async function guideChecks({ open, step, stills }) {
  const page = await open('edit.html?doc=guide');
  const SENTENCE = ' Every key typed here is laid out on the page before the next one comes, a hundred of them in a row.';
  await step('edit (guide): in the title a chapter opens with, the caret stands at the click; the arrows, Home and End walk it and a letter goes in there', async () => {
    const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
    const before = await page.evaluate(() => window.e2e.md);
    // The chapter's own title: the heading its band paints (#1810).
    const title = /^# (.+?)(?: \{.*)?$/m.exec(before);
    const start = title.index + 2;
    const end = start + title[1].length;
    await page.evaluate((at) => window.e2e.viewer.revealOffset(at, { block: 'center' }), start);
    await frames(page);
    const box = await page.evaluate((at) => window.e2e.titleBox(at), start);
    assert.ok(box, 'a design paints the title');
    assert.deepEqual([box.start, box.end], [start, end]);
    const caret = () => page.evaluate(() => {
      const r = document.querySelector('.pv-caret').getBoundingClientRect();
      return { x: r.left + r.width / 2, top: r.top, bottom: r.bottom, focus: window.e2e.viewer.caret?.focus };
    });
    // The caret spans the line's leading, a little more than the box of
    // its letters: never the number set beside the title, three times as tall.
    const line = (box.bottom - box.top) / box.lines;
    const inTitle = (c) => c.x > box.left - 2 && c.x < box.right + 2 && c.top > box.top - line * 0.3 && c.bottom < box.bottom + line * 0.3
      && c.bottom - c.top < line * 1.6;
    const at = await page.evaluate((offset) => window.e2e.clientOf(offset), start + 3);
    await page.mouse.click(at.x, at.y);
    await frames(page);
    let c = await caret();
    assert.equal(c.focus, start + 3);
    assert.ok(inTitle(c), `the caret at ${JSON.stringify(c)} is in the title ${JSON.stringify(box)}`);
    assert.ok(Math.abs(c.x - at.x) < 1.5, `the caret stands at ${c.x}, the click at ${at.x}`);
    // Each arrow moves the caret one character, in the text and on the page.
    let last = c.x;
    for (let i = 1; i <= 3; i++) {
      await page.keyboard.press('ArrowRight');
      await frames(page);
      c = await caret();
      assert.equal(c.focus, start + 3 + i);
      assert.ok(inTitle(c) && c.x > last + 0.5, `Right ${i}: the caret went from ${last} to ${c.x}`);
      last = c.x;
    }
    await page.keyboard.press('ArrowLeft');
    await frames(page);
    c = await caret();
    assert.equal(c.focus, start + 5);
    assert.ok(inTitle(c) && c.x < last - 0.5);
    await page.keyboard.press('Home');
    await frames(page);
    c = await caret();
    assert.equal(c.focus, start);
    assert.ok(inTitle(c) && c.x < box.left + 3, `Home: the caret at ${c.x}, the title from ${box.left}`);
    await page.keyboard.press('End');
    await frames(page);
    c = await caret();
    assert.ok(c.focus > start && c.focus <= end && inTitle(c), `End: the caret at ${JSON.stringify(c)}`);
    // A letter typed in the title goes in at the caret, and the caret
    // stays in the title, one letter on.
    await page.keyboard.press('Home');
    for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowRight');
    await frames(page);
    const x0 = (await caret()).x;
    assert.equal((await caret()).focus, start + 3);
    await page.keyboard.type('x');
    await settled();
    const typed = await page.evaluate(() => window.e2e.md);
    assert.equal(typed, before.slice(0, start + 3) + 'x' + before.slice(start + 3));
    c = await caret();
    assert.equal(c.focus, start + 4);
    assert.ok(c.x > x0 + 0.5 && c.top > box.top - line * 0.3 && c.bottom < box.bottom + line * 1.3, `after the letter the caret is at ${JSON.stringify(c)}`);
    if (stills) await page.screenshot({ path: `${stills}/edit-guide-title.png` });
    await page.keyboard.press('Backspace');
    await settled();
    assert.equal(await page.evaluate(() => window.e2e.md), before);
    assert.equal((await caret()).focus, start + 3);
  });

  await step('edit (guide): one hundred keystrokes at 12 per second lose none', async () => {
    assert.equal(SENTENCE.length, 100);
    const place = await page.evaluate(() => {
      // The end of a paragraph of running text on the first page.
      const md = window.e2e.md;
      const blocks = md.split('\n\n');
      const para = blocks.find((b) => /^[A-Z]/.test(b) && b.length > 200 && !b.includes('\n'));
      const end = md.indexOf(para) + para.length;
      window.e2e.viewer.revealOffset(end, { block: 'center' });
      return { end, tail: para.slice(-30), pages: window.e2e.viewer.document.pages.length, chars: md.length };
    });
    await frames(page);
    const at = await page.evaluate((end) => window.e2e.clientOf(end, 'upstream'), place.end);
    await page.mouse.click(at.x, at.y);
    assert.equal(await page.evaluate(() => window.e2e.viewer.caret?.focus), place.end);
    await page.evaluate(() => { window.e2e.edits.length = 0; window.e2e.layouts.length = 0; });
    const t0 = Date.now();
    await page.keyboard.type(SENTENCE, { delay: 1000 / 12 });
    const typedIn = Date.now() - t0;
    await page.evaluate(() => window.e2e.editor.settled());
    await frames(page);
    const s = await page.evaluate(() => ({ md: window.e2e.md, shown: window.e2e.shown === window.e2e.md, edits: window.e2e.edits.length, pending: window.e2e.edits.filter((e) => e.pending).length, layouts: window.e2e.layouts.length, caret: window.e2e.viewer.caret.focus }));
    assert.ok(s.md.includes(place.tail + SENTENCE + '\n'), 'the sentence stands whole at the end of the paragraph');
    assert.equal(s.md.length, place.chars + 100);
    assert.equal(s.edits, 100);
    assert.equal(s.shown, true);
    assert.equal(s.caret, place.end + 100);
    console.log(`     ${place.pages} pages, ${place.chars} characters; 100 keys in ${typedIn} ms, ${s.layouts} layouts caught up with the text, ${s.pending} keys came while one was on its way`);
    if (stills) await page.screenshot({ path: `${stills}/edit-guide-typed.png` });
  });
  await page.close();
}
