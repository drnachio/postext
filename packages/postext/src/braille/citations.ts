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
import type { ContentBlock, InlineSpan } from '../parse/types.js';
import type { Resource } from '../types.js';
import type { ResolvedConfig } from '../vdt.js';

/** A book's blocks with its citations written out. */
export interface PrintedCitations {
  /** The blocks of each chapter, its lists of works among them. */
  chapters: ContentBlock[][];
  /** The captions that cite, by resource id. */
  captions: Map<string, InlineSpan[]>;
}

/** A caption with its citations written out, or as they are written where
 *  nothing resolves them; undefined when it has none. */
export function citedCaption(caption: string | undefined, own?: CaptionCitations): InlineSpan[] | undefined {
  if (!caption?.includes('@')) return undefined;
  const spans = parseInlineSnippetSpans(caption, { citations: true });
  return spans.some((s) => s.citation) ? resolveCitationSpans(spans, own?.caption) : undefined;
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
  resources: readonly Resource[],
  locale: string,
): Promise<PrintedCitations | undefined> {
  const sources = parsed.map((pc) => ({ metadata: extractFrontmatter(pc.input.markdown).metadata as Record<string, unknown>, blocks: pc.blocks }));
  if (!sources.some((s) => needsCitationContext(s.blocks, s.metadata))) return undefined;
  await ensureCitationEngine();
  const contexts = bookCitationContexts(sources, resources);
  const captions = new Map<string, InlineSpan[]>();
  const chapters = parsed.map((pc, i) => {
    const processed = processCitations(contexts[i]!, resolved, citationLocale(resolved, locale));
    const applied = applyCitations(pc.blocks, contexts[i]!, processed && numbersOnTheLine(processed), resolved, locale);
    for (const [id, own] of applied.captions) {
      const caption = citedCaption(resources.find((r) => r.id === id)?.caption, own);
      if (caption) captions.set(id, caption);
    }
    return applied.blocks;
  });
  return { chapters, captions };
}
