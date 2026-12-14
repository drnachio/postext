// MathML input (#2105): one `<math>` element as the TeX formula it draws.

import { localName, type XmlElement } from '../../word/xml.js';
import { attrOf, elementsOf, readMathTree } from './tree.js';
import { convert, texAnnotation, type ConvertNote, type Ctx } from './convert.js';


/** A `<math>` element read as TeX ({@link mathMLToTex}). */
export type MathMLToTexResult =
  | {
      ok: true;
      /** The formula's TeX, on one line. */
      tex: string;
      /** `display="block"` (or MathML 1's `mode="display"`). */
      display: boolean;
      /** The element's `id`, written as `\label{…}` into a displayed
       *  formula by the Markdown pass. */
      id?: string;
      /** Content MathML without a presentation form, and elements read as
       *  their content alone. */
      notes: ConvertNote[];
    }
  | { ok: false; reason: string };

/**
 * The TeX of one MathML `<math>` element (#2105): its TeX annotation when it
 * carries one (`<annotation encoding="application/x-tex">`, as MathJax,
 * Pandoc, Wikipedia and LaTeXML write), its presentation markup converted
 * otherwise. Named entities (`&alpha;`, `&InvisibleTimes;`) and prefixed
 * names (`mml:mi`) are read.
 *
 * ```ts
 * mathMLToTex('<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>');
 * // { ok: true, tex: '\\frac{a}{b}', display: false, notes: [] }
 * ```
 */
export function mathMLToTex(xml: string): MathMLToTexResult {
  const read = readMathTree(xml);
  if (!read.ok) return read;
  const root = read.root;
  const display = attrOf(root, 'display') === 'block' || attrOf(root, 'mode') === 'display';
  const ctx: Ctx = { notes: [] };
  const table = display ? wholeTable(root) : undefined;
  if (table) ctx.topTable = table;
  const tex = oneLine(convert(root, ctx));
  const id = attrOf(root, 'id')?.trim();
  const notes = dedupe(ctx.notes);
  return { ok: true, tex, display, ...(id ? { id } : {}), notes };
}

/** The table a formula is whole, through rows of one child and a
 *  `semantics` without TeX. */
function wholeTable(root: XmlElement): XmlElement | undefined {
  let n = root;
  for (;;) {
    const kids = elementsOf(n).filter((k) => !['annotation', 'annotation-xml'].includes(localName(k.name)));
    if (kids.length !== 1) return undefined;
    const k = kids[0]!;
    const name = localName(k.name);
    if (name === 'mtable') return k;
    if (name === 'semantics' && texAnnotation(k) !== undefined) return undefined;
    if (name !== 'mrow' && name !== 'mstyle' && name !== 'mpadded' && name !== 'semantics') return undefined;
    n = k;
  }
}

/** TeX on one line: comments (`%` to the end of a line) dropped, lines
 *  joined by a space. */
export function oneLine(tex: string): string {
  if (!tex.includes('\n') && !tex.includes('%')) return tex.trim();
  return tex
    .split('\n')
    .map((line) => {
      for (let i = 0; i < line.length; i++) {
        if (line[i] === '\\') { i++; continue; }
        if (line[i] === '%') return line.slice(0, i);
      }
      return line;
    })
    .map((l) => l.trim())
    .filter(Boolean)
    .join(' ');
}

function dedupe(notes: ConvertNote[]): ConvertNote[] {
  const seen = new Set<string>();
  return notes.filter((n) => {
    const key = `${n.problem}:${n.name}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}
