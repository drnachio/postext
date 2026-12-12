/**
 * Conditional content and variables in the Markdown (#1960), applied before
 * the block parser reads it, so numbering, references, the index, notes,
 * the contents and the layout all see one version of the book:
 *
 * - `:::when{…}` … `:::` keeps its body when the condition holds; an
 *   `:::otherwise` (or `:::otherwise{…}`, an "else if") right after it
 *   keeps its own when no branch before it did;
 * - `when="…"` on a container fence (`:::callout{when="…"}`), a one-line
 *   directive (`::resource{… when="…"}`) or a heading (`## Answers
 *   {when="…"}`) leaves out the fence and its body, the line, or the
 *   heading and its section (up to the next heading of its level or above);
 * - `:when[text]{…}` keeps or drops a phrase;
 * - `:var{name}` prints a variable's value (Markdown).
 *
 * The result is the text the parser reads and a map of its offsets back to
 * the Markdown as written, as index marks have (`indexMarks.ts`).
 */

import { Emitter } from '../parse/blockParser/textEmitter.js';
import { conditionAxes, evaluateCondition, parseCondition, type ConditionExpr, type ConditionProblem, type ConditionScope } from './expression.js';
import type { ConditionAxisConfig } from '../types/structure/conditions.js';
import { chipText, quoteAttr, reviewAxisOf, reviewLabel, reviewLabelStyleId, reviewStyleId } from './review.js';

/** What the Markdown is read against. */
export interface ConditionContext extends ConditionScope {
  variables: Record<string, string>;
  /** Variables declared with `$by` that have no value in this build. */
  variablesWithoutValue?: string[];
  /** Read `when="…"` on fences, embeds and headings. Only a book that
   *  declares `conditions` or `variables` does (its resolved config is the
   *  context): a stored book may use `when` as an attribute of its own. */
  whenAttributes?: boolean;
  /** The declared variants, to find a condition none of them shows. */
  variants?: Record<string, Record<string, string>>;
  /** Keep every version's text, marked (#1983, `conditions.review`). */
  review?: boolean;
}

/** Something in the Markdown the conditions could not read. */
export interface ConditionIssue {
  problem: ConditionProblem['problem'] | 'variableUndefined' | 'variableNoValue' | 'unknownVariant' | 'strayOtherwise' | 'neverShown';
  axis?: string;
  value?: string;
  name?: string;
  /** The condition as written. */
  text?: string;
  sourceStart: number;
  sourceEnd: number;
}

export interface ConditionResult {
  text: string;
  toOriginal: (offset: number) => number;
  /** The ranges of the Markdown this version leaves out. */
  excluded: Array<{ start: number; end: number }>;
  issues: ConditionIssue[];
  /** The variables the text prints, by name. */
  variablesUsed: Set<string>;
}

const MARKERS_RE = /:when\b|when\s*=|:var\{/;
const WHEN_FENCE_RE = /^(:{3,})\s*(when|otherwise)\s*(?:\{(.*)\})?\s*$/;
const FENCE_RE = /^(:{3,})\s*([a-z][a-z0-9-]*)\s*(?:\{(.*)\})?\s*$/;
const LEAF_RE = /^::[a-z][a-z0-9-]*(?:\[[^\]]*\])?\{(.*)\}\s*$/;
const CLOSE_RE = /^(:{3,})\s*$/;
const HEADING_RE = /^(#{1,6})\s.*?\{([^{}]*)\}\s*$/;
const HEADING_LEVEL_RE = /^(#{1,6})\s/;
const CODE_OPEN_RE = /^\s{0,3}(`{3,}|~{3,})/;
const WHEN_ATTR_RE = /(?:^|\s)when\s*=\s*("[^"]*"|'[^']*'|[^\s}]+)/;
const ONE_LINE = new Set(['pagebreak', 'numbering', 'columnbreak', 'space', 'toc', 'index', 'bibliography', 'solutions']);

/** The `when="…"` of an attribute block, unquoted. */
function whenAttr(attrs: string | undefined): string | undefined {
  if (!attrs) return undefined;
  const m = WHEN_ATTR_RE.exec(attrs);
  return m ? m[1]!.replace(/^(["'])([\s\S]*)\1$/, '$2') : undefined;
}

interface Frame {
  colons: number;
  keep: boolean;
  /** For a `:::when`/`:::otherwise` branch: whether one branch of its
   *  chain has been kept so far. */
  chain?: boolean;
  /** The container's name (`when` for a branch). */
  name?: string;
  /** In a review (#1983): the frame's content is kept, marked, whether or
   *  not this version shows it. */
  reviewed?: boolean;
  /** In a review: a box was opened around the fence, to close after it. */
  wrap?: boolean;
  /** For a branch, in a review: the labels of its chain so far and the
   *  axis that colours it. */
  labels?: string[];
  axis?: string;
}

type LineAction = 'keep' | 'drop' | 'code' | 'replace';

interface Line {
  start: number;
  end: number;
  action: LineAction;
  /** In a review: content this version leaves out, kept marked. */
  hidden?: boolean;
  /** In a review: lines put in before it, after it, or in its place. */
  before?: string;
  after?: string;
  replace?: string;
}

/** The containers a review may put a box around (#1983); inside the
 *  others (an exercise, a composed page, a comic page…) a review keeps
 *  the active version's text only, as their models read their children. */
const REVIEW_WRAPS = new Set(['callout', 'paragraphs', 'columns']);
const REVIEW_INSIDE = new Set(['when', 'callout', 'paragraphs', 'columns']);

/**
 * Apply the conditions and variables to a text. Returns undefined when it
 * holds none of their marks, so a book without them reads as before.
 */
export function applyConditions(markdown: string, ctx: ConditionContext): ConditionResult | undefined {
  if (!MARKERS_RE.test(markdown)) return undefined;
  const readAttrs = ctx.whenAttributes ?? 'key' in ctx;
  const issues: ConditionIssue[] = [];
  const test = (expr: ConditionExpr, text: string, start: number, end: number): boolean => {
    const ok = evaluateCondition(expr, ctx, (p) => issues.push({ ...p, text, sourceStart: start, sourceEnd: end }));
    neverShown(expr, text, start, end);
    return ok;
  };
  const neverShown = (expr: ConditionExpr, text: string, start: number, end: number): void => {
    const variants = Object.values(ctx.variants ?? {});
    if (variants.length === 0) return;
    const axes = conditionAxes(expr, ctx);
    if (axes.has('output') || axes.has('locale')) return;
    const shown = variants.some((v) => evaluateCondition(expr, { axes: ctx.axes, values: { ...ctx.values, ...v } }));
    if (!shown) issues.push({ problem: 'neverShown', text, sourceStart: start, sourceEnd: end });
  };

  // Pass 1: what each line is.
  const lines: Line[] = [];
  const stack: Frame[] = [];
  /** The branch chain a `:::otherwise` may continue, by stack depth. */
  let lastChain: { depth: number; satisfied: boolean; labels: string[]; axis?: string } | undefined;
  /** A heading whose section is left out. */
  let skipSection: { level: number; depth: number; reviewed?: boolean } | undefined;
  let code: { char: string; length: number } | undefined;
  const visible = (): boolean => stack.every((f) => f.keep) && skipSection === undefined;
  // A review (#1983) keeps what this version leaves out when a box marks
  // it, and the sections it boxes are closed where they end.
  const review = ctx.review === true;
  const reviewAxes = ctx.axes as Record<string, ConditionAxisConfig>;
  const kept = (): boolean => (review ? stack.every((f) => f.keep || f.reviewed) && (skipSection === undefined || skipSection.reviewed === true) : visible());
  const canWrap = (): boolean => review && stack.every((f) => f.name === undefined || REVIEW_INSIDE.has(f.name));
  const sections: Array<{ level: number; depth: number }> = [];
  const box = (expr: ConditionExpr, label: string, shown: boolean, colons = 3, axis = reviewAxisOf(expr, ctx)): string =>
    `${':'.repeat(colons)}callout{type="${reviewStyleId(axis, shown)}" title=${quoteAttr(label)}}`;
  const closeSections = (keep: (s: { level: number; depth: number }) => boolean): string | undefined => {
    let n = 0;
    while (sections.length > 0 && !keep(sections[sections.length - 1]!)) {
      sections.pop();
      n++;
    }
    return n > 0 ? Array(n).fill(':::').join('\n') : undefined;
  };
  let at = 0;
  while (at <= markdown.length) {
    const nl = markdown.indexOf('\n', at);
    const end = nl < 0 ? markdown.length : nl;
    const raw = markdown.slice(at, end);
    const trimmed = raw.trim();
    const push = (action: LineAction, extra?: Omit<Line, 'start' | 'end' | 'action'>): void => {
      const line: Line = { start: at, end, action, ...extra };
      if (review && action !== 'drop' && !visible()) line.hidden = true;
      lines.push(line);
    };
    if (code) {
      const close = CODE_OPEN_RE.exec(raw);
      if (close && close[1]![0] === code.char && close[1]!.length >= code.length && raw.trim() === close[1]) code = undefined;
      push(kept() ? 'code' : 'drop');
    } else if (CODE_OPEN_RE.test(raw)) {
      const m = CODE_OPEN_RE.exec(raw)!;
      code = { char: m[1]![0]!, length: m[1]!.length };
      push(kept() ? 'code' : 'drop');
    } else {
      const lineStart = at + raw.indexOf(trimmed);
      const when = WHEN_FENCE_RE.exec(trimmed);
      const close = CLOSE_RE.exec(trimmed);
      const fence = !when && !close ? FENCE_RE.exec(trimmed) : null;
      const heading = !when && !close && !fence ? HEADING_LEVEL_RE.exec(trimmed) : null;
      // A heading at or above the left-out one ends its section.
      if (skipSection && heading && heading[1]!.length <= skipSection.level && stack.length === skipSection.depth) skipSection = undefined;
      const ended = heading && review ? closeSections((s) => s.depth !== stack.length || heading[1]!.length > s.level) : undefined;
      const was = visible();
      const wasKept = kept();
      if (when) {
        const isOtherwise = when[2] === 'otherwise';
        const source = when[3] ?? '';
        const expr = parseCondition(source);
        let keep: boolean;
        let chain: boolean;
        let label = review ? reviewLabel(expr, source, ctx, reviewAxes) : '';
        let axis = review ? reviewAxisOf(expr, ctx) : undefined;
        const labels: string[] = [];
        if (!isOtherwise) {
          keep = visible() ? test(expr, source, lineStart, lineStart + trimmed.length) : false;
          chain = keep;
          labels.push(label);
        } else if (lastChain && lastChain.depth === stack.length) {
          const holds = source.trim() === '' ? true : visible() ? test(expr, source, lineStart, lineStart + trimmed.length) : false;
          keep = !lastChain.satisfied && holds;
          chain = lastChain.satisfied || keep;
          if (review) {
            const before = `not ${lastChain.labels.join(' · ')}`;
            labels.push(...lastChain.labels, label);
            label = source.trim() === '' ? before : `${before} · ${label}`;
          }
          axis = lastChain.axis ?? axis;
        } else {
          issues.push({ problem: 'strayOtherwise', sourceStart: lineStart, sourceEnd: lineStart + trimmed.length });
          keep = false;
          chain = true;
          label = 'otherwise';
        }
        lastChain = undefined;
        const reviewed = canWrap();
        stack.push({ colons: when[1]!.length, keep, chain, name: 'when', reviewed, labels, ...(axis ? { axis } : {}) });
        if (reviewed && wasKept) push('replace', { replace: box(expr, label, keep && was, when[1]!.length, axis) });
        else push('drop');
      } else if (close) {
        const colons = close[1]!.length;
        // A bare `:::` closes the innermost container; four colons or
        // more close the one opened with as many.
        let idx = stack.length - 1;
        if (colons > 3) while (idx >= 0 && stack[idx]!.colons !== colons) idx--;
        const frame = idx >= 0 ? stack[idx] : undefined;
        const isBranch = frame?.chain !== undefined;
        if (review) {
          // The sections boxed inside the container end with it.
          const inner = closeSections((s) => s.depth <= Math.max(idx, 0));
          const outerKept = stack.slice(0, Math.max(idx, 0)).every((f) => f.keep || f.reviewed) && (skipSection === undefined || skipSection.reviewed === true || skipSection.depth > idx);
          const keepLine = isBranch ? frame!.reviewed === true && outerKept : wasKept;
          push(keepLine ? 'keep' : 'drop', { ...(inner ? { before: inner } : {}), ...(keepLine && frame?.wrap ? { after: ':::' } : {}) });
        } else push(isBranch || !was ? 'drop' : 'keep');
        if (frame) {
          stack.length = idx;
          if (skipSection && stack.length < skipSection.depth) skipSection = undefined;
          lastChain = isBranch ? { depth: stack.length, satisfied: frame.chain!, labels: frame.labels ?? [], ...(frame.axis ? { axis: frame.axis } : {}) } : undefined;
        }
      } else if (fence) {
        const source = readAttrs ? whenAttr(fence[3]) : undefined;
        const expr = source !== undefined ? parseCondition(source) : undefined;
        const keep = source === undefined || !was ? true : test(expr!, source, lineStart, lineStart + trimmed.length);
        const oneLine = ONE_LINE.has(fence[2]!);
        // A review boxes a container a condition keeps (#1983).
        const wrap = expr !== undefined && !oneLine && wasKept && REVIEW_WRAPS.has(fence[2]!) && canWrap();
        if (!oneLine) stack.push({ colons: fence[1]!.length, keep, name: fence[2]!, ...(wrap ? { reviewed: true, wrap: true } : {}) });
        if (wrap) push('keep', { before: box(expr!, reviewLabel(expr!, source!, ctx, reviewAxes), keep && was) });
        else push(review && !oneLine ? (wasKept && keep ? 'keep' : 'drop') : was && keep ? 'keep' : 'drop');
        lastChain = undefined;
      } else {
        let keep = true;
        const leaf = LEAF_RE.exec(trimmed);
        const head = HEADING_RE.exec(trimmed);
        const source = readAttrs ? whenAttr(leaf?.[1] ?? head?.[2]) : undefined;
        const wrap = source !== undefined && was && canWrap();
        if (source !== undefined && was) {
          keep = test(parseCondition(source), source, lineStart, lineStart + trimmed.length);
          if (!keep && head) skipSection = { level: head[1]!.length, depth: stack.length, ...(wrap ? { reviewed: true } : {}) };
        }
        if (wrap) {
          // A review boxes the line, or the heading's whole section (#1983).
          const expr = parseCondition(source);
          const open = box(expr, reviewLabel(expr, source, ctx, reviewAxes), keep);
          if (head) sections.push({ level: head[1]!.length, depth: stack.length });
          push('keep', { before: ended ? `${ended}\n${open}` : open, ...(head ? {} : { after: ':::' }) });
        } else if (review) push(wasKept && (keep || !was) ? 'keep' : 'drop', ended ? { before: ended } : undefined);
        else push(was && keep ? 'keep' : 'drop');
        if (trimmed !== '') lastChain = undefined;
      }
    }
    if (nl < 0) break;
    at = nl + 1;
  }

  // Pass 2: the text, with each run of kept lines read for inline marks.
  const out = new Emitter(markdown.length).bind(markdown);
  const excluded: Array<{ start: number; end: number }> = [];
  const variablesUsed = new Set<string>();
  const inline = new InlineReader(markdown, ctx, issues, variablesUsed, test, excluded);
  let i = 0;
  while (i < lines.length) {
    const l = lines[i]!;
    const newline = l.end < markdown.length;
    if (l.before !== undefined) out.insert(`${l.before}\n`, l.start);
    if (l.action === 'replace') {
      out.insert(l.replace!, l.start);
      if (newline) out.copy(l.end, l.end + 1);
      i++;
      continue;
    }
    if (l.action === 'drop') {
      if (l.end > l.start) {
        excluded.push({ start: l.start, end: l.end });
        out.skip(l.start, l.end);
      }
      if (newline) out.copy(l.end, l.end + 1);
      i++;
      continue;
    }
    if (l.action === 'code') {
      out.copy(l.start, newline ? l.end + 1 : l.end);
      i++;
      continue;
    }
    let j = i;
    const joins = (a: Line, b: Line): boolean => b.action === 'keep' && b.before === undefined && a.after === undefined && a.hidden === b.hidden;
    while (j + 1 < lines.length && joins(lines[j]!, lines[j + 1]!)) j++;
    const last = lines[j]!;
    inline.read(out, l.start, last.end, l.hidden === true);
    if (last.after !== undefined) out.insert(`\n${last.after}`, last.end);
    if (last.end < markdown.length) out.copy(last.end, last.end + 1);
    i = j + 1;
  }
  // The boxed sections still open at the end of the text.
  if (sections.length > 0) out.insert(`${markdown.endsWith('\n') ? '' : '\n'}${sections.map(() => ':::').join('\n')}\n`, markdown.length);
  // Merge the left-out ranges that touch.
  const merged: Array<{ start: number; end: number }> = [];
  for (const r of excluded.sort((a, b) => a.start - b.start)) {
    const prev = merged[merged.length - 1];
    if (prev && r.start <= prev.end + 1) prev.end = Math.max(prev.end, r.end);
    else merged.push({ ...r });
  }
  return { text: out.text, toOriginal: out.toOriginal(), excluded: merged, issues, variablesUsed };
}

/** Reads `:when[…]{…}` and `:var{…}` in a run of kept lines. */
class InlineReader {
  constructor(
    private readonly src: string,
    private readonly ctx: ConditionContext,
    private readonly issues: ConditionIssue[],
    private readonly used: Set<string>,
    private readonly test: (expr: ConditionExpr, text: string, start: number, end: number) => boolean,
    private readonly excluded: Array<{ start: number; end: number }>,
  ) {}

  read(out: Emitter, start: number, end: number, hidden = false): void {
    out.bind(this.src);
    const src = this.src;
    let copied = start;
    let k = start;
    while (k < end) {
      const c = src[k];
      if (c === '\\') {
        k += 2;
        continue;
      }
      if (c === '`') {
        // Inline code keeps its marks literal.
        let ticks = 1;
        while (src[k + ticks] === '`') ticks++;
        const close = src.indexOf('`'.repeat(ticks), k + ticks);
        k = close < 0 || close >= end ? k + ticks : close + ticks;
        continue;
      }
      if (c === ':' && src[k - 1] !== ':' && src.startsWith(':var{', k)) {
        const close = src.indexOf('}', k + 5);
        const name = close < 0 || close > end ? '' : src.slice(k + 5, close).trim();
        if (name !== '' && !name.includes('\n')) {
          out.copy(copied, k);
          const value = this.ctx.variables[name];
          this.used.add(name);
          if (value === undefined) {
            const problem = this.ctx.variablesWithoutValue?.includes(name) ? 'variableNoValue' : 'variableUndefined';
            this.issues.push({ problem, name, sourceStart: k, sourceEnd: close + 1 });
            out.insert(`[${name}]`, k);
          } else out.insert(value, k);
          k = copied = close + 1;
          continue;
        }
      }
      if (c === ':' && src[k - 1] !== ':' && src.startsWith(':when[', k)) {
        const textEnd = closingBracket(src, k + 6, end);
        if (textEnd >= 0 && src[textEnd + 1] === '{') {
          const attrsEnd = src.indexOf('}', textEnd + 2);
          if (attrsEnd >= 0 && attrsEnd < end) {
            const source = src.slice(textEnd + 2, attrsEnd);
            out.copy(copied, k);
            const expr = parseCondition(source);
            const holds = this.test(expr, source, k, attrsEnd + 1);
            if (this.ctx.review) {
              // A review keeps the phrase, labelled and marked (#1983).
              const axis = reviewAxisOf(expr, this.ctx);
              const shown = holds && !hidden;
              const label = reviewLabel(expr, source, this.ctx, this.ctx.axes as Record<string, ConditionAxisConfig>);
              out.insert(`:chip[${chipText(label)}]{style="${reviewLabelStyleId(axis, shown)}"}\u00a0:mark[`, k);
              this.read(out, k + 6, textEnd, !shown);
              out.insert(`]{style="${reviewStyleId(axis, shown)}"}`, textEnd);
            } else if (holds) this.read(out, k + 6, textEnd);
            else this.excluded.push({ start: k, end: attrsEnd + 1 });
            out.bind(src);
            k = copied = attrsEnd + 1;
            continue;
          }
        }
      }
      k++;
    }
    out.copy(copied, end);
  }
}

/** The `]` that closes a bracket opened just before `from`, or -1. A
 *  blank line ends the search. */
function closingBracket(src: string, from: number, end: number): number {
  let depth = 0;
  for (let k = from; k < end; k++) {
    const c = src[k];
    if (c === '\\') {
      k++;
      continue;
    }
    if (c === '\n' && src[k + 1] === '\n') return -1;
    if (c === '[') depth++;
    else if (c === ']') {
      if (depth === 0) return k;
      depth--;
    }
  }
  return -1;
}
