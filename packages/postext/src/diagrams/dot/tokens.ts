// The words of a Graphviz DOT source (#1969): ids, numbers, quoted and
// HTML strings, edge operators and punctuation, each with its line;
// comments (`//`, `/* */`, `#` lines) left out.

export interface DotToken {
  /** `id` (a name, number or string), `op` (`->`, `--`), or the
   *  punctuation itself (`{ } [ ] ; , = :`). */
  type: 'id' | 'op' | '{' | '}' | '[' | ']' | ';' | ',' | '=' | ':';
  value: string;
  /** Written as a string (`"…"` or `<…>`): never a keyword. */
  quoted?: boolean;
  /** An HTML label (`<…>`). */
  html?: boolean;
  line: number;
}

export function dotTokens(source: string): DotToken[] {
  const s = source.replace(/\r\n?/g, '\n');
  const out: DotToken[] = [];
  let line = 1;
  let i = 0;
  const atLineStart = () => i === 0 || s[i - 1] === '\n' || /^[ \t]*$/.test(s.slice(s.lastIndexOf('\n', i - 1) + 1, i));
  while (i < s.length) {
    const c = s[i]!;
    if (c === '\n') { line++; i++; continue; }
    if (c === ' ' || c === '\t') { i++; continue; }
    if (c === '/' && s[i + 1] === '/') { while (i < s.length && s[i] !== '\n') i++; continue; }
    if (c === '#' && atLineStart()) { while (i < s.length && s[i] !== '\n') i++; continue; }
    if (c === '/' && s[i + 1] === '*') {
      const end = s.indexOf('*/', i + 2);
      const stop = end < 0 ? s.length : end + 2;
      for (let k = i; k < stop; k++) if (s[k] === '\n') line++;
      i = stop;
      continue;
    }
    if (c === '-' && (s[i + 1] === '>' || s[i + 1] === '-')) {
      out.push({ type: 'op', value: s.slice(i, i + 2), line });
      i += 2;
      continue;
    }
    if ('{}[];,=:'.includes(c)) {
      out.push({ type: c as DotToken['type'], value: c, line });
      i++;
      continue;
    }
    if (c === '"') {
      const start = line;
      let v = '';
      i++;
      while (i < s.length && s[i] !== '"') {
        if (s[i] === '\\' && i + 1 < s.length) {
          const n = s[i + 1]!;
          // `\n`, `\l`, `\r` break the line; `\"` is a quote; a
          // backslash before a newline continues the string.
          if (n === 'n' || n === 'l' || n === 'r') v += '\n';
          else if (n === '\n') line++;
          else v += n === '"' ? '"' : `\\${n}`;
          i += 2;
          continue;
        }
        if (s[i] === '\n') line++;
        v += s[i];
        i++;
      }
      i++;
      // `"a" + "b"` joins strings.
      const last = out[out.length - 1];
      const before = out[out.length - 2];
      if (last?.type === 'id' && last.value === '+' && before?.quoted) {
        out.pop();
        before.value += v;
        continue;
      }
      out.push({ type: 'id', value: v, quoted: true, line: start });
      continue;
    }
    if (c === '<') {
      let depth = 0;
      let k = i;
      const start = line;
      for (; k < s.length; k++) {
        if (s[k] === '<') depth++;
        else if (s[k] === '>') { depth--; if (depth === 0) break; }
        else if (s[k] === '\n') line++;
      }
      out.push({ type: 'id', value: s.slice(i + 1, k), quoted: true, html: true, line: start });
      i = k + 1;
      continue;
    }
    const m = /^(-?(?:\.\d+|\d+(?:\.\d*)?)|[A-Za-z_\u0080-￿][\w\u0080-￿]*|\+)/.exec(s.slice(i, i + 256));
    if (m) {
      out.push({ type: 'id', value: m[0], line });
      i += m[0].length;
      continue;
    }
    // Anything else is a stray character: kept as an id so the parser
    // reports its line.
    out.push({ type: 'id', value: c, line });
    i++;
  }
  return out;
}

/** An HTML label as plain words: `<br/>` a line break, other tags off,
 *  entities read. */
export function htmlLabelText(html: string): string {
  return html
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/<\/(?:tr|p|div)>/gi, '\n')
    .replace(/<[^>]*>/g, ' ')
    .replace(/&(amp|lt|gt|quot|nbsp|#\d+);/g, (_m, n: string) => (n.startsWith('#') ? String.fromCodePoint(Number(n.slice(1))) : ({ amp: '&', lt: '<', gt: '>', quot: '"', nbsp: ' ' })[n]!))
    .split('\n').map((l) => l.replace(/\s+/g, ' ').trim()).filter(Boolean).join('\n');
}
