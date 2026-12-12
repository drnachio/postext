// Line breaks and indentation for the written XML, only where the DTD
// makes whitespace insignificant: between the children of elements that
// hold elements only (`sec`, `article-meta`, `list`…). Text and mixed
// content (`p`, `title`, `aff`) stay as written.

const ELEMENT_ONLY = new Set([
  'article', 'front', 'journal-meta', 'journal-title-group', 'article-meta', 'article-categories', 'subj-group', 'title-group',
  'trans-title-group', 'contrib-group', 'contrib', 'author-notes', 'history', 'pub-date', 'date', 'permissions', 'license',
  'abstract', 'trans-abstract', 'kwd-group', 'funding-group', 'award-group', 'funding-source', 'institution-wrap', 'body', 'back',
  'sec', 'fig', 'table-wrap', 'table-wrap-foot', 'table', 'colgroup', 'thead', 'tbody', 'tr', 'list', 'list-item', 'ref-list', 'ref',
  'fn-group', 'fn', 'ack', 'boxed-text', 'disp-quote', 'caption', 'verse-group', 'supplementary-material', 'name', 'person-group',
  'publisher', 'alternatives',
  // BITS (#2005)
  'book', 'collection-meta', 'book-meta', 'book-title-group', 'front-matter', 'front-matter-part', 'preface', 'foreword',
  'dedication', 'named-book-part-body', 'book-body', 'book-part', 'book-part-meta', 'book-back', 'toc', 'toc-title-group',
  'toc-entry', 'index', 'index-title-group', 'index-entry', 'glossary', 'def-list', 'def-item', 'def',
]);

/** `xml` (one line, no prolog) laid out with one element per line where
 *  that changes nothing. */
export function prettyXml(xml: string): string {
  const re = /<(\/?)([A-Za-z][\w:.-]*)([^>]*?)(\/?)>|[^<]+/g;
  let out = '';
  const stack: string[] = [];
  /** The open element holds elements only. */
  const elementOnly = () => stack.length > 0 && ELEMENT_ONLY.has(stack[stack.length - 1]!);
  const indent = () => `\n${'  '.repeat(stack.length)}`;
  let m: RegExpExecArray | null;
  while ((m = re.exec(xml))) {
    if (m[2] === undefined) { out += m[0]; continue; }
    const closing = m[1] === '/';
    const selfClosing = m[4] === '/';
    const name = m[2];
    if (closing) {
      const wasElementOnly = elementOnly();
      stack.pop();
      if (wasElementOnly && out.endsWith('>')) out += indent();
      out += m[0];
      continue;
    }
    if (elementOnly()) out += indent();
    out += m[0];
    if (!selfClosing) stack.push(name);
  }
  return out;
}
