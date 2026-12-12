// One glossary entry written the way a `:::terms` block holds it (#1990):
// the YAML of postext's glossary (#1961), a map keyed by id or a list of
// entries with an `id`. The Glossary panel and the tools write an entry
// with this, and leave the other entries of the block as they are.

import { entryKind, type GlossaryEntry } from 'postext';

/** The fields of an entry, in the order they are written. */
export const ENTRY_FIELDS = ['kind', 'term', 'plural', 'short', 'shortPlural', 'long', 'longPlural', 'symbol', 'unit', 'description', 'sort', 'list', 'see', 'seeAlso'] as const;
export type EntryField = (typeof ENTRY_FIELDS)[number];

/** How a block writes its entries: a map keyed by id (`pdfua:`) or a list
 *  (`- id: pdfua`); the indent of the entries and of their fields, and
 *  whether a blank line stands between two entries. */
export interface TermsStyle {
  form: 'map' | 'list';
  entryIndent: string;
  fieldIndent: string;
  blankBetween: boolean;
}

export const DEFAULT_TERMS_STYLE: TermsStyle = { form: 'map', entryIndent: '', fieldIndent: '  ', blankBetween: false };

const RESERVED = /^(?:true|false|yes|no|on|off|null|~|y|n)$/i;
const NUMBER = /^[-+]?(?:\d[\d_]*(?:\.\d*)?|\.\d+)(?:e[-+]?\d+)?$|^0x[0-9a-f]+$|^0o[0-7]+$|^[-+]?\.(?:inf|nan)$/i;

/** A string as a YAML scalar: plain when YAML reads it back as the same
 *  string, double-quoted otherwise (a JSON string is a YAML one). */
export function yamlScalar(value: string, inFlow = false): string {
  const plain = value !== ''
    && value === value.trim()
    && !/[\n\r\t]/.test(value)
    && !/^[-?:,[\]{}#&*!|>'"%@`]/.test(value)
    && !value.includes(': ')
    && !value.includes(' #')
    && !value.endsWith(':')
    && !(inFlow && /[,[\]{}]/.test(value))
    && !RESERVED.test(value)
    && !NUMBER.test(value);
  return plain ? value : JSON.stringify(value);
}

function listValue(items: readonly string[]): string {
  if (items.length === 1) return yamlScalar(items[0]!);
  return `[${items.map((s) => yamlScalar(s, true)).join(', ')}]`;
}

/** The fields an entry writes: the ones it holds, `kind` only when its
 *  fields would read as another kind. */
function writtenFields(entry: GlossaryEntry): [EntryField | 'check', string][] {
  const out: [EntryField | 'check', string][] = [];
  const inferred = entryKind({ ...entry, kind: undefined });
  for (const key of ENTRY_FIELDS) {
    if (key === 'kind') {
      if (entry.kind && entry.kind !== inferred) out.push([key, entry.kind]);
      continue;
    }
    const value = entry[key];
    if (value === undefined) continue;
    if (Array.isArray(value)) {
      const items = value.map((s) => s.trim()).filter((s) => s !== '');
      if (items.length > 0) out.push([key, listValue(items)]);
    } else if (typeof value === 'string' && value.trim() !== '') {
      out.push([key, yamlScalar(value.trim())]);
    }
  }
  // Out of the unmarked-use check (#1991): only `false` is ever written.
  if (entry.check === false) out.push(['check', 'false']);
  return out;
}

/** The lines of one entry, without a final newline. An entry with no
 *  field writes `id: {}` in a map (YAML reads an empty value as null, and
 *  postext leaves a null entry out). */
export function serializeEntry(entry: GlossaryEntry, style: TermsStyle = DEFAULT_TERMS_STYLE): string {
  const fields = writtenFields(entry);
  const { entryIndent: at, fieldIndent: inner } = style;
  if (style.form === 'list') {
    const lines = [`${at}- id: ${yamlScalar(entry.id)}`];
    for (const [key, value] of fields) lines.push(`${inner}${key}: ${value}`);
    return lines.join('\n');
  }
  if (fields.length === 0) return `${at}${yamlScalar(entry.id)}: {}`;
  return [`${at}${yamlScalar(entry.id)}:`, ...fields.map(([key, value]) => `${inner}${key}: ${value}`)].join('\n');
}

/** A whole `:::terms` block of `entries`. */
export function serializeTermsBlock(entries: readonly GlossaryEntry[], style: TermsStyle = DEFAULT_TERMS_STYLE): string {
  const sep = style.blankBetween ? '\n\n' : '\n';
  return `:::terms\n${entries.map((e) => serializeEntry(e, style)).join(sep)}\n:::`;
}

/** Whether `id` can stand in `:gls{id}`: one word, no braces or brackets,
 *  not starting with `#` (which the use drops). */
export function isValidEntryId(id: string): boolean {
  return /^[^\s{}[\]#][^\s{}[\]]*$/u.test(id);
}

/** An entry with its text fields trimmed and the ones left empty dropped,
 *  as a form hands it over. */
export function cleanEntry(entry: GlossaryEntry): GlossaryEntry {
  const out: GlossaryEntry = { id: entry.id.trim() };
  if (entry.kind) out.kind = entry.kind;
  for (const key of ENTRY_FIELDS) {
    if (key === 'kind' || key === 'see' || key === 'seeAlso') continue;
    const value = entry[key];
    if (typeof value === 'string' && value.trim() !== '') out[key] = value.trim();
  }
  for (const key of ['see', 'seeAlso'] as const) {
    const items = (entry[key] ?? []).map((s) => s.trim()).filter((s) => s !== '');
    if (items.length > 0) out[key] = items;
  }
  if (entry.check === false) out.check = false;
  return out;
}
