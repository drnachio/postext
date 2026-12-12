// The HTML a citation processor prints (`<i>`, `<b>`, `<sup>`, small-caps
// spans, links) as JATS inline markup, for `mixed-citation`.

import { el, esc } from '../xml.js';

const NAMED: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ', ndash: '–', mdash: '—', hellip: '…' };

/** Text with its HTML character references read. */
export function decodeHtml(s: string): string {
  return s.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (m, ref: string) => {
    if (ref[0] === '#') {
      const code = ref[1] === 'x' || ref[1] === 'X' ? parseInt(ref.slice(2), 16) : parseInt(ref.slice(1), 10);
      return Number.isFinite(code) && code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : '';
    }
    return NAMED[ref.toLowerCase()] ?? m;
  });
}

const TAGS: Record<string, string> = { i: 'italic', em: 'italic', b: 'bold', strong: 'bold', sup: 'sup', sub: 'sub', u: 'underline' };

interface Open {
  /** The JATS element it opens, '' for none. */
  name: string;
  attrs?: Record<string, string>;
  inner: string;
}

/** `html` as JATS inline markup: what JATS has no element for keeps its
 *  text. */
export function htmlToJats(html: string): string {
  const stack: Open[] = [{ name: '', inner: '' }];
  const re = /<(\/?)([a-zA-Z][\w-]*)([^>]*)>|([^<]+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(html))) {
    const top = stack[stack.length - 1]!;
    if (m[4] !== undefined) { top.inner += esc(decodeHtml(m[4])); continue; }
    const closing = m[1] === '/';
    const tag = m[2]!.toLowerCase();
    const rest = m[3] ?? '';
    if (tag === 'br') { top.inner += ' '; continue; }
    if (!closing) {
      let name = TAGS[tag] ?? '';
      let a: Record<string, string> | undefined;
      if (tag === 'span' && /small-caps/i.test(rest)) name = 'sc';
      if (tag === 'span' && /font-style:\s*italic/i.test(rest)) name = 'italic';
      if (tag === 'span' && /font-weight:\s*bold/i.test(rest)) name = 'bold';
      if (tag === 'a') {
        const href = /href\s*=\s*"([^"]*)"/i.exec(rest)?.[1] ?? /href\s*=\s*'([^']*)'/i.exec(rest)?.[1];
        if (href) { name = 'ext-link'; a = { 'ext-link-type': 'uri', 'xlink:href': decodeHtml(href) }; }
      }
      if (/\/\s*$/.test(rest)) continue;
      stack.push({ name, ...(a ? { attrs: a } : {}), inner: '' });
      continue;
    }
    if (stack.length < 2) continue;
    const done = stack.pop()!;
    const parent = stack[stack.length - 1]!;
    parent.inner += done.name && done.inner ? el(done.name, done.attrs, done.inner) : done.inner;
  }
  while (stack.length > 1) {
    const done = stack.pop()!;
    stack[stack.length - 1]!.inner += done.name && done.inner ? el(done.name, done.attrs, done.inner) : done.inner;
  }
  return stack[0]!.inner.replace(/[ \t\r\n]+/g, ' ').trim();
}
