// A condition (#1960): what `:::when{…}`, `:when[…]{…}` and `when="…"`
// test. Its terms:
//
//   audience=teacher          the axis has that value
//   region="eu us"            any of those (also `region=eu,us`)
//   region!=us                none of those
//   teacher                   a value some declared axis takes (or an
//                             output: pdf, canvas, html, epub, print, screen)
//   not …  ! …                the opposite
//   … and …  (side by side)   both
//   … or …                    either
//   ( … )                     grouping

/** A parsed condition. */
export type ConditionExpr =
  | { kind: 'test'; axis?: string; values: string[]; negate: boolean; text: string }
  | { kind: 'not'; expr: ConditionExpr }
  | { kind: 'and'; parts: ConditionExpr[] }
  | { kind: 'or'; parts: ConditionExpr[] }
  | { kind: 'true' };

/** What a condition is tested against. */
export interface ConditionScope {
  /** The value of each axis in this build. */
  values: Record<string, string>;
  /** The declared axes and their values. */
  axes: Record<string, { values: string[] }>;
}

/** A term a condition names that no axis declares. */
export interface ConditionProblem {
  problem: 'unknownAxis' | 'unknownValue';
  axis?: string;
  value?: string;
}

/** The values of the built-in `output` axis a condition may name. */
export const OUTPUT_VALUES = ['pdf', 'canvas', 'html', 'epub', 'print', 'screen'] as const;
const BUILT_IN = new Set(['output', 'locale']);

type Token = { t: '(' | ')' | 'not' | 'and' | 'or' } | { t: 'term'; text: string };

const SPACE = /\s/;
/** Characters that end a bare word: space, parentheses, `=` and `!`. */
const isStop = (c: string): boolean => SPACE.test(c) || c === '(' || c === ')' || c === '=' || c === '!';

/** A quoted run (`"a b"`, unclosed runs to the end) or a bare value, from `at`. */
function readValue(source: string, at: number): number {
  const q = source[at];
  if (q === '"' || q === "'") {
    const close = source.indexOf(q, at + 1);
    return close === -1 ? source.length : close + 1;
  }
  let i = at;
  while (i < source.length && !SPACE.test(source[i]!) && source[i] !== '(' && source[i] !== ')') i++;
  return i;
}

function skipSpace(source: string, at: number): number {
  while (at < source.length && SPACE.test(source[at]!)) at++;
  return at;
}

/** A hand-written scanner (no backtracking regex over the condition). */
function tokens(source: string): Token[] {
  const out: Token[] = [];
  let at = skipSpace(source, 0);
  while (at < source.length) {
    const c = source[at]!;
    if (c === '(' || c === ')') {
      out.push({ t: c });
      at = skipSpace(source, at + 1);
      continue;
    }
    if (c === '!' && source[at + 1] !== '=') {
      out.push({ t: 'not' });
      at = skipSpace(source, at + 1);
      continue;
    }
    // `axis=value` / `axis != value`: a bare name followed by an operator.
    let nameEnd = at;
    while (nameEnd < source.length && !isStop(source[nameEnd]!) && source[nameEnd] !== '"' && source[nameEnd] !== "'") nameEnd++;
    const opAt = skipSpace(source, nameEnd);
    const op = source.startsWith('!=', opAt) ? '!=' : source[opAt] === '=' ? '=' : '';
    if (nameEnd > at && op) {
      const valueAt = skipSpace(source, opAt + op.length);
      const valueEnd = readValue(source, valueAt);
      out.push({ t: 'term', text: `${source.slice(at, nameEnd)}${op}${source.slice(valueAt, valueEnd)}` });
      at = skipSpace(source, valueEnd);
      continue;
    }
    const end = Math.max(readValue(source, at), at + 1);
    const word = source.slice(at, end);
    const lower = word.toLowerCase();
    if (lower === 'not' || lower === 'and' || lower === 'or') out.push({ t: lower });
    else out.push({ t: 'term', text: word });
    at = skipSpace(source, end);
  }
  return out;
}

const unquote = (s: string): string => (/^(["'])[\s\S]*\1$/.test(s) ? s.slice(1, -1) : s);
const splitValues = (s: string): string[] => unquote(s).split(/[\s,|]+/).filter((v) => v !== '');

function term(text: string): ConditionExpr {
  const m = /^([^=!]+)(!=|=)([\s\S]*)$/.exec(text);
  if (!m) return { kind: 'test', values: splitValues(text), negate: false, text };
  return { kind: 'test', axis: m[1]!.trim(), values: splitValues(m[3]!), negate: m[2] === '!=', text };
}

/**
 * Parse a condition. An empty one is always true; a malformed one (an
 * unclosed parenthesis) is read as far as it goes.
 */
const MAX_DEPTH = 64;

export function parseCondition(source: string): ConditionExpr {
  const list = tokens(source.trim());
  if (list.length === 0) return { kind: 'true' };
  let i = 0;
  const peek = (): Token | undefined => list[i];
  const or = (): ConditionExpr => {
    const parts = [and()];
    while (peek()?.t === 'or') {
      i++;
      parts.push(and());
    }
    return parts.length === 1 ? parts[0]! : { kind: 'or', parts };
  };
  const and = (): ConditionExpr => {
    const parts = [unary()];
    for (let p = peek(); p && p.t !== ')' && p.t !== 'or'; p = peek()) {
      if (p.t === 'and') i++;
      parts.push(unary());
    }
    return parts.length === 1 ? parts[0]! : { kind: 'and', parts };
  };
  // Nesting past MAX_DEPTH (parentheses or `not`) reads the rest as true, so
  // a pathological condition cannot exhaust the stack.
  let depth = 0;
  const unary = (): ConditionExpr => {
    let p = list[i++];
    while (p && (p.t === ')' || p.t === 'and' || p.t === 'or')) p = list[i++];
    if (!p) return { kind: 'true' };
    if (p.t === 'term') return term(p.text);
    if (depth >= MAX_DEPTH) {
      i = list.length;
      return { kind: 'true' };
    }
    depth++;
    let inner: ConditionExpr;
    if (p.t === 'not') inner = { kind: 'not', expr: unary() };
    else {
      inner = or();
      if (peek()?.t === ')') i++;
    }
    depth--;
    return inner;
  };
  const out = or();
  return out;
}

function outputMatches(asked: string, actual: string): boolean {
  if (asked === actual) return true;
  if (asked === 'print') return actual === 'pdf' || actual === 'canvas';
  if (asked === 'screen') return actual === 'html' || actual === 'epub';
  return (asked === 'pdf' && actual === 'canvas') || (asked === 'canvas' && actual === 'pdf');
}

function valueMatches(axis: string, asked: string, actual: string | undefined): boolean {
  if (actual === undefined) return false;
  if (axis === 'output') return outputMatches(asked, actual);
  if (axis === 'locale') {
    const a = asked.toLowerCase(), b = actual.toLowerCase();
    return a === b || b.startsWith(`${a}-`);
  }
  return asked === actual;
}

/** The axis a bare value belongs to: the first declared axis that lists
 *  it, else `output` for an output name. */
function axisOfValue(value: string, scope: ConditionScope): string | undefined {
  for (const [name, axis] of Object.entries(scope.axes)) if (axis.values.includes(value)) return name;
  return (OUTPUT_VALUES as readonly string[]).includes(value) ? 'output' : undefined;
}

/** Whether a condition holds in a build; terms no axis declares are
 *  false, and each is passed to `report`. */
export function evaluateCondition(expr: ConditionExpr, scope: ConditionScope, report?: (p: ConditionProblem) => void): boolean {
  switch (expr.kind) {
    case 'true':
      return true;
    case 'not':
      return !evaluateCondition(expr.expr, scope, report);
    case 'and': {
      let all = true;
      for (const p of expr.parts) if (!evaluateCondition(p, scope, report)) all = false;
      return all;
    }
    case 'or': {
      let any = false;
      for (const p of expr.parts) if (evaluateCondition(p, scope, report)) any = true;
      return any;
    }
    case 'test': {
      let hit = false;
      for (const value of expr.values) {
        const axis = expr.axis ?? axisOfValue(value, scope);
        if (axis === undefined) {
          report?.({ problem: 'unknownValue', value });
          continue;
        }
        if (!BUILT_IN.has(axis)) {
          const declared = scope.axes[axis];
          if (!declared) {
            report?.({ problem: 'unknownAxis', axis });
            continue;
          }
          if (!declared.values.includes(value)) report?.({ problem: 'unknownValue', axis, value });
        } else if (axis === 'output' && !(OUTPUT_VALUES as readonly string[]).includes(value)) {
          report?.({ problem: 'unknownValue', axis, value });
        }
        if (valueMatches(axis, value, scope.values[axis])) hit = true;
      }
      // An axis no build declares is false either way.
      if (expr.axis !== undefined && !BUILT_IN.has(expr.axis) && !scope.axes[expr.axis]) return false;
      return expr.negate ? !hit : hit;
    }
  }
}

/** The axes a condition names (a bare value counts for the axis that
 *  declares it). */
export function conditionAxes(expr: ConditionExpr, scope: ConditionScope): Set<string> {
  const out = new Set<string>();
  const walk = (e: ConditionExpr): void => {
    if (e.kind === 'not') walk(e.expr);
    else if (e.kind === 'and' || e.kind === 'or') e.parts.forEach(walk);
    else if (e.kind === 'test') {
      if (e.axis) out.add(e.axis);
      else for (const v of e.values) {
        const a = axisOfValue(v, scope);
        if (a) out.add(a);
      }
    }
  };
  walk(expr);
  return out;
}
