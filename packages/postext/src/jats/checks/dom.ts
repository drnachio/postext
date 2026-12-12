// A small XML reader for the checks: elements, attributes and text, enough
// to walk a JATS file (no DTD, no entities beyond the predefined ones).

export interface XmlElement {
  name: string;
  attrs: Record<string, string>;
  children: XmlNode[];
  parent?: XmlElement;
}
export type XmlNode = XmlElement | string;

const decode = (s: string): string => s.replace(/&(#x[0-9a-f]+|#\d+|lt|gt|amp|quot|apos);/gi, (_, r: string) => {
  if (r[0] === '#') return String.fromCodePoint(r[1] === 'x' || r[1] === 'X' ? parseInt(r.slice(2), 16) : parseInt(r.slice(1), 10));
  return ({ lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" } as Record<string, string>)[r.toLowerCase()] ?? '';
});

const NAME_CHAR = /[\w:.-]/;
const isSpace = (c: string | undefined): boolean => c === ' ' || c === '\n' || c === '\t' || c === '\r';

/** The attributes of a start tag's inside (after the name), read char by char. */
function readAttrs(src: string): Record<string, string> {
  const attrs: Record<string, string> = {};
  let i = 0;
  while (i < src.length) {
    while (isSpace(src[i])) i++;
    const start = i;
    while (i < src.length && NAME_CHAR.test(src[i]!)) i++;
    if (i === start) break;
    const name = src.slice(start, i);
    while (isSpace(src[i])) i++;
    if (src[i] !== '=') throw new Error(`attribute ${name} has no value`);
    i++;
    while (isSpace(src[i])) i++;
    const q = src[i];
    if (q !== '"' && q !== "'") throw new Error(`attribute ${name} is not quoted`);
    const end = src.indexOf(q, i + 1);
    if (end < 0) throw new Error(`attribute ${name} is not closed`);
    attrs[name] = decode(src.slice(i + 1, end));
    i = end + 1;
  }
  return attrs;
}

/** Where the start or end tag opened at `at` ends (its `>`), quotes skipped. */
function tagEnd(xml: string, at: number): number {
  let q: string | undefined;
  for (let i = at + 1; i < xml.length; i++) {
    const c = xml[i];
    if (q) { if (c === q) q = undefined; } else if (c === '"' || c === "'") q = c; else if (c === '>') return i;
  }
  return -1;
}

/** The document's root element. Throws on markup that does not nest. A
 *  scanner, not a regular expression: every step moves forward by indexOf. */
export function parseXml(xml: string): XmlElement {
  const root: XmlElement = { name: '#document', attrs: {}, children: [] };
  let cur = root;
  let i = 0;
  const skipTo = (marker: string, from: number): number => {
    const end = xml.indexOf(marker, from);
    if (end < 0) throw new Error(`${xml.slice(i, i + 9)}… is not closed`);
    return end + marker.length;
  };
  while (i < xml.length) {
    if (xml[i] !== '<') {
      const next = xml.indexOf('<', i);
      const end = next < 0 ? xml.length : next;
      cur.children.push(decode(xml.slice(i, end)));
      i = end;
      continue;
    }
    if (xml.startsWith('<!--', i)) { i = skipTo('-->', i + 4); continue; }
    if (xml.startsWith('<?', i)) { i = skipTo('?>', i + 2); continue; }
    if (xml.startsWith('<![CDATA[', i)) {
      const end = skipTo(']]>', i + 9);
      cur.children.push(xml.slice(i + 9, end - 3));
      i = end;
      continue;
    }
    if (xml.startsWith('<!', i)) { i = skipTo('>', i + 2); continue; }
    const end = tagEnd(xml, i);
    if (end < 0) throw new Error('a tag is not closed');
    let inside = xml.slice(i + 1, end);
    i = end + 1;
    const closing = inside.startsWith('/');
    if (closing) inside = inside.slice(1);
    const selfClosing = !closing && inside.endsWith('/');
    if (selfClosing) inside = inside.slice(0, -1);
    let n = 0;
    while (n < inside.length && NAME_CHAR.test(inside[n]!)) n++;
    const name = inside.slice(0, n);
    if (!name) throw new Error('a tag has no name');
    if (closing) {
      if (cur.name !== name) throw new Error(`</${name}> closes <${cur.name}>`);
      cur = cur.parent!;
      continue;
    }
    const e: XmlElement = { name, attrs: readAttrs(inside.slice(n)), children: [], parent: cur };
    cur.children.push(e);
    if (!selfClosing) cur = e;
  }
  if (cur !== root) throw new Error(`<${cur.name}> is not closed`);
  const top = root.children.find((c): c is XmlElement => typeof c !== 'string');
  if (!top) throw new Error('no root element');
  return top;
}

/** Every element under `e` (not `e`) named `name`, in document order. */
export function all(e: XmlElement, name: string): XmlElement[] {
  const out: XmlElement[] = [];
  const walk = (n: XmlElement) => {
    for (const c of n.children) {
      if (typeof c === 'string') continue;
      if (c.name === name) out.push(c);
      walk(c);
    }
  };
  walk(e);
  return out;
}

/** The first child element named `name`. */
export const child = (e: XmlElement, name: string): XmlElement | undefined =>
  e.children.find((c): c is XmlElement => typeof c !== 'string' && c.name === name);

/** The element's text. */
export function text(e: XmlElement): string {
  return e.children.map((c) => (typeof c === 'string' ? c : text(c))).join('');
}

/** `article-meta/contrib[2]`: where an element stands, for messages. */
export function pathOf(e: XmlElement): string {
  const parts: string[] = [];
  for (let n: XmlElement | undefined = e; n && n.name !== '#document'; n = n.parent) {
    const same = n.parent ? n.parent.children.filter((c): c is XmlElement => typeof c !== 'string' && c.name === n!.name) : [n];
    parts.unshift(same.length > 1 ? `${n.name}[${same.indexOf(n) + 1}]` : n.name);
  }
  return parts.join('/');
}
