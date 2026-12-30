// The scripts whose words are written without spaces between them and
// found with a word list (#2015): Thai, Lao, Khmer and Myanmar. Which
// characters belong to a run of one, and where inside such a run a line may
// never break, whatever the list says.

/** A script broken with a word list. */
export type WordListScript = 'thai' | 'lao' | 'khmer' | 'myanmar';

/** Every script broken with a word list, in the order they are named. */
export const WORD_LIST_SCRIPTS: readonly WordListScript[] = Object.freeze(['thai', 'lao', 'khmer', 'myanmar'] as const);

/**
 * The script of a run `code` (a UTF-16 unit) belongs to: the letters, vowel
 * signs, tone marks and other signs a word of it is made of (Unicode's line
 * break class SA), not its digits or its punctuation. Undefined for any
 * other character. The zero-width joiner and non-joiner belong to no run
 * by themselves: {@link runOf} keeps them inside one.
 */
export function wordListScriptOf(code: number): WordListScript | undefined {
  if (code < 0x0e01) return undefined;
  if (code <= 0x0e4e) return code === 0x0e3f ? undefined : 'thai';
  if (code >= 0x0e81 && code <= 0x0ecf) return 'lao';
  if (code >= 0x0edc && code <= 0x0edf) return 'lao';
  if (code >= 0x1000 && code <= 0x103f) return 'myanmar';
  if (code >= 0x1050 && code <= 0x109f) return code >= 0x1090 && code <= 0x1099 ? undefined : 'myanmar';
  if (code >= 0x1780 && code <= 0x17d3) return 'khmer';
  if (code === 0x17d7 || code === 0x17dc || code === 0x17dd) return 'khmer';
  if (code >= 0xa9e0 && code <= 0xa9ff) return code >= 0xa9f0 && code <= 0xa9f9 ? undefined : 'myanmar';
  if (code >= 0xaa60 && code <= 0xaa7f) return 'myanmar';
  return undefined;
}

/** Whether `text` holds a character of a script broken with a word list. */
export function hasWordListScript(text: string): boolean {
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (c >= 0x0e01 && (c <= 0x17dd || (c >= 0xa9e0 && c <= 0xaa7f)) && wordListScriptOf(c) !== undefined) return true;
  }
  return false;
}

/** The scripts broken with a word list that `text` holds. */
export function wordListScriptsIn(text: string): Set<WordListScript> {
  const found = new Set<WordListScript>();
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (c < 0x0e01) continue;
    const script = wordListScriptOf(c);
    if (script) found.add(script);
  }
  return found;
}

const MARK_RE = /\p{M}/u;

/**
 * Whether a line may never break before `code`, inside a run of its
 * script: a vowel sign, a tone mark or any other mark (they belong to the
 * letter before them), a joiner, the vowels that follow their consonant
 * though they are letters (Thai ะ า ำ ๅ, Lao ະ າ ຳ ຽ), the repetition marks
 * (Thai ๆ, Lao ໆ, Khmer ៗ) and the abbreviation marks (Thai ฯ, Lao ຯ),
 * which stay with the word they follow.
 */
export function clingsToBefore(ch: string): boolean {
  const code = ch.charCodeAt(0);
  switch (code) {
    case 0x200c: case 0x200d:
    case 0x0e2f: case 0x0e30: case 0x0e32: case 0x0e33: case 0x0e45: case 0x0e46:
    case 0x0eaf: case 0x0eb0: case 0x0eb2: case 0x0eb3: case 0x0ebd: case 0x0ec6:
    case 0x17d7:
      return true;
    default:
      return MARK_RE.test(ch);
  }
}

/**
 * Whether a line may never break after `code`, inside a run of its script:
 * the vowels written before the consonant they follow in speech (Thai
 * เ แ โ ใ ไ, Lao ເ ແ ໂ ໃ ໄ), the Khmer coeng and the Myanmar virama, which
 * stack the next consonant under this one, and the zero-width joiner.
 */
export function clingsToAfter(code: number): boolean {
  return (code >= 0x0e40 && code <= 0x0e44) || (code >= 0x0ec0 && code <= 0x0ec4) || code === 0x17d2 || code === 0x1039 || code === 0x200d;
}

/** The punctuation after which a line may break straight into the next
 *  word (Unicode's line break class BA): the Thai angkhankhu ๚ and
 *  khomut ๛, the Khmer khan ។ and bariyoosan ៕, the Myanmar little and
 *  great section marks ၊ ။. */
export function breaksAfterMark(code: number): boolean {
  return code === 0x0e5a || code === 0x0e5b || code === 0x17d4 || code === 0x17d5 || code === 0x104a || code === 0x104b;
}

export function contentScripts(content: { markdown: string; resources?: unknown }): Set<WordListScript> {
  const found = wordListScriptsIn(content.markdown);
  if (content.resources !== undefined) for (const s of wordListScriptsIn(JSON.stringify(content.resources))) found.add(s);
  return found;
}

/**
 * `parts` (words and the space runs between them, as a split at breaking
 * spaces gives them) with every word of these scripts cut into the pieces
 * a line may end between: the greedy wraps of design texts add the pieces
 * one by one, with no space between them.
 */
export function wordPieces(parts: readonly string[], wordListBreaks: (word: string) => number[]): string[] {
  const out: string[] = [];
  for (const part of parts) {
    const breaks = hasWordListScript(part) ? wordListBreaks(part) : [];
    let from = 0;
    for (const at of breaks) {
      out.push(part.slice(from, at));
      from = at;
    }
    out.push(from ? part.slice(from) : part);
  }
  return out;
}
