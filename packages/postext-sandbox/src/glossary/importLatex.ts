// Glossary entries from a LaTeX `glossaries` file (#1990):
// `\newglossaryentry{id}{name=…,description=…,plural=…}`,
// `\longnewglossaryentry{id}{…}{description}`, `\newacronym[…]{id}{short}{long}`
// and `\newabbreviation[…]{id}{short}{long}`. The LaTeX of a field becomes
// inline Markdown: maths stays maths, `\emph` italics, `\gls{x}` a use.

import type { GlossaryEntry } from 'postext';

export interface LatexImport {
  entries: GlossaryEntry[];
  /** Commands of the glossaries package the import does not read
   *  (`\newdualentry`…), as written in the file. */
  skipped: string[];
  /** Keys of an entry the import leaves out (`first`, `user1`…). */
  ignoredKeys: string[];
}

/** The file without its comments (`%` to the end of the line, not `\%`). */
function stripComments(tex: string): string {
  return tex.replace(/(^|[^\\])%[^\n]*/g, '$1');
}

/** The group that opens at `at` (`{` or `[`), balanced on braces: its
 *  inside and where it ends; null when there is none there. */
function groupAt(tex: string, at: number, open: '{' | '['): { inner: string; end: number } | null {
  let i = at;
  while (i < tex.length && /\s/.test(tex[i]!)) i++;
  if (tex[i] !== open) return null;
  const close = open === '{' ? '}' : ']';
  let depth = 0;
  for (let j = i; j < tex.length; j++) {
    const ch = tex[j]!;
    if (ch === '\\') { j++; continue; }
    if (ch === '{') depth++;
    else if (ch === '}') depth--;
    if (open === '[' ? ch === ']' && depth === 0 : depth === 0 && ch === close) return { inner: tex.slice(i + 1, j), end: j + 1 };
  }
  return null;
}

/** `key=value, key={value, with commas}` at the top level. */
export function parseKeyValues(list: string): Map<string, string> {
  const out = new Map<string, string>();
  let depth = 0;
  let start = 0;
  const parts: string[] = [];
  for (let i = 0; i < list.length; i++) {
    const ch = list[i]!;
    if (ch === '\\') { i++; continue; }
    if (ch === '{') depth++;
    else if (ch === '}') depth--;
    else if (ch === ',' && depth === 0) { parts.push(list.slice(start, i)); start = i + 1; }
  }
  parts.push(list.slice(start));
  for (const part of parts) {
    const eq = part.indexOf('=');
    if (eq < 0) continue;
    const key = part.slice(0, eq).trim().toLowerCase();
    if (key !== '') out.set(key, unbrace(part.slice(eq + 1).trim()));
  }
  return out;
}

/** A value without the one pair of braces that wraps it whole. */
function unbrace(value: string): string {
  if (!value.startsWith('{')) return value;
  const g = groupAt(value, 0, '{');
  return g && g.end === value.length ? g.inner.trim() : value;
}

const ACCENTS: Record<string, string> = { "'": '́', '`': '̀', '^': '̂', '"': '̈', '~': '̃', '=': '̄', '.': '̇', c: '̧', v: '̌', u: '̆', H: '̋', r: '̊' };
const STYLE: Record<string, [string, string]> = { emph: ['*', '*'], textit: ['*', '*'], textsl: ['*', '*'], textbf: ['**', '**'], texttt: ['`', '`'] };
const USES: Record<string, string> = { gls: ':gls', Gls: ':Gls', glspl: ':glspl', Glspl: ':Glspl', GLS: ':gls', glsentrytext: ':gls' };
const ACR_FORMS: Record<string, string> = { acrshort: 'short', acrlong: 'long', acrfull: 'full', glsxtrshort: 'short', glsxtrlong: 'long', glsxtrfull: 'full' };

/** The LaTeX of a field as inline Markdown. */
export function latexToMarkdown(tex: string): string {
  let out = '';
  let i = 0;
  while (i < tex.length) {
    const ch = tex[i]!;
    // Maths stays as it is: Markdown takes `$…$` too.
    if (ch === '$') {
      const end = tex.indexOf('$', i + 1);
      if (end > i) { out += tex.slice(i, end + 1); i = end + 1; continue; }
    }
    if (ch === '\\') {
      if (tex.startsWith('\\(', i)) {
        const end = tex.indexOf('\\)', i + 2);
        if (end > 0) { out += `$${tex.slice(i + 2, end)}$`; i = end + 2; continue; }
      }
      const sym = tex[i + 1];
      if (sym && '&%_#{}$'.includes(sym)) { out += sym === '$' ? '\\$' : sym; i += 2; continue; }
      if (sym === '\\') { out += ' '; i += 2; continue; }
      if (sym && ACCENTS[sym] && !/[a-zA-Z]/.test(sym)) {
        const g = groupAt(tex, i + 2, '{');
        const base = g ? g.inner : tex[i + 2] ?? '';
        out += `${base}${ACCENTS[sym]}`.normalize('NFC');
        i = g ? g.end : i + 3;
        continue;
      }
      const name = /^[a-zA-Z@]+\*?/.exec(tex.slice(i + 1))?.[0] ?? '';
      if (name === '') { i += 2; continue; }
      let at = i + 1 + name.length;
      if (name.length === 1 && ACCENTS[name]) {
        const g = groupAt(tex, at, '{');
        if (g) { out += `${g.inner}${ACCENTS[name]}`.normalize('NFC'); i = g.end; continue; }
      }
      const bare = name.replace(/\*$/, '');
      if (bare === 'ensuremath') {
        const g = groupAt(tex, at, '{');
        if (g) { out += `$${g.inner}$`; i = g.end; continue; }
      }
      // An optional argument is read past.
      const opt = groupAt(tex, at, '[');
      if (opt && (USES[bare] || ACR_FORMS[bare])) at = opt.end;
      const arg = groupAt(tex, at, '{');
      if (arg && STYLE[bare]) {
        const [a, b] = STYLE[bare];
        out += `${a}${bare === 'texttt' ? arg.inner : latexToMarkdown(arg.inner)}${b}`;
        i = arg.end;
        continue;
      }
      if (arg && USES[bare]) { out += `${USES[bare]}{${arg.inner.trim()}}`; i = arg.end; continue; }
      if (arg && ACR_FORMS[bare]) { out += `:gls{${arg.inner.trim()} ${ACR_FORMS[bare]}}`; i = arg.end; continue; }
      if (bare === 'ldots' || bare === 'dots') { out += '…'; i = at; continue; }
      if (bare === 'newline' || bare === 'par') { out += ' '; i = at; continue; }
      // Any other command: its argument, without the command.
      if (arg) { out += latexToMarkdown(arg.inner); i = arg.end; continue; }
      i = at;
      if (tex[i] === ' ') i++;
      continue;
    }
    if (ch === '{' || ch === '}') { i++; continue; }
    if (ch === '~') { out += ' '; i++; continue; }
    if (tex.startsWith('---', i)) { out += '—'; i += 3; continue; }
    if (tex.startsWith('--', i)) { out += '–'; i += 2; continue; }
    if (tex.startsWith('``', i)) { out += '“'; i += 2; continue; }
    if (tex.startsWith("''", i)) { out += '”'; i += 2; continue; }
    out += ch;
    i++;
  }
  return out.replace(/[ \t\r\n]+/g, ' ').trim();
}

const isWholeMaths = (s: string) => /^\$[^$]+\$$/.test(s.trim());

/** `see=[see also]{a,b}` or `see={a,b}`: the ids, and whether it is a see also. */
function readSee(value: string): { ids: string[]; also: boolean } {
  const opt = groupAt(value, 0, '[');
  const rest = opt ? unbrace(value.slice(opt.end).trim()) : value;
  const ids = rest.split(',').map((s) => s.trim()).filter((s) => s !== '');
  return { ids, also: !!opt && /also/i.test(opt.inner) };
}

/** The keys the import reads; the others are reported. */
const READ_KEYS = new Set(['name', 'description', 'plural', 'sort', 'symbol', 'type', 'see', 'seealso', 'shortplural', 'longplural']);

function applyCommon(entry: GlossaryEntry, keys: Map<string, string>, ignored: Set<string>): void {
  const md = (k: string) => (keys.has(k) ? latexToMarkdown(keys.get(k)!) : undefined);
  const description = md('description');
  if (description) entry.description = description;
  const sort = keys.get('sort');
  if (sort) entry.sort = latexToMarkdown(sort);
  const type = keys.get('type')?.replace(/^\\/, '').trim();
  if (type && type !== 'main' && !/acronym/i.test(type) && !/^symbols?$/i.test(type)) entry.list = type;
  if (type && /^symbols?$/i.test(type)) entry.kind = 'symbol';
  const see = keys.get('see');
  if (see) {
    const { ids, also } = readSee(see);
    if (ids.length > 0) entry[also ? 'seeAlso' : 'see'] = ids;
  }
  const seeAlso = keys.get('seealso');
  if (seeAlso) {
    const ids = readSee(seeAlso).ids;
    if (ids.length > 0) entry.seeAlso = [...(entry.seeAlso ?? []), ...ids];
  }
  for (const k of keys.keys()) if (!READ_KEYS.has(k)) ignored.add(k);
}

function glossaryEntry(id: string, keys: Map<string, string>, ignored: Set<string>): GlossaryEntry {
  const entry: GlossaryEntry = { id };
  const name = keys.has('name') ? latexToMarkdown(keys.get('name')!) : undefined;
  const symbol = keys.has('symbol') ? latexToMarkdown(keys.get('symbol')!) : undefined;
  const type = keys.get('type')?.trim() ?? '';
  if (symbol || (name && isWholeMaths(name)) || /^\\?symbols?$/i.test(type)) {
    entry.kind = 'symbol';
    entry.symbol = symbol ?? name ?? id;
    if (name && symbol) entry.term = name;
  } else if (name) entry.term = name;
  const plural = keys.get('plural');
  if (plural) entry.plural = latexToMarkdown(plural);
  applyCommon(entry, keys, ignored);
  return entry;
}

function abbreviation(id: string, short: string, long: string, keys: Map<string, string>, ignored: Set<string>): GlossaryEntry {
  const entry: GlossaryEntry = { id, short: latexToMarkdown(short), long: latexToMarkdown(long) };
  const sp = keys.get('shortplural') ?? keys.get('plural');
  if (sp) entry.shortPlural = latexToMarkdown(sp);
  const lp = keys.get('longplural');
  if (lp) entry.longPlural = latexToMarkdown(lp);
  applyCommon(entry, keys, ignored);
  if (entry.kind === 'symbol') delete entry.kind;
  return entry;
}

const slugId = (s: string) => s.trim().replace(/\s+/g, '-');

const COMMAND_RE = /\\(newglossaryentry|longnewglossaryentry|newacronym|newabbreviation|newdualentry|newglossarysymbol|glsxtrnewsymbol|newterm)\*?(?![a-zA-Z])/g;

/** The entries a LaTeX `glossaries` (or `glossaries-extra`) file defines,
 *  in the order written. */
export function glossaryFromLatex(source: string): LatexImport {
  const tex = stripComments(source);
  const entries: GlossaryEntry[] = [];
  const skipped: string[] = [];
  const ignored = new Set<string>();
  for (const m of tex.matchAll(COMMAND_RE)) {
    const command = m[1]!;
    let at = m.index! + m[0].length;
    const opt = groupAt(tex, at, '[');
    if (opt) at = opt.end;
    const opts = parseKeyValues(opt?.inner ?? '');
    const idGroup = groupAt(tex, at, '{');
    if (!idGroup) { skipped.push(`\\${command}`); continue; }
    const id = idGroup.inner.trim();
    at = idGroup.end;
    if (command === 'newglossaryentry' || command === 'longnewglossaryentry') {
      const body = groupAt(tex, at, '{');
      if (!body) { skipped.push(`\\${command}{${id}}`); continue; }
      const keys = parseKeyValues(body.inner);
      if (command === 'longnewglossaryentry') {
        const desc = groupAt(tex, body.end, '{');
        if (desc) keys.set('description', desc.inner.trim());
      }
      entries.push(glossaryEntry(id, keys, ignored));
    } else if (command === 'newacronym' || command === 'newabbreviation') {
      const short = groupAt(tex, at, '{');
      const long = short ? groupAt(tex, short.end, '{') : null;
      if (!short || !long) { skipped.push(`\\${command}{${id}}`); continue; }
      entries.push(abbreviation(id, short.inner, long.inner, opts, ignored));
    } else if (command === 'glsxtrnewsymbol' || command === 'newglossarysymbol') {
      const symbol = groupAt(tex, at, '{');
      if (!symbol) { skipped.push(`\\${command}{${id}}`); continue; }
      const keys = new Map(opts);
      keys.set('symbol', symbol.inner);
      entries.push({ ...glossaryEntry(id, keys, ignored), kind: 'symbol' });
    } else if (command === 'newterm') {
      // glossaries-extra: the id is the term itself.
      const keys = new Map(opts);
      if (!keys.has('name')) keys.set('name', id);
      entries.push(glossaryEntry(slugId(id), keys, ignored));
    } else {
      skipped.push(`\\${command}{${id}}`);
    }
  }
  return { entries, skipped, ignoredKeys: [...ignored] };
}
