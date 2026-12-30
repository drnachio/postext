// Only used for a synchronous call while the browser is starting. Once
// initialized, the packaged engine segments complete strings in Rust.
import { wordListScriptOf, clingsToBefore, clingsToAfter, breaksAfterMark, type WordListScript } from './scripts.js';

/** Whether a word of the run `[from, to)` of `text` may end or start at
 *  `at`: never inside a surrogate pair, before a mark or after a sign
 *  that leans on the next letter ({@link clingsToBefore}, {@link clingsToAfter}). */
export function boundaryAt(text: string, at: number, from: number, to: number): boolean {
  if (at <= from || at >= to) return true;
  const before = text.charCodeAt(at - 1);
  if (before >= 0xd800 && before <= 0xdbff) return false;
  return !clingsToAfter(before) && !clingsToBefore(text[at]!);
}

type Segmenter = { segment(text: string): Iterable<{ index: number }> };
const segmenters = new Map<WordListScript, Segmenter | null>();
const LANGUAGE: Record<WordListScript, string> = { thai: 'th', lao: 'lo', khmer: 'km', myanmar: 'my' };

/** The runtime's word segmenter for `script`, or null where there is none. */
function segmenterOf(script: WordListScript): Segmenter | null {
  let s = segmenters.get(script);
  if (s === undefined) {
    const Ctor = (Intl as unknown as { Segmenter?: new (lang: string, options: { granularity: 'word' }) => Segmenter }).Segmenter;
    s = Ctor ? new Ctor(LANGUAGE[script], { granularity: 'word' }) : null;
    segmenters.set(script, s);
  }
  return s;
}

/** The boundaries the runtime's segmenter finds inside the run `[from,
 *  to)` of `text`, kept where a word may end ({@link boundaryAt}). */
export function segmenterBoundaries(text: string, from: number, to: number, script: WordListScript): number[] {
  const segmenter = segmenterOf(script);
  if (!segmenter) return [];
  const out: number[] = [];
  for (const piece of segmenter.segment(text.slice(from, to))) {
    const at = from + piece.index;
    if (at > from && at < to && boundaryAt(text, at, from, to)) out.push(at);
  }
  return out;
}

export function runBoundaries(text: string, segment: (text: string, from: number, to: number, script: WordListScript) => number[]): number[] {
  const out: number[] = [];
  let i = 0;
  while (i < text.length) {
    const code = text.charCodeAt(i);
    const script = code >= 0x0e01 ? wordListScriptOf(code) : undefined;
    if (!script) {
      if (breaksAfterMark(code) && i + 1 < text.length && wordListScriptOf(text.charCodeAt(i + 1)) !== undefined) out.push(i + 1);
      i++;
      continue;
    }
    // The run: letters of the script, and the joiners inside it.
    let j = i + 1;
    while (j < text.length) {
      const c = text.charCodeAt(j);
      if (wordListScriptOf(c) === script || ((c === 0x200c || c === 0x200d) && j + 1 < text.length && wordListScriptOf(text.charCodeAt(j + 1)) === script)) j++;
      else break;
    }
    for (const at of segment(text, i, j, script)) out.push(at);
    i = j;
  }
  return out;
}
