// The book's own TeX macros (#1959): `math.macros` maps a name to its
// replacement, `#1`…`#9` standing for its arguments, as a LaTeX preamble's
// `\newcommand`s do. They are expanded before MathJax reads a formula, so
// the SVG, the MathML and the alt text all see plain TeX, and a macro means
// the same in every output.

/** `math.macros`: `{ R: '\\mathbb{R}', norm: '\\left\\lVert #1\\right\\rVert' }`.
 *  A name is written with or without its backslash. */
export type MathMacros = Readonly<Record<string, string>>;

/** How many times a formula is rewritten at most: a macro that names itself
 *  stops here instead of looping. */
const MAX_PASSES = 16;

interface Macro { body: string; args: number }

function compile(macros: MathMacros): Map<string, Macro> {
  const out = new Map<string, Macro>();
  for (const [raw, body] of Object.entries(macros)) {
    const name = raw.replace(/^\\/, '');
    if (!/^[A-Za-z]+$/.test(name) || typeof body !== 'string') continue;
    let args = 0;
    for (const m of body.matchAll(/#([1-9])/g)) args = Math.max(args, Number(m[1]));
    out.set(name, { body, args });
  }
  return out;
}

/** One argument at `at`: a braced group (its content), or the next token. */
function readArg(tex: string, at: number): { arg: string; end: number } | null {
  let i = at;
  while (i < tex.length && /\s/.test(tex[i]!)) i++;
  if (i >= tex.length) return null;
  if (tex[i] === '{') {
    let depth = 0;
    for (let j = i; j < tex.length; j++) {
      const c = tex[j];
      if (c === '\\') { j++; continue; }
      if (c === '{') depth++;
      else if (c === '}' && --depth === 0) return { arg: tex.slice(i + 1, j), end: j + 1 };
    }
    return null;
  }
  if (tex[i] === '\\') {
    const m = /^\\(?:[A-Za-z]+|.)/.exec(tex.slice(i));
    return m ? { arg: m[0], end: i + m[0].length } : null;
  }
  return { arg: tex[i]!, end: i + 1 };
}

function pass(tex: string, table: Map<string, Macro>): string {
  let out = '';
  let i = 0;
  while (i < tex.length) {
    const c = tex[i]!;
    if (c !== '\\') { out += c; i++; continue; }
    const m = /^\\([A-Za-z]+)/.exec(tex.slice(i));
    if (!m) { out += tex.slice(i, i + 2); i += 2; continue; }
    const macro = table.get(m[1]!);
    let end = i + m[0].length;
    if (!macro) { out += m[0]; i = end; continue; }
    const args: string[] = [];
    for (let k = 0; k < macro.args; k++) {
      const a = readArg(tex, end);
      if (!a) break;
      args.push(a.arg);
      end = a.end;
    }
    if (args.length < macro.args) { out += m[0]; i += m[0].length; continue; }
    // Braces keep the replacement one group, as TeX's expansion does; a
    // word after it stays apart (`\R x` → `{\mathbb{R}} x`).
    out += `{${macro.body.replace(/#([1-9])/g, (_, n: string) => args[Number(n) - 1] ?? '')}}`;
    i = end;
  }
  return out;
}

/** `tex` with the book's macros expanded; `tex` itself when none apply. */
export function expandMathMacros(tex: string, macros: MathMacros | undefined): string {
  if (!macros || !tex.includes('\\')) return tex;
  const table = compile(macros);
  if (table.size === 0) return tex;
  let cur = tex;
  for (let n = 0; n < MAX_PASSES; n++) {
    const next = pass(cur, table);
    if (next === cur) return cur;
    cur = next;
  }
  return cur;
}
