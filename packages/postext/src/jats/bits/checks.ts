// Rules a BITS file is checked against besides its DTD (#2005): the JATS
// writer's general rules (ids given once, cross-references that resolve,
// alternative text, structured references, MathML beside TeX), the
// pointers of the contents and the index, and a book title. Read from the
// XML, so a file written elsewhere is checked the same way.

import { all, child, parseXml, pathOf, text, type XmlElement } from '../checks/dom.js';
import { jatsChecks } from '../checks/checks.js';
import type { JatsWarning } from '../types.js';

/** Problems in a BITS `xml`. */
export function bitsChecks(xml: string): JatsWarning[] {
  const out = jatsChecks(xml);
  let root: XmlElement;
  try {
    root = parseXml(xml);
  } catch {
    return out;
  }
  const ids = new Set<string>();
  const walk = (e: XmlElement) => {
    if (e.attrs.id !== undefined) ids.add(e.attrs.id);
    for (const c of e.children) if (typeof c !== 'string') walk(c);
  };
  walk(root);
  for (const p of all(root, 'nav-pointer')) {
    const rid = p.attrs.rid;
    if (rid && !ids.has(rid)) out.push({ code: 'xmlInvalid', message: `A pointer of the contents or the index points to "${rid}", which no element bears`, path: pathOf(p) });
  }
  const group = all(root, 'book-title-group')[0];
  const title = group ? child(group, 'book-title') : undefined;
  if (!title || !text(title).trim()) out.push({ code: 'missingTitle', message: 'The book has no title (book-meta/book-title-group/book-title)', path: group ? pathOf(group) : 'book-meta' });
  return out;
}
