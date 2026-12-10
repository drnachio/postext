// Writing on the page (#1791) in the text an exercise sets and among the
// letters of a chip (#1812, #1811, #1818, #1825), in The Postext Guide: a click,
// the arrows and a letter, each at its character. And a space typed where
// the line after a forced break begins (#1809), and a click on a page
// that holds a comic strip (#1817). And the arrows through a box's title
// (#1888).
import assert from 'node:assert/strict';

const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

/** Two texts are one: where they part, when they do. */
function same(text, expected, what) {
  let i = 0;
  while (i < text.length && text[i] === expected[i]) i++;
  assert.ok(text === expected, `${what}: at ${i} the text reads ${JSON.stringify(text.slice(i - 20, i + 30))}, not ${JSON.stringify(expected.slice(i - 20, i + 30))}`);
}

/** Click in `words` of the page's text, walk it with the arrows and type
 *  a letter there: the caret stands at each character in turn, and the
 *  letter is in the source where the caret was. */
async function write(page, words, still) {
  const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
  const before = await page.evaluate(() => window.e2e.md);
  const start = before.indexOf(words);
  assert.ok(start > 0, `the chapter holds ${JSON.stringify(words)}`);
  await page.evaluate((at) => window.e2e.viewer.revealOffset(at, { block: 'center' }), start);
  await frames(page);
  const caret = () => page.evaluate(() => {
    const r = document.querySelector('.pv-caret').getBoundingClientRect();
    return { x: r.left + r.width / 2, top: r.top, bottom: r.bottom, focus: window.e2e.viewer.caret?.focus };
  });
  const sameLine = (a, b) => Math.abs(a.top - b.top) < 2 && Math.abs(a.bottom - b.bottom) < 2;
  // A click on the third letter: the caret stands there, not at the start
  // of the exercise or of the chip's box.
  const at = await page.evaluate((offset) => window.e2e.clientOf(offset), start + 2);
  await page.mouse.click(at.x, at.y);
  await frames(page);
  let c = await caret();
  assert.equal(c.focus, start + 2, `a click in ${JSON.stringify(words)}`);
  assert.ok(Math.abs(c.x - at.x) < 1.5, `the caret stands at ${c.x}, the click at ${at.x}`);
  const first = await page.evaluate((offset) => window.e2e.clientOf(offset), start);
  assert.ok(c.x > first.x + 2, `the third letter at ${c.x}, the first at ${first.x}`);
  // Each arrow moves the caret one character, in the text and on the page.
  let last = c;
  for (let i = 1; i <= 2; i++) {
    await page.keyboard.press('ArrowRight');
    await frames(page);
    c = await caret();
    assert.equal(c.focus, start + 2 + i);
    assert.ok(sameLine(c, last) && c.x > last.x + 0.5, `Right ${i} in ${JSON.stringify(words)}: the caret went from ${last.x} to ${c.x}`);
    last = c;
  }
  await page.keyboard.press('ArrowLeft');
  await frames(page);
  c = await caret();
  assert.equal(c.focus, start + 3);
  assert.ok(sameLine(c, last) && c.x < last.x - 0.5);
  // A letter goes in at the caret, which stays beside it.
  await page.keyboard.type('x');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before.slice(0, start + 3) + 'x' + before.slice(start + 3), `a letter typed in ${JSON.stringify(words)}`);
  const typed = await caret();
  assert.equal(typed.focus, start + 4);
  // A chip that grows by a letter may go to the next line with its box.
  assert.ok(!sameLine(typed, c) || typed.x > c.x + 0.5, `after the letter the caret went from ${c.x} to ${typed.x}`);
  const letter = await page.evaluate((offset) => window.e2e.clientOf(offset, 'upstream'), start + 4);
  assert.ok(Math.abs(typed.x - letter.x) < 1.5 && letter.y > typed.top && letter.y < typed.bottom, `the caret at ${JSON.stringify(typed)}, the place after the letter at ${JSON.stringify(letter)}`);
  if (still) await page.screenshot({ path: still });
  await page.keyboard.press('Backspace');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before, `the letter deleted from ${JSON.stringify(words)}`);
  assert.equal((await caret()).focus, start + 3);
}

/** A forced break entered before `words` (Shift+Enter), then a space
 *  where the new line begins (#1809): the space moves the caret along the
 *  line, a Backspace takes it alone and the next one takes the break.
 *  `broken`: what the break is written as. `heading`: the text is a
 *  heading set in its column, where print sets a space for the break and
 *  the editing layout opens a line (#1867). */
async function spaceAfterBreak(page, words, broken, still, heading = false) {
  const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
  const before = await page.evaluate(() => window.e2e.md);
  const start = before.indexOf(words);
  assert.ok(start > 0, `the chapter holds ${JSON.stringify(words)}`);
  await page.evaluate((at) => window.e2e.viewer.revealOffset(at, { block: 'center' }), start);
  await frames(page);
  const caret = () => page.evaluate(() => {
    const r = document.querySelector('.pv-caret').getBoundingClientRect();
    return { x: r.left + r.width / 2, top: r.top, bottom: r.bottom, focus: window.e2e.viewer.caret?.focus };
  });
  const sameLine = (a, b) => Math.abs(a.top - b.top) < 2 && Math.abs(a.bottom - b.bottom) < 2;
  const at = await page.evaluate((offset) => window.e2e.clientOf(offset), start);
  await page.mouse.click(at.x, at.y);
  await frames(page);
  const clicked = await caret();
  assert.equal(clicked.focus, start, `a click before ${JSON.stringify(words)}`);
  await page.keyboard.down('Shift');
  await page.keyboard.press('Enter');
  await page.keyboard.up('Shift');
  await settled();
  const cut = before.slice(0, start) + broken + before.slice(start);
  same(await page.evaluate(() => window.e2e.md), cut, `a forced break before ${JSON.stringify(words)}`);
  const opened = await caret();
  assert.equal(opened.focus, start + broken.length);
  // In a heading too: under editing its break opens a line (#1867).
  assert.ok(opened.top > clicked.top + 2, `the caret went down a line, from ${clicked.top} to ${opened.top}`);
  // The space has a place: the caret goes along the line by its width,
  // and the word after it stands at the caret.
  await page.keyboard.press('Space');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before.slice(0, start) + broken + ' ' + before.slice(start), `a space typed after the break before ${JSON.stringify(words)}`);
  const spaced = await caret();
  assert.equal(spaced.focus, start + broken.length + 1);
  assert.ok(sameLine(spaced, opened) && spaced.x > opened.x + 0.5, `the space moved the caret from ${opened.x} to ${spaced.x}`);
  const word = await page.evaluate((offset) => window.e2e.clientOf(offset), start + broken.length + 1);
  assert.ok(Math.abs(word.x - spaced.x) < 1.5, `the word stands at ${word.x}, the caret at ${spaced.x}`);
  if (still) await page.screenshot({ path: still });
  // Left and Right walk the space as a character.
  await page.keyboard.press('ArrowLeft');
  await frames(page);
  let c = await caret();
  assert.equal(c.focus, start + broken.length);
  assert.ok(sameLine(c, spaced) && Math.abs(c.x - opened.x) < 1.5, `Left before the space: the caret at ${c.x}, the line's start at ${opened.x}`);
  await page.keyboard.press('ArrowRight');
  await frames(page);
  c = await caret();
  assert.equal(c.focus, start + broken.length + 1);
  assert.ok(Math.abs(c.x - spaced.x) < 1.5);
  // Backspace takes the space alone, then the break.
  await page.keyboard.press('Backspace');
  await settled();
  same(await page.evaluate(() => window.e2e.md), cut, `the space deleted before ${JSON.stringify(words)}`);
  c = await caret();
  assert.equal(c.focus, start + broken.length);
  assert.ok(sameLine(c, opened) && Math.abs(c.x - opened.x) < 1.5, `after the Backspace the caret is at ${c.x}, the line's start at ${opened.x}`);
  await page.keyboard.press('Backspace');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before, `the break deleted before ${JSON.stringify(words)}`);
  // In a heading the space written before the break went with it: the
  // caret stands where the break was, before that space.
  assert.equal((await caret()).focus, heading && before[start - 1] === ' ' ? start - 1 : start);
}

/** Backspace right after a chip's box takes the chip's last letter, and
 *  the letter typed again goes back into the box (#1818). */
async function boxEdge(page, words) {
  const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
  const before = await page.evaluate(() => window.e2e.md);
  const start = before.indexOf(words);
  const close = before.indexOf(']', start);
  const after = before.indexOf('}', close) + 1;
  const focus = () => page.evaluate(() => window.e2e.viewer.caret?.focus);
  // The place after the last letter, then one more step: past the box.
  const at = await page.evaluate((offset) => window.e2e.clientOf(offset, 'upstream'), close);
  await page.mouse.click(at.x - 1, at.y);
  await frames(page);
  assert.equal(await focus(), close, 'a click at the last letter of the chip');
  await page.keyboard.press('ArrowRight');
  await frames(page);
  assert.equal(await focus(), after, 'Right from the last letter stands after the box');
  await page.keyboard.press('Backspace');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before.slice(0, close - 1) + before.slice(close), 'Backspace after the box takes the last letter');
  assert.equal(await focus(), close - 1);
  await page.keyboard.type(before[close - 1]);
  await settled();
  same(await page.evaluate(() => window.e2e.md), before, 'the letter typed again is inside the box');
  assert.equal(await focus(), close);
}

/** The places of the caret among the `n` letters of a chip that opens
 *  with `words` stand where the page paints the letters (#1825): each is
 *  compared with the text before it, measured here in the chip's face. A
 *  click on the left of a letter stands before it, and a letter typed
 *  goes in there. */
async function atLetters(page, words, n, still) {
  const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
  const before = await page.evaluate(() => window.e2e.md);
  const start = before.indexOf(words);
  assert.ok(start > 0, `the chapter holds ${JSON.stringify(words)}`);
  await page.evaluate((at) => window.e2e.viewer.revealOffset(at, { block: 'center' }), start);
  await frames(page);
  const got = await page.evaluate((from, count) => {
    const text = window.e2e.md.slice(from, from + count);
    let run = null;
    for (const b of window.e2e.viewer.document.blocks) {
      for (const l of b.lines) for (const s of l.segments ?? []) if (s.chip?.runs.length === 1 && s.chip.runs[0].text === text) run ??= s.chip.runs[0];
    }
    if (!run) return null;
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.font = run.fontString;
    const whole = ctx.measureText(text).width;
    return {
      font: run.fontString,
      at: Array.from({ length: count + 1 }, (_, k) => window.e2e.clientOf(from + k, k === count ? 'upstream' : 'downstream')),
      shares: Array.from({ length: count + 1 }, (_, k) => ctx.measureText(text.slice(0, k)).width / whole),
    };
  }, start, n);
  assert.ok(got, `a chip reads ${JSON.stringify(before.slice(start, start + n))}`);
  const from = got.at[0].x;
  const width = got.at[n].x - from;
  const edge = (k) => from + got.shares[k] * width;
  for (let k = 0; k <= n; k++) {
    assert.ok(Math.abs(got.at[k].x - edge(k)) < 0.75, `the caret before letter ${k} of ${JSON.stringify(words)} stands at ${got.at[k].x}, the letter is painted at ${edge(k)} (${got.font})`);
  }
  // The letter whose left edge is farthest from an even share of the
  // chip's text: a click on its left quarter stands before it.
  let k = 1;
  for (let j = 1; j < n; j++) if (Math.abs(got.shares[j] - j / n) > Math.abs(got.shares[k] - k / n)) k = j;
  await page.mouse.click(edge(k) + (edge(k + 1) - edge(k)) * 0.25, got.at[k].y);
  await frames(page);
  const focus = () => page.evaluate(() => window.e2e.viewer.caret?.focus);
  assert.equal(await focus(), start + k, `a click on the left of letter ${k} of ${JSON.stringify(words)}`);
  await page.keyboard.type('x');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before.slice(0, start + k) + 'x' + before.slice(start + k), `a letter typed between two letters of ${JSON.stringify(words)}`);
  if (still) await page.screenshot({ path: still });
  await page.keyboard.press('Backspace');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before, 'the letter deleted from the chip');
}

// A word of a bank is a chip with no mark around its letters (#1836): its
// first stop is its first letter's, and every press of an arrow moves the
// caret, into the word, along it and out of it at both ends.
async function walksWord(page, word, before, still) {
  const start = (await page.evaluate(() => window.e2e.md)).indexOf(word);
  const n = word.length;
  const caret = () => page.evaluate(() => {
    const r = document.querySelector('.pv-caret').getBoundingClientRect();
    return { x: r.left + r.width / 2, focus: window.e2e.viewer.caret?.focus };
  });
  const [first, second] = await page.evaluate((at) => [window.e2e.clientOf(at), window.e2e.clientOf(at + 1)], start);
  await page.mouse.click(first.x + (second.x - first.x) * 0.25, first.y);
  await frames(page);
  let c = await caret();
  assert.equal(c.focus, start, `a click on the left of the first letter of ${JSON.stringify(word)}`);
  assert.ok(Math.abs(c.x - first.x) < 1.5, `the caret stands at ${c.x}, the first letter at ${first.x}`);
  if (still) await page.screenshot({ path: still, clip: { x: first.x - 150, y: first.y - 35, width: 300, height: 70 } });
  for (let k = 1; k <= n; k++) {
    const last = c;
    await page.keyboard.press('ArrowRight');
    await frames(page);
    c = await caret();
    assert.equal(c.focus, start + k, `Right ${k} from the start of ${JSON.stringify(word)}`);
    assert.ok(c.x > last.x + 0.5, `Right ${k}: the caret went from ${last.x} to ${c.x}`);
  }
  await page.keyboard.press('ArrowRight');
  await frames(page);
  assert.notEqual((await caret()).focus, start + n, `Right at the end of ${JSON.stringify(word)} leaves the word`);
  await page.keyboard.press('ArrowLeft');
  await frames(page);
  for (let k = n; k >= 1; k--) {
    assert.equal((await caret()).focus, start + k, `Left back to letter ${k} of ${JSON.stringify(word)}`);
    await page.keyboard.press('ArrowLeft');
    await frames(page);
  }
  assert.equal((await caret()).focus, start);
  await page.keyboard.press('ArrowLeft');
  await frames(page);
  assert.equal((await caret()).focus, before, `Left at the start of ${JSON.stringify(word)} goes to the end of the word before it`);
}

/** The arrows walk the title a box prints from its fence (#1888): Left
 *  from the box's first letter stands after the title's last one, each
 *  letter of the title in turn, the end of the text before the box, and
 *  Right takes the caret back the same way. */
async function walksBoxTitle(page, title, still) {
  const md = await page.evaluate(() => window.e2e.md);
  const start = md.indexOf(`title="${title}"`) + 'title="'.length;
  const end = start + title.length;
  const body = md.indexOf('\n', end) + 1;
  const caret = () => page.evaluate(() => {
    const r = document.querySelector('.pv-caret').getBoundingClientRect();
    return { x: r.left + r.width / 2, top: r.top, focus: window.e2e.viewer.caret?.focus };
  });
  const press = async (key) => { await page.keyboard.press(key); await frames(page); return caret(); };
  await page.evaluate((at) => window.e2e.viewer.revealOffset(at, { block: 'center' }), body);
  await frames(page);
  const at = await page.evaluate((offset) => window.e2e.clientOf(offset), body);
  await page.mouse.click(at.x, at.y);
  await frames(page);
  const first = await caret();
  assert.equal(first.focus, body, 'a click at the first letter of the box');
  let c = await press('ArrowLeft');
  assert.equal(c.focus, end, 'Left from the box\'s first letter stands after its title');
  assert.ok(c.top < first.top - 2, `the caret went up into the title: ${c.top}, the box text at ${first.top}`);
  if (still) await page.screenshot({ path: still, clip: { x: c.x - 200, y: c.top - 30, width: 300, height: 90 } });
  for (let k = end - 1; k >= start; k--) assert.equal((c = await press('ArrowLeft')).focus, k, `Left to letter ${k - start} of the title`);
  const before = (c = await press('ArrowLeft')).focus;
  assert.ok(before < md.lastIndexOf(':::callout', start), `Left from the title's first letter leaves the box: ${before}`);
  assert.equal((await press('ArrowRight')).focus, start, 'Right from the text before the box stands at the title\'s first letter');
  for (let k = start + 1; k <= end; k++) assert.equal((await press('ArrowRight')).focus, k, `Right to letter ${k - start} of the title`);
  assert.equal((await press('ArrowRight')).focus, body, 'Right from the title\'s end stands before the box\'s first letter');
  assert.equal((await press('ArrowRight')).focus, body + 1);
}

export async function writtenChecks({ open, step, stills }) {
  await step('edit (guide): the arrows walk a box\'s title, from the text before the box into the title and on into the box\'s first line, and back', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent('title="Two boxes, one block"')}`);
    await walksBoxTitle(page, 'Two boxes, one block', stills && `${stills}/edit-guide-box-title.png`);
    await page.close();
  });
  await step('edit (guide): in the statement, an option and a side of a pair of an exercise, the caret stands at the click; the arrows walk the words and a letter goes in there, in a word of the bank too', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':::exercise{level=1}')}`);
    await write(page, 'Which of these does the configuration decide', stills && `${stills}/edit-guide-exercise-statement.png`);
    await write(page, 'The colour of the chapter band', stills && `${stills}/edit-guide-exercise-option.png`);
    await write(page, 'A learning platform', stills && `${stills}/edit-guide-exercise-pair.png`);
    await write(page, 'margin', stills && `${stills}/edit-guide-exercise-bank.png`);
    // Each letter of the word where Chrome paints it, the first too.
    await atLetters(page, 'margin', 6, stills && `${stills}/edit-guide-bank-letters.png`);
    const md = await page.evaluate(() => window.e2e.md);
    await walksWord(page, 'margin', md.indexOf('column', md.indexOf('margin')) + 'column'.length, stills && `${stills}/edit-guide-bank-first.png`);
    await page.close();
  });
  await step('edit (guide): a space typed where the line after a forced break begins moves the caret by a space, in a paragraph and in a heading; Backspace takes it alone', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':::exercise{level=1}')}`);
    await spaceAfterBreak(page, 'schoolbook are among', '\\\n', stills && `${stills}/edit-guide-break-space-paragraph.png`);
    await spaceAfterBreak(page, 'kinds\n', '\\\\ ', stills && `${stills}/edit-guide-break-space-heading.png`, true);
    await page.close();
  });
  await step('edit (guide): among the letters of a chip, the caret stands at the click, the arrows walk the letters and a letter goes in there; the edge of the box is no character for Backspace; each letter has its place where the page paints it', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':chip[allow]')}`);
    const words = await page.evaluate(() => window.e2e.md.indexOf(':chip[allow]'));
    assert.ok(words > 0);
    await write(page, 'allow]{', stills && `${stills}/edit-guide-chip.png`);
    await boxEdge(page, 'allow]{');
    await atLetters(page, 'allow]{', 5, stills && `${stills}/edit-guide-chip-letters.png`);
    await page.close();
  });
  await step('edit (guide): on a page that holds a comic strip, a click on a paragraph sets the caret there and a letter goes in; a click on a balloon sets it among the balloon\'s words', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':::strip')}`);
    const settled = async () => { await page.evaluate(() => window.e2e.editor.settled()); await frames(page); };
    const caret = () => page.evaluate(() => {
      const r = document.querySelector('.pv-caret').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: (r.top + r.bottom) / 2, focus: window.e2e.viewer.caret?.focus };
    });
    // The first paragraph under the strip, on the strip's own page (#1817).
    const under = await page.evaluate(() => {
      const doc = window.e2e.viewer.document;
      const pageIndex = doc.pages.findIndex((p) => (p.floats ?? []).some((f) => f.comic) || p.columns.some((c) => c.blocks.some((b) => b.comic)));
      const b = doc.blocks.filter((x) => x.pageIndex === pageIndex && x.type === 'paragraph' && x.lines.length > 2).sort((m, n) => m.bbox.y - n.bbox.y || m.bbox.x - n.bbox.x)[0];
      return b ? b.sourceStart + 14 : -1;
    });
    assert.ok(under > 0, 'a paragraph stands on the page of the strip');
    const press = async (offset) => {
      await page.evaluate((at) => window.e2e.viewer.revealOffset(at, { block: 'center' }), offset);
      await frames(page);
      const at = await page.evaluate((o) => window.e2e.clientOf(o), offset);
      await page.mouse.click(at.x, at.y);
      await frames(page);
      const c = await caret();
      assert.equal(c.focus, offset);
      assert.ok(Math.abs(c.x - at.x) < 1.5 && Math.abs(c.y - at.y) < 3, `the caret stands at ${JSON.stringify(c)}, the click at ${JSON.stringify(at)}`);
    };
    await press(under);
    if (stills) await page.screenshot({ path: `${stills}/edit-guide-strip-text.png` });
    const before = await page.evaluate(() => window.e2e.md);
    await page.keyboard.type('x');
    await settled();
    same(await page.evaluate(() => window.e2e.md), before.slice(0, under) + 'x' + before.slice(under), 'a letter typed under the strip');
    await page.keyboard.press('Backspace');
    await settled();
    same(await page.evaluate(() => window.e2e.md), before, 'the letter taken out again');
    await press(before.indexOf('The German edition') + 11);
    if (stills) await page.screenshot({ path: `${stills}/edit-guide-strip-balloon.png` });
    await page.close();
  });
}
