// Glossary entries from a CSV file (#1990): a header row names the
// columns (id, kind, term, plural, short, long, description…, in English
// or under the usual other names), one entry per row. Commas, semicolons
// or tabs separate the cells; quoted cells may hold any of them.

import type { GlossaryEntry, GlossaryEntryKind } from 'postext';
import { slugify } from '../panels/resources/slugify.js';
import type { EntryField } from './termsYaml.js';

/** The rows of a CSV text (RFC 4180 quoting), blank rows left out. */
export function parseCsv(text: string, delimiter?: string): string[][] {
  const src = text.replace(/^﻿/, '');
  const sep = delimiter ?? guessDelimiter(src);
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = '';
  let quoted = false;
  let i = 0;
  while (i < src.length) {
    const ch = src[i]!;
    if (quoted) {
      if (ch === '"') {
        if (src[i + 1] === '"') { cell += '"'; i += 2; continue; }
        quoted = false;
      } else cell += ch;
      i++;
      continue;
    }
    if (ch === '"' && cell.trim() === '') { quoted = true; cell = ''; i++; continue; }
    if (ch === sep) { row.push(cell); cell = ''; i++; continue; }
    if (ch === '\n' || ch === '\r') {
      row.push(cell);
      if (row.some((c) => c.trim() !== '')) rows.push(row);
      row = [];
      cell = '';
      i += ch === '\r' && src[i + 1] === '\n' ? 2 : 1;
      continue;
    }
    cell += ch;
    i++;
  }
  row.push(cell);
  if (row.some((c) => c.trim() !== '')) rows.push(row);
  return rows;
}

/** The separator the first line uses most: comma, semicolon or tab. */
function guessDelimiter(text: string): string {
  const line = text.split(/\r?\n/, 1)[0] ?? '';
  let best = ',';
  let most = 0;
  for (const sep of [',', ';', '\t']) {
    const n = line.split(sep).length - 1;
    if (n > most) { most = n; best = sep; }
  }
  return best;
}

type Column = EntryField | 'id';

const HEADERS: Record<string, Column> = {
  id: 'id', key: 'id', name: 'term', term: 'term', word: 'term', headword: 'term', entry: 'term',
  kind: 'kind', type: 'kind', plural: 'plural', termplural: 'plural',
  short: 'short', shortform: 'short', abbreviation: 'short', abbr: 'short', acronym: 'short',
  long: 'long', longform: 'long', expansion: 'long', fullform: 'long',
  shortplural: 'shortPlural', longplural: 'longPlural',
  symbol: 'symbol', unit: 'unit', units: 'unit',
  description: 'description', definition: 'description', meaning: 'description', desc: 'description', gloss: 'description',
  sort: 'sort', sortkey: 'sort', list: 'list', glossary: 'list',
  see: 'see', seealso: 'seeAlso',
};

const KINDS: Record<string, GlossaryEntryKind> = {
  term: 'term', word: 'term', acronym: 'acronym', abbreviation: 'acronym', abbr: 'acronym', initialism: 'acronym', symbol: 'symbol',
};

const headerKey = (h: string) => h.trim().toLowerCase().normalize('NFKD').replace(/\p{M}/gu, '').replace(/[^a-z0-9]/g, '');

export interface CsvImport {
  entries: GlossaryEntry[];
  /** Header cells no field takes. */
  ignoredColumns: string[];
  /** Rows (1-based, the header being row 1) with nothing to name the entry by. */
  rowsWithoutId: number[];
}

/** The entries of a CSV text whose first row names the columns. A row
 *  with no id gets one from its short form, term or symbol. */
export function glossaryFromCsv(text: string): CsvImport {
  const rows = parseCsv(text);
  const header = rows[0] ?? [];
  const columns = header.map((h) => HEADERS[headerKey(h)]);
  const ignoredColumns = header.filter((h, i) => columns[i] === undefined && h.trim() !== '').map((h) => h.trim());
  const entries: GlossaryEntry[] = [];
  const rowsWithoutId: number[] = [];
  rows.slice(1).forEach((row, r) => {
    const draft: Partial<Record<Column, string>> = {};
    row.forEach((cell, i) => {
      const col = columns[i];
      const value = cell.trim();
      if (col && value !== '' && draft[col] === undefined) draft[col] = value;
    });
    const id = draft.id ?? slugify(draft.short ?? draft.term ?? draft.symbol ?? '');
    if (!id) { rowsWithoutId.push(r + 2); return; }
    const entry: GlossaryEntry = { id };
    for (const [col, value] of Object.entries(draft) as [Column, string][]) {
      if (col === 'id') continue;
      if (col === 'kind') {
        const kind = KINDS[headerKey(value)];
        if (kind) entry.kind = kind;
      } else if (col === 'see' || col === 'seeAlso') {
        entry[col] = value.split(/[;,]/).map((s) => s.trim()).filter((s) => s !== '');
      } else entry[col] = value;
    }
    entries.push(entry);
  });
  return { entries, ignoredColumns, rowsWithoutId };
}
