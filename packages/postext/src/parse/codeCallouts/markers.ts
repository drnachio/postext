/**
 * Code callouts (#2010): numbered markers at the end of a listing's lines,
 * read out of the code, and the ordered list after the listing that
 * explains them.
 *
 * A marker ends its line, after the code and any spaces:
 *
 * - `<1>`, `<2>`… and `<.>` (the next number), alone after a space or
 *   behind a line comment (`// <1>`, `# <1>`, `-- <1>`, `; <1>`, `;; <1>`,
 *   `% <1>`, `' <1>` as the language comments, or the prefix
 *   `calloutComment` names), several in a
 *   row (`// <2> <3>`), as AsciiDoc writes them;
 * - `<!--1-->` and `/* <1> *\/` for languages with no line comment;
 * - `(1)` or `(1)!` at the end of a line comment, as MkDocs Material
 *   writes its code annotations (`# (1)!`).
 *
 * `\<1>` keeps the characters as code. A comment that held nothing but its
 * markers is dropped with them when `stripComment` is on; a comment with
 * text keeps its text. The kept characters are a prefix of the line, so
 * the listing's source map stays exact.
 *
 * The fence may place the markers itself, for code with no comments (JSON,
 * a program's output): `callouts="3,7,9-11"` numbers those lines 1, 2, 3,
 * counted from the listing's first line as `highlight` counts them.
 */

import type { CodeBlockInfo, CodeCallout, ContentBlock } from '../types.js';

/** What the reading of a listing's callouts needs. */
export interface CodeCalloutReading {
  /** The book reads markers in every listing (`codeStyle.callouts.enabled`). */
  enabled: boolean;
  /** Drop a comment that held only markers (`codeStyle.callouts.stripComment`). */
  stripComment: boolean;
}

/** The line comments a marker may stand behind in a language Postext
 *  knows; others take {@link DEFAULT_COMMENTS} or the fence's
 *  `calloutComment`. */
const COMMENTS_BY_LANG: Record<string, readonly string[]> = {};
for (const [openers, langs] of [
  [['//'], 'js javascript jsx ts typescript tsx java c h cpp c++ cc hpp cs csharp go golang rust rs swift kotlin kt scala php dart groovy gradle objc objective-c fsharp f# zig v solidity proto protobuf jsonc json5 scss less'],
  [['#'], 'python py sh bash zsh shell console shellsession fish ruby rb perl pl r yaml yml toml makefile make dockerfile powershell ps1 elixir ex exs nim julia jl crystal tcl nginx conf properties gdscript coffee graphql gql'],
  [['--'], 'sql mysql postgresql psql plsql sqlite lua haskell hs elm ada vhdl purescript'],
  [[';;', ';'], 'lisp clojure clj cljs edn scheme racket elisp emacs-lisp asm nasm x86asm wat'],
  [['%'], 'tex latex matlab octave erlang erl prolog postscript'],
  [["'"], 'vb vba vbnet vbscript basic'],
  [['!'], 'fortran f90 f95 f03 f08'],
  [['"'], 'vim vimscript viml'],
  [['NB.'], 'j'],
  [['\\'], 'forth'],
  [['//', '#'], 'php'],
  [[';', '#'], 'ini'],
] as const) {
  for (const lang of langs.split(' ')) COMMENTS_BY_LANG[lang] = openers;
}
/** The line comments a marker may stand behind in other languages. */
const DEFAULT_COMMENTS: readonly string[] = ['//', '#', '--', ';;'];

/** The line comments of `lang` (a fence's language). */
export function lineCommentsOf(lang: string | undefined): readonly string[] {
  return (lang && COMMENTS_BY_LANG[lang]) || DEFAULT_COMMENTS;
}

const escapeRe = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** A trailing run of `<n>` / `<.>` markers, each after a space (or at the
 *  line's start), and what stands before the run. */
const ASCIIDOC_RUN = /(^|\s)((?:<(?:\d{1,4}|\.)>\s*)+)$/;
/** A trailing run of `<!--n-->`. */
const XML_RUN = /(^|\s)((?:<!--\s*(?:\d{1,4}|\.)\s*-->\s*)+)$/;
/** A `/* <1> <2> *\/` block comment of markers alone. */
const BLOCK_RUN = /(^|\s)\/\*\s*((?:<(?:\d{1,4}|\.)>\s*)+)\*\/\s*$/;
const MARKER = /<!--\s*(\d{1,4}|\.)\s*-->|<(\d{1,4}|\.)>/g;

/** Whether the fence turns its listing's callouts on: the `callouts`
 *  attribute (a flag, or the lines to mark), else the book's setting. */
export function fenceReadsCallouts(attrs: Readonly<Record<string, string>>, reading: CodeCalloutReading | undefined): boolean {
  const v = attrs.callouts;
  if (v === undefined) return reading?.enabled === true;
  const t = v.trim().toLowerCase();
  return t !== 'false' && t !== 'no' && t !== 'off' && t !== '0';
}

/** `callouts="3,7,9-11"`: the line ranges, in order; undefined when the
 *  attribute is a flag. */
export function fenceCalloutLines(value: string | undefined): Array<{ from: number; to: number }> | undefined {
  if (value === undefined) return undefined;
  const parts = value.split(/[,\s]+/).filter((p) => p !== '');
  if (parts.length === 0 || !parts.every((p) => /^\d+(?:-\d+)?$/.test(p))) return undefined;
  return parts.map((p) => {
    const [a, b] = p.split('-').map(Number) as [number, number | undefined];
    return { from: Math.min(a, b ?? a), to: Math.max(a, b ?? a) };
  });
}

/** One line read: how many characters of it stay, and its markers as
 *  written (`'.'` for the next number). */
interface LineMarkers {
  keep: number;
  marks: string[];
  /** A `\<n>` escape: the backslash at this index comes out. */
  unescape?: number;
}

/** The markers that end `line`, or undefined when it ends in none. */
export function readLineMarkers(line: string, stripComment: boolean, extraComment?: string, lang?: string): LineMarkers | undefined {
  const body = line.replace(/\s+$/, '');
  // An escaped marker stays as code, its backslash dropped.
  const esc = /\\<(?:\d{1,4}|\.)>$/.exec(body);
  if (esc) return { keep: line.length, marks: [], unescape: esc.index };
  const comments = extraComment?.trim() ? [extraComment.trim()] : lineCommentsOf(lang);
  const commentBefore = (text: string): { at: number; empty: boolean } | undefined => {
    // The comment that ends `text`: the earliest opener after a space (or
    // at the start), and whether anything but spaces follows it. When that
    // one holds more (a note, or an opener that was a string's quote, as
    // `"` in Vimscript), a later opener with nothing after it is the
    // comment that held only the markers.
    let best: { at: number; empty: boolean } | undefined;
    let lastEmpty: number | undefined;
    for (const c of comments) {
      const m = new RegExp(`^([^]*?\\s|)${escapeRe(c)}([^]*)$`).exec(text);
      if (!m) continue;
      const at = m[1]!.length;
      if (!best || at < best.at) best = { at, empty: m[2]!.trim() === '' };
      const e = new RegExp(`^([^]*\\s|)${escapeRe(c)}\\s*$`).exec(text);
      if (e && (lastEmpty === undefined || e[1]!.length > lastEmpty)) lastEmpty = e[1]!.length;
    }
    if (best && !best.empty && lastEmpty !== undefined) return { at: lastEmpty, empty: true };
    return best;
  };
  const markersOf = (run: string): string[] => [...run.matchAll(MARKER)].map((m) => m[1] ?? m[2]!);
  const finish = (start: number, marks: string[]): LineMarkers => {
    let keep = start;
    const before = body.slice(0, start);
    const comment = commentBefore(before);
    if (comment && comment.empty && stripComment) keep = comment.at;
    while (keep > 0 && /\s/.test(body[keep - 1]!)) keep--;
    return { keep, marks };
  };
  const block = BLOCK_RUN.exec(body);
  if (block) {
    let keep = block.index + block[1]!.length;
    if (!stripComment) return { keep: body.length, marks: markersOf(block[2]!) };
    while (keep > 0 && /\s/.test(body[keep - 1]!)) keep--;
    return { keep, marks: markersOf(block[2]!) };
  }
  const xml = XML_RUN.exec(body);
  if (xml) {
    let keep = xml.index + xml[1]!.length;
    while (keep > 0 && /\s/.test(body[keep - 1]!)) keep--;
    return { keep, marks: markersOf(xml[2]!) };
  }
  const run = ASCIIDOC_RUN.exec(body);
  if (run) return finish(run.index + run[1]!.length, markersOf(run[2]!));
  // MkDocs Material: `(1)` or `(1)!` closing a line comment.
  const mk = /\((\d{1,4})\)(!?)$/.exec(body);
  if (mk) {
    const comment = commentBefore(body.slice(0, mk.index));
    if (!comment) return undefined;
    let keep = mk.index;
    const strip = (comment.empty && stripComment) || (mk[2] === '!' && comment.empty);
    if (strip) keep = comment.at;
    while (keep > 0 && /\s/.test(body[keep - 1]!)) keep--;
    return { keep, marks: [mk[1]!] };
  }
  return undefined;
}

/** What reading a listing's callouts found wrong (warnings). */
export type CodeCalloutProblem =
  | { problem: 'missingItem'; number: number }
  | { problem: 'orphanItem'; number: number }
  | { problem: 'noList' }
  | { problem: 'mixedNumbering' }
  | { problem: 'outOfOrder'; number: number }
  | { problem: 'lineOutOfRange'; line: number };

/**
 * `code` with its callout markers read out (see the module comment):
 * the lines cut where their markers start, the plain text and the source
 * map rebuilt from the kept characters, and `code.callouts` set. The block
 * comes back as it was when the fence reads no callouts.
 */
export function readCodeCallouts(block: ContentBlock, reading: CodeCalloutReading | undefined): ContentBlock {
  const code = block.code;
  if (!code || !fenceReadsCallouts(code.attrs, reading)) return block;
  const stripComment = code.attrs.stripComment !== undefined
    ? !/^(false|no|off|0)$/i.test(code.attrs.stripComment.trim())
    : reading?.stripComment !== false;
  const placed = fenceCalloutLines(code.attrs.callouts);
  const problems: CodeCalloutProblem[] = [];
  const markers: CodeCallout[] = [];
  const lines = [...code.lines];
  // Where each line's characters start in the block's text and map.
  const starts: number[] = [];
  {
    let at = 0;
    for (const line of code.lines) {
      starts.push(at);
      at += line.length + 1;
    }
  }
  /** Characters of each line kept (a prefix), and one dropped inside it. */
  const keep: number[] = code.lines.map((l) => l.length);
  const dropAt: (number | undefined)[] = code.lines.map(() => undefined);
  if (placed) {
    let n = 0;
    for (const r of placed) {
      n++;
      if (r.from < 1 || r.to > code.lines.length) {
        problems.push({ problem: 'lineOutOfRange', line: r.to > code.lines.length ? r.to : r.from });
        continue;
      }
      markers.push({ line: r.from - 1, numbers: [n], ...(r.to > r.from ? { lastLine: r.to - 1 } : {}) });
    }
  } else {
    let auto = 0;
    let explicit = false;
    let dotted = false;
    let last = 0;
    code.lines.forEach((line, k) => {
      const read = readLineMarkers(line, stripComment, code.attrs.calloutComment, code.lang);
      if (!read) return;
      if (read.unescape !== undefined) {
        dropAt[k] = read.unescape;
        return;
      }
      const numbers: number[] = [];
      for (const m of read.marks) {
        let n: number;
        if (m === '.') {
          dotted = true;
          n = ++auto;
        } else {
          explicit = true;
          n = Number(m);
          auto = Math.max(auto, n);
        }
        if (n < last) problems.push({ problem: 'outOfOrder', number: n });
        last = Math.max(last, n);
        if (!numbers.includes(n)) numbers.push(n);
      }
      keep[k] = read.keep;
      lines[k] = line.slice(0, read.keep);
      markers.push({ line: k, numbers });
    });
    if (explicit && dotted) problems.push({ problem: 'mixedNumbering' });
  }
  // The text and the map from the kept characters.
  let text = '';
  const sourceMap: number[] = [];
  code.lines.forEach((line, k) => {
    if (k > 0) {
      text += '\n';
      sourceMap.push(block.sourceMap[starts[k]! - 1]!);
    }
    const drop = dropAt[k];
    let kept = '';
    for (let j = 0; j < keep[k]!; j++) {
      if (j === drop) continue;
      kept += line[j]!;
      sourceMap.push(block.sourceMap[starts[k]! + j]!);
    }
    lines[k] = kept;
    text += kept;
  });
  const lineStarts = code.lineStarts.map((s, k) => (dropAt[k] === 0 ? s + 1 : s));
  const info: CodeBlockInfo = {
    ...code,
    lines,
    lineStarts,
    callouts: {
      markers,
      ...(placed ? { placed: true as const } : {}),
      ...(problems.length > 0 ? { problems } : {}),
    },
  };
  return {
    ...block,
    text,
    spans: text.length > 0 ? [{ text, bold: false, italic: false }] : [],
    sourceMap,
    code: info,
  };
}

/** The numbers a listing's markers use, in order of first appearance. */
export function calloutNumbers(code: CodeBlockInfo): number[] {
  const out: number[] = [];
  for (const m of code.callouts?.markers ?? []) for (const n of m.numbers) if (!out.includes(n)) out.push(n);
  return out;
}
