// A small XML reader and writer for the WordprocessingML parts of a `.docx`
// (document, styles, numbering, footnotes, relationships). No DOMParser, so
// it runs in Node tests and in the browser alike. Not a validating parser:
// it reads what Word, LibreOffice and Google Docs write.

export interface XmlElement {
  /** Qualified name as written (`w:p`, `w:rPr`, `Relationship`). */
  name: string;
  attrs: Record<string, string>;
  children: XmlNode[];
}

export type XmlNode = XmlElement | string;

const NAMED_ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };

export function decodeEntities(s: string): string {
  if (!s.includes('&')) return s;
  return s.replace(/&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);/g, (m, body: string) => {
    if (body[0] === '#') {
      const code = body[1] === 'x' || body[1] === 'X' ? parseInt(body.slice(2), 16) : parseInt(body.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : m;
    }
    return NAMED_ENTITIES[body] ?? m;
  });
}

export { escapeXml, escapeAttr } from '../util/xmlEscape.js';

/** The local part of a qualified name (`w:p` → `p`). */
export const localName = (name: string): string => name.slice(name.indexOf(':') + 1);

/** One piece of markup: `open` or `close` for a tag, `cdata` for a CDATA
 *  section, none of them for a comment, declaration or instruction. */
export interface XmlMarkup {
  start: number;
  end: number;
  open?: string;
  close?: string;
  /** The attributes of an `open` tag as written. */
  attrs?: string;
  selfClose?: boolean;
  cdata?: string;
}

// `<` stands in no name and no attribute value (it is not XML there), so a
// tag that fails has read no further than the next `<`: linear in all.
const XML_TAG = /<\/([^\s<>]+)\s*>|<([^\s/<>!?]+)((?:\s+[^\s=/<>]+\s*=\s*(?:"[^"<]*"|'[^'<]*'))*)\s*(\/?)>/y;

/** The tag that opens at `at`, if one does. */
export function readXmlTag(source: string, at: number): XmlMarkup | undefined {
  XML_TAG.lastIndex = at;
  const m = XML_TAG.exec(source);
  if (!m) return undefined;
  const [, close, open, attrs, self] = m;
  return close !== undefined ? { start: at, end: XML_TAG.lastIndex, close } : { start: at, end: XML_TAG.lastIndex, open, attrs, selfClose: !!self };
}

/** Every piece of markup of `source`, in order. */
export function scanXmlMarkup(source: string, visit: (markup: XmlMarkup) => void): void {
  // A closing mark not found from one place is not there from any later one.
  const absent = new Set<string>();
  const past = (mark: string, from: number): number => {
    if (absent.has(mark)) return -1;
    const at = source.indexOf(mark, from);
    if (at < 0) absent.add(mark);
    return at < 0 ? -1 : at + mark.length;
  };
  for (let i = source.indexOf('<'); i >= 0;) {
    let markup: XmlMarkup | undefined;
    if (source[i + 1] === '!') {
      let end = source.startsWith('<!--', i) ? past('-->', i + 4) : -1;
      const cdataEnd = end < 0 && source.startsWith('<![CDATA[', i) ? past(']]>', i + 9) : -1;
      if (cdataEnd >= 0) markup = { start: i, end: cdataEnd, cdata: source.slice(i + 9, cdataEnd - 3) };
      else if (end < 0) end = past('>', i + 2);
      if (end >= 0) markup = { start: i, end };
    } else if (source[i + 1] === '?') {
      const end = past('?>', i + 2);
      if (end >= 0) markup = { start: i, end };
    } else {
      markup = readXmlTag(source, i);
    }
    if (markup) visit(markup);
    i = source.indexOf('<', markup ? markup.end : i + 1);
  }
}

const isSpace = (ch: string): boolean => /\s/.test(ch);
const isNameChar = (ch: string): boolean => ch !== '=' && ch !== '/' && ch !== '>' && !isSpace(ch);

/** The `name="value"` pairs of an open tag's attribute text, values decoded.
 *  A single left-to-right pass: every character is read a bounded number of
 *  times, so text with no `=` (a long run of `!`) costs linear time. Reads
 *  what the expression `([^\s=/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')` read with
 *  the `g` flag: a pair that fails at one character of a name fails at every
 *  later one of that name, so the scan resumes past the name. */
export function readXmlAttrs(text: string): Record<string, string> {
  const attrs: Record<string, string> = {};
  const n = text.length;
  let i = 0;
  while (i < n) {
    if (!isNameChar(text[i]!)) {
      i++;
      continue;
    }
    const nameStart = i;
    while (i < n && isNameChar(text[i]!)) i++;
    const nameEnd = i;
    let j = i;
    while (j < n && isSpace(text[j]!)) j++;
    if (text[j] !== '=') continue;
    j++;
    while (j < n && isSpace(text[j]!)) j++;
    const quote = text[j];
    if (quote !== '"' && quote !== "'") continue;
    const close = text.indexOf(quote, j + 1);
    if (close < 0) continue;
    attrs[text.slice(nameStart, nameEnd)] = decodeEntities(text.slice(j + 1, close));
    i = close + 1;
  }
  return attrs;
}

/** Parse an XML document; returns its root element. */
export function parseXml(source: string): XmlElement {
  const root: XmlElement = { name: '#document', attrs: {}, children: [] };
  const stack: XmlElement[] = [root];
  let last = 0;
  const top = (): XmlElement => stack[stack.length - 1]!;
  const text = (s: string): void => {
    if (s) top().children.push(decodeEntities(s));
  };
  scanXmlMarkup(source, (m) => {
    text(source.slice(last, m.start));
    last = m.end;
    if (m.cdata !== undefined) {
      top().children.push(m.cdata);
    } else if (m.close !== undefined) {
      const at = stack.map((e) => e.name).lastIndexOf(m.close);
      if (at > 0) stack.length = at;
    } else if (m.open !== undefined) {
      const el: XmlElement = { name: m.open, attrs: readXmlAttrs(m.attrs ?? ''), children: [] };
      top().children.push(el);
      if (!m.selfClose) stack.push(el);
    }
  });
  text(source.slice(last));
  const first = root.children.find((c): c is XmlElement => typeof c !== 'string');
  if (!first) throw new Error('parseXml: no root element');
  return first;
}

/** Child elements of `el` (by local name when given). */
export function children(el: XmlElement | undefined, local?: string): XmlElement[] {
  if (!el) return [];
  return el.children.filter((c): c is XmlElement => typeof c !== 'string' && (local === undefined || localName(c.name) === local));
}

/** The first child element of `el` with this local name. */
export function child(el: XmlElement | undefined, local: string): XmlElement | undefined {
  if (!el) return undefined;
  for (const c of el.children) if (typeof c !== 'string' && localName(c.name) === local) return c;
  return undefined;
}

/** Every descendant element with this local name, in document order. */
export function descendants(el: XmlElement, local: string, out: XmlElement[] = []): XmlElement[] {
  for (const c of el.children) {
    if (typeof c === 'string') continue;
    if (localName(c.name) === local) out.push(c);
    descendants(c, local, out);
  }
  return out;
}

/** An attribute by local name (`w:val` and `val` both answer `val`). */
export function attr(el: XmlElement | undefined, local: string): string | undefined {
  if (!el) return undefined;
  const direct = el.attrs[`w:${local}`] ?? el.attrs[local];
  if (direct !== undefined) return direct;
  for (const [k, v] of Object.entries(el.attrs)) if (localName(k) === local) return v;
  return undefined;
}

/** The concatenated text of an element. */
export function textOf(el: XmlElement): string {
  let out = '';
  for (const c of el.children) out += typeof c === 'string' ? c : textOf(c);
  return out;
}

/** A WordprocessingML on/off property (`<w:b/>`, `<w:b w:val="0"/>`):
 *  undefined when the element is absent. */
export function onOff(el: XmlElement | undefined): boolean | undefined {
  if (!el) return undefined;
  const v = attr(el, 'val');
  return v === undefined || !(v === '0' || v === 'false' || v === 'off' || v === 'none');
}
