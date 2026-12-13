/**
 * A formula's MathML as structure elements of the MathML namespace (PDF
 * 2.0, ISO 32000-2 §14.8.6; PDF/UA-2 with `formulaMathML: 'structure'`,
 * #1976): the `Formula` keeps the painted content and its `/Alt`, and
 * holds a `math` element whose tree is the formula's presentation MathML
 * (`mrow`, `mfrac`, `msup`, `mi`, `mo`, `mn`, …). The elements own no
 * content: a token's text (`mi`, `mo`, `mn`, `mtext`, `ms`) is its
 * `/ActualText`, and the MathML attributes (`display`, `mathvariant`, …)
 * go in an attribute dictionary owned by the namespace (`/O /NSO`).
 *
 * `semantics` is read as the presentation it wraps; its `annotation`
 * (the TeX, already the formula's `/Alt`) is left out.
 */

import { PDFHexString, PDFName, type PDFContext, type PDFObject, type PDFRef } from 'pdf-lib';

/** One MathML element read from the markup. */
export interface MathNode {
  name: string;
  attrs: Array<[string, string]>;
  kids: MathNode[];
  /** The text of a token element. */
  text: string;
}

const TOKENS = new Set(['mi', 'mn', 'mo', 'mtext', 'ms']);
const DROPPED = new Set(['annotation', 'annotation-xml']);

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' };

function unescape(s: string): string {
  return s.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (m, e: string) => {
    if (e[0] === '#') {
      const code = e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : m;
    }
    return ENTITIES[e.toLowerCase()] ?? m;
  });
}

/** The element tree of a MathML string (the well-formed markup the
 *  maths engine writes), or undefined when it holds no `math` element. */
export function parseMathML(xml: string): MathNode | undefined {
  const root: MathNode = { name: '#root', attrs: [], kids: [], text: '' };
  const stack: MathNode[] = [root];
  const re = /<(\/?)([A-Za-z][\w:.-]*)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>|<!--[\s\S]*?-->|<\?[\s\S]*?\?>|([^<]+)/g;
  for (let m = re.exec(xml); m; m = re.exec(xml)) {
    const top = stack[stack.length - 1]!;
    if (m[5] !== undefined) {
      top.text += unescape(m[5]);
      continue;
    }
    if (!m[2]) continue;
    const name = m[2].replace(/^m:/, '');
    if (m[1]) {
      if (stack.length > 1 && top.name === name) stack.pop();
      continue;
    }
    const attrs: Array<[string, string]> = [];
    for (const a of (m[3] ?? '').matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) {
      if (a[1] === 'xmlns' || a[1]!.startsWith('xmlns:')) continue;
      attrs.push([a[1]!, unescape(a[2] ?? a[3] ?? '')]);
    }
    const node: MathNode = { name, attrs, kids: [], text: '' };
    top.kids.push(node);
    if (!m[4]) stack.push(node);
  }
  return root.kids.find((k) => k.name === 'math');
}

/** `node` as written: `semantics` unwrapped, annotations dropped. */
function presentation(node: MathNode): MathNode[] {
  if (DROPPED.has(node.name)) return [];
  if (node.name === 'semantics') return node.kids.filter((k) => !DROPPED.has(k.name)).slice(0, 1).flatMap(presentation);
  return [node];
}

/** Write the MathML of a formula as structure elements under `parent`
 *  (the `Formula`), in the namespace `ns`. Returns the `math` element, or
 *  undefined when the markup holds none. */
export function writeMathMLElems(ctx: PDFContext, xml: string, parent: PDFRef, ns: PDFRef): PDFRef | undefined {
  const math = parseMathML(xml);
  if (!math) return undefined;
  const write = (node: MathNode, up: PDFRef): PDFRef => {
    const ref = ctx.nextRef();
    const kids = node.kids.flatMap(presentation).map((k) => write(k, ref));
    const dict: Record<string, PDFObject> = {
      Type: PDFName.of('StructElem'),
      S: PDFName.of(node.name),
      P: up,
      NS: ns,
    };
    if (kids.length > 0) dict.K = ctx.obj(kids);
    if (TOKENS.has(node.name)) dict.ActualText = PDFHexString.fromText(node.text);
    // `alttext` repeats the TeX, the formula's /Alt.
    const attrs = node.attrs.filter(([k]) => k !== 'alttext');
    if (attrs.length > 0) {
      const a: Record<string, PDFObject> = { O: PDFName.of('NSO'), NS: ns };
      for (const [k, v] of attrs) a[k] = PDFHexString.fromText(v);
      dict.A = ctx.obj(a);
    }
    ctx.assign(ref, ctx.obj(dict));
    return ref;
  };
  return write(math, parent);
}
