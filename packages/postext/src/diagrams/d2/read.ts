// The statements of a D2 source (#1969): key paths (`a.b."c d"`), chains
// of connections, `: value` (a word, a quoted string or a `|md … |` block
// string) and `{ … }` blocks, each with its line. Comments (`#`) are left
// out; what the reader cannot take (edge indexes, imports, globs) is
// reported by line.

export type D2Statement =
  | { type: 'key'; key: string[]; value?: string; block?: D2Statement[]; line: number }
  | { type: 'connection'; chain: string[][]; ops: string[]; value?: string; block?: D2Statement[]; line: number };

const OPS = ['<->', '->', '<-', '--'];

export function readD2(source: string): { statements: D2Statement[]; skipped: Array<{ line: number; text: string }> } {
  const s = source.replace(/\r\n?/g, '\n');
  const skipped: Array<{ line: number; text: string }> = [];
  let i = 0;
  const lineAt = (k: number) => { let n = 1; for (let j = 0; j < k && j < s.length; j++) if (s[j] === '\n') n++; return n; };
  const opAt = (k: number) => OPS.find((op) => s.startsWith(op, k) && !(op === '--' && s[k + 2] === '-' && s[k + 3] !== '>'));
  const skipSpaces = () => { while (i < s.length && (s[i] === ' ' || s[i] === '\t')) i++; };
  const restOfLine = () => { const start = i; while (i < s.length && s[i] !== '\n') i++; return s.slice(start, i).trim(); };

  const quoted = (): string => {
    const q = s[i]!;
    i++;
    let v = '';
    while (i < s.length && s[i] !== q) {
      if (s[i] === '\\' && i + 1 < s.length) { v += s[i + 1] === 'n' ? '\n' : s[i + 1]; i += 2; continue; }
      v += s[i++];
    }
    i++;
    return v;
  };

  const segment = (): string | undefined => {
    skipSpaces();
    if (s[i] === '"' || s[i] === "'") return quoted();
    const start = i;
    while (i < s.length && !'.:;{}\n#'.includes(s[i]!) && !opAt(i)) i++;
    const v = s.slice(start, i).trim();
    return v === '' ? undefined : v;
  };

  const path = (): string[] | undefined => {
    const out: string[] = [];
    for (;;) {
      const seg = segment();
      if (seg === undefined) break;
      out.push(seg);
      skipSpaces();
      if (s[i] === '.') { i++; continue; }
      break;
    }
    return out.length ? out : undefined;
  };

  const value = (inBlock: boolean): string => {
    skipSpaces();
    if (s[i] === '"' || s[i] === "'") return quoted();
    if (s[i] === '|') {
      // A block string: `|md … |`, `|||…|||`; its words are the label.
      let pipes = 0;
      while (s[i] === '|') { pipes++; i++; }
      while (i < s.length && /[\w`]/.test(s[i]!)) i++;
      const close = s.indexOf('|'.repeat(pipes), i);
      const end = close < 0 ? s.length : close;
      const text = s.slice(i, end);
      i = end + pipes;
      return text.replace(/^\s*#+\s*/gm, '').replace(/\*\*(.+?)\*\*/g, '$1').replace(/`([^`]*)`/g, '$1').split('\n').map((l) => l.trim()).filter(Boolean).join('\n');
    }
    const start = i;
    while (i < s.length && s[i] !== '\n' && s[i] !== ';' && s[i] !== '{' && !(inBlock && s[i] === '}') && !(s[i] === '#' && /\s/.test(s[i - 1] ?? ' '))) i++;
    return s.slice(start, i).trim();
  };

  const block = (inBlock: boolean): D2Statement[] => {
    const out: D2Statement[] = [];
    while (i < s.length) {
      const c = s[i]!;
      if (c === ' ' || c === '\t' || c === '\n' || c === ';') { i++; continue; }
      if (c === '#') { restOfLine(); continue; }
      if (c === '}') {
        i++;
        if (inBlock) return out;
        skipped.push({ line: lineAt(i - 1), text: '}' });
        continue;
      }
      const line = lineAt(i);
      if (c === '(' || s.startsWith('...@', i) || c === '*' || c === '&' || c === '!') {
        const text = restOfLine();
        skipped.push({ line, text });
        continue;
      }
      const first = path();
      if (!first) { skipped.push({ line, text: restOfLine() }); continue; }
      if (first.some((k) => k.includes('*'))) { skipped.push({ line, text: first.join('.') }); restOfLine(); continue; }
      const chain = [first];
      const ops: string[] = [];
      for (;;) {
        skipSpaces();
        const op = opAt(i);
        if (!op) break;
        i += op.length;
        const next = path();
        if (!next) break;
        ops.push(op);
        chain.push(next);
      }
      skipSpaces();
      let v: string | undefined;
      if (s[i] === ':') { i++; v = value(inBlock); }
      skipSpaces();
      let body: D2Statement[] | undefined;
      if (s[i] === '{') { i++; body = block(true); }
      const st: D2Statement = ops.length
        ? { type: 'connection', chain, ops, line, ...(v !== undefined && v !== '' ? { value: v } : {}), ...(body ? { block: body } : {}) }
        : { type: 'key', key: first, line, ...(v !== undefined ? { value: v } : {}), ...(body ? { block: body } : {}) };
      out.push(st);
    }
    return out;
  };

  const statements = block(false);
  return { statements, skipped };
}
