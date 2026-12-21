// A paragraph in the format read by rust/bench. Keep compact rows for
// ordinary books. Only a stack comparison needs the actual box text.
import type { KPItem, KPOptions } from '../../postext/src/knuthPlass/types.js';
import { LineEdges } from '../../postext/src/knuthPlass/breakpoints/edges.js';
import { hyphenRulesFor } from '../../postext/src/knuthPlass/breakpoints/rules.js';
import { writeEdges } from '../../postext/src/knuthPlass/wasm/abi.js';

/** Each row holds kind, width, stretch, shrink, penalty or glue cost,
 *  flags, chars, postWidth, postChars and postShift. The first four
 *  flags follow the ABI. Bit 16 records provided stretch, bit 32 a
 *  word boundary that paints nothing. */
function itemRow(it: KPItem): number[] {
  const source = it.sourceIndex >= 0 ? 8 : 0;
  if (it.type === 'glue') {
    return [1, it.width, it.stretch, it.shrink, it.breakDemerits ?? 0, source, 0, 0, 0, 0];
  }
  if (it.type === 'box') {
    const flags = source | (it.noTracking ? 4 : 0) | (it.stretch !== undefined ? 16 : 0);
    return [0, it.width, it.stretch ?? 0, 0, 0, flags, it.chars ?? 0, 0, 0, 0];
  }
  const flags = source | (it.flagged ? 1 : 0) | (it.zoned ? 2 : 0) | (it.separates ? 32 : 0);
  return [2, it.width, 0, 0, it.penalty, flags, it.chars ?? 0, it.postWidth ?? 0, it.postChars ?? 0, it.postShift ?? 0];
}

export function kpLine(items: KPItem[], options: KPOptions, breaks: number[]): string {
  const { lineWidth, ...rest } = options;
  const lines = options.lineWidthUniformFrom ?? items.length;
  const widths: number[] = [];
  for (let l = 0; l <= lines; l++) widths.push(lineWidth(l));

  const { ladderRun, ladderCost, lastWordCost, extraHyphen } = hyphenRulesFor(items, options, false);
  const hyphens = ladderCost || lastWordCost || extraHyphen
    ? [ladderRun, ladderCost, lastWordCost, extraHyphen] : undefined;
  let edges: number[] | undefined;
  let text: (string | null)[] | undefined;
  if (options.stacks && options.stacks.demerits > 0) {
    const packed = new Uint32Array(9 * (items.length + 1));
    writeEdges(packed, 0, items.length, new LineEdges(items, options.stacks.minChars), new Map(), new Map());
    edges = Array.from(packed);
    text = items.map(it => it.type === 'box' ? it.text ?? null : null);
  }
  return JSON.stringify({ items: items.map(itemRow), options: { ...rest, widths }, breaks, hyphens, edges, text });
}
