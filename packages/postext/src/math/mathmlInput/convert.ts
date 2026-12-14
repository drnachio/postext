// MathML input (#2105): presentation MathML written as the TeX MathJax
// reads. Tokens map their characters (Greek letters, operators, Unicode
// alphanumerics) to commands; layout elements map to scripts, fractions,
// radicals, accents and limits; a row whose ends are fences round a tall
// middle becomes `\left…\right`. An element it does not know is read as
// its content and noted; Content MathML is noted and printed in red.

import { localName, type XmlElement } from '../../word/xml.js';
import { attrOf, collapseSpace, elementsOf, tokenText } from './tree.js';
import {
  CHAR_TEX, EXTENSIBLE_ARROWS, FUNCTIONS, INVISIBLE, LIMIT_BASES, OPEN_FENCES, OVER_ACCENTS, UNDER_ACCENTS,
  MATRIX_ENVS, alphanumeric, withVariant,
} from './symbols.js';
import { colorArg, delimiter, grp, isAtom, isGroup, join, lengthEm, spaceTex, textArg } from './tex.js';
import { tableTex, multiscriptsTex } from './tables.js';

/** What a conversion found worth a warning. */
export interface ConvertNote {
  /** `contentOnly`: Content MathML with no presentation form; `element`:
   *  an element the converter does not know, read as its content. */
  problem: 'contentOnly' | 'element';
  name: string;
}

/** The state of one formula's conversion. */
export interface Ctx {
  notes: ConvertNote[];
  /** `mathvariant` inherited from an `mstyle`. */
  variant?: string;
  /** The formula is displayed and this table is all of it: a table with
   *  labelled rows becomes `align`. */
  topTable?: XmlElement;
}

const CONTENT = new Set([
  'apply', 'ci', 'cn', 'csymbol', 'cs', 'bind', 'bvar', 'cerror', 'cbytes', 'share', 'lambda', 'piecewise', 'piece',
  'otherwise', 'condition', 'domainofapplication', 'lowlimit', 'uplimit', 'degree', 'logbase', 'interval', 'set', 'list',
  'vector', 'matrix', 'matrixrow', 'declare', 'reln', 'fn',
]);

/** Elements read as their content: rows and the ones whose drawing adds
 *  nothing TeX needs. */
const ROWS = new Set(['math', 'mrow', 'mpadded', 'merror', 'mtd']);

/** Elementary maths (stacked sums, long division): read as a row of their
 *  content, which loses their layout, so each is noted. */
const FLATTENED = new Set(['mstack', 'mlongdiv', 'msgroup', 'msrow', 'mscarries', 'mscarry', 'msline']);

const LARGE_CHARS = new Set(['∑', '∏', '∐', '∫', '∬', '∭', '∮', '⋃', '⋂', '⋁', '⋀', '⨁', '⨂', '⨀']);

/** The TeX of one element. */
export function convert(el: XmlElement, ctx: Ctx): string {
  const tex = convertBare(el, ctx);
  const color = attrOf(el, 'mathcolor') ?? attrOf(el, 'color');
  const arg = color ? colorArg(color) : undefined;
  return arg && tex ? `\\textcolor${arg}{${tex}}` : tex;
}

function convertBare(el: XmlElement, ctx: Ctx): string {
  const name = localName(el.name);
  if (ROWS.has(name)) return row(elementsOf(el), ctx);
  if (FLATTENED.has(name)) {
    ctx.notes.push({ problem: 'element', name });
    return name === 'msline' ? '' : row(elementsOf(el), ctx);
  }
  switch (name) {
    case 'mi': return identifier(el, ctx);
    case 'mn': return number(el, ctx);
    case 'mo': return operator(el);
    case 'mtext': return text(el);
    case 'ms': return `\\text{${textArg(`${attrOf(el, 'lquote') ?? '"'}${rawText(el)}${attrOf(el, 'rquote') ?? '"'}`)}}`;
    case 'mspace': return mspace(el);
    case 'mglyph':
      // A picture standing for a character: there is nothing to set.
      ctx.notes.push({ problem: 'element', name });
      return '';
    case 'none': case 'mprescripts': case 'annotation': case 'annotation-xml': case 'maligngroup': case 'malignmark': return '';
    case 'msub': return scripts(el, ctx, 1, 0);
    case 'msup': return scripts(el, ctx, 0, 1);
    case 'msubsup': return scripts(el, ctx, 1, 2);
    case 'munder': return underOver(el, ctx, 1, 0);
    case 'mover': return underOver(el, ctx, 0, 1);
    case 'munderover': return underOver(el, ctx, 1, 2);
    case 'mfrac': return fraction(el, ctx);
    case 'msqrt': return `\\sqrt{${row(elementsOf(el), ctx)}}`;
    case 'mroot': {
      const [base, index] = elementsOf(el);
      const i = index ? convert(index, ctx) : '';
      return `\\sqrt${i ? `[${i.includes(']') ? `{${i}}` : i}]` : ''}{${base ? convert(base, ctx) : ''}}`;
    }
    case 'mstyle': return style(el, ctx);
    case 'mphantom': return `\\phantom{${row(elementsOf(el), ctx)}}`;
    case 'menclose': return enclose(el, ctx);
    case 'mfenced': return fenced(el, ctx);
    case 'mtable': return tableTex(el, ctx, convert, row);
    case 'mmultiscripts': return multiscriptsTex(el, ctx, convert);
    case 'maction': {
      const kids = elementsOf(el);
      const pick = Math.max(1, parseInt(attrOf(el, 'selection') ?? '1', 10) || 1);
      const shown = kids[pick - 1] ?? kids[0];
      return shown ? convert(shown, ctx) : '';
    }
    case 'semantics': return semantics(el, ctx);
    default:
      if (CONTENT.has(name)) {
        ctx.notes.push({ problem: 'contentOnly', name });
        return `\\textcolor{red}{\\text{${textArg(name)}}}`;
      }
      ctx.notes.push({ problem: 'element', name });
      return row(elementsOf(el), ctx);
  }
}

/** The text of an element as written, spaces trimmed. */
function rawText(el: XmlElement): string {
  let out = '';
  for (const c of el.children) out += typeof c === 'string' ? c : rawText(c);
  return collapseSpace(out);
}

/** Each character of a token as TeX. */
function chars(t: string): string {
  const parts: string[] = [];
  for (const ch of t) {
    if (INVISIBLE.has(ch)) continue;
    const alnum = alphanumeric(ch);
    if (alnum) parts.push(withVariant(alnum.variant, alnum.letter));
    else parts.push(CHAR_TEX[ch] ?? ch);
  }
  return join(parts);
}

function identifier(el: XmlElement, ctx: Ctx): string {
  const t = tokenText(el);
  if (!t) return '';
  const variant = attrOf(el, 'mathvariant') ?? ctx.variant;
  if (FUNCTIONS.has(t)) return variant === 'bold' ? `\\boldsymbol{\\${t}}` : `\\${t}`;
  const cps = [...t];
  if (cps.length === 1) {
    const ch = cps[0]!;
    const alnum = alphanumeric(ch);
    if (alnum) return withVariant(alnum.variant, alnum.letter);
    const body = CHAR_TEX[ch] ?? ch;
    // Upright is a Greek capital's and a symbol's default.
    if (variant === 'normal' && !/^[A-Za-z]$/.test(body)) return body;
    if (variant === 'italic') return body;
    return withVariant(variant, body);
  }
  // Several letters: a name, upright unless said otherwise.
  if (/^[A-Za-z][A-Za-z0-9]*$/.test(t)) return withVariant(variant ?? 'normal', t);
  return withVariant(variant, chars(t));
}

function number(el: XmlElement, ctx: Ctx): string {
  const t = tokenText(el);
  const variant = attrOf(el, 'mathvariant') ?? ctx.variant;
  // One number: a comma in it separates digits (0,5 or 1,000), and TeX
  // spaces a bare comma as punctuation.
  const body = chars(t).replace(/,(?=\d)/g, '{,}');
  return variant && variant !== 'normal' ? withVariant(variant, body) : body;
}

function operator(el: XmlElement): string {
  const t = tokenText(el);
  if (!t) return '';
  if (FUNCTIONS.has(t)) return `\\${t}`;
  if (t === 'mod') return '\\bmod';
  if (/^[A-Za-z]{2,}$/.test(t)) return `\\operatorname{${t}}`;
  return chars(t);
}

function text(el: XmlElement): string {
  let raw = '';
  for (const c of el.children) raw += typeof c === 'string' ? c : rawText(c);
  const t = collapseSpace(raw);
  if (t === '') return raw.length > 0 ? '\\ ' : '';
  if (/^[\s\u00a0\u2000-\u200a\u205f]+$/.test(t)) return '\\ ';
  // MathML trims a token's spaces, but the words of an `mtext` are set
  // apart from the formula round them by the space typed there ("if ").
  const lead = /^\s/.test(raw) ? ' ' : '';
  const trail = /\s$/.test(raw) ? ' ' : '';
  return `\\text{${lead}${textArg(t)}${trail}}`;
}

function mspace(el: XmlElement): string {
  if (attrOf(el, 'linebreak') === 'newline') return '';
  const em = lengthEm(attrOf(el, 'width'));
  if (em !== undefined) return spaceTex(em);
  const w = attrOf(el, 'width');
  return w ? `\\hspace{${w.trim()}}` : '';
}

/** A row: its pieces in order, fences round a tall middle stretched, a
 *  table between matched fences a matrix, `{` before a table `cases`, `(`
 *  round a fraction without a bar a binomial. */
export function row(kids: readonly XmlElement[], ctx: Ctx): string {
  const items = kids.filter((k) => !isInvisible(k));
  if (items.length >= 2) {
    const first = items[0]!;
    const last = items[items.length - 1]!;
    const open = fenceChar(first);
    const close = fenceChar(last);
    if (open !== undefined && OPEN_FENCES[open] !== undefined) {
      const middle = items.slice(1, close !== undefined && closes(open, close) ? -1 : undefined);
      const closed = close !== undefined && closes(open, close) && items.length >= 2;
      const only = middle.length === 1 ? middle[0]! : undefined;
      if (closed && only && localName(only.name) === 'mtable') {
        const env = MATRIX_ENVS[open + close!];
        if (env) return tableTex(only, ctx, convert, row, env);
      }
      if (!closed && open === '{' && only && localName(only.name) === 'mtable') return tableTex(only, ctx, convert, row, 'cases');
      if (closed && open === '(' && only && localName(only.name) === 'mfrac' && zeroThickness(attrOf(only, 'linethickness'))) {
        const [n, d] = elementsOf(only);
        return `\\binom{${n ? convert(n, ctx) : ''}}{${d ? convert(d, ctx) : ''}}`;
      }
      if (closed && middle.length > 0 && stretches(first, last, middle)) {
        return `\\left${delimiter(open)} ${join(middle.map((k) => convert(k, ctx)))} \\right${delimiter(close!)}`;
      }
    }
  }
  return join(items.map((k) => convert(k, ctx)));
}

function isInvisible(el: XmlElement): boolean {
  const n = localName(el.name);
  if (n === 'mo') {
    const t = tokenText(el);
    return t.length > 0 && [...t].every((c) => INVISIBLE.has(c));
  }
  return n === 'annotation' || n === 'annotation-xml';
}

/** The character of an `mo` that holds one, as a fence. */
function fenceChar(el: XmlElement): string | undefined {
  if (localName(el.name) !== 'mo') return undefined;
  const t = tokenText(el);
  return [...t].length === 1 ? t : undefined;
}

function closes(open: string, close: string): boolean {
  return OPEN_FENCES[open] === close || (open === '[' && close === '[') || (open === ']' && close === '[');
}

/** Whether fences stretch: said so on either, or the middle is taller
 *  than a line (a fraction, a table, a large operator with limits). */
function stretches(first: XmlElement, last: XmlElement, middle: readonly XmlElement[]): boolean {
  const s1 = attrOf(first, 'stretchy');
  const s2 = attrOf(last, 'stretchy');
  if (s1 === 'false' || s2 === 'false') return false;
  if (s1 === 'true' || s2 === 'true' || attrOf(first, 'minsize') || attrOf(first, 'maxsize')) return true;
  return middle.some(isTall);
}

function isTall(el: XmlElement): boolean {
  const n = localName(el.name);
  if (n === 'mfrac') return attrOf(el, 'bevelled') !== 'true';
  if (n === 'mtable' || n === 'mroot') return true;
  if (n === 'munderover' || n === 'munder' || n === 'mover' || n === 'msubsup') {
    const base = elementsOf(el)[0];
    return !!base && (isTall(base) || (localName(base.name) === 'mo' && LARGE_CHARS.has(tokenText(base))));
  }
  if (n === 'mo') return LARGE_CHARS.has(tokenText(el));
  if (n === 'msqrt' || n === 'mrow' || n === 'mstyle' || n === 'mpadded' || n === 'msub' || n === 'msup' || n === 'semantics') {
    return elementsOf(el).some(isTall);
  }
  return false;
}

/** `x_{a}^{b}`: `sub`/`sup` the indexes of the scripts among the
 *  children (0 for none). A superscript of primes is written as primes. */
function scripts(el: XmlElement, ctx: Ctx, sub: number, sup: number): string {
  const kids = elementsOf(el);
  const base = kids[0] ? convert(kids[0], ctx) : '';
  let out = base === '' ? '{}' : isAtom(base) ? base : `{${base}}`;
  const supEl = sup ? kids[sup] : undefined;
  const primes = supEl ? primeCount(supEl) : 0;
  if (primes > 0) out += "'".repeat(primes);
  if (sub) out += `_${grp(kids[sub] ? convert(kids[sub]!, ctx) : '')}`;
  if (sup && primes === 0) out += `^${grp(supEl ? convert(supEl, ctx) : '')}`;
  return out;
}

/** How many primes a superscript is, when it is only primes. */
function primeCount(el: XmlElement): number {
  if (localName(el.name) !== 'mo' && localName(el.name) !== 'mi') return 0;
  const t = tokenText(el);
  if (!/^['′″‴]+$/.test(t)) return 0;
  let n = 0;
  for (const c of t) n += c === '″' ? 2 : c === '‴' ? 3 : 1;
  return n;
}

/** `munder`, `mover`, `munderover`: an accent, a brace, words over an
 *  arrow, limits of an operator, or a stacked symbol. */
function underOver(el: XmlElement, ctx: Ctx, under: number, over: number): string {
  const kids = elementsOf(el);
  const baseEl = kids[0];
  const base = baseEl ? convert(baseEl, ctx) : '';
  const u = under && kids[under] ? kids[under]! : undefined;
  const o = over && kids[over] ? kids[over]! : undefined;
  const single = isAtom(base) && !/^\\(?:frac|left)/.test(base) && ([...base].length === 1 || /^\\[A-Za-z]+$/.test(base));
  // Words over (or under) a stretchy arrow.
  if (baseEl && localName(baseEl.name) === 'mo' && EXTENSIBLE_ARROWS[tokenText(baseEl)] && !accentOf(o, OVER_ACCENTS)) {
    const cmd = EXTENSIBLE_ARROWS[tokenText(baseEl)]!;
    return `${cmd}${u ? `[${convert(u, ctx)}]` : ''}{${o ? convert(o, ctx) : ''}}`;
  }
  let out = base;
  let rest = false;
  if (o) {
    const acc = accentOf(o, OVER_ACCENTS);
    if (acc) out = `${single ? acc[0] : acc[1]}{${out}}`;
    else rest = true;
  }
  if (u && !rest) {
    const acc = accentOf(u, null);
    if (acc) out = `${acc}{${out}}`;
    else rest = true;
  }
  if (!rest) return out;
  // Limits: an operator TeX sets them on, a brace, or a named operator.
  const limits = LIMIT_BASES.has(base) || /^\\(?:overbrace|underbrace)\{/.test(out) || /^\\operatorname\{/.test(base);
  const overTex = o && !accentOf(o, OVER_ACCENTS) ? convert(o, ctx) : undefined;
  const underTex = u && !accentOf(u, null) ? convert(u, ctx) : undefined;
  if (limits) {
    let head = out.replace(/^\\operatorname\{/, '\\operatorname*{');
    if (/^\\operatorname\*/.test(head) || LIMIT_BASES.has(base)) head = isAtom(head) ? head : `{${head}}`;
    return `${head}${underTex !== undefined ? `_${grp(underTex)}` : ''}${overTex !== undefined ? `^${grp(overTex)}` : ''}`;
  }
  if (overTex !== undefined) out = `\\overset{${overTex}}{${out}}`;
  if (underTex !== undefined) out = `\\underset{${underTex}}{${out}}`;
  return out;
}

/** The accent an under or over script is: one `mo` (or a row of one)
 *  whose character is an accent. `table` null: the under accents. */
function accentOf(el: XmlElement | undefined, table: typeof OVER_ACCENTS): [string, string] | undefined;
function accentOf(el: XmlElement | undefined, table: null): string | undefined;
function accentOf(el: XmlElement | undefined, table: typeof OVER_ACCENTS | null): [string, string] | string | undefined {
  if (!el) return undefined;
  let tok = el;
  while (localName(tok.name) === 'mrow' && elementsOf(tok).length === 1) tok = elementsOf(tok)[0]!;
  if (localName(tok.name) !== 'mo') return undefined;
  const t = tokenText(tok);
  return table ? table[t] : UNDER_ACCENTS[t];
}

/** Whether a `linethickness` draws no bar (`0`, `0px`, `0em`). */
function zeroThickness(value: string | undefined): boolean {
  if (value === undefined) return false;
  const n = parseFloat(value);
  return n === 0;
}

function fraction(el: XmlElement, ctx: Ctx): string {
  const [nEl, dEl] = elementsOf(el);
  const n = nEl ? convert(nEl, ctx) : '';
  const d = dEl ? convert(dEl, ctx) : '';
  if (attrOf(el, 'bevelled') === 'true') return `${grp(n)}/${grp(d)}`;
  if (zeroThickness(attrOf(el, 'linethickness'))) return `\\genfrac{}{}{0pt}{}{${n}}{${d}}`;
  return `\\frac{${n}}{${d}}`;
}

function style(el: XmlElement, ctx: Ctx): string {
  const variant = attrOf(el, 'mathvariant');
  const inner = row(elementsOf(el), variant ? { ...ctx, variant, notes: ctx.notes } : ctx);
  const display = attrOf(el, 'displaystyle');
  if (display === 'true') return `{\\displaystyle ${inner}}`;
  if (display === 'false') return `{\\textstyle ${inner}}`;
  return inner;
}

function enclose(el: XmlElement, ctx: Ctx): string {
  const inner = row(elementsOf(el), ctx);
  const notation = (attrOf(el, 'notation') ?? 'longdiv').trim().split(/\s+/);
  const has = (n: string): boolean => notation.includes(n);
  if (has('updiagonalstrike') && has('downdiagonalstrike')) return `\\xcancel{${inner}}`;
  if (has('updiagonalstrike')) return `\\cancel{${inner}}`;
  if (has('downdiagonalstrike')) return `\\bcancel{${inner}}`;
  if (has('box') || has('roundedbox')) return `\\boxed{${inner}}`;
  if (has('radical')) return `\\sqrt{${inner}}`;
  if (notation.length === 1 && has('top')) return `\\overline{${inner}}`;
  if (notation.length === 1 && has('bottom')) return `\\underline{${inner}}`;
  return `\\enclose{${notation.join(' ')}}{${inner}}`;
}

/** `mfenced` (MathML 3): its children between fences, separated. */
function fenced(el: XmlElement, ctx: Ctx): string {
  const open = attrOf(el, 'open') ?? '(';
  const close = attrOf(el, 'close') ?? ')';
  const seps = [...(attrOf(el, 'separators') ?? ',').replace(/\s+/g, '')];
  const kids = elementsOf(el);
  const parts: string[] = [];
  kids.forEach((k, i) => {
    if (i > 0 && seps.length > 0) parts.push(CHAR_TEX[seps[Math.min(i - 1, seps.length - 1)]!] ?? seps[Math.min(i - 1, seps.length - 1)]!);
    parts.push(convert(k, ctx));
  });
  const inner = join(parts);
  const only = kids.length === 1 ? kids[0]! : undefined;
  if (only && localName(only.name) === 'mtable' && MATRIX_ENVS[open + close]) return tableTex(only, ctx, convert, row, MATRIX_ENVS[open + close]);
  if (kids.some(isTall)) return `\\left${delimiter(open)} ${inner} \\right${delimiter(close)}`;
  return join([open ? CHAR_TEX[open] ?? open : '', inner, close ? CHAR_TEX[close] ?? close : '']);
}

/** TeX annotation encodings taken as written. */
const TEX_ENCODINGS = new Set(['application/x-tex', 'tex', 'latex', 'application/x-latex', 'text/x-latex', 'text/latex', 'application/tex']);

/** `semantics`: its TeX annotation when it has one, a presentation
 *  annotation when its first child is Content MathML, its first child. */
function semantics(el: XmlElement, ctx: Ctx): string {
  const tex = texAnnotation(el);
  if (tex !== undefined) return tex;
  const kids = elementsOf(el);
  const first = kids[0];
  if (first && CONTENT.has(localName(first.name))) {
    const pres = kids.find((k) => localName(k.name) === 'annotation-xml' && /presentation/i.test(attrOf(k, 'encoding') ?? ''));
    if (pres) return row(elementsOf(pres), ctx);
  }
  return first ? convert(first, ctx) : '';
}

/** The TeX a `semantics` carries as an annotation, trimmed. */
export function texAnnotation(el: XmlElement): string | undefined {
  for (const k of elementsOf(el)) {
    if (localName(k.name) !== 'annotation') continue;
    const enc = (attrOf(k, 'encoding') ?? '').trim().toLowerCase();
    if (!TEX_ENCODINGS.has(enc)) continue;
    let t = '';
    for (const c of k.children) if (typeof c === 'string') t += c;
    t = t.trim();
    // Wikipedia wraps every formula in `{\displaystyle …}`: the style is
    // the formula's place (inline or displayed), not the annotation's.
    const wrapped = /^\{\\displaystyle\s/.exec(t);
    if (wrapped && t.endsWith('}') && isGroup(t)) t = t.slice(wrapped[0].length, -1).trim();
    if (t) return t;
  }
  return undefined;
}
