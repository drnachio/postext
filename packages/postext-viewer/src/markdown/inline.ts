/**
 * The text of one block and the marks round it (#1791). The parser says
 * which characters of the file are the block's text (`sourceMap`); what
 * lies between two of them is syntax: marks that open and close (`**`,
 * `_`, `` ` ``), brackets of links and directives, escapes. This file
 * reads that syntax so that an edit can take text away, or cut a block in
 * two, and leave every mark closed.
 */
import type { ContentBlock } from 'postext';
import type { TextEdit } from 'postext/annotate';
import { LINE_PREFIX, contentEnd, contentStart, lineEnd } from './blocks.js';

/** A piece of syntax between two characters of a block's text. */
export interface Token {
  /** A run of a mark's character, or a bracket of a link or a directive. */
  kind: 'mark' | 'bracket';
  at: number;
  text: string;
  /** It opens what a later token closes. */
  opens: boolean;
  /** The gap it is in: gap `g` is before character `g` of the text. */
  gap: number;
  /** Its partner among the tokens; -1 when it has none. */
  pair: number;
}

export interface Inline {
  markdown: string;
  block: ContentBlock;
  /** The block's text as it reads. */
  text: string;
  /** Where its text starts and ends in the file. */
  from: number;
  to: number;
  /** What each character is written with, its escape included:
   *  `[start[k], end[k])`. */
  start: number[];
  end: number[];
  tokens: Token[];
}

const MARKS = new Set(['*', '_', '~', '^', '`', '+', '=']);
const CLOSER = /^\]\([^()\n]*\)(?:\{[^{}\n]*\})?|^\](?:\{[^{}\n]*\})?/;
const OPENER = /^(?:!|:[A-Za-z][\w-]*)?\[/;
/** A directive that prints nothing (`:index{…}`): it stands between two
 *  characters of the text, and nothing inside it is a mark. */
const SILENT = /^:[A-Za-z][\w-]*\{[^{}\n]*\}/;
/** What stands for one character of the text and is written with more. */
const ATOMS = [
  /^\$\$?(?:\\.|[^$\\\n])+\$\$?/,
  /^\[[\^@][^\]\n]*\]/,
  /^!\[[^\]\n]*\]\([^()\n]*\)(?:\{[^{}\n]*\})?/,
  /^:[A-Za-z][\w-]*(?:\[(?:\\.|[^\]\\\n])*\])?(?:\{[^{}\n]*\})?/,
  /^@[\w:./-]+/,
];

/** Where the character written at `s` ends: one character of the file,
 *  or the whole of a break, a formula, a note mark or a directive. */
function ownEnd(markdown: string, b: ContentBlock, plain: string, s: number, limit: number, last = false): number {
  const ch = markdown[s]!;
  if (b.type === 'code') return s + 1;
  // Two backslashes read as one (#1801) are the character's, and so is
  // the third that closes them at the end of the block.
  if (plain === '\\' && ch === '\\' && markdown[s + 1] === '\\' && s + 2 <= limit) return s + 3 === limit && markdown[s + 2] === '\\' && last ? s + 3 : s + 2;
  if (plain === ch) return s + 1;
  const prefix = (at: number) => at + (LINE_PREFIX[b.type]?.exec(markdown.slice(at, limit))?.[0].length ?? 0);
  if (ch === '\n') return Math.min(limit, prefix(s + 1));
  if (ch === '\r' && markdown[s + 1] === '\n') return Math.min(limit, prefix(s + 2));
  if (ch === '\\') {
    if (markdown[s + 1] === '\n') return Math.min(limit, prefix(s + 2));
    if (markdown[s + 1] === '\r' && markdown[s + 2] === '\n') return Math.min(limit, prefix(s + 3));
    if (markdown[s + 1] === '\\') {
      let e = s + 2;
      while (e < limit && (markdown[e] === ' ' || markdown[e] === '\t')) e++;
      if (markdown[e] === '\n') e = prefix(e + 1);
      return Math.min(limit, e);
    }
  }
  const rest = markdown.slice(s, limit);
  for (const re of ATOMS) {
    const m = re.exec(rest);
    if (m) return s + m[0].length;
  }
  return s + 1;
}

/** Read a block's text and the syntax round it. */
export function inlineOf(markdown: string, block: ContentBlock): Inline {
  const map = block.sourceMap;
  const text = block.text;
  const n = Math.min(map.length, text.length);
  const from = contentStart(markdown, block);
  // A heading and a list item are one line of the file: what is typed on
  // the empty line a forced break opens at their end goes on it (#1809),
  // though the block reaches past the line feed.
  const oneLine = block.type === 'heading' || block.type === 'listItem';
  const to = Math.max(from, oneLine ? Math.min(contentEnd(markdown, block), lineEnd(markdown, from)) : contentEnd(markdown, block));
  const start: number[] = [];
  const end: number[] = [];
  for (let k = 0; k < n; k++) {
    const s = map[k]!;
    const floor = k === 0 ? from : end[k - 1]!;
    // An escape's backslash is the character's own.
    start.push(block.type !== 'code' && s - 1 >= floor && markdown[s - 1] === '\\' ? s - 1 : Math.max(s, floor));
    end.push(Math.max(start[k]!, ownEnd(markdown, block, text[k]!, s, k + 1 < n ? map[k + 1]! : to, k + 1 === n)));
  }
  const tokens: Token[] = [];
  if (block.type !== 'code') {
    const stack: number[] = [];
    const push = (t: Token) => {
      tokens.push(t);
      if (t.opens) stack.push(tokens.length - 1);
    };
    for (let g = 0; g <= n; g++) {
      let p = g === 0 ? from : end[g - 1]!;
      const q = g === n ? to : start[g]!;
      while (p < q) {
        const c = markdown[p]!;
        if (MARKS.has(c)) {
          let run = 1;
          while (p + run < q && markdown[p + run] === c) run++;
          let at = p;
          let left = run;
          // What the run closes, innermost first.
          for (;;) {
            const top = stack.length ? tokens[stack[stack.length - 1]!]! : undefined;
            if (!top || top.kind !== 'mark' || top.text[0] !== c || top.text.length > left) break;
            const o = stack.pop()!;
            tokens[o]!.pair = tokens.length;
            push({ kind: 'mark', at, text: top.text, opens: false, gap: g, pair: o });
            at += top.text.length;
            left -= top.text.length;
          }
          // What is left of it opens; three of a kind are two marks.
          for (const part of left === 3 ? [2, 1] : left > 0 ? [left] : []) {
            push({ kind: 'mark', at, text: c.repeat(part), opens: true, gap: g, pair: -1 });
            at += part;
          }
          p += run;
          continue;
        }
        const rest = markdown.slice(p, q);
        const silent = c === ':' ? SILENT.exec(rest) : null;
        if (silent) {
          p += silent[0].length;
          continue;
        }
        const closer = c === ']' ? CLOSER.exec(rest) : null;
        if (closer) {
          // The bracket it closes; marks left open inside it stay unpaired.
          let o = -1;
          for (let d = stack.length - 1; d >= 0; d--) {
            if (tokens[stack[d]!]!.kind === 'bracket') {
              o = stack[d]!;
              stack.length = d;
              break;
            }
          }
          if (o >= 0) tokens[o]!.pair = tokens.length;
          push({ kind: 'bracket', at: p, text: closer[0], opens: false, gap: g, pair: o });
          p += closer[0].length;
          continue;
        }
        const opener = OPENER.exec(rest);
        if (opener) {
          push({ kind: 'bracket', at: p, text: opener[0], opens: true, gap: g, pair: -1 });
          p += opener[0].length;
          continue;
        }
        p++;
      }
    }
  }
  return { markdown, block, text, from, to, start, end, tokens };
}

/** Where gap `g` starts and ends in the file. */
export function gapRange(m: Inline, g: number): { start: number; end: number } {
  return { start: g === 0 ? m.from : m.end[g - 1]!, end: g === m.start.length ? m.to : m.start[g]! };
}

/** The place in gap `g` between what closes there and what opens there:
 *  where text typed between the two characters goes, and where a block
 *  is cut. */
export function divider(m: Inline, g: number): number {
  const first = m.tokens.find((t) => t.gap === g && t.opens);
  if (first) return first.at;
  return gapRange(m, g).end;
}

/** Where the directives that print nothing begin when the block opens
 *  with them: they go with its first words, so a cut before the first
 *  character is a cut before them. The end of gap 0 when there are none. */
function silentLead(m: Inline): number {
  const { start, end } = gapRange(m, 0);
  let p = start;
  while (p < end && (m.markdown[p] === ' ' || m.markdown[p] === '\t')) p++;
  return p < end && SILENT.test(m.markdown.slice(p, end)) ? p : end;
}

/** What is open across the divider of gap `g`, outermost first. */
export function openAt(m: Inline, g: number): Token[] {
  return m.tokens.filter((t) => t.opens && t.gap < g && t.pair >= 0 && m.tokens[t.pair]!.gap > g);
}

/**
 * Where to cut the block before character `i`, and what to write on each
 * side so that every mark open there is closed before the cut and opened
 * again after it. A cut inside a link or a directive moves to its end,
 * which is the `index` answered.
 */
export function cutAt(m: Inline, i: number): { at: number; index: number; close: string; open: string } {
  let g = i;
  for (;;) {
    const bracket = openAt(m, g).find((t) => t.kind === 'bracket');
    if (!bracket) break;
    g = m.tokens[bracket.pair]!.gap;
  }
  const marks = openAt(m, g);
  return {
    at: g === 0 ? Math.min(divider(m, 0), silentLead(m)) : divider(m, g),
    index: g,
    close: marks.map((t) => t.text).reverse().join(''),
    open: marks.map((t) => t.text).join(''),
  };
}

/** Join edits that touch into one, in order of the text. */
export function mergeEdits(edits: TextEdit[]): TextEdit[] {
  const sorted = [...edits].sort((a, b) => a.start - b.start || a.end - b.end);
  const out: TextEdit[] = [];
  for (const e of sorted) {
    const last = out[out.length - 1];
    if (last && e.start <= last.end) {
      last.end = Math.max(last.end, e.end);
      last.text += e.text;
    } else out.push({ ...e });
  }
  return out;
}

/**
 * The edits that take characters `[i, j)` of the block's text away. The
 * syntax between them stays, except the marks, links and directives left
 * with nothing inside, and a mark that closes right where the same mark
 * opens again (the two runs become one). A run that comes to open right
 * after another kind closes is written with the other character.
 */
export function removeText(m: Inline, i: number, j: number): TextEdit[] {
  const edits: TextEdit[] = [];
  for (let k = i; k < j; k++) edits.push({ start: m.start[k]!, end: m.end[k]!, text: '' });
  if (j <= i) return edits;
  const gone = new Set<number>();
  m.tokens.forEach((t, x) => {
    if (!t.opens || t.pair < 0) return;
    const c = m.tokens[t.pair]!;
    if (t.gap >= i && c.gap <= j) {
      gone.add(x);
      gone.add(t.pair);
    }
  });
  const swapped = new Set<number>();
  // What is left between the two characters that now touch.
  let kept = m.tokens.map((t, x) => ({ t, x })).filter(({ t, x }) => t.gap >= i && t.gap <= j && !gone.has(x));
  for (let a = 0; a + 1 < kept.length; ) {
    const closer = kept[a]!;
    const opener = kept[a + 1]!;
    if (closer.t.kind === 'mark' && opener.t.kind === 'mark' && !closer.t.opens && opener.t.opens && closer.t.text === opener.t.text && closer.t.pair >= 0 && opener.t.pair >= 0) {
      gone.add(closer.x);
      gone.add(opener.x);
      kept = kept.filter((_, at) => at !== a && at !== a + 1);
      a = Math.max(0, a - 1);
      continue;
    }
    // `**` closing right before `*` opens reads as neither: the run that
    // opens is written with the other character (`**a**_b_`).
    const other = opener.t.text[0] === '*' ? '_' : opener.t.text[0] === '_' ? '*' : '';
    if (other && closer.t.kind === 'mark' && opener.t.kind === 'mark' && !closer.t.opens && opener.t.opens && opener.t.pair >= 0 && closer.t.text[0] === opener.t.text[0] && !swapped.has(opener.x)) {
      swapped.add(opener.x);
      for (const t of [opener.t, m.tokens[opener.t.pair]!]) edits.push({ start: t.at, end: t.at + t.text.length, text: other.repeat(t.text.length) });
    }
    a++;
  }
  for (const x of gone) {
    const t = m.tokens[x]!;
    edits.push({ start: t.at, end: t.at + t.text.length, text: '' });
  }
  return mergeEdits(edits);
}

/** Whether each character of the text is inside a mark `test` accepts. */
export function marked(m: Inline, test: (mark: string) => boolean): boolean[] {
  const out: boolean[] = [];
  for (let k = 0; k < m.start.length; k++) {
    out.push(m.tokens.some((t) => t.opens && t.kind === 'mark' && t.pair >= 0 && t.gap <= k && m.tokens[t.pair]!.gap > k && test(t.text)));
  }
  return out;
}
