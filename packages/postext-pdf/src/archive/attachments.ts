/**
 * The files `pdfGeneration.archive.attach` puts into a PDF/A-3 or 4f copy
 * (#1962), built from what the host hands over: the chapters' Markdown
 * (`source`), the config as written (`config`) and the table resources
 * as CSV (`data`). Pure.
 */

import type { PdfArchiveAttachment, Resource } from 'postext';
import type { PdfAttachment } from './pdfa.js';

/** What the host gives the writer to attach. */
export interface ArchiveSources {
  /** The chapters' Markdown, each with the name it is saved under
   *  (`01-introduction.md`). */
  markdown?: { name: string; text: string }[];
  /** The config as the author wrote it (not resolved). */
  config?: unknown;
  /** The book's resources: its tables are attached as CSV. */
  resources?: readonly Resource[];
}

const encoder = new TextEncoder();

/** A cell's text as CSV writes it: quoted when it holds a comma, a quote
 *  or a line break. */
function csvField(text: string): string {
  return /[",\n\r]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
}

/** A table as CSV: one line per row, merged cells empty. */
export function tableCsv(rows: readonly { content: string; hiddenBy?: unknown }[][]): string {
  return rows.map((row) => row.map((cell) => csvField(cell.hiddenBy ? '' : cell.content)).join(',')).join('\r\n') + '\r\n';
}

/** A name safe as a file name: letters, digits, `.`, `-`, `_`. */
function fileName(name: string, fallback: string): string {
  const swapped = name.replace(/[^\p{L}\p{N}._-]+/gu, '-');
  let a = 0;
  let b = swapped.length;
  while (a < b && swapped[a] === '-') a++;
  while (b > a && swapped[b - 1] === '-') b--;
  return swapped.slice(a, b) || fallback;
}

/** The attachments of `attach`, and the kinds asked for that the sources
 *  could not fill. */
export function archiveAttachments(attach: readonly PdfArchiveAttachment[], sources: ArchiveSources | undefined): { files: PdfAttachment[]; missing: PdfArchiveAttachment[] } {
  const files: PdfAttachment[] = [];
  const missing: PdfArchiveAttachment[] = [];
  const taken = new Set<string>();
  const unique = (name: string): string => {
    let out = name;
    for (let i = 2; taken.has(out); i++) out = name.replace(/(\.[^.]*)?$/, (ext) => `-${i}${ext}`);
    taken.add(out);
    return out;
  };
  for (const kind of attach) {
    if (kind === 'source') {
      const chapters = sources?.markdown ?? [];
      if (chapters.length === 0) missing.push(kind);
      chapters.forEach((c, i) => files.push({
        name: unique(fileName(c.name, `chapter-${i + 1}.md`)),
        bytes: encoder.encode(c.text),
        mimeType: 'text/markdown',
        relationship: 'Source',
        description: 'Markdown source',
      }));
    } else if (kind === 'config') {
      if (sources?.config === undefined) { missing.push(kind); continue; }
      files.push({
        name: unique('postext.config.json'),
        bytes: encoder.encode(`${JSON.stringify(sources.config, null, 2)}\n`),
        mimeType: 'application/json',
        relationship: 'Source',
        description: 'Postext configuration',
      });
    } else if (kind === 'data') {
      const tables = (sources?.resources ?? []).filter((r) => r.kind === 'table' && r.table?.model.rows.length);
      if (tables.length === 0) missing.push(kind);
      for (const r of tables) {
        files.push({
          name: unique(`${fileName(r.id, 'table')}.csv`),
          bytes: encoder.encode(tableCsv(r.table!.model.rows)),
          mimeType: 'text/csv',
          relationship: 'Data',
          description: `Data of table ${r.id}`,
        });
      }
    }
  }
  return { files, missing };
}
