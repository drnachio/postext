// The citations of a braille edition (#2797): each `[@key]` as the text the
// citation processor prints for it, a note style's citation as a note of
// the chapter, and the list of works where the print sets it. All of it
// comes from the pass that writes them on the page (`applyCitations`).

import type { CaptionCitations, ProcessedCitations } from '../pipeline/references/citations.js';
import { applyCitations, citationLocale, processCitations, resolveCitationSpans } from '../pipeline/references/citations.js';
import { bookCitationContexts, needsCitationContext } from '../citations/context.js';
import { ensureCitationEngine } from '../citations/registry.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import { parseInlineSnippetSpans } from '../parse/inlineSnippet.js';
import type { InlineFormatOptions } from '../parse/inlineFormatting.js';
import type { ContentBlock, InlineSpan } from '../parse/types.js';
import type { Resource } from '../types.js';
import type { ResolvedConfig } from '../vdt.js';

/** A book's blocks with its citations written out. */
export interface PrintedCitations {
  /** The blocks of each chapter, its lists of works among them. */
  chapters: ContentBlock[][];
  /** The captions that cite, by {@link citedKey}. */
  captions: Map<string, InlineSpan[]>;
  /** The notes under figures and tables that cite, by {@link citedKey}. */
  notes: Map<string, InlineSpan[]>;
}

/** Some words of a resource: two chapters can give it different ones. */
export const citedKey = (id: string, text: string): string => `${id}\u0000${text}`;

/** A caption or a note with its citations written out (`own`), or as they
 *  are written where nothing resolves them; undefined when it has none. */
export function citedSnippet(text: string | undefined, own?: CaptionCitations['caption'], inline?: InlineFormatOptions): InlineSpan[] | undefined {
  if (!text?.includes('@')) return undefined;
  const spans = parseInlineSnippetSpans(text, { ...inline, citations: true });
  return spans.some((s) => s.citation) ? resolveCitationSpans(spans, own) : undefined;
}

/** How the note under a figure or a table is read, as the print reads it. */
export function noteOptions(resolved: ResolvedConfig): InlineFormatOptions {
  return { plusUnderline: resolved.bodyText.plusUnderline === true };
}

/** The formatted citations with every raised number between parentheses, as
 *  the call of a note is written: braille sets it on the line, where
 *  "2020" and the number of a work would read as one number. */
function numbersOnTheLine(processed: ProcessedCitations): ProcessedCitations {
  const onTheLine = (spans: InlineSpan[] | undefined): InlineSpan[] | undefined => {
    if (!spans?.some((s) => s.script === 'sup')) return spans;
    const out: InlineSpan[] = [];
    for (let i = 0; i < spans.length; ) {
      let end = i;
      while (end < spans.length && spans[end]!.script === 'sup') end++;
      const enclosed = end > i && /^\p{N}/u.test(spans[i]!.text);
      if (enclosed) out.push({ text: '(', bold: false, italic: false });
      out.push(...spans.slice(i, Math.max(end, i + 1)));
      if (enclosed) out.push({ text: ')', bold: false, italic: false });
      i = Math.max(end, i + 1);
    }
    return out;
  };
  return { ...processed, formatted: processed.formatted.map(onTheLine) };
}

/** Write the book's citations out as the print does; undefined when it has
 *  none. `locale` is the language of the words the engine adds. */
export async function printedCitations(
  parsed: readonly { input: { markdown: string }; blocks: ContentBlock[] }[],
  resolved: ResolvedConfig,
  /** The resources with the words of each chapter. */
  worded: readonly (readonly Resource[])[],
  resources: readonly Resource[],
  locale: string,
): Promise<PrintedCitations | undefined> {
  const sources = parsed.map((pc) => ({ metadata: extractFrontmatter(pc.input.markdown).metadata as Record<string, unknown>, blocks: pc.blocks }));
  if (!sources.some((s) => needsCitationContext(s.blocks, s.metadata))) return undefined;
  await ensureCitationEngine();
  const contexts = bookCitationContexts(sources, resources);
  const captions = new Map<string, InlineSpan[]>();
  const notes = new Map<string, InlineSpan[]>();
  const chapters = parsed.map((pc, i) => {
    const processed = processCitations(contexts[i]!, resolved, citationLocale(resolved, locale));
    const applied = applyCitations(pc.blocks, contexts[i]!, processed && numbersOnTheLine(processed), resolved, locale);
    for (const [id, own] of applied.captions) {
      const r = worded[i]!.find((x) => x.id === id);
      const caption = citedSnippet(r?.caption, own.caption);
      if (caption) captions.set(citedKey(id, r!.caption!), caption);
      const note = citedSnippet(r?.note, own.note, noteOptions(resolved));
      if (note) notes.set(citedKey(id, r!.note!), note);
    }
    return applied.blocks;
  });
  return { chapters, captions, notes };
}
