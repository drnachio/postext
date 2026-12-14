// MathML input (#2105): a `<math>` element read into a tree, strictly — a
// tag closed out of order or never closed makes it unreadable, so the
// Markdown keeps it as text and the warnings name it.

import { decodeEntities, localName, scanXmlMarkup, type XmlElement } from '../../word/xml.js';
import { decodeMathEntities } from './symbols.js';

/** The tree of one `<math>` element, or why it could not be read. */
export type MathTreeResult = { ok: true; root: XmlElement } | { ok: false; reason: string };

/** Read `xml`, one `<math>` element and its content. Element names keep
 *  their prefix (`mml:mi`); readers compare local names. */
export function readMathTree(xml: string): MathTreeResult {
  const source = decodeMathEntities(xml);
  const root: XmlElement = { name: '#document', attrs: {}, children: [] };
  const stack: XmlElement[] = [root];
  let last = 0;
  let error: string | undefined;
  const top = (): XmlElement => stack[stack.length - 1]!;
  const text = (s: string): void => {
    if (s) top().children.push(decodeEntities(s));
  };
  scanXmlMarkup(source, (m) => {
    if (error) return;
    text(source.slice(last, m.start));
    last = m.end;
    if (m.cdata !== undefined) top().children.push(m.cdata);
    else if (m.close !== undefined) {
      if (stack.length < 2 || top().name !== m.close) {
        error = `</${m.close}> closes ${stack.length < 2 ? 'nothing' : `<${top().name}>`}`;
        return;
      }
      stack.pop();
    } else if (m.open !== undefined) {
      const attrs: Record<string, string> = {};
      // Each name is read once, with or without a value, so the scan is
      // linear: a name that had to be followed by `=` was retried from
      // every character of a long run without one.
      const ar = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'))?/g;
      let a: RegExpExecArray | null;
      while ((a = ar.exec(m.attrs ?? ''))) if (a[2] !== undefined || a[3] !== undefined) attrs[a[1]!] = decodeEntities(a[2] ?? a[3] ?? '');
      const el: XmlElement = { name: m.open, attrs, children: [] };
      top().children.push(el);
      if (!m.selfClose) stack.push(el);
    }
  });
  if (error) return { ok: false, reason: error };
  if (stack.length > 1) return { ok: false, reason: `<${top().name}> is never closed` };
  const math = root.children.find((c): c is XmlElement => typeof c !== 'string');
  if (!math || localName(math.name) !== 'math') return { ok: false, reason: 'no <math> element' };
  return { ok: true, root: math };
}

/** An attribute by its local name (`display`, `mml:display`). */
export function attrOf(el: XmlElement, name: string): string | undefined {
  const direct = el.attrs[name];
  if (direct !== undefined) return direct;
  for (const [k, v] of Object.entries(el.attrs)) if (localName(k) === name) return v;
  return undefined;
}

/** The element children of `el`. */
export function elementsOf(el: XmlElement): XmlElement[] {
  return el.children.filter((c): c is XmlElement => typeof c !== 'string');
}

/** The text of a token, its spaces at either end trimmed as MathML does. */
export function tokenText(el: XmlElement): string {
  let out = '';
  for (const c of el.children) out += typeof c === 'string' ? c : localName(c.name) === 'mglyph' ? '' : tokenText(c);
  return collapseSpace(out);
}

const XML_SPACE = new Set([' ', '\t', '\n', '\r']);

/** `text` with XML white space trimmed at both ends and collapsed to one
 *  space inside (MathML's rule for tokens; a no-break space is kept). */
export function collapseSpace(text: string): string {
  let start = 0;
  let end = text.length;
  while (start < end && XML_SPACE.has(text[start]!)) start++;
  while (end > start && XML_SPACE.has(text[end - 1]!)) end--;
  let out = '';
  let space = false;
  for (let i = start; i < end; i++) {
    const c = text[i]!;
    if (XML_SPACE.has(c)) space = true;
    else {
      if (space) out += ' ';
      space = false;
      out += c;
    }
  }
  return out;
}
