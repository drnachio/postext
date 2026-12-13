// What a margin definition says (#1989): the entry's definition as inline
// Markdown, and the keys the build and the uses pass name a use by.

import type { GlossaryEntry } from '../../types/structure/glossary.js';
import { entryKind, headwordOf } from '../entries.js';

/** The definition of `entry` as inline Markdown: its description (an
 *  abbreviation without one gives its long form; a symbol adds its unit),
 *  or undefined when it has none to give. */
export function definitionMarkdown(entry: GlossaryEntry): string | undefined {
  const kind = entryKind(entry);
  const parts: string[] = [];
  const description = entry.description?.replace(/\s+/g, ' ').trim();
  if (description) parts.push(description);
  else if (kind === 'acronym' && entry.long) parts.push(entry.long);
  if (parts.length === 0) return undefined;
  if (kind === 'symbol' && entry.unit) parts.push(`(${entry.unit})`);
  return parts.join(' ');
}

/** The note's Markdown: the headword in bold (when asked), then the
 *  definition. */
export function marginNoteMarkdown(entry: GlossaryEntry, headword: boolean): string | undefined {
  const definition = definitionMarkdown(entry);
  if (definition === undefined) return undefined;
  return headword ? `**${headwordOf(entry)}** ${definition}` : definition;
}

/** A use's key: the entry's id and the use's number among that entry's
 *  uses in the text (from 1). */
export const marginUseKey = (id: string, n: number): string => `${id}#${n}`;

/** The label of the footnote a use's definition falls back to: footnote
 *  labels take letters, digits and `_.:-` only. */
export const marginFootnoteLabel = (id: string, n: number): string =>
  `gls-margin-${id.replace(/[^\p{L}\p{N}_.:-]/gu, '-')}-${n}`;
