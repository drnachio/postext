// Writing among the letters of a word (#1828): the caret stands at the
// edge of each letter as the page paints it, a click on a letter's left
// half stands before it and on its right half after it, and a letter
// typed goes in there.
import assert from 'node:assert/strict';

const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

/**
 * The word of the page's paragraphs whose letters are farthest from an
 * even share of its width: one the layout set as one segment, in letters
 * of the alphabet alone. Its letters are measured here, in the face the
 * segment is painted in.
 */
const pickWord = (page) => page.evaluate(() => {
  const { viewer, md, clientOf } = window.e2e;
  const ctx = document.createElement('canvas').getContext('2d');
  let best = null;
  for (const b of viewer.document.blocks) {
    if (b.type !== 'paragraph' || !b.sourceMap || !b.fontString) continue;
    for (const l of b.lines) {
      let within = 0;
      for (const s of l.segments ?? []) {
        const at = within;
        within += s.text.length;
        if (s.kind !== 'text' || s.bold || s.italic || s.fontString || !/^[a-z]{4,}$/.test(s.text)) continue;
        const start = b.sourceMap[l.plainStart - (b.plainPrefixLen ?? 0) + at];
        const n = s.text.length;
        if (start === undefined || md.slice(start, start + n) !== s.text || /[a-z]/i.test(md[start + n] ?? '') || /[a-z]/i.test(md[start - 1] ?? '')) continue;
        ctx.font = b.fontString;
        const whole = ctx.measureText(s.text).width;
        const shares = Array.from({ length: n + 1 }, (_, k) => ctx.measureText(s.text.slice(0, k)).width / whole);
        let k = 1;
        for (let j = 1; j < n; j++) if (Math.abs(shares[j] - j / n) > Math.abs(shares[k] - k / n)) k = j;
        const off = Math.abs(shares[k] - k / n) * whole;
        if (!best || off > best.off) best = { word: s.text, start, n, k, off, shares, font: b.fontString };
      }
    }
  }
  if (!best) return null;
  return { ...best, at: Array.from({ length: best.n + 1 }, (_, k) => clientOf(best.start + k, k === best.n ? 'upstream' : 'downstream')) };
});

export async function letterChecks({ open, step, stills }) {
  await step('edit (letters): inside a word the caret stands where each letter is painted; a click on the left half of a letter stands before it, on its right half after it, and a letter typed goes in between the two', async () => {
    const page = await open('edit.html');
    const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
    const got = await pickWord(page);
    assert.ok(got, 'a paragraph holds a word set as one segment');
    const { word, start, n, k } = got;
    const from = got.at[0].x;
    const width = got.at[n].x - from;
    const edge = (j) => from + got.shares[j] * width;
    // A word of narrow and wide letters: an even share of its width is
    // more than a pixel and a half from the letter picked.
    assert.ok(Math.abs(got.shares[k] - k / n) * width > 1.5, `the letters of ${JSON.stringify(word)} are of unlike widths (${got.font})`);
    for (let j = 0; j <= n; j++) {
      assert.ok(Math.abs(got.at[j].x - edge(j)) < 0.75, `the caret before letter ${j} of ${JSON.stringify(word)} stands at ${got.at[j].x}, the letter is painted at ${edge(j)} (${got.font})`);
    }
    const caret = () => page.evaluate(() => {
      const r = document.querySelector('.pv-caret').getBoundingClientRect();
      return { x: r.left + r.width / 2, top: r.top, bottom: r.bottom, focus: window.e2e.viewer.caret?.focus };
    });
    const press = async (share) => {
      await page.mouse.click(edge(k) + (edge(k + 1) - edge(k)) * share, got.at[k].y);
      await frames(page);
      return caret();
    };
    let c = await press(0.75);
    assert.equal(c.focus, start + k + 1, `a click on the right of letter ${k} of ${JSON.stringify(word)}`);
    assert.ok(Math.abs(c.x - edge(k + 1)) < 1.5, `the caret stands at ${c.x}, the letter ends at ${edge(k + 1)}`);
    // The second press comes late enough to be no double click.
    await new Promise((r) => setTimeout(r, 700));
    c = await press(0.25);
    assert.equal(c.focus, start + k, `a click on the left of letter ${k} of ${JSON.stringify(word)}`);
    assert.ok(Math.abs(c.x - edge(k)) < 1.5, `the caret stands at ${c.x}, the letter begins at ${edge(k)}`);
    // The letter goes in between the two, and the caret stays beside it.
    const before = await page.evaluate(() => window.e2e.md);
    await page.keyboard.type('x');
    await settled();
    assert.equal(await page.evaluate(() => window.e2e.md), before.slice(0, start + k) + 'x' + before.slice(start + k), `a letter typed between two letters of ${JSON.stringify(word)}`);
    const typed = await caret();
    assert.equal(typed.focus, start + k + 1);
    const after = await page.evaluate((offset) => window.e2e.clientOf(offset, 'upstream'), start + k + 1);
    assert.ok(Math.abs(typed.x - after.x) < 1.5 && after.y > typed.top && after.y < typed.bottom, `the caret at ${JSON.stringify(typed)}, the place after the letter at ${JSON.stringify(after)}`);
    if (stills) await page.screenshot({ path: `${stills}/edit-word-letters.png` });
    await page.keyboard.press('Backspace');
    await settled();
    assert.equal(await page.evaluate(() => window.e2e.md), before, 'the letter deleted from the word');
    assert.equal((await caret()).focus, start + k);
    await page.close();
  });
}
