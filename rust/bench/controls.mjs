// Compact differential controls. The word widths and choices here
// predate the final-glue change. Each rule must alter an actual break.
import { deepStrictEqual } from 'node:assert';
import { computeBreakpointsTs } from '../../packages/postext/src/knuthPlass/breakpoints.ts';
import { kpLine } from '../../packages/postext-cli/scripts/kpCorpus.ts';

const words = 'at the sea the sky is clear at the lake the sky is dark the sea is calm at the lake the grass is green'.split(' ');
const box = (text, sourceIndex) => ({ type: 'box', sourceIndex, text, width: 4 * text.length, chars: text.length });

function record(rule, width, on, expected) {
  const items = [];
  for (const [i, word] of words.entries()) {
    if (i > 0) {
      const breakDemerits = rule === 'cost' && on && i % 4 === 0 ? 1e6 : 0;
      items.push({ type: 'glue', width: 4, stretch: 4, shrink: 1, sourceIndex: i, breakDemerits });
    }
    if (rule === 'hyphens' && word.length >= 3) {
      items.push(box(word.slice(0, 2), i), {
        type: 'penalty', sourceIndex: i, width: 3, penalty: 5, flagged: true,
        chars: 1, postWidth: 1, postShift: -0.5,
      }, box(word.slice(2), i));
    } else {
      items.push(box(word, i));
    }
  }
  items.push({ type: 'glue', sourceIndex: -1, width: 0, stretch: Number.MAX_SAFE_INTEGER, shrink: 0 },
    { type: 'penalty', sourceIndex: -1, width: 0, penalty: -10000, flagged: false });
  const options = {
    lineWidth: () => width, lineWidthUniformFrom: 0, normalSpaceWidth: 4, maxStretchRatio: 2, minShrinkRatio: 0.75,
    ...(on && rule === 'stack' ? { stacks: { minChars: 2, demerits: 1e6 } } : {}),
    ...(on && rule === 'hyphens'
      ? { ladders: { maxRun: 1, demerits: 1e6 }, extraHyphenPenalty: 100, lastWordDemerits: 2000 } : {}),
  };
  deepStrictEqual(computeBreakpointsTs(items, options), expected);
  console.log(kpLine(items, options, expected));
}

for (const rule of ['cost', 'stack']) {
  record(rule, 80, false, [9, 19, 29, 39, 47, 50]);
  record(rule, 80, true, [11, 21, 31, 41, 50]);
}
record('hyphens', 61, false, [11, 23, 37, 51, 63, 77, 86]);
record('hyphens', 61, true, [13, 25, 41, 55, 67, 79, 86]);
