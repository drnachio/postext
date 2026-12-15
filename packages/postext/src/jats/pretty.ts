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

const isLetter = (c: number) => (c >= 65 && c <= 90) || (c >= 97 && c <= 122);
/** `[\w:.-]`: letters, digits, `_`, `:`, `.`, `-`. */
const isNameChar = (c: number) => isLetter(c) || (c >= 48 && c <= 58) || c === 95 || c === 46 || c === 45;

/** `xml` (one line, no prolog) laid out with one element per line where
 *  that changes nothing. One forward pass with `indexOf`, no regular
 *  expression, so an unclosed `<A----…` costs linear time (#2199). */
export function prettyXml(xml: string): string {
  let out = '';
  const stack: string[] = [];
  /** The open element holds elements only. */
  const elementOnly = () => stack.length > 0 && ELEMENT_ONLY.has(stack[stack.length - 1]!);
  const indent = () => `\n${'  '.repeat(stack.length)}`;
  /** Next `>` at or after the last search, kept so runs of `<` without one
   *  do not rescan the tail. */
  let gt = -2;
  let i = 0;
  while (i < xml.length) {
    const lt = xml.indexOf('<', i);
    if (lt !== i) {
      const end = lt < 0 ? xml.length : lt;
      out += xml.slice(i, end);
      i = end;
      continue;
    }
    const closing = xml.charCodeAt(i + 1) === 47;
    const start = i + (closing ? 2 : 1);
    let k = start;
    if (isLetter(xml.charCodeAt(k))) {
      k++;
      while (k < xml.length && isNameChar(xml.charCodeAt(k))) k++;
      if (gt !== -1 && gt < k) gt = xml.indexOf('>', k);
    }
    if (k === start || gt < 0) {
      // Not a tag: the `<` stays as text.
      out += '<';
      i++;
      continue;
    }
    const tag = xml.slice(i, gt + 1);
    const name = xml.slice(start, k);
    const selfClosing = xml.charCodeAt(gt - 1) === 47;
    i = gt + 1;
    if (closing) {
      const wasElementOnly = elementOnly();
      stack.pop();
      if (wasElementOnly && out.endsWith('>')) out += indent();
      out += tag;
      continue;
    }
    if (elementOnly()) out += indent();
    out += tag;
    if (!selfClosing) stack.push(name);
  }
  return out;
}
