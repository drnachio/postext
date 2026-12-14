// MathML input (#2105): tables (matrices, cases, aligned and numbered
// equations) and multiscripts.

import { localName, type XmlElement } from '../../word/xml.js';
import { attrOf, elementsOf, tokenText } from './tree.js';
import { grp, join } from './tex.js';
import type { Ctx } from './convert.js';

type Convert = (el: XmlElement, ctx: Ctx) => string;
type Row = (kids: readonly XmlElement[], ctx: Ctx) => string;

/**
 * An `mtable` as a TeX environment. `env` is set by the fences round it
 * (`pmatrix`, `bmatrix`, `cases`…); without it: `align` when the table is
 * a displayed formula whole and a row carries a label (`mlabeledtr`, an
 * `id`), `aligned` when its columns alternate right and left (an equation
 * system), `matrix` when they are centred, `array` otherwise.
 */
export function tableTex(el: XmlElement, ctx: Ctx, convert: Convert, row: Row, env?: string): string {
  const rows = elementsOf(el).filter((r) => {
    const n = localName(r.name);
    return n === 'mtr' || n === 'mlabeledtr';
  });
  const columns = Math.max(0, ...rows.map((r) => cellsOf(r).length));
  const aligns = columnAligns(attrOf(el, 'columnalign'), columns);
  const top = ctx.topTable === el;
  const labelled = rows.some((r) => localName(r.name) === 'mlabeledtr' || attrOf(r, 'id'));
  const alternating = columns > 1 && aligns.every((a, i) => a === (i % 2 === 0 ? 'r' : 'l'));
  let name = env;
  if (!name) {
    if (top && labelled) name = rows.some((r) => attrOf(r, 'id')) ? 'align' : 'align*';
    else if (alternating) name = 'aligned';
    else if (aligns.every((a) => a === 'c')) name = 'matrix';
    else name = 'array';
  }
  const inner = { ...ctx, topTable: undefined };
  const body = rows.map((r) => {
    const cells = cellsOf(r).map((c) => row(elementsOf(c), inner));
    let line = cells.join(' & ');
    if (name === 'align' || name === 'align*') {
      const id = attrOf(r, 'id');
      if (id) line += ` \\label{${id}}`;
      const label = localName(r.name) === 'mlabeledtr' ? elementsOf(r)[0] : undefined;
      const tag = label ? tokenTextDeep(label).replace(/^\((.*)\)$/, '$1') : '';
      if (tag && !id) line += ` \\tag{${tag}}`;
    }
    return line;
  }).join(' \\\\ ');
  const spec = name === 'array' ? `{${aligns.join('')}}` : '';
  return `\\begin{${name}}${spec} ${body} \\end{${name}}`;
}

/** The cells of a row, without the label of an `mlabeledtr`. */
function cellsOf(r: XmlElement): XmlElement[] {
  const cells = elementsOf(r).filter((c) => localName(c.name) === 'mtd');
  return localName(r.name) === 'mlabeledtr' ? cells.slice(1) : cells;
}

/** The columns' alignment as TeX letters (`l`, `c`, `r`): MathML's list,
 *  its last value repeated. */
function columnAligns(value: string | undefined, columns: number): string[] {
  const listed = (value ?? 'center').trim().split(/\s+/).map((a) => (a === 'left' ? 'l' : a === 'right' ? 'r' : 'c'));
  const out: string[] = [];
  for (let i = 0; i < columns; i++) out.push(listed[Math.min(i, listed.length - 1)] ?? 'c');
  return out;
}

function tokenTextDeep(el: XmlElement): string {
  const kids = elementsOf(el);
  if (kids.length === 0) return tokenText(el);
  return kids.map(tokenTextDeep).join('');
}

/** `mmultiscripts`: scripts after the base, then (past `mprescripts`)
 *  before it, as `{}_{a}^{b}X_{c}^{d}`. */
export function multiscriptsTex(el: XmlElement, ctx: Ctx, convert: Convert): string {
  const kids = elementsOf(el);
  const base = kids[0] ? convert(kids[0], ctx) : '';
  const post: { sub: string[]; sup: string[] } = { sub: [], sup: [] };
  const pre: { sub: string[]; sup: string[] } = { sub: [], sup: [] };
  let side = post;
  let k = 1;
  while (k < kids.length) {
    const c = kids[k]!;
    if (localName(c.name) === 'mprescripts') {
      side = pre;
      k++;
      continue;
    }
    side.sub.push(convert(c, ctx));
    const sup = kids[k + 1];
    if (sup && localName(sup.name) !== 'mprescripts') {
      side.sup.push(convert(sup, ctx));
      k += 2;
    } else k++;
  }
  const scripts = (s: { sub: string[]; sup: string[] }): string => {
    const sub = join(s.sub.filter(Boolean));
    const sup = join(s.sup.filter(Boolean));
    return `${sub ? `_${grp(sub)}` : ''}${sup ? `^${grp(sup)}` : ''}`;
  };
  const before = scripts(pre);
  return `${before ? `{}${before}` : ''}${base ? grp(base) : '{}'}${scripts(post)}`;
}
