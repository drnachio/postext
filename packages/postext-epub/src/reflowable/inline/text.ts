// The small strings of a content document: ids, escaped text, rounded
// lengths and font sizes.

import { escapeAttr, escapeXml, stripInvalidXmlChars } from '../../shared/xml.js';

/** Size of a CSS font shorthand in px (16 when it has none). */
export function fontPx(fontString: string | undefined): number {
  const m = fontString ? /(?:^|\D)(\d+(?:\.\d+)?)px/.exec(fontString) : null;
  return m ? Number(m[1]) : 16;
}

/** An element id from any string: ASCII letters, digits, `-` and `_`
 *  kept, every other character written as `_<hex>` (so two ids never
 *  collide and the fragment needs no escaping in an href). */
export function idOf(prefix: string, raw: string): string {
  return prefix + raw.replace(/[^A-Za-z0-9_-]/gu, (c) => `_${c.codePointAt(0)!.toString(16)}`);
}

/** Text safe for an XML text node. */
export function xmlText(text: string): string {
  return escapeXml(stripInvalidXmlChars(text));
}

/** Text safe for an XML attribute value. */
export function xmlAttr(text: string): string {
  return escapeAttr(stripInvalidXmlChars(text));
}

export function round(n: number): number {
  return Math.round(n * 1000) / 1000;
}
