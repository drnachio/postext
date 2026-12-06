// Writing on the page (#1791): the checks of the input surface and of the
// page editor, run through both of the surface's paths.
import assert from 'node:assert/strict';

const MOD = process.platform === 'darwin' ? 'Meta' : 'Control';
const ALT = 1;
const CTRL = 2;
const MODBIT = process.platform === 'darwin' ? 4 : CTRL;
const SECOND = 'Second paragraph, with words to select and a line or two of its own to break across the measure of the page.';

export async function editChecks(h) {
  for (const path of ['context', 'element']) {
    await surfaceChecks(h, path);
    await commitChecks(h, path);
  }
  await fontChecks(h);
  await guideChecks(h);
}

const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

/** A composition told by its end alone (`composition: 'commit'`). */
async function commitChecks({ open, step, stills }, path) {
  const page = await open(`edit.html?composition=commit${path === 'element' ? '&surface=element' : ''}`);
  const cdp = await page.createCDPSession();
  const name = (text) => `edit (${path}, commit): ${text}`;
  const state = () => page.evaluate(() => ({
    md: window.e2e.md,
    edits: window.e2e.edits.splice(0),
    preview: document.querySelector('.pv-composition')?.textContent ?? null,
    box: document.querySelector('.pv-composition')?.getBoundingClientRect().toJSON() ?? null,
    caretHidden: document.querySelector('.pv-caret') ? getComputedStyle(document.querySelector('.pv-caret')).display === 'none' : null,
  }));
  const at = await page.evaluate(() => window.e2e.clientOf(window.e2e.at('Last paragraph.') + 15, 'upstream'));
  await page.mouse.click(at.x, at.y);
  const before = (await state()).md;

  await step(name('the composed text is drawn at the caret and the text does not change'), async () => {
    for (const text of ['k', 'か', 'かん']) await cdp.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
    await frames(page);
    const s = await state();
    assert.equal(s.md, before);
    assert.deepEqual(s.edits, []);
    assert.equal(s.preview, 'かん');
    assert.equal(s.caretHidden, true);
    assert.ok(Math.abs(s.box.left - at.x) < 3 && s.box.top < at.y && s.box.bottom > at.y, `the composed text is at ${s.box.left},${s.box.top}; the caret at ${at.x},${at.y}`);
    if (stills) await page.screenshot({ path: `${stills}/edit-${path}-commit-composing.png` });
  });

  await step(name('its end is one edit'), async () => {
    await cdp.send('Input.insertText', { text: '漢' });
    await page.evaluate(() => window.e2e.editor.settled());
    await frames(page);
    const s = await state();
    assert.ok(s.md.includes('Last paragraph.漢'));
    assert.equal(s.edits.length, 1);
    assert.deepEqual([s.edits[0].inputType, s.edits[0].text, s.edits[0].composing, s.edits[0].range[1] - s.edits[0].range[0]], ['insertFromComposition', '漢', false, 0]);
    assert.equal(s.preview, null);
    assert.equal(s.caretHidden, false);
  });

  await step(name('a dead key is one edit'), async () => {
    await cdp.send('Input.imeSetComposition', { text: '´', selectionStart: 1, selectionEnd: 1 });
    await cdp.send('Input.insertText', { text: 'á' });
    await page.evaluate(() => window.e2e.editor.settled());
    const s = await state();
    assert.ok(s.md.includes('Last paragraph.漢á'));
    assert.deepEqual(s.edits.map((e) => [e.inputType, e.text, e.composing]), [['insertFromComposition', 'á', false]]);
  });

  await step(name('cancelled, it tells nothing'), async () => {
    await cdp.send('Input.imeSetComposition', { text: 'か', selectionStart: 1, selectionEnd: 1 });
    await cdp.send('Input.imeSetComposition', { text: '', selectionStart: 0, selectionEnd: 0 });
    await frames(page);
    const s = await state();
    assert.deepEqual(s.edits, []);
    assert.equal(s.preview, null);
    assert.ok(s.md.includes('Last paragraph.漢á\n') || s.md.endsWith('Last paragraph.漢á'));
  });
  await page.close();
}

/** The guide's first chapter: a hundred keys at twelve a second. */
/** The fonts of a character no text before had (`fonts`). */
async function fontChecks({ open, step }) {
  const page = await open('edit.html');
  const asks = () => page.evaluate(() => window.e2e.fontAsks.splice(0));
  await step('edit (fonts): the resolver is asked before the first layout, and again only for a character the text did not have', async () => {
    const first = await asks();
    assert.ok(first.length > 0 && first.every((text) => text.includes('k')), 'asked for the faces of the first text');
    const at = await page.evaluate(() => window.e2e.clientOf(window.e2e.at('Last paragraph.') + 15, 'upstream'));
    await page.mouse.click(at.x, at.y);
    await page.keyboard.type('a');
    await page.evaluate(() => window.e2e.editor.settled());
    assert.deepEqual(await asks(), [], 'a letter the text had asks for nothing');
    await page.keyboard.type('ő');
    await page.evaluate(() => window.e2e.editor.settled());
    const again = await asks();
    assert.ok(again.length > 0 && again.every((text) => text.includes('ő')), `asked again with the new character: ${JSON.stringify(again).slice(0, 120)}`);
    const s = await page.evaluate(() => ({ md: window.e2e.md, shown: window.e2e.shown }));
    assert.ok(s.md.includes('Last paragraph.aő') && s.shown === s.md, 'the pages show the text with it');
  });
  await page.close();
}

async function guideChecks({ open, step, stills }) {
  const page = await open('edit.html?doc=guide');
  const SENTENCE = ' Every key typed here is laid out on the page before the next one comes, a hundred of them in a row.';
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

async function surfaceChecks({ open, step, stills, browser }, path) {
  const page = await open(`edit.html${path === 'element' ? '?surface=element' : ''}`);
  await browser.defaultBrowserContext().overridePermissions(new URL(page.url()).origin, ['clipboard-read', 'clipboard-write', 'clipboard-sanitized-write']);
  const cdp = await page.createCDPSession();
  const name = (text) => `edit (${path}): ${text}`;
  const md = () => page.evaluate(() => window.e2e.md);
  const blocks = () => page.evaluate(() => window.e2e.blocks());
  const settled = async () => {
    await page.evaluate(() => window.e2e.editor.settled());
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  };
  let last = { x: -100, y: -100, time: 0 };
  /** Click where the caret of the place just before or after `text` is. */
  const clickAt = async (text, { after = false } = {}) => {
    await settled();
    const at = await page.evaluate(({ text, after }) => {
      const i = window.e2e.at(text);
      if (i < 0) throw new Error(`"${text}" is not in the text`);
      return window.e2e.clientOf(after ? i + text.length : i, after ? 'upstream' : 'downstream');
    }, { text, after });
    // A press where the last one was, soon after it, would be a double
    // click.
    if (Math.hypot(at.x - last.x, at.y - last.y) < 6 && Date.now() - last.time < 600) await new Promise((r) => setTimeout(r, 600));
    await page.mouse.click(at.x, at.y);
    last = { ...at, time: Date.now() };
  };
  const edits = () => page.evaluate(() => window.e2e.edits.splice(0));
  /** Two presses at a place: the viewer counts the presses itself. */
  const double = async (at) => {
    if (Date.now() - last.time < 600) await new Promise((r) => setTimeout(r, 600));
    await page.mouse.click(at.x, at.y);
    await page.mouse.click(at.x, at.y, { clickCount: 2 });
    last = { ...at, time: Date.now() };
  };
  /** A key with modifiers through the DevTools protocol, with the editing
   *  command macOS would attach to it. */
  const chord = async (key, code, vk, modifiers, commands = []) => {
    const more = process.platform === 'darwin' ? { commands } : {};
    await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code, windowsVirtualKeyCode: vk, modifiers, ...more });
    await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, modifiers });
  };
  /** The browser answers a clipboard key in a task of its own. */
  const heard = (inputType) => page.waitForFunction((t) => window.e2e.edits.some((e) => e.inputType === t), { timeout: 5000 }, inputType);
  const paste = async () => {
    await chord('v', 'KeyV', 86, MODBIT, ['paste']);
    await heard('insertFromPaste');
  };
  /** Cmd or Ctrl with a letter. */
  const mod = async (letter, shift = false) => {
    await page.keyboard.down(MOD);
    if (shift) await page.keyboard.down('Shift');
    await page.keyboard.press(letter);
    if (shift) await page.keyboard.up('Shift');
    await page.keyboard.up(MOD);
  };
  /** Whether the marks canvas of the caret's page has the line drawn
   *  under a composition (the caret's colour, where no selection is). */
  const underlined = () => page.evaluate(() => {
    const v = window.e2e.viewer;
    const line = v.rangeRects({ start: Math.max(0, v.caret.focus - 1), end: v.caret.focus })[0];
    if (!line) return false;
    const canvas = v.pageElement(line.pageIndex).querySelectorAll('canvas')[1];
    const scale = canvas.width / v.document.pages[line.pageIndex].width;
    const ctx = canvas.getContext('2d');
    const x = Math.round((line.quad[3].x + line.quad[2].x) / 2 * scale);
    const y = Math.round(line.quad[3].y * scale);
    const data = ctx.getImageData(x - 2, y - 3, 4, 6).data;
    for (let i = 3; i < data.length; i += 4) if (data[i] > 60 && data[i - 3] < 80) return true;
    return false;
  });

  await step(name('a press puts the focus in the input surface, at the caret'), async () => {
    await clickAt('First paragraph ends here.', { after: true });
    const s = await page.evaluate(() => ({ ...window.e2e.surface(), editable: window.e2e.viewer.editable, focusedClass: window.e2e.viewer.element.classList.contains('pv-focused'), caret: document.querySelector('.pv-caret')?.getBoundingClientRect().toJSON() }));
    assert.equal(s.editable, true);
    assert.equal(s.kind, path);
    assert.equal(s.focused, true);
    assert.equal(s.focusedClass, true);
    assert.ok(s.caret && Math.abs(s.box.left - s.caret.left) < 3 && Math.abs(s.box.top - s.caret.top) < 3, `surface at ${s.box.left},${s.box.top}, caret at ${s.caret?.left},${s.caret?.top}`);
  });

  await step(name('it holds the caret\'s paragraph as it reads, and the caret in it'), async () => {
    const s = await page.evaluate(() => window.e2e.surface());
    assert.ok(s.text.startsWith('The keeper walked the hives at dawn, lifting each lid with care'), s.text);
    assert.ok(s.text.endsWith('First paragraph ends here.'));
    assert.deepEqual([s.start, s.end], [s.text.length, s.text.length]);
  });

  await step(name('typing a sentence'), async () => {
    await edits();
    await page.keyboard.type(' It goes on, word after word.', { delay: 20 });
    await settled();
    assert.ok((await md()).includes('First paragraph ends here. It goes on, word after word.\n'));
    const told = await edits();
    assert.equal(told.length, 29);
    assert.ok(told.every((e) => e.inputType === 'insertText' && !e.composing && e.range[0] === e.range[1]));
    const s = await page.evaluate(() => ({ surface: window.e2e.surface(), shown: window.e2e.shown === window.e2e.md, caret: window.e2e.viewer.caret, end: window.e2e.at('word after word.') + 16 }));
    assert.equal(s.shown, true);
    assert.equal(s.caret.focus, s.end);
    assert.ok(s.surface.text.endsWith('It goes on, word after word.'));
    assert.equal(s.surface.start, s.surface.text.length);
  });

  await step(name('Enter twice, then a letter'), async () => {
    await page.keyboard.press('Enter');
    await page.keyboard.press('Enter');
    await page.keyboard.type('x');
    await settled();
    const b = await blocks();
    const i = b.findIndex((x) => x.endsWith('word after word.'));
    assert.deepEqual(b.slice(i + 1, i + 4), ['p: ', 'p: x', `p: ${SECOND}`]);
    assert.deepEqual((await edits()).map((e) => e.inputType), ['insertParagraph', 'insertParagraph', 'insertText']);
    // The pages show the empty paragraph: the caret stands two lines
    // below the end of the first one.
    const lines = await page.evaluate(() => {
      const y = (offset, affinity) => window.e2e.clientOf(offset, affinity).y;
      return { first: y(window.e2e.at('word after word.') + 16, 'upstream'), x: y(window.e2e.at('\n\nx\n\n') + 3, 'upstream') };
    });
    assert.ok(lines.x - lines.first > 30, `the x is ${lines.x - lines.first}px below the first paragraph's end`);
  });

  await step(name('a space at the end of a paragraph, then a letter'), async () => {
    await clickAt('measure of the page.', { after: true });
    const caretX = () => page.evaluate(() => document.querySelector('.pv-caret').getBoundingClientRect().left);
    const before = await caretX();
    await page.keyboard.type(' ');
    await settled();
    const after = await caretX();
    assert.ok(after > before + 1, `the caret went from ${before} to ${after}`);
    await page.keyboard.type('y');
    await settled();
    assert.ok((await md()).includes('measure of the page. y\n'));
    assert.ok((await caretX()) > after + 1);
  });

  await step(name('a word deleted backwards takes the word, as the page has it'), async () => {
    await edits();
    await chord('Backspace', 'Backspace', 8, process.platform === 'darwin' ? ALT : CTRL, ['deleteWordBackward']);
    await settled();
    assert.ok((await md()).includes('measure of the page. \n'));
    const [told] = await edits();
    assert.equal(told.inputType, 'deleteWordBackward');
    assert.equal(told.range[1] - told.range[0], 1);
  });

  await step(name('Backspace over the start of a paragraph joins it to the one before'), async () => {
    await clickAt('Second paragraph,');
    await edits();
    await page.keyboard.press('Backspace');
    await settled();
    assert.ok((await blocks()).includes(`p: x${SECOND} `));
    const [told] = await edits();
    assert.equal(told.inputType, 'deleteContentBackward');
    assert.equal(told.range[1] - told.range[0], 2);
  });

  await step(name('a space where a paragraph begins has its place; the arrows, Backspace and Delete take it alone'), async () => {
    await clickAt('Last paragraph.');
    const before = await md();
    const caretX = () => page.evaluate(() => document.querySelector('.pv-caret').getBoundingClientRect().left);
    const letters = () => page.evaluate(() => {
      const at = window.e2e.at('Last paragraph.');
      return [window.e2e.clientOf(at).x, window.e2e.clientOf(at + 1).x];
    });
    const x0 = await caretX();
    const [l0] = await letters();
    await page.keyboard.type(' ');
    await settled();
    assert.ok((await md()).includes('\n\n Last paragraph.'));
    const x1 = await caretX();
    const [l1, l2] = await letters();
    // The caret and the text move by the same space, narrower than the
    // letter after it, and the caret stands where that letter starts.
    assert.ok(x1 > x0 + 1, `the caret went from ${x0} to ${x1}`);
    assert.ok(Math.abs((l1 - l0) - (x1 - x0)) < 1.01, `the text moved ${l1 - l0}px, the caret ${x1 - x0}px`);
    assert.ok(x1 - x0 < (l2 - l1) * 0.8, `a space of ${x1 - x0}px before a letter of ${l2 - l1}px`);
    await page.keyboard.press('ArrowLeft');
    await settled();
    assert.ok(Math.abs((await caretX()) - x0) < 0.5);
    await page.keyboard.press('ArrowRight');
    await settled();
    assert.ok(Math.abs((await caretX()) - x1) < 0.5);
    await page.keyboard.press('Backspace');
    await settled();
    assert.equal(await md(), before);
    assert.ok(Math.abs((await caretX()) - x0) < 0.5);
    await page.keyboard.type(' ');
    await page.keyboard.press('ArrowLeft');
    await page.keyboard.press('Delete');
    await settled();
    assert.equal(await md(), before);
    assert.ok(Math.abs((await caretX()) - x0) < 0.5);
  });

  await step(name('Enter, then a space in the empty paragraph: the caret stands a space in'), async () => {
    await clickAt('Last paragraph.', { after: true });
    const before = await md();
    const caretX = () => page.evaluate(() => document.querySelector('.pv-caret').getBoundingClientRect().left);
    await page.keyboard.press('Enter');
    await settled();
    const x0 = await caretX();
    await page.keyboard.type(' ');
    await settled();
    const x1 = await caretX();
    assert.ok(x1 > x0 + 1, `the caret went from ${x0} to ${x1}`);
    await page.keyboard.type(' ');
    await settled();
    const x2 = await caretX();
    // The caret is drawn on whole and half pixels.
    assert.ok(Math.abs(x2 - x1 - (x1 - x0)) < 1.01, `the caret went ${x0}, ${x1}, ${x2}; the text ends ${JSON.stringify((await md()).slice(-24))}`);
    await page.keyboard.press('Backspace');
    await page.keyboard.press('Backspace');
    await settled();
    assert.ok(Math.abs((await caretX()) - x0) < 0.5);
    await page.keyboard.press('Backspace');
    await settled();
    assert.equal(await md(), before);
  });

  await step(name('typing is one step of undo; redo brings it back'), async () => {
    await clickAt('Last paragraph.', { after: true });
    const before = await md();
    await page.keyboard.type(' abc', { delay: 15 });
    await settled();
    const typed = await md();
    assert.ok(typed.includes('Last paragraph. abc'));
    await edits();
    await mod('z');
    await settled();
    assert.equal(await md(), before);
    assert.deepEqual((await edits()).map((e) => e.inputType), ['historyUndo']);
    await mod('z', true);
    await settled();
    assert.equal(await md(), typed);
    const state = await page.evaluate(() => ({ caret: window.e2e.viewer.caret.focus, end: window.e2e.at('Last paragraph. abc') + 19, canRedo: window.e2e.editor.canRedo }));
    assert.equal(state.caret, state.end);
    assert.equal(state.canRedo, false);
    await mod('z');
    await settled();
  });

  await step(name('bold on a word and off it again'), async () => {
    const at = await page.evaluate(() => window.e2e.clientOf(window.e2e.at('select and') + 2));
    await double(at);
    await mod('b');
    await settled();
    assert.ok((await md()).includes('words to **select** and'));
    assert.deepEqual(await page.evaluate(() => { const r = window.e2e.viewer.selection; return window.e2e.md.slice(r.start, r.end); }), 'select');
    await mod('b');
    await settled();
    assert.ok((await md()).includes('words to select and'));
    await mod('i');
    await settled();
    assert.ok((await md()).includes('words to *select* and'));
    await mod('z');
    await settled();
  });

  await step(name('a dead key: the accent, then the letter with it, and one step of undo'), async () => {
    await clickAt('Last paragraph.', { after: true });
    const before = await md();
    await edits();
    await cdp.send('Input.imeSetComposition', { text: '´', selectionStart: 1, selectionEnd: 1 });
    await settled();
    assert.ok((await md()).includes('Last paragraph.´'));
    await cdp.send('Input.insertText', { text: 'á' });
    await settled();
    assert.ok((await md()).includes('Last paragraph.á'));
    assert.ok(!(await md()).includes('´'));
    const told = await edits();
    assert.deepEqual(told[0], { inputType: 'insertCompositionText', range: told[0].range, text: '´', composing: true, pending: false });
    assert.equal(told[0].range[0], told[0].range[1]);
    const last = told[told.length - 1];
    assert.deepEqual([last.inputType, last.text, last.composing], ['insertFromComposition', 'á', false]);
    assert.ok(told.slice(1).every((e) => e.range[1] - e.range[0] === 1), JSON.stringify(told));
    await mod('z');
    await settled();
    assert.equal(await md(), before);
  });

  await step(name('a Japanese composition shows on the page as it goes, underlined, and is committed'), async () => {
    await clickAt('Last paragraph.', { after: true });
    await edits();
    for (const text of ['k', 'か', 'かn', 'かん', '漢']) {
      await cdp.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
    }
    await settled();
    assert.ok((await md()).includes('Last paragraph.漢'));
    const mid = await page.evaluate(() => {
      const s = window.e2e.viewer;
      const page = s.pageElement(s.pageIndex);
      return { shown: window.e2e.shown === window.e2e.md, surface: window.e2e.surface(), marks: !!page };
    });
    assert.equal(mid.shown, true);
    assert.equal(await underlined(), true, 'the composed text is underlined');
    if (stills) await page.screenshot({ path: `${stills}/edit-${path}-composing.png` });
    await cdp.send('Input.insertText', { text: '漢字' });
    await settled();
    assert.ok((await md()).includes('Last paragraph.漢字'));
    assert.equal(await underlined(), false, 'no underline once committed');
    const told = await edits();
    assert.deepEqual(told.filter((e) => e.composing).map((e) => e.text).slice(0, 5), ['k', 'か', 'かn', 'かん', '漢']);
    const last = told[told.length - 1];
    assert.deepEqual([last.inputType, last.text, last.composing], ['insertFromComposition', '漢字', false]);
    const s = await page.evaluate(() => ({ surface: window.e2e.surface(), caret: window.e2e.viewer.caret.focus, end: window.e2e.at('漢字') + 2 }));
    assert.equal(s.caret, s.end);
    assert.ok(s.surface.text.endsWith('Last paragraph.漢字'), s.surface.text);
  });

  await step(name('a composition cancelled leaves the text as it was'), async () => {
    const before = await md();
    await edits();
    await cdp.send('Input.imeSetComposition', { text: 'か', selectionStart: 1, selectionEnd: 1 });
    await settled();
    assert.ok((await md()).includes('漢字か'));
    await cdp.send('Input.imeSetComposition', { text: '', selectionStart: 0, selectionEnd: 0 });
    await settled();
    assert.equal(await md(), before);
    const told = await edits();
    assert.deepEqual([told[0].inputType, told[0].text, told[0].composing], ['insertCompositionText', 'か', true]);
    const last = told[told.length - 1];
    assert.deepEqual([last.inputType, last.text, last.composing], ['insertFromComposition', '', false]);
    // A composition taken back is no step of undo: the one before it is
    // the 漢字.
    await mod('z');
    await settled();
    assert.ok(!(await md()).includes('漢字'));
  });

  await step(name('a press elsewhere ends a composition where it is'), async () => {
    await clickAt('Last paragraph.', { after: true });
    await cdp.send('Input.imeSetComposition', { text: 'か', selectionStart: 1, selectionEnd: 1 });
    await settled();
    await clickAt('The keeper');
    await settled();
    assert.ok((await md()).includes('Last paragraph.か'));
    const s = await page.evaluate(() => ({ caret: window.e2e.viewer.caret.focus, at: window.e2e.at('The keeper') }));
    assert.equal(s.caret, s.at);
    await mod('z');
    await settled();
  });

  await step(name('a paste of plain text with asterisks shows the asterisks'), async () => {
    await clickAt('Last paragraph.', { after: true });
    await page.evaluate(() => navigator.clipboard.writeText(' a *b* c'));
    await edits();
    await paste();
    await settled();
    assert.ok((await md()).includes('Last paragraph. a \\*b\\* c'), await md());
    assert.ok((await blocks()).includes('p: Last paragraph. a *b* c'));
    const [told] = await edits();
    assert.deepEqual([told.inputType, told.text], ['insertFromPaste', undefined]);
  });

  await step(name('a copy puts the Markdown and its plain reading on the clipboard; a paste of it keeps its marks'), async () => {
    await page.evaluate(() => {
      const start = window.e2e.at('lifting');
      window.e2e.viewer.setSelection({ start, end: window.e2e.at(' with care') + 5 });
      window.copied = null;
      document.addEventListener('copy', (e) => { window.copied = { plain: e.clipboardData.getData('text/plain'), markdown: e.clipboardData.getData('text/markdown') }; }, { once: true });
    });
    await chord('c', 'KeyC', 67, MODBIT, ['copy']);
    await page.waitForFunction(() => window.copied);
    assert.deepEqual(await page.evaluate(() => window.copied), { plain: 'lifting each lid with', markdown: 'lifting **each lid** with' });
    await clickAt('Last paragraph.', { after: true });
    await edits();
    await paste();
    await settled();
    assert.ok((await md()).includes('Last paragraph.lifting **each lid** with'), await md());
    await mod('z');
    await settled();
  });

  await step(name('a cut takes the selection and leaves it on the clipboard'), async () => {
    const at = await page.evaluate(() => window.e2e.clientOf(window.e2e.at('Last paragraph') + 2));
    await double(at);
    await edits();
    await chord('x', 'KeyX', 88, MODBIT, ['cut']);
    await heard('deleteByCut');
    await settled();
    assert.ok((await md()).includes('\n paragraph.') || (await md()).includes('\nparagraph.'), await md());
    assert.equal(await page.evaluate(() => navigator.clipboard.readText()), 'Last');
    const [told] = await edits();
    assert.deepEqual([told.inputType, told.range[1] - told.range[0]], ['deleteByCut', 4]);
    await mod('z');
    await settled();
    assert.ok((await md()).includes('Last paragraph.'));
  });

  await step(name('a cut the host refuses leaves the clipboard alone'), async () => {
    await page.evaluate(() => navigator.clipboard.writeText('kept'));
    const at = await page.evaluate(() => window.e2e.clientOf(window.e2e.at('Last paragraph') + 2));
    await double(at);
    await page.evaluate(() => { window.refuse = (e) => e.preventDefault(); });
    const before = await md();
    await edits();
    await chord('x', 'KeyX', 88, MODBIT, ['cut']);
    await heard('deleteByCut');
    await page.evaluate(() => { window.refuse = null; });
    assert.equal(await page.evaluate(() => navigator.clipboard.readText()), 'kept');
    assert.equal(await md(), before);
  });

  await step(name('keys faster than the layout lose none, and a move of the caret among them keeps its place'), async () => {
    await clickAt('Last paragraph.', { after: true });
    await edits();
    const burst = ' The quick brown fox jumps over the lazy dog, twice over.';
    await page.keyboard.type(burst);
    await page.keyboard.type('abc');
    await page.keyboard.press('ArrowLeft');
    await page.keyboard.type('d');
    await page.keyboard.press('Backspace');
    await page.keyboard.type('e');
    await settled();
    assert.ok((await md()).includes(`Last paragraph.${burst}abec`), await md());
    const told = await edits();
    assert.equal(told.length, burst.length + 6);
    const s = await page.evaluate(() => ({ caret: window.e2e.viewer.caret.focus, at: window.e2e.at('abec') + 3, shown: window.e2e.shown === window.e2e.md }));
    assert.equal(s.shown, true);
    assert.equal(s.caret, s.at);
    return told;
  });

  await step(name('the pages stop taking text and take it again (setOptions)'), async () => {
    const off = await page.evaluate(() => {
      const v = window.e2e.viewer;
      v.setOptions({ editable: false });
      return { editable: v.editable, input: !!v.element.querySelector('.pv-input'), tab: v.element.tabIndex, caret: !!v.element.querySelector('.pv-caret'), focus: document.activeElement === v.element };
    });
    assert.deepEqual(off, { editable: false, input: false, tab: 0, caret: false, focus: true });
    const before = await md();
    await page.keyboard.type('zzz');
    assert.equal(await md(), before);
    const on = await page.evaluate(() => {
      const v = window.e2e.viewer;
      v.setOptions({ editable: true });
      const input = v.element.querySelector('.pv-input');
      return { editable: v.editable, tab: [v.element.tabIndex, input.tabIndex], role: input.getAttribute('role'), label: input.getAttribute('aria-label'), focus: document.activeElement === input };
    });
    assert.deepEqual(on, { editable: true, tab: [-1, 0], role: 'textbox', label: 'Page text', focus: true });
  });

  await page.close();
}
