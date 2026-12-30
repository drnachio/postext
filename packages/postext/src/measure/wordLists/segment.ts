// Where a line may break inside text written without spaces (#2015): the
// boundaries between the words of a run of Thai, Lao, Khmer or Myanmar, as
// its word list finds them, and after the punctuation that ends a clause.

import { wordPieces } from './scripts.js';
import { boundaryAt, runBoundaries, segmenterBoundaries } from './segmenter.js';
import { wordListOf, wordListWasmDict, requestWordList, type WordList } from './lists.js';
import { getWordSegExports, segmentWasm } from './wasm.js';

/** The marks that repeat or shorten the word before them: Thai ๆ and ฯ,
 *  Lao ໆ and ຯ, Khmer ៗ. */
const REPEATS: ReadonlySet<number> = new Set([0x0e46, 0x0e2f, 0x0ec6, 0x0eaf, 0x17d7]);

/** A cost of a reading: letters left out of every word, then breaks. */
type Cost = [unknown: number, breaks: number];

const NONE: Cost = [Infinity, Infinity];

function less(a: Cost, b: Cost): boolean {
  return a[0] < b[0] || (a[0] === b[0] && a[1] < b[1]);
}

function plus(a: Cost, unknown: number, breaks: number): Cost {
  return [a[0] + unknown, a[1] + breaks];
}

/**
 * The boundaries between the words of the run `[from, to)` of `text`, read
 * with `list`: the reading that leaves the fewest letters out of every word
 * and, of those, makes the fewest words; of readings alike, the one whose
 * first words are longest, as ICU's longest match finds them. Letters no
 * word takes stay together as one piece, broken on either side. Offsets
 * are into `text`, the run's edges left out.
 */
export function listBoundaries(text: string, from: number, to: number, list: WordList): number[] {
  const n = to - from;
  if (n <= 1) return [];
  const x = getWordSegExports();
  if (x) {
    const dictPtr = wordListWasmDict(list, x);
    if (dictPtr !== 0) return segmentWasm(x, dictPtr, text, from, to);
  }
  // Read from the end: for each offset, the best reading of the rest when
  // it opens with a word (`word`) and when it opens with letters no word
  // takes (`loose`), and where that first piece ends.
  const word: Cost[] = new Array(n + 1).fill(NONE);
  const loose: Cost[] = new Array(n + 1).fill(NONE);
  const wordEnd = new Int32Array(n + 1);
  const looseEnd = new Int32Array(n + 1);
  const valid = new Uint8Array(n + 1);
  for (let k = 0; k <= n; k++) valid[k] = boundaryAt(text, from + k, from, to) ? 1 : 0;
  // After a piece that ends at `k`: nothing (the run's end), or the best
  // reading of the rest, a break between.
  const after = (k: number, fromLoose: boolean): Cost => {
    if (k === n) return [0, 0];
    const w = plus(word[k]!, 0, 1);
    const l = plus(loose[k]!, 0, fromLoose ? 0 : 1);
    return less(l, w) ? l : w;
  };
  for (let k = n - 1; k >= 0; k--) {
    if (!valid[k]) continue;
    // Words that start here, the longest first: a shorter one wins only by
    // a better reading.
    const max = Math.min(list.longest, n - k);
    for (let len = max; len >= 1; len--) {
      let end = k + len;
      if (!valid[end]) {
        // A word the list has may end before a repetition or abbreviation
        // mark (`ทุก` of `ทุกๆ`), which stays with it.
        if (!REPEATS.has(text.charCodeAt(from + end))) continue;
        if (!list.words.has(text.slice(from + k, from + end))) continue;
        end++;
        while (end < n && !valid[end]) end++;
      } else if (!list.words.has(text.slice(from + k, from + end))) continue;
      const cost = after(end, false);
      if (less(cost, word[k]!)) { word[k] = cost; wordEnd[k] = end; }
    }
    // A letter no word takes, with its marks: to the next place a word may
    // start.
    let end = k + 1;
    while (end < n && !valid[end]) end++;
    const cost = plus(after(end, true), end - k, 0);
    loose[k] = cost;
    looseEnd[k] = end;
  }
  const out: number[] = [];
  let k = 0;
  let inLoose = less(loose[0]!, word[0]!);
  while (k < n) {
    const end = inLoose ? looseEnd[k]! : wordEnd[k]!;
    if (end >= n) break;
    // Which piece the best reading of the rest opens with (as `after`
    // chose it).
    const nextLoose = less(plus(loose[end]!, 0, inLoose ? 0 : 1), plus(word[end]!, 0, 1));
    if (!(inLoose && nextLoose)) out.push(from + end);
    inLoose = nextLoose;
    k = end;
  }
  return out;
}

/**
 * Where a line may break inside `text`, a word as the engine reads one (a
 * run between spaces), by the words of its runs of Thai, Lao, Khmer and
 * Myanmar: between two words of a run, and after a clause's punctuation
 * (Khmer ។, Myanmar ။) where a run goes on. Offsets into `text`, ascending,
 * neither edge. Empty for text with none of these scripts. A run whose
 * script's list is not loaded yet is broken by the runtime's segmenter,
 * and its list is asked for (`loadWordLists`).
 */
export function wordListBreaks(text: string): number[] {
  return runBoundaries(text, (run, from, to, script) => {
    const list = wordListOf(script);
    if (!list) requestWordList(script);
    return list ? listBoundaries(run, from, to, list) : segmenterBoundaries(run, from, to, script);
  });
}

export function withWordListPieces(parts: readonly string[]): string[] {
  return wordPieces(parts, wordListBreaks);
}
