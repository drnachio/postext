// The markup of a use (#1990), as the Glossary panel and the tools insert
// it: `:gls{id}` and the variants postext reads (see postext's
// glossary/uses.ts).

import type { GlossaryEntry, GlossaryEntryKind } from 'postext';
import { glossaryFromCsv } from './importCsv.js';
import { glossaryFromLatex } from './importLatex.js';

export const USE_VARIANTS = ['gls', 'Gls', 'glspl', 'Glspl', 'short', 'long', 'full'] as const;
export type UseVariant = (typeof USE_VARIANTS)[number];

/** The variants that make sense for a kind: the forms of an abbreviation
 *  for an abbreviation only, plurals for terms and abbreviations. */
export function variantsFor(kind: GlossaryEntryKind): UseVariant[] {
  if (kind === 'acronym') return [...USE_VARIANTS];
  if (kind === 'symbol') return ['gls'];
  return ['gls', 'Gls', 'glspl', 'Glspl'];
}

/** `:gls{id}`, `:Glspl{id}`, `:gls{id short}`…; with `words`, words of the
 *  author's linked to the entry (`:gls[the standard]{id}`). */
export function glossaryUseMarkup(id: string, variant: UseVariant = 'gls', words?: string): string {
  const name = variant === 'short' || variant === 'long' || variant === 'full' ? 'gls' : variant;
  const form = name === variant ? '' : ` ${variant}`;
  const own = words && words.trim() !== '' && !/[\]\n]/.test(words) ? `[${words}]` : '';
  return `:${name}${own}{${id}${form}}`;
}

export type GlossaryFileFormat = 'csv' | 'latex';

/** A LaTeX file by its name, or by its commands when it has none. */
export function glossaryFileFormat(text: string, fileName?: string): GlossaryFileFormat {
  if (fileName && /\.(tex|gls|glsdefs|sty|bib)$/i.test(fileName)) return 'latex';
  if (fileName && /\.(csv|tsv|txt)$/i.test(fileName)) return /\\new(glossaryentry|acronym|abbreviation)/.test(text) ? 'latex' : 'csv';
  return /\\new(glossaryentry|acronym|abbreviation)|\\longnewglossaryentry/.test(text) ? 'latex' : 'csv';
}

export interface ParsedGlossaryFile {
  format: GlossaryFileFormat;
  entries: GlossaryEntry[];
  /** What the file held that is not imported, in a few words each. */
  notes: string[];
}

/** The entries of a CSV or LaTeX glossary file. */
export function parseGlossaryFile(text: string, format: GlossaryFileFormat = glossaryFileFormat(text)): ParsedGlossaryFile {
  if (format === 'latex') {
    const r = glossaryFromLatex(text);
    return { format, entries: r.entries, notes: [...r.skipped, ...r.ignoredKeys.map((k) => `${k}=`)] };
  }
  const r = glossaryFromCsv(text);
  return { format, entries: r.entries, notes: [...r.ignoredColumns, ...r.rowsWithoutId.map((n) => `#${n}`)] };
}
