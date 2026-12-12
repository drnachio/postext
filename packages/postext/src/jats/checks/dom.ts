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

/** The document's root element. Throws on markup that does not nest. */
export function parseXml(xml: string): XmlElement {
  const root: XmlElement = { name: '#document', attrs: {}, children: [] };
  let cur = root;
  const re = /<!--[\s\S]*?-->|<\?[\s\S]*?\?>|<!DOCTYPE[^>]*>|<!\[CDATA\[([\s\S]*?)\]\]>|<(\/?)([A-Za-z_][\w:.-]*)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>|([^<]+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(xml))) {
    if (m[1] !== undefined) { cur.children.push(m[1]); continue; }
    if (m[6] !== undefined) { cur.children.push(decode(m[6])); continue; }
    if (m[3] === undefined) continue;
    if (m[2] === '/') {
      if (cur.name !== m[3]) throw new Error(`</${m[3]}> closes <${cur.name}>`);
      cur = cur.parent!;
      continue;
    }
    const attrs: Record<string, string> = {};
    for (const a of (m[4] ?? '').matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) attrs[a[1]!] = decode(a[2] ?? a[3] ?? '');
    const e: XmlElement = { name: m[3], attrs, children: [], parent: cur };
    cur.children.push(e);
    if (m[5] !== '/') cur = e;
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
