// MathML input (#2105): the pass that rewrites each `<math>` element of a
// Markdown text as the TeX formula Postext reads, before the parser runs,
// with the map of the new text's offsets back to the Markdown as written.
// Code (fences and inline spans) is left as it is.
//
//   <math><msup><mi>x</mi><mn>2</mn></msup></math>     →  $x^2$
//   <math display="block" id="eq:e">…</math>           →  $$… \label{eq:e}$$
//   a block <math> inside a line of text               →  $\displaystyle …$

import { Emitter } from '../../parse/blockParser/textEmitter.js';
import { mathMLToTex } from './read.js';

/** What a `<math>` element could not give whole. */
export interface MathMLInputIssue {
  /** `mathmlInvalid`: not well-formed, kept as text; `mathmlContentOnly`:
   *  Content MathML without a presentation form or TeX, printed in red;
   *  `mathmlElement`: an element the reader does not know, read as its
   *  content. */
  problem: 'mathmlInvalid' | 'mathmlContentOnly' | 'mathmlElement';
  /** The reason (`mathmlInvalid`) or the element's name. */
  name: string;
  /** The TeX written, when there is one. */
  tex?: string;
  sourceStart: number;
  sourceEnd: number;
}

export interface MathMLInputResult {
  text: string;
  toOriginal: (offset: number) => number;
  issues: MathMLInputIssue[];
  /** How many elements were rewritten. */
  count: number;
}

const OPEN_RE = /<((?:[A-Za-z][\w.-]*:)?)math(?=[\s/>])/y;
const CODE_FENCE_RE = /^\s*(`{3,}|~{3,})/;

/** Whether `text` may hold a `<math>` element (a quick test). */
export function hasMathMLInput(text: string): boolean {
  for (let i = text.indexOf('math'); i >= 0; i = text.indexOf('math', i + 4)) {
    // `<math`, `<mml:math`, `<m:math`.
    let j = i - 1;
    if (text[j] === ':') {
      j--;
      while (j >= 0 && /[\w.-]/.test(text[j]!)) j--;
    }
    if (text[j] === '<' && /[\s/>]/.test(text[i + 4] ?? '')) return true;
  }
  return false;
}

/** `markdown` with its `<math>` elements written as TeX; undefined when it
 *  holds none. */
export function applyMathMLInput(markdown: string): MathMLInputResult | undefined {
  if (!hasMathMLInput(markdown)) return undefined;
  const out = new Emitter(markdown.length).bind(markdown);
  const issues: MathMLInputIssue[] = [];
  let copied = 0;
  let count = 0;
  let fence: string | undefined;
  let at = 0;
  while (at < markdown.length) {
    let lineEnd = markdown.indexOf('\n', at);
    if (lineEnd < 0) lineEnd = markdown.length;
    const line = markdown.slice(at, lineEnd);
    if (fence) {
      if (line.trimStart().startsWith(fence)) fence = undefined;
      at = lineEnd + 1;
      continue;
    }
    const f = CODE_FENCE_RE.exec(line);
    if (f) {
      fence = f[1]![0]!.repeat(f[1]!.length);
      at = lineEnd + 1;
      continue;
    }
    let k = at;
    while (k < lineEnd) {
      const c = markdown[k];
      if (c === '\\') { k += 2; continue; }
      if (c === '`') {
        let ticks = 1;
        while (markdown[k + ticks] === '`') ticks++;
        const close = markdown.indexOf('`'.repeat(ticks), k + ticks);
        k = close < 0 || close >= lineEnd ? k + ticks : close + ticks;
        continue;
      }
      if (c !== '<') { k++; continue; }
      OPEN_RE.lastIndex = k;
      const open = OPEN_RE.exec(markdown);
      if (!open) { k++; continue; }
      const end = elementEnd(markdown, k, open[1]!);
      if (end < 0) {
        issues.push({ problem: 'mathmlInvalid', name: `<${open[1]}math> is never closed`, sourceStart: k, sourceEnd: k + open[0].length });
        k += open[0].length;
        continue;
      }
      const replaced = rewrite(k, end);
      if (replaced !== undefined) {
        out.copy(copied, k);
        out.insert(replaced, k);
        copied = end;
        count++;
      }
      k = end;
      if (k > lineEnd) {
        lineEnd = markdown.indexOf('\n', k);
        if (lineEnd < 0) lineEnd = markdown.length;
      }
    }
    at = lineEnd + 1;
  }
  if (count === 0 && issues.length === 0) return undefined;
  out.copy(copied, markdown.length);
  return { text: out.text, toOriginal: out.toOriginal(), issues, count };

  /** The TeX that stands for the element at `start…end`, or undefined to
   *  keep it as written. */
  function rewrite(start: number, end: number): string | undefined {
    const read = mathMLToTex(markdown.slice(start, end));
    if (!read.ok) {
      issues.push({ problem: 'mathmlInvalid', name: read.reason, sourceStart: start, sourceEnd: end });
      return undefined;
    }
    for (const n of read.notes) {
      issues.push({ problem: n.problem === 'contentOnly' ? 'mathmlContentOnly' : 'mathmlElement', name: n.name, tex: read.tex, sourceStart: start, sourceEnd: end });
    }
    let tex = read.tex;
    if (tex === '') return '';
    const lineStart = markdown.lastIndexOf('\n', start - 1) + 1;
    let lineEnd = markdown.indexOf('\n', end);
    if (lineEnd < 0) lineEnd = markdown.length;
    const alone = markdown.slice(lineStart, start).trim() === '' && markdown.slice(end, lineEnd).trim() === '';
    if (read.display && alone) {
      if (read.id && !tex.includes('\\label{') && !/\\begin\{align\*?\}/.test(tex)) tex += ` \\label{${read.id}}`;
      return `$$${tex}$$`;
    }
    // In a line of text a formula has no number, and an `align` is the
    // `aligned` block a line can hold.
    tex = tex.replace(/\\begin\{align\*?\}/g, '\\begin{aligned}').replace(/\\end\{align\*?\}/g, '\\end{aligned}').replace(/\s*\\(?:label|tag)\{[^{}]*\}/g, '');
    return read.display ? `$\\displaystyle ${tex}$` : `$${tex}$`;
  }
}

/** Where the element opened at `start` ends (one past its closing tag), or
 *  -1 when it is not closed. A self-closed `<math/>` ends at its tag. */
function elementEnd(text: string, start: number, prefix: string): number {
  const tagEnd = text.indexOf('>', start);
  if (tagEnd < 0) return -1;
  if (text[tagEnd - 1] === '/') return tagEnd + 1;
  const closing = `</${prefix}math`;
  for (let at = text.indexOf(closing, tagEnd); at >= 0; at = text.indexOf(closing, at + closing.length)) {
    let j = at + closing.length;
    while (j < text.length && /\s/.test(text[j]!)) j++;
    if (text[j] === '>') return j + 1;
  }
  return -1;
}
