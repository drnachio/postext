import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import { initMathEngine, isMathReady } from '../../math/index.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, build } from '../editing/kit.js';

// #1846: the whole build on the page's thread sets the text as the layout
// worker does, or is not made. The worker starts the maths engine before a
// build with formulas; on a page whose host did not start it they are set
// as placeholder boxes, of another width than the worker's formulas, and
// every line with one would differ from the worker's.

installSizedStub();

describe('a whole build of a chapter with formulas', () => {
  const { a, long, b, config } = JUSTIFIED;
  const formula = 'The keeper wrote $\\sum_{i=1}^{n} h_i^2 + \\frac{a}{b}$ on the lid of each hive at dawn, then walked on.';
  const markdown = [a, formula, ...Array.from({ length: 30 }, () => long), b].join('\n\n');
  const paragraph = markdown.indexOf(long);
  const caret = { start: paragraph, end: paragraph, text: '' };
  const words = ' and a good many more words than fit on the line it had';
  const edit = { start: paragraph + 9, end: paragraph + 9, text: words };
  const after = `${markdown.slice(0, edit.start)}${words}${markdown.slice(edit.end)}`;

  it('waits until the maths engine runs on this thread, which it starts, then gives what the build gives', async () => {
    expect(isMathReady()).toBe(false);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    // The pages shown: only the page count is read before the key.
    const shown = build(markdown, config, true);
    // Idle: a whole build is timed, sets the formula as a box, and starts
    // the engine.
    ahead.edit(shown, markdown, caret);
    expect(ahead.edit(shown, markdown, edit).refused).toBe('budget');
    expect(ahead.edit(shown, markdown, { start: paragraph, end: paragraph, text: '\n\n' }).refused).toBe('budget');
    await initMathEngine();
    expect(isMathReady()).toBe(true);
    // What the worker gave, with its formula set.
    const doc = build(markdown, config, true);
    ahead.edit(doc, markdown, caret);
    const result = ahead.edit(doc, markdown, edit);
    expect(result.whole).toBe(true);
    expect(JSON.stringify(result.document!.pages)).toBe(JSON.stringify(build(after, config, true).pages));
  });
});
