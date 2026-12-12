// One top-level key of a chapter's front matter written back as YAML
// (#1964): the key's lines replaced, every other line of the block (its
// other keys, their comments, their quoting) and the text after it kept as
// they were.

import { yamlScalar } from '../export/ci/ciWorkflow.js';
import { frontmatterRange } from '../book/frontmatter.js';

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => !!v && typeof v === 'object' && !Array.isArray(v) && !(v instanceof Date);

/** A scalar on one line: plain when YAML reads it back as the same
 *  string, single quoted otherwise. */
function scalar(v: unknown): string {
  if (v === null || v === undefined) return 'null';
  if (typeof v === 'boolean' || typeof v === 'number') return String(v);
  if (v instanceof Date) return Number.isNaN(v.getTime()) ? 'null' : v.toISOString().slice(0, 10);
  return yamlScalar(String(v));
}

const KEY_PLAIN = /^[A-Za-z_][\w-]*$/;
const keyText = (k: string): string => (KEY_PLAIN.test(k) ? k : yamlScalar(k));

/** `key: value` as lines at `indent` (`key` null: a list item's value). */
function entry(prefix: string, value: unknown, indent: string): string[] {
  if (typeof value === 'string' && value.includes('\n')) {
    // A block scalar, unless a line opens with a space (YAML would read it
    // as the block's indentation): then a double-quoted string.
    if (/^[ \t]/.test(value)) return [`${prefix} ${JSON.stringify(value)}`];
    const chomp = value.endsWith('\n') ? '' : '-';
    const body = value.replace(/\n$/, '').split('\n').map((l) => (l === '' ? '' : `${indent}  ${l}`));
    return [`${prefix} |${chomp}`, ...body];
  }
  if (Array.isArray(value)) {
    if (value.length === 0) return [`${prefix} []`];
    return [prefix, ...value.flatMap((item) => listItem(item, `${indent}  `))];
  }
  if (isObj(value)) {
    const keys = Object.keys(value);
    if (keys.length === 0) return [`${prefix} {}`];
    return [prefix, ...keys.flatMap((k) => entry(`${indent}  ${keyText(k)}:`, value[k], `${indent}  `))];
  }
  return [`${prefix} ${scalar(value)}`];
}

/** A `- ` item at `indent`: a mapping's keys after the dash, aligned. */
function listItem(item: unknown, indent: string): string[] {
  if (isObj(item) && Object.keys(item).length > 0) {
    const lines = Object.keys(item).flatMap((k) => entry(`${indent}  ${keyText(k)}:`, item[k], `${indent}  `));
    return [`${indent}- ${lines[0]!.slice(indent.length + 2)}`, ...lines.slice(1)];
  }
  if (Array.isArray(item) && item.length > 0) {
    const lines = item.flatMap((x) => listItem(x, `${indent}  `));
    return [`${indent}- ${lines[0]!.slice(indent.length + 2)}`, ...lines.slice(1)];
  }
  const [first, ...more] = entry(`${indent}-`, item, indent);
  return [first!, ...more];
}

/** `key: value` as YAML lines at the top level. */
export function yamlEntry(key: string, value: unknown): string[] {
  return entry(`${keyText(key)}:`, value, '');
}

/** The top-level key a front-matter line opens, if it opens one. */
function topKey(line: string): string | null {
  // Blank, indented, a comment, or a list item written at the margin
  // (`authors:` then `- name: …` at column 0 is YAML too).
  if (/^[\s#]/.test(line) || line === '' || /^-(\s|$)/.test(line) || line === '...') return null;
  const m = /^(?:'((?:[^']|'')*)'|"((?:[^"\\]|\\.)*)"|([^:#][^:]*?))\s*:(?:\s|$)/.exec(line);
  if (!m) return null;
  return m[1] !== undefined ? m[1].replace(/''/g, "'") : m[2] !== undefined ? m[2] : m[3]!.trim();
}

/** The value of `key` written into `markdown`'s front matter (taken out
 *  when `value` is undefined): its lines replaced where they stand, added
 *  at the end of the block when it had none, a block made when the text
 *  has none, and a block left empty removed. */
export function setFrontmatterValue(markdown: string, key: string, value: unknown): string {
  const lines = value === undefined ? [] : yamlEntry(key, value);
  const bom = markdown.startsWith('﻿') ? '﻿' : '';
  const text = markdown.slice(bom.length);
  const range = frontmatterRange(text);
  if (!range) return lines.length ? `${bom}---\n${lines.join('\n')}\n---\n${text}` : markdown;
  const head = text.slice(0, range.end);
  const body = text.slice(range.end);
  const nl = head.includes('\r\n') ? '\r\n' : '\n';
  const all = head.replace(/\r?\n$/, '').split(/\r?\n/);
  const open = all[0]!;
  const close = all[all.length - 1]!;
  const inner = all.slice(1, -1);
  const start = inner.findIndex((l) => topKey(l) === key);
  let next: string[];
  if (start < 0) {
    // Before the trailing blank lines, if any.
    let at = inner.length;
    while (at > 0 && inner[at - 1]!.trim() === '') at--;
    next = [...inner.slice(0, at), ...lines, ...inner.slice(at)];
  } else {
    let end = start + 1;
    while (end < inner.length && topKey(inner[end]!) === null) end++;
    // Comments and blank lines after the value belong to what follows.
    while (end > start + 1 && /^\s*(#.*)?$/.test(inner[end - 1]!)) end--;
    next = [...inner.slice(0, start), ...lines, ...inner.slice(end)];
  }
  if (next.every((l) => l.trim() === '')) return bom + body;
  return `${bom}${[open, ...next, close].join(nl)}${nl}${body}`;
}
