// Dividing a word of a Cyrillic language (#1747).
import type { Hyphenator } from './liang.js';

const SOFT_HYPHEN = '­';

/** A word run: letters, combining marks and apostrophes (Ukrainian and
 *  Belarusian spell words with one: об’єкт, сям’я). hypher's own word class
 *  stops at the letters Russian lacks (ј љ њ ћ ђ џ ѓ ќ ѕ, ә ғ қ ң ө ұ ү һ, ӣ
 *  ӯ ҳ ҷ, ҙ ҫ ҡ…) and at a stress mark. A soft hyphen the author typed is
 *  of the run too: the run that holds one is left as written. */
const CYRILLIC_RUN_RE = /[\p{L}\p{M}'’ʼ­]+/gu;
const APOSTROPHE_RE = /['’ʼ]/g;
/** The stress marks of dictionaries and readers: за́мок, замо́к. */
const STRESS_RE = /[̀́]/;
/** Letters no line may start with: the soft and hard signs and the short i
 *  close the syllable before them. Kazakh, Kyrgyz and the others never start
 *  a syllable with ъ or ь either. */
const CLOSING_LETTERS = new Set('ьъйЬЪЙ');

/** `word` (one whitespace-free token) with soft hyphens where its patterns
 *  divide it. The patterns read the run without its stress marks and with a
 *  straight apostrophe; the breaks go back into the text as written, never
 *  between a letter and its mark, never beside an apostrophe, and never
 *  before ь, ъ or й. The apostrophe counts for no letter of the limits. */
export function hyphenateCyrillic(hyphenator: Hyphenator, word: string, minWordLength: number, leftMin: number, rightMin: number): string {
  return word.replace(CYRILLIC_RUN_RE, (run) => {
    if (run.length < minWordLength || run.includes(SOFT_HYPHEN)) return run;
    let bare = '';
    /** The offset in `run` of each letter of `bare`. */
    const at: number[] = [];
    for (let i = 0; i < run.length; i++) {
      const ch = run[i]!;
      if (STRESS_RE.test(ch)) continue;
      bare += ch;
      at.push(i);
    }
    bare = bare.replace(APOSTROPHE_RE, "'");
    const letters = bare.replaceAll("'", '').length;
    if (letters < minWordLength) return run;
    let out = '';
    let from = 0;
    let k = 0;
    const parts = hyphenator.hyphenate(bare);
    for (let p = 0; p < parts.length - 1; p++) {
      k += parts[p]!.length;
      if (CLOSING_LETTERS.has(bare[k]!) && bare[k]!.toLowerCase() !== 'й') continue;
      if (bare[k]!.toLowerCase() === 'й' && !/^[йЙ][аеёиоуыэюяіїєүөәұ]/iu.test(bare.slice(k, k + 2))) continue;
      if (bare[k] === "'" || bare[k - 1] === "'") continue;
      const before = bare.slice(0, k).replaceAll("'", '').length;
      if (before < leftMin || letters - before < rightMin) continue;
      out += run.slice(from, at[k]!) + SOFT_HYPHEN;
      from = at[k]!;
    }
    return out + run.slice(from);
  });
}
