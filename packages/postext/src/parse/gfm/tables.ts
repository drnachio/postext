// GitHub-flavoured pipe tables (#1950): a header row, a delimiter row of
// hyphens (`---`, `:--`, `:-:`, `--:`) and body rows, read as a table
// resource with each column's alignment.
import type { Resource, TableCell, TableCellAlign } from '../../types/resources/resources.js';
import { hashString } from '../../util/stableHash.js';
import type { LinkDefinition } from './types.js';
import { rewriteGfmLinks } from './links.js';

/** A caption line (Pandoc's convention): `Table: words`, with an
 *  optional `{#id}` at its end, right above or below the table (a blank
 *  line between them allowed). */
const CAPTION_RE = /^table:\s*(.*?)\s*$/i;
const CAPTION_ID_RE = /\s*\{#([A-Za-z0-9_:.-]+)\}\s*$/;
const DELIMITER_CELL_RE = /^:?-+:?$/;

/** The cells of a table row: split at each `|` not behind a backslash
 *  (inside inline code too, as GitHub reads it), the outer pipes dropped
 *  and each cell trimmed; `\|` is a pipe in the cell. Undefined for a
 *  line with no such pipe. */
export function splitTableRow(line: string): string[] | undefined {
  const text = line.trim();
  const cells: string[] = [];
  let cell = '';
  let pipes = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i]!;
    if (c === '\\' && text[i + 1] === '|') {
      cell += '|';
      i++;
      continue;
    }
    if (c === '\\' && i + 1 < text.length) {
      cell += c + text[i + 1];
      i++;
      continue;
    }
    if (c === '|') {
      pipes++;
      cells.push(cell);
      cell = '';
      continue;
    }
    cell += c;
  }
  if (pipes === 0) return undefined;
  cells.push(cell);
  // The outer pipes open and close the row: no cell before the first one
  // nor after the last.
  if (text.startsWith('|')) cells.shift();
  if (text.endsWith('|') && !text.endsWith('\\|') && cells.length > 0) cells.pop();
  return cells.map((c) => c.trim());
}

/** The alignments a delimiter row sets, one per column; undefined when
 *  the line is not a delimiter row. */
export function delimiterRow(line: string): Array<TableCellAlign | undefined> | undefined {
  if (!line.includes('-') || !line.includes('|')) return undefined;
  const cells = splitTableRow(line);
  if (!cells || cells.length === 0 || !cells.every((c) => DELIMITER_CELL_RE.test(c))) return undefined;
  return cells.map((c) => {
    const left = c.startsWith(':');
    const right = c.endsWith(':');
    return left && right ? 'center' : right ? 'right' : left ? 'left' : undefined;
  });
}

/** Lines that open a block of their own and so are never a table row. */
function opensOtherBlock(trimmed: string): boolean {
  return /^(#{1,6}\s|>|:::|::[a-z]|```|~~~|\$\$)/.test(trimmed);
}

/** Whether line `k` opens a pipe table: a row with a pipe and, right
 *  under it, a delimiter row with as many cells. */
export function opensPipeTable(rawLines: readonly string[], k: number): boolean {
  const header = rawLines[k];
  const delimiter = rawLines[k + 1];
  if (header === undefined || delimiter === undefined) return false;
  if (!delimiter.includes('-') || !delimiter.includes('|') || !header.includes('|')) return false;
  const trimmed = header.trim();
  if (trimmed === '' || opensOtherBlock(trimmed)) return false;
  const cells = splitTableRow(trimmed);
  const aligns = delimiterRow(delimiter);
  return !!cells && !!aligns && cells.length === aligns.length;
}

/** A pipe table read from the lines (`[startLine, endLine)`, its caption
 *  line included). */
export interface PipeTableRead {
  startLine: number;
  endLine: number;
  resource: Resource;
}

/** A caption line's words and id, or undefined. */
function captionOf(line: string | undefined): { text: string; id?: string } | undefined {
  if (line === undefined) return undefined;
  const m = CAPTION_RE.exec(line.trim());
  if (!m) return undefined;
  let text = m[1]!;
  const idMatch = CAPTION_ID_RE.exec(text);
  const id = idMatch?.[1];
  if (idMatch) text = text.slice(0, idMatch.index).trim();
  return { text, ...(id ? { id } : {}) };
}

/** A cell's text as a table resource reads it: `<br>` starts a new line,
 *  reference links and autolinks become inline links. */
function cellText(text: string, defs: ReadonlyMap<string, LinkDefinition>): string {
  return rewriteGfmLinks(text.replace(/\s*<br\s*\/?>\s*/gi, '\n'), defs).text;
}

/** The width weight of a column, close to how a browser sizes one: room
 *  for its longest word (marks, link addresses and code ticks not
 *  counted), its padding and a bold header, plus half of what its longest line asks
 *  beyond that (up to 30 characters), so a column of sentences gets room
 *  and one of short values keeps its words whole. */
function columnWeight(cells: readonly string[]): number {
  let word = 0;
  let line = 0;
  for (const cell of cells) {
    const visible = cell.replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/\*\*|__|[*_`~]|\\(?=.)/g, '');
    for (const part of visible.split(/<br\s*\/?>/i)) {
      line = Math.max(line, [...part.trim()].length);
      for (const w of part.split(/\s+/)) word = Math.max(word, [...w].length);
    }
  }
  return word + 5 + Math.max(0, Math.min(30, line) - word) / 2;
}

/**
 * The pipe table that line `i` opens, or whose caption line `i` is (the
 * table right under it, a blank line between them allowed), read into a
 * table resource. Rows run to a blank line, a line with no pipe or a line
 * that opens another block; a row with fewer cells than the header is
 * filled with empty ones, extra cells are dropped (as GitHub reads them).
 * With a caption line (`Table: …`) the table is a numbered `table` that
 * floats as tables do, and its `{#id}` names it for `:ref`; without one it
 * is set where it stands, unnumbered and with no caption. `now` stamps the
 * resource.
 */
export function readPipeTable(rawLines: readonly string[], i: number, defs: ReadonlyMap<string, LinkDefinition>, now = 0): PipeTableRead | undefined {
  let header = i;
  let caption = undefined as ReturnType<typeof captionOf>;
  if (!opensPipeTable(rawLines, i)) {
    caption = captionOf(rawLines[i]);
    if (!caption) return undefined;
    header = opensPipeTable(rawLines, i + 1) ? i + 1 : rawLines[i + 1]?.trim() === '' && opensPipeTable(rawLines, i + 2) ? i + 2 : -1;
    if (header < 0) return undefined;
  }
  const aligns = delimiterRow(rawLines[header + 1]!)!;
  const columns = aligns.length;
  const rows: string[][] = [splitTableRow(rawLines[header]!)!];
  let k = header + 2;
  while (k < rawLines.length) {
    const trimmed = rawLines[k]!.trim();
    if (trimmed === '' || opensOtherBlock(trimmed) || CAPTION_RE.test(trimmed)) break;
    const cells = splitTableRow(trimmed);
    if (!cells) break;
    rows.push(cells);
    k++;
  }
  let end = k;
  if (!caption) {
    caption = captionOf(rawLines[k]);
    if (caption) end = k + 1;
    else if (rawLines[k]?.trim() === '' && captionOf(rawLines[k + 1])) {
      caption = captionOf(rawLines[k + 1]);
      end = k + 2;
    }
  }
  const source = rawLines.slice(header, k).map((l) => l.trim()).join('\n');
  const model = {
    rows: rows.map((cells, r): TableCell[] => Array.from({ length: columns }, (_, c) => {
      const align = aligns[c];
      return {
        content: cellText(cells[c] ?? '', defs),
        ...(r === 0 ? { isHeader: true } : {}),
        ...(align ? { align } : {}),
      };
    })),
    headerRowCount: 1,
    columnWidths: Array.from({ length: columns }, (_, c) => columnWeight(rows.map((cells) => cells[c] ?? ''))),
  };
  const captionText = caption?.text ? cellText(caption.text, defs) : undefined;
  const id = caption?.id ?? `gfm-table-${hashString(source)}`;
  const resource: Resource = {
    id,
    typeId: captionText ? 'table' : 'unnumbered',
    kind: 'table',
    ...(captionText ? { caption: captionText } : { placement: { position: 'here' } }),
    table: { model },
    createdAt: now,
    updatedAt: now,
  };
  return { startLine: i, endLine: end, resource };
}

/** Whether `line` is a table's caption line (`Table: …`). */
export function isTableCaptionLine(line: string): boolean {
  return CAPTION_RE.test(line.trim());
}
