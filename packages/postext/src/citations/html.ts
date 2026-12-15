/**
 * The small HTML a citation processor writes (citeproc-js's `html` output)
 * as inline spans: `<i>`, `<b>`, `<sup>`, `<sub>`, the `font-style` /
 * `font-weight` / `font-variant` spans CSL flip-flops use, `<a href>`
 * links, and character entities. Any other tag is dropped, its text kept.
 */

import type { InlineSpan } from '../parse/index.js';

interface Style {
  italic: boolean;
  bold: boolean;
  smallCaps: boolean;
  script?: 'sup' | 'sub';
  href?: string;
}

const NAMED: Readonly<Record<string, string>> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };

/** Character entities of `text` decoded. */
export function decodeEntities(text: string): string {
  return text.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (whole, ref: string) => {
    if (ref[0] === '#') {
      const code = ref[1] === 'x' || ref[1] === 'X' ? parseInt(ref.slice(2), 16) : parseInt(ref.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : whole;
    }
    return NAMED[ref.toLowerCase()] ?? whole;
  });
}

/** `html` with its tags dropped: each `<` up to the next `>` goes in one
 *  scan, so no tag can reassemble from what a removal leaves behind (#1283).
 *  A `<` with no `>` after it stays, text and all. */
export function stripTags(html: string): string {
  let out = '';
  let at = 0;
  for (;;) {
    const open = html.indexOf('<', at);
    const close = open < 0 ? -1 : html.indexOf('>', open + 1);
    if (close < 0) return out + html.slice(at);
    out += html.slice(at, open);
    at = close + 1;
  }
}

function isAsciiLetter(code: number): boolean {
  return (code >= 0x41 && code <= 0x5a) || (code >= 0x61 && code <= 0x7a);
}

/** The spans of a formatted citation or bibliography entry. `base` is
 *  the emphasis of the text around it (a citation in an italic sentence). */
export function htmlToSpans(html: string, base: { bold: boolean; italic: boolean } = { bold: false, italic: false }): InlineSpan[] {
  const out: InlineSpan[] = [];
  const stack: Style[] = [{ italic: base.italic, bold: base.bold, smallCaps: false }];
  const top = (): Style => stack[stack.length - 1]!;
  const tagStack: string[] = [];
  const push = (text: string): void => {
    if (text.length === 0) return;
    const s = top();
    const last = out[out.length - 1];
    const linkOf = (span: InlineSpan): string | undefined => span.links?.[0]?.href;
    if (last && last.italic === s.italic && last.bold === s.bold && (last.smallCaps ?? false) === s.smallCaps && last.script === s.script && linkOf(last) === s.href) {
      last.text += text;
      if (s.href) last.links = [{ start: 0, end: last.text.length, href: s.href }];
      return;
    }
    out.push({
      text,
      bold: s.bold,
      italic: s.italic,
      ...(s.smallCaps ? { smallCaps: true } : {}),
      ...(s.script ? { script: s.script } : {}),
      ...(s.href ? { links: [{ start: 0, end: text.length, href: s.href }] } : {}),
    });
  };
  // Scan `<…>` tags in one pass so unclosed `<a=` sequences cannot backtrack (#2188).
  let last = 0;
  let search = 0;
  while (search < html.length) {
    const open = html.indexOf('<', search);
    if (open < 0) break;
    let p = open + 1;
    const closing = p < html.length && html.charCodeAt(p) === 0x2f; // '/'
    if (closing) p++;
    const nameStart = p;
    while (p < html.length && isAsciiLetter(html.charCodeAt(p))) p++;
    if (p === nameStart) {
      search = open + 1;
      continue;
    }
    const close = html.indexOf('>', p);
    if (close < 0) break;
    push(decodeEntities(html.slice(last, open)));
    last = close + 1;
    search = close + 1;
    const name = html.slice(nameStart, p).toLowerCase();
    const attrs = html.slice(p, close);
    if (name === 'br') continue;
    if (closing) {
      const at = tagStack.lastIndexOf(name);
      if (at >= 0) {
        stack.length = at + 1;
        tagStack.length = at;
      }
      continue;
    }
    const s: Style = { ...top() };
    if (name === 'i' || name === 'em') s.italic = true;
    else if (name === 'b' || name === 'strong') s.bold = true;
    else if (name === 'sup') s.script = 'sup';
    else if (name === 'sub') s.script = 'sub';
    else if (name === 'a') {
      const href = /href="([^"]*)"/i.exec(attrs)?.[1];
      if (href) s.href = decodeEntities(href);
    } else if (name === 'span') {
      const style = /style="([^"]*)"/i.exec(attrs)?.[1] ?? '';
      if (/font-style:\s*italic/i.test(style)) s.italic = true;
      if (/font-style:\s*normal/i.test(style)) s.italic = false;
      if (/font-weight:\s*bold/i.test(style)) s.bold = true;
      if (/font-weight:\s*normal/i.test(style)) s.bold = false;
      if (/font-variant:\s*small-caps/i.test(style)) s.smallCaps = true;
      if (/font-variant:\s*normal/i.test(style)) s.smallCaps = false;
    }
    stack.push(s);
    tagStack.push(name);
  }
  push(decodeEntities(html.slice(last)));
  return out;
}
