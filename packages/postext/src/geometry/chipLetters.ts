/**
 * Where the letters of a run of a chip's text begin (#1825).
 *
 * A chip's run is laid out as one piece: its width, and nothing of the
 * letters inside it. A caret among them stands at the edge of a letter as
 * the run is painted, so the text before each letter is measured in the
 * run's face, as the caret of a title a design paints is
 * ({@link prefixShares}: in a script that joins its letters, each in the
 * form it has inside the word).
 *
 * A run is painted with the tracking of its block, which its width holds
 * and its face does not: the room the run has over what its letters
 * measure is given to the letters evenly, one share after each, as the
 * canvas and the PDF space them. A run of a joining script takes no
 * tracking and is set as measured.
 */
import { joiningScriptIn } from '../measure/rtl/joining.js';
import { prefixShares } from './bandPrefix.js';
import { measureInLanguage } from './measureLanguage.js';

const graphemes = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;

/**
 * How far along a run `width` px wide each character of `text` begins, in
 * the order the text reads: `edges[k]` for character `k`, `edges[n]` the
 * run's width. Null where nothing can measure (no canvas: node, the tests
 * of other modules).
 */
export function letterEdges(lang: string | undefined, text: string, font: string, width: number): Float64Array | null {
  const n = text.length;
  const shares = n > 0 ? prefixShares(lang, text, font) : null;
  const full = shares ? measureInLanguage(lang, text, font) : null;
  if (!shares || full === null || !(full > 0)) return null;
  const edges = new Float64Array(n + 1);
  const over = joiningScriptIn(text) ? 0 : width - full;
  if (Math.abs(over) < 0.01) {
    for (let k = 0; k <= n; k++) edges[k] = shares[k]! * width;
    return edges;
  }
  // The letters before each character: the tracking after each of them.
  const starts = new Set<number>();
  if (graphemes && /[^\u0000-\u02ff]/.test(text)) for (const g of graphemes.segment(text)) starts.add(g.index);
  else for (let k = 0; k < n; k++) starts.add(k);
  const letters = starts.size;
  const before = new Float64Array(n + 1);
  for (let k = 1; k <= n; k++) before[k] = before[k - 1]! + (k === n || starts.has(k) ? 1 : 0);
  for (let k = 0; k <= n; k++) {
    const x = shares[k]! * full + (over * before[k]!) / Math.max(1, letters);
    edges[k] = Math.max(k > 0 ? edges[k - 1]! : 0, Math.min(width, x));
  }
  edges[n] = width;
  return edges;
}
