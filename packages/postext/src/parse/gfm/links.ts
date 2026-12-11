// Reference links and autolinks of GitHub-flavoured Markdown (#1950):
// `[text][id]`, `[text][]` and `[id]` with an `[id]: url "title"` line
// somewhere in the text, and `<https://…>` / `<name@example.org>`, read
// as the inline links (`[text](url)`) Postext already sets.
import type { LinkDefinition } from './types.js';

/** A link reference definition alone on its line: `[label]: url` with an
 *  optional title. Not a footnote's (`[^id]:`) nor a citation's. */
export const LINK_DEFINITION_RE = /^ {0,3}\[((?:[^\]\\\n]|\\.)+)\]:[ \t]*(<[^<>\n]*>|\S+)(?:[ \t]+("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|\((?:[^()\\]|\\.)*\)))?[ \t]*$/;

/** A label as definitions and references match it: trimmed, its spaces
 *  collapsed, case folded. */
export function normalizeLinkLabel(label: string): string {
  return label.trim().replace(/\s+/g, ' ').toLowerCase();
}

/** The definition `line` holds, or undefined. */
export function linkDefinitionOf(line: string): { label: string; def: LinkDefinition } | undefined {
  const m = LINK_DEFINITION_RE.exec(line.replace(/\r$/, ''));
  if (!m) return undefined;
  const label = m[1]!;
  if (label.startsWith('^') || label.startsWith('@') || label.trim() === '') return undefined;
  let url = m[2]!;
  if (url.startsWith('<')) url = url.slice(1, -1);
  const title = m[3] ? m[3].slice(1, -1) : undefined;
  return { label: normalizeLinkLabel(label), def: { url, ...(title ? { title } : {}) } };
}

const FENCE_RE = /^ {0,3}(`{3,}|~{3,})/;

/** The link reference definitions of a text, by normalized label (the
 *  first one of a label wins), read outside code fences and display
 *  maths; with the line of each. */
export function collectLinkDefinitions(markdown: string): { defs: Map<string, LinkDefinition>; lines: Set<number> } {
  const defs = new Map<string, LinkDefinition>();
  const lines = new Set<number>();
  if (!markdown.includes(']:')) return { defs, lines };
  const raw = markdown.split('\n');
  let fence: string | undefined;
  let math = false;
  for (let k = 0; k < raw.length; k++) {
    const line = raw[k]!;
    const f = FENCE_RE.exec(line);
    if (f) {
      if (!fence) fence = f[1]![0];
      else if (f[1]![0] === fence) fence = undefined;
      continue;
    }
    if (fence) continue;
    if (/^\s*\$\$\s*$/.test(line)) {
      math = !math;
      continue;
    }
    if (math) continue;
    const read = linkDefinitionOf(line);
    if (!read) continue;
    lines.add(k);
    if (!defs.has(read.label)) defs.set(read.label, read.def);
  }
  return { defs, lines };
}

/** One reference link or autolink found in a text. `[start, end)` is the
 *  whole construct; `label` the text it prints; `skip`, for a reference
 *  link, the `[id]` after its text, which prints nothing. */
export interface GfmLinkHit {
  kind: 'referenceLink' | 'autolink';
  start: number;
  end: number;
  label: string;
  href: string;
  skip?: readonly [number, number];
}

const AUTOLINK_RE = /^<([A-Za-z][A-Za-z0-9+.-]{1,31}:[^\s<>]*)>/;
const EMAIL_AUTOLINK_RE = /^<([A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?)*)>/;

/** The index of the `]` closing the bracket opened at `open` (nested
 *  brackets counted, a backslash escapes), or -1. */
function closeBracket(text: string, open: number): number {
  let depth = 0;
  for (let k = open; k < text.length; k++) {
    const c = text[k];
    if (c === '\\') { k++; continue; }
    if (c === '[') depth++;
    else if (c === ']' && --depth === 0) return k;
  }
  return -1;
}

/**
 * The reference links and autolinks of `text`, in order, outside inline
 * code and escapes. A reference link counts only when its label has a
 * definition (`defs`); one that has none stays text, as in CommonMark. A
 * bracket after `:` (a directive's), `!` (an image's) or holding a
 * footnote (`[^`), a citation (`[@`, `[-@`) or an exercise's answer
 * (`[[`) is never one.
 */
export function scanGfmLinks(text: string, defs: ReadonlyMap<string, LinkDefinition>): GfmLinkHit[] {
  const hits: GfmLinkHit[] = [];
  if (!text.includes('<') && (defs.size === 0 || !text.includes('['))) return hits;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '\\') { i++; continue; }
    if (c === '`') {
      let n = 1;
      while (text[i + n] === '`') n++;
      const close = text.indexOf('`'.repeat(n), i + n);
      if (close >= 0) i = close + n - 1;
      else i += n - 1;
      continue;
    }
    if (c === '<') {
      const rest = text.slice(i, i + 2100);
      const url = AUTOLINK_RE.exec(rest);
      if (url) {
        hits.push({ kind: 'autolink', start: i, end: i + url[0].length, label: url[1]!, href: url[1]! });
        i += url[0].length - 1;
        continue;
      }
      const mail = EMAIL_AUTOLINK_RE.exec(rest);
      if (mail) {
        hits.push({ kind: 'autolink', start: i, end: i + mail[0].length, label: mail[1]!, href: `mailto:${mail[1]!}` });
        i += mail[0].length - 1;
      }
      continue;
    }
    if (c !== '[' || defs.size === 0) continue;
    const prev = text[i - 1];
    const next = text[i + 1];
    if (prev === ':' || prev === '!' || prev === ']' || next === '^' || next === '@' || next === '[' || (next === '-' && text[i + 2] === '@')) continue;
    const close = closeBracket(text, i);
    if (close < 0) continue;
    const label = text.slice(i + 1, close);
    const after = text[close + 1];
    if (after === '(' || after === '{') {
      i = close;
      continue;
    }
    if (after === '[') {
      const refClose = closeBracket(text, close + 1);
      if (refClose < 0) continue;
      const ref = text.slice(close + 2, refClose);
      const def = defs.get(normalizeLinkLabel(ref === '' ? label : ref));
      if (!def || label.trim() === '') {
        i = refClose;
        continue;
      }
      hits.push({ kind: 'referenceLink', start: i, end: refClose + 1, label, href: def.url, skip: [close + 1, refClose + 1] });
      i = refClose;
      continue;
    }
    const def = label.trim() === '' ? undefined : defs.get(normalizeLinkLabel(label));
    if (def) hits.push({ kind: 'referenceLink', start: i, end: close + 1, label, href: def.url });
    i = close;
  }
  return hits;
}

/** A label printed as it is written: the characters inline formatting
 *  would read as marks are escaped. */
function literalLabel(label: string): string {
  return label.replace(/[\\`*_[\]$~]/g, (ch) => `\\${ch}`);
}

/**
 * `text` with its reference links and autolinks (see {@link scanGfmLinks})
 * written as inline links: `[text](<url>)`. An autolink's text is its
 * address as written, never read as emphasis.
 */
export function rewriteGfmLinks(text: string, defs: ReadonlyMap<string, LinkDefinition>): { text: string; hits: GfmLinkHit[] } {
  const hits = scanGfmLinks(text, defs);
  if (hits.length === 0) return { text, hits };
  let out = '';
  let at = 0;
  for (const h of hits) {
    const label = h.kind === 'autolink' ? literalLabel(h.label) : h.label;
    out += `${text.slice(at, h.start)}[${label}](<${h.href.replace(/[<>\s]/g, (ch) => encodeURIComponent(ch))}>)`;
    at = h.end;
  }
  return { text: out + text.slice(at), hits };
}

/** The source ranges of `[from, end)` that a reference link's `[id]`
 *  takes (#1950): they print nothing, so no character of the text is
 *  mapped into them. */
export function gfmLinkSkips(markdown: string, from: number, end: number, defs: ReadonlyMap<string, LinkDefinition>): Array<readonly [number, number]> {
  const out: Array<readonly [number, number]> = [];
  for (const h of scanGfmLinks(markdown.slice(from, end), defs)) {
    if (h.skip) out.push([from + h.skip[0], from + h.skip[1]]);
  }
  return out;
}
