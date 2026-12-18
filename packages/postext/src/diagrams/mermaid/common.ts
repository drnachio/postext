// What every Mermaid diagram shares (#1958): front matter, the init
// directive, comments, accessibility lines, class definitions and the
// text of labels.
import type { SourceStyle, SourceClassDefs } from '../model.js';

/** One line of the source, 1-based, its comment and indentation off. */
export interface SourceLine {
  line: number;
  text: string;
}

export interface Prelude {
  lines: SourceLine[];
  title?: string;
  accTitle?: string;
  accDescr?: string;
  init?: { theme?: string; themeVariables?: Record<string, string> };
}

/** Read the `%%{init: …}%%` (or `%%{initialize: …}%%`) directive: a
 *  JSON-ish object, its keys quoted or not, single quotes allowed. */
function readInit(body: string): Prelude['init'] | undefined {
  const m = /^\s*(?:init|initialize)\s*:\s*([\s\S]*)$/.exec(body);
  if (!m) return undefined;
  const json = m[1]!
    .replace(/'/g, '"')
    .replace(/([{,]\s*)([A-Za-z_][\w-]*)\s*:/g, '$1"$2":')
    .replace(/,\s*([}\]])/g, '$1');
  try {
    const v = JSON.parse(json) as { theme?: unknown; themeVariables?: Record<string, unknown> };
    const out: NonNullable<Prelude['init']> = {};
    if (typeof v.theme === 'string') out.theme = v.theme;
    if (v.themeVariables && typeof v.themeVariables === 'object') {
      out.themeVariables = {};
      for (const [k, x] of Object.entries(v.themeVariables)) if (typeof x === 'string') out.themeVariables[k] = x;
    }
    return out;
  } catch {
    return undefined;
  }
}

/**
 * Split a Mermaid source into its lines: the front matter (`---` …
 * `---`: `title:`, `config: theme:`) read and dropped, `%%` comments and
 * the init directive (on one line or several) taken out, `accTitle:` / `accDescr:` (one line, or
 * `accDescr { … }` over several) read. Blank lines are dropped; each kept
 * line keeps its number for the warnings.
 */
export function readPrelude(source: string): Prelude {
  const raw = source.replace(/\r\n?/g, '\n').split('\n');
  const out: Prelude = { lines: [] };
  let i = 0;
  while (i < raw.length && raw[i]!.trim() === '') i++;
  if (raw[i]?.trim() === '---') {
    let j = i + 1;
    while (j < raw.length && raw[j]!.trim() !== '---') {
      const t = /^\s*title\s*:\s*(.+?)\s*$/.exec(raw[j]!);
      if (t) out.title = unquote(t[1]!);
      const th = /^\s*theme\s*:\s*['"]?([\w-]+)['"]?\s*$/.exec(raw[j]!);
      if (th) out.init = { ...(out.init ?? {}), theme: th[1]! };
      j++;
    }
    if (j < raw.length) i = j + 1;
  }
  for (; i < raw.length; i++) {
    let text = raw[i]!;
    // Directives (`%%{init: …}%%`), on one line or over several (#2426):
    // each is read and taken out before the `%%` comments, and the line
    // that closes one keeps its number for what follows it.
    for (let open = text.indexOf('%%{'); open >= 0; open = text.indexOf('%%{')) {
      let body = text.slice(open + 3);
      let close = body.indexOf('}%%');
      let j = i;
      while (close < 0 && j + 1 < raw.length) {
        j++;
        body += '\n' + raw[j]!;
        close = body.indexOf('}%%');
      }
      // Unclosed: the opening line is a comment, the lines after it are read.
      if (close < 0) break;
      const v = readInit(body.slice(0, close));
      if (v) out.init = { ...(out.init ?? {}), ...v };
      const after = body.slice(close + 3);
      if (j === i) text = text.slice(0, open) + after;
      else {
        i = j;
        text = after;
      }
    }
    // A comment runs from `%%` to the end of its line.
    const c = text.indexOf('%%');
    if (c >= 0) text = text.slice(0, c);
    const trimmed = text.trim();
    if (trimmed === '') continue;
    const at = /^accTitle\s*:\s*(.*)$/.exec(trimmed);
    if (at) { out.accTitle = at[1]!.trim(); continue; }
    const ad = /^accDescr\s*:\s*(.*)$/.exec(trimmed);
    if (ad) { out.accDescr = ad[1]!.trim(); continue; }
    if (/^accDescr\s*\{/.test(trimmed)) {
      const parts: string[] = [];
      let rest = trimmed.replace(/^accDescr\s*\{/, '');
      while (true) {
        const close = rest.indexOf('}');
        if (close >= 0) { parts.push(rest.slice(0, close)); break; }
        parts.push(rest);
        i++;
        if (i >= raw.length) break;
        rest = raw[i]!;
      }
      out.accDescr = parts.map((p) => p.trim()).filter(Boolean).join(' ');
      continue;
    }
    out.lines.push({ line: i + 1, text: trimmed });
  }
  return out;
}

/** A label as Mermaid writes it: quotes off, `<br>` a line break, the
 *  markdown string's backticks off, `#quot;`-style entities read. */
export function labelText(raw: string): string {
  let s = raw.trim();
  s = unquote(s);
  if (s.startsWith('`') && s.endsWith('`') && s.length >= 2) s = s.slice(1, -1);
  s = s.replace(/<br\s*\/?>/gi, '\n').replace(/\\n/g, '\n');
  s = s.replace(/#(\w+);/g, (m, name: string) => ENTITIES[name] ?? (/^\d+$/.test(name) ? String.fromCodePoint(Number(name)) : m));
  s = s.replace(/&(amp|lt|gt|quot|nbsp);/g, (_m, n: string) => ({ amp: '&', lt: '<', gt: '>', quot: '"', nbsp: ' ' })[n]!);
  // Markdown strings: `**bold**` and `*italic*` are drawn plain.
  s = s.replace(/\*\*(.+?)\*\*/g, '$1').replace(/(^|[^*])\*([^*]+)\*/g, '$1$2');
  return s.split('\n').map((l) => l.trim()).join('\n').trim();
}

const ENTITIES: Record<string, string> = { quot: '"', amp: '&', lt: '<', gt: '>', nbsp: ' ', hash: '#', semi: ';', colon: ':' };

export function unquote(s: string): string {
  const t = s.trim();
  if (t.length >= 2 && ((t[0] === '"' && t.endsWith('"')) || (t[0] === "'" && t.endsWith("'")))) return t.slice(1, -1);
  return t;
}

/** A style list as `classDef` / `style` / `linkStyle` write it:
 *  `fill:#f9f,stroke:#333,stroke-width:4px,color:#fff,stroke-dasharray: 5 5`. */
export function readStyleList(list: string): SourceStyle {
  const out: SourceStyle = {};
  for (const part of list.split(/[,;](?![^(]*\))/)) {
    const m = /^\s*([\w-]+)\s*:\s*(.+?)\s*$/.exec(part);
    if (!m) continue;
    const key = m[1]!.toLowerCase();
    const value = m[2]!;
    if (key === 'fill' || key === 'background') out.fill = value;
    else if (key === 'stroke') out.stroke = value;
    else if (key === 'stroke-width') {
      const n = parseFloat(value);
      if (Number.isFinite(n)) out.strokeWidth = n;
    } else if (key === 'color') out.color = value;
    else if (key === 'stroke-dasharray') out.dash = true;
    else if (key === 'font-weight') out.fontWeight = value;
  }
  return out;
}

/** Read `classDef a,b fill:…` into `defs`; true when the line was one. */
export function readClassDef(text: string, defs: SourceClassDefs): boolean {
  const m = /^classDef\s+([\w,-]+)\s+(.+)$/.exec(text);
  if (!m) return false;
  const style = readStyleList(m[2]!);
  for (const name of m[1]!.split(',')) defs[name.trim()] = { ...(defs[name.trim()] ?? {}), ...style };
  return true;
}

/** The diagram type a source's first line names, with the rest of it. */
export function diagramHeader(first: string): { type: string; rest: string } | undefined {
  const m = /^([A-Za-z][\w-]*)\b\s*(.*)$/.exec(first);
  if (!m) return undefined;
  return { type: m[1]!, rest: m[2]!.trim() };
}

/** Split a statement line at `;` outside quotes and brackets. */
export function splitStatements(text: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let quote = '';
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i]!;
    if (quote) {
      if (c === quote) quote = '';
      continue;
    }
    if (c === '"' || c === '`') quote = c;
    else if (c === '[' || c === '(' || c === '{') depth++;
    else if (c === ']' || c === ')' || c === '}') depth = Math.max(0, depth - 1);
    else if (c === ';' && depth === 0) {
      out.push(text.slice(start, i));
      start = i + 1;
    }
  }
  out.push(text.slice(start));
  return out.map((s) => s.trim()).filter((s) => s !== '');
}

/** Whether a node's link is one Postext follows (#1971): http(s), mail, a
 *  telephone number, a relative path or a `#fragment`; never a script. */
export function safeDiagramLink(url: string): boolean {
  const u = url.trim();
  return u !== '' && /^(?:https?:|mailto:|tel:|#|\.{0,2}\/|[\w.-]+(?:[/?#]|$))/i.test(u) && !/^(?:javascript|data|vbscript):/i.test(u);
}
