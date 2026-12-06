/**
 * Where the letters of a run of text begin in the width it is painted in
 * (#1825 for a chip's run, #1828 for a word of a line).
 *
 * A run is laid out as one piece: its width, and nothing of the letters
 * inside it. A caret among them stands at the edge of a letter as the run
 * is painted, so the letters are measured in the run's face
 * ({@link letterStarts}: in a script that joins its letters, each in the
 * form it has inside the word).
 *
 * A run is painted with the tracking of its block and of its line, which
 * its width holds and its face does not: the room the run has over what
 * its letters measure is given to the letters evenly, one share after
 * each, as the canvas and the PDF space them. A run of a joining script
 * takes no tracking and is set as measured.
 */
import { joiningScriptIn } from '../measure/rtl/joining.js';
import { letterCuts, letterStarts } from './wordLetters.js';

/**
 * How far along a run `width` px wide each character of `text` begins, in
 * the order the text reads: `edges[k]` for character `k`, `edges[n]` the
 * run's width. Null where nothing can measure (no canvas: node, the tests
 * of other modules).
 */
export function letterEdges(lang: string | undefined, text: string, font: string, width: number): Float64Array | null {
  const n = text.length;
  const starts = n > 0 ? letterStarts(lang, text, font) : null;
  if (!starts) return null;
  const full = starts[n]!;
  const edges = new Float64Array(n + 1);
  const over = joiningScriptIn(text) ? 0 : width - full;
  if (Math.abs(over) < 0.01) {
    for (let k = 0; k <= n; k++) edges[k] = (starts[k]! / full) * width;
    return edges;
  }
  // The letters before each character: the tracking after each of them.
  const cuts = letterCuts(text);
  const letters = cuts.length - 1;
  let g = 0;
  for (let k = 0; k < n; k++) {
    if (k === cuts[g + 1]) g++;
    const x = starts[k]! + (over * g) / Math.max(1, letters);
    edges[k] = Math.max(k > 0 ? edges[k - 1]! : 0, Math.min(width, x));
  }
  edges[n] = width;
  return edges;
}
