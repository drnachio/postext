// Whether a box repeats words of the text (a pull quote), read letter by
// letter (split out of walk.ts, #1949).

import type { CalloutNode } from './model.js';
import { plainText } from './inline.js';

/** The letters and digits of a text, lower case: what two settings of
 *  the same words share whatever their quotation marks, dashes and
 *  spacing. */
export function letters(text: string): string {
  return text.normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');
}

/** Whether the words of a box are read in `body` (see `letters`): each run
 *  between the ellipses that mark words left out, in order. */
export function echoes(box: CalloutNode, body: string): boolean {
  const words = box.children
    .flatMap((c) => (c.k === 'p' ? [c] : c.k === 'quote' ? c.children : []))
    .map((p) => plainText(p.inl))
    .join(' ');
  const runs = words.split(/\[?(?:…|\.\.\.)\]?/).map(letters).filter((r) => r.length > 0);
  // A few words can repeat the text by chance: a pull quote is a sentence.
  if (runs.reduce((n, r) => n + r.length, 0) < 20) return false;
  let at = 0;
  for (const run of runs) {
    const found = body.indexOf(run, at);
    if (found < 0) return false;
    at = found + run.length;
  }
  return true;
}
