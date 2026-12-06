// Writing on the page (#1791) in the text an exercise sets and among the
// letters of a chip (#1812, #1811), in The Postext Guide: a click, the
// arrows and a letter, each at its character. And a space typed where the
// line after a forced break begins (#1809).
import assert from 'node:assert/strict';

const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

/** Two texts are one: where they part, when they do. */
function same(text, expected, what) {
  let i = 0;
  while (i < text.length && text[i] === expected[i]) i++;
  assert.ok(text === expected, `${what}: at ${i} the text reads ${JSON.stringify(text.slice(i - 20, i + 30))}, not ${JSON.stringify(expected.slice(i - 20, i + 30))}`);
}

/** Click in `words` of the page's text, walk it with the arrows and type
 *  a letter there: the caret stands at each character in turn. `typing`
 *  false: the words are a chip's, which the page editor writes as one
 *  character of its paragraph. */
async function write(page, words, still, typing = true) {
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
  if (!typing) {
    if (still) await page.screenshot({ path: still });
    return;
  }
  // A letter goes in at the caret, which stays beside it.
  await page.keyboard.type('x');
  await settled();
  same(await page.evaluate(() => window.e2e.md), before.slice(0, start + 3) + 'x' + before.slice(start + 3), `a letter typed in ${JSON.stringify(words)}`);
  const typed = await caret();
  assert.equal(typed.focus, start + 4);
  assert.ok(typed.x > c.x + 0.5, `after the letter the caret went from ${c.x} to ${typed.x}`);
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
 *  `broken`: what the break is written as. `column`: the text is a
 *  heading set in its column, where a forced break reads as a space, as
 *  it prints (a design sets it as a line of the title). */
async function spaceAfterBreak(page, words, broken, still, column = false) {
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
  if (column) assert.ok(sameLine(opened, clicked) && opened.x > clicked.x - 1.5, `the break reads as a space on the heading's line: the caret went from ${clicked.x} to ${opened.x}`);
  else assert.ok(opened.top > clicked.top + 2, `the caret went down a line, from ${clicked.top} to ${opened.top}`);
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
  assert.equal((await caret()).focus, column && before[start - 1] === ' ' ? start - 1 : start);
}

export async function writtenChecks({ open, step, stills }) {
  await step('edit (guide): in the statement, an option and a side of a pair of an exercise, the caret stands at the click; the arrows walk the words and a letter goes in there; in a word of the bank the caret walks the letters', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':::exercise{level=1}')}`);
    await write(page, 'Which of these does the configuration decide', stills && `${stills}/edit-guide-exercise-statement.png`);
    await write(page, 'The colour of the chapter band', stills && `${stills}/edit-guide-exercise-option.png`);
    await write(page, 'A learning platform', stills && `${stills}/edit-guide-exercise-pair.png`);
    await write(page, 'margin', stills && `${stills}/edit-guide-exercise-bank.png`, false);
    await page.close();
  });
  await step('edit (guide): a space typed where the line after a forced break begins moves the caret by a space, in a paragraph and in a heading; Backspace takes it alone', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':::exercise{level=1}')}`);
    await spaceAfterBreak(page, 'schoolbook are among', '\\\n', stills && `${stills}/edit-guide-break-space-paragraph.png`);
    await spaceAfterBreak(page, 'kinds\n', '\\\\ ', stills && `${stills}/edit-guide-break-space-heading.png`, true);
    await page.close();
  });
  await step('edit (guide): among the letters of a chip, the caret stands at the click and the arrows walk the letters', async () => {
    const page = await open(`edit.html?doc=guide&holds=${encodeURIComponent(':chip[allow]')}`);
    const words = await page.evaluate(() => window.e2e.md.indexOf(':chip[allow]'));
    assert.ok(words > 0);
    await write(page, 'allow]{', stills && `${stills}/edit-guide-chip.png`, false);
    await page.close();
  });
}
