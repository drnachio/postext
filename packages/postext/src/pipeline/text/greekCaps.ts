/**
 * Greek in capitals (#1730). Greek set in capitals carries no accent: the
 * tonos, and in polytonic text the breathings, the grave, the circumflex
 * and the iota subscript, are dropped (`Καλημέρα` → `ΚΑΛΗΜΕΡΑ`, not
 * `ΚΑΛΗΜΈΡΑ`); the dialytika stays (`αϋπνία` → `ΑΫΠΝΙΑ`). A capital
 * written with its accent before lower-case letters (`Άρης`) keeps it: only
 * the letters the transform raises lose theirs. The rule is Greek
 * orthography's, whatever the document's language, so a Greek title in an
 * English book loses its accents too. `String.prototype.toUpperCase` keeps
 * them, and gives `ΐ` three code units.
 */

/** Marks dropped from a Greek letter set in capitals: acute (tonos), grave,
 *  circumflex (perispomeni), the two breathings, the iota subscript
 *  (ypogegrammeni), and their spacing-less variants. */
const DROPPED_MARKS = /[̀́̓̔͂̓̈́ͅ]/g;

/** Whether `ch` is a letter of the Greek and Coptic block or of Greek
 *  Extended (U+0370–U+03FF, U+1F00–U+1FFF). */
function isGreek(ch: string): boolean {
  const c = ch.charCodeAt(0);
  return (c >= 0x0370 && c <= 0x03ff) || (c >= 0x1f00 && c <= 0x1fff);
}

const memo = new Map<string, string>();

/** The capital of one Greek character, without its accents, or `undefined`
 *  when `ch` is not Greek. One code unit in, one out. */
export function greekCapital(ch: string): string | undefined {
  if (!isGreek(ch)) return undefined;
  let hit = memo.get(ch);
  if (hit === undefined) {
    const bare = ch.normalize('NFD').replace(DROPPED_MARKS, '');
    const up = bare.toUpperCase().normalize('NFC');
    hit = up.length === 1 ? up : ch.toUpperCase().length === 1 ? ch.toUpperCase() : ch;
    memo.set(ch, hit);
  }
  return hit;
}

/** Whether `text` holds a Greek character. */
const GREEK_RE = /[Ͱ-Ͽἀ-῿]/;

/**
 * `upper` — `text` in capitals by some other rule, the same length — with
 * each Greek letter's capital put in without its accents. `text` without a
 * Greek letter comes back as `upper`.
 */
export function withGreekCapitals(text: string, upper: string): string {
  if (!GREEK_RE.test(text) || upper.length !== text.length) return upper;
  let out = '';
  for (let i = 0; i < text.length; i++) {
    out += greekCapital(text[i]!) ?? upper[i]!;
  }
  return out;
}

/** `text` in capitals, Greek letters without their accents; the length of
 *  `text` changes when a character's capital is longer (`ß` → `SS`). For
 *  text drawn as it is (a running head, a design element). */
export function toCapitals(text: string, locale?: string): string {
  let upper: string;
  try {
    upper = locale ? text.toLocaleUpperCase(locale) : text.toUpperCase();
  } catch {
    upper = text.toUpperCase();
  }
  if (!GREEK_RE.test(text)) return upper;
  if (upper.length === text.length) return withGreekCapitals(text, upper);
  let out = '';
  for (const ch of text) out += greekCapital(ch) ?? ch.toUpperCase();
  return out;
}

/** Upper-case `text` one UTF-16 code unit at a time, keeping any character
 *  whose upper-case form is not exactly one code unit (`ß` → `SS`, ligatures)
 *  so the result has the same length as the input and per-character source
 *  maps remain valid. A Greek letter loses its accents (`greekCaps.ts`). */
export function uppercasePreservingLength(text: string): string {
  let out = '';
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    const up = greekCapital(ch) ?? ch.toLocaleUpperCase();
    out += up.length === 1 ? up : ch;
  }
  return out;
}
