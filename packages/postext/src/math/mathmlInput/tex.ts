// MathML input (#2105): small helpers for writing TeX pieces.

/** Whether `s` is one braced group, `{…}` with its braces matched. */
export function isGroup(s: string): boolean {
  if (s[0] !== '{' || s[s.length - 1] !== '}') return false;
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\') { i++; continue; }
    if (c === '{') depth++;
    else if (c === '}') {
      depth--;
      if (depth === 0 && i < s.length - 1) return false;
    }
  }
  return depth === 0;
}

/** Whether `s` reads as one atom where TeX takes one: a character, a
 *  control sequence, a braced group, or a command with braced arguments
 *  (`\mathbf{x}`, `\frac{a}{b}`). */
export function isAtom(s: string): boolean {
  if (s.length === 0) return false;
  if ([...s].length === 1) return !/[\s{}^_&]/.test(s);
  if (/^\\(?:[A-Za-z]+|[^A-Za-z])$/.test(s)) return true;
  if (isGroup(s)) return true;
  const m = /^\\[A-Za-z]+/.exec(s);
  if (!m) return false;
  let rest = s.slice(m[0].length);
  if (rest.length === 0) return true;
  while (rest.length > 0) {
    const end = groupEnd(rest);
    if (end < 0) return false;
    rest = rest.slice(end);
  }
  return true;
}

/** Where the braced group that opens `s` ends (one past its `}`), or -1. */
function groupEnd(s: string): number {
  if (s[0] !== '{') return -1;
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\') { i++; continue; }
    if (c === '{') depth++;
    else if (c === '}' && --depth === 0) return i + 1;
  }
  return -1;
}

/** `s` as an argument of a script or a command: braced unless one atom. */
export function grp(s: string): string {
  if (s === '') return '{}';
  return isAtom(s) && !isGroup(s) ? s : isGroup(s) ? s : `{${s}}`;
}

/** Pieces of TeX one after another, a space between a control word and a
 *  letter that would run into it (`\alpha x`, not `\alphax`). */
export function join(parts: readonly string[]): string {
  let out = '';
  for (const p of parts) {
    if (!p) continue;
    // A control word, or a script of one character (`x^2 y`), before a
    // letter or a digit.
    if (out && /(?:\\[A-Za-z]+|[\^_][A-Za-z0-9])$/.test(out) && /^[A-Za-z0-9]/.test(p)) out += ' ';
    out += p;
  }
  return out;
}

/** Words for `\text{…}`: braces and dollars escaped, a backslash as the
 *  set-minus sign it looks like. */
export function textArg(text: string): string {
  return text.replace(/[\\{}$%#&_]/g, (c) => (c === '\\' ? '∖' : `\\${c}`));
}

/** A TeX delimiter for `\left`/`\right`: `(` as it is, `{` as `\{`,
 *  `⟨` as `\langle`, nothing as `.`. */
export function delimiter(ch: string): string {
  const map: Record<string, string> = { '': '.', '{': '\\{', '}': '\\}', '⟨': '\\langle', '⟩': '\\rangle', '〈': '\\langle', '〉': '\\rangle', '‖': '\\|', '⌊': '\\lfloor', '⌋': '\\rfloor', '⌈': '\\lceil', '⌉': '\\rceil' };
  return map[ch] ?? ch;
}

/** A MathML colour as an argument of `\textcolor`: a name as it is, `#rgb`
 *  and `#rrggbb` in the HTML model. */
export function colorArg(color: string): string | undefined {
  const c = color.trim();
  const hex = /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.exec(c);
  if (hex) {
    const h = hex[1]!.length === 3 ? [...hex[1]!].map((x) => x + x).join('') : hex[1]!;
    return `[HTML]{${h.toUpperCase()}}`;
  }
  return /^[A-Za-z]+$/.test(c) ? `{${c}}` : undefined;
}

/** A MathML length in em, when it is written in em, ex, pt, px or a named
 *  space; undefined otherwise. */
export function lengthEm(value: string | undefined): number | undefined {
  if (!value) return undefined;
  const named: Record<string, number> = {
    veryverythinmathspace: 1 / 18, verythinmathspace: 2 / 18, thinmathspace: 3 / 18, mediummathspace: 4 / 18,
    thickmathspace: 5 / 18, verythickmathspace: 6 / 18, veryverythickmathspace: 7 / 18,
  };
  const v = value.trim();
  if (named[v] !== undefined) return named[v];
  const m = /^(-?\d*\.?\d+)\s*(em|ex|pt|px|mu)?$/.exec(v);
  if (!m) return undefined;
  const n = parseFloat(m[1]!);
  switch (m[2]) {
    case 'ex': return n / 2;
    case 'pt': return n / 10;
    case 'px': return n / 16;
    case 'mu': return n / 18;
    default: return n;
  }
}

/** TeX's spaces for a width in em: `\quad`, `\;`, `\,`, `\!`… */
export function spaceTex(em: number): string {
  if (em <= -0.1) return '\\!';
  if (em < 0.1) return '';
  if (em >= 1.9) return '\\qquad';
  if (em >= 0.9) return '\\quad';
  if (em >= 0.5) return '\\ ';
  if (em >= 0.26) return '\\;';
  if (em >= 0.2) return '\\:';
  return '\\,';
}
