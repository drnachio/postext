// Text into braille cells (#1977): letters, capitals, numbers, punctuation
// and emphasis in one literary code (./codes.ts), uncontracted, or with
// UEB's whole-word contractions for grade 2.

import { BLANK } from './cells.js';
import { CODE_TABLES, UEB_WORDSIGNS, type CodeTable, type EmphasisSigns } from './codes.js';

/** A run of text with its emphasis, or cells already written (a formula). */
export type BraillePiece = { text: string; italic?: boolean; bold?: boolean } | { cells: string };

/** What the translator could not write as the code asks, by kind. */
export interface TranslateReport {
  /** A character no table has: left out. */
  untranslated(ch: string): void;
  /** A sign the code lacks, written with its UEB sign. */
  borrowed?(ch: string): void;
  /** An accent the code has no letter for: the bare letter written. */
  accent?(ch: string): void;
}

export interface TranslateOptions {
  table: CodeTable;
  grade: 1 | 2;
  report?: TranslateReport;
}

type Unit = { ch: string; it: boolean; b: boolean } | { cells: string };

const OPENING = new Set(['"', '“', '‘', '«', '„', '(', '[', '{', '¿', '¡']);
const CLOSING = new Set(['"', '”', '’', '»', ')', ']', '}', ',', '.', ';', ':', '!', '?', '…']);
const isLetter = (ch: string): boolean => /\p{L}/u.test(ch);
const isDigit = (ch: string): boolean => ch >= '0' && ch <= '9';

/** Print characters that read as others in braille: spaces of every width
 *  as one space, line breaks and tabs as spaces, the soft hyphen and the
 *  placeholders the parser leaves dropped, hyphens of every kind as `-`. */
export function normalizeForBraille(text: string): string {
  return text
    .normalize('NFC')
    .replace(/[\u00ad￼\u200b-\u200d\u2060\ufeff]/g, '')
    .replace(/[‐‑]/g, '-')
    .replace(/[\s\u00a0\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+/g, ' ');
}

function unitsOf(pieces: readonly BraillePiece[]): Unit[] {
  const out: Unit[] = [];
  for (const p of pieces) {
    if ('cells' in p) {
      if (p.cells) out.push({ cells: p.cells });
      continue;
    }
    for (const ch of normalizeForBraille(p.text)) out.push({ ch, it: !!p.italic, b: !!p.bold });
  }
  return out;
}

/** The units split into words at spaces. */
function wordsOf(units: readonly Unit[]): Unit[][] {
  const words: Unit[][] = [];
  let cur: Unit[] = [];
  for (const u of units) {
    if ('ch' in u && u.ch === ' ') {
      if (cur.length) words.push(cur);
      cur = [];
    } else cur.push(u);
  }
  if (cur.length) words.push(cur);
  return words;
}

const flagged = (u: Unit, kind: 'it' | 'b'): boolean => 'ch' in u && u[kind] && (isLetter(u.ch) || isDigit(u.ch));

/** Where each word's emphasis signs go: before and after unit indexes. */
function emphasisMarks(words: readonly Unit[][], table: CodeTable): { before: Map<string, string[]>; after: Map<string, string[]> } {
  const before = new Map<string, string[]>();
  const after = new Map<string, string[]>();
  const add = (m: Map<string, string[]>, w: number, i: number, s: string) => {
    const k = `${w}:${i}`;
    const list = m.get(k);
    if (list) list.push(s);
    else m.set(k, [s]);
  };
  if (!table.emphasis) return { before, after };
  const kinds: ['b' | 'it', EmphasisSigns][] = [['b', table.emphasis.bold], ['it', table.emphasis.italic]];
  for (const [kind, signs] of kinds) {
    const span = words.map((w) => {
      let first = -1;
      let last = -1;
      w.forEach((u, i) => {
        if (flagged(u, kind)) {
          if (first < 0) first = i;
          last = i;
        }
      });
      const marks = w.filter((u) => 'ch' in u && (isLetter(u.ch) || isDigit(u.ch)));
      const full = first >= 0 && marks.every((u) => flagged(u, kind));
      return { first, last, full };
    });
    let w = 0;
    while (w < words.length) {
      const s = span[w]!;
      if (s.first < 0) {
        w++;
        continue;
      }
      // A run of whole words: a passage past three of them.
      let end = w;
      if (s.full) while (end + 1 < words.length && span[end + 1]!.full) end++;
      if (end - w + 1 > 3) {
        add(before, w, span[w]!.first, signs.passage);
        add(after, end, span[end]!.last, signs.end);
        w = end + 1;
        continue;
      }
      for (let k = w; k <= end; k++) {
        const sk = span[k]!;
        add(before, k, sk.first, signs.word);
        // Emphasis that stops inside the word is ended there.
        const rest = words[k]!.slice(sk.last + 1).some((u) => 'ch' in u && (isLetter(u.ch) || isDigit(u.ch)));
        if (rest) add(after, k, sk.last, signs.end);
      }
      w = end + 1;
    }
  }
  return { before, after };
}

/** The UEB contraction a word standing alone takes in grade 2, with its
 *  capitals: undefined when it takes none. */
function wordContraction(word: readonly Unit[], table: CodeTable): { lead: number; tail: number; cells: string } | undefined {
  let lead = 0;
  while (lead < word.length && 'ch' in word[lead]! && OPENING.has((word[lead] as { ch: string }).ch)) lead++;
  let tail = word.length;
  while (tail > lead && 'ch' in word[tail - 1]! && CLOSING.has((word[tail - 1] as { ch: string }).ch)) tail--;
  const core = word.slice(lead, tail);
  if (core.length === 0 || !core.every((u) => 'ch' in u && /^[a-zA-Z]$/.test(u.ch))) return undefined;
  const text = core.map((u) => (u as { ch: string }).ch).join('');
  const lower = text.toLowerCase();
  const sign = UEB_WORDSIGNS[lower];
  const caps = text === lower ? '' : text === text.toUpperCase() && text.length > 1 ? table.capitalWord!.start : text[0] !== lower[0] && text.slice(1) === lower.slice(1) ? table.capital : null;
  if (caps === null) return undefined;
  if (sign) return { lead, tail, cells: caps + sign };
  // A letter standing alone would read as its wordsign: the grade 1 sign.
  if (lower.length === 1 && !'aio'.includes(lower) && table.grade1) return { lead, tail, cells: table.grade1.symbol + caps + table.letters[lower]! };
  return undefined;
}

/** One word's cells. */
function translateWord(word: readonly Unit[], wi: number, opts: TranslateOptions, marks: ReturnType<typeof emphasisMarks>): string {
  const { table } = opts;
  const ueb = CODE_TABLES.ueb;
  let out = '';
  let numeric = false;
  let capsWord = false;
  const contraction = opts.grade === 2 && table.id === 'ueb' ? wordContraction(word, table) : undefined;
  for (let i = 0; i < word.length; i++) {
    for (const s of marks.before.get(`${wi}:${i}`) ?? []) out += s;
    if (contraction && i === contraction.lead) {
      out += contraction.cells;
      i = contraction.tail - 1;
      for (const s of marks.after.get(`${wi}:${i}`) ?? []) out += s;
      continue;
    }
    const u = word[i]!;
    if ('cells' in u) {
      out += u.cells;
      numeric = false;
      capsWord = false;
    } else {
      out += unitCells(u.ch, i);
    }
    for (const s of marks.after.get(`${wi}:${i}`) ?? []) out += s;
  }
  return out;

  function unitCells(ch: string, i: number): string {
    const next = word[i + 1];
    const prev = word[i - 1];
    if (isDigit(ch)) {
      const sign = numeric ? '' : table.numberSign;
      numeric = true;
      return sign + table.digits[ch]!;
    }
    if (numeric && table.numberPunctuation[ch] && next && 'ch' in next && isDigit(next.ch)) return table.numberPunctuation[ch]!;
    const wasNumeric = numeric;
    numeric = false;
    if (isLetter(ch)) {
      const lower = ch.toLowerCase();
      const upper = ch !== lower;
      const base = lower.normalize('NFD')[0]!;
      let s = '';
      if (wasNumeric && !upper && table.letterAfterNumber && table.digitLetters.includes(base)) s += table.letterAfterNumber;
      if (upper) {
        if (table.capitalWord) {
          if (!capsWord) {
            let run = 0;
            for (let k = i; k < word.length; k++) {
              const w = word[k]!;
              if (!('ch' in w) || !isLetter(w.ch) || w.ch === w.ch.toLowerCase()) break;
              run++;
            }
            if (run >= 2) {
              s += table.capitalWord.start;
              capsWord = true;
            } else s += table.capital;
          }
        } else s += table.capital;
      } else if (capsWord && table.capitalWord) {
        s += table.capitalWord.end;
        capsWord = false;
      }
      return s + letterCells(ch, lower);
    }
    if (ch === "'" || ch === '’') {
      const between = prev && 'ch' in prev && isLetter(prev.ch);
      if (between || ch === "'") return table.apostrophe;
      return table.punctuation['’'] ?? ueb.punctuation['’'] ?? table.apostrophe;
    }
    if (ch === '"' || ch === '„') {
      const opens = !word.slice(0, i).some((u) => !('ch' in u) || isLetter(u.ch) || isDigit(u.ch));
      return opens ? table.quoteOpen : table.quoteClose;
    }
    if (ch === '-') return table.hyphen;
    const own = table.punctuation[ch];
    if (own) return own;
    const borrowed = ueb.punctuation[ch];
    if (borrowed) {
      opts.report?.borrowed?.(ch);
      return borrowed;
    }
    opts.report?.untranslated(ch);
    return '';
  }

  function letterCells(ch: string, lower: string): string {
    const own = table.letters[lower];
    if (own) return own;
    const [base, ...accents] = [...lower.normalize('NFD')];
    const letter = base ? table.letters[base] : undefined;
    if (letter) {
      if (table.accents && accents.every((a) => table.accents![a])) return accents.map((a) => table.accents![a]).join('') + letter;
      opts.report?.accent?.(ch);
      return letter;
    }
    opts.report?.untranslated(ch);
    return '';
  }
}

/** Pieces of text (and cells) as cells, words separated by blank cells. */
export function translatePieces(pieces: readonly BraillePiece[], opts: TranslateOptions): string {
  const words = wordsOf(unitsOf(pieces));
  const marks = emphasisMarks(words, opts.table);
  return words.map((w, i) => translateWord(w, i, opts, marks)).filter(Boolean).join(BLANK);
}

/** Plain text as cells. */
export function translateText(text: string, opts: TranslateOptions): string {
  return translatePieces([{ text }], opts);
}

/** A number as the code writes it (a braille page number). */
export function brailleNumber(n: number, table: CodeTable): string {
  return table.numberSign + [...String(n)].map((d) => table.digits[d]!).join('');
}
